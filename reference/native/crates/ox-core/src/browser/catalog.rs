// SPDX-License-Identifier: AGPL-3.0-only
//! Index lifecycle and scoped search. No worker is started by importing this module.
use super::{basename, uri};
use crate::{archive::*, search::*};
use gio::prelude::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};
/// Open the GIO archive adapter with the default private preview directory.
pub fn archive() -> ArchiveBrowser {
    ArchiveBrowser::new(Arc::new(GioArchiveOpener), default_preview_root())
}
/// Create or open the search database at the supplied cache path.
pub fn index(root: &Path) -> Result<SearchIndex, String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    SearchIndex::open(root).map_err(|e| e.to_string())
}
/// Index one folder and return the number scanned, observing cancellation.
pub fn build_index(
    root: &Path,
    path: PathBuf,
    h: bool,
    stop: Arc<std::sync::atomic::AtomicBool>,
) -> Result<u64, String> {
    let service =
        IndexService::start(index(root)?, GioFolderReader, || {}).map_err(|e| e.to_string())?;
    let key = uri(&path);
    let before = service
        .index()
        .roots()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|r| r.uri == key)
        .and_then(|r| r.generation);
    service
        .configure(
            &key,
            Caching::Enabled,
            &basename(&path),
            if h {
                HiddenItems::Include
            } else {
                HiddenItems::Skip
            },
        )
        .map_err(|e| e.to_string())?;

    let started = Instant::now();
    let result = loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed)
            || started.elapsed() > Duration::from_secs(900)
        {
            let _ = service.stop(&key);
            break Err("Indexación interrumpida".into());
        }
        thread::sleep(Duration::from_millis(80));
        if let Some(r) = service
            .index()
            .roots()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|r| r.uri == key)
        {
            if r.generation != before
                && matches!(
                    r.status,
                    RootStatus::Ready | RootStatus::Incomplete | RootStatus::Interrupted
                )
            {
                break if r.status == RootStatus::Ready {
                    Ok(r.scanned as u64)
                } else {
                    Err(r.error.unwrap_or("Índice incompleto".into()))
                };
            }
        }
    };
    service.shut_down();
    result
}
/// Search the index under a directory with the chosen hidden-file policy and optional typed facets.
pub fn lookup(
    root: &Path,
    path: &Path,
    text: &str,
    h: bool,
) -> Result<Vec<super::navigation::Place>, String> {
    lookup_scoped(root, Some(path), text, h)
}
/// Search the index, optionally scoped to `path` (`None` searches all cached folders),
/// supporting AQS typed facets (`kind:`, `size:`, `modified:`).
pub fn lookup_scoped(
    root: &Path,
    path: Option<&Path>,
    text: &str,
    h: bool,
) -> Result<Vec<super::navigation::Place>, String> {
    let typed = TypedQuery::parse(text);
    let mut q = SearchQuery::new(&typed.words);
    q.scope = path.map(uri);
    q.limit = MAX_RESULT_LIMIT;
    q.hidden_items = if h {
        HiddenItems::Include
    } else {
        HiddenItems::Skip
    };
    let facets = (!typed.facets.is_empty()).then(|| {
        let now = glib::DateTime::now_local()
            .unwrap_or_else(|_| glib::DateTime::from_unix_utc(0).unwrap());
        typed.facets.matcher(&now)
    });
    let idx = index(root)?;
    let found = if let Some(fm) = facets {
        let roots: Vec<String> = idx
            .roots()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|r| r.is_enabled())
            .map(|r| r.uri)
            .collect();
        let page = LocalSearchPage {
            roots,
            offset: 0,
            facets: fm,
            preview: false,
        };
        idx.search_local_disks(&q, &page, None)
            .map_err(|e| e.to_string())?
    } else {
        idx.search(&q, None).map_err(|e| e.to_string())?
    };
    Ok(found
        .hits
        .into_iter()
        .map(|hit| super::navigation::Place {
            uri: hit.uri,
            dir: hit.is_dir,
            name: hit.name,
            note: gio::File::for_uri(&hit.parent_uri).parse_name().to_string(),
        })
        .collect())
}
// No index database, worker or timer until the user opts in. Only configured
// roots are watched, even if new disks are mounted while Zero is running.
/// Run automatic index maintenance until the channel closes, receiving interval changes.
pub fn watch_index(root: &Path, rx: mpsc::Receiver<usize>, mut delay: usize) -> Result<(), String> {
    let service =
        IndexService::start(index(root)?, GioFolderReader, || {}).map_err(|e| e.to_string())?;
    let mut settings = IndexSettings {
        discover_disks: false,
        ..Default::default()
    };
    loop {
        settings.network_interval = Duration::from_secs([60, 300, 30][delay % 3]);
        service.tick(&settings).map_err(|e| e.to_string())?;
        match rx.recv_timeout(Duration::from_secs(1)) {
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(next) => delay = next,
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
    }
    service.shut_down();
    Ok(())
}
/// Forget one indexed root without deleting its contents.
pub fn remove_root(root: &Path, key: &str) -> Result<(), String> {
    let service =
        IndexService::start(index(root)?, GioFolderReader, || {}).map_err(|e| e.to_string())?;
    service.remove(key).map_err(|e| e.to_string())
}
