// SPDX-License-Identifier: AGPL-3.0-only
//! Lightweight AT-SPI2 accessibility announcements over D-Bus without GTK.
//!
//! Connects lazily to the desktop's `org.a11y.Bus` when available and emits
//! standard `org.a11y.atspi.Event.Object.Announcement` signals (AT-SPI 2.46+)
//! so screen readers such as Orca announce folder changes, status updates and
//! dialog titles. Fails silently with zero overhead when no accessibility bus
//! is active.

use gio::prelude::*;
use std::sync::mpsc;
use std::thread;

/// Politeness level for an AT-SPI2 screen-reader announcement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Politeness {
    /// Wait for the screen reader to finish speaking (`ATSPI_LIVE_POLITE`).
    Polite = 1,
    /// Interrupt current speech for urgent notices (`ATSPI_LIVE_ASSERTIVE`).
    Assertive = 2,
}

/// Asynchronous handle for sending screen-reader announcements off the UI thread.
#[derive(Clone)]
pub struct Announcer {
    tx: Option<mpsc::SyncSender<(String, Politeness)>>,
}

impl Announcer {
    /// Disabled announcer that does nothing (used in benchmarks and tests).
    pub fn disabled() -> Self {
        Self { tx: None }
    }

    /// Start a background AT-SPI2 announcement worker if accessibility is enabled.
    pub fn start() -> Self {
        if std::env::var_os("OX_TIMING").is_some()
            || std::env::var_os("GTK_A11Y").as_deref() == Some(std::ffi::OsStr::new("none"))
        {
            return Self::disabled();
        }
        let (tx, rx) = mpsc::sync_channel::<(String, Politeness)>(16);
        thread::spawn(move || {
            let Some(conn) = connect_a11y_bus() else {
                return;
            };
            while let Ok((text, politeness)) = rx.recv() {
                emit_announcement(&conn, &text, politeness);
            }
        });
        Self { tx: Some(tx) }
    }

    /// Queue a screen-reader announcement without blocking the caller.
    pub fn say(&self, text: impl Into<String>, politeness: Politeness) {
        let Some(tx) = &self.tx else { return };
        let text = text.into();
        if !text.trim().is_empty() {
            let _ = tx.try_send((text, politeness));
        }
    }
}

/// Build the AT-SPI2 `Announcement` D-Bus signal body `(siiv(so))`.
pub fn announcement_payload(text: &str, politeness: Politeness) -> glib::Variant {
    let any = text.to_variant();
    let path = glib::variant::ObjectPath::try_from("/org/a11y/atspi/accessible/root")
        .expect("static AT-SPI2 root path");
    let app = (":0.0", path);
    ("", politeness as i32, 0i32, any, app).to_variant()
}

fn connect_a11y_bus() -> Option<gio::DBusConnection> {
    let session = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let reply = session
        .call_sync(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            "org.a11y.Bus",
            "GetAddress",
            None,
            None,
            gio::DBusCallFlags::NONE,
            500,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let addr: String = reply.child_get(0);
    if addr.is_empty() {
        return None;
    }
    gio::DBusConnection::for_address_sync(
        &addr,
        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None::<&gio::DBusAuthObserver>,
        gio::Cancellable::NONE,
    )
    .ok()
}

fn emit_announcement(conn: &gio::DBusConnection, text: &str, politeness: Politeness) {
    let body = announcement_payload(text, politeness);
    let _ = conn.emit_signal(
        None,
        "/org/a11y/atspi/accessible/root",
        "org.a11y.atspi.Event.Object",
        "Announcement",
        Some(&body),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_announcer_is_a_safe_noop() {
        let a = Announcer::disabled();
        a.say("Carpeta abierta", Politeness::Polite);
        assert!(a.tx.is_none());
    }

    #[test]
    fn announcement_payload_encodes_atspi_signature() {
        let payload = announcement_payload("Listo", Politeness::Assertive);
        assert_eq!(payload.type_().as_str(), "(siiv(so))");
    }
}
