// SPDX-License-Identifier: AGPL-3.0-only
//! Interpret file transfers only when the source advertised a file format.
use crate::clipboard::{self, ClipboardFiles, ClipboardMode, FileListFormat};
use crate::location::LocationContext;
use gio::prelude::*;
use std::path::PathBuf;
/// Build the same selection as the original app, including GNOME, KDE and URI formats.
pub fn offer(paths: &[PathBuf], cut: bool) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let locations = LocationContext::default();
    let uris = paths.iter().map(|p| super::uri(p)).collect::<Vec<_>>();
    let mode = if cut {
        ClipboardMode::Cut
    } else {
        ClipboardMode::Copy
    };
    let files = ClipboardFiles::new(mode, &uris, &locations).map_err(|e| e.to_string())?;
    Ok(files
        .encode(&locations)
        .into_iter()
        .map(|p| (p.mime_type, p.bytes))
        .collect())
}
/// Reject an unsupported item instead of pasting a partial selection.
/// Only the local owner may turn a cut into a move without another prompt.
pub fn receive(mime: &str, data: &[u8], own_cut: &[u8]) -> Option<(Vec<PathBuf>, bool)> {
    let format = FileListFormat::from_mime_type(mime)?;
    let files = clipboard::decode(format, data)?;
    let paths = files
        .uris()
        .iter()
        .map(|u| {
            gio::File::for_uri(u)
                .path()
                .filter(|p| p.file_name().is_some())
        })
        .collect::<Option<Vec<_>>>()?;
    Some((
        paths,
        files.mode() == ClipboardMode::Cut && own_cut == data && !data.is_empty(),
    ))
}
#[test]
fn mime_and_ownership_are_required() {
    let paths = vec![PathBuf::from("/tmp/ñ #1")];
    let payloads = offer(&paths, true).unwrap();
    let (_, data) = payloads.iter().find(|p| p.0 == clipboard::GNOME).unwrap();
    assert!(receive("text/plain", data, data).is_none());
    assert_eq!(
        receive(clipboard::GNOME, data, &[]),
        Some((paths.clone(), false))
    );
    assert_eq!(receive(clipboard::GNOME, data, data), Some((paths, true)));
}
