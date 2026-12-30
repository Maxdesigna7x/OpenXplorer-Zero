// SPDX-License-Identifier: AGPL-3.0-only
//! Optional local session integration. No D-Bus name is claimed on normal launches.
use super::*;
use ox_core::integration::*;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
enum Request {
    Manager(FileManagerRequest),
    Choose(ChooserCall),
}
pub struct Services {
    queue: Rc<RefCell<VecDeque<Request>>>,
    _manager: Option<FileManagerBus>,
    _chooser: Option<FileChooserBus>,
    _owner: Option<gio::OwnerId>,
}
pub struct Picker {
    pub call: ChooserCall,
    previous: usize,
    pub filter: Option<usize>,
    pub choices: Vec<(String, String)>,
}
impl Services {
    pub fn connect(manager: bool, chooser: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let connection = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)?;
        let queue = Rc::new(RefCell::new(VecDeque::new()));
        let mut service = Self {
            queue: queue.clone(),
            _manager: None,
            _chooser: None,
            _owner: None,
        };
        if manager {
            let q = queue.clone();
            let mut manager = FileManagerBus::new(
                connection.clone(),
                move |r, _| {
                    if q.borrow().len() >= 16 {
                        return Err(RequestNotOpened);
                    }
                    q.borrow_mut().push_back(Request::Manager(r));
                    Ok(())
                },
                || {},
            );
            manager.enable()?;
            service._manager = Some(manager);
        }
        if chooser {
            let mut bus = FileChooserBus::new(connection.clone(), move |call| {
                if queue.borrow().len() >= 4 {
                    return Err(ChooserNotShown);
                }
                queue.borrow_mut().push_back(Request::Choose(call));
                Ok(())
            });
            bus.export()?;
            service._owner = Some(gio::bus_own_name_on_connection(
                &connection,
                "io.winspace.OpenXplorerZero",
                gio::BusNameOwnerFlags::DO_NOT_QUEUE,
                |_, _| {},
                |_, _| eprintln!("Nombre del selector no disponible"),
            ));
            service._chooser = Some(bus);
        }
        Ok(service)
    }
}
impl Browser {
    pub fn desktop_events(&mut self, u: &mut Ui) {
        let context = glib::MainContext::default();
        for _ in 0..32 {
            if !context.iteration(false) {
                break;
            }
        }
        if self
            .picker
            .as_ref()
            .is_some_and(|p| p.call.reply.is_answered())
        {
            self.end_pick(ChooserAnswer::Ended);
            u.dirty()
        }
        if self.picker.is_some()
            || self.job.is_some()
            || self.mounting.is_some()
            || self.edit.is_some()
            || self.menu.is_some()
            || self.panels.page.is_some()
            || self.drag.is_some()
        {
            return;
        }
        let req = self
            .services
            .as_ref()
            .unwrap()
            .queue
            .borrow_mut()
            .pop_front();
        match req {
            Some(Request::Manager(request)) => {
                let method = request.method();
                let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = vec![];
                let mut remote = None;
                for key in request.uris() {
                    let Some(path) = gio::File::for_uri(key).path() else {
                        remote = Some(key.clone());
                        continue;
                    };
                    let (folder, name) =
                        if method == FileManagerMethod::ShowFolders || path.parent().is_none() {
                            (path, None)
                        } else {
                            (
                                path.parent().unwrap().to_owned(),
                                path.file_name().map(PathBuf::from),
                            )
                        };
                    if !folder.is_dir() {
                        continue;
                    }
                    let i = groups
                        .iter()
                        .position(|(p, _)| p == &folder)
                        .unwrap_or_else(|| {
                            groups.push((folder, vec![]));
                            groups.len() - 1
                        });
                    if let Some(n) = name {
                        groups[i].1.push(n)
                    }
                }
                let mut first = None;
                for (folder, names) in groups {
                    let index = self
                        .tabs
                        .iter()
                        .position(|t| !t.settings && t.panes[t.focus].path == folder)
                        .unwrap_or_else(|| {
                            self.tabs.push(Tab::new(folder, &self.bus));
                            self.tabs.len() - 1
                        });
                    first.get_or_insert(index);
                    self.active = index;
                    let b = self.bus.clone();
                    let pane = self.pm();
                    pane.leave_place();
                    pane.query.clear();
                    pane.selected.clear();
                    pane.reveal_names = names;
                    if pane
                        .reveal_names
                        .iter()
                        .any(|p| p.as_os_str().as_encoded_bytes().starts_with(b"."))
                    {
                        pane.hidden = true
                    }
                    pane.scroll = 0;
                    pane.rows.clear();
                    pane.load(&b)
                }
                if let Some(i) = first {
                    self.active = i;
                    if method == FileManagerMethod::ShowItemProperties {
                        self.panels.pending = Some("properties".into())
                    }
                } else if let Some(uri) = remote {
                    self.location(uri)
                }
            }
            Some(Request::Choose(call)) => {
                if call.reply.is_answered() {
                    return;
                }
                let folder = call
                    .request
                    .current_folder
                    .as_ref()
                    .filter(|d| d.is_dir())
                    .cloned()
                    .unwrap_or_else(|| self.p().path.clone());
                let folder = if folder.is_absolute() {
                    folder
                } else {
                    self.home.clone()
                };
                let previous = self.active;
                self.tabs.push(Tab::new(folder, &self.bus));
                self.active = self.tabs.len() - 1;
                let filter = call
                    .request
                    .current_filter
                    .or_else(|| (!call.request.filters.is_empty()).then_some(0));
                let choices = call
                    .request
                    .choices
                    .iter()
                    .map(|c| (c.id.clone(), c.initial.clone()))
                    .collect();
                self.picker = Some(Picker {
                    call,
                    previous,
                    filter,
                    choices,
                });
                self.status.clear()
            }
            None => return,
        }
        u.dirty()
    }
    pub fn end_pick(&mut self, answer: ChooserAnswer) {
        if let Some(p) = self.picker.take() {
            if !p.call.reply.is_answered() {
                p.call.reply.send(&answer)
            }
            self.tabs.pop();
            self.active = p.previous.min(self.tabs.len() - 1);
            self.edit = None;

            self.menu = None;
            self.panels = Default::default();
            self.status.clear()
        }
    }
    pub fn decide_pick(&mut self) {
        let Some(p) = &self.picker else { return };
        match &p.call.request.mode {
            ChooserMode::Open {
                multiple,
                directory,
            } => {
                let Some(files) = ox_core::browser::desktop::open_selection(
                    &self.p().path,
                    self.p().files(),
                    *directory,
                    *multiple,
                ) else {
                    self.status = "Revisa el tipo y la cantidad de elementos seleccionados".into();
                    return;
                };
                self.finish_pick(files);
            }
            ChooserMode::Save { name } => {
                self.value = self
                    .p()
                    .files()
                    .first()
                    .filter(|p| p.is_file())
                    .map_or_else(|| name.clone(), |f| ui::label(f));
                self.text_sel.select_all(&self.value);
                self.edit = Some(Edit::Form("save-as"));
            }
            ChooserMode::SaveFiles { .. } => self.finish_pick(vec![
                self.p()
                    .files()
                    .into_iter()
                    .find(|p| p.is_dir())
                    .unwrap_or_else(|| self.p().path.clone()),
            ]),
        }
    }
    pub fn save_pick(&mut self, value: String) -> Result<(), String> {
        let (path, exists) =
            ox_core::browser::desktop::save_target(&self.p().path, &value, &versions())?;
        if exists {
            self.targets = vec![path];
            self.edit = Some(Edit::Overwrite);
            self.value = value;
            self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(0)
        } else {
            self.finish_pick(vec![path])
        }
        Ok(())
    }
    pub fn finish_pick(&mut self, locations: Vec<PathBuf>) {
        if let Some(p) = &self.picker {
            let writable = ox_core::browser::desktop::writable(&locations, &versions());
            self.end_pick(ChooserAnswer::Chosen {
                locations,
                filter: p.filter,
                choices: p.choices.clone(),
                writable,
            })
        }
    }
}
