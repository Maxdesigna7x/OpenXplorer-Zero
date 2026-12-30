// SPDX-License-Identifier: AGPL-3.0-only
//! Panels share the surface and input queue of the active Wayland window.
mod folder;
use super::*;
use ox_core::{
    browser::{
        operation::{WorkerAnswer, WorkerQuestion},
        security_model::{self, SET_GID, SET_UID, STICKY},
    },
    checksums::{ChecksumKind, compute},
    location::ItemKind,
    ops::{ItemFacts, Resolution},
    permissions::PermissionClass,
    transfer::{Cancellation, FailureAnswer, UnstorableAnswer, UnstorableReason},
};
use std::os::unix::fs::MetadataExt;
use ui::label;
use workspace::{read, save};

#[derive(Default)]
pub struct State {
    folder: folder::Draft,
    pub pending: Option<String>,
    pub page: Option<Page>,
    pub serial: u64,
    cancel: Option<Cancellation>,
    back: Vec<Page>,
    files: Vec<PathBuf>,
    target: PathBuf,
    level: u32,
    transfer: Option<Job>,
    restore_version: Option<PathBuf>,
    recursive_perms: bool,
    worker_reply: Option<(u8, mpsc::SyncSender<WorkerAnswer>)>,
}
pub struct Page {
    pub folder: Option<usize>,
    pub title: String,
    pub rows: Vec<Line>,
    pub index: usize,
    pub scroll: usize,
    pub hint: String,
}
pub struct Line {
    pub name: String,
    pub value: String,
    act: Do,
}
impl Line {
    pub fn active(&self) -> bool {
        !matches!(self.act, Do::Info)
    }
}
enum Do {
    Folder(&'static str),
    FolderConfirm(usize, String),
    Conflict(ConflictPolicy, bool),
    Review(Option<Resolution>),
    RestoreVersion(String),
    ForgetSource(String, bool),
    Trash(Vec<String>, bool),
    Release(String, bool),
    Info,
    Choice(usize, String),
    Run(Cmd),
    Sub(&'static str),
    Form(&'static str, String),
    Set(Cmd, &'static str),
    Copy(String),
    Associate(&'static str, String, bool),
    App(String, bool),
    Service(String, bool),
    Launch(String),
    Open(String),
    Calc(Option<ChecksumKind>),
    Mail,
    Mount(String),
    Forget(String),
    RemoveRoot(String, bool),
    Level(u32),
    Visit(PathBuf),
    ToggleRecursivePerms,
    ResetCustomIcon,
    Answer(WorkerAnswer),
    MountChoice(Option<usize>),
}
impl Page {
    fn new(title: impl Into<String>) -> Self {
        Self {
            folder: None,
            title: title.into(),
            rows: vec![],
            index: 0,
            scroll: 0,
            hint: "↑ ↓  Seleccionar     Intro  Aceptar     Esc  Volver".into(),
        }
    }
    fn add(&mut self, name: impl Into<String>, value: impl Into<String>, act: Do) {
        self.rows.push(Line {
            name: name.into(),
            value: value.into(),
            act,
        })
    }
    fn item(&mut self, name: &str, cmd: Cmd) {
        self.add(name, "", Do::Run(cmd))
    }
    fn link(&mut self, name: &str, id: &'static str) {
        self.add(name, "", Do::Sub(id))
    }
    fn setting(&mut self, key: &'static str, name: &str, on: bool, cmd: Cmd) {
        self.add(name, if on { "Sí" } else { "No" }, Do::Set(cmd, key))
    }
    pub fn notice(title: &str, text: impl Into<String>) -> Self {
        let mut page = Self::new(title);
        let text = text.into();
        for line in text.lines() {
            let chars: Vec<_> = line.chars().collect();
            for chunk in chars.chunks(60) {
                page.add(chunk.iter().collect::<String>(), "", Do::Info)
            }
        }
        page.add("Copiar texto", "", Do::Copy(text));
        page
    }
    pub fn visible(&self, h: i32) -> usize {
        self.rows
            .len()
            .min(((h - 142 - if self.folder.is_some() { 42 } else { 0 }) / 40).max(1) as usize)
    }
    fn focus(&mut self, i: usize, height: i32) {
        self.index = i.min(self.rows.len().saturating_sub(1));
        self.scroll = self
            .scroll
            .min(self.index)
            .max((self.index + 1).saturating_sub(self.visible(height)))
    }
}
use ox_core::browser::desktop::{self, mime, selected, services};
fn one(files: &[PathBuf]) -> Result<&Path, String> {
    if files.len() == 1 {
        Ok(&files[0])
    } else {
        Err("Selecciona un único elemento".into())
    }
}
pub use ox_core::browser::navigation::{endpoint, ok_name};
pub fn form_title(id: &str) -> &'static str {
    match id {
        "add-index" => "Ruta de la carpeta para indexar",
        "source-direct" => "Ruta de la colección de copias",
        "source-snapper" => "Ruta de la colección de Snapper",
        "restore-version" => "Restaurar copia en otra carpeta",
        "save-as" => "Guardar como",
        "link" => "Crear enlace simbólico · nombre",
        "network" => "Guardar ubicación de red · URI sin contraseña",
        "mount" => "Conectar unidad de red · URI sin contraseña",
        "permissions" => "Permisos · tres dígitos octales",
        "owner" => "Propietario y grupo · UID:GID",
        "archive" => "Crear ZIP · ruta de destino",
        "extract" => "Extraer a una carpeta nueva",
        "copy-to" => "Copiar a carpeta",
        "move-to" => "Mover a carpeta",
        "custom-icon" => "Cambiar icono de carpeta · ruta de imagen",
        "filter" => "Filtrar el listado por nombre",
        _ => "Nombre",
    }
}
impl Browser {
    pub fn show_page(&mut self, mut p: Page) {
        if p.rows.is_empty() {
            p.add("Sin elementos disponibles", "", Do::Info)
        }
        p.index = p.rows.iter().position(Line::active).unwrap_or(0);
        self.a11y.say(
            &p.title,
            ox_core::browser::accessibility::Politeness::Polite,
        );
        self.panels.page = Some(p);
    }
    fn async_page(
        &mut self,
        title: &str,
        run: impl FnOnce(Cancellation) -> Result<Page, String> + Send + 'static,
    ) {
        let cancel = Cancellation::new();
        self.panels.cancel = Some(cancel.clone());
        let mut page = Page::new(title);
        page.add("Cargando…", "", Do::Info);
        self.show_page(page);
        let b = self.bus.clone();
        let token = self.panels.serial;
        thread::spawn(move || {
            let r = run(cancel);
            b.send(Msg::Panel(token, r))
        });
    }
    fn cancel_page(&mut self) {
        self.panels.serial = self.panels.serial.wrapping_add(1);
        if let Some(c) = self.panels.cancel.take() {
            c.cancel()
        }
        self.panels.page = None;
    }
    pub fn panel(&mut self, key: &str) {
        if key == "add-index" {
            self.form("add-index", self.p().path.display().to_string());
            return;
        }
        if key == "connect-address" {
            self.form("mount", "smb://".into());
            self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(self.value.len());
            return;
        }
        self.cancel_page();
        self.panels.back.clear();
        self.menu = None;
        self.edit = None;
        self.drag = None;
        self.extra.band = None;
        if key == "settings" {
            self.settings_tab();
            return;
        }
        self.panels.transfer = None;
        self.panels.restore_version = None;
        self.panels.files = if key == "properties"
            && let Some(v) = &self.p().places
        {
            v.items
                .get(v.selected)
                .and_then(|r| gio::File::for_uri(&r.uri).path())
                .into_iter()
                .collect()
        } else {
            self.p().files()
        };
        self.panels.target = self.p().path.clone();
        self.panels.level = self.compression_level();
        self.populate(key)
    }
    pub fn panel_for_path(&mut self, key: &str, path: PathBuf) {
        self.cancel_page();
        self.panels.back.clear();
        self.menu = None;
        self.edit = None;
        self.drag = None;
        self.extra.band = None;
        self.panels.transfer = None;
        self.panels.restore_version = None;
        self.panels.files = vec![path.clone()];
        self.panels.target = path.parent().map_or_else(|| path.clone(), Path::to_path_buf);
        self.panels.level = self.compression_level();
        self.populate(key)
    }
    fn populate(&mut self, key: &str) {
        let mut files = self.panels.files.clone();
        let folder = self.panels.target.clone();
        if files.is_empty()
            && matches!(
                key,
                "properties"
                    | "previous-versions"
                    | "permissions"
                    | "share"
                    | "new-link"
                    | "checksums"
            )
        {
            files.push(folder.clone());
            self.panels.files = files.clone()
        }
        let first = files.first().cloned().unwrap_or_else(|| folder.clone());
        let mut p = Page::new("");
        match key {
            "properties" => {
                p.title = if files.len() == 1 {
                    format!("Propiedades de {}", label(&first))
                } else {
                    format!("Propiedades · {} elementos", files.len())
                };
                if files.len() == 1 {
                    let Ok(m) = first.symlink_metadata() else {
                        self.show_page(Page::notice("Propiedades", "Elemento no disponible"));
                        return;
                    };
                    p.add(
                        "Ubicación",
                        first.display().to_string(),
                        Do::Copy(first.display().to_string()),
                    );
                    p.add(
                        "Tipo",
                        if m.is_symlink() {
                            "Enlace simbólico".into()
                        } else {
                            mime(&first)
                        },
                        Do::Info,
                    );
                    if let Ok(path) = fs::read_link(&first) {
                        p.add(
                            "Destino",
                            path.display().to_string(),
                            Do::Copy(path.display().to_string()),
                        )
                    }
                    if m.is_dir() {
                        p.add("Calcular tamaño", "Carpetas y archivos", Do::Calc(None))
                    } else {
                        p.add(
                            "Tamaño",
                            format!(
                                "{} bytes · {} en disco",
                                m.len(),
                                ox_core::format::short_size(m.blocks() * 512)
                            ),
                            Do::Info,
                        )
                    }
                    p.add("Modificado", ui::when(m.mtime()), Do::Info);
                    p.add("Último acceso", ui::when(m.atime()), Do::Info);
                    if !m.is_symlink() {
                        p.add(
                            "Permisos",
                            format!("{:04o} · {}:{}", m.mode() & 0o7777, m.uid(), m.gid()),
                            Do::Sub("permissions"),
                        )
                    }
                    if m.is_file() {
                        p.link("Sumas de verificación", "checksums");
                        p.link("Abrir con…", "open-with")
                    }
                    if m.is_dir() && !m.is_symlink() {
                        let current_icon = ox_core::browser::custom_icon::get_custom_icon(&first);
                        let default_val = current_icon
                            .as_deref()
                            .and_then(|u| gio::File::for_uri(u).path())
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                        p.add(
                            "Cambiar icono de carpeta…",
                            if current_icon.is_some() {
                                "Personalizado"
                            } else {
                                "Predeterminado"
                            },
                            Do::Form("custom-icon", default_val),
                        );
                        if current_icon.is_some() {
                            p.add("Restaurar icono predeterminado", "", Do::ResetCustomIcon);
                        }
                    }
                    p.link("Versiones anteriores", "previous-versions");
                } else {
                    p.add("Calcular tamaño total", "", Do::Calc(None));
                    for f in &files {
                        p.add(
                            label(f),
                            f.display().to_string(),
                            Do::Copy(f.display().to_string()),
                        )
                    }
                }
                p.link("Compartir", "share");
            }
            "permissions" => {
                p.title = "Permisos y propietario".into();
                if let Ok(m) = first.symlink_metadata() {
                    let mode = m.mode() & 0o7777;
                    let is_dir = m.is_dir();
                    for (name, class) in [
                        ("Propietario", PermissionClass::Owner),
                        ("Grupo", PermissionClass::Group),
                        ("Otros", PermissionClass::Others),
                    ] {
                        let summary = match security_model::access_summary(mode, class, is_dir) {
                            "Full control" => "Control total",
                            "Modify" => "Modificar",
                            "Read & execute" => "Lectura y ejecución",
                            "List folder contents" => "Mostrar contenido",
                            "Read" => "Leer",
                            "Write" => "Escribir",
                            "None" => "Ninguno",
                            other => other,
                        };
                        let special = security_model::Level::Special.is_allowed(mode, class, is_dir);
                        let value = if special {
                            format!("{summary} · especial")
                        } else {
                            summary.into()
                        };
                        p.add(name, value, Do::Info)
                    }
                    let mut specials = Vec::new();
                    if mode & SET_UID != 0 {
                        specials.push("setuid");
                    }
                    if mode & SET_GID != 0 {
                        specials.push("setgid");
                    }
                    if mode & STICKY != 0 {
                        specials.push("sticky");
                    }
                    p.add(
                        "Bits especiales",
                        if specials.is_empty() {
                            "Ninguno".into()
                        } else {
                            specials.join(", ")
                        },
                        Do::Info,
                    );
                    let octal = if mode & 0o7000 != 0 {
                        format!("{mode:04o}")
                    } else {
                        format!("{:03o}", mode & 0o777)
                    };
                    p.add(
                        "Editar permisos",
                        octal.clone(),
                        Do::Form("permissions", octal),
                    );
                    let ids = format!("{}:{}", m.uid(), m.gid());
                    p.add("Propietario y grupo", ids.clone(), Do::Form("owner", ids));
                    if is_dir {
                        p.add(
                            "Aplicar recursivamente a subcarpetas",
                            if self.panels.recursive_perms { "Sí" } else { "No" },
                            Do::ToggleRecursivePerms,
                        );
                    }
                }
            }
            "checksums" => {
                p.title = "Sumas de verificación".into();
                for kind in ChecksumKind::ALL {
                    p.add(kind.label(), "Calcular", Do::Calc(Some(kind)))
                }
            }
            "open-with" | "default-app" => {
                let default = key == "default-app";
                p.title = if default {
                    "Elegir aplicación predeterminada"
                } else {
                    "Abrir con"
                }
                .into();
                if !default {
                    p.link("Cambiar aplicación predeterminada…", "default-app")
                }
                for app in desktop::applications(&mime(&first)) {
                    p.add(
                        app.name,
                        if app.current { "Predeterminada" } else { "" },
                        Do::App(app.id, default),
                    )
                }
                if p.rows.len() <= usize::from(!default) {
                    p.add(
                        "No se encontraron aplicaciones para este tipo",
                        "",
                        Do::Info,
                    )
                }
            }
            "sources" => {
                p.title = "Fuentes de versiones anteriores".into();
                p.add("Carpeta activa", folder.display().to_string(), Do::Info);
                p.add(
                    "Usar colección de copias…",
                    "Directa",
                    Do::Form("source-direct", String::new()),
                );
                p.add(
                    "Usar colección de Snapper…",
                    "Btrfs",
                    Do::Form("source-snapper", String::new()),
                );
                for s in versions().sources() {
                    p.add(s.live(), s.collection(), Do::Info);
                    p.add(
                        "Quitar asociación…",
                        s.layout().as_str(),
                        Do::ForgetSource(s.live().into(), false),
                    );
                }
            }
            "previous-versions" => {
                self.async_page("Versiones anteriores", move |c| {
                    let path = one(&files)?;
                    let kind = if path.is_dir() {
                        ItemKind::Folder
                    } else {
                        ItemKind::File
                    };
                    let found = versions()
                        .find_versions(
                            &ox_core::versions::GioSnapshotProvider,
                            &uri(path),
                            kind,
                            &c,
                        )
                        .map_err(|e| e.to_string())?;
                    let mut p = Page::new("Versiones anteriores");
                    for v in found.versions {
                        p.add(v.label, "Abrir copia", Do::Open(v.entry.uri.clone()));
                        p.add(
                            "Restaurar una copia…",
                            "Conservar ambos",
                            Do::RestoreVersion(v.entry.uri),
                        )
                    }
                    for warning in found.warnings {
                        p.add(warning, "", Do::Info)
                    }
                    if p.rows.is_empty() {
                        p.add("No hay versiones anteriores disponibles", "", Do::Info)
                    }
                    p.link("Fuentes de versiones anteriores", "sources");
                    Ok(p)
                });
                return;
            }
            "share" => {
                p.title = "Compartir".into();
                let paths = files
                    .iter()
                    .map(|f| f.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                p.add(
                    "Copiar rutas",
                    format!("{} elementos", files.len()),
                    Do::Copy(paths),
                );
                p.add(
                    "Copiar enlaces locales",
                    "URI",
                    Do::Copy(files.iter().map(|p| uri(p)).collect::<Vec<_>>().join("\n")),
                );
                if files.iter().all(|p| p.is_file()) {
                    p.add("Adjuntar a un correo…", "Abrir borrador", Do::Mail)
                }
                p.add(
                    "Copiar a otra carpeta…",
                    "",
                    Do::Form("copy-to", folder.display().to_string()),
                );
                p.link("Comprimir para compartir", "compress-to");
            }
            "close-tabs" => {
                p.title = format!("¿Cerrar las {} pestañas?", self.tabs.len());
                p.item("Volver a los archivos", Cancel);
                p.item("Cerrar la ventana", QuitConfirmed)
            }
            "folder-options" => {
                self.folder_options();
                return;
            }
            "choose-details" => {
                p.title = "Elegir columnas".into();
                p.add("Nombre", "Siempre visible", Do::Info);
                for (mask, name) in [(1, "Fecha de modificación"), (2, "Tipo"), (4, "Tamaño")] {
                    p.setting(
                        "choose-details",
                        name,
                        self.extra.columns & mask == 0,
                        Column(mask),
                    )
                }
            }
            "search-settings" => {
                p.title = "Buscar e indexar".into();
                p.item(
                    if self.indexing.is_some() {
                        "Detener indexación"
                    } else {
                        "Indexar esta carpeta"
                    },
                    Index,
                );
                p.item("Consultar índice", Begin(Edit::Indexed));
                p.item("Búsqueda recursiva", Begin(Edit::Search));
                p.item("Búsquedas guardadas", SavedSearches);
                p.add(
                    "Añadir una carpeta al índice",
                    "Ruta local",
                    Do::Form("add-index", folder.display().to_string()),
                );
                if let Ok(db) = library::index()
                    && let Ok(roots) = db.roots()
                {
                    for r in roots {
                        if let Some(path) = gio::File::for_uri(&r.uri).path() {
                            p.add(
                                label(&path),
                                format!("{} entradas", r.scanned),
                                Do::Visit(path.clone()),
                            );
                            p.add(
                                "Quitar del índice",
                                path.display().to_string(),
                                Do::RemoveRoot(r.uri, false),
                            )
                        }
                    }
                }
            }
            "network" | "map-network-location" | "add-network-location" => {
                p.title = "Red y unidades".into();
                let add = key == "add-network-location";
                for save in [add, !add] {
                    p.add(
                        if save {
                            "Guardar ubicación de red…"
                        } else {
                            "Conectar unidad de red…"
                        },
                        "SMB · SFTP · WebDAV",
                        Do::Form(if save { "network" } else { "mount" }, "smb://".into()),
                    )
                }
                p.item("Examinar redes", Location("network:///".into()));
                p.item("Unidades montadas", Computer);
                for addr in read::<Vec<String>>("network.json") {
                    p.add(&addr, "Conectar", Do::Mount(addr.clone()));
                    p.add("Olvidar ubicación", addr.clone(), Do::Forget(addr))
                }
            }
            "keyboard-shortcuts" => {
                p.title = "Atajos del teclado".into();
                for (name, keys) in [
                    ("Dirección · Buscar", "Ctrl+L · Ctrl+F"),
                    ("Atrás · Adelante · Subir", "Alt+← · Alt+→ · Alt+↑"),
                    ("Crear carpeta", "Ctrl+Mayús+N"),
                    ("Propiedades", "Alt+Intro"),
                    ("Menú contextual", "Mayús+F10"),
                    ("Configuración", "Ctrl+,"),
                    ("Renombrar · Actualizar", "F2 · F5"),
                    ("Pestaña nueva · Cerrar", "Ctrl+T · Ctrl+W"),
                    ("Reabrir pestaña", "Ctrl+Mayús+T"),
                    ("Dividir · Cambiar panel", "F3 · Tab"),
                    ("Copiar · Cortar · Pegar", "Ctrl+C · Ctrl+X · Ctrl+V"),
                    ("Deshacer · Rehacer", "Ctrl+Z · Ctrl+Y"),
                    ("Selección total · Invertir", "Ctrl+A · Ctrl+I"),
                    ("Papelera · Eliminar", "Supr · Mayús+Supr"),
                    ("Ocultos · Detalles", "Ctrl+H · Espacio"),
                    ("Indexar · Consultar", "Ctrl+Mayús+I · Ctrl+Mayús+F"),
                    ("Comprimir · Extraer", "Ctrl+Mayús+Z · Ctrl+Mayús+E"),
                ] {
                    p.add(name, keys, Do::Info)
                }
            }
            "about" => {
                p.title = "OpenXplorer Zero".into();
                p.add("Versión", env!("CARGO_PKG_VERSION"), Do::Info);
                p.add("Interfaz", "Rust · Wayland · CPU", Do::Info);
                p.add("Licencia", "AGPL-3.0-only", Do::Info);
                p.link("Atajos del teclado", "keyboard-shortcuts")
            }
            "open-all" => {
                p.title = format!("¿Abrir {} elementos?", files.len());
                p.item("Cancelar", Cancel);
                p.item("Abrir selección", OpenSet)
            }
            "favorites" => {
                p.title = "Favoritos".into();
                p.item("Añadir o quitar la selección", Fav);
                for path in read::<Vec<PathBuf>>("favorites.json") {
                    p.add(label(&path), path.display().to_string(), Do::Visit(path))
                }
            }
            "context-menu" => {
                p.title = "Acciones".into();
                if files.is_empty() {
                    p.item("Nueva carpeta", Begin(Edit::Folder));
                    p.item("Nuevo documento", Begin(Edit::File));
                    p.item("Pegar", Paste);
                    p.item("Actualizar", Refresh);
                    p.item("Anclar o quitar", Pin)
                } else {
                    p.item("Abrir", Open);
                    p.link("Abrir con…", "open-with");
                    p.item("Cortar", Cut);
                    p.item("Copiar", Copy);
                    p.item("Copiar ruta", CopyPath);
                    p.item("Añadir o quitar favorito", Fav);
                    for (id, name) in [("copy-to", "Copiar a…"), ("move-to", "Mover a…")] {
                        p.add(name, "", Do::Form(id, folder.display().to_string()))
                    }
                    p.item("Duplicar", Duplicate);
                    p.item("Cambiar nombre", Begin(Edit::Rename));
                    p.link("Crear enlace", "new-link");
                    p.link("Compartir", "share");
                    p.link("Comprimir…", "compress-to");
                    if files.len() == 1
                        && ox_core::archive::is_supported_archive(&label(&first), None)
                    {
                        p.link("Extraer…", "extract-all");
                        p.item("Examinar archivo", Browse)
                    }
                    p.item("Enviar a la papelera", Begin(Edit::Trash));
                    p.item("Eliminar definitivamente…", Begin(Edit::Delete));
                }
                p.link("Propiedades", "properties");
                p.link("Acciones de servicio", "manage-service-actions");
                p.item("Abrir en terminal", Terminal)
            }
            "preview-pane" => {
                if !self.details {
                    self.details = true;
                    self.write_view(false)
                }
                return;
            }
            "new-link" => {
                self.form("link", format!("Enlace a {}", label(&first)));
                return;
            }
            "compress-to" => {
                p.title = "Comprimir en ZIP".into();
                p.add(
                    "Nombre y destino…",
                    label(&first),
                    Do::Form(
                        "archive",
                        folder
                            .join(format!("{}.zip", label(&first)))
                            .display()
                            .to_string(),
                    ),
                );
                for (name, level) in [("Rápida", 1), ("Normal", 6), ("Máxima", 9)] {
                    p.add(
                        name,
                        if level == self.panels.level {
                            "Seleccionada"
                        } else {
                            ""
                        },
                        Do::Level(level),
                    )
                }
            }
            "extract-all" => {
                p.title = "Extraer archivo".into();
                let name = ox_core::archive::suggested_folder_name(&label(&first))
                    .unwrap_or_else(|_| "Extraído".into());
                p.add(
                    "Destino…",
                    &name,
                    Do::Form("extract", folder.join(&name).display().to_string()),
                );
                p.item("Inspeccionar antes de extraer", Browse)
            }
            "manage-service-actions" => {
                self.async_page("Acciones de servicio", move |_| {
                    let mut page = Page::new("Acciones de servicio");
                    let enabled: HashSet<String> = read("enabled.json");
                    let sel = selected(&files);
                    for act in services() {
                        let on = enabled.contains(&act.id);
                        page.add(
                            format!(
                                "{} · {}",
                                if on { "Desactivar" } else { "Activar" },
                                act.name
                            ),
                            act.path.display().to_string(),
                            Do::Service(act.id.clone(), !on),
                        );
                        if on && act.accepts(&sel) {
                            page.add(act.name, "Ejecutar…", Do::Launch(act.id))
                        }
                    }
                    page.hint = "Scripts de Nautilus y menús de servicio instalados".into();
                    Ok(page)
                });
                return;
            }
            _ => {
                self.status = "Panel desconocido".into();
                return;
            }
        }
        self.show_page(p);
    }
    fn form(&mut self, id: &'static str, value: String) {
        self.edit = Some(Edit::Form(id));
        self.value = value;
        self.text_sel.select_all(&self.value);
    }
    pub fn conflict(&mut self, job: Job, n: usize, name: String) {
        let Job::Planned(scan, _) = &job else {
            return;
        };
        let mut page = Page::new("Ya existen elementos en el destino");
        page.add(name, format!("{n} coincidencias"), Do::Info);
        page.add(
            "Destino",
            gio::File::for_uri(&scan.destination_folder)
                .parse_name()
                .to_string(),
            Do::Info,
        );
        page.add(
            "Conservar ambos",
            "Crear nombres nuevos",
            Do::Conflict(ConflictPolicy::KeepBoth, false),
        );
        page.add(
            "Omitir coincidencias",
            "Conservar el destino",
            Do::Conflict(ConflictPolicy::Skip, false),
        );
        if scan.has_conflicts() {
            page.add(
                "Reemplazar y combinar…",
                "Pedir confirmación",
                Do::Conflict(ConflictPolicy::Replace, false),
            );
        }
        page.add(
            "Decidir por archivo…",
            "Comparar tamaño y fecha",
            Do::Review(None),
        );
        page.item("Cancelar", Cancel);
        self.menu = None;
        self.status.clear();
        self.panels.back.clear();
        self.panels.transfer = Some(job);
        self.show_page(page)
    }
    pub fn drive_info(&mut self) {
        use ox_core::format::short_size;
        let Some(pc) = &self.p().machine else { return };
        let mut p = Page::new("Propiedades de Este equipo");
        for (i, d) in pc.drives.iter().enumerate() {
            if !self.p().selected.is_empty() && !self.p().selected.contains(&i) {
                continue;
            }
            if self.p().selected.len() == 1 {
                p.title = format!("Propiedades de {}", d.name)
            }
            if !d.uri.is_empty() {
                p.add(&d.name, &d.uri, Do::Copy(d.uri.clone()));
                if !d.pin
                    && let Some(info) = ox_core::browser::devices::drive_summary(&d.uri)
                {
                    p.add("Tipo", info.kind, Do::Info);
                    if !info.filesystem.is_empty() {
                        p.add("Sistema de archivos", info.filesystem, Do::Info);
                    }
                    if !info.label.is_empty() {
                        p.add("Etiqueta", info.label, Do::Info);
                    }
                    if !info.source.is_empty() {
                        p.add("Dispositivo", info.source, Do::Info);
                    }
                }
            } else {
                p.add(&d.name, "Sin montar", Do::Info)
            }
            if let Some((size, free)) = d.space {
                p.add("Capacidad", short_size(size), Do::Info);
                p.add("Espacio utilizado", short_size(size - free), Do::Info);
                p.add("Espacio libre", short_size(free), Do::Info);
            }
        }
        self.panels.back.clear();
        self.show_page(p)
    }
    pub fn confirm_release(&mut self, eject: bool) {
        let Some(d) = self
            .p()
            .machine
            .as_ref()
            .and_then(|v| v.drives.get(self.p().lead))
        else {
            return;
        };
        if d.release != Some(eject) {
            return;
        }
        let mut p = Page::new(if eject {
            "¿Expulsar la unidad?"
        } else {
            "¿Desmontar la unidad?"
        });
        p.add(&d.name, &d.uri, Do::Info);
        p.item("Cancelar", Cancel);
        p.add(
            "Desconectar",
            "Sin forzar",
            Do::Release(d.uri.clone(), eject),
        );
        self.panels.back.clear();
        self.show_page(p)
    }
    pub fn confirm_trash(&mut self, all: bool, delete: bool) {
        let Some(view) = &self.p().places else { return };
        if !view.key.starts_with("trash:") || self.picker.is_some() {
            return;
        }
        let items: Vec<_> = view
            .items
            .iter()
            .enumerate()
            .filter(|(i, _)| all || *i == view.selected)
            .map(|(_, e)| e.uri.clone())
            .collect();
        if items.is_empty() {
            self.status = "La papelera está vacía".into();
            return;
        }
        let title = if delete {
            "¿Eliminar definitivamente?"
        } else {
            "¿Restaurar a su ubicación original?"
        };
        let mut p = Page::new(title);
        p.add(
            if all {
                format!("{} elementos de la papelera", items.len())
            } else {
                view.items[view.selected].name.clone()
            },
            if delete { "Irreversible" } else { "" },
            Do::Info,
        );
        p.item("Cancelar", Cancel);
        p.add(
            if delete {
                "Eliminar definitivamente"
            } else {
                "Restaurar"
            },
            "",
            Do::Trash(items, delete),
        );
        self.panels.back.clear();
        self.show_page(p)
    }
    pub fn associations(&mut self, mime: &'static str) {
        self.cancel_page();
        self.panels.back.clear();
        let mut p = Page::new(format!("Aplicación para {mime}"));
        let mut apps = desktop::applications(mime);
        apps.sort_by_key(|a| a.name.to_lowercase());
        for app in apps {
            p.add(
                app.name,
                if app.current { "Actual" } else { "Elegir…" },
                Do::Associate(mime, app.id, false),
            );
        }
        if p.rows.is_empty() {
            p.add("Sin aplicaciones asociadas", mime, Do::Info);
        }
        self.show_page(p)
    }
    pub fn pick_options(&mut self) {
        let Some(p) = &self.picker else { return };
        if p.choices.is_empty() {
            return;
        }
        let mut page = Page::new("Opciones del selector");
        for (i, c) in p.call.request.choices.iter().enumerate() {
            let value = &p.choices[i].1;
            if c.is_check_box() {
                let on = value == "true";
                page.add(
                    &c.label,
                    if on { "Sí" } else { "No" },
                    Do::Choice(i, (!on).to_string()),
                );
            } else {
                for (id, name) in &c.options {
                    page.add(
                        &c.label,
                        format!("{} {}", if id == value { "●" } else { "○" }, name),
                        Do::Choice(i, id.clone()),
                    );
                }
            }
        }
        page.item("Listo", Cancel);
        self.show_page(page);
    }
    pub fn panel_input(&mut self, u: &mut Ui, e: Input) {
        let hit = self.hit_at(u);
        if let Some(tab) = self.panels.page.as_ref().and_then(|p| p.folder) {
            match e {
                Input::Key(15, _) if u.ctrl() => {
                    self.folder_tab((tab + if u.shift() { 2 } else { 1 }) % 3);
                    return;
                }
                Input::Key(28 | 96, _) if u.ctrl() => {
                    self.folder_apply(true);
                    return;
                }
                Input::Button(272, true) => {
                    if let Some(Item(i)) = hit
                        && i >= 100
                    {
                        match i {
                            100..=102 => self.folder_tab(i - 100),
                            103 => self.folder_apply(true),
                            104 => self.folder_apply(false),
                            _ => (),
                        }
                        return;
                    }
                }
                _ => (),
            }
        }
        let page = self.panels.page.as_mut().unwrap();
        let n = page.rows.len();
        let count = page.visible(u.height);
        let act = match e {
            Input::Key(1 | 14, _) | Input::Button(272, true)
                if matches!(e, Input::Key(..)) || hit == Some(Cancel) =>
            {
                self.cancel_page();
                self.dismiss_worker_question();
                self.panels.transfer = None;
                self.panels.page = self.panels.back.pop();
                return;
            }
            Input::Key(103 | 108 | 15, _) => {
                let prev = matches!(e, Input::Key(103, _)) || u.shift();
                let mut next = page.index;
                let info_only = page.rows.iter().all(|r| !r.active());
                for _ in 0..n {
                    next = if prev {
                        (next + n - 1) % n
                    } else {
                        (next + 1) % n
                    };
                    if page.rows[next].active() || info_only {
                        break;
                    }
                }
                page.focus(next, u.height);
                return;
            }
            Input::Key(k @ (102 | 107 | 104 | 109), _) => {
                let i = match k {
                    102 => 0,
                    107 => n - 1,
                    104 => page.index.saturating_sub(count),
                    _ => page.index + count,
                };
                page.focus(i, u.height);
                return;
            }
            Input::Wheel(delta) => {
                page.scroll = page
                    .scroll
                    .saturating_add_signed(delta as isize * 3)
                    .min(n.saturating_sub(count));
                page.index = page.index.clamp(page.scroll, page.scroll + count - 1);
                return;
            }
            Input::Key(28 | 96 | 57, _) => page.index,
            Input::Button(272, true) => {
                if let Some(Item(i)) = hit {
                    i
                } else {
                    return;
                }
            }
            _ => return,
        };
        if !page.rows.get(act).is_some_and(Line::active) {
            return;
        }
        if let Some(tab) = page.folder
            && let Do::Folder(key) = page.rows[act].act
        {
            self.folder_change(tab, key, act, u.height);
            return;
        }
        let mut page = self.panels.page.take().unwrap();
        page.index = act;
        let action = std::mem::replace(&mut page.rows[act].act, Do::Info);
        self.cancel_page();
        if let Do::Sub(id) = action {
            page.rows[act].act = Do::Sub(id);
            if self.panels.back.len() < 12 {
                self.panels.back.push(page)
            }
            self.populate(id);
            return;
        }
        if let Err(e) = self.execute_panel(u, action, act) {
            self.show_page(Page::notice("No se pudo completar", e))
        }
    }
    fn execute_panel(&mut self, u: &mut Ui, act: Do, i: usize) -> Result<(), String> {
        let files = self.panels.files.clone();
        match act {
            Do::Info | Do::Sub(_) | Do::Folder(_) => {}
            Do::ToggleRecursivePerms => {
                self.panels.recursive_perms = !self.panels.recursive_perms;
                self.populate("permissions");
            }
            Do::Answer(ans) => {
                if let Some((_, tx)) = self.panels.worker_reply.take() {
                    let _ = tx.send(ans);
                }
            }
            Do::MountChoice(choice) => {
                if let Some(m) = &self.mounting {
                    m.answer_question(choice);
                }
            }
            Do::RemoveRoot(key, false) => {
                let mut p = Page::new("¿Quitar la carpeta del índice?");
                p.item("Cancelar", Cancel);
                p.add(
                    "Quitar solo del índice",
                    key.clone(),
                    Do::RemoveRoot(key, true),
                );
                self.show_page(p)
            }
            Do::RemoveRoot(key, true) => {
                library::remove_root(&key)?;
                self.populate("search-settings")
            }
            Do::FolderConfirm(tab, key) => self.folder_confirm(tab, &key)?,
            Do::Review(choice) => {
                let Some(Job::Planned(scan, answers)) = self.panels.transfer.as_mut() else {
                    return Err("Transferencia caducada".into());
                };
                if let Some(answer) = choice {
                    answers.push(answer);
                }
                let n = answers.len();
                let mut p = if let Some(pair) = scan.conflicts.get(n) {
                    let mut p = Page::new(format!(
                        "Comparar archivos · {} de {}",
                        n + 1,
                        scan.conflicts.len()
                    ));
                    for (side, uri, facts) in [
                        ("Origen", &pair.incoming_uri, pair.incoming),
                        ("Destino", &pair.existing_uri, pair.existing),
                    ] {
                        let ItemFacts {
                            is_folder,
                            size,
                            modified,
                        } = facts;
                        let size = if is_folder {
                            "Carpeta".into()
                        } else {
                            size.map(ox_core::format::short_size)
                                .unwrap_or_else(|| "—".into())
                        };
                        p.add(
                            gio::File::for_uri(uri).parse_name().to_string(),
                            "",
                            Do::Info,
                        );
                        p.add(
                            side,
                            format!(
                                "{size} · {}",
                                ox_core::format::date_short_time_text(modified)
                            ),
                            Do::Info,
                        );
                    }
                    p.add(
                        "Omitir",
                        "Conservar el destino",
                        Do::Review(Some(Resolution::Skip)),
                    );
                    p.add(
                        "Conservar ambos",
                        "Crear nombre nuevo",
                        Do::Review(Some(Resolution::KeepBoth)),
                    );
                    p.add(
                        "Reemplazar",
                        "Usar el origen",
                        Do::Review(Some(Resolution::Replace)),
                    );
                    p
                } else {
                    let count = answers
                        .iter()
                        .filter(|a| **a == Resolution::Replace)
                        .count();
                    let mut p = Page::new("Confirmar transferencia");
                    p.add(
                        format!("{n} decisiones"),
                        format!("{count} reemplazos"),
                        Do::Info,
                    );
                    p.item("Cancelar", Cancel);
                    p.add(
                        "Aplicar decisiones",
                        "Continuar",
                        Do::Conflict(ConflictPolicy::Skip, true),
                    );
                    self.show_page(p);
                    return Ok(());
                };
                p.item("Cancelar", Cancel);
                self.show_page(p);
            }
            Do::Conflict(ConflictPolicy::Replace, false) => {
                let mut p = Page::new("¿Reemplazar los archivos existentes?");
                p.add(
                    "Se combinarán las carpetas",
                    "Todas las coincidencias",
                    Do::Info,
                );
                p.item("Cancelar", Cancel);
                p.add(
                    "Reemplazar",
                    "Confirmar",
                    Do::Conflict(ConflictPolicy::Replace, true),
                );
                self.show_page(p)
            }
            Do::Conflict(policy, _) => {
                let job = self
                    .panels
                    .transfer
                    .take()
                    .ok_or("Transferencia caducada")?;
                self.start_with(job, 0, Some(policy));
            }
            Do::RestoreVersion(key) => {
                self.panels.restore_version = Some(
                    gio::File::for_uri(&key)
                        .path()
                        .ok_or("Monta la ubicación para restaurar la copia")?,
                );
                self.form("restore-version", self.panels.target.display().to_string());
            }
            Do::ForgetSource(live, confirmed) => {
                if confirmed {
                    versions().remove_source(&live).map_err(|e| e.to_string())?;
                    self.populate("sources")
                } else {
                    let mut p = Page::new("¿Quitar la fuente de versiones?");
                    p.add(
                        "Se retirará la protección de la colección",
                        live.clone(),
                        Do::Info,
                    );
                    p.item("Cancelar", Cancel);
                    p.add(
                        "Quitar asociación",
                        "Conservar los archivos",
                        Do::ForgetSource(live, true),
                    );
                    self.show_page(p)
                }
            }
            Do::Choice(idx, value) => {
                if let Some(c) = self.picker.as_mut().and_then(|p| p.choices.get_mut(idx)) {
                    c.1 = value;
                }
                self.pick_options();
                if let Some(p) = self.panels.page.as_mut() {
                    p.focus(i, u.height);
                }
            }
            Do::Release(uri, eject) => self.release_mount(&uri, eject)?,
            Do::Trash(items, delete) => self.start(
                if delete {
                    Job::Purge(items)
                } else {
                    Job::Restore(items)
                },
                0,
            ),
            Do::Run(Cancel) => {
                self.panels.transfer = None;
            }
            Do::Run(c) => self.command(u, c),
            Do::Form(id, value) => self.form(id, value),
            Do::Set(cmd, key) => {
                self.command(u, cmd);
                self.populate(key);
                if let Some(p) = &mut self.panels.page {
                    p.focus(i, u.height)
                }
            }
            Do::Level(value) => {
                self.panels.level = value;
                self.populate("compress-to")
            }
            Do::Visit(dst) => self.open_path(dst),
            Do::Copy(v) => {
                u.action = Action::Copy(v);
                self.status = "Copiado al portapapeles".into()
            }
            Do::Open(key) => {
                let f = gio::File::for_uri(&key);
                if let Some(path) = f.path() {
                    self.open_path(path)
                } else {
                    self.location(key)
                }
            }
            Do::Associate(mime, id, confirmed) => {
                if confirmed {
                    let name = desktop::set_default(mime, &id)?;
                    self.read_defaults();
                    self.status = format!("{name} es la aplicación predeterminada para {mime}");
                } else {
                    let name = desktop::applications(mime)
                        .into_iter()
                        .find(|a| a.id == id)
                        .ok_or("Aplicación no disponible")?
                        .name;
                    let mut page = Page::new("¿Cambiar la aplicación del escritorio?");
                    page.add(name, mime, Do::Info);
                    page.item("Cancelar", Cancel);
                    page.add(
                        "Establecer como predeterminada",
                        "",
                        Do::Associate(mime, id, true),
                    );
                    self.show_page(page);
                }
            }
            Do::App(id, make_default) => {
                let path = files.first().ok_or("Selecciona un archivo")?;
                if make_default {
                    desktop::set_default(&mime(path), &id)?;
                    self.status = "Aplicación predeterminada guardada".into();
                } else {
                    desktop::launch_files(&files, &id)?;
                }
            }
            Do::Mail => desktop::compose_mail(&files).map_err(|e| e.to_string())?,
            Do::Calc(kind) => self.async_page("Calculando…", move |c| {
                if let Some(k) = kind {
                    let hash = compute(&uri(one(&files)?), k, &c).map_err(|e| e.to_string())?;
                    return Ok(Page::notice(k.label(), hash));
                }
                let (bytes, count, dirs, skipped) = desktop::selection_size(&files, &c)?;
                Ok(Page::notice(
                    "Tamaño de la selección",
                    format!(
                        "{} bytes\n{} archivos · {} carpetas · {} omitidos",
                        bytes, count, dirs, skipped
                    ),
                ))
            }),
            Do::Mount(key) => self.mount(endpoint(&key)?),
            Do::Forget(key) => {
                let mut items: Vec<String> = read("network.json");
                items.retain(|x| x != &key);
                save("network.json", &items).map_err(|e| e.to_string())?;
                for p in self
                    .tabs
                    .iter_mut()
                    .flat_map(|t| &mut t.panes)
                    .filter(|p| p.machine.is_some())
                {
                    p.load(&self.bus)
                }
                self.populate("network")
            }
            Do::Service(id, on) => {
                let mut enabled: HashSet<String> = read("enabled.json");
                if on {
                    enabled.insert(id);
                } else {
                    enabled.remove(&id);
                }
                save("enabled.json", &enabled).map_err(|e| e.to_string())?;
                self.populate("manage-service-actions")
            }
            Do::Launch(id) => {
                let enabled: HashSet<String> = read("enabled.json");
                desktop::launch_service(&id, &enabled, &files, &self.panels.target)?;
            }
            Do::ResetCustomIcon => {
                let dir = one(&files)?.to_path_buf();
                ox_core::browser::custom_icon::set_custom_icon_protected(
                    &dir,
                    None,
                    Some(&versions()),
                )?;
                self.thumbs.clear();
                self.status = "Icono de carpeta restaurado".into();
                self.populate("properties");
            }
        }
        Ok(())
    }
    pub fn submit_form(&mut self, key: &str, value: String) -> Result<(), String> {
        let files = self.panels.files.clone();
        let folder = &self.panels.target;
        let path = folder.join(&value);
        match key {
            "add-index" => {
                let folder = PathBuf::from(value);
                if !folder.is_absolute() || !folder.is_dir() {
                    return Err("Indica una ruta absoluta de carpeta".into());
                }
                let folder = folder.canonicalize().map_err(|e| e.to_string())?;
                self.index_folder(folder, self.p().hidden)
            }
            "custom-icon" => {
                let dir = one(&files)?.to_path_buf();
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Err("Indica la ruta de una imagen PNG, SVG, JPG o ICO".into());
                }
                let icon_path = if let Some(rest) = trimmed.strip_prefix("~/") {
                    self.home.join(rest)
                } else {
                    let p = PathBuf::from(trimmed);
                    if p.is_absolute() {
                        p
                    } else {
                        folder.join(p)
                    }
                };
                ox_core::browser::custom_icon::set_custom_icon_protected(
                    &dir,
                    Some(&icon_path),
                    Some(&versions()),
                )?;
                self.thumbs.clear();
                self.status = "Icono de carpeta actualizado".into();
                self.populate("properties");
            }
            "restore-version" => {
                let file = self
                    .panels
                    .restore_version
                    .take()
                    .ok_or("Elige una versión")?;
                if !path.is_dir() {
                    return Err("Elige una carpeta de destino".into());
                }
                let dest = path.canonicalize().map_err(|e| e.to_string())?;
                versions()
                    .restore_destination(&uri(&dest))
                    .map_err(|e| e.to_string())?;
                self.start_with(
                    Job::Transfer(vec![file], dest, TransferMode::Copy),
                    0,
                    Some(ConflictPolicy::KeepBoth),
                )
            }
            "source-direct" | "source-snapper" => {
                use ox_core::versions::SnapshotLayout;
                if !folder.is_absolute() || !path.is_dir() || value.trim().is_empty() {
                    return Err("Elige una carpeta de copias existente".into());
                }
                let collection = path.canonicalize().map_err(|e| e.to_string())?;
                let service = versions();
                if service
                    .sources()
                    .iter()
                    .any(|s| s.live() == uri(folder) && s.collection() != uri(&collection))
                {
                    return Err("Quita primero la asociación actual".into());
                }
                service
                    .configure(
                        &uri(folder),
                        &uri(&collection),
                        if key == "source-direct" {
                            SnapshotLayout::Direct
                        } else {
                            SnapshotLayout::Snapper
                        },
                    )
                    .map_err(|e| e.to_string())?;
                self.populate("sources")
            }
            "save-as" => self.save_pick(value)?,
            "link" => {
                if !ok_name(&value) {
                    return Err("Nombre de enlace no válido".into());
                }
                self.start(Job::Link(one(&files)?.to_path_buf(), path), 0)
            }
            "copy-to" | "move-to" => {
                if !path.is_dir() {
                    return Err("La carpeta de destino no existe".into());
                }
                self.start(
                    Job::Transfer(
                        files,
                        path,
                        if key == "copy-to" {
                            TransferMode::Copy
                        } else {
                            TransferMode::Move
                        },
                    ),
                    0,
                )
            }
            "permissions" | "owner" => {
                let f = one(&files)?;
                let meta = f.symlink_metadata().map_err(|e| e.to_string())?;
                if meta.is_symlink() {
                    return Err("No se modifican permisos de enlaces".into());
                }
                let mut mode = meta.mode() & 0o7777;
                let (mut owner, mut group) = (None, None);
                if key == "permissions" {
                    if !(3..=4).contains(&value.len())
                        || !value.bytes().all(|c| matches!(c, b'0'..=b'7'))
                    {
                        return Err("Usa 3 o 4 dígitos octales entre 0 y 7".into());
                    }
                    let parsed = u32::from_str_radix(&value, 8).map_err(|e| e.to_string())?;
                    mode = if value.len() == 4 {
                        parsed & 0o7777
                    } else {
                        (mode & 0o7000) | parsed
                    };
                } else {
                    let (uid, gid) = value.split_once(':').ok_or("Formato UID:GID")?;
                    let uid = uid.parse::<u32>().map_err(|e| e.to_string())?;
                    let gid = gid.parse::<u32>().map_err(|e| e.to_string())?;
                    if uid != meta.uid() {
                        owner = Some(uid)
                    }
                    if gid != meta.gid() {
                        group = Some(gid)
                    }
                }
                let recursive = meta.is_dir() && self.panels.recursive_perms;
                self.start(
                    Job::Permissions(f.to_owned(), mode, owner, group, recursive),
                    0,
                )
            }
            "archive" | "extract" => {
                let dir = path
                    .parent()
                    .filter(|p| p.is_dir())
                    .ok_or("La carpeta de destino no existe")?;
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or("Nombre no válido")?
                    .to_owned();
                if path.symlink_metadata().is_ok() {
                    return Err("El destino ya existe. Elige un nombre nuevo".into());
                }
                if key == "archive" {
                    if files.is_empty() {
                        return Err("Selecciona archivos".into());
                    }
                    self.start(Job::Compress(files, dir.into(), name, self.panels.level), 0)
                } else {
                    self.start(Job::Extract(one(&files)?.to_owned(), dir.into(), name), 0)
                }
            }
            "mount" => self.mount(endpoint(&value)?),
            "network" => {
                let addr = endpoint(&value)?;
                let mut list: Vec<String> = read("network.json");
                list.retain(|v| v != &addr);
                list.insert(0, addr);
                save("network.json", &list).map_err(|e| e.to_string())?;
                for p in self
                    .tabs
                    .iter_mut()
                    .flat_map(|t| &mut t.panes)
                    .filter(|p| p.machine.is_some())
                {
                    p.load(&self.bus)
                }
                self.populate("network")
            }
            _ => return Err("Opción desconocida".into()),
        }
        Ok(())
    }
    pub fn dismiss_worker_question(&mut self) {
        if let Some((kind, tx)) = self.panels.worker_reply.take() {
            let cancel = match kind {
                0 => WorkerAnswer::MoveByCopying(false),
                1 => WorkerAnswer::Unstorable(UnstorableAnswer::Cancel),
                _ => WorkerAnswer::ItemFailure(FailureAnswer::Cancel),
            };
            let _ = tx.send(cancel);
        }
    }
    pub fn ask_worker_question(
        &mut self,
        question: WorkerQuestion,
        reply: mpsc::SyncSender<WorkerAnswer>,
    ) {
        self.dismiss_worker_question();
        if self.picker.is_some() {
            let cancel = match question {
                WorkerQuestion::MoveByCopying(_) => WorkerAnswer::MoveByCopying(false),
                WorkerQuestion::Unstorable(_) => WorkerAnswer::Unstorable(UnstorableAnswer::Cancel),
                WorkerQuestion::ItemFailure(_) => WorkerAnswer::ItemFailure(FailureAnswer::Cancel),
            };
            let _ = reply.send(cancel);
            return;
        }
        let (kind, mut p) = match question {
            WorkerQuestion::MoveByCopying(item) => {
                let mut p = Page::new("¿Mover copiando?");
                p.add(
                    format!("«{}» está en otra unidad o recurso de red", item.name),
                    item.destination,
                    Do::Info,
                );
                p.add(
                    "Cancelar (conservar originales)",
                    "",
                    Do::Answer(WorkerAnswer::MoveByCopying(false)),
                );
                p.add(
                    "Copiar y quitar originales",
                    "Solo tras completar la copia",
                    Do::Answer(WorkerAnswer::MoveByCopying(true)),
                );
                (0u8, p)
            }
            WorkerQuestion::Unstorable(item) => {
                let mut p = Page::new("Elemento no compatible en destino");
                let why = match item.reason {
                    UnstorableReason::InvalidCharacters => "Caracteres no admitidos",
                    UnstorableReason::WindowsName => "Nombre reservado en destino",
                    UnstorableReason::SymbolicLink => "Enlace simbólico no admitido",
                };
                p.add(item.name, why, Do::Info);
                p.add(
                    "Cancelar",
                    "",
                    Do::Answer(WorkerAnswer::Unstorable(UnstorableAnswer::Cancel)),
                );
                if item.reason != UnstorableReason::SymbolicLink {
                    p.add(
                        "Reemplazar caracteres no válidos",
                        "",
                        Do::Answer(WorkerAnswer::Unstorable(UnstorableAnswer::Replace)),
                    );
                    p.add(
                        "Reemplazar todos",
                        "",
                        Do::Answer(WorkerAnswer::Unstorable(UnstorableAnswer::ReplaceAll)),
                    );
                }
                p.add(
                    "Omitir",
                    "",
                    Do::Answer(WorkerAnswer::Unstorable(UnstorableAnswer::Skip)),
                );
                p.add(
                    "Omitir todos",
                    "",
                    Do::Answer(WorkerAnswer::Unstorable(UnstorableAnswer::SkipAll)),
                );
                (1u8, p)
            }
            WorkerQuestion::ItemFailure(item) => {
                let mut p = Page::new("Error durante la operación");
                p.add(item.name, item.error, Do::Info);
                p.add(
                    "Cancelar",
                    "",
                    Do::Answer(WorkerAnswer::ItemFailure(FailureAnswer::Cancel)),
                );
                if item.administrator {
                    p.add(
                        "Continuar como administrador",
                        "",
                        Do::Answer(WorkerAnswer::ItemFailure(FailureAnswer::Elevate)),
                    );
                    if item.more_items {
                        p.add(
                            "Continuar todos como administrador",
                            "",
                            Do::Answer(WorkerAnswer::ItemFailure(FailureAnswer::ElevateAll)),
                        );
                    }
                } else {
                    p.add(
                        "Reintentar",
                        "",
                        Do::Answer(WorkerAnswer::ItemFailure(FailureAnswer::Retry)),
                    );
                }
                p.add(
                    "Omitir",
                    "",
                    Do::Answer(WorkerAnswer::ItemFailure(FailureAnswer::Skip)),
                );
                if item.more_items {
                    p.add(
                        "Omitir todos",
                        "",
                        Do::Answer(WorkerAnswer::ItemFailure(FailureAnswer::SkipAll)),
                    );
                }
                (2u8, p)
            }
        };
        if let Some(i) = p.rows.iter().position(Line::active) {
            p.index = i;
        }
        self.panels.worker_reply = Some((kind, reply));
        self.show_page(p);
    }
    pub fn show_mount_question(&mut self, name: &str, message: String, choices: Vec<String>) {
        let mut p = Page::new(format!("Conectar a {name}"));
        for line in message.lines() {
            let chars: Vec<_> = line.chars().collect();
            for chunk in chars.chunks(60) {
                p.add(chunk.iter().collect::<String>(), "", Do::Info);
            }
        }
        p.add("Cancelar", "", Do::MountChoice(None));
        for (i, choice) in choices.into_iter().enumerate() {
            p.add(choice, "", Do::MountChoice(Some(i)));
        }
        if let Some(i) = p.rows.iter().position(Line::active) {
            p.index = i;
        }
        self.show_page(p);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn avoids_persisting_network_credentials() {
        for uri in [
            "smb://user:pw@host/share",
            "file:///etc",
            "ftp://",
            "sftp://host/?password=test",
        ] {
            assert!(endpoint(uri).is_err())
        }
        assert_eq!(
            endpoint("smb://server/shared").unwrap(),
            "smb://server/shared"
        )
    }
    #[test]
    fn link_names_are_local() {
        for v in ["", "..", "../a", "/tmp/a"] {
            assert!(!ok_name(v))
        }
        assert!(ok_name("enlace ñ"))
    }
}
