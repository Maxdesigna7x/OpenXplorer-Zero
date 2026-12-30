// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub use ox_core::browser::navigation::{PC, address};
pub struct Drive {
    pub name: String,
    pub uri: String,
    pub space: Option<(u64, u64)>,
    pub network: bool,
    pub pin: bool,
    pub volume: Option<gio::Volume>,
    pub release: Option<bool>,
}
impl Drive {
    pub fn group(&self) -> usize {
        if self.pin { 2 } else { self.network as usize }
    }
}
#[derive(Default)]
pub struct ComputerView {
    _watch: Option<Watch>,
    pub drives: Vec<Drive>,
    pub closed: [bool; 3],
    pub visible: Vec<usize>,
    pub lines: Vec<usize>,
    pub group: usize,
}
struct Watch(gio::VolumeMonitor, Vec<glib::SignalHandlerId>);
impl Drop for Watch {
    fn drop(&mut self) {
        for id in self.1.drain(..) {
            self.0.disconnect(id)
        }
    }
}
impl ComputerView {
    pub fn read(id: u64, b: &Bus) -> Box<Self> {
        let mut drives = vec![Drive {
            name: "Disco local (/)".into(),
            uri: "file:///".into(),
            network: false,
            space: None,
            pin: false,
            volume: None,
            release: None,
        }];
        let monitor = gio::VolumeMonitor::get();
        for row in ox_core::browser::volumes::from_monitor(&monitor) {
            use ox_core::browser::volumes::{VolumeFacts, VolumeState};
            let network = row.is_network();
            let (uri, volume, release) = match row.state {
                VolumeState::Mounted { uri, controls } => {
                    if drives.iter().any(|d| d.uri == uri) {
                        continue;
                    }
                    (
                        uri,
                        None,
                        if controls.can_eject {
                            Some(true)
                        } else {
                            controls.can_unmount.then_some(false)
                        },
                    )
                }
                VolumeState::Mountable { id } => {
                    let Some(volume) = monitor
                        .volumes()
                        .into_iter()
                        .find(|v| VolumeFacts::from_volume(v).id() == id)
                    else {
                        continue;
                    };
                    (String::new(), Some(volume), None)
                }
            };
            drives.push(Drive {
                name: row.label,
                uri,
                network,
                volume,
                release,
                pin: false,
                space: None,
            });
        }
        let mounted: Vec<_> = drives.iter().map(|v| v.uri.clone()).collect();
        for uri in workspace::read::<Vec<String>>("network.json") {
            if ox_core::browser::navigation::endpoint(&uri).is_err() {
                continue;
            }
            if drives
                .iter()
                .any(|d| d.uri.trim_end_matches('/') == uri.trim_end_matches('/'))
            {
                continue;
            }
            drives.push(Drive {
                name: uri.clone(),
                uri,
                network: true,
                space: None,
                pin: false,
                volume: None,
                release: None,
            });
        }
        let home = PathBuf::from(env::var_os("HOME").unwrap_or("/".into()));
        let pins = ox_core::browser::profile::pins(&config());
        let standard = ui::standard_dirs(&home)
            .into_iter()
            .filter(|(p, ..)| p.is_dir())
            .map(|(p, name, ..)| (p, name.to_string()));
        let custom = pins.into_iter().map(|p| {
            let name = ui::label(&p);
            (p, name)
        });
        for (path, name) in standard.chain(custom) {
            let uri = gio::File::for_path(path).uri().to_string();
            if !drives.iter().any(|d| d.uri == uri) {
                drives.push(Drive {
                    name,
                    uri,
                    network: false,
                    pin: true,
                    space: None,
                    volume: None,
                    release: None,
                });
            }
        }
        drives.sort_by_key(|v| (v.group() + 1) % 3);
        let mut closed = [false, false, true];
        for (dst, src) in closed
            .iter_mut()
            .zip(workspace::read::<Vec<bool>>("drives.json"))
        {
            *dst = src;
        }
        let bus = b.clone();
        thread::spawn(move || {
            for uri in mounted.into_iter().filter(|s| !s.is_empty()) {
                if let Some((size, free)) = ox_core::browser::devices::capacity(&uri) {
                    bus.send(Msg::Capacity(id, uri, size, free))
                }
            }
        });
        let notify = || {
            let b = b.clone();
            move || b.send(Msg::DrivesChanged(id))
        };
        let (a, r, v, w) = (notify(), notify(), notify(), notify());
        let signals = vec![
            monitor.connect_mount_added(move |_, _| a()),
            monitor.connect_mount_removed(move |_, _| r()),
            monitor.connect_volume_added(move |_, _| v()),
            monitor.connect_volume_removed(move |_, _| w()),
        ];
        Box::new(Self {
            _watch: Some(Watch(monitor, signals)),
            drives,
            closed,
            ..Default::default()
        })
    }
}
impl Browser {
    pub fn computer(&mut self) {
        self.edit = None;
        let b = self.bus.clone();
        self.pm().go(PC.into(), &b);
    }
    pub fn drive_selection(&mut self, i: usize, ctrl: bool, shift: bool) {
        let p = self.pm();
        let Some(pc) = p.machine.as_ref() else { return };
        if !pc.visible.contains(&i) {
            return;
        }
        if !ctrl {
            p.selected.clear()
        }
        if shift && pc.visible.contains(&p.anchor) {
            p.selected.extend(
                pc.visible
                    .iter()
                    .copied()
                    .filter(|v| *v >= i.min(p.anchor) && *v <= i.max(p.anchor)),
            );
        } else {
            p.anchor = i;
            if !p.selected.insert(i) {
                p.selected.remove(&i);
            }
        }
        p.lead = i;
        let row = pc.lines[i];
        if row < p.scroll {
            p.scroll = row
        }
        if row + 2 > p.scroll + p.page {
            p.scroll = row + 2 - p.page
        }
    }
    pub fn drive_keys(&mut self, k: u32, u: &mut Ui) -> bool {
        let p = self.p();
        if p.places.is_some() {
            return false;
        }
        let Some(pc) = &p.machine else { return false };
        if (u.shift() && k == 68) || k == 127 {
            self.command(u, Menu(11));
            return true;
        }
        if !matches!(k, 103 | 108 | 105 | 106 | 102 | 107 | 104 | 109) || u.alt() || u.ctrl() {
            return false;
        }
        if pc.visible.is_empty() {
            return true;
        }
        let pos = pc.visible.iter().position(|i| *i == p.lead).unwrap_or(0);
        let next = match k {
            102 => 0,
            107 => pc.visible.len() - 1,
            _ if p.selected.is_empty() => 0,
            105 => pos.saturating_sub(1),
            106 => pos + 1,
            103 => pos.saturating_sub(p.stride),
            108 => pos + p.stride,
            104 => pos.saturating_sub((p.page / 2).max(1) * p.stride),
            _ => pos + (p.page / 2).max(1) * p.stride,
        }
        .min(pc.visible.len() - 1);
        self.drive_selection(pc.visible[next], false, u.shift());
        true
    }
    pub fn open_drive(&mut self, i: usize, background: bool) {
        let Some(d) = self.p().machine.as_ref().and_then(|v| v.drives.get(i)) else {
            return;
        };
        if let Some(volume) = &d.volume {
            let b = self.bus.clone();
            let v = volume.clone();
            let volume = volume.clone();
            let name = d.name.clone();
            let Some((op, stop)) = self.start_mount(name) else {
                return;
            };
            volume.mount(
                gio::MountMountFlags::NONE,
                Some(op),
                Some(stop),
                move |res| {
                    b.send(Msg::Mounted(res.map_err(|e| e.to_string()).and_then(
                        |_| {
                            v.get_mount()
                                .map(|m| m.root().uri().to_string())
                                .ok_or("La unidad no está disponible".into())
                        },
                    )))
                },
            );
            self.status = "Montando unidad…".into();
        } else if let Some(dir) = gio::File::for_uri(&d.uri).path() {
            if background && self.picker.is_none() {
                self.tabs.push(Tab::new(dir, &self.bus))
            } else {
                self.open_path(dir)
            }
        } else {
            if d.release.is_none() && d.network {
                self.mount(d.uri.clone())
            } else {
                self.location(d.uri.clone())
            }
        }
    }
}
