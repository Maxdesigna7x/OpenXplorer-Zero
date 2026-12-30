// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use ox_core::{archive::*, search::*, transfer::Cancellation};
use places::Place;

use catalog::archive;
use ox_core::browser::catalog;
fn root() -> PathBuf {
    glib::user_cache_dir().join("openxplorer-zero/search")
}
pub fn index() -> Result<SearchIndex, String> {
    catalog::index(&root())
}
pub fn remove_root(key: &str) -> Result<(), String> {
    catalog::remove_root(&root(), key)
}
pub fn lookup(path: &Path, text: &str, hidden: bool) -> Result<Vec<Place>, String> {
    if let Some(rest) = text.trim().strip_prefix("all:") {
        catalog::lookup_scoped(&root(), None, rest.trim(), hidden)
    } else {
        catalog::lookup(&root(), path, text, hidden)
    }
}
pub fn members(key: &str, prefix: &str) -> Result<Vec<Place>, String> {
    let folder = archive()
        .list(key, prefix, &Cancellation::new())
        .map_err(|e| e.to_string())?;
    Ok(folder
        .entries
        .into_iter()
        .map(|e| {
            let (dir, note) = match e.kind {
                ArchiveEntryKind::Folder => (true, "Carpeta".to_string()),
                ArchiveEntryKind::File { size, .. } => (false, ox_core::format::short_size(size)),
            };
            Place {
                uri: e.member,
                name: e.name,
                dir,
                note,
            }
        })
        .collect())
}
impl Browser {
    pub fn rebuild_index(&mut self) {
        if let Some(token) = self.indexing.as_ref() {
            token.store(true, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        self.index_folder(self.p().path.clone(), self.p().hidden)
    }
    pub fn index_folder(&mut self, path: PathBuf, h: bool) {
        if self.indexing.is_some() {
            self.status = "Ya hay una indexación en curso".into();
            return;
        }
        if !path.is_absolute() || !path.is_dir() {
            self.status = "Elige una carpeta local".into();
            return;
        }
        let b = self.bus.clone();
        let token = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.indexing = Some(token.clone());
        self.status = "Indexando esta carpeta…".into();
        thread::spawn(move || {
            b.send(Msg::Indexed(
                catalog::build_index(&root(), path, h, token)
                    .map(|n| format!("{n} entradas indexadas · Ctrl+Mayús+F para buscar"))
                    .unwrap_or_else(|e| e),
            ))
        });
    }
    pub fn results(
        &mut self,
        key: String,
        work: impl FnOnce() -> Result<Vec<Place>, String> + Send + 'static,
    ) {
        let id = self.pm().place_request();
        self.pm().places = Some(Locations {
            key: key.clone(),
            items: vec![],
            scroll: 0,
            selected: 0,
            note: "Cargando…".into(),
        });
        let b = self.bus.clone();
        thread::spawn(move || {
            let (items, note) = match work() {
                Ok(items) => {
                    let n = items.len();
                    (items, format!("{} elementos", n))
                }
                Err(e) => (vec![], e),
            };
            b.send(Msg::Places(
                id,
                Locations {
                    key,
                    items,
                    scroll: 0,
                    selected: 0,
                    note,
                },
            ))
        });
    }
    pub fn browse(&mut self, key: String, prefix: String) {
        self.pm()
            .record(&places::Visit::Archive(key.clone(), prefix.clone()));
        self.read_archive(key, prefix)
    }
    pub fn read_archive(&mut self, key: String, prefix: String) {
        self.pm().archive = Some((key.clone(), prefix.clone()));
        self.results(
            format!(
                "Archivo · {} / {}",
                gio::File::for_uri(&key)
                    .basename()
                    .unwrap_or_default()
                    .display(),
                prefix
            ),
            move || members(&key, &prefix),
        )
    }
    pub fn member(&mut self, member: String, dir: bool) {
        let Some((key, _)) = self.p().archive.clone() else {
            return;
        };
        if dir {
            self.browse(key, member);
            return;
        }
        let b = self.bus.clone();
        let id = self.p().request;
        thread::spawn(move || {
            let root = default_preview_root();
            remove_old_previews(&root, PREVIEW_LIFETIME);
            let result = archive()
                .preview_member(&key, &member, &Cancellation::new())
                .map_err(|e| e.to_string())
                .and_then(|v| {
                    let result = events::spawn(Command::new("gio").arg("open").arg(&v.path))
                        .map_err(|e| e.to_string());
                    if result.is_ok() {
                        thread::spawn(move || {
                            thread::sleep(PREVIEW_LIFETIME);
                            remove_preview_copy(&v.path);
                        });
                    } else {
                        remove_preview_copy(&v.path)
                    }
                    result
                });
            b.send(Msg::Preview(
                id,
                result
                    .err()
                    .unwrap_or("Copia privada de solo lectura".into()),
            ))
        });
    }
}

impl Browser {
    pub fn sync_watcher(&mut self) {
        if !self.options.watch_index {
            self.watcher = None;
            return;
        }
        let delay = self.options.network_delay;
        if let Some((old, tx)) = &mut self.watcher
            && (*old == delay || tx.send(delay).is_ok())
        {
            *old = delay;
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.watcher = Some((delay, tx));
        let b = self.bus.clone();
        thread::spawn(move || {
            if let Err(e) = catalog::watch_index(&root(), rx, delay) {
                b.send(Msg::WatchError(format!(
                    "Se detuvo el índice automático · {e}"
                )))
            }
        });
    }
}
