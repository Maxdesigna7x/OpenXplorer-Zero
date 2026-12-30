// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub use ox_core::browser::devices::Mounting;
impl Browser {
    pub fn authenticating(&self) -> bool {
        matches!(self.edit, Some(Edit::Form("login" | "domain" | "secret")))
    }
    pub fn start_mount(
        &mut self,
        name: String,
    ) -> Option<(&gio::MountOperation, &gio::Cancellable)> {
        if self.mounting.is_some() || self.job.is_some() {
            self.status = "Hay una operación en curso".into();
            return None;
        }
        self.status = format!("Conectando a {name} · Esc para cancelar");
        let origin = self.p().id;
        let m = self.mounting.insert(Mounting::new(name, origin));
        Some((&m.operation, &m.stop))
    }
    pub fn request_login(&mut self, u: &mut Ui) {
        if self.edit.is_some() || self.menu.is_some() || self.panels.page.is_some() {
            return;
        }
        if let Some(m) = &self.mounting {
            if let Some((message, choices)) = m.next_question() {
                let name = m.name.clone();
                self.show_mount_question(&name, message, choices);
                u.dirty();
                return;
            }
            if let Some((key, value)) = m.next_field() {
                self.edit = Some(Edit::Form(key));
                self.value = value;
                self.text_sel.select_all(&self.value);
                self.preedit.clear();
                self.extra.band = None;
                self.drag = None;
                u.dirty();
            }
        }
    }
    pub fn login_value(&mut self, field: &str, value: &str) {
        if let Some(m) = &self.mounting {
            m.answer(field, value)
        }
        self.preedit.clear();
        self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(0);
    }
    pub fn cancel_mount(&mut self) {
        if let Some(m) = &self.mounting {
            m.cancel(self.authenticating());
            if self.authenticating() {
                self.edit = None;
                self.value.clear();
                self.preedit.clear();
                self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(0);
            }
        }
    }
    pub fn mount(&mut self, key: String) {
        let bus = self.bus.clone();
        let Some((operation, stop)) = self.start_mount(key.clone()) else {
            return;
        };
        gio::File::for_uri(&key).mount_enclosing_volume(
            gio::MountMountFlags::NONE,
            Some(operation),
            Some(stop),
            move |res| {
                bus.send(Msg::Mounted(match res {
                    Ok(()) => Ok(key),
                    Err(e) if e.matches(gio::IOErrorEnum::AlreadyMounted) => Ok(key),
                    Err(e) => Err(e.to_string()),
                }))
            },
        );
    }
    pub fn mounted(&mut self, res: Result<String, String>) {
        if self.authenticating() {
            self.edit = None;
            self.value.clear();
            self.preedit.clear();
            self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(0)
        }
        let Some(m) = self.mounting.take() else {
            return;
        };
        m.operation.set_password(None);
        match res {
            Err(e) => self.status = e,
            Ok(key) => {
                self.status.clear();
                if self.p().id != m.origin || self.settings_open() {
                    self.status = "Unidad conectada".into();
                    return;
                }
                if let Some(dir) = gio::File::for_uri(&key).path() {
                    self.open_path(dir)
                } else {
                    self.location(key)
                }
            }
        }
    }
    pub fn release_mount(&mut self, uri: &str, eject: bool) -> Result<(), String> {
        if self.releasing || self.job.is_some() {
            return Err("Hay una operación en curso".into());
        }
        let mount = ox_core::browser::devices::releasable(uri, eject)?;
        let b = self.bus.clone();
        let done = move |result: Result<(), glib::Error>| {
            b.send(Msg::Released(result.map_err(|e| e.to_string())))
        };
        self.releasing = true;
        self.status = "Desconectando unidad…".into();
        if eject {
            mount.eject_with_operation(
                gio::MountUnmountFlags::NONE,
                None::<&gio::MountOperation>,
                gio::Cancellable::NONE,
                done,
            )
        } else {
            mount.unmount_with_operation(
                gio::MountUnmountFlags::NONE,
                None::<&gio::MountOperation>,
                gio::Cancellable::NONE,
                done,
            )
        }
        Ok(())
    }
}
