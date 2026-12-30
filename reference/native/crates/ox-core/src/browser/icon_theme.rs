// SPDX-License-Identifier: AGPL-3.0-only
//! Freedesktop icon theme detection and file resolution without GTK.
//!
//! Resolves `.png` and `.svg` icon files from standard user and system icon
//! directories (`~/.local/share/icons`, `/usr/share/icons`, and OpenXplorer's
//! downloaded pack directory) following theme inheritance in `index.theme`.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::listing::FileKind;

/// Standard Freedesktop icon subdirectories searched inside a theme.
const ICON_CATEGORIES: [&str; 7] = [
    "places",
    "mimetypes",
    "apps",
    "devices",
    "actions",
    "status",
    "categories",
];

/// Fixed pixel sizes recognized in standard icon themes.
const FIXED_SIZES: [u32; 8] = [256, 128, 64, 48, 32, 24, 22, 16];

/// User-selectable icon theme choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    /// Follow the desktop's active icon theme.
    #[default]
    System,
    /// Papirus Dark icon theme.
    PapirusDark,
    /// Numix icon theme.
    Numix,
    /// Flat Remix Blue icon theme.
    FlatRemixBlue,
}

impl ThemeChoice {
    /// Convert a persisted settings index (`0..=3`) into a [`ThemeChoice`].
    pub fn from_index(index: usize) -> Self {
        match index % 4 {
            1 => Self::PapirusDark,
            2 => Self::Numix,
            3 => Self::FlatRemixBlue,
            _ => Self::System,
        }
    }

    /// Human-readable label shown in the Settings UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Sistema",
            Self::PapirusDark => "Papirus Dark",
            Self::Numix => "Numix",
            Self::FlatRemixBlue => "Flat Remix Blue",
        }
    }

    /// Candidate Freedesktop theme directory names for this choice.
    ///
    /// Returns an empty slice for [`ThemeChoice::System`], whose active theme
    /// name is resolved dynamically via [`detect_system_icon_theme`].
    pub fn theme_names(self) -> &'static [&'static str] {
        match self {
            Self::System => &[],
            Self::PapirusDark => &["Papirus-Dark", "Papirus"],
            Self::Numix => &["Numix"],
            Self::FlatRemixBlue => &[
                "Flat-Remix-Blue-Dark",
                "Flat-Remix-Blue-Light",
                "Flat-Remix-Blue",
            ],
        }
    }
}

/// Detect the active desktop icon theme name without linking GTK.
///
/// Queries `gsettings` first, then falls back to `~/.config/gtk-4.0/settings.ini`
/// and `~/.config/gtk-3.0/settings.ini`, and finally `"Adwaita"`.
pub fn detect_system_icon_theme() -> String {
    if let Some(theme) = detect_from_gsettings() {
        return theme;
    }
    if let Some(config_dir) = user_config_dir() {
        for sub in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
            if let Ok(contents) = fs::read_to_string(config_dir.join(sub)) {
                if let Some(theme) = parse_gtk_settings_icon_theme(&contents) {
                    return theme;
                }
            }
        }
    }
    String::from("Adwaita")
}

/// Parse `gtk-icon-theme-name` from the text of a GTK `settings.ini` file.
pub fn parse_gtk_settings_icon_theme(contents: &str) -> Option<String> {
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[')
        {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("gtk-icon-theme-name") {
                let cleaned = value.trim().trim_matches(|c| c == '"' || c == '\'').trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_owned());
                }
            }
        }
    }
    None
}

/// Search standard user and system icon directories for the best matching icon file.
///
/// Looks in `~/.local/share/icons`, OpenXplorer's private downloaded pack
/// directory, `/usr/local/share/icons`, and `/usr/share/icons`, checking size
/// subdirectories (`256x256`, `128x128`, `64x64`, `48x48`, `scalable`,
/// `places`, `mimetypes`, etc.) and returning the best existing `.png` or `.svg`.
pub fn find_icon_file(
    theme: ThemeChoice,
    icon_names: &[&str],
    preferred_size: u32,
) -> Option<PathBuf> {
    let roots = default_icon_roots(theme);
    let detected;
    let initial_themes: Vec<&str> = match theme {
        ThemeChoice::System => {
            detected = detect_system_icon_theme();
            vec![detected.as_str(), "Adwaita", "hicolor"]
        }
        _ => {
            let mut names: Vec<&str> = theme.theme_names().to_vec();
            names.push("hicolor");
            names
        }
    };
    find_icon_file_in(&roots, &initial_themes, icon_names, preferred_size)
}

/// Search `roots` for the best matching `.png` or `.svg` icon file.
///
/// Follows `Inherits=` chains declared in `index.theme` files while guarding
/// against cycles. Useful for deterministic testing with temporary directories.
pub fn find_icon_file_in(
    roots: &[PathBuf],
    theme_names: &[&str],
    icon_names: &[&str],
    preferred_size: u32,
) -> Option<PathBuf> {
    if icon_names.is_empty() || roots.is_empty() {
        return None;
    }

    let ordered_themes = expand_theme_chain(roots, theme_names);
    let ordered_sizes = ranked_sizes(preferred_size);

    for theme_name in &ordered_themes {
        for root in roots {
            let theme_dir = root.join(theme_name);
            if !theme_dir.is_dir() {
                continue;
            }
            if let Some(found) =
                search_theme_dir(&theme_dir, icon_names, &ordered_sizes, preferred_size)
            {
                return Some(found);
            }
        }
    }

    None
}

/// Return whether the selected icon theme is installed on this system.
///
/// [`ThemeChoice::System`] is always considered installed.
pub fn theme_installed(theme: ThemeChoice) -> bool {
    let roots = default_icon_roots(theme);
    theme_installed_in(&roots, theme)
}

/// Return whether `theme` is installed in any of the given icon search `roots`.
pub fn theme_installed_in(roots: &[PathBuf], theme: ThemeChoice) -> bool {
    if theme == ThemeChoice::System {
        return true;
    }
    theme.theme_names().iter().any(|name| {
        roots
            .iter()
            .any(|root| root.join(name).join("index.theme").is_file())
    })
}

/// Standard Freedesktop icon names for regular folders, in priority order.
pub fn folder_icon_names() -> &'static [&'static str] {
    &["folder", "inode-directory", "folder-visiting"]
}

/// Standard Freedesktop MIME icon names for a [`FileKind`], in priority order.
pub fn mime_icon_names(kind: FileKind) -> &'static [&'static str] {
    match kind {
        FileKind::Folder => folder_icon_names(),
        FileKind::Image => &["image-x-generic", "image-png", "image-jpeg"],
        FileKind::Video => &["video-x-generic", "video-mp4"],
        FileKind::Audio => &["audio-x-generic", "audio-mpeg"],
        FileKind::Pdf => &["application-pdf", "x-office-document", "text-x-generic"],
        FileKind::Document => &[
            "x-office-document",
            "application-vnd.oasis.opendocument.text",
            "text-x-generic",
        ],
        FileKind::Sheet => &["x-office-spreadsheet", "text-csv", "x-office-document"],
        FileKind::Archive => &[
            "package-x-generic",
            "application-zip",
            "application-x-archive",
        ],
        FileKind::Code => &[
            "text-x-script",
            "text-x-generic",
            "application-x-executable",
        ],
        FileKind::Text => &["text-x-generic", "text-plain"],
        FileKind::File => &["text-x-generic", "application-octet-stream", "unknown"],
    }
}

fn detect_from_gsettings() -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let trimmed = text.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn user_config_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
}

fn user_data_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("XDG_DATA_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
}

fn default_icon_roots(theme: ThemeChoice) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(data_dir) = user_data_dir() {
        // OpenXplorer's private downloaded icon-pack directory, if present.
        for name in theme.theme_names() {
            let pack_root = data_dir.join("winspace").join("icon-themes").join(name);
            if pack_root.is_dir() {
                roots.push(pack_root);
            }
        }
        roots.push(data_dir.join("icons"));
    }
    roots.push(PathBuf::from("/usr/local/share/icons"));
    roots.push(PathBuf::from("/usr/share/icons"));
    roots
}

fn expand_theme_chain(roots: &[PathBuf], initial: &[&str]) -> Vec<String> {
    let mut visited = HashSet::new();
    let mut order = Vec::new();
    let mut queue: Vec<String> = initial
        .iter()
        .filter(|name| !name.trim().is_empty())
        .map(|name| (*name).to_owned())
        .collect();

    let mut cursor = 0;
    while cursor < queue.len() {
        let current = queue[cursor].clone();
        cursor += 1;
        if !visited.insert(current.clone()) {
            continue;
        }
        order.push(current.clone());

        for root in roots {
            let index_file = root.join(&current).join("index.theme");
            if let Ok(contents) = fs::read_to_string(index_file) {
                for parent in parse_inherits(&contents) {
                    if !visited.contains(&parent) {
                        queue.push(parent);
                    }
                }
                break;
            }
        }
    }
    order
}

fn parse_inherits(contents: &str) -> Vec<String> {
    let mut in_header = false;
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_header = line.eq_ignore_ascii_case("[Icon Theme]");
            continue;
        }
        if !in_header {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("Inherits") {
                return value
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
            }
        }
    }
    Vec::new()
}

fn ranked_sizes(preferred_size: u32) -> Vec<u32> {
    let mut sizes = FIXED_SIZES.to_vec();
    sizes.sort_by_key(|&size| {
        let is_smaller = u8::from(size < preferred_size);
        let distance = size.abs_diff(preferred_size);
        (is_smaller, distance)
    });
    sizes
}

fn search_theme_dir(
    theme_dir: &Path,
    icon_names: &[&str],
    ordered_sizes: &[u32],
    preferred_size: u32,
) -> Option<PathBuf> {
    for &icon_name in icon_names {
        // 1. Exact or larger fixed sizes first (sharpest raster/SVG match).
        for &size in ordered_sizes.iter().filter(|&&s| s >= preferred_size) {
            if let Some(path) = find_in_size_bucket(theme_dir, size, icon_name) {
                return Some(path);
            }
        }
        // 2. Scalable vector directories.
        if let Some(path) = find_in_scalable(theme_dir, icon_name) {
            return Some(path);
        }
        // 3. Smaller fixed sizes in descending proximity.
        for &size in ordered_sizes.iter().filter(|&&s| s < preferred_size) {
            if let Some(path) = find_in_size_bucket(theme_dir, size, icon_name) {
                return Some(path);
            }
        }
        // 4. Direct category folders (e.g. `<theme>/places/folder.svg`).
        for category in ICON_CATEGORIES {
            let dir = theme_dir.join(category);
            if let Some(path) = find_icon_with_ext(&dir, icon_name, &["png", "svg"]) {
                return Some(path);
            }
        }
    }
    None
}

fn find_in_size_bucket(theme_dir: &Path, size: u32, icon_name: &str) -> Option<PathBuf> {
    let nxn = format!("{size}x{size}");
    let n = size.to_string();

    // Layout A: `<theme>/<size>x<size>/<category>/<icon>.{png,svg}` (Papirus, Adwaita, hicolor)
    let nxn_dir = theme_dir.join(&nxn);
    if nxn_dir.is_dir() {
        for category in ICON_CATEGORIES {
            if let Some(path) = find_icon_with_ext(&nxn_dir.join(category), icon_name, &["png", "svg"])
            {
                return Some(path);
            }
        }
    }

    // Layout B: `<theme>/<size>/<category>/<icon>.{png,svg}` (Numix, Flat-Remix)
    let n_dir = theme_dir.join(&n);
    if n_dir.is_dir() {
        for category in ICON_CATEGORIES {
            if let Some(path) = find_icon_with_ext(&n_dir.join(category), icon_name, &["png", "svg"])
            {
                return Some(path);
            }
        }
    }

    // Layout C: `<theme>/<category>/<size>/<icon>.{png,svg}` (Breeze, Flat-Remix)
    for category in ICON_CATEGORIES {
        let cat_dir = theme_dir.join(category);
        if !cat_dir.is_dir() {
            continue;
        }
        if let Some(path) = find_icon_with_ext(&cat_dir.join(&n), icon_name, &["png", "svg"]) {
            return Some(path);
        }
        if let Some(path) = find_icon_with_ext(&cat_dir.join(&nxn), icon_name, &["png", "svg"]) {
            return Some(path);
        }
    }

    None
}

fn find_in_scalable(theme_dir: &Path, icon_name: &str) -> Option<PathBuf> {
    let scalable_dir = theme_dir.join("scalable");
    if scalable_dir.is_dir() {
        for category in ICON_CATEGORIES {
            if let Some(path) =
                find_icon_with_ext(&scalable_dir.join(category), icon_name, &["svg", "png"])
            {
                return Some(path);
            }
        }
    }
    for category in ICON_CATEGORIES {
        let dir = theme_dir.join(category).join("scalable");
        if let Some(path) = find_icon_with_ext(&dir, icon_name, &["svg", "png"]) {
            return Some(path);
        }
    }
    None
}

fn find_icon_with_ext(dir: &Path, icon_name: &str, extensions: &[&str]) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    for ext in extensions {
        let candidate = dir.join(format!("{icon_name}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent directories");
        }
        fs::write(path, b"icon").expect("write dummy icon");
    }

    #[test]
    fn theme_choice_index_labels_and_names() {
        assert_eq!(ThemeChoice::from_index(0), ThemeChoice::System);
        assert_eq!(ThemeChoice::from_index(1), ThemeChoice::PapirusDark);
        assert_eq!(ThemeChoice::from_index(2), ThemeChoice::Numix);
        assert_eq!(ThemeChoice::from_index(3), ThemeChoice::FlatRemixBlue);
        assert_eq!(ThemeChoice::from_index(4), ThemeChoice::System);

        assert_eq!(ThemeChoice::System.label(), "Sistema");
        assert_eq!(ThemeChoice::PapirusDark.label(), "Papirus Dark");
        assert_eq!(ThemeChoice::Numix.label(), "Numix");
        assert_eq!(ThemeChoice::FlatRemixBlue.label(), "Flat Remix Blue");

        assert!(ThemeChoice::System.theme_names().is_empty());
        assert!(ThemeChoice::PapirusDark
            .theme_names()
            .contains(&"Papirus-Dark"));
        assert!(ThemeChoice::Numix.theme_names().contains(&"Numix"));
        assert!(ThemeChoice::FlatRemixBlue
            .theme_names()
            .contains(&"Flat-Remix-Blue-Dark"));
    }

    #[test]
    fn parses_gtk_settings_ini_icon_theme() {
        let ini = r#"
# User settings
[Settings]
gtk-application-prefer-dark-theme=1
gtk-icon-theme-name = "Papirus-Dark"
"#;
        assert_eq!(
            parse_gtk_settings_icon_theme(ini).as_deref(),
            Some("Papirus-Dark")
        );

        let single_quoted = "[Settings]\ngtk-icon-theme-name='Numix'\n";
        assert_eq!(
            parse_gtk_settings_icon_theme(single_quoted).as_deref(),
            Some("Numix")
        );

        let missing = "[Settings]\ngtk-theme-name=Adwaita\n";
        assert_eq!(parse_gtk_settings_icon_theme(missing), None);
    }

    #[test]
    fn resolves_preferred_size_and_falls_back_to_scalable_and_smaller() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();
        let theme = root.join("Papirus-Dark");

        touch(&theme.join("index.theme"));
        touch(&theme.join("48x48/places/folder.svg"));
        touch(&theme.join("128x128/places/folder.png"));
        touch(&theme.join("scalable/places/folder.svg"));

        // Exact 48px match.
        let found_48 = find_icon_file_in(
            std::slice::from_ref(&root),
            &["Papirus-Dark"],
            folder_icon_names(),
            48,
        );
        assert_eq!(found_48, Some(theme.join("48x48/places/folder.svg")));

        // 64px prefers next larger (128x128) over smaller (48x48).
        let found_64 = find_icon_file_in(
            std::slice::from_ref(&root),
            &["Papirus-Dark"],
            folder_icon_names(),
            64,
        );
        assert_eq!(found_64, Some(theme.join("128x128/places/folder.png")));

        // 256px has no >=256 fixed icon, so it selects scalable before 128x128.
        let found_256 = find_icon_file_in(
            std::slice::from_ref(&root),
            &["Papirus-Dark"],
            folder_icon_names(),
            256,
        );
        assert_eq!(found_256, Some(theme.join("scalable/places/folder.svg")));
    }

    #[test]
    fn resolves_breeze_and_numix_directory_layouts() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();

        // Numix style: <size>/<category>/<icon>.svg
        let numix_icon = root.join("Numix/64/mimetypes/application-pdf.svg");
        touch(&numix_icon);

        // Breeze style: <category>/<size>/<icon>.svg
        let breeze_icon = root.join("Breeze/mimetypes/48/image-x-generic.svg");
        touch(&breeze_icon);

        let found_pdf = find_icon_file_in(
            std::slice::from_ref(&root),
            &["Numix"],
            mime_icon_names(FileKind::Pdf),
            64,
        );
        assert_eq!(found_pdf, Some(numix_icon));

        let found_img = find_icon_file_in(
            std::slice::from_ref(&root),
            &["Breeze"],
            mime_icon_names(FileKind::Image),
            48,
        );
        assert_eq!(found_img, Some(breeze_icon));
    }

    #[test]
    fn follows_index_theme_inheritance_without_cycles() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();

        fs::create_dir_all(root.join("ChildTheme")).expect("create child");
        fs::write(
            root.join("ChildTheme/index.theme"),
            "[Icon Theme]\nName=Child\nInherits=ParentTheme,ChildTheme\n",
        )
        .expect("write child index");

        fs::create_dir_all(root.join("ParentTheme")).expect("create parent");
        fs::write(
            root.join("ParentTheme/index.theme"),
            "[Icon Theme]\nName=Parent\nInherits=ChildTheme,hicolor\n",
        )
        .expect("write parent index");

        let inherited_icon = root.join("ParentTheme/64x64/mimetypes/package-x-generic.png");
        touch(&inherited_icon);

        let found = find_icon_file_in(
            std::slice::from_ref(&root),
            &["ChildTheme"],
            mime_icon_names(FileKind::Archive),
            64,
        );
        assert_eq!(found, Some(inherited_icon));

        let missing = find_icon_file_in(
            std::slice::from_ref(&root),
            &["ChildTheme"],
            &["non-existent-icon"],
            64,
        );
        assert_eq!(missing, None);
    }

    #[test]
    fn theme_installed_checks_index_theme_in_roots() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();

        assert!(theme_installed_in(
            std::slice::from_ref(&root),
            ThemeChoice::System
        ));
        assert!(!theme_installed_in(
            std::slice::from_ref(&root),
            ThemeChoice::PapirusDark
        ));
        assert!(!theme_installed_in(
            std::slice::from_ref(&root),
            ThemeChoice::Numix
        ));

        touch(&root.join("Papirus-Dark/index.theme"));
        assert!(theme_installed_in(
            std::slice::from_ref(&root),
            ThemeChoice::PapirusDark
        ));
        assert!(!theme_installed_in(
            std::slice::from_ref(&root),
            ThemeChoice::FlatRemixBlue
        ));
    }

    #[test]
    fn mime_icon_names_cover_all_file_kinds() {
        let kinds = [
            FileKind::File,
            FileKind::Audio,
            FileKind::Folder,
            FileKind::Archive,
            FileKind::Code,
            FileKind::Document,
            FileKind::Pdf,
            FileKind::Text,
            FileKind::Sheet,
            FileKind::Image,
            FileKind::Video,
        ];
        for kind in kinds {
            assert!(
                !mime_icon_names(kind).is_empty(),
                "expected icon names for {kind:?}"
            );
        }
        assert_eq!(mime_icon_names(FileKind::Folder), folder_icon_names());
    }
}
