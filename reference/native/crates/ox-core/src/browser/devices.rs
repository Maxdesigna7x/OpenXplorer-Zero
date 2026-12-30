// SPDX-License-Identifier: AGPL-3.0-only
//! GIO authentication and volume checks, independent of the prompt widget.
use gio::prelude::*;
use gio::{AskPasswordFlags as Flags, MountOperationResult as Reply};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
/// One asynchronous GIO mount request, including its authentication sequence.
pub struct Mounting {
    /// Operation passed to GIO when mounting.
    pub operation: gio::MountOperation,
    /// Cancellation handle for the pending operation.
    pub stop: gio::Cancellable,
    /// Human-readable target.
    pub name: String,
    /// Caller token identifying where the request originated.
    pub origin: u64,
    fields: Rc<RefCell<VecDeque<(&'static str, String)>>>,
    question: Rc<RefCell<Option<(String, Vec<String>)>>>,
    anonymous_supported: Rc<RefCell<bool>>,
}
impl Mounting {
    /// Start a credential exchange with password storage disabled.
    pub fn new(name: String, origin: u64) -> Self {
        let operation = gio::MountOperation::new();
        operation.set_password_save(gio::PasswordSave::Never);
        let fields = Rc::new(RefCell::new(VecDeque::new()));
        let question = Rc::new(RefCell::new(None));
        let anonymous_supported = Rc::new(RefCell::new(false));
        let requests = fields.clone();
        let anon_flag = anonymous_supported.clone();
        operation.connect_ask_password(move |op, _, user, domain, flags| {
            let mut pending = requests.borrow_mut();
            pending.clear();
            *anon_flag.borrow_mut() = flags.contains(Flags::ANONYMOUS_SUPPORTED);
            if flags.contains(Flags::NEED_USERNAME) {
                pending.push_back(("login", user.to_owned()))
            }
            if flags.contains(Flags::NEED_DOMAIN) {
                pending.push_back(("domain", domain.to_owned()))
            }
            if flags.contains(Flags::NEED_PASSWORD) {
                pending.push_back(("secret", String::new()))
            }
            if pending.is_empty() {
                drop(pending);
                if flags.contains(Flags::ANONYMOUS_SUPPORTED) {
                    op.set_anonymous(true);
                    op.reply(Reply::Handled);
                } else {
                    op.reply(Reply::Aborted);
                }
            }
        });
        let q_ref = question.clone();
        operation.connect_local("ask-question", false, move |values| {
            let op = values.first()?.get::<gio::MountOperation>().ok()?;
            let message = values
                .get(1)
                .and_then(|v| v.get::<String>().ok())
                .unwrap_or_default();
            let list = values
                .get(2)
                .and_then(|v| v.get::<Vec<String>>().ok())
                .unwrap_or_default();
            if list.is_empty() {
                op.reply(Reply::Aborted);
            } else {
                *q_ref.borrow_mut() = Some((message, list));
            }
            None
        });
        Self {
            operation,
            name,
            origin,
            fields,
            question,
            anonymous_supported,
            stop: gio::Cancellable::new(),
        }
    }
    /// Next field requested by GIO, with its initial value.
    pub fn next_field(&self) -> Option<(&'static str, String)> {
        self.fields.borrow_mut().pop_front()
    }
    /// Next interactive question requested by GIO (e.g. SSH host key verification).
    pub fn next_question(&self) -> Option<(String, Vec<String>)> {
        self.question.borrow_mut().take()
    }
    /// Answer a pending GIO `ask-question` with the chosen index, or `None` to abort.
    pub fn answer_question(&self, choice: Option<usize>) {
        if let Some(index) = choice {
            self.operation.set_choice(index as i32);
            self.operation.reply(Reply::Handled);
        } else {
            self.operation.reply(Reply::Aborted);
        }
    }
    /// Abort a pending authentication without persisting a password.
    pub fn cancel(&self, waiting: bool) {
        if waiting || self.question.borrow_mut().take().is_some() {
            self.operation.reply(Reply::Aborted)
        }
        self.fields.borrow_mut().clear();
        self.stop.cancel();
    }
    /// Supply a field and release the GIO request when all fields are answered.
    pub fn answer(&self, field: &str, value: &str) {
        match field {
            "login" => {
                if value.is_empty() && *self.anonymous_supported.borrow() {
                    self.operation.set_anonymous(true);
                    self.fields.borrow_mut().clear();
                } else {
                    self.operation.set_username(Some(value));
                }
            }
            "domain" => self.operation.set_domain(Some(value)),
            "secret" => self.operation.set_password(Some(value)),
            _ => return,
        }
        if self.fields.borrow().is_empty() {
            self.operation.reply(Reply::Handled)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mount_prompt_order_and_no_persistence() {
        let m = Mounting::new("simulado".into(), 0);
        let flags = Flags::NEED_USERNAME | Flags::NEED_DOMAIN | Flags::NEED_PASSWORD;
        m.operation
            .emit_by_name::<()>("ask-password", &[&"Prueba", &"usuario", &"dominio", &flags]);
        for (field, value) in [("login", "usuario"), ("domain", "dominio"), ("secret", "")] {
            assert_eq!(
                m.fields.borrow_mut().pop_front(),
                Some((field, value.into()))
            );
            m.answer(field, value);
        }
        assert_eq!(m.operation.password_save(), gio::PasswordSave::Never);
        assert_eq!(m.operation.username().as_deref(), Some("usuario"));
        assert_eq!(m.operation.domain().as_deref(), Some("dominio"));
    }
    #[test]
    fn mount_question_captures_choices_and_replies() {
        let m = Mounting::new("sftp://host".into(), 0);
        let choices = vec!["Conectar".to_string(), "Cancelar".to_string()];
        m.operation
            .emit_by_name::<()>("ask-question", &[&"¿Confiar en clave SSH?", &choices]);
        let (msg, opts) = m.next_question().expect("question should be queued");
        assert!(msg.contains("SSH"));
        assert_eq!(opts, choices);
        m.answer_question(Some(0));
        assert_eq!(m.operation.choice(), 0);
    }
    #[test]
    fn drive_summary_reads_root_filesystem() {
        let summary = drive_summary("file:///").expect("root drive summary");
        assert!(!summary.filesystem.is_empty());
        assert!(!summary.kind.is_empty());
    }
}
/// Revalidate the current mount and its capabilities before releasing it.
pub fn releasable(uri: &str, eject: bool) -> Result<gio::Mount, String> {
    let mount = gio::VolumeMonitor::get()
        .mounts()
        .into_iter()
        .find(|m| crate::location::same_location(m.root().uri().as_str(), uri))
        .ok_or("Ya no está montada")?;
    if uri == "file:///"
        || if eject {
            !mount.can_eject()
        } else {
            !mount.can_unmount()
        }
    {
        return Err("La unidad no admite esta operación".into());
    }
    Ok(mount)
}

/// Capacity and available bytes. Unknown or zero sizes have no progress bar.
pub fn capacity(uri: &str) -> Option<(u64, u64)> {
    let info = gio::File::for_uri(uri)
        .query_filesystem_info("filesystem::size,filesystem::free", gio::Cancellable::NONE)
        .ok()?;
    let size = info.attribute_uint64("filesystem::size");
    (size > 0).then(|| (size, info.attribute_uint64("filesystem::free").min(size)))
}

/// Human-readable device facts for a mounted drive or network share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSummary {
    /// Volume label from udev, empty if unavailable.
    pub label: String,
    /// Localized Spanish drive type (`Disco local`, `Disco extraíble`, `Unidad de red`, `Unidad de CD`).
    pub kind: &'static str,
    /// Display filesystem name (`NTFS`, `FAT32`, `exFAT`, `ext4`, etc.).
    pub filesystem: String,
    /// Backing block device or mount source, empty if unknown.
    pub source: String,
}

/// Inspect a mounted drive's filesystem, block device and type without mounting anything.
pub fn drive_summary(uri: &str) -> Option<DriveSummary> {
    let file = gio::File::for_uri(uri);
    let info = file
        .query_filesystem_info(
            "filesystem::type,filesystem::remote",
            gio::Cancellable::NONE,
        )
        .ok();
    let mounted_fs = info
        .as_ref()
        .and_then(|i| i.attribute_string("filesystem::type"))
        .map(|s| s.to_string())
        .unwrap_or_default();
    let remote = info
        .as_ref()
        .is_some_and(|i| i.boolean("filesystem::remote"))
        || !uri.starts_with("file://");
    let source = file
        .path()
        .and_then(|p| mount_source_for(&p))
        .unwrap_or_default();
    let block = super::drive_facts::read_block_facts(&source);
    let filesystem = super::drive_facts::filesystem_name(&mounted_fs, &block);
    if filesystem.is_empty() && source.is_empty() && !remote {
        return None;
    }
    let kind = match super::drive_facts::drive_type(&mounted_fs, remote, &block) {
        super::drive_facts::DriveType::Local => "Disco local",
        super::drive_facts::DriveType::Removable => "Disco extraíble",
        super::drive_facts::DriveType::Network => "Unidad de red",
        super::drive_facts::DriveType::Cd => "Unidad de CD",
    };
    Some(DriveSummary {
        label: block.label,
        kind,
        filesystem,
        source,
    })
}

fn mount_source_for(path: &std::path::Path) -> Option<String> {
    let target = path.to_string_lossy();
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let mut best: Option<(usize, String)> = None;
    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let (Some(src), Some(mp)) = (parts.next(), parts.next()) else {
            continue;
        };
        let mp = mp.replace("\\040", " ");
        if target == mp || (mp == "/" || target.starts_with(&format!("{mp}/"))) {
            if best.as_ref().is_none_or(|(len, _)| mp.len() >= *len) {
                best = Some((mp.len(), src.to_owned()));
            }
        }
    }
    best.map(|(_, s)| s)
}
