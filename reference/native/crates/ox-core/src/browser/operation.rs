// SPDX-License-Identifier: AGPL-3.0-only
//! Commands independent of a window. All writes use the same version guard.
use super::{basename, uri};
use crate::{
    location::ItemKind,
    ops::*,
    transfer::{
        ConflictPolicy, FailedItem, FailureAnswer, MoveByCopyingItem, TransferMode,
        UnstorableAnswer, UnstorableItem,
    },
    versions::PreviousVersions,
};
use std::{path::PathBuf, sync::Arc};
/// A file operation requested by a client.
pub enum Job {
    /// Recover selected entries from the recycle bin.
    Restore(Vec<String>),
    /// Permanently remove selected recycle bin entries.
    Purge(Vec<String>),
    /// Rename a numbered sequence.
    Batch(Vec<PathBuf>, String),
    /// Create a ZIP at the chosen compression level.
    Compress(Vec<PathBuf>, PathBuf, String, u32),
    /// Create a symbolic link without replacing an existing target.
    Link(PathBuf, PathBuf),
    /// Create symbolic links (shortcuts) to multiple items inside a destination folder.
    Links(Vec<PathBuf>, PathBuf),
    /// Write a clipboard image as a new timestamped file in a folder without overwriting.
    PasteImage(PathBuf, String, Vec<u8>),
    /// Change Unix mode and optionally owner, group, and recursive application.
    Permissions(PathBuf, u32, Option<u32>, Option<u32>, bool),
    /// Extract an archive under a new folder name.
    Extract(PathBuf, PathBuf, String),
    /// Create a file or directory.
    New(PathBuf, String, bool),
    /// Rename one item.
    Rename(PathBuf, String),
    /// Copy, move, trash or permanently delete items.
    Transfer(Vec<PathBuf>, PathBuf, TransferMode),
    /// Checked plan with individual decisions in scan order.
    Planned(Box<ConflictScan>, Vec<Resolution>),
    /// Duplicate items in their source folders.
    Duplicate(Vec<PathBuf>),
    /// Apply an undo or redo record.
    Reverse(UndoRecord),
}
/// Typed operation result for the front end to present.
pub enum Report {
    /// Detailed transfer counts, errors and recovery information.
    Transfer(crate::transfer::TransferResult),
    /// New item created.
    Created,
    /// Name changed.
    Renamed,
    /// Symbolic link created.
    Linked,
    /// Unix permissions updated.
    Permissions,
    /// Archived and omitted item counts.
    Compressed(u64, u64),
    /// Name of the extraction directory.
    Extracted(String),
}
/// Operation report and an optional record for reversing its effects.
pub type Outcome = Result<(Option<UndoRecord>, Report), String>;
/// Interactive question asked by a transfer worker thread.
#[derive(Debug, Clone)]
pub enum WorkerQuestion {
    /// A move across filesystems cannot be done natively; ask whether to copy and remove originals.
    MoveByCopying(MoveByCopyingItem),
    /// An item has a name or type the destination filesystem cannot store.
    Unstorable(UnstorableItem),
    /// An item failed during transfer; may offer retry, skip, skip all, elevate as admin, or cancel.
    ItemFailure(FailedItem),
}

/// Answer returned by the UI to a [`WorkerQuestion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerAnswer {
    /// Whether to finish a cross-filesystem move by copying and removing originals.
    MoveByCopying(bool),
    /// Decision for an unstorable item.
    Unstorable(UnstorableAnswer),
    /// Decision for a failed item.
    ItemFailure(FailureAnswer),
}

/// Create a cancellable context protected by the snapshot policy.
pub fn context(versions: &Arc<PreviousVersions>) -> OperationContext {
    OperationContext::new(WriteProtection::new(versions.write_guard()))
}

/// Attach interactive worker askers to `ctx` backed by a synchronous callback.
pub fn with_questions(
    mut ctx: OperationContext,
    ask: impl Fn(WorkerQuestion) -> Option<WorkerAnswer> + Send + Sync + 'static,
) -> OperationContext {
    let ask = Arc::new(ask);
    let a1 = Arc::clone(&ask);
    ctx.move_by_copying = Some(MoveByCopyingAsker::new(move |item| {
        matches!(
            a1(WorkerQuestion::MoveByCopying(item.clone())),
            Some(WorkerAnswer::MoveByCopying(true))
        )
    }));
    let a2 = Arc::clone(&ask);
    ctx.unstorable = Some(UnstorableAsker::new(move |item| {
        match a2(WorkerQuestion::Unstorable(item.clone())) {
            Some(WorkerAnswer::Unstorable(ans)) => ans,
            _ => UnstorableAnswer::Cancel,
        }
    }));
    let a3 = Arc::clone(&ask);
    ctx.item_failure = Some(FailureAsker::new(move |item| {
        match a3(WorkerQuestion::ItemFailure(item.clone())) {
            Some(WorkerAnswer::ItemFailure(ans)) => ans,
            _ => FailureAnswer::Cancel,
        }
    }));
    ctx
}

/// Check for leftover staging/backup items from interrupted copy/move operations.
/// Returns `(title, message)` when leftovers are found; deletes nothing.
pub fn collect_unfinished_leftovers() -> Option<(String, String)> {
    collect_unfinished_leftovers_in(&UnfinishedMarks::in_cache_directory())
}

/// Same as [`collect_unfinished_leftovers`] using an explicit marks directory (for tests).
pub fn collect_unfinished_leftovers_in(marks: &UnfinishedMarks) -> Option<(String, String)> {
    let leftovers = glib::MainContext::new()
        .block_on(marks.collect_leftovers())
        .unwrap_or_default();
    if leftovers.is_empty() {
        return None;
    }
    Some((
        "Operaciones de archivos incompletas".into(),
        leftovers_message(&leftovers),
    ))
}

/// Check whether any copies recorded in `entry` were modified after being copied.
/// Returns a warning message when confirmation is needed before moving them to the Recycle Bin.
pub fn changed_copies_warning(entry: &JournalEntry) -> Option<String> {
    let changed = glib::MainContext::new().block_on(changed_copies(&entry.record, entry.recorded_at));
    let first = changed.first()?;
    if changed.len() == 1 {
        Some(format!(
            "«{first}» pudo cambiar después de copiarse. ¿Deshacer y enviarlo a la papelera de todos modos?"
        ))
    } else {
        Some(format!(
            "{} copias, como «{first}», pudieron cambiar después de copiarse. ¿Deshacer y enviarlas a la papelera de todos modos?",
            changed.len()
        ))
    }
}

/// Localized Spanish label for an Undo or Redo command, e.g. "Deshacer Renombrar".
pub fn journal_action_label(journal: &UndoJournal, direction: JournalDirection) -> String {
    let verb = match direction {
        JournalDirection::Undo => "Deshacer",
        JournalDirection::Redo => "Rehacer",
    };
    let Some(entry_label) = journal.label(direction) else {
        return verb.into();
    };
    let op = entry_label
        .strip_prefix("Undo ")
        .or_else(|| entry_label.strip_prefix("Redo "))
        .unwrap_or(&entry_label);
    let es = match op {
        "Copy" => "Copiar",
        "Move" => "Mover",
        "Delete" => "Eliminar",
        "Rename" => "Renombrar",
        "New" => "Nuevo",
        "Restore" => "Restaurar",
        "Duplicate" => "Duplicar",
        "Link" => "Enlace",
        other => other,
    };
    format!("{verb} {es}")
}

/// Mark a copy or move destination as running until the returned guard drops.
fn mark_unfinished(destination: Option<&str>) -> Option<UnfinishedMark> {
    let destination = destination?.to_owned();
    UnfinishedMarks::in_cache_directory().mark(&[destination]).ok()
}
impl Job {
    /// Scan folders recursively using the shared transfer planner. Do not
    /// rescan when the caller returns the user's answers.
    pub fn prepare(self, ctx: &OperationContext) -> Result<Self, String> {
        match self {
            Self::Transfer(files, dst, mode @ (TransferMode::Copy | TransferMode::Move)) => {
                let selection = files.iter().map(|f| uri(f)).collect::<Vec<_>>();
                let scan = glib::MainContext::new()
                    .block_on(scan_name_conflicts(
                        mode,
                        &selection,
                        &uri(&dst),
                        &ctx.cancel,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(Self::Planned(Box::new(scan), Vec::new()))
            }
            other => Ok(other),
        }
    }
    /// Execute on a worker thread with a progress callback and a fallback conflict policy.
    pub fn run(
        self,
        ctx: OperationContext,
        versions: Arc<PreviousVersions>,
        policy: ConflictPolicy,
        progress: impl FnMut(crate::transfer::Progress) + Send + 'static,
    ) -> Outcome {
        let main = glib::MainContext::new();
        main.block_on(async move {
            use crate::archive::*;
            let result = match self {
                Self::Purge(list) => delete_from_recycle_bin(&list, &ctx)
                    .await
                    .map(|v| (None, v)),
                Self::Restore(list) => restore_from_recycle_bin(&list, &ctx)
                    .await
                    .map(|v| (v.undo, v.result)),
                Self::Batch(files, name) => {
                    let items: Vec<_> = files
                        .iter()
                        .map(|p| BatchItem {
                            uri: uri(p),
                            name: basename(p),
                            is_dir: p.is_dir(),
                        })
                        .collect();
                    if items.is_empty() {
                        return Err("La selección está vacía".into());
                    }
                    let batch = NumberedRename {
                        edited_name: items[0].name.clone(),
                        edited_is_dir: items[0].is_dir,
                        items,
                        name,
                    };
                    rename_numbered_items(&batch, &ctx)
                        .await
                        .map(|v| (v.undo, v.result))
                }
                Self::Link(source, out) => {
                    let folder = out
                        .parent()
                        .ok_or_else(|| "La carpeta de destino no es válida".to_string())?;
                    let name = out
                        .file_name()
                        .and_then(|s| s.to_str())
                        .ok_or_else(|| "Nombre de enlace no válido".to_string())?
                        .to_owned();
                    let created = create_link(
                        &NewLink {
                            folder: uri(folder),
                            name,
                            target: source.display().to_string(),
                        },
                        &ctx,
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    return Ok((Some(created.undo_record()), Report::Linked));
                }
                Self::Links(sources, folder) => {
                    let outcome = create_links(
                        &LinkRequest {
                            uris: sources.iter().map(|p| uri(p)).collect(),
                            destination_folder: uri(&folder),
                        },
                        &ctx,
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    return Ok((outcome.undo, Report::Transfer(outcome.result)));
                }
                Self::PasteImage(folder, mime, bytes) => {
                    let extension = crate::clipboard::image_extension(&mime)
                        .ok_or_else(|| format!("Formato de imagen no admitido: {mime}"))?;
                    let image = crate::clipboard::PastedImage { extension, bytes };
                    let name = image.file_name_now();
                    let created = create_pasted_file(&uri(&folder), &name, &image, &ctx)
                        .await
                        .map_err(|e| e.to_string())?;
                    return Ok((Some(created.undo_record()), Report::Created));
                }
                Self::Permissions(file, mode, owner, group, recursive) => {
                    use crate::permissions::*;
                    let key = uri(&file);
                    versions.check_writable(&key).map_err(|e| e.to_string())?;
                    apply_outside(
                        &key,
                        &PermissionRequest {
                            mode: ModeChange::Advanced(mode),
                            owner,
                            group,
                            recursive,
                        },
                        &ctx.cancel,
                        &versions.protected_locations(),
                    )
                    .map_err(|e| e.to_string())?;
                    return Ok((None, Report::Permissions));
                }
                Self::Compress(files, path, archive_name, level) => {
                    let req = CompressionRequest {
                        uris: files.iter().map(|p| uri(p)).collect(),
                        destination_uri: uri(&path),
                        archive_name,
                    };
                    let out = ZipCompressor::new()
                        .with_level(level)
                        .with_write_guard(versions.write_guard())
                        .with_progress(progress)
                        .compress(&req, &ctx.cancel)
                        .map_err(|e| e.to_string())?;
                    return Ok((
                        Some(UndoRecord::Create {
                            uri: out.uri,
                            kind: ItemKind::File,
                        }),
                        Report::Compressed(out.item_count as u64, out.skipped_count as u64),
                    ));
                }
                Self::Extract(src, path, folder_name) => {
                    let lower = src
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let is_tar = lower.ends_with(".tar")
                        || lower.ends_with(".tar.gz")
                        || lower.ends_with(".tgz")
                        || lower.ends_with(".tar.xz")
                        || lower.ends_with(".txz")
                        || lower.ends_with(".tar.bz2")
                        || lower.ends_with(".tbz2");
                    let is_7z = lower.ends_with(".7z");
                    if is_tar || is_7z {
                        let out_dir = path.join(&folder_name);
                        let out_uri = uri(&out_dir);
                        versions.check_writable(&out_uri).map_err(|e| e.to_string())?;
                        if out_dir.exists() {
                            return Err("La carpeta de destino ya existe".into());
                        }
                        std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
                        let status = if is_tar {
                            std::process::Command::new("tar")
                                .arg("-xf")
                                .arg(&src)
                                .arg("-C")
                                .arg(&out_dir)
                                .status()
                                .map_err(|e| format!("No se pudo ejecutar tar: {e}"))?
                        } else {
                            std::process::Command::new("7z")
                                .arg("x")
                                .arg("-y")
                                .arg(format!("-o{}", out_dir.display()))
                                .arg(&src)
                                .status()
                                .map_err(|e| format!("No se pudo ejecutar 7z: {e}"))?
                        };
                        if !status.success() {
                            let _ = std::fs::remove_dir_all(&out_dir);
                            return Err("No se pudo extraer el archivo comprimido".into());
                        }
                        return Ok((
                            Some(UndoRecord::Create {
                                uri: out_uri,
                                kind: ItemKind::Folder,
                            }),
                            Report::Extracted(folder_name),
                        ));
                    }
                    use crate::{
                        gio_node::GioNode,
                        transfer::{Node, NodeFactory},
                    };
                    let factory: NodeFactory =
                        Arc::new(|s: &str| Ok(Box::new(GioNode::new(s)) as Box<dyn Node>));
                    let mut engine = ZipExtractor::new(
                        Arc::new(GioArchiveOpener),
                        factory,
                        Arc::new(GioExtractionOutput),
                    )
                    .with_write_guard(versions.write_guard())
                    .with_progress(progress);
                    let out = engine
                        .extract(
                            &ExtractionRequest {
                                archive_uri: uri(&src),
                                destination_uri: uri(&path),
                                folder_name,
                            },
                            &ctx.cancel,
                        )
                        .map_err(|e| e.to_string())?;
                    return Ok((
                        Some(UndoRecord::Create {
                            uri: out.uri,
                            kind: ItemKind::Folder,
                        }),
                        Report::Extracted(out.name),
                    ));
                }

                Self::New(path, name, folder) => {
                    return create_item(
                        &uri(&path),
                        &name,
                        if folder {
                            ItemKind::Folder
                        } else {
                            ItemKind::File
                        },
                        &ctx,
                    )
                    .await
                    .map(|v| (Some(v.undo_record()), Report::Created))
                    .map_err(|e| e.to_string());
                }
                Self::Rename(path, name) => {
                    return rename_item(&uri(&path), &name, &ctx)
                        .await
                        .map(|v| (v.undo_record(), Report::Renamed))
                        .map_err(|e| e.to_string());
                }
                Self::Reverse(r) => reverse(&r, &ctx, progress)
                    .await
                    .map(|v| (v.inverse, v.result)),
                Self::Duplicate(src) => duplicate_items(
                    &src.iter().map(|p| uri(p)).collect::<Vec<_>>(),
                    &ctx,
                    progress,
                )
                .await
                .map(|v| (v.undo, v.result)),
                Self::Planned(scan, mut answers) => {
                    let _mark = mark_unfinished(Some(&scan.destination_folder));
                    if answers.is_empty() {
                        let answer = match policy {
                            ConflictPolicy::KeepBoth => Resolution::KeepBoth,
                            ConflictPolicy::Skip => Resolution::Skip,
                            ConflictPolicy::Replace => Resolution::Replace,
                        };
                        answers.resize(scan.conflicts.len(), answer);
                    }
                    run_resolved_transfer(&scan, &answers, &ctx, progress)
                        .await
                        .map(|v| (v.undo, v.result))
                }
                Self::Transfer(src, dst, mode) => {
                    let destination_folder =
                        matches!(mode, TransferMode::Copy | TransferMode::Move)
                            .then(|| uri(&dst));
                    let _mark = mark_unfinished(destination_folder.as_deref());
                    run_transfer(
                        &TransferRequest {
                            mode,
                            uris: src.iter().map(|p| uri(p)).collect(),
                            destination_folder,
                            policy,
                        },
                        &ctx,
                        progress,
                    )
                    .await
                    .map(|v| (v.undo, v.result))
                }
            }
            .map_err(|e| e.to_string())?;
            let (record, r) = result;
            Ok((record, Report::Transfer(r)))
        })
    }
}
