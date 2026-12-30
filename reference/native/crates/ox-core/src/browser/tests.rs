// SPDX-License-Identifier: AGPL-3.0-only
use super::{
    desktop, listing,
    navigation::{jump, Visit},
    operation::*,
    profile,
};
use crate::{
    ops::Resolution,
    transfer::{ConflictPolicy, TransferMode},
    versions::PreviousVersions,
};
use std::{
    fs,
    sync::{atomic::AtomicBool, Arc},
};

#[test]
fn mixed_decisions_inside_a_merged_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("from/reports");
    let dst = tmp.path().join("to");
    let out = dst.join("reports");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&out).unwrap();
    for name in ["a", "b", "c"] {
        fs::write(src.join(name), "incoming").unwrap();
        fs::write(out.join(name), "old").unwrap();
    }
    fs::write(src.join("new"), "new").unwrap();
    let versions = Arc::new(PreviousVersions::new(&tmp.path().join("profile")));
    let ctx = context(&versions);
    let mut job = Job::Transfer(vec![src.clone()], dst, TransferMode::Copy)
        .prepare(&ctx)
        .unwrap();
    let Job::Planned(scan, answers) = &mut job else {
        panic!("expected plan")
    };
    assert_eq!(scan.conflicts.len(), 3);
    assert!(!out.join("new").exists());
    for item in &scan.conflicts {
        answers.push(match item.incoming_uri.rsplit('/').next().unwrap() {
            "a" => Resolution::Skip,
            "b" => Resolution::Replace,
            "c" => Resolution::KeepBoth,
            _ => panic!("unexpected entry"),
        })
    }
    let (undo, report) = job
        .run(ctx, versions, ConflictPolicy::Skip, |_| {})
        .unwrap();
    let Report::Transfer(r) = report else {
        panic!("wrong report")
    };
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(undo.is_some());
    for (file, text) in [
        ("a", "old"),
        ("b", "incoming"),
        ("c", "old"),
        ("c (2)", "incoming"),
        ("new", "new"),
    ] {
        assert_eq!(fs::read_to_string(out.join(file)).unwrap(), text)
    }
    assert_eq!(fs::read_dir(src).unwrap().count(), 4);
}
#[test]
fn search_policy_is_supplied_by_the_caller() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("sub")).unwrap();
    fs::write(root.join("sub/needle"), "a").unwrap();
    let run = |shallow| {
        listing::list(
            root,
            "needle",
            false,
            listing::Sort::Name,
            false,
            listing::SearchOptions {
                shallow,
                contents: false,
            },
            &AtomicBool::new(false),
        )
        .unwrap()
    };
    assert_eq!(run(false).len(), 1);
    assert!(run(true).is_empty());
}
#[test]
fn profiles_and_picker_do_not_write_to_the_chosen_path() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dest = root.join("file");
    let versions = PreviousVersions::new(&root.join("cfg"));
    assert!(desktop::save_target(root, "../file", &versions).is_err());
    assert_eq!(
        desktop::save_target(root, "file", &versions).unwrap(),
        (dest.clone(), false)
    );
    assert!(!dest.exists());
    assert_eq!(
        profile::toggle_pin(root, root.into()).unwrap(),
        vec![root.to_owned()]
    );
    assert!(profile::toggle_pin(root, "relative".into()).is_err());
    assert_eq!(profile::pins(root).len(), 1);
    assert!(profile::toggle_pin(root, root.into()).unwrap().is_empty());
}
#[test]
fn session_does_not_reconnect_to_a_server() {
    let start = Visit::Folder("/".into());
    let remote = Visit::Location("smb://nas/share".into());
    let mut back = vec![start.clone()];
    let mut ahead = vec![];
    assert!(!remote.restorable());
    assert!(jump(&mut back, &mut ahead, remote.clone(), false, 2).is_none());
    assert_eq!(
        jump(&mut back, &mut ahead, remote.clone(), false, 1),
        Some(start.clone())
    );
    assert_eq!(jump(&mut back, &mut ahead, start, true, 1), Some(remote));
}

#[test]
fn profile_markers_are_independent_and_never_overwrite_symlink_targets() {
    use profile::Marker::{Light, Restore};
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    Restore.set(base, true).unwrap();
    Restore.set(base, true).unwrap();
    assert!(Restore.enabled(base) && !Light.enabled(base));
    let data = base.join("data");
    fs::write(&data, "original").unwrap();
    std::os::unix::fs::symlink(&data, base.join("light")).unwrap();
    Light.set(base, true).unwrap();
    Light.set(base, false).unwrap();
    assert_eq!(fs::read_to_string(data).unwrap(), "original");
    Restore.set(base, false).unwrap();
    assert!(!Restore.enabled(base));
}

#[test]
fn terminal_rejects_server_listing_before_launch() {
    let tmp = tempfile::tempdir().unwrap();
    let result = glib::MainContext::new().block_on(super::terminal::open_terminal(
        "smb://server/".into(),
        tmp.path(),
        crate::integration::Sandbox::Host,
    ));
    assert!(matches!(
        result,
        Err(crate::integration::TerminalError::ServerListing)
    ));
}

#[test]
fn unfinished_leftovers_reported_without_deleting() {
    let tmp = tempfile::tempdir().unwrap();
    let marks_dir = tmp.path().join("marks");
    let dst = tmp.path().join("dst");
    fs::create_dir_all(&marks_dir).unwrap();
    fs::create_dir_all(&dst).unwrap();
    let leftover = dst.join(".winspace-transfer-0123456789abcdef0123456789abcdef.part");
    fs::write(&leftover, "staging data").unwrap();
    fs::write(marks_dir.join("stale"), super::uri(&dst)).unwrap();

    let marks = crate::ops::UnfinishedMarks::new(&marks_dir);
    let report = collect_unfinished_leftovers_in(&marks).expect("should report leftover");
    assert!(report.1.contains(".winspace-transfer-0123456789abcdef0123456789abcdef.part"));
    assert!(leftover.exists(), "must never delete leftover staging item");
    assert!(collect_unfinished_leftovers_in(&marks).is_none());
}

#[test]
fn journal_labels_and_changed_copies_warning() {
    use crate::ops::{JournalDirection, UndoJournal, UndoRecord};
    let tmp = tempfile::tempdir().unwrap();
    let copied = tmp.path().join("report.txt");
    fs::write(&copied, "v1").unwrap();

    let mut journal = UndoJournal::new();
    assert_eq!(journal_action_label(&journal, JournalDirection::Undo), "Deshacer");
    assert_eq!(journal_action_label(&journal, JournalDirection::Redo), "Rehacer");

    journal.record(UndoRecord::Copy {
        copies: vec![super::uri(&copied)],
    });
    assert_eq!(
        journal_action_label(&journal, JournalDirection::Undo),
        "Deshacer Copiar"
    );
    let mut entry = journal.take(JournalDirection::Undo).unwrap();
    entry.recorded_at = 1;
    let warn = changed_copies_warning(&entry).expect("modified copy should warn");
    assert!(warn.contains("report.txt"));
}

#[test]
fn link_uses_ox_core_validation_and_undo_record() {
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("target.txt");
    fs::write(&target, "hello").unwrap();
    let link_path = tmp.path().join("alias.txt");
    let versions = Arc::new(PreviousVersions::new(&tmp.path().join("profile")));
    let ctx = context(&versions);

    let (undo, report) = Job::Link(target.clone(), link_path.clone())
        .run(ctx.clone(), Arc::clone(&versions), ConflictPolicy::Skip, |_| {})
        .unwrap();
    assert!(matches!(report, Report::Linked));
    assert!(matches!(undo, Some(crate::ops::UndoRecord::Link { .. })));
    assert!(link_path.symlink_metadata().unwrap().is_symlink());

    // Must not overwrite an existing entry
    assert!(
        Job::Link(target, link_path)
            .run(ctx, versions, ConflictPolicy::Skip, |_| {})
            .is_err()
    );
}

#[test]
fn permissions_supports_recursive_application() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("folder");
    let child = dir.join("file.txt");
    fs::create_dir_all(&dir).unwrap();
    fs::write(&child, "data").unwrap();
    let versions = Arc::new(PreviousVersions::new(&tmp.path().join("profile")));
    let ctx = context(&versions);

    let (_, report) = Job::Permissions(dir.clone(), 0o700, None, None, true)
        .run(ctx, versions, ConflictPolicy::Skip, |_| {})
        .unwrap();
    assert!(matches!(report, Report::Permissions));
    assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    // Recursive folder chmod keeps regular files non-executable (0o600 instead of 0o700).
    assert_eq!(fs::metadata(&child).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn typed_search_facets_filter_by_kind_and_size() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("photo.png"), vec![0u8; 200]).unwrap();
    fs::write(root.join("notes.txt"), "hello world").unwrap();
    fs::write(root.join("empty.txt"), "").unwrap();

    let run = |q: &str| {
        listing::list(
            root,
            q,
            false,
            listing::Sort::Name,
            false,
            listing::SearchOptions::default(),
            &AtomicBool::new(false),
        )
        .unwrap()
    };

    let pics = run("kind:pics");
    assert_eq!(pics.len(), 1);
    assert_eq!(pics[0].name, std::path::Path::new("photo.png"));

    let large = run("size:>50");
    assert_eq!(large.len(), 1);
    assert_eq!(large[0].name, std::path::Path::new("photo.png"));

    let docs = run("kind:docs notes");
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].name, std::path::Path::new("notes.txt"));
}

#[test]
fn links_and_paste_image_create_undoable_items() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("doc.txt");
    let dst = tmp.path().join("dst");
    fs::write(&src, "hello").unwrap();
    fs::create_dir_all(&dst).unwrap();
    let versions = Arc::new(PreviousVersions::new(&tmp.path().join("profile")));
    let ctx = context(&versions);

    let (undo, report) = Job::Links(vec![src], dst.clone())
        .run(ctx.clone(), Arc::clone(&versions), ConflictPolicy::Skip, |_| {})
        .unwrap();
    assert!(matches!(report, Report::Transfer(r) if r.done.len() == 1));
    assert!(matches!(undo, Some(crate::ops::UndoRecord::Link { .. })));

    let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let (undo_img, report_img) =
        Job::PasteImage(dst.clone(), "image/png".into(), png_bytes)
            .run(ctx, versions, ConflictPolicy::Skip, |_| {})
            .unwrap();
    assert!(matches!(report_img, Report::Created));
    assert!(matches!(undo_img, Some(crate::ops::UndoRecord::Create { .. })));
    assert!(fs::read_dir(&dst)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with(".png")));
}
