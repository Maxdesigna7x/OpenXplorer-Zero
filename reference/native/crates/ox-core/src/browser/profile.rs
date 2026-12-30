// SPDX-License-Identifier: AGPL-3.0-only
//! Per-frontend session and preferences. Callers supply the storage path.
use super::listing::{Sort, View};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
/// Persisted state for one tab, ordered by pane.
pub struct Layout {
    /// Local paths for the panes.
    pub paths: Vec<PathBuf>,
    /// Active pane index.
    pub focus: usize,
    /// Grouping enabled per pane.
    pub groups: Vec<bool>,
    /// File layout per pane.
    pub views: Vec<View>,
    /// Hidden-file visibility per pane.
    pub hidden: Vec<bool>,
    /// Sort key and descending flag.
    pub sorting: Vec<(Sort, bool)>,
    /// Relative names to reselect.
    pub selections: Vec<Vec<PathBuf>>,
    /// First visible row per pane.
    pub scrolls: Vec<usize>,
    /// Active query per pane.
    pub searches: Vec<String>,
    /// Optional virtual targets to restore.
    pub locations: Vec<Option<super::navigation::Visit>>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
/// Window session in the local profile.
pub struct Session {
    /// Tabs in visible order.
    pub tabs: Vec<Layout>,
    /// Active tab index.
    pub active: usize,
    /// Whether to display the details pane.
    pub details: bool,
    /// Relative font size adjustment.
    pub zoom: i32,
    /// Window dimensions in logical pixels.
    pub size: (i32, i32),
    /// Whether to display the folder tree.
    pub tree: bool,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
/// Saved window preferences and bounded per-folder overrides.
pub struct Choices {
    /// Fallback view, sort, descending, hidden and grouping flags.
    pub default_view: Option<(View, Sort, bool, bool, bool)>,
    /// Use the high contrast theme.
    pub contrast: bool,
    /// Folders with grouping enabled.
    pub grouped: Vec<PathBuf>,
    /// Show selection checkboxes.
    pub boxes: bool,
    /// Hide file extensions.
    pub hide_ext: bool,
    /// Enable video previews.
    pub video: bool,
    /// Whether to display the details pane.
    pub details: bool,
    /// Relative font size adjustment.
    pub zoom: i32,
    /// Visible column bit mask.
    pub columns: u8,
    /// Whether to display the folder tree.
    pub tree: bool,
    /// Recent overrides with path, layout, sort, descending and hidden flags.
    pub folders: Vec<(PathBuf, View, Sort, bool, bool)>,
}
/// Atomically replace a JSON file using a sibling temporary file.
pub fn save<T: Serialize>(file: &Path, v: &T) -> io::Result<()> {
    let root = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(root)?;
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer(&mut tmp, v)?;
    tmp.persist(file)?;
    Ok(())
}
/// Load JSON using safe defaults for missing or damaged files.
pub fn read<T: serde::de::DeserializeOwned + Default>(file: &Path) -> T {
    fs::File::open(file)
        .ok()
        .and_then(|f| serde_json::from_reader(f).ok())
        .unwrap_or_default()
}

impl Choices {
    /// Resolve a folder override or fall back to the default view.
    pub fn for_path(&self, path: &Path) -> Option<(View, Sort, bool, bool, bool)> {
        self.folders
            .iter()
            .find(|(k, ..)| k == path)
            .map(|(key, v, s, r, h)| (*v, *s, *r, *h, self.grouped.contains(key)))
            .or(self.default_view)
    }
    /// Update one folder without growing the preference list beyond 256 entries.
    pub fn remember(
        &mut self,
        path: PathBuf,
        view: View,
        sort: Sort,
        reverse: bool,
        hidden: bool,
        grouped: bool,
    ) {
        self.folders.retain(|(key, ..)| key != &path);
        self.folders
            .insert(0, (path.clone(), view, sort, reverse, hidden));
        self.folders.truncate(256);
        self.grouped.retain(|key| key != &path);
        if grouped {
            self.grouped.insert(0, path);
            self.grouped.truncate(256)
        }
    }
}
#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
/// Portable preferences for the local file-browser profile.
pub struct Options {
    /// Open folders in separate windows.
    pub separate: bool,
    /// Hide the recent files shortcut.
    pub hide_recent: bool,
    /// Limit searches to the current directory.
    pub shallow: bool,
    /// Search eligible file contents.
    pub search_contents: bool,
    /// Start a search instead of selecting by prefix.
    pub type_search: bool,
    /// Start with split panes.
    pub split: bool,
    /// Insert tabs immediately after the active one.
    pub after: bool,
    /// Show the complete path in the address bar.
    pub full_path: bool,
    /// Open compressed files in the desktop application.
    pub external_archives: bool,
    /// Compression preset index.
    pub level: usize,
    /// Skip the confirmation before moving to the recycle bin.
    pub skip_trash: bool,
    /// Confirm before closing a multi-tab window.
    pub confirm_close: bool,
    /// Disable image thumbnails.
    pub no_images: bool,
    /// Explicit opt-in for previews on remote file systems.
    pub network_previews: bool,
    /// Only use selection boxes with Control held.
    pub ctrl_boxes: bool,
    /// Disable text previews.
    pub no_text: bool,
    /// Prefer the classic context menu.
    pub classic: bool,
    /// Sidebar size preset.
    pub sidebar: usize,
    /// Ignore folder-specific views.
    pub no_views: bool,
    /// Start at the computer location.
    pub startup_pc: bool,
    /// Show the virtual Home instead of the home directory.
    pub home_quick: bool,
    /// Watch explicitly indexed roots for changes.
    pub watch_index: bool,
    /// Network interval preset for one minute, five minutes or thirty seconds.
    pub network_delay: usize,
    /// Collapse pinned folders on Home.
    pub home_fold: bool,
    /// Icon grid gap in logical pixels (`0` uses default 10).
    pub grid_gap: i32,
    /// Icon grid padding in logical pixels (`0` uses default 12).
    pub grid_padding: i32,
    /// Card corner radius in logical pixels (`0` uses default 10).
    pub corner_radius: i32,
    /// Folder icon colour palette index (`0` = default yellow).
    pub folder_color: usize,
    /// Use accent blue for file selection in icon view (`None` = true).
    pub blue_selection: Option<bool>,
    /// Custom sidebar width in logical pixels (`0` = automatic preset).
    pub side_width: i32,
    /// Folder preview mode (`0` = 2 peeking thumbs, `1` = single cover, `2` = off).
    pub folder_preview: usize,
    /// Selected icon theme preset (`0` = System, `1` = Papirus Dark, `2` = Numix, `3` = Flat Remix).
    pub icon_theme: usize,
    /// Global UI text size in percent (`0` uses default 100, range 80..=200).
    pub text_size: u32,
    /// Custom startup folder path when non-empty.
    pub startup_folder: String,
    /// Keep background readiness enabled.
    pub stay_ready: bool,
    /// Open folders requested by other apps in a new window.
    pub external_new_window: bool,
    /// Switch between split panes with the Tab key (`None` = true).
    pub tab_switches_split: Option<bool>,
    /// Show the full path in the window title bar.
    pub full_path_in_title: bool,
    /// Open new windows with an editable address bar.
    pub editable_location: bool,
    /// Theme mode preset (`0` = Manual light/dark, `1` = Follow system).
    pub theme_system: bool,
    /// Prefer the desktop font when available (`None` = true).
    pub desktop_font: Option<bool>,
    /// Independent folder icon colour palette index in Details view (`0` = match grid).
    pub detail_folder_color: usize,
    /// Use compact row density in file lists.
    pub compact_density: bool,
    /// Hide expand chevrons in the sidebar navigation tree.
    pub hide_expand_arrows: bool,
    /// Context menu style (`0` = Windows 11 compact, `1` = Windows 10 classic).
    pub menu_style: usize,
    /// Preload hovered folders in the background.
    pub preload_folders: bool,
    /// Display relative dates (`Hoy`, `Ayer`) in Details view (`None` = true).
    pub relative_dates: Option<bool>,
    /// Show item counts for folders in Details view.
    pub count_folder_items: bool,
    /// Allow expanding folders inline in Details view.
    pub expandable_folders: bool,
    /// Move replaced files to Trash instead of unlinking permanently.
    pub recycle_replaced: bool,
    /// Paste clipboard images as new `.png` files (`None` = true).
    pub paste_images: Option<bool>,
    /// Also place plain-text paths on the clipboard when copying files.
    pub copy_paths_text: bool,
    /// Skip thumbnails for files larger than 50 MiB (`None` = true).
    pub skip_large_previews: Option<bool>,
    /// Activate files and folders with a single click.
    pub single_click: bool,
    /// Open ZIP files in a popup/tab instead of inline browsing.
    pub zip_popup: bool,
    /// Confirm before permanently deleting files (`None` = true).
    pub confirm_delete: Option<bool>,
    /// Confirm before emptying the Trash (`None` = true).
    pub confirm_empty_trash: Option<bool>,
    /// Ask before executing programs and scripts (`None` = true).
    pub confirm_run_programs: Option<bool>,
    /// Show the search filter bar during searches (`None` = true).
    pub show_filter_bar: Option<bool>,
    /// Automatically index pinned folders.
    pub index_pinned: bool,
    /// Automatically index frequently opened folders.
    pub index_frequent: bool,
    /// Show the bottom status bar (`None` = true).
    pub show_status_bar: Option<bool>,
    /// Format permissions in octal (e.g. `0755`) instead of symbolic (`rwxr-xr-x`).
    pub perm_octal: bool,
    /// Custom width in px for the Modified date column (`0` = default 152).
    pub col_date_w: i32,
    /// Custom width in px for the Type column (`0` = default 123).
    pub col_type_w: i32,
    /// Custom width in px for the Size column (`0` = default 92).
    pub col_size_w: i32,
}
// A window owns only the fields changed since it took its snapshot.
// Lock a separate inode because workspace::save replaces options.json.
impl Options {
    fn merge(&self, base: &Self, latest: Self) -> io::Result<Self> {
        let before = serde_json::to_value(base)?;
        let mut value = serde_json::to_value(latest)?;
        let changes = serde_json::to_value(self)?;
        for (key, v) in changes.as_object().unwrap() {
            if before[key] != *v {
                value[key] = v.clone()
            }
        }
        Ok(serde_json::from_value(value)?)
    }
    /// Merge edited fields under a lock and atomically persist the new snapshot.
    pub fn commit(&self, base: &Self, root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let lock = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("options.lock"))?;
        lock.lock()?;
        let next = self.merge(base, read(&root.join("options.json")))?;
        save(&root.join("options.json"), &next)?;
        Ok(next)
    }
}
#[test]
fn simultaneous_settings_keep_independent_edits() {
    let base = Options::default();
    let a = Options {
        split: true,
        ..base.clone()
    };
    let b = Options {
        level: 2,
        ..base.clone()
    };
    let merged = a.merge(&base, b).unwrap();
    assert!(merged.split);
    assert_eq!(merged.level, 2);
}

/// Read the ordered local pin list shared by the sidebar and computer view.
pub fn pins(root: &Path) -> Vec<PathBuf> {
    fs::read_to_string(root.join("pins"))
        .unwrap_or_default()
        .lines()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect()
}
/// Re-read under a separate lock and commit atomically. Return only saved pins.
pub fn toggle_pin(root: &Path, path: PathBuf) -> io::Result<Vec<PathBuf>> {
    use io::Write;
    if !path.is_absolute() || path.to_str().is_none_or(|s| s.contains(['\r', '\n'])) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(root)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("pins.lock"))?;
    lock.lock()?;
    let mut current = pins(root);
    if current.contains(&path) {
        current.retain(|p| p != &path)
    } else {
        current.push(path)
    }
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    for pin in &current {
        writeln!(tmp, "{}", pin.display())?;
    }
    tmp.persist(root.join("pins"))?;
    Ok(current)
}

/// Legacy profile markers kept compatible with previous Zero releases.
#[derive(Clone, Copy)]
pub enum Marker {
    /// Restore open locations at launch.
    Restore,
    /// Use the light theme.
    Light,
}
impl Marker {
    fn path(self, base: &Path) -> PathBuf {
        base.join(match self {
            Self::Restore => "restore",
            Self::Light => "light",
        })
    }
    /// Read a switch from this profile only.
    pub fn enabled(self, base: &Path) -> bool {
        self.path(base).exists()
    }
    /// Save a switch without following a symlink to another file.
    pub fn set(self, base: &Path, enabled: bool) -> io::Result<()> {
        let path = self.path(base);
        if enabled {
            fs::create_dir_all(base)?;
            match fs::File::create_new(&path) {
                Ok(_) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && path.is_file() => Ok(()),
                Err(e) => Err(e),
            }
        } else {
            match fs::remove_file(path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            }
        }
    }
}
