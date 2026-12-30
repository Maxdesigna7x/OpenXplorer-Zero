// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub use ox_core::browser::navigation::{FAVORITES, HOME, Place, Visit, add_server, is_home};
pub struct Locations {
    pub key: String,
    pub items: Vec<Place>,
    pub scroll: usize,
    pub selected: usize,
    pub note: String,
}
impl Browser {
    pub fn home_command(&self) -> Cmd {
        if self.options.home_quick && self.picker.is_none() {
            Location(HOME.into())
        } else {
            Go(self.home.clone())
        }
    }
    pub fn location(&mut self, key: String) {
        if is_home(&key) && self.p().places.as_ref().is_some_and(|v| is_home(&v.key)) {
            self.read_location(key);
            return;
        }

        if computer::address(&key) {
            self.computer();
            return;
        }
        self.pm().record(&Visit::Location(key.clone()));
        self.read_location(key)
    }
    fn read_location(&mut self, key: String) {
        let id = self.pm().place_request();
        self.pm().archive = None;
        let b = self.bus.clone();
        self.pm().places = Some(Locations {
            key: key.clone(),
            items: vec![],
            scroll: 0,
            selected: 0,
            note: "Cargando…".into(),
        });
        if key == "network:///" {
            let mut items = Vec::new();
            for m in gio::VolumeMonitor::get().mounts() {
                let root = m.root();
                if !root.is_native() && !m.is_shadowed() {
                    add_server(
                        &mut items,
                        root.uri().to_string(),
                        m.name().to_string(),
                        "Conectada",
                    );
                }
            }
            for addr in workspace::read::<Vec<String>>("network.json") {
                add_server(&mut items, addr.clone(), addr, "Guardada");
            }
            let v = self.pm().places.as_mut().unwrap();
            v.items = items.clone();
            v.note = "Buscando servidores anunciados en la red…".into();
            thread::spawn(move || {
                let result =
                    glib::MainContext::new().block_on(ox_core::network::discover_servers());
                let note = match result {
                    Ok(found) => {
                        for server in found.servers {
                            add_server(&mut items, server.uri, server.label, "Detectado")
                        }
                        if found.warnings.is_empty() {
                            format!("{} ubicaciones · F5 para buscar de nuevo", items.len())
                        } else {
                            format!("Detección parcial · {}", found.warnings.join(" · "))
                        }
                    }
                    Err(_) => {
                        "Detección no disponible · Puedes introducir la dirección del servidor"
                            .into()
                    }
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
                ));
            });
            return;
        }
        let mut items = vec![];
        if is_home(&key) {
            if !self.options.home_fold {
                for (p, name, ..) in ui::standard_dirs(&self.home) {
                    if p.is_dir() {
                        items.push(Place {
                            uri: uri(&p),
                            name: name.into(),
                            dir: true,
                            note: "Acceso rápido".into(),
                        })
                    }
                }
                for p in &self.pins {
                    let link = uri(p);
                    if !items.iter().any(|r| r.uri == link) {
                        items.push(Place {
                            uri: link,
                            name: ui::label(p),
                            dir: true,
                            note: "Acceso rápido".into(),
                        })
                    }
                }
            }
            let v = self.pm().places.as_mut().unwrap();
            if key == FAVORITES {
                let pins = items.len();
                for p in workspace::read::<Vec<PathBuf>>("favorites.json")
                    .into_iter()
                    .take(500)
                {
                    items.push(Place {
                        uri: uri(&p),
                        name: ui::label(&p),
                        dir: false,
                        note: p.display().to_string(),
                    })
                }
                v.note = if items.len() == pins {
                    "Aquí aparecerán los archivos que añadas a Favoritos.".into()
                } else {
                    format!("{} favoritos", items.len() - pins)
                };
                v.items = items;
                return;
            }
            v.items = items.clone();
        }
        thread::spawn(move || {
            let result = ox_core::browser::navigation::enumerate(&key, &mut items);
            let note = match result {
                Err(_) if key == HOME || key == "recent:///" => {
                    "El escritorio no ofrece archivos recientes en esta sesión.".into()
                }
                Ok(_) if key == HOME && items.iter().all(|r| r.dir) => {
                    "Aquí aparecerán los archivos abiertos recientemente.".into()
                }
                Err(e) => e.to_string(),
                Ok(_) => format!("{} elementos", items.len()),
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
    pub fn choose(&mut self, i: usize) {
        let Some(view) = &self.p().places else { return };
        let Some(row) = view.items.get(i) else { return };
        if view.key == "Historial" {
            let n = self.p().history.len();
            let forward = i >= n;
            let count = if forward { i - n + 1 } else { i + 1 };
            self.jump(forward, count);
            return;
        }
        if view.key == "Búsquedas guardadas" {
            if let Some((path, q)) = self
                .extra
                .saved
                .iter()
                .find(|(path, q)| path.display().to_string() == row.note && *q == row.name)
                .cloned()
            {
                self.pm().places = None;
                let b = self.bus.clone();
                let p = self.pm();
                p.history.push(Visit::Folder(p.path.clone()));
                p.ahead.clear();
                p.path = path;
                p.query = q;
                p.reset(&b)
            }
            return;
        }
        let uri = row.uri.clone();
        let dir = row.dir;
        if self.p().archive.is_some() {
            self.member(uri, dir);
            return;
        }
        if self.picker.is_some() && view.key.starts_with("trash:") {
            return;
        }
        if view.key.starts_with("trash:") {
            self.value = row.name.clone();
            self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(0);
            self.restore = uri;
            self.edit = Some(Edit::Restore);
            return;
        }
        if view.key == "network:///" {
            self.mount(uri);
            return;
        }
        if let Some(path) = gio::File::for_uri(&uri).path() {
            self.open_path(path)
        } else if dir {
            self.location(uri)
        } else if self.picker.is_some() {
            self.status = "Selecciona un archivo local".into()
        } else if let Err(e) = events::spawn(Command::new("gio").arg("open").arg(uri)) {
            self.status = e.to_string()
        }
    }
    pub fn archive_up(&mut self) {
        if let Some((key, prefix)) = self.p().archive.clone() {
            if prefix.is_empty() {
                self.travel(false)
            } else {
                let up = prefix
                    .trim_end_matches('/')
                    .rsplit_once('/')
                    .map(|(p, _)| format!("{p}/"))
                    .unwrap_or_default();
                self.browse(key, up)
            }
        }
    }
    pub fn travel(&mut self, forward: bool) {
        self.jump(forward, 1)
    }
    fn jump(&mut self, forward: bool, count: usize) {
        let pane = self.pm();
        let current = pane.visit();
        let Some(current) = ox_core::browser::navigation::jump(
            &mut pane.history,
            &mut pane.ahead,
            current,
            forward,
            count,
        ) else {
            if !forward {
                pane.leave_place()
            }
            return;
        };
        self.show_visit(current)
    }
    pub fn dismiss_place(&mut self) {
        if self
            .p()
            .places
            .as_ref()
            .is_some_and(|v| v.key == "Historial")
            && let Some(previous) = self.pm().before_history.take()
        {
            self.show_visit(previous)
        } else {
            self.pm().leave_place()
        }
    }
    fn show_visit(&mut self, target: Visit) {
        match target {
            Visit::Folder(path) => {
                if self.p().path == path && self.p().places.is_some() {
                    self.pm().leave_place()
                } else {
                    let b = self.bus.clone();
                    self.pm().replace(path, &b)
                }
            }
            Visit::Location(key) => self.read_location(key),
            Visit::Archive(key, prefix) => self.read_archive(key, prefix),
            Visit::Search(path, query) => {
                let b = self.bus.clone();
                let p = self.pm();
                p.prefix.reset();
                p.leave_place();
                p.remember_position();
                p.path = path;
                p.grouped = false;
                p.apply_view();
                p.query = query;
                p.reset(&b);
            }
        }
    }
    pub fn visit_tab(&mut self, target: Visit) {
        if let Visit::Folder(path) = target {
            self.tab(path);
            return;
        }
        self.tab(self.home.clone());
        self.show_visit(target)
    }
    pub fn place_key(&mut self, u: &mut Ui, k: u32) -> bool {
        if self.p().places.is_none() {
            return false;
        }
        if k == 1 && !self.p().place_filter.is_empty() {
            self.pm().filter_place(String::new());
            return true;
        }
        if k == 1 {
            if self.p().virtual_location() {
                self.travel(false)
            } else {
                self.dismiss_place();
            }
            return true;
        }
        if k == 111
            && self.picker.is_none()
            && self
                .p()
                .places
                .as_ref()
                .is_some_and(|v| v.key.starts_with("trash:"))
        {
            self.confirm_trash(false, true);
            return true;
        }
        if self.p().places.as_ref().is_some_and(|v| is_home(&v.key)) && !u.alt() && !u.ctrl() {
            if k == 57 && self.picker.is_none() {
                self.command(u, Setting("home-fold"));
                return true;
            }
            if k == 105 || k == 106 {
                self.location(if k == 105 { HOME } else { FAVORITES }.into());
                return true;
            }
        }
        if u.ctrl() || u.alt() {
            return false;
        }
        let network = self
            .p()
            .places
            .as_ref()
            .is_some_and(|v| v.key == "network:///");
        let stride = if network { self.p().stride.max(1) } else { 1 };
        let page = if self.p().places.as_ref().is_some_and(|v| is_home(&v.key)) {
            self.p().page.max(1)
        } else if network {
            self.p().page.max(1) * stride
        } else {
            ((u.height - 208) / 34).max(1) as usize
        };
        let view = self.pm().places.as_mut().unwrap();
        let n = view.items.len();
        match k {
            14 => self.command(u, Back),
            28 | 96 => {
                let i = view.selected;
                self.choose(i)
            }
            105 | 106 if network => {
                view.selected = if k == 105 {
                    view.selected.saturating_sub(1)
                } else {
                    (view.selected + 1).min(n.saturating_sub(1))
                };
                view.scroll = view
                    .scroll
                    .min(view.selected)
                    .max((view.selected + stride).saturating_sub(page))
                    / stride
                    * stride;
            }
            103 | 108 | 104 | 109 | 102 | 107 => {
                view.selected = match k {
                    103 => view.selected.saturating_sub(stride),
                    108 => view.selected + stride,
                    102 => 0,
                    107 => n.saturating_sub(1),
                    104 => view.selected.saturating_sub(page),
                    _ => view.selected + page,
                }
                .min(n.saturating_sub(1));
                view.scroll = view
                    .scroll
                    .min(view.selected)
                    .max((view.selected + stride).saturating_sub(page))
                    / stride
                    * stride;
            }
            _ => return false,
        }
        true
    }
}
impl Pane {
    pub fn filter_place(&mut self, query: String) {
        let Some(v) = self.places.as_mut() else {
            return;
        };
        self.place_filter = query;
        if let Some(all) = self.all_places.take() {
            v.items = all
        }
        if !self.place_filter.is_empty() {
            let pattern = ox_core::search::NamePattern::new(&self.place_filter.to_lowercase());
            let items = std::mem::take(&mut v.items);
            v.items = items
                .iter()
                .filter(|item| pattern.matches(&item.name))
                .cloned()
                .collect();
            self.all_places = Some(items);
        }
        v.scroll = 0;
        v.selected = 0;
        v.note = format!("{} elementos", v.items.len());
    }
    pub fn place_request(&mut self) -> u64 {
        self.place_filter.clear();
        self.all_places = None;
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.request = NEXT.fetch_add(1, Ordering::Relaxed);
        self.request
    }
    pub fn leave_place(&mut self) {
        self.before_history = None;
        self.places = None;
        self.place_filter.clear();
        self.all_places = None;
        self.archive = None;
        self.request = 0
    }
    pub fn title(&self) -> String {
        self.places
            .as_ref()
            .map_or_else(|| ui::label(&self.path), |v| v.title().to_string())
    }
}
impl Locations {
    pub fn title(&self) -> &str {
        match self.key.as_str() {
            "trash:///" => "Papelera",
            "network:///" => "Red",
            HOME | FAVORITES => "Inicio",
            "recent:///" => "Recientes",
            _ => &self.key,
        }
    }
}
impl Browser {
    pub fn history_list(&mut self) {
        let previous = self.p().visit();
        self.pm().place_request();
        self.pm().before_history = Some(previous);
        self.pm().archive = None;
        let p = self.p();
        let items = p
            .history
            .iter()
            .rev()
            .chain(p.ahead.iter().rev())
            .map(visit_entry)
            .collect();
        self.pm().places = Some(Locations {
            key: "Historial".into(),
            items,
            scroll: 0,
            selected: 0,
            note: "Intro para ir · Clic central para abrir en otra pestaña".into(),
        })
    }
}

fn visit_entry(visit: &Visit) -> Place {
    let (uri, name, note) = match visit {
        Visit::Folder(path) => (
            if path == Path::new(computer::PC) {
                computer::PC.into()
            } else {
                uri(path)
            },
            ui::label(path),
            path.display().to_string(),
        ),
        Visit::Location(key) => (
            key.clone(),
            match key.as_str() {
                "trash:///" => "Papelera",
                "network:///" => "Red",
                HOME | FAVORITES => "Inicio",
                "recent:///" => "Recientes",
                _ => key,
            }
            .to_owned(),
            key.clone(),
        ),
        Visit::Archive(key, prefix) => (key.clone(), format!("Archivo · {prefix}"), key.clone()),
        Visit::Search(path, query) => (
            uri(path),
            format!("Buscar: {query}"),
            path.display().to_string(),
        ),
    };
    Place {
        uri,
        name,
        note,
        dir: true,
    }
}
impl Pane {
    pub fn visit(&self) -> Visit {
        if self.places.as_ref().is_some_and(|v| v.key == "Historial")
            && let Some(previous) = &self.before_history
        {
            return previous.clone();
        }
        if let Some((key, prefix)) = &self.archive {
            Visit::Archive(key.clone(), prefix.clone())
        } else if let Some(v) = &self.places
            && v.key.contains("://")
        {
            Visit::Location(v.key.clone())
        } else if !self.query.is_empty() {
            Visit::Search(self.path.clone(), self.query.clone())
        } else {
            Visit::Folder(self.path.clone())
        }
    }
    pub fn virtual_location(&self) -> bool {
        self.archive.is_some() || self.places.as_ref().is_some_and(|v| v.key.contains("://"))
    }
    pub fn record(&mut self, target: &Visit) {
        let old = self.visit();
        if &old != target {
            self.ahead.clear();
            self.history.push(old);
        }
    }
}
