// SPDX-License-Identifier: AGPL-3.0-only
//! File browser use cases. The front end supplies the profile, event loop,
//! progress callbacks and rendering. No display connection is required.
pub mod accent;
pub mod accessibility;
pub mod catalog;
pub mod custom_icon;
pub mod desktop;
pub mod devices;
pub mod drive_facts;
pub mod exchange;
pub mod history;
pub mod icon_theme;
pub mod listing;
pub mod navigation;
pub mod network_fs;
pub mod network_protocol;
pub mod operation;
pub mod pin_order;
pub mod profile;
pub mod search_source;
pub mod security_model;
pub mod shown_name;
pub mod terminal;
pub mod text_edit;
pub mod text_size;
#[cfg(test)]
mod tests;
pub mod typeahead;
pub mod volumes;
use gio::prelude::*;
use std::path::Path;
/// Convert a native path into its GIO URI.
pub fn uri(p: &Path) -> String {
    gio::File::for_path(p).uri().into()
}
/// File name for display, falling back to the path for roots.
pub fn basename(p: &Path) -> String {
    p.file_name()
        .unwrap_or(p.as_os_str())
        .to_string_lossy()
        .into_owned()
}
