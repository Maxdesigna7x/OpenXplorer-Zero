// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub const CATEGORIES: [(&str, &str, &str, u32); 8] = [
    ("General", "settings", "Inicio, ventanas y pestañas", 0x5ca8ee),
    (
        "Apariencia",
        "paint-brush",
        "Tema, tamaño de texto y distribución",
        0xa855f7,
    ),
    (
        "Archivos y carpetas",
        "folder",
        "Vistas, selección y vistas previas",
        0xeab308,
    ),
    (
        "ZIP y comprimidos",
        "folder-zip",
        "Apertura y compresión",
        0xf97316,
    ),
    (
        "Confirmaciones",
        "shield-lock",
        "Avisos antes de cambiar archivos o cerrar",
        0xef4444,
    ),
    (
        "Búsqueda",
        "search",
        "Índice local y búsquedas guardadas",
        0x3b82f6,
    ),
    (
        "Apps predeterminadas",
        "apps",
        "Aplicaciones que usa el escritorio",
        0x22c55e,
    ),
    ("Acerca de", "info", "Versión, licencia y ayuda", 0x9ca3af),
];
pub use ox_core::browser::profile::Options;
#[derive(Default)]
pub struct Page {
    pub category: usize,
    pub scroll: usize,
    pub appearance_scroll: i32,
    pub focus: Option<usize>,
    pub query: String,
    pub searching: bool,
    pub defaults: Vec<(String, String, &'static str)>,
}
pub struct RowOption {
    pub category: usize,
    pub group: &'static str,
    pub title: String,
    pub value: String,
    pub action: Cmd,
}
impl Browser {
    pub fn settings_open(&self) -> bool {
        self.tabs[self.active].settings
    }
    pub fn settings_origin(&self) -> usize {
        self.tabs
            .iter()
            .position(|t| t.origin)
            .or_else(|| self.tabs.iter().position(|t| !t.settings))
            .unwrap_or(self.active)
    }
    pub fn settings_tab(&mut self) {
        if self.picker.is_some() {
            return;
        }
        self.menu = None;
        self.edit = None;

        self.status.clear();
        self.extra.band = None;
        self.drag = None;
        if self.settings_open() {
            return;
        }
        let path = if self.p().machine.is_some() {
            self.home.clone()
        } else {
            self.p().path.clone()
        };
        for (i, t) in self.tabs.iter_mut().enumerate() {
            t.origin = i == self.active
        }
        if let Some(i) = self.tabs.iter().position(|t| t.settings) {
            self.active = i;
            self.pm().path = path;
        } else {
            self.tabs.push(Tab {
                settings: true,
                origin: false,
                focus: 0,
                panes: vec![Pane::new(path)],
            });
            self.active = self.tabs.len() - 1;
            self.settings = Page::default();
        }
        self.read_defaults();
    }
    pub fn read_defaults(&mut self) {
        self.settings.defaults = [
            ("Carpetas", "inode/directory"),
            ("Enlaces SMB", "x-scheme-handler/smb"),
            ("Archivos ZIP", "application/zip"),
            ("Archivos TAR", "application/x-tar"),
            ("Navegador", "x-scheme-handler/https"),
        ]
        .into_iter()
        .map(|(title, mime)| {
            (
                title.into(),
                ox_core::browser::desktop::default_name(mime)
                    .unwrap_or_else(|| "Sin asignar".into()),
                mime,
            )
        })
        .collect();
    }
    pub fn return_files(&mut self) {
        let origin = self.settings_origin();
        let now = self.active;
        if origin == now {
            self.tabs[now].settings = false;
            let bus = self.bus.clone();
            self.pm().apply_view();
            self.pm().load(&bus)
        } else {
            self.tabs.remove(now);
            self.active = origin - usize::from(origin > now);
        }
        self.edit = None;
        self.menu = None;
        self.status.clear();
    }
    pub fn compression_level(&self) -> u32 {
        [6, 9, 1][self.options.level % 3]
    }
    pub fn text_size_pct(&self) -> u32 {
        if self.options.text_size >= 80 {
            self.options.text_size.clamp(80, 200)
        } else {
            100
        }
    }
    pub fn options_list(&self) -> Vec<RowOption> {
        let mut rows = vec![];
        let query = self.settings.query.trim().to_lowercase();
        let mut add = |category: usize, group: &'static str, title: &str, value: &str, action: Cmd| {
            if if query.is_empty() {
                category == self.settings.category
            } else {
                let text = format!("{} {title} {value}", CATEGORIES[category].0).to_lowercase();
                query.split_whitespace().all(|word| text.contains(word))
            } {
                rows.push(RowOption {
                    category,
                    group,
                    title: title.into(),
                    value: value.into(),
                    action,
                })
            }
        };
        let yes = |b| if b { "Activado" } else { "Desactivado" };
        let o = &self.options;
        let t = &self.tabs[self.settings_origin()];
        let p = &t.panes[t.focus];
        add(
            0,
            "Inicio",
            "Abrir al iniciar",
            if o.startup_pc {
                "Este equipo"
            } else {
                "Inicio"
            },
            Setting("startup"),
        );
        add(
            0,
            "Inicio",
            "Abrir Acceso rápido en Inicio",
            yes(o.home_quick),
            Setting("home-quick"),
        );
        add(
            0,
            "Inicio",
            "Reabrir mis pestañas al iniciar OpenXplorer",
            yes(self.extra.session),
            SessionAuto,
        );
        add(
            0,
            "Inicio",
            "Mantener OpenXplorer preparado",
            yes(o.stay_ready),
            Setting("stay-ready"),
        );
        add(
            0,
            "Ventanas y pestañas",
            "Nuevas pestañas se abren",
            if o.after {
                "Tras la actual"
            } else {
                "Al final"
            },
            Setting("after"),
        );
        add(
            0,
            "Ventanas y pestañas",
            "Carpetas de otras apps en nueva ventana",
            yes(o.external_new_window),
            Setting("external-new-window"),
        );
        add(
            0,
            "Ventanas y pestañas",
            "Abrir ventanas nuevas en vista dividida",
            yes(o.split),
            Setting("split"),
        );
        add(
            0,
            "Ventanas y pestañas",
            "La tecla Tab cambia entre paneles divididos",
            yes(o.tab_switches_split.unwrap_or(true)),
            Setting("tab-switches-split"),
        );
        add(
            0,
            "Barra de direcciones",
            "Mostrar la ruta completa",
            yes(o.full_path),
            Setting("path"),
        );
        add(
            0,
            "Barra de direcciones",
            "Mostrar la ruta completa en la barra de título",
            yes(o.full_path_in_title),
            Setting("full-path-title"),
        );
        add(
            0,
            "Barra de direcciones",
            "Barra de direcciones editable en ventanas nuevas",
            yes(o.editable_location),
            Setting("editable-location"),
        );
        add(0, "Sesión y accesos", "Nueva ventana", "Ctrl+N", NewWindow);
        add(0, "Sesión y accesos", "Guardar sesión", "Ctrl+Mayús+S", SaveSession);
        add(0, "Sesión y accesos", "Restaurar sesión guardada", "Abrir", RestoreSession);
        add(0, "Sesión y accesos", "Red y unidades", "Administrar", Advanced("network"));
        add(0, "Sesión y accesos", "Favoritos", "Administrar", Advanced("favorites"));
        add(
            0,
            "Sesión y accesos",
            "Atajos del teclado",
            "F1",
            Advanced("keyboard-shortcuts"),
        );
        add(
            1,
            "Tema",
            "Tema",
            if self.light { "Claro" } else { "Oscuro" },
            Theme,
        );
        add(1, "Tema", "Alto contraste", yes(self.extra.contrast), Contrast);
        add(
            1,
            "Tema",
            "Tamaño de texto",
            &format!("{} %", self.text_size_pct()),
            Setting("zoom"),
        );
        const FOLDER_COLORS: [&str; 9] = [
            "Amarillo",
            "Azul",
            "Verde",
            "Rojo",
            "Naranja",
            "Morado",
            "Blanco",
            "Gris",
            "Oscuro",
        ];
        add(
            1,
            "Iconos y carpetas",
            "Color de carpetas",
            FOLDER_COLORS[self.extra.folder_color % FOLDER_COLORS.len()],
            Setting("folder-color"),
        );
        add(
            1,
            "Diseño personalizado",
            "Espaciado de cuadrícula (gap)",
            &format!(
                "{} px",
                if self.extra.grid_gap > 0 {
                    self.extra.grid_gap
                } else {
                    10
                }
            ),
            Setting("grid-gap"),
        );
        add(
            1,
            "Diseño personalizado",
            "Relleno de cuadrícula (padding)",
            &format!(
                "{} px",
                if self.extra.grid_padding > 0 {
                    self.extra.grid_padding
                } else {
                    10
                }
            ),
            Setting("grid-padding"),
        );
        add(
            1,
            "Diseño personalizado",
            "Radio de esquinas (corner radius)",
            &format!(
                "{} px",
                if self.extra.corner_radius > 0 {
                    self.extra.corner_radius
                } else {
                    10
                }
            ),
            Setting("corner-radius"),
        );
        add(
            1,
            "Distribución",
            "Ancho del panel lateral",
            ["Automático", "Estrecho", "Ancho", "Oculto"][o.sidebar % 4],
            Setting("sidebar"),
        );
        add(1, "Distribución", "Árbol de carpetas", yes(self.extra.tree), Tree);
        add(
            1,
            "Distribución",
            "Menú clásico con Mayús+F10",
            yes(o.classic),
            Setting("classic"),
        );
        add(
            1,
            "Distribución",
            "Acciones del menú contextual",
            "Administrar",
            Advanced("manage-service-actions"),
        );
        add(
            2,
            "Vistas de carpeta",
            "Recordar la vista de cada carpeta",
            yes(!o.no_views),
            Setting("views"),
        );
        add(
            2,
            "Vistas de carpeta",
            "Precargar carpetas al pasar el cursor",
            yes(o.preload_folders),
            Setting("preload-folders"),
        );
        add(2, "Vistas de carpeta", "Mostrar archivos ocultos", yes(p.hidden), Hidden);
        add(
            2,
            "Vistas de carpeta",
            "Mostrar extensiones de archivo",
            yes(!self.extra.hide_ext),
            ToggleExt,
        );
        add(2, "Vistas de carpeta", "Panel de detalles", yes(self.details), Details);
        add(
            2,
            "Vistas de carpeta",
            "Mostrar barra de estado",
            yes(o.show_status_bar.unwrap_or(true)),
            Setting("show-status-bar"),
        );
        add(
            2,
            "Detalles y selección",
            "Fechas relativas (Hoy, Ayer)",
            yes(o.relative_dates.unwrap_or(true)),
            Setting("relative-dates"),
        );
        add(
            2,
            "Detalles y selección",
            "Mostrar número de elementos en carpetas",
            yes(o.count_folder_items),
            Setting("count-folder-items"),
        );
        add(
            2,
            "Detalles y selección",
            "Carpetas expandibles en Detalles",
            yes(o.expandable_folders),
            Setting("expandable-folders"),
        );
        add(
            2,
            "Detalles y selección",
            "Activar elementos con un solo clic",
            yes(o.single_click),
            Setting("single-click"),
        );
        add(
            2,
            "Detalles y selección",
            "Casillas de selección de elementos",
            yes(self.extra.boxes),
            ToggleBoxes,
        );
        add(
            2,
            "Detalles y selección",
            "Mostrar casillas solo al mantener Ctrl",
            yes(o.ctrl_boxes),
            Setting("ctrl-boxes"),
        );
        add(
            2,
            "Detalles y selección",
            "Permisos en formato octal (0755)",
            yes(o.perm_octal),
            Setting("perm-octal"),
        );
        add(
            2,
            "Detalles y selección",
            "Columnas de detalles",
            "Elegir",
            Advanced("choose-details"),
        );
        add(
            2,
            "Detalles y selección",
            "Opciones de carpeta",
            "Abrir",
            Advanced("folder-options"),
        );
        add(
            2,
            "Detalles y selección",
            "Versiones anteriores",
            "Fuentes",
            Advanced("sources"),
        );
        add(
            2,
            "Copiar, mover y portapapeles",
            "Al reemplazar, mover el anterior a la Papelera",
            yes(o.recycle_replaced),
            Setting("recycle-replaced"),
        );
        add(
            2,
            "Copiar, mover y portapapeles",
            "Pegar imágenes del portapapeles como archivos",
            yes(o.paste_images.unwrap_or(true)),
            Setting("paste-images"),
        );
        add(
            2,
            "Copiar, mover y portapapeles",
            "Copiar también las rutas como texto",
            yes(o.copy_paths_text),
            Setting("copy-paths-text"),
        );
        add(
            2,
            "Vistas previas y miniaturas",
            "Previsualizar imágenes",
            yes(!o.no_images),
            Setting("images"),
        );
        add(
            2,
            "Vistas previas y miniaturas",
            "Previsualizar vídeos",
            yes(self.extra.video),
            ToggleVideo,
        );
        add(
            2,
            "Vistas previas y miniaturas",
            "Previsualizar texto y documentos",
            yes(!o.no_text),
            Setting("text"),
        );
        add(
            2,
            "Vistas previas y miniaturas",
            "También en carpetas de red",
            yes(o.network_previews),
            Setting("network-previews"),
        );
        add(
            2,
            "Vistas previas y miniaturas",
            "Omitir vistas previas mayores de 50 MB",
            yes(o.skip_large_previews.unwrap_or(true)),
            Setting("skip-large-previews"),
        );
        add(
            3,
            "Abrir y comprimir",
            "Abrir comprimidos como carpetas",
            yes(!o.external_archives),
            Setting("archives"),
        );
        add(
            3,
            "Abrir y comprimir",
            "Al hacer doble clic en un ZIP",
            if o.zip_popup {
                "En nueva pestaña"
            } else {
                "Como carpeta"
            },
            Setting("zip-popup"),
        );
        add(
            3,
            "Abrir y comprimir",
            "Nivel de compresión ZIP",
            ["Normal", "Máxima", "Rápida"][o.level % 3],
            Setting("level"),
        );
        add(
            4,
            "Preguntar antes de…",
            "Mover elementos a la Papelera",
            yes(!o.skip_trash),
            Setting("trash"),
        );
        add(
            4,
            "Preguntar antes de…",
            "Eliminar permanentemente",
            yes(o.confirm_delete.unwrap_or(true)),
            Setting("confirm-delete"),
        );
        add(
            4,
            "Preguntar antes de…",
            "Vaciar la Papelera",
            yes(o.confirm_empty_trash.unwrap_or(true)),
            Setting("confirm-empty-trash"),
        );
        add(
            4,
            "Preguntar antes de…",
            "Cerrar una ventana con varias pestañas",
            yes(o.confirm_close),
            Setting("close"),
        );
        add(
            4,
            "Preguntar antes de…",
            "Ejecutar programas y scripts",
            yes(o.confirm_run_programs.unwrap_or(true)),
            Setting("confirm-run-programs"),
        );
        add(
            5,
            "Resultados de búsqueda",
            "Mostrar barra de filtros de búsqueda",
            yes(o.show_filter_bar.unwrap_or(true)),
            Setting("show-filter-bar"),
        );
        add(
            5,
            "Índice local",
            "Carpeta de búsqueda",
            &self.p().path.display().to_string(),
            Files,
        );
        add(
            5,
            "Índice local",
            if self.indexing.is_some() {
                "Detener indexación"
            } else {
                "Indexar esta carpeta"
            },
            "Ctrl+Mayús+I",
            Index,
        );
        add(
            5,
            "Índice local",
            "Añadir una carpeta al índice",
            "Elegir ruta",
            Advanced("add-index"),
        );
        add(
            5,
            "Índice local",
            "Indexar carpetas fijadas automáticamente",
            yes(o.index_pinned),
            Setting("index-pinned"),
        );
        add(
            5,
            "Índice local",
            "Indexar carpetas frecuentes (experimental)",
            yes(o.index_frequent),
            Setting("index-frequent"),
        );
        add(
            5,
            "Índice local",
            "Actualizar automáticamente el índice",
            yes(o.watch_index),
            Setting("watch-index"),
        );
        add(
            5,
            "Índice local",
            "Comprobar ubicaciones de red",
            ["1 minuto", "5 minutos", "30 segundos"][o.network_delay % 3],
            Setting("network-delay"),
        );
        add(5, "Consultas y carpetas", "Consultar índice", "Ctrl+Mayús+F", Begin(Edit::Indexed));
        add(5, "Consultas y carpetas", "Búsquedas guardadas", "Abrir", SavedSearches);
        add(
            5,
            "Consultas y carpetas",
            "Carpetas indexadas",
            "Administrar",
            Advanced("search-settings"),
        );
        for (label, name, mime) in &self.settings.defaults {
            add(6, "Aplicaciones del escritorio", label, name, Associate(mime))
        }
        add(
            6,
            "Integración",
            "Gestor de archivos y selector",
            "Información",
            Setting("integration"),
        );
        add(
            7,
            "Compilación",
            "OpenXplorer Zero",
            env!("CARGO_PKG_VERSION"),
            Advanced("about"),
        );
        add(7, "Compilación", "Interfaz", "Rust · Wayland (sin GTK)", Advanced("about"));
        add(7, "Compilación", "Licencia", "AGPL-3.0-only", Advanced("about"));
        add(7, "Ayuda", "Atajos del teclado", "F1", Advanced("keyboard-shortcuts"));
        add(7, "Ayuda", "Diagnóstico de entorno", "Ver", Setting("diagnose"));
        rows
    }
    pub fn option_action(&mut self, u: &mut Ui, a: Cmd) {
        match a {
            SetTheme(light) => {
                if self.light != light {
                    self.light = light;
                    let _ = ox_core::browser::profile::Marker::Light.set(&config(), self.light);
                }
            }
            SetFolderColor(idx) => {
                let before = self.options.clone();
                self.options.folder_color = idx % 9;
                self.extra.folder_color = self.options.folder_color;
                self.thumbs.clear();
                self.extra.theme_icons.clear();
                if let Ok(new) = self.options.commit(&before, &config()) {
                    self.options = new;
                }
            }
            SetIconTheme(idx) => {
                let before = self.options.clone();
                self.options.icon_theme = idx % 4;
                self.extra.theme_icons.clear();
                self.thumbs.clear();
                if let Ok(new) = self.options.commit(&before, &config()) {
                    self.options = new;
                }
            }
            SetFolderPreview(mode) => {
                let before = self.options.clone();
                self.options.folder_preview = mode % 3;
                self.thumbs.clear();
                if let Ok(new) = self.options.commit(&before, &config()) {
                    self.options = new;
                }
            }
            SetStartupPc(val) => {
                let before = self.options.clone();
                self.options.startup_pc = val;
                if let Ok(new) = self.options.commit(&before, &config()) {
                    self.options = new;
                }
            }
            SetLayout(which, val) => {
                let before = self.options.clone();
                match which {
                    0 => {
                        self.options.grid_gap = val.clamp(0, 32);
                        self.extra.grid_gap = self.options.grid_gap;
                    }
                    1 => {
                        self.options.grid_padding = val.clamp(0, 32);
                        self.extra.grid_padding = self.options.grid_padding;
                    }
                    2 => {
                        self.options.corner_radius = val.clamp(0, 20);
                        self.extra.corner_radius = self.options.corner_radius;
                    }
                    3 => {
                        let v = if val == 0 {
                            100
                        } else {
                            val.clamp(80, 200) as u32
                        };
                        self.options.text_size = v;
                    }
                    _ => return,
                }
                if let Ok(new) = self.options.commit(&before, &config()) {
                    self.options = new;
                }
            }
            Setting(key) => {
                let before = self.options.clone();
                let o = &mut self.options;
                match key {
                    "startup" => o.startup_pc = !o.startup_pc,
                    "home-quick" => o.home_quick = !o.home_quick,
                    "stay-ready" => o.stay_ready = !o.stay_ready,
                    "external-new-window" => o.external_new_window = !o.external_new_window,
                    "tab-switches-split" => {
                        o.tab_switches_split = Some(!o.tab_switches_split.unwrap_or(true))
                    }
                    "full-path-title" => o.full_path_in_title = !o.full_path_in_title,
                    "editable-location" => o.editable_location = !o.editable_location,
                    "desktop-font" => o.desktop_font = Some(!o.desktop_font.unwrap_or(true)),
                    "compact-density" => o.compact_density = !o.compact_density,
                    "hide-expand-arrows" => o.hide_expand_arrows = !o.hide_expand_arrows,
                    "menu-style" => o.menu_style = (o.menu_style + 1) % 2,
                    "reset-widths" => {
                        o.side_width = 0;
                        o.col_date_w = 0;
                        o.col_type_w = 0;
                        o.col_size_w = 0;
                        self.extra.side_width = 0;
                        self.extra.details_width = 0;
                        self.status = "Anchos de barra lateral y columnas restablecidos.".into();
                    }
                    "preload-folders" => o.preload_folders = !o.preload_folders,
                    "show-status-bar" => {
                        o.show_status_bar = Some(!o.show_status_bar.unwrap_or(true))
                    }
                    "relative-dates" => {
                        o.relative_dates = Some(!o.relative_dates.unwrap_or(true))
                    }
                    "count-folder-items" => o.count_folder_items = !o.count_folder_items,
                    "expandable-folders" => o.expandable_folders = !o.expandable_folders,
                    "single-click" => o.single_click = !o.single_click,
                    "perm-octal" => o.perm_octal = !o.perm_octal,
                    "recycle-replaced" => o.recycle_replaced = !o.recycle_replaced,
                    "paste-images" => o.paste_images = Some(!o.paste_images.unwrap_or(true)),
                    "copy-paths-text" => o.copy_paths_text = !o.copy_paths_text,
                    "skip-large-previews" => {
                        o.skip_large_previews = Some(!o.skip_large_previews.unwrap_or(true))
                    }
                    "zip-popup" => o.zip_popup = !o.zip_popup,
                    "confirm-delete" => {
                        o.confirm_delete = Some(!o.confirm_delete.unwrap_or(true))
                    }
                    "confirm-empty-trash" => {
                        o.confirm_empty_trash = Some(!o.confirm_empty_trash.unwrap_or(true))
                    }
                    "confirm-run-programs" => {
                        o.confirm_run_programs = Some(!o.confirm_run_programs.unwrap_or(true))
                    }
                    "show-filter-bar" => {
                        o.show_filter_bar = Some(!o.show_filter_bar.unwrap_or(true))
                    }
                    "index-pinned" => o.index_pinned = !o.index_pinned,
                    "index-frequent" => o.index_frequent = !o.index_frequent,
                    "diagnose" => {
                        let theme = ox_core::browser::icon_theme::detect_system_icon_theme();
                        let msg = format!(
                            "OpenXplorer Zero {} · Rust/Wayland (sin GTK) · Tema de iconos: {} · Escala de texto: {} %",
                            env!("CARGO_PKG_VERSION"),
                            theme,
                            if o.text_size >= 80 { o.text_size } else { 100 }
                        );
                        self.show_page(panels::Page::notice("Diagnóstico de entorno", &msg));
                        return;
                    }
                    "watch-index" => o.watch_index = !o.watch_index,
                    "network-delay" => o.network_delay = (o.network_delay % 3 + 1) % 3,
                    "home-fold" => o.home_fold = !o.home_fold,
                    "after" => o.after = !o.after,
                    "split" => o.split = !o.split,
                    "path" => o.full_path = !o.full_path,
                    "zoom" => {
                        let cur = if o.text_size >= 80 {
                            o.text_size.clamp(80, 200)
                        } else {
                            100
                        };
                        let levels = ox_core::settings::TEXT_SIZES;
                        let next = levels
                            .iter()
                            .copied()
                            .find(|&v| v > cur)
                            .unwrap_or(levels[0]);
                        o.text_size = next;
                    }
                    "folder-color" => {
                        o.folder_color = (o.folder_color + 1) % 9;
                        self.extra.folder_color = o.folder_color;
                    }
                    "blue-selection" => {
                        let cur = o.blue_selection.unwrap_or(true);
                        o.blue_selection = Some(!cur);
                    }
                    "grid-gap" => {
                        let cur = if o.grid_gap > 0 { o.grid_gap } else { 10 };
                        o.grid_gap = match cur {
                            6 => 10,
                            10 => 14,
                            14 => 18,
                            18 => 24,
                            _ => 6,
                        };
                        self.extra.grid_gap = o.grid_gap;
                    }
                    "grid-padding" => {
                        let cur = if o.grid_padding > 0 { o.grid_padding } else { 12 };
                        o.grid_padding = match cur {
                            6 => 10,
                            10 => 12,
                            12 => 16,
                            16 => 22,
                            _ => 6,
                        };
                        self.extra.grid_padding = o.grid_padding;
                    }
                    "corner-radius" => {
                        let cur = if o.corner_radius > 0 { o.corner_radius } else { 10 };
                        o.corner_radius = match cur {
                            4 => 8,
                            8 => 10,
                            10 => 14,
                            14 => 18,
                            _ => 4,
                        };
                        self.extra.corner_radius = o.corner_radius;
                    }
                    "sidebar" => o.sidebar = (o.sidebar % 4 + 1) % 4,
                    "classic" => o.classic = !o.classic,
                    "views" => o.no_views = !o.no_views,
                    "ctrl-boxes" => o.ctrl_boxes = !o.ctrl_boxes,
                    "images" => o.no_images = !o.no_images,
                    "network-previews" => o.network_previews = !o.network_previews,
                    "text" => o.no_text = !o.no_text,
                    "archives" => o.external_archives = !o.external_archives,
                    "level" => o.level = (o.level % 3 + 1) % 3,
                    "trash" => o.skip_trash = !o.skip_trash,
                    "close" => o.confirm_close = !o.confirm_close,
                    "integration" => {
                        self.show_page(panels::Page::notice(
                            "Integración local",
                            "--file-manager y --chooser activan los servicios de sesión.",
                        ));
                        return;
                    }
                    "always" => {
                        self.status = "El borrado permanente requiere confirmación.".into();
                        return;
                    }
                    _ => return,
                }
                match o.commit(&before, &config()) {
                    Ok(new) => {
                        *o = new;
                        self.sync_watcher()
                    }
                    Err(e) => {
                        *o = before;
                        self.status = e.to_string()
                    }
                }
            }
            Hidden | Tree | Index => {
                let prev = self.active;
                self.active = self.settings_origin();
                self.command(u, a);
                self.active = prev;
            }
            Begin(Edit::Indexed) | SavedSearches => {
                self.return_files();
                self.command(u, a)
            }
            _ => self.command(u, a),
        }
    }
    pub fn settings_rows(h: i32) -> usize {
        ((h - 170) / 54).max(1) as usize
    }
    pub fn settings_key(&mut self, u: &mut Ui, k: u32, text: &str) -> bool {
        if !self.settings_open() {
            return false;
        }
        if u.ctrl() && k == 33 {
            self.command(u, SettingsSearch);
            return true;
        }
        if u.ctrl() || u.alt() {
            return false;
        }
        let count = self.options_list().len();
        let page = Self::settings_rows(u.height);
        let state = &mut self.settings;
        if state.searching {
            match k {
                1 => {
                    state.query.clear();
                    state.searching = false
                }
                28 | 96 | 15 => {
                    state.searching = false;
                    state.focus = Some(0)
                }
                14 => {
                    state.query.pop();
                }
                _ => state
                    .query
                    .extend(text.chars().filter(|c| !c.is_control()).take(128)),
            }
            state.scroll = 0;
            return true;
        }
        if k == 1 {
            if !state.query.is_empty() {
                state.query.clear();
                state.focus = None;
                state.scroll = 0
            } else {
                self.return_files()
            }
            return true;
        }
        if k == 15 || k == 105 || k == 106 {
            state.focus = if k == 105 || (k == 15 && state.focus.is_some()) {
                None
            } else {
                Some(state.scroll)
            };
            return true;
        }
        if let Some(i) = state.focus {
            let next = match k {
                103 => i.saturating_sub(1),
                108 => i + 1,
                102 => 0,
                107 => count.saturating_sub(1),
                104 => i.saturating_sub(page),
                109 => i + page,
                28 | 96 | 57 => {
                    self.command(u, OptionRow(i));
                    return true;
                }
                _ => return true,
            }
            .min(count.saturating_sub(1));
            state.focus = Some(next);
            state.scroll = state.scroll.min(next).max((next + 1).saturating_sub(page))
        } else {
            let category = match k {
                103 => state.category.saturating_sub(1),
                108 => (state.category + 1).min(7),
                102 => 0,
                107 => 7,
                28 | 96 | 57 => {
                    state.focus = Some(0);
                    return true;
                }
                _ => return true,
            };
            self.command(u, Category(category))
        }
        true
    }
}
