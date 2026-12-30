// SPDX-License-Identifier: AGPL-3.0-only
//! Local metadata fast path. No image pixels, widget state or icon identifiers.
use super::uri;
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
/// Primary sort key, with a natural name tie-breaker.
pub enum Sort {
    /// Natural file name order.
    Name,
    /// Last modification time.
    Date,
    /// File classification.
    Type,
    /// Logical file size.
    Size,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
/// Saved file view.
pub enum View {
    #[default]
    /// One row per item with attribute columns.
    Details,
    /// Dense rows.
    Compact,
    /// Grid of icons.
    Grid,
    /// Medium cards with icon, name, type, and size (Windows 11 Tiles).
    Tiles,
    /// Full-width rich rows with metadata lines (Windows 11 Content).
    Content,
}
/// Metadata used by the fast local enumerator.
pub struct Entry {
    /// Path relative to the directory searched.
    pub name: PathBuf,
    /// Whether the entry can be browsed as a directory.
    pub dir: bool,
    /// Logical length, zero for directories.
    pub bytes: u64,
    /// Unix modification time in seconds.
    pub time: i64,
    /// Classification independent of icon theme.
    pub kind: FileKind,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
/// Lightweight file classification without content sniffing.
pub enum FileKind {
    /// Other file.
    File,
    /// Audio recording.
    Audio,
    /// Directory or link to a directory.
    Folder,
    /// Compressed archive.
    Archive,
    /// Source or structured text.
    Code,
    /// Word processing document.
    Document,
    /// Portable document.
    Pdf,
    /// Plain text.
    Text,
    /// Spreadsheet or tabular data.
    Sheet,
    /// Still image.
    Image,
    /// Video recording.
    Video,
}
/// Classify by extension and directory status without opening the file.
pub fn classify(p: &Path, dir: bool) -> FileKind {
    if dir {
        return FileKind::Folder;
    }
    match p
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" | "webp" | "png" | "gif" => FileKind::Image,
        "txt" | "md" | "log" => FileKind::Text,
        "pdf" => FileKind::Pdf,
        "docx" | "odt" | "rtf" => FileKind::Document,
        "zip" | "tar" | "gz" | "rar" | "7z" | "xz" => FileKind::Archive,
        "mp4" | "mkv" | "avi" | "webm" => FileKind::Video,
        "wav" | "flac" | "mp3" | "ogg" => FileKind::Audio,
        "rs" | "py" | "c" | "js" | "html" | "css" | "json" | "sh" | "toml" => FileKind::Code,
        "csv" | "xls" | "xlsx" | "ods" => FileKind::Sheet,
        _ => FileKind::File,
    }
}
fn sorted(rows: &mut [Entry], col: Sort, rev: bool) {
    rows.sort_unstable_by(|a, b| {
        b.dir.cmp(&a.dir).then_with(|| {
            let c = match col {
                Sort::Date => a.time.cmp(&b.time),
                Sort::Type => a.kind.cmp(&b.kind),
                Sort::Size => a.bytes.cmp(&b.bytes),
                Sort::Name => std::cmp::Ordering::Equal,
            }
            .then_with(|| {
                natord::compare_ignore_case(&a.name.to_string_lossy(), &b.name.to_string_lossy())
            })
            .then(a.name.cmp(&b.name));
            if rev {
                c.reverse()
            } else {
                c
            }
        })
    })
}
#[derive(Default, Clone, Copy)]
/// Policy for a non-empty local search.
pub struct SearchOptions {
    /// Restrict matches to the current directory.
    pub shallow: bool,
    /// Also search eligible text file contents.
    pub contents: bool,
}
fn facet_matches(
    matcher: &crate::search::FacetMatcher,
    name: &str,
    is_dir: bool,
    size: u64,
    mtime: i64,
) -> bool {
    let info = gio::FileInfo::new();
    info.set_display_name(name);
    info.set_file_type(if is_dir {
        gio::FileType::Directory
    } else {
        gio::FileType::Regular
    });
    let mut entry = crate::entry::entry_from_info(&gio::File::for_path(name), &info);
    entry.is_dir = is_dir;
    entry.size = (!is_dir).then_some(size);
    entry.modified = u64::try_from(mtime).ok();
    matcher.matches(&entry)
}
/// Enumerate a local directory or search below it, observing cancellation.
pub fn list(
    root: &Path,
    query: &str,
    hidden: bool,
    col: Sort,
    rev: bool,
    options: SearchOptions,
    stop: &AtomicBool,
) -> io::Result<Vec<Entry>> {
    let mut rows = Vec::new();
    let mut dirs = vec![PathBuf::new()];
    let searching = !query.trim().is_empty();
    let typed = if searching {
        crate::search::TypedQuery::parse(query)
    } else {
        crate::search::TypedQuery::default()
    };
    let words = typed.words.to_lowercase();
    let matcher = crate::search::NamePattern::new(&words);
    let facets = (!typed.facets.is_empty()).then(|| {
        let now = glib::DateTime::now_local()
            .unwrap_or_else(|_| glib::DateTime::from_unix_utc(0).unwrap());
        typed.facets.matcher(&now)
    });
    let recursive = !options.shallow;
    let contents = !words.is_empty() && options.contents && crate::search::walks_subfolders(&uri(root));
    while let Some(base) = dirs.pop() {
        let it = match fs::read_dir(root.join(&base)) {
            Ok(it) => it,
            Err(e) if base.as_os_str().is_empty() => return Err(e),
            Err(_) => continue,
        };
        for f in it {
            if stop.load(Ordering::Relaxed) {
                return Ok(vec![]);
            }
            let f = f?;
            let n = f.file_name();
            if !hidden && n.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let path = base.join(&n);
            let Ok(m) = f.metadata() else { continue };
            let dir = m.is_dir() || (m.is_symlink() && f.path().is_dir());
            if searching {
                if recursive && m.is_dir() {
                    dirs.push(path.clone())
                }
                let name_str = n.to_string_lossy();
                if !words.is_empty()
                    && !matcher.matches(&name_str)
                    && !(contents
                        && m.is_file()
                        && m.len() <= 16 * 1024 * 1024
                        && crate::entry::inspect(&uri(&f.path()), None)
                            .is_ok_and(|e| crate::search::matches_by_contents(&matcher, &e)))
                {
                    continue;
                }
                if let Some(ref fm) = facets {
                    if !facet_matches(fm, &name_str, dir, m.len(), m.mtime()) {
                        continue;
                    }
                }
            }
            let kind = classify(&path, dir);
            rows.push(Entry {
                name: path,
                dir,
                bytes: if dir { 0 } else { m.len() },
                time: m.mtime(),
                kind,
            });
        }
    }
    if !stop.load(Ordering::Relaxed) {
        sorted(&mut rows, col, rev)
    }
    Ok(rows)
}
/// Read a bounded prefix from a regular file without following symbolic links.
pub fn text_preview(path: &Path) -> Option<Vec<String>> {
    use std::{io::Read, os::unix::fs::OpenOptionsExt};
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut data = Vec::new();
    file.take(4096).read_to_end(&mut data).ok()?;
    if data.contains(&0) {
        return None;
    }
    Some(
        String::from_utf8_lossy(&data)
            .lines()
            .take(8)
            .map(|s| s.chars().filter(|c| !c.is_control()).take(64).collect())
            .collect(),
    )
}
/// List direct subdirectories in natural order without following links.
pub fn subfolders(path: &Path, h: bool) -> Vec<PathBuf> {
    let mut folders: Vec<_> = fs::read_dir(&path)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| {
            d.file_type().is_ok_and(|t| t.is_dir())
                && (h || !d.file_name().as_encoded_bytes().starts_with(b"."))
        })
        .map(|d| d.path())
        .collect();
    folders.sort_unstable_by(|a, b| {
        natord::compare_ignore_case(&a.to_string_lossy(), &b.to_string_lossy())
    });
    folders
}
