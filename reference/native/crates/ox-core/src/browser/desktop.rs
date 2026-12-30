// SPDX-License-Identifier: AGPL-3.0-only
//! Validation and desktop operations shared by pickers and browser actions.
use super::uri;
use crate::{
    integration::checked_name, service_actions, transfer::Cancellation, versions::PreviousVersions,
};
use gio::prelude::*;
use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    process::Command,
    thread,
};
/// Validate the type and cardinality of a local Open request.
pub fn open_selection(
    current: &Path,
    mut files: Vec<PathBuf>,
    directory: bool,
    multiple: bool,
) -> Option<Vec<PathBuf>> {
    if directory && files.is_empty() {
        files.push(current.to_owned())
    }
    (!files.is_empty()
        && (multiple || files.len() == 1)
        && files
            .iter()
            .all(|p| if directory { p.is_dir() } else { p.is_file() }))
    .then_some(files)
}
/// Resolve a Save request without creating anything. An existing target requires confirmation.
pub fn save_target(
    current: &Path,
    name: &str,
    versions: &PreviousVersions,
) -> Result<(PathBuf, bool), String> {
    let path = current.join(checked_name(name).map_err(|e| e.to_string())?);
    versions
        .check_writable(&uri(&path))
        .map_err(|e| e.to_string())?;
    if path.is_dir() {
        return Err("Elige un archivo".into());
    }
    let exists = match path.symlink_metadata() {
        Ok(_) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.to_string()),
    };
    Ok((path, exists))
}
/// Report write access only when both the snapshot policy and GIO permit it.
pub fn writable(locations: &[PathBuf], versions: &PreviousVersions) -> bool {
    locations.iter().all(|f| {
        versions.check_writable(&uri(f)).is_ok()
            && gio::File::for_path(f)
                .query_info(
                    "access::can-write",
                    gio::FileQueryInfoFlags::NONE,
                    None::<&gio::Cancellable>,
                )
                .is_ok_and(|i| i.boolean("access::can-write"))
    })
}
/// Launch a command without a shell and reap the child off the event loop.
pub fn spawn(cmd: &mut Command) -> io::Result<()> {
    let mut child = cmd.spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
/// Content type for desktop application matching.
pub fn mime(path: &Path) -> String {
    if path.is_dir() {
        return "inode/directory".into();
    }
    gio::content_type_guess(Some(path), None).0.to_string()
}
/// Application row independent of the native application registry handle.
pub struct Application {
    /// Stable desktop file identifier.
    pub id: String,
    /// Localized name.
    pub name: String,
    /// Whether this handler is currently the default.
    pub current: bool,
}
/// Name of the current handler, if any.
pub fn default_name(kind: &str) -> Option<String> {
    gio::AppInfo::default_for_type(kind, false).map(|a| a.display_name().to_string())
}
/// Visible handlers in registry order.
pub fn applications(kind: &str) -> Vec<Application> {
    let current = gio::AppInfo::default_for_type(kind, false).and_then(|a| a.id());
    gio::AppInfo::all_for_type(kind)
        .into_iter()
        .filter(|a| a.should_show())
        .filter_map(|a| {
            let id = a.id()?;
            Some(Application {
                current: Some(&id) == current.as_ref(),
                id: id.to_string(),
                name: a.display_name().to_string(),
            })
        })
        .collect()
}
fn handler(kind: &str, id: &str) -> Result<gio::AppInfo, String> {
    gio::AppInfo::all_for_type(kind)
        .into_iter()
        .find(|a| a.should_show() && a.id().as_deref() == Some(id))
        .ok_or_else(|| "Aplicación no disponible".into())
}
/// Recheck availability before applying a confirmed choice.
pub fn set_default(kind: &str, id: &str) -> Result<String, String> {
    let app = handler(kind, id)?;
    app.set_as_default_for_type(kind)
        .map_err(|e| e.to_string())?;
    Ok(app.display_name().to_string())
}
/// Open a selection with an installed handler for its first item.
pub fn launch_files(files: &[PathBuf], id: &str) -> Result<(), String> {
    let path = files.first().ok_or("Selecciona un archivo")?;
    let app = handler(&mime(path), id)?;
    let list: Vec<_> = files.iter().map(gio::File::for_path).collect();
    app.launch(&list, None::<&gio::AppLaunchContext>)
        .map_err(|e| e.to_string())
}
/// Ask the desktop to compose a message with these attachments.
pub fn compose_mail(files: &[PathBuf]) -> io::Result<()> {
    let mut cmd = Command::new("xdg-email");
    for f in files {
        cmd.arg("--attach").arg(f);
    }
    spawn(&mut cmd)
}
/// Discover service actions without activating them.
pub fn services() -> Vec<service_actions::ServiceAction> {
    glib::MainContext::new().block_on(service_actions::discover())
}
/// Pair selected item URIs with their content types.
pub fn selected(files: &[PathBuf]) -> Vec<(String, String)> {
    files.iter().map(|p| (uri(p), mime(p))).collect()
}
/// Accumulate file counts, folder counts, bytes and failed entries without following links.
pub fn selection_size(files: &[PathBuf], c: &Cancellation) -> Result<(u64, u64, u64, u64), String> {
    let (mut bytes, mut count, mut dirs, mut skipped) = (0u64, 0u64, 0u64, 0u64);
    for file in files {
        let meta = file.symlink_metadata().map_err(|e| e.to_string())?;
        if meta.is_dir() {
            let r =
                crate::sizes::scan_folder_size(&uri(file), c, |_| {}).map_err(|e| e.to_string())?;
            bytes += r.bytes;
            count += r.files;
            dirs += r.folders;
            skipped += r.errors + r.skipped;
        } else {
            bytes += meta.len();
            count += 1
        }
    }
    Ok((bytes, count, dirs, skipped))
}
/// Re-discover and validate the allowlisted service at execution time.
pub fn launch_service(
    id: &str,
    enabled: &HashSet<String>,
    files: &[PathBuf],
    folder: &Path,
) -> Result<(), String> {
    let action = services()
        .into_iter()
        .find(|a| a.id == id && enabled.contains(&a.id) && a.accepts(&selected(files)))
        .ok_or("Acción no disponible")?;
    let params = action.command(
        &files.iter().map(|f| uri(f)).collect::<Vec<_>>(),
        &uri(folder),
    )?;
    let mut cmd = Command::new(params.argv.first().ok_or("Acción vacía")?);
    cmd.args(&params.argv[1..]).envs(params.environment);
    if let Some(dir) = params.directory {
        cmd.current_dir(dir);
    }
    spawn(&mut cmd).map_err(|e| e.to_string())
}
