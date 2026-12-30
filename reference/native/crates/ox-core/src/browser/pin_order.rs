// SPDX-License-Identifier: AGPL-3.0-only
//! Atomic drag-and-drop reordering for Quick Access pinned folders.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

fn open_pin_lock(root: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(root)?;
    let mut opts = fs::OpenOptions::new();
    opts.create(true).truncate(false).write(true);
    #[cfg(unix)]
    opts.custom_flags(libc::O_NOFOLLOW);
    opts.open(root.join("pins.lock"))
}

fn persist_pins(root: &Path, pins: &[PathBuf]) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    for pin in pins {
        writeln!(tmp, "{}", pin.display())?;
    }
    tmp.persist(root.join("pins"))?;
    Ok(())
}

fn with_locked_pins<F>(root: &Path, mutate: F) -> io::Result<Vec<PathBuf>>
where
    F: FnOnce(&mut Vec<PathBuf>) -> bool,
{
    let lock = open_pin_lock(root)?;
    lock.lock()?;
    let mut current = super::profile::pins(root);
    if mutate(&mut current) {
        persist_pins(root, &current)?;
    }
    Ok(current)
}

/// Move the pinned folder at index `from` to index `to` under `root/pins.lock`
/// and atomically persist the updated order to `root/pins`.
///
/// Out-of-bounds `to` indices are clamped to the last valid slot. If `from` is
/// out of range, the list is empty, or `from` resolves to the same slot as
/// `to`, the stored pins are left unchanged and returned as-is.
///
/// # Errors
///
/// Returns an I/O error if `root` cannot be created, `pins.lock` cannot be
/// opened or locked (including if it is a symlink), or the temporary `pins`
/// file cannot be written and atomically persisted.
pub fn reorder_pins(root: &Path, from: usize, to: usize) -> io::Result<Vec<PathBuf>> {
    with_locked_pins(root, |current| {
        if from >= current.len() {
            return false;
        }
        let target = to.min(current.len() - 1);
        if from == target {
            return false;
        }
        let item = current.remove(from);
        current.insert(target, item);
        true
    })
}

/// Move the pinned folder matching `path` to `to_index` under `root/pins.lock`
/// and atomically persist the updated order to `root/pins`.
///
/// Out-of-bounds `to_index` values are clamped to the last valid slot. If
/// `path` is not currently pinned or is already at the target position, the
/// stored pins are left unchanged and returned as-is.
///
/// # Errors
///
/// Returns an I/O error if `root` cannot be created, `pins.lock` cannot be
/// opened or locked (including if it is a symlink), or the temporary `pins`
/// file cannot be written and atomically persisted.
pub fn move_pin_path(root: &Path, path: &Path, to_index: usize) -> io::Result<Vec<PathBuf>> {
    with_locked_pins(root, |current| {
        let Some(from) = current.iter().position(|p| p == path) else {
            return false;
        };
        let target = to_index.min(current.len() - 1);
        if from == target {
            return false;
        }
        let item = current.remove(from);
        current.insert(target, item);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::{move_pin_path, reorder_pins};
    use crate::browser::profile;
    use std::path::PathBuf;

    fn seed_pins(root: &std::path::Path, paths: &[&str]) -> Vec<PathBuf> {
        let mut latest = Vec::new();
        for p in paths {
            latest = profile::toggle_pin(root, PathBuf::from(p)).unwrap();
        }
        latest
    }

    #[test]
    fn reorder_pins_up_and_down_preserves_all_entries() {
        let dir = tempfile::tempdir().unwrap();
        let initial = seed_pins(dir.path(), &["/a", "/b", "/c", "/d"]);
        assert_eq!(initial.len(), 4);

        // Move "/d" (index 3) up to index 1.
        let moved_up = reorder_pins(dir.path(), 3, 1).unwrap();
        assert_eq!(
            moved_up,
            vec![
                PathBuf::from("/a"),
                PathBuf::from("/d"),
                PathBuf::from("/b"),
                PathBuf::from("/c"),
            ]
        );
        assert_eq!(profile::pins(dir.path()), moved_up);

        // Move "/a" (index 0) down to index 2.
        let moved_down = reorder_pins(dir.path(), 0, 2).unwrap();
        assert_eq!(
            moved_down,
            vec![
                PathBuf::from("/d"),
                PathBuf::from("/b"),
                PathBuf::from("/a"),
                PathBuf::from("/c"),
            ]
        );
        assert_eq!(profile::pins(dir.path()), moved_down);
    }

    #[test]
    fn reorder_pins_out_of_range_clamps_and_never_loses_pins() {
        let dir = tempfile::tempdir().unwrap();
        let initial = seed_pins(dir.path(), &["/one", "/two", "/three"]);

        // `to` past end clamps to last element.
        let clamped_to = reorder_pins(dir.path(), 0, 99).unwrap();
        assert_eq!(
            clamped_to,
            vec![
                PathBuf::from("/two"),
                PathBuf::from("/three"),
                PathBuf::from("/one"),
            ]
        );
        assert_eq!(profile::pins(dir.path()), clamped_to);

        // `from` past end is a safe no-op.
        let oob_from = reorder_pins(dir.path(), 10, 0).unwrap();
        assert_eq!(oob_from, clamped_to);
        assert_eq!(oob_from.len(), initial.len());

        // Same index is a safe no-op.
        let same = reorder_pins(dir.path(), 1, 1).unwrap();
        assert_eq!(same, clamped_to);
    }

    #[test]
    fn move_pin_path_moves_existing_and_ignores_missing() {
        let dir = tempfile::tempdir().unwrap();
        seed_pins(dir.path(), &["/alpha", "/beta", "/gamma"]);

        let moved = move_pin_path(dir.path(), std::path::Path::new("/gamma"), 0).unwrap();
        assert_eq!(
            moved,
            vec![
                PathBuf::from("/gamma"),
                PathBuf::from("/alpha"),
                PathBuf::from("/beta"),
            ]
        );
        assert_eq!(profile::pins(dir.path()), moved);

        // Clamped target index.
        let to_end = move_pin_path(dir.path(), std::path::Path::new("/gamma"), 42).unwrap();
        assert_eq!(
            to_end,
            vec![
                PathBuf::from("/alpha"),
                PathBuf::from("/beta"),
                PathBuf::from("/gamma"),
            ]
        );

        // Missing path leaves pins intact.
        let unchanged = move_pin_path(dir.path(), std::path::Path::new("/missing"), 0).unwrap();
        assert_eq!(unchanged, to_end);
        assert_eq!(profile::pins(dir.path()), to_end);
    }
}
