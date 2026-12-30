// SPDX-License-Identifier: AGPL-3.0-only
//! 1-to-1 Windows 11 / OpenXplorer context menu builder for files, folders,
//! empty background space, and sidebar / folder-tree items.

use std::path::PathBuf;

use ox_core::browser::custom_icon::QuickApp;

/// Target that was right-clicked to open the context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextTarget {
    /// A file or folder in the active file view.
    Item {
        is_dir: bool,
        is_archive: bool,
        is_fav: bool,
        is_pinned: bool,
    },
    /// A folder or drive entry in the navigation sidebar / folder tree.
    SidebarFolder {
        path: PathBuf,
        is_pinned: bool,
        is_drive: bool,
    },
    /// Blank background space in the active file view.
    Empty,
}

/// One row of a context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub icon: &'static str,
    pub label: String,
    pub shortcut: &'static str,
    pub submenu: bool,
    pub separator_before: bool,
    pub action_id: &'static str,
    pub payload: String,
}

impl MenuEntry {
    fn new(
        icon: &'static str,
        label: impl Into<String>,
        shortcut: &'static str,
        action_id: &'static str,
    ) -> Self {
        Self {
            icon,
            label: label.into(),
            shortcut,
            submenu: false,
            separator_before: false,
            action_id,
            payload: String::new(),
        }
    }

    fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }

    fn sep(mut self) -> Self {
        self.separator_before = true;
        self
    }

    fn payload(mut self, payload: impl Into<String>) -> Self {
        self.payload = payload.into();
        self
    }
}

/// Builds the context menu entries 1-to-1 with OpenXplorer's groups, icons,
/// shortcuts, and order for `target`, inserting up to 2 discovered `quick_apps`.
pub fn build_menu(target: &ContextTarget, quick_apps: &[QuickApp]) -> Vec<MenuEntry> {
    match target {
        ContextTarget::Item {
            is_dir,
            is_archive,
            is_fav,
            is_pinned,
        } => build_item_menu(*is_dir, *is_archive, *is_fav, *is_pinned, quick_apps),
        ContextTarget::SidebarFolder {
            path,
            is_pinned,
            is_drive,
        } => build_sidebar_menu(path, *is_pinned, *is_drive, quick_apps),
        ContextTarget::Empty => build_empty_menu(quick_apps),
    }
}

fn build_item_menu(
    is_dir: bool,
    is_archive: bool,
    is_fav: bool,
    is_pinned: bool,
    quick_apps: &[QuickApp],
) -> Vec<MenuEntry> {
    let mut entries = Vec::new();

    // 1. Open & primary item actions (OpenXplorer `compact_item_menu`).
    let open_icon = if is_dir { "folder-color" } else { "open" };
    entries.push(MenuEntry::new(open_icon, "Abrir", "Intro", "open"));

    if is_archive {
        entries.push(MenuEntry::new(
            "folder-zip",
            "Extraer todo…",
            "",
            "extract-all",
        ));
        entries.push(MenuEntry::new(
            "folder-zip",
            "Extraer aquí",
            "",
            "extract-here",
        ));
    }

    if !is_dir {
        entries.push(MenuEntry::new("apps", "Abrir con", "", "open-with").submenu());
    }

    if is_dir {
        entries.push(MenuEntry::new(
            "add",
            "Abrir en nueva pestaña",
            "",
            "open-new-tab",
        ));
        entries.push(MenuEntry::new(
            "window-new",
            "Abrir en nueva ventana",
            "",
            "open-new-window",
        ));
        if is_pinned {
            entries.push(MenuEntry::new(
                "pin",
                "Desanclar de Acceso rápido",
                "",
                "unpin",
            ));
        } else {
            entries.push(MenuEntry::new("pin", "Anclar a Acceso rápido", "", "pin"));
        }
    }

    if is_fav {
        entries.push(MenuEntry::new(
            "star",
            "Quitar de Favoritos",
            "",
            "toggle-fav",
        ));
    } else {
        entries.push(MenuEntry::new(
            "star",
            "Añadir a Favoritos",
            "",
            "toggle-fav",
        ));
    }

    // 2. Compress, Copy as path, Properties.
    entries.push(
        MenuEntry::new("folder-zip", "Comprimir en", "", "compress-submenu")
            .submenu()
            .sep(),
    );
    if !is_dir {
        entries.push(MenuEntry::new(
            "image",
            "Establecer como fondo de pantalla",
            "",
            "set-wallpaper",
        ));
        entries.push(MenuEntry::new(
            "share",
            "Enviar por correo…",
            "",
            "send-email",
        ));
        entries.push(MenuEntry::new(
            "document-text",
            "Comparar archivos (2 selec.)",
            "",
            "compare-files",
        ));
    }
    entries.push(MenuEntry::new(
        "link",
        "Copiar ruta",
        "Ctrl+Mayús+C",
        "copy-path",
    ));
    entries.push(MenuEntry::new(
        "info",
        "Propiedades",
        "Alt+Intro",
        "properties",
    ));

    // 3. Dynamic quick apps ("Abrir en <App>"), Terminal & Admin.
    let mut started_apps_group = false;
    for app in quick_apps.iter().take(2) {
        let mut row = MenuEntry::new(
            "code",
            format!("Abrir en {}", app.name),
            "",
            "open-quick-app",
        )
        .payload(app.id.clone());
        if !started_apps_group {
            row = row.sep();
            started_apps_group = true;
        }
        entries.push(row);
    }

    let terminal_label = if is_dir {
        "Abrir en Terminal"
    } else {
        "Abrir carpeta contenedora en Terminal"
    };
    let mut terminal_row = MenuEntry::new("window-console", terminal_label, "", "open-terminal");
    if !started_apps_group {
        terminal_row = terminal_row.sep();
    }
    entries.push(terminal_row);

    if is_dir {
        entries.push(MenuEntry::new(
            "shield-lock",
            "Abrir como administrador…",
            "",
            "open-admin",
        ));
    }

    // 4. Show more options (classic menu).
    entries.push(
        MenuEntry::new(
            "more-horizontal",
            "Mostrar más opciones",
            "Mayús+F10",
            "more-options",
        )
        .sep(),
    );

    entries
}

fn build_sidebar_menu(
    path: &PathBuf,
    is_pinned: bool,
    is_drive: bool,
    quick_apps: &[QuickApp],
) -> Vec<MenuEntry> {
    let target_str = path.to_string_lossy().into_owned();
    let mut entries = Vec::new();

    if is_drive {
        // Matches OpenXplorer `place_menus::drive_menu` (Compact style).
        entries.push(
            MenuEntry::new("hard-drive", "Abrir", "Intro", "sidebar-open")
                .payload(target_str.clone()),
        );
        entries.push(
            MenuEntry::new("add", "Abrir en nueva pestaña", "", "sidebar-open-tab")
                .payload(target_str.clone()),
        );
        entries.push(
            MenuEntry::new(
                "window-new",
                "Abrir en nueva ventana",
                "",
                "sidebar-open-window",
            )
            .payload(target_str.clone()),
        );

        entries.push(
            MenuEntry::new("hard-drive", "Formatear…", "", "sidebar-format")
                .payload(target_str.clone())
                .sep(),
        );
        entries.push(
            MenuEntry::new("arrow-eject", "Expulsar", "", "sidebar-eject")
                .payload(target_str.clone()),
        );
        if is_pinned {
            entries.push(
                MenuEntry::new("pin", "Desanclar de Acceso rápido", "", "sidebar-unpin")
                    .payload(target_str.clone()),
            );
        } else {
            entries.push(
                MenuEntry::new("pin", "Anclar a Acceso rápido", "", "sidebar-pin")
                    .payload(target_str.clone()),
            );
        }
        entries.push(
            MenuEntry::new("info", "Propiedades", "Alt+Intro", "sidebar-properties")
                .payload(target_str.clone()),
        );

        entries.push(
            MenuEntry::new(
                "window-console",
                "Abrir en Terminal",
                "",
                "sidebar-terminal",
            )
            .payload(target_str.clone())
            .sep(),
        );
        entries.push(
            MenuEntry::new(
                "more-horizontal",
                "Mostrar más opciones",
                "Mayús+F10",
                "sidebar-more-options",
            )
            .payload(target_str)
            .sep(),
        );
        return entries;
    }

    // Matches OpenXplorer `sidebar::menu::compact_pin_menu` & folder-tree `row_menu`.
    entries.push(
        MenuEntry::new("folder-color", "Abrir", "Intro", "sidebar-open")
            .payload(target_str.clone()),
    );
    entries.push(
        MenuEntry::new("add", "Abrir en nueva pestaña", "", "sidebar-open-tab")
            .payload(target_str.clone()),
    );
    entries.push(
        MenuEntry::new(
            "window-new",
            "Abrir en nueva ventana",
            "",
            "sidebar-open-window",
        )
        .payload(target_str.clone()),
    );
    if is_pinned {
        entries.push(
            MenuEntry::new("pin", "Desanclar de Acceso rápido", "", "sidebar-unpin")
                .payload(target_str.clone()),
        );
    } else {
        entries.push(
            MenuEntry::new("pin", "Anclar a Acceso rápido", "", "sidebar-pin")
                .payload(target_str.clone()),
        );
    }

    entries.push(
        MenuEntry::new("folder-zip", "Comprimir en", "", "sidebar-compress")
            .submenu()
            .payload(target_str.clone())
            .sep(),
    );
    entries.push(
        MenuEntry::new("link", "Copiar ruta", "Ctrl+Mayús+C", "sidebar-copy-path")
            .payload(target_str.clone()),
    );
    entries.push(
        MenuEntry::new("add", "Nuevo", "", "sidebar-new")
            .submenu()
            .payload(target_str.clone()),
    );
    entries.push(
        MenuEntry::new("info", "Propiedades", "Alt+Intro", "sidebar-properties")
            .payload(target_str.clone()),
    );

    let mut started_apps_group = false;
    for app in quick_apps.iter().take(2) {
        let mut row = MenuEntry::new(
            "code",
            format!("Abrir en {}", app.name),
            "",
            "sidebar-quick-app",
        )
        .payload(format!("{}|{}", app.id, target_str));
        if !started_apps_group {
            row = row.sep();
            started_apps_group = true;
        }
        entries.push(row);
    }

    let mut terminal_row = MenuEntry::new(
        "window-console",
        "Abrir en Terminal",
        "",
        "sidebar-terminal",
    )
    .payload(target_str.clone());
    if !started_apps_group {
        terminal_row = terminal_row.sep();
    }
    entries.push(terminal_row);

    entries.push(
        MenuEntry::new(
            "more-horizontal",
            "Mostrar más opciones",
            "Mayús+F10",
            "sidebar-more-options",
        )
        .payload(target_str)
        .sep(),
    );

    entries
}

fn build_empty_menu(quick_apps: &[QuickApp]) -> Vec<MenuEntry> {
    // Matches OpenXplorer `compact_background_menu`.
    let mut entries = vec![
        MenuEntry::new("grid", "Ver", "", "view-menu").submenu(),
        MenuEntry::new("arrow-sort", "Ordenar por", "", "sort-menu").submenu(),
        MenuEntry::new("text-bullet-list-ltr", "Agrupar por", "", "group-menu").submenu(),
        MenuEntry::new("arrow-clockwise", "Actualizar", "F5", "refresh"),
        MenuEntry::new("clipboard-paste", "Pegar", "Ctrl+V", "paste").sep(),
        MenuEntry::new("arrow-undo", "Deshacer", "Ctrl+Z", "undo"),
        MenuEntry::new("add", "Nuevo", "", "new-menu")
            .submenu()
            .sep(),
        MenuEntry::new("info", "Propiedades", "Alt+Intro", "properties").sep(),
    ];

    let mut started_apps_group = false;
    for app in quick_apps.iter().take(2) {
        let mut row = MenuEntry::new(
            "code",
            format!("Abrir en {}", app.name),
            "",
            "open-quick-app",
        )
        .payload(app.id.clone());
        if !started_apps_group {
            row = row.sep();
            started_apps_group = true;
        }
        entries.push(row);
    }

    let mut terminal_row =
        MenuEntry::new("window-console", "Abrir en Terminal", "", "open-terminal");
    if !started_apps_group {
        terminal_row = terminal_row.sep();
    }
    entries.push(terminal_row);

    entries.push(
        MenuEntry::new(
            "more-horizontal",
            "Mostrar más opciones",
            "Mayús+F10",
            "more-options",
        )
        .sep(),
    );

    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_apps() -> Vec<QuickApp> {
        vec![
            QuickApp {
                id: "code.desktop".into(),
                name: "Visual Studio Code".into(),
            },
            QuickApp {
                id: "org.gimp.GIMP.desktop".into(),
                name: "GIMP".into(),
            },
        ]
    }

    #[test]
    fn item_folder_menu_includes_pin_apps_terminal_and_more() {
        let target = ContextTarget::Item {
            is_dir: true,
            is_archive: false,
            is_fav: false,
            is_pinned: false,
        };
        let menu = build_menu(&target, &sample_apps());
        let ids: Vec<&str> = menu.iter().map(|e| e.action_id).collect();
        assert_eq!(
            ids,
            vec![
                "open",
                "open-new-tab",
                "open-new-window",
                "pin",
                "toggle-fav",
                "compress-submenu",
                "copy-path",
                "properties",
                "open-quick-app",
                "open-quick-app",
                "open-terminal",
                "open-admin",
                "more-options",
            ]
        );
        assert_eq!(menu[8].label, "Abrir en Visual Studio Code");
        assert_eq!(menu[8].payload, "code.desktop");
        assert!(menu[5].submenu);
        assert!(menu[5].separator_before);
    }

    #[test]
    fn item_archive_menu_offers_extract_and_open_with() {
        let target = ContextTarget::Item {
            is_dir: false,
            is_archive: true,
            is_fav: true,
            is_pinned: false,
        };
        let menu = build_menu(&target, &[]);
        let ids: Vec<&str> = menu.iter().map(|e| e.action_id).collect();
        assert!(ids.contains(&"extract-all"));
        assert!(ids.contains(&"extract-here"));
        assert!(ids.contains(&"open-with"));
        assert!(!ids.contains(&"open-admin"));
        assert!(menu.iter().any(|e| e.label == "Quitar de Favoritos"));
    }

    #[test]
    fn sidebar_folder_and_drive_menus_carry_path_payload() {
        let folder = ContextTarget::SidebarFolder {
            path: PathBuf::from("/home/demo/Projects"),
            is_pinned: true,
            is_drive: false,
        };
        let menu = build_menu(&folder, &sample_apps());
        assert!(menu.iter().any(|e| e.action_id == "sidebar-unpin"));
        assert!(
            menu.iter()
                .any(|e| e.action_id == "sidebar-new" && e.submenu)
        );
        assert!(menu.iter().any(|e| e.action_id == "sidebar-quick-app"
            && e.payload == "code.desktop|/home/demo/Projects"));

        let drive = ContextTarget::SidebarFolder {
            path: PathBuf::from("/media/demo/USB"),
            is_pinned: false,
            is_drive: true,
        };
        let drive_menu = build_menu(&drive, &[]);
        assert!(drive_menu.iter().any(|e| e.action_id == "sidebar-format"));
        assert!(drive_menu.iter().any(|e| e.action_id == "sidebar-eject"));
        assert!(drive_menu.iter().all(|e| e.payload == "/media/demo/USB"));
    }

    #[test]
    fn empty_menu_matches_windows_11_background_order() {
        let menu = build_menu(&ContextTarget::Empty, &[]);
        let ids: Vec<&str> = menu.iter().map(|e| e.action_id).collect();
        assert_eq!(
            ids,
            vec![
                "view-menu",
                "sort-menu",
                "group-menu",
                "refresh",
                "paste",
                "undo",
                "new-menu",
                "properties",
                "open-terminal",
                "more-options",
            ]
        );
    }
}
