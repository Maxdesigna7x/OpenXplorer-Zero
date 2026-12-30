// SPDX-License-Identifier: AGPL-3.0-only
//! Locations, recovery of saved destinations and virtual directory contents.
use std::path::PathBuf;
/// Virtual Home showing pinned and recent entries.
pub const HOME: &str = "ox-home:///";
/// Home showing saved favorites.
pub const FAVORITES: &str = "ox-home:///favorites";
/// Whether this location is a section of Home.
pub fn is_home(key: &str) -> bool {
    matches!(key, HOME | FAVORITES)
}

#[derive(Clone)]
/// One item from a virtual folder or index result.
pub struct Place {
    /// Navigation target or archive member name.
    pub uri: String,
    /// Display name.
    pub name: String,
    /// Whether the item opens as a directory.
    pub dir: bool,
    /// Secondary metadata for the item.
    pub note: String,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
/// A navigation history target.
pub enum Visit {
    /// Local directory or computer location.
    Folder(PathBuf),
    /// Virtual or remote URI.
    Location(String),
    /// Archive URI and member prefix.
    Archive(String, String),
    /// Local search query inside a folder (not replayed across sessions).
    Search(PathBuf, String),
}
impl Visit {
    // Never persist arbitrary remote URIs or replay a network login on startup.
    /// Whether session restore may replay this target without a remote login.
    pub fn restorable(&self) -> bool {
        match self {
            Self::Location(key) => matches!(
                key.as_str(),
                HOME | FAVORITES | "network:///" | "recent:///" | "trash:///"
            ),
            Self::Archive(key, prefix) => {
                key.starts_with("file:///")
                    && !prefix.starts_with('/')
                    && !prefix.split('/').any(|s| s == "..")
            }
            _ => false,
        }
    }
}
/// Insert a valid server without duplicating equivalent trailing slash spellings.
pub fn add_server(items: &mut Vec<Place>, uri: String, name: String, kind: &str) {
    if endpoint(&uri).is_err()
        || items
            .iter()
            .any(|e| e.uri.trim_end_matches('/') == uri.trim_end_matches('/'))
    {
        return;
    }
    items.push(Place {
        note: format!(
            "{kind} · {}",
            uri.split(':').next().unwrap_or("").to_uppercase()
        ),
        uri,
        name,
        dir: true,
    });
}
#[test]
fn saved_and_discovered_shares_are_distinct_and_safe() {
    let mut items = vec![];
    for uri in [
        "smb://nas",
        "smb://nas/",
        "smb://nas/docs",
        "smb://user:secret@host/path",
        "file:///tmp",
    ] {
        add_server(&mut items, uri.into(), "NAS".into(), "Guardada")
    }
    assert_eq!(items.len(), 2);
    assert_eq!(items[1].uri, "smb://nas/docs");
}
/// Virtual computer location.
pub const PC: &str = "ox:pc";
/// Recognise aliases for the computer location.
pub fn address(s: &str) -> bool {
    matches!(
        s.trim().to_lowercase().as_str(),
        "pc:" | "this pc" | "este equipo" | "ox:pc" | "computer:///" | "computer://"
    )
}
/// Check that a name denotes a single local path component.
pub fn ok_name(v: &str) -> bool {
    !v.is_empty() && v != "." && v != ".." && !v.contains(['/', '\0'])
}
/// Validate a remote server address for credential-free persistent storage.
pub fn endpoint(v: &str) -> Result<String, String> {
    let v = v.trim();
    let Some((scheme, rest)) = v.split_once("://") else {
        return Err("Indica una dirección como smb://servidor/carpeta".into());
    };
    let host = rest.split('/').next().unwrap_or_default();
    if !matches!(
        scheme,
        "smb" | "sftp" | "ftp" | "ftps" | "dav" | "davs" | "nfs"
    ) || host.is_empty()
        || host.contains('@')
        || v.contains(['?', '#'])
        || v.chars().any(char::is_control)
    {
        return Err("Usa un servidor sin credenciales ni parámetros".into());
    }
    Ok(v.into())
}
/// Append GIO entries, including special handling for recent and trashed files.
pub fn enumerate(key: &str, items: &mut Vec<Place>) -> Result<(), String> {
    if key.starts_with("trash:") {
        let list = glib::MainContext::new()
            .block_on(crate::ops::list_recycle_bin(
                &crate::transfer::Cancellation::new(),
            ))
            .map_err(|e| e.to_string())?;
        for e in list {
            items.push(Place {
                uri: e.uri,
                name: e.name,
                dir: false,
                note: e.original_path.unwrap_or_default().display().to_string(),
            });
        }
        return Ok(());
    }
    let result = glib::MainContext::new().block_on(crate::entry::enumerate_folder(
        if key == HOME { "recent:///" } else { key },
        |batch| {
            for e in batch {
                if key == HOME && e.is_dir {
                    continue;
                }
                let uri = if key.starts_with("trash:") {
                    e.uri.clone()
                } else if e.is_dir {
                    e.navigation_uri().to_owned()
                } else {
                    e.opened_uri().to_owned()
                };
                let note = e
                    .trash_orig_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or(e.type_label);
                items.push(Place {
                    uri,
                    name: e.name,
                    dir: e.is_dir,
                    note,
                })
            }
        },
    ));
    if !key.starts_with("recent:") && key != HOME {
        items.sort_by(|a, b| {
            b.dir
                .cmp(&a.dir)
                .then_with(|| natord::compare_ignore_case(&a.name, &b.name))
        })
    }
    result.map(|_| ()).map_err(|e| e.to_string())
}

/// Move between history stacks without recording intermediate visits twice.
pub fn jump(
    back: &mut Vec<Visit>,
    ahead: &mut Vec<Visit>,
    mut current: Visit,
    forward: bool,
    count: usize,
) -> Option<Visit> {
    let (from, to) = if forward {
        (ahead, back)
    } else {
        (back, ahead)
    };
    if count > from.len() {
        return None;
    }
    for _ in 0..count {
        to.push(current);
        current = from.pop()?;
    }
    Some(current)
}
