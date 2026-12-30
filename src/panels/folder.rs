// SPDX-License-Identifier: AGPL-3.0-only
//! Folder Options is a transaction. Tab changes keep the draft, Esc discards it.
use super::*;
#[derive(Default, Clone)]
pub(super) struct Draft {
    base: settings::Options,
    options: settings::Options,
    hidden: bool,
    boxes: bool,
    extensions: bool,
    details: bool,
    video: bool,
}
impl Browser {
    fn folder_index(&self) -> usize {
        if self.settings_open() {
            self.settings_origin()
        } else {
            self.active
        }
    }
    pub(super) fn folder_options(&mut self) {
        let tab = &self.tabs[self.folder_index()];
        self.panels.folder = Draft {
            base: self.options.clone(),
            options: self.options.clone(),
            hidden: tab.panes[tab.focus].hidden,
            boxes: self.extra.boxes,
            extensions: !self.extra.hide_ext,
            details: self.details,
            video: self.extra.video,
        };
        self.folder_tab(0)
    }
    pub(super) fn folder_tab(&mut self, index: usize) {
        let d = &self.panels.folder;
        let o = &d.options;
        let mut p = Page::new("Opciones de carpeta");
        p.folder = Some(index);
        let flag = |on| if on { "Sí" } else { "No" };
        match index {
            0 => {
                p.add(
                    "Abrir OpenXplorer en",
                    if o.startup_pc {
                        "Este equipo"
                    } else {
                        "Inicio"
                    },
                    Do::Folder("startup"),
                );
                p.add(
                    "Abrir cada carpeta en",
                    if o.separate {
                        "Otra ventana"
                    } else {
                        "La misma ventana"
                    },
                    Do::Folder("separate"),
                );
                p.add("Abrir elementos", "Doble clic", Do::Info);
                p.add(
                    "Mostrar recientes",
                    flag(!o.hide_recent),
                    Do::Folder("recent"),
                );
                p.add("Historial de navegación", "Borrar…", Do::Folder("history"));
            }
            1 => {
                p.add("Vistas de carpeta", "Aplicar a todas…", Do::Folder("all"));
                p.add(
                    "Vistas de carpeta",
                    "Restablecer todas…",
                    Do::Folder("reset"),
                );
                for (name, flagged, key) in [
                    ("Mostrar archivos ocultos", d.hidden, "hidden"),
                    ("Mostrar extensiones", d.extensions, "extensions"),
                    ("Casillas de selección", d.boxes, "boxes"),
                    ("Panel de detalles", d.details, "details"),
                    ("Vistas previas de vídeo", d.video, "video"),
                    ("Mostrar ruta completa", o.full_path, "path"),
                    ("Recordar vistas", !o.no_views, "views"),
                    ("Mostrar miniaturas", !o.no_images, "images"),
                ] {
                    p.add(name, flag(flagged), Do::Folder(key));
                }
            }
            _ => {
                p.add(
                    "Buscar en el contenido",
                    flag(o.search_contents),
                    Do::Folder("contents"),
                );
                p.add(
                    "Buscar en subcarpetas",
                    flag(!o.shallow),
                    Do::Folder("recursive"),
                );
                p.add(
                    "Al escribir",
                    if o.type_search {
                        "Iniciar búsqueda"
                    } else {
                        "Seleccionar elemento"
                    },
                    Do::Folder("typing"),
                );
            }
        }
        p.add(
            "Valores predeterminados",
            "Solo esta pestaña",
            Do::Folder("defaults"),
        );
        self.show_page(p)
    }
    pub(super) fn folder_change(&mut self, tab: usize, action: &str, row: usize, h: i32) {
        if matches!(action, "history" | "all" | "reset") {
            let title = match action {
                "history" => "¿Borrar el historial de esta ventana?",
                "all" => "¿Aplicar esta vista a todas las carpetas?",
                _ => "¿Restablecer todas las vistas?",
            };
            let mut page = Page::new(title);
            page.item("Cancelar", Cancel);
            page.add("Confirmar", "", Do::FolderConfirm(tab, action.to_string()));
            if let Some(prev) = self.panels.page.take() {
                self.panels.back.push(prev)
            }
            self.show_page(page);
            return;
        }
        let d = &mut self.panels.folder;
        let o = &mut d.options;
        match action {
            "startup" => o.startup_pc = !o.startup_pc,
            "separate" => o.separate = !o.separate,
            "recent" => o.hide_recent = !o.hide_recent,
            "hidden" => d.hidden = !d.hidden,
            "boxes" => d.boxes = !d.boxes,
            "extensions" => d.extensions = !d.extensions,
            "details" => d.details = !d.details,
            "video" => d.video = !d.video,
            "path" => o.full_path = !o.full_path,
            "views" => o.no_views = !o.no_views,
            "images" => o.no_images = !o.no_images,
            "contents" => o.search_contents = !o.search_contents,
            "recursive" => o.shallow = !o.shallow,
            "typing" => o.type_search = !o.type_search,
            "defaults" => match tab {
                0 => {
                    o.startup_pc = false;
                    o.separate = false;
                    o.hide_recent = false
                }
                1 => {
                    d.hidden = false;
                    d.extensions = true;
                    d.boxes = false;
                    d.details = false;
                    d.video = false;
                    o.full_path = false;
                    o.no_views = false;
                    o.no_images = false
                }
                _ => {
                    o.search_contents = false;
                    o.shallow = false;
                    o.type_search = false
                }
            },
            _ => return,
        }
        self.folder_tab(tab);
        if let Some(p) = &mut self.panels.page {
            p.focus(row, h)
        }
    }
    pub(super) fn folder_confirm(&mut self, tab: usize, action: &str) -> Result<(), String> {
        self.panels.back.pop();
        if action == "history" {
            for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
                pane.history.clear();
                pane.ahead.clear();
            }
            self.extra.closed.clear()
        } else {
            let t = &self.tabs[self.folder_index()];
            let p = &t.panes[t.focus];
            let mut prefs: workspace::Choices = read("view.json");
            prefs.default_view = if action == "all" {
                if p.machine.is_some() || p.places.is_some() || !p.query.is_empty() {
                    return Err("Abre una carpeta local antes de aplicar la vista".into());
                }
                Some((p.view, p.sort, p.rev, p.hidden, p.grouped))
            } else {
                None
            };
            prefs.folders.clear();
            prefs.grouped.clear();
            save("view.json", &prefs).map_err(|e| e.to_string())?;
            let (view, sort, rev, hidden, grouped) =
                prefs
                    .default_view
                    .unwrap_or((View::Details, Sort::Name, false, false, false));
            for p in self
                .tabs
                .iter_mut()
                .filter(|t| !t.settings)
                .flat_map(|t| &mut t.panes)
                .filter(|p| p.machine.is_none())
            {
                p.view = view;
                p.sort = sort;
                p.rev = rev;
                p.hidden = hidden;
                p.grouped = grouped;
                p.load(&self.bus);
            }
            self.panels.folder.hidden = hidden;
        }
        self.folder_tab(tab);
        Ok(())
    }
    pub(super) fn folder_apply(&mut self, close: bool) {
        let d = self.panels.folder.clone();
        self.options = match d.options.commit(&d.base, &config()) {
            Ok(options) => options,
            Err(e) => {
                self.show_page(Page::notice("No se pudo guardar", e.to_string()));
                return;
            }
        };
        self.panels.folder.base = self.options.clone();
        self.panels.folder.options = self.options.clone();
        self.extra.boxes = d.boxes;
        self.extra.hide_ext = !d.extensions;
        self.details = d.details;
        self.extra.video = d.video;
        let prev = self.active;
        self.active = self.folder_index();
        let bus = self.bus.clone();
        if self.p().machine.is_none() && (self.p().hidden != d.hidden || !self.p().query.is_empty())
        {
            self.pm().hidden = d.hidden;
            self.pm().load(&bus)
        }
        self.write_view(self.p().machine.is_none());
        self.active = prev;
        if close {
            self.cancel_page()
        } else {
            self.status = "Opciones guardadas".into()
        }
    }
}
