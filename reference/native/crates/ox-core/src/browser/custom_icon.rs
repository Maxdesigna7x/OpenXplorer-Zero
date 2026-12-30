// SPDX-License-Identifier: AGPL-3.0-only
//! Folder custom icons (`metadata::custom-icon`), quick desktop application
//! discovery for context menus, and `.tar.gz` / `.7z` archive compression.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gio::prelude::*;

use crate::integration::{editor_shortcuts, ApplicationInfo, APP_ID};
use crate::versions::PreviousVersions;

/// `GVfs` metadata attribute storing a folder's custom icon URI (`file://...`).
pub const CUSTOM_ICON_ATTR: &str = "metadata::custom-icon";

/// `GVfs` metadata attribute storing a folder's named theme icon.
const CUSTOM_ICON_NAME_ATTR: &str = "metadata::custom-icon-name";

/// Maximum number of quick desktop applications shown inline in a context menu.
pub const MAX_QUICK_APPS: usize = 2;

/// A desktop application shortcut offered inline in a context menu
/// (for example "Open in Visual Studio Code", GIMP, or VLC).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickApp {
    /// Desktop entry identifier (e.g. `code.desktop`).
    pub id: String,
    /// Human-readable application display name (e.g. `Visual Studio Code`).
    pub name: String,
}

/// Reads the `GVfs` `metadata::custom-icon` attribute of `path` without
/// following symbolic links.
///
/// Returns `None` when the attribute is unset, empty, or cannot be queried.
pub fn get_custom_icon(path: &Path) -> Option<String> {
    let file = gio::File::for_path(path);
    let info = file
        .query_info(
            CUSTOM_ICON_ATTR,
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let value = info.attribute_as_string(CUSTOM_ICON_ATTR)?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Stores `icon_path` as a `file://...` URI in `metadata::custom-icon` on
/// `path`, or clears the attribute when `icon_path` is `None`.
///
/// For snapshot/read-only validation against [`PreviousVersions`], use
/// [`set_custom_icon_protected`].
///
/// # Errors
///
/// Returns an error string if GIO refuses to write the metadata attribute or
/// if clearing the attribute via `gio set -t unset` fails.
pub fn set_custom_icon(path: &Path, icon_path: Option<&Path>) -> Result<(), String> {
    set_custom_icon_protected(path, icon_path, None)
}

/// Stores or clears `metadata::custom-icon` on `path`, first validating write
/// protection against `versions` when provided.
///
/// # Errors
///
/// Returns an error string if `path` is inside a read-only previous version,
/// if `icon_path` does not exist, or if GIO fails to update the metadata.
pub fn set_custom_icon_protected(
    path: &Path,
    icon_path: Option<&Path>,
    versions: Option<&PreviousVersions>,
) -> Result<(), String> {
    let file = gio::File::for_path(path);
    let target_uri: String = file.uri().into();

    if let Some(prev) = versions {
        prev.check_writable(&target_uri)
            .map_err(|err| err.to_string())?;
    }

    match icon_path {
        Some(icon) => {
            if !icon.exists() {
                return Err(format!("Icon file does not exist: {}", icon.display()));
            }
            let icon_uri: String = gio::File::for_path(icon).uri().into();
            file.set_attribute_string(
                CUSTOM_ICON_ATTR,
                &icon_uri,
                gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
                gio::Cancellable::NONE,
            )
            .map_err(|err| err.to_string())?;
            // Clear any legacy named theme icon so the file URI takes precedence.
            let _ = clear_metadata_attribute(&target_uri, CUSTOM_ICON_NAME_ATTR);
            Ok(())
        }
        None => {
            // GIO's safe Rust bindings cannot pass `FileAttributeType::Invalid`
            // directly to `g_file_set_attribute`, so unset via `gio set -t unset`
            // without a shell (matching GNOME Files and original OpenXplorer).
            clear_metadata_attribute(&target_uri, CUSTOM_ICON_ATTR)?;
            let _ = clear_metadata_attribute(&target_uri, CUSTOM_ICON_NAME_ATTR);
            Ok(())
        }
    }
}

/// Clears a single `GVfs` metadata key on `uri` using `gio set -t unset`.
fn clear_metadata_attribute(uri: &str, key: &str) -> Result<(), String> {
    let output = Command::new("gio")
        .args(["set", "-t", "unset", "--", uri, key])
        .output()
        .map_err(|err| format!("Failed to invoke gio: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if stderr.is_empty() {
            Err(format!("gio set -t unset exited with {}", output.status))
        } else {
            Err(stderr)
        }
    }
}

/// Discovers up to [`MAX_QUICK_APPS`] useful desktop applications for `path`
/// (code editors such as Visual Studio Code first, then applications registered
/// for `path`'s MIME type via `gio::AppInfo::all_for_type`), excluding
/// `OpenXplorer` itself.
pub fn discover_quick_apps(path: &Path) -> Vec<QuickApp> {
    let is_dir = path.is_dir();
    let content_type = if is_dir {
        "inode/directory".to_owned()
    } else {
        let (guess, _) = gio::content_type_guess(Some(path), None);
        guess.into()
    };
    discover_quick_apps_for_type(&content_type, is_dir)
}

/// Discovers up to [`MAX_QUICK_APPS`] desktop applications for a MIME
/// `content_type`, preferring installed code editors for directories and
/// text/code files and falling back to `gio::AppInfo::all_for_type`.
pub fn discover_quick_apps_for_type(content_type: &str, is_dir: bool) -> Vec<QuickApp> {
    let mut candidates: Vec<(String, String)> = Vec::new();

    if is_dir || content_type.starts_with("text/") || content_type.contains("json") {
        for editor in editor_shortcuts(gio::AppInfo::all()) {
            candidates.push((editor.id, editor.name));
        }
    }

    for app in gio::AppInfo::all_for_type(content_type) {
        if !ApplicationInfo::should_show(&app)
            || (!ApplicationInfo::supports_files(&app) && !ApplicationInfo::supports_uris(&app))
        {
            continue;
        }
        if let Some(id) = ApplicationInfo::id(&app) {
            let name = ApplicationInfo::display_name(&app);
            candidates.push((id, name));
        }
    }

    select_quick_apps(candidates)
}

/// Filters, deduplicates, excludes `OpenXplorer` itself, and caps candidate
/// `(id, name)` pairs to at most [`MAX_QUICK_APPS`] [`QuickApp`] entries.
fn select_quick_apps<I>(candidates: I) -> Vec<QuickApp>
where
    I: IntoIterator<Item = (String, String)>,
{
    let mut seen_names: BTreeSet<String> = BTreeSet::new();
    let mut result: Vec<QuickApp> = Vec::with_capacity(MAX_QUICK_APPS);

    for (id, name) in candidates {
        let id_trimmed = id.trim();
        let name_trimmed = name.trim();
        if id_trimmed.is_empty() || name_trimmed.is_empty() {
            continue;
        }
        if is_self_app(id_trimmed, name_trimmed) {
            continue;
        }
        let key = name_trimmed.to_ascii_lowercase();
        if !seen_names.insert(key) {
            continue;
        }
        result.push(QuickApp {
            id: id_trimmed.to_owned(),
            name: name_trimmed.to_owned(),
        });
        if result.len() >= MAX_QUICK_APPS {
            break;
        }
    }

    result
}

/// Returns `true` when the desktop entry refers to `OpenXplorer` itself.
fn is_self_app(id: &str, name: &str) -> bool {
    id == APP_ID
        || id.to_ascii_lowercase().contains("openxplorer")
        || name.to_ascii_lowercase().contains("openxplorer")
}

/// Launches the desktop application identified by `app_id` with `path`.
///
/// # Errors
///
/// Returns an error string if the desktop entry is not found or fails to launch.
pub fn launch_quick_app(app_id: &str, path: &Path) -> Result<(), String> {
    let app = gio::AppInfo::all()
        .into_iter()
        .find(|info| ApplicationInfo::id(info).as_deref() == Some(app_id))
        .ok_or_else(|| format!("Application not found: {app_id}"))?;
    let file = gio::File::for_path(path);
    app.launch(&[file], gio::AppLaunchContext::NONE)
        .map_err(|err| err.to_string())
}

/// Compresses `files` into a `.tar.gz` archive named `archive_name` inside
/// `dst_dir` by invoking `tar` directly (without a shell).
///
/// Appends `.tar.gz` if `archive_name` does not already end with `.tar.gz` or
/// `.tgz`. Refuses to overwrite an existing file at the destination path.
///
/// # Errors
///
/// Returns an error string if `files` is empty, `dst_dir` is not a directory,
/// `archive_name` is invalid, the destination already exists, any source file
/// is missing, or `tar` exits with a non-zero status.
pub fn compress_tar_gz(
    files: &[PathBuf],
    dst_dir: &Path,
    archive_name: &str,
) -> Result<PathBuf, String> {
    let file_name = validated_archive_name(archive_name, &[".tar.gz", ".tgz"], ".tar.gz")?;
    let dst_path = prepare_archive_destination(files, dst_dir, &file_name)?;

    let mut cmd = Command::new("tar");
    cmd.arg("-czf").arg(&dst_path);

    for src in files {
        let parent = src
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let name = src
            .file_name()
            .ok_or_else(|| format!("Invalid source path: {}", src.display()))?;
        let mut rel = std::ffi::OsString::from("./");
        rel.push(name);
        cmd.arg("-C").arg(parent).arg(rel);
    }

    run_archiver(&mut cmd, "tar", &dst_path)?;
    Ok(dst_path)
}

/// Compresses `files` into a `.7z` archive named `archive_name` inside
/// `dst_dir` by invoking `7z` directly (without a shell).
///
/// Appends `.7z` if `archive_name` does not already end with `.7z`. Refuses to
/// overwrite an existing file at the destination path.
///
/// # Errors
///
/// Returns an error string if `files` is empty, `dst_dir` is not a directory,
/// `archive_name` is invalid, the destination already exists, any source file
/// is missing, or `7z` cannot be executed / exits with a non-zero status.
pub fn compress_7z(
    files: &[PathBuf],
    dst_dir: &Path,
    archive_name: &str,
) -> Result<PathBuf, String> {
    let file_name = validated_archive_name(archive_name, &[".7z"], ".7z")?;
    let dst_path = prepare_archive_destination(files, dst_dir, &file_name)?;

    let mut cmd = Command::new("7z");
    cmd.arg("a").arg("-t7z").arg("--").arg(&dst_path);
    for src in files {
        cmd.arg(src);
    }

    run_archiver(&mut cmd, "7z", &dst_path)?;
    Ok(dst_path)
}

/// Validates a single archive filename (no path separators, NULs, `.` or `..`)
/// and ensures it carries the expected extension.
fn validated_archive_name(
    raw: &str,
    accepted_suffixes: &[&str],
    default_suffix: &str,
) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(format!("Invalid archive name: {raw:?}"));
    }
    let lower = trimmed.to_ascii_lowercase();
    let has_suffix = accepted_suffixes
        .iter()
        .any(|suffix| lower.ends_with(suffix));
    if has_suffix {
        Ok(trimmed.to_owned())
    } else {
        Ok(format!("{trimmed}{default_suffix}"))
    }
}

/// Validates `files` and `dst_dir` and ensures the target archive path does not
/// already exist.
fn prepare_archive_destination(
    files: &[PathBuf],
    dst_dir: &Path,
    file_name: &str,
) -> Result<PathBuf, String> {
    if files.is_empty() {
        return Err("No files specified for compression.".to_owned());
    }
    if !dst_dir.is_dir() {
        return Err(format!(
            "Destination is not a directory: {}",
            dst_dir.display()
        ));
    }
    for src in files {
        if src.symlink_metadata().is_err() {
            return Err(format!("Source file does not exist: {}", src.display()));
        }
    }
    let dst_path = dst_dir.join(file_name);
    if dst_path.symlink_metadata().is_ok() {
        return Err(format!(
            "Destination archive already exists: {}",
            dst_path.display()
        ));
    }
    Ok(dst_path)
}

/// Executes an archiver command and cleans up any partial file on failure.
fn run_archiver(cmd: &mut Command, tool: &str, dst_path: &Path) -> Result<(), String> {
    let output = cmd
        .output()
        .map_err(|err| format!("Failed to invoke {tool}: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(dst_path);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if stderr.is_empty() {
            Err(format!("{tool} exited with {}", output.status))
        } else {
            Err(stderr)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn compress_tar_gz_creates_archive_and_refuses_overwrite() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sample = dir.path().join("notes.txt");
        fs::write(&sample, b"hello openxplorer zero").expect("write sample");

        let archive = compress_tar_gz(&[sample.clone()], dir.path(), "backup")
            .expect("tar.gz compression succeeds");
        assert_eq!(archive, dir.path().join("backup.tar.gz"));
        assert!(archive.is_file());
        assert!(fs::metadata(&archive).expect("metadata").len() > 0);

        let err = compress_tar_gz(&[sample], dir.path(), "backup")
            .expect_err("must not overwrite existing archive");
        assert!(
            err.contains("already exists"),
            "unexpected error message: {err}"
        );
    }

    #[test]
    fn compress_tar_gz_rejects_invalid_names_and_empty_inputs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sample = dir.path().join("a.txt");
        fs::write(&sample, b"x").expect("write");

        assert!(compress_tar_gz(&[], dir.path(), "empty").is_err());
        assert!(compress_tar_gz(&[sample.clone()], dir.path(), "").is_err());
        assert!(compress_tar_gz(&[sample.clone()], dir.path(), "../escape").is_err());
        assert!(compress_tar_gz(&[sample], dir.path(), "sub/dir").is_err());
    }

    #[test]
    fn quick_app_selection_excludes_self_deduplicates_and_caps_at_two() {
        let picked = select_quick_apps(vec![
            (APP_ID.to_owned(), "OpenXplorer".to_owned()),
            (
                "org.openxplorer.Zero.desktop".to_owned(),
                "OpenXplorer Zero".to_owned(),
            ),
            ("code.desktop".to_owned(), "Visual Studio Code".to_owned()),
            (
                "com.visualstudio.code.desktop".to_owned(),
                "visual studio code".to_owned(),
            ),
            ("org.gimp.GIMP.desktop".to_owned(), "GIMP".to_owned()),
            ("vlc.desktop".to_owned(), "VLC media player".to_owned()),
        ]);

        assert_eq!(
            picked,
            vec![
                QuickApp {
                    id: "code.desktop".to_owned(),
                    name: "Visual Studio Code".to_owned(),
                },
                QuickApp {
                    id: "org.gimp.GIMP.desktop".to_owned(),
                    name: "GIMP".to_owned(),
                },
            ]
        );
    }
}
