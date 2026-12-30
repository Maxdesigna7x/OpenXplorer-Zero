// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::ui::label;
pub use ox_core::browser::desktop::spawn;
impl Browser {
    pub fn hit_at(&self, u: &Ui) -> Option<Cmd> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(u.cursor.0, u.cursor.1))
            .map(|(_, a)| a.clone())
    }
    pub fn text_byte_at_x(&self, cursor_x: i32) -> usize {
        if self.extra.text_char_xs.is_empty() {
            return self.value.len();
        }
        let mut best_idx = 0usize;
        let mut best_dist = i32::MAX;
        for &(byte_idx, px) in &self.extra.text_char_xs {
            let d = (cursor_x - px).abs();
            if d < best_dist {
                best_dist = d;
                best_idx = byte_idx;
            }
        }
        best_idx.min(self.value.len())
    }
    fn apply_slider_live(&mut self, id: u8, raw_val: i32) {
        match id {
            0 => {
                let v = raw_val.clamp(0, 32);
                self.extra.grid_gap = v;
                self.options.grid_gap = v;
            }
            1 => {
                let v = raw_val.clamp(0, 32);
                self.extra.grid_padding = v;
                self.options.grid_padding = v;
            }
            2 => {
                let v = raw_val.clamp(0, 20);
                self.extra.corner_radius = v;
                self.options.corner_radius = v;
            }
            3 => {
                let snapped = ((raw_val.clamp(80, 200) + 2) / 5 * 5).clamp(80, 200) as u32;
                self.options.text_size = snapped;
            }
            _ => {}
        }
    }
    fn commit_slider(&mut self, _id: u8) {
        let before = workspace::read::<settings::Options>("options.json");
        if let Ok(new) = self.options.commit(&before, &config()) {
            self.options = new;
        }
    }
    fn open_context_menu(
        &mut self,
        target: context_menu::ContextTarget,
        target_path: Option<&Path>,
        kind: u8,
        x: i32,
        y: i32,
    ) {
        let is_drive = matches!(
            target,
            context_menu::ContextTarget::SidebarFolder { is_drive: true, .. }
        );
        let quick_apps = if is_drive {
            Vec::new()
        } else {
            target_path
                .map(ox_core::browser::custom_icon::discover_quick_apps)
                .unwrap_or_default()
        };
        self.extra.ctx_entries = context_menu::build_menu(&target, &quick_apps);
        self.extra.ctx_target = Some(target);
        self.menu_index = None;
        self.menu = Some((kind, x, y));
    }
    fn compress_with_format(&mut self, fmt: &str, files: Vec<PathBuf>, dst_dir: PathBuf) {
        if files.is_empty() {
            return;
        }
        match fmt {
            "zip" => {
                self.targets = files;
                self.value = format!("{}.zip", label(&self.targets[0]));
                self.text_sel.select_all(&self.value);
                self.edit = Some(Edit::Compress);
            }
            "tar" | "7z" => {
                let base_name = label(&files[0]);
                let ext = if fmt == "tar" { "tar.gz" } else { "7z" };
                let is_tar = fmt == "tar";
                let bus = self.bus.clone();
                self.status = format!("Comprimiendo en .{ext}…");
                thread::spawn(move || {
                    let res = if is_tar {
                        ox_core::browser::custom_icon::compress_tar_gz(&files, &dst_dir, &base_name)
                    } else {
                        ox_core::browser::custom_icon::compress_7z(&files, &dst_dir, &base_name)
                    };
                    bus.send(Msg::ArchiveDone(res));
                });
            }
            _ => self.panel("compress-to"),
        }
    }
    fn paste_text(&mut self, mime: String, text: String) {
        if matches!(
            self.edit,
            Some(
                Edit::Path
                    | Edit::Search
                    | Edit::Form(_)
                    | Edit::Indexed
                    | Edit::Folder
                    | Edit::File
                    | Edit::Compress
                    | Edit::Extract
                    | Edit::Rename
            )
        ) {
            let cleaned: String = text
                .chars()
                .filter(|c| !c.is_control())
                .take(4096)
                .collect();
            self.text_sel.insert(&mut self.value, &cleaned);
            return;
        }
        if self.edit.is_some() {
            return;
        }
        if self.job.is_some() {
            return;
        }
        let Some(dst) = self.paste_target.take() else {
            return;
        };
        let Some((files, cut)) =
            ox_core::browser::exchange::receive(&mime, text.as_bytes(), &self.cut)
        else {
            self.status = "El portapapeles no contiene una lista de archivos locales válida".into();
            return;
        };
        if files.is_empty() {
            self.status = "No hay archivos locales en el portapapeles".into();
            return;
        }
        self.start(
            Job::Transfer(
                files,
                dst,
                if cut {
                    TransferMode::Move
                } else {
                    TransferMode::Copy
                },
            ),
            0,
        );
    }
    fn begin(&mut self, kind: Edit) {
        self.targets = if matches!(
            kind,
            Edit::Rename | Edit::Delete | Edit::Trash | Edit::Compress | Edit::Extract
        ) {
            self.p().files()
        } else {
            Vec::new()
        };
        self.value = match kind {
            Edit::Overwrite | Edit::Form(_) | Edit::DropFiles | Edit::Restore => return,
            Edit::Path => self
                .p()
                .places
                .as_ref()
                .map_or_else(|| self.p().path.display().to_string(), |v| v.key.clone()),
            Edit::Search if self.p().places.is_some() => self.p().place_filter.clone(),
            Edit::Search => self.p().query.clone(),
            Edit::Indexed => String::new(),
            Edit::Folder => "Nueva carpeta".into(),
            Edit::File => "Documento.txt".into(),
            Edit::WebLink => "https://".into(),
            Edit::Compress => {
                let Some(f) = self.targets.first() else {
                    return;
                };
                format!("{}.zip", label(f))
            }
            Edit::Extract => {
                if self.targets.len() != 1 {
                    return;
                }
                ox_core::archive::suggested_folder_name(&label(&self.targets[0]))
                    .unwrap_or_else(|_| "Extraído".into())
            }
            Edit::Rename => {
                let Some(f) = self.targets.first() else {
                    return;
                };
                label(f)
            }
            Edit::Delete | Edit::Trash => {
                if self.targets.is_empty() {
                    return;
                }
                format!(
                    "{} elementos · {}",
                    self.targets.len(),
                    label(&self.targets[0])
                )
            }
            Edit::Undo | Edit::Redo => {
                let dir = if kind == Edit::Undo {
                    JournalDirection::Undo
                } else {
                    JournalDirection::Redo
                };
                let Some(entry) = self.journal.take(dir) else {
                    self.status = "Sin operaciones disponibles".into();
                    return;
                };
                let warning = if dir == JournalDirection::Undo {
                    ox_core::browser::operation::changed_copies_warning(&entry)
                } else {
                    None
                };
                self.journal.put_back(dir, entry);
                warning.unwrap_or_else(|| {
                    ox_core::browser::operation::journal_action_label(&self.journal, dir)
                })
            }
        };
        self.text_sel.select_all(&self.value);
        // OPS-010: Preselect base name (excluding extension) when renaming a file.
        if kind == Edit::Rename && self.targets.first().is_some_and(|p| !p.is_dir()) {
            if let Some(dot) = self.value.rfind('.') {
                if dot > 0 {
                    self.text_sel.anchor = 0;
                    self.text_sel.caret = dot;
                }
            }
        }
        self.edit = Some(kind);
        if kind == Edit::Trash && self.options.skip_trash {
            self.accept()
        }
    }
    fn accept(&mut self) {
        let Some(e) = self.edit.take() else { return };
        let v = std::mem::take(&mut self.value);
        if let Edit::Form(field @ ("login" | "domain" | "secret")) = e {
            self.login_value(field, &v);
            return;
        }
        let b = self.bus.clone();
        if self.job.is_some() && !matches!(e, Edit::Path | Edit::Search) {
            return;
        }
        match e {
            Edit::Overwrite => self.finish_pick(self.targets.clone()),
            Edit::Form(key) => {
                if let Err(err) = self.submit_form(key, v) {
                    self.status = err
                }
            }
            Edit::Path => {
                if v.starts_with("http://") || v.starts_with("https://") {
                    if let Err(e) = spawn(Command::new("xdg-open").arg(&v)) {
                        self.status = e.to_string();
                    } else {
                        self.status = format!("Abriendo en navegador: {v}");
                    }
                    return;
                }
                if matches!(v.as_str(), "ox:home" | "home:") {
                    if self.options.home_quick && self.picker.is_none() {
                        self.location(places::HOME.into())
                    } else {
                        self.open_path(self.home.clone());
                    }
                    return;
                }
                if v == "network:" {
                    self.location("network:///".into());
                    return;
                }
                if v == "ox:settings" {
                    self.settings_tab();
                    return;
                }
                if computer::address(&v) {
                    self.computer();
                    return;
                }
                let p = if v == "~" {
                    self.home.clone()
                } else if let Some(rest) = v.strip_prefix("~/") {
                    self.home.join(rest)
                } else if v.contains("://") {
                    let Some(p) = gio::File::for_uri(&v).path() else {
                        self.location(v);
                        return;
                    };
                    p
                } else {
                    self.p().path.join(v)
                };
                self.open_path(p)
            }
            Edit::Indexed => {
                let (path, h) = (self.p().path.clone(), self.p().hidden);
                self.pm().archive = None;
                self.results(format!("Índice · {v}"), move || {
                    library::lookup(&path, &v, h)
                })
            }
            Edit::Search if self.p().places.is_some() => self.pm().filter_place(v),
            Edit::Search => {
                let p = self.pm();
                if v.is_empty() {
                    p.replace(p.path.clone(), &b)
                } else {
                    p.remember_position();
                    p.record(&places::Visit::Search(p.path.clone(), v.clone()));
                    p.query = v;
                    p.reset(&b)
                }
            }
            Edit::WebLink => {
                let url = v.trim();
                if url.is_empty() || (!url.starts_with("http://") && !url.starts_with("https://")) {
                    self.status = "Introduce una dirección http:// o https:// válida".into();
                    return;
                }
                let host = url
                    .split("://")
                    .nth(1)
                    .unwrap_or("enlace")
                    .split('/')
                    .next()
                    .unwrap_or("enlace")
                    .replace(|c: char| !c.is_alphanumeric() && c != '.' && c != '-', "_");
                let mut dest = self.p().path.join(format!("{host}.desktop"));
                let mut n = 2usize;
                while dest.exists() && n < 100 {
                    dest = self.p().path.join(format!("{host} ({n}).desktop"));
                    n += 1;
                }
                let body = format!(
                    "[Desktop Entry]\nType=Link\nName={host}\nURL={url}\nIcon=text-html\n"
                );
                match fs::write(&dest, body) {
                    Ok(()) => {
                        self.status = format!("Enlace creado: {}", label(&dest));
                        self.pm().load(&b);
                    }
                    Err(err) => self.status = err.to_string(),
                }
            }
            Edit::File | Edit::Folder => {
                self.start(Job::New(self.p().path.clone(), v, e == Edit::Folder), 0)
            }
            Edit::DropFiles => match self.extra.drop_action {
                DropAction::Copy => self.start(
                    Job::Transfer(
                        self.targets.clone(),
                        self.extra.drop_dir.clone(),
                        TransferMode::Copy,
                    ),
                    0,
                ),
                DropAction::Move => self.start(
                    Job::Transfer(
                        self.targets.clone(),
                        self.extra.drop_dir.clone(),
                        TransferMode::Move,
                    ),
                    0,
                ),
                DropAction::Ask => {
                    self.start(Job::Links(self.targets.clone(), self.extra.drop_dir.clone()), 0)
                }
            },
            Edit::Restore => self.start(Job::Restore(vec![self.restore.clone()]), 0),
            Edit::Compress => self.start(
                Job::Compress(
                    self.targets.clone(),
                    self.p().path.clone(),
                    v,
                    self.compression_level(),
                ),
                0,
            ),
            Edit::Extract => self.start(
                Job::Extract(self.targets[0].clone(), self.p().path.clone(), v),
                0,
            ),
            Edit::Rename if self.targets.len() > 1 => {
                self.start(Job::Batch(self.targets.clone(), v), 0)
            }
            Edit::Rename => self.start(Job::Rename(self.targets[0].clone(), v), 0),
            Edit::Delete | Edit::Trash => self.start(
                Job::Transfer(
                    self.targets.clone(),
                    self.p().path.clone(),
                    if e == Edit::Delete {
                        TransferMode::Delete
                    } else {
                        TransferMode::Trash
                    },
                ),
                0,
            ),
            Edit::Undo | Edit::Redo => {
                let (jdir, dir) = if e == Edit::Undo {
                    (JournalDirection::Undo, -1)
                } else {
                    (JournalDirection::Redo, 1)
                };
                if let Some(entry) = self.journal.take(jdir) {
                    let record = entry.record.clone();
                    self.pending_journal = Some((jdir, entry));
                    self.start(Job::Reverse(record), dir)
                }
            }
        }
    }
    pub fn open_path(&mut self, path: PathBuf) {
        if path == Path::new(computer::PC) {
            self.computer();
            return;
        }
        if self.picker.is_some() && !path.is_dir() {
            if matches!(
                self.picker.as_ref().unwrap().call.request.mode,
                ox_core::integration::ChooserMode::Open {
                    directory: false,
                    ..
                }
            ) && path.is_file()
            {
                self.finish_pick(vec![path]);
            } else if self.p().files().contains(&path) {
                self.decide_pick()
            } else {
                self.status = "Elige una ubicación válida para esta operación".into()
            }
            return;
        }
        if !self.options.external_archives
            && path.is_file()
            && ox_core::archive::is_supported_archive(&label(&path), None)
        {
            self.browse(uri(&path), String::new());
            return;
        }
        if path.is_dir() {
            let b = self.bus.clone();
            self.pm().go(path.canonicalize().unwrap_or(path), &b)
        } else if !path.exists() {
            self.status = format!("No se encuentra {}", path.display())
        } else if let Err(e) = spawn(Command::new("gio").arg("open").arg(path)) {
            self.status = e.to_string()
        }
    }
    fn toggle_favorites(&mut self, files: Vec<PathBuf>) {
        let mut fav: Vec<PathBuf> = workspace::read("favorites.json");
        for f in files {
            if fav.contains(&f) {
                fav.retain(|p| p != &f)
            } else if fav.len() < 500 {
                fav.push(f)
            } else {
                self.status = "El límite es de 500 favoritos".into();
                return;
            }
        }
        self.status = workspace::save("favorites.json", &fav)
            .map_or_else(|e| e.to_string(), |_| "Favoritos actualizados".into())
    }
    pub fn tab(&mut self, path: PathBuf) {
        self.active = if self.options.after {
            self.active + 1
        } else {
            self.tabs.len()
        };
        self.tabs.insert(self.active, Tab::new(path, &self.bus));
    }
    pub fn command(&mut self, u: &mut Ui, a: Cmd) {
        let bus = self.bus.clone();
        if self.picker.is_some() {
            if matches!(a, Close | CloseTab(_) | AbortPick) {
                self.end_pick(ox_core::integration::ChooserAnswer::Cancelled);
                return;
            }
            if !matches!(
                a,
                Pick | FilterPick
                    | ChoicePick
                    | Go(_)
                    | Back
                    | Next
                    | Up
                    | History
                    | Computer
                    | PreviousFolder
                    | Drive(..)
                    | Choose(..)
                    | DriveGroup(..)
                    | Location(_)
                    | Refresh
                    | Mode(_)
                    | Order(_)
                    | Hidden
                    | Row(..)
                    | Empty(_)
                    | Bar(_)
                    | All
                    | NoneSelected
                    | Inversion
                    | Begin(Edit::Path | Edit::Search | Edit::Folder)
                    | Confirm
                    | Cancel
                    | Title
                    | Max
                    | Min
                    | Open
                    | Tree
                    | Expand(_)
                    | CopyPath
            ) {
                return;
            }
        }
        self.menu = None;
        self.menu_index = None;
        if let Some(view) = &self.p().places {
            match a {
                Setting("home-fold") if places::is_home(&view.key) => {
                    let key = view.key.clone();
                    self.option_action(u, a);
                    self.location(key);
                    return;
                }
                Advanced("properties" | "reveal") | Fav
                    if places::is_home(&view.key) || view.key == "recent:///" =>
                {
                    let Some(file) = view
                        .items
                        .get(view.selected)
                        .and_then(|r| gio::File::for_uri(&r.uri).path())
                    else {
                        return;
                    };
                    if a == Fav {
                        let key = view.key.clone();
                        self.toggle_favorites(vec![file]);
                        if key == places::FAVORITES {
                            self.location(key)
                        }
                    } else if a == Advanced("reveal") {
                        if let Some(dir) = file.parent() {
                            self.pm().go(dir.to_owned(), &bus);
                            self.pm().reveal_names =
                                file.file_name().map(PathBuf::from).into_iter().collect();
                        }
                    } else {
                        self.panel("properties")
                    }
                    return;
                }
                Open | Pick => {
                    self.choose(view.selected);
                    return;
                }
                Up | Back | PreviousFolder => {
                    if !self.p().virtual_location() {
                        self.dismiss_place()
                    } else if a != Back && self.p().archive.is_some() {
                        self.archive_up()
                    } else {
                        self.travel(false)
                    }
                    return;
                }
                Refresh => {
                    if let Some((uri, prefix)) = self.p().archive.clone() {
                        self.browse(uri, prefix)
                    } else if view.key.contains("://") {
                        self.location(view.key.clone())
                    } else if view.key == "Búsquedas guardadas" {
                        self.saved_searches()
                    }
                    return;
                }
                CopyPath => {
                    if let Some(entry) = view.items.get(view.selected) {
                        let text = gio::File::for_uri(&entry.uri)
                            .path()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| entry.uri.clone());
                        u.action = Action::Copy(text)
                    }
                    return;
                }
                Begin(Edit::Path | Edit::Search) => (),
                Begin(_) | Paste | Terminal | Cut | Copy | Duplicate | Index | Pin | Browse
                | Fav | All | Inversion | Order(_) | Mode(_) | Group | SaveSearch | OpenSet => {
                    return;
                }
                Advanced(id)
                    if !matches!(
                        id,
                        "settings"
                            | "keyboard-shortcuts"
                            | "network"
                            | "connect-address"
                            | "add-network-location"
                            | "map-network-location"
                            | "about"
                            | "favorites"
                    ) =>
                {
                    return;
                }
                _ => (),
            }
        }
        if self.p().machine.is_some() && self.p().places.is_none() {
            match a {
                Begin(Edit::Path) | Begin(Edit::Search) => (),
                Begin(_) | Paste | Terminal | Cut | Duplicate | Index | Fav | Browse | Group
                | Order(_) | Mode(_) | Hidden | SaveSearch | OpenSet | Copy => return,
                Advanced(id)
                    if !matches!(
                        id,
                        "settings"
                            | "keyboard-shortcuts"
                            | "network"
                            | "connect-address"
                            | "add-network-location"
                            | "map-network-location"
                            | "about"
                            | "favorites"
                            | "properties"
                    ) =>
                {
                    return;
                }
                CopyPath => {
                    let p = self.p();
                    let pc = p.machine.as_ref().unwrap();
                    let text = p
                        .selected
                        .iter()
                        .filter_map(|i| pc.drives.get(*i))
                        .filter(|d| !d.uri.is_empty())
                        .map(|d| {
                            gio::File::for_uri(&d.uri)
                                .path()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| d.uri.clone())
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !text.is_empty() {
                        u.action = Action::Copy(text)
                    }
                    return;
                }
                Advanced("properties") => {
                    if self.p().selected.len() == 1
                        && self.p().machine.as_ref().is_some_and(|pc| {
                            self.p()
                                .selected
                                .first()
                                .and_then(|i| pc.drives.get(*i))
                                .is_some_and(|d| d.pin)
                        })
                    {
                        self.panel("properties");
                        return;
                    }
                    self.drive_info();
                    return;
                }
                Pick if self.p().selected.is_empty() => {
                    self.status = "Elige una unidad o una carpeta".into();
                    return;
                }
                Pick => {
                    self.open_drive(self.p().lead, false);
                    return;
                }
                _ => (),
            }
        }
        if self.job.is_none() {
            self.status.clear()
        }
        let path = self.p().path.clone();
        let remember = matches!(a, Mode(_) | Order(_) | Hidden | Group);
        let prefs = matches!(
            a,
            Contrast | Tree | ToggleBoxes | ToggleExt | ToggleVideo | Column(_) | Details
        );
        match a {
            Pick => self.decide_pick(),
            AbortPick => (),
            ChoicePick => self.pick_options(),
            FilterPick => {
                if let Some(p) = self.picker.as_mut() {
                    let n = p.call.request.filters.len();
                    if n > 0 {
                        p.filter = Some((p.filter.unwrap_or(0) + 1) % n);
                        self.pm().load(&bus)
                    }
                }
            }
            Contrast => self.extra.contrast = !self.extra.contrast,
            Fav => {
                let mut files = self.p().files();
                if files.is_empty() {
                    files.push(path)
                }
                self.toggle_favorites(files)
            }
            OpenSet => {
                for file in self.p().files() {
                    if file.is_dir() {
                        self.tab(file)
                    } else if let Err(e) = spawn(Command::new("gio").arg("open").arg(file)) {
                        self.status = e.to_string()
                    }
                }
            }
            Computer => self.computer(),
            Drive(k, i) => {
                if k < self.tabs[self.active].panes.len() {
                    self.tabs[self.active].focus = k;
                    self.drive_selection(i, u.ctrl(), u.shift())
                }
            }
            ReleaseDrive(eject) => self.confirm_release(eject),
            DriveTab => self.open_drive(self.p().lead, true),
            DriveGroup(k, g) => {
                if k >= self.tabs[self.active].panes.len() {
                    return;
                }
                self.tabs[self.active].focus = k;
                let p = self.pm();
                if let Some(pc) = &mut p.machine {
                    pc.closed[g] = !pc.closed[g];
                    p.selected.retain(|i| pc.drives[*i].group() != g);
                    let _ = workspace::save("drives.json", &pc.closed);
                }
            }
            Collapse(closed) => {
                let p = self.pm();
                if let Some(pc) = &mut p.machine {
                    pc.closed = [closed; 3];
                    p.selected.clear();
                    let _ = workspace::save("drives.json", &pc.closed);
                }
            }
            Inversion | All if self.p().machine.is_some() => {
                let p = self.pm();
                p.selected = p
                    .machine
                    .as_ref()
                    .unwrap()
                    .visible
                    .iter()
                    .copied()
                    .filter(|i| a == All || !p.selected.contains(i))
                    .collect();
                if let Some(&i) = p.selected.first() {
                    p.lead = i;
                }
            }
            Open if self.p().machine.is_some() => {
                if let Some(&i) = self.p().selected.first() {
                    self.open_drive(i, false)
                }
            }
            History => self.history_list(),
            Column(mask) => self.extra.columns ^= mask,
            Tree => self.toggle_tree(),
            Expand(p) => self.expand(p),
            CopyTab => self.reopen(true),
            Reopen => self.reopen(false),
            OtherTabs | RightTabs => {
                for i in (0..self.tabs.len()).rev() {
                    if i > self.active || (a == OtherTabs && i != self.active) {
                        self.command(u, CloseTab(i))
                    }
                }
            }
            TabLeft | TabRight => {
                let other = if a == TabLeft {
                    self.active.saturating_sub(1)
                } else {
                    (self.active + 1).min(self.tabs.len() - 1)
                };
                self.tabs.swap(other, self.active);
                self.active = other
            }
            SaveSession => {
                self.status = self
                    .save_session()
                    .map_or_else(|e| e.to_string(), |_| "Sesión guardada".into())
            }
            RestoreSession => {
                if self.restore_session().is_none() {
                    self.status = "No hay sesión guardada".into()
                }
            }
            SessionAuto => {
                match ox_core::browser::profile::Marker::Restore.set(&config(), !self.extra.session)
                {
                    Ok(()) => self.extra.session = !self.extra.session,
                    Err(e) => self.status = e.to_string(),
                }
            }
            NoneSelected => self.pm().selected.clear(),
            Inversion => {
                let p = self.pm();
                p.selected = (0..p.rows.len())
                    .filter(|i| !p.selected.contains(i))
                    .collect()
            }
            SaveSearch => self.save_search(),
            SavedSearches => self.saved_searches(),
            ToggleBoxes => self.extra.boxes = !self.extra.boxes,
            ToggleExt => self.extra.hide_ext = !self.extra.hide_ext,
            ToggleVideo => {
                self.extra.video = !self.extra.video;
                self.details = true
            }
            Group => {
                self.pm().grouped = !self.p().grouped;
                if self.p().grouped {
                    self.pm().view = View::Details;
                    self.pm().sort = Sort::Type;
                    self.pm().rev = false;
                    self.pm().load(&bus)
                }
            }
            Advanced(action) => self.panel(action),
            Index => self.rebuild_index(),
            Browse => {
                if let Some(f) = self.p().files().first() {
                    self.browse(uri(f), String::new())
                }
            }
            TrashAction(all, delete) => self.confirm_trash(all, delete),
            PreviousFolder => self.archive_up(),
            Location(key) => self.location(key),
            Choose(k, i) => {
                if let Some(p) = self.tabs[self.active].panes.get_mut(k)
                    && let Some(v) = &mut p.places
                    && i < v.items.len()
                {
                    v.selected = i;
                    self.tabs[self.active].focus = k;
                }
            }
            Title => u.action = Action::Move,
            Min => u.action = Action::Min,
            Max => u.action = Action::Max,
            Close if self.options.confirm_close && self.tabs.len() > 1 && self.job.is_none() => {
                self.panel("close-tabs")
            }
            Close | QuitConfirmed => {
                if self.job.is_none() {
                    if self.extra.session {
                        if let Err(e) = self.save_session() {
                            eprintln!("{e}")
                        }
                    }
                    u.quit = true
                } else {
                    self.status = "Operación en curso. Cancélala antes de cerrar.".into()
                }
            }
            Switch(i) => {
                if i < self.tabs.len() {
                    self.active = i;
                    if self.settings_open() {
                        return;
                    }
                    let p = self.pm();
                    if p.machine.is_none()
                        && p.places.is_none()
                        && !p.loading
                        && fs::metadata(&p.path).and_then(|s| s.modified()).ok() != p.stamp
                    {
                        p.load(&bus)
                    }
                }
            }
            CloseTab(i) => {
                if i == self.active && self.settings_open() {
                    self.return_files();
                    return;
                }
                if self.tabs.len() == 1 {
                    self.command(u, Close)
                } else if i < self.tabs.len() {
                    if !self.tabs[i].settings {
                        self.remember_tab(i)
                    }
                    self.tabs.remove(i);
                    if self.active >= i {
                        self.active = self.active.saturating_sub(1)
                    }
                }
            }
            Plus => {
                self.tab(self.home.clone());
                if self.options.home_quick {
                    self.location(places::HOME.into())
                }
            }
            Associate(mime) => self.associations(mime),
            Category(i) => {
                self.settings.category = i.min(7);
                self.settings.focus = None;
                self.settings.query.clear();
                self.settings.searching = false;
                self.settings.scroll = 0
            }
            Files => self.return_files(),
            SettingsSearch => {
                self.settings.searching = true;
                self.settings.focus = None;
            }
            OptionRow(i) => {
                if let Some(row) = self.options_list().get(i) {
                    self.settings.focus = Some(i);
                    self.settings.searching = false;
                    self.option_action(u, row.action.clone())
                }
            }
            Setting(key) => self.option_action(u, Setting(key)),
            SetTheme(light) => self.option_action(u, SetTheme(light)),
            SetFolderColor(idx) => self.option_action(u, SetFolderColor(idx)),
            SetIconTheme(idx) => self.option_action(u, SetIconTheme(idx)),
            SetFolderPreview(mode) => self.option_action(u, SetFolderPreview(mode)),
            SetStartupPc(val) => self.option_action(u, SetStartupPc(val)),
            SetLayout(which, val) => self.option_action(u, SetLayout(which, val)),
            CompressFormat(fmt) => {
                self.extra.compress_submenu = false;
                if let Some(context_menu::ContextTarget::SidebarFolder { path: sp, .. }) =
                    self.extra.ctx_target.clone()
                {
                    let dst = sp.parent().map_or_else(|| sp.clone(), Path::to_path_buf);
                    self.compress_with_format(fmt, vec![sp], dst);
                } else {
                    let files = self.p().files();
                    let dst = self.p().path.clone();
                    self.compress_with_format(fmt, files, dst);
                }
            }
            CtxAction(action_id, payload) => {
                match action_id {
                    "copy-other-pane" => self.command(u, OtherPane(false)),
                    "move-other-pane" => self.command(u, OtherPane(true)),
                    "cut" => self.command(u, Cut),
                    "copy" => self.command(u, Copy),
                    "rename" => self.begin(Edit::Rename),
                    "trash" => {
                        if u.shift() {
                            self.begin(Edit::Delete);
                        } else {
                            self.begin(Edit::Trash);
                        }
                    }
                    "compare-files" => {
                        let files = self.p().files();
                        if files.len() == 2 {
                            let out = Command::new("diff")
                                .arg("-u")
                                .arg(&files[0])
                                .arg(&files[1])
                                .output();
                            let body = match out {
                                Ok(o) => {
                                    let txt = String::from_utf8_lossy(&o.stdout);
                                    if txt.trim().is_empty() {
                                        "Los dos archivos son idénticos.".to_string()
                                    } else {
                                        txt.lines().take(24).collect::<Vec<_>>().join(" | ")
                                    }
                                }
                                Err(e) => format!("No se pudo ejecutar diff: {e}"),
                            };
                            self.show_page(panels::Page::notice("Comparar archivos", &body));
                        } else {
                            self.status = "Selecciona exactamente 2 archivos para comparar.".into();
                        }
                    }
                    "set-wallpaper" => {
                        if let Some(f) = self.p().files().first().cloned() {
                            let uri = ox_core::browser::uri(&f);
                            let _ = Command::new("gsettings")
                                .args(["set", "org.gnome.desktop.background", "picture-uri", &uri])
                                .status();
                            let _ = Command::new("gsettings")
                                .args([
                                    "set",
                                    "org.gnome.desktop.background",
                                    "picture-uri-dark",
                                    &uri,
                                ])
                                .status();
                            self.status = format!("Fondo de pantalla actualizado: {}", label(&f));
                        }
                    }
                    "send-email" => {
                        let files = self.p().files();
                        if !files.is_empty() {
                            let mut cmd = Command::new("xdg-email");
                            for f in &files {
                                cmd.arg("--attach").arg(f);
                            }
                            if let Err(e) = spawn(&mut cmd) {
                                self.status = e.to_string();
                            }
                        }
                    }
                    "open" => self.command(u, Open),
                    "extract-all" => self.begin(Edit::Extract),
                    "extract-here" => {
                        if let Some(f) = self.p().files().first().cloned() {
                            let dst = self.p().path.clone();
                            let name = ox_core::archive::suggested_folder_name(&label(&f))
                                .unwrap_or_else(|_| "Extraído".into());
                            self.start(Job::Extract(f, dst, name), 0);
                        }
                    }
                    "open-with" => self.panel("open-with"),
                    "open-new-tab" => {
                        if let Some(f) = self.p().files().first().cloned() {
                            self.tab(f);
                        }
                    }
                    "open-new-window" => {
                        let target = self
                            .p()
                            .files()
                            .first()
                            .cloned()
                            .unwrap_or_else(|| self.p().path.clone());
                        if let Err(e) =
                            env::current_exe().and_then(|exe| spawn(Command::new(exe).arg(target)))
                        {
                            self.status = e.to_string();
                        }
                    }
                    "pin" | "unpin" => {
                        let target = self
                            .p()
                            .files()
                            .first()
                            .cloned()
                            .unwrap_or_else(|| self.p().path.clone());
                        if target.to_str().is_some_and(|s| !s.contains('\n')) {
                            match ox_core::browser::profile::toggle_pin(&config(), target) {
                                Ok(pins) => self.pins = pins,
                                Err(e) => self.status = e.to_string(),
                            }
                        }
                    }
                    "toggle-fav" => self.command(u, Fav),
                    "compress-submenu" => self.command(u, CompressFormat("zip")),
                    "copy-path" => self.command(u, CopyPath),
                    "properties" => self.panel("properties"),
                    "open-quick-app" => {
                        let target = self
                            .p()
                            .files()
                            .first()
                            .cloned()
                            .unwrap_or_else(|| self.p().path.clone());
                        if let Err(e) =
                            ox_core::browser::custom_icon::launch_quick_app(&payload, &target)
                        {
                            self.status = e;
                        }
                    }
                    "open-terminal" => {
                        let target = self
                            .p()
                            .files()
                            .first()
                            .map(|f| {
                                if f.is_dir() {
                                    f.clone()
                                } else {
                                    f.parent().map_or_else(|| self.p().path.clone(), Path::to_path_buf)
                                }
                            })
                            .unwrap_or_else(|| self.p().path.clone());
                        let bus = self.bus.clone();
                        thread::spawn(move || {
                            let result = glib::MainContext::new().block_on(
                                ox_core::browser::terminal::open_terminal(
                                    uri(&target),
                                    &glib::user_config_dir().join("winspace"),
                                    ox_core::integration::Sandbox::detect(),
                                ),
                            );
                            bus.send(Msg::TerminalResult(
                                result.unwrap_or_else(|e| e.to_string()),
                            ));
                        });
                    }
                    "open-admin" => self.command(u, OpenAdmin),
                    "more-options" => self.menu = Some((8, u.cursor.0, u.cursor.1)),
                    "view-menu" => self.menu = Some((3, u.cursor.0, u.cursor.1)),
                    "sort-menu" => self.menu = Some((2, u.cursor.0, u.cursor.1)),
                    "group-menu" => self.command(u, Group),
                    "refresh" => self.command(u, Refresh),
                    "paste" => self.command(u, Paste),
                    "undo" => self.begin(Edit::Undo),
                    "new-menu" => self.menu = Some((1, u.cursor.0, u.cursor.1)),
                    "sidebar-open" => self.open_path(PathBuf::from(payload)),
                    "sidebar-open-tab" => self.tab(PathBuf::from(payload)),
                    "sidebar-open-window" => {
                        if let Err(e) = env::current_exe()
                            .and_then(|exe| spawn(Command::new(exe).arg(&payload)))
                        {
                            self.status = e.to_string();
                        }
                    }
                    "sidebar-pin" | "sidebar-unpin" => {
                        let p = PathBuf::from(&payload);
                        if !payload.contains('\n') {
                            match ox_core::browser::profile::toggle_pin(&config(), p) {
                                Ok(pins) => self.pins = pins,
                                Err(e) => self.status = e.to_string(),
                            }
                        }
                    }
                    "sidebar-compress" => {
                        let sp = PathBuf::from(&payload);
                        let dst = sp.parent().map_or_else(|| sp.clone(), Path::to_path_buf);
                        self.compress_with_format("zip", vec![sp], dst);
                    }
                    "sidebar-copy-path" => u.action = Action::Copy(payload),
                    "sidebar-new" => {
                        self.open_path(PathBuf::from(payload));
                        self.begin(Edit::Folder);
                    }
                    "sidebar-properties" => {
                        self.panel_for_path("properties", PathBuf::from(payload));
                    }
                    "sidebar-quick-app" => {
                        if let Some((app_id, dir_str)) = payload.split_once('|') {
                            if let Err(e) = ox_core::browser::custom_icon::launch_quick_app(
                                app_id,
                                Path::new(dir_str),
                            ) {
                                self.status = e;
                            }
                        }
                    }
                    "sidebar-terminal" => {
                        let target = PathBuf::from(payload);
                        let bus = self.bus.clone();
                        thread::spawn(move || {
                            let result = glib::MainContext::new().block_on(
                                ox_core::browser::terminal::open_terminal(
                                    uri(&target),
                                    &glib::user_config_dir().join("winspace"),
                                    ox_core::integration::Sandbox::detect(),
                                ),
                            );
                            bus.send(Msg::TerminalResult(
                                result.unwrap_or_else(|e| e.to_string()),
                            ));
                        });
                    }
                    "sidebar-more-options" => {
                        self.panel_for_path("context-menu", PathBuf::from(payload));
                    }
                    "sidebar-format" => {
                        self.status = "Formatear unidad requiere utilidad de discos del sistema".into();
                    }
                    "sidebar-eject" => {
                        self.command(u, ReleaseDrive(true));
                    }
                    _ => (),
                }
            }
            OpenAdmin => {
                let target = self
                    .p()
                    .files()
                    .into_iter()
                    .find(|p| p.is_dir())
                    .unwrap_or_else(|| self.p().path.clone());
                self.location(format!("admin://{}", target.display()));
            }
            FromTemplate(tpl) => {
                if self.p().places.is_none() && self.p().machine.is_none() {
                    let base = label(&tpl);
                    let mut dest = self.p().path.join(&base);
                    if dest.exists() {
                        let stem = tpl
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("plantilla");
                        let ext = tpl
                            .extension()
                            .and_then(|s| s.to_str())
                            .map(|e| format!(".{e}"))
                            .unwrap_or_default();
                        for n in 2..100 {
                            let cand = self.p().path.join(format!("{stem} ({n}){ext}"));
                            if !cand.exists() {
                                dest = cand;
                                break;
                            }
                        }
                    }
                    match fs::copy(&tpl, &dest) {
                        Ok(_) => {
                            self.status = format!("Creado desde plantilla: {}", label(&dest));
                            let bus = self.bus.clone();
                            self.pm().load(&bus);
                        }
                        Err(err) => self.status = err.to_string(),
                    }
                }
            }
            OtherPane(is_move) => {
                let t = &self.tabs[self.active];
                if t.panes.len() == 2 {
                    let other_idx = 1 - t.focus;
                    let dst = t.panes[other_idx].path.clone();
                    let files = self.p().files();
                    if !files.is_empty() && t.panes[other_idx].places.is_none() && t.panes[other_idx].machine.is_none() {
                        self.start(
                            Job::Transfer(
                                files,
                                dst,
                                if is_move {
                                    TransferMode::Move
                                } else {
                                    TransferMode::Copy
                                },
                            ),
                            0,
                        );
                    }
                }
            }
            NewWindow => {
                if let Err(e) =
                    env::current_exe().and_then(|exe| spawn(Command::new(exe).arg(path)))
                {
                    self.status = e.to_string()
                }
            }
            Back if !self.p().query.is_empty() => self.pm().replace(path, &bus),
            Back | Next => self.travel(a == Next),
            Up => {
                if path == Path::new("/") {
                    self.computer()
                } else if self.p().machine.is_none()
                    && let Some(dir) = path.parent()
                {
                    self.pm().go(dir.to_owned(), &bus);
                    if let Some(name) = path.file_name() {
                        self.pm().reveal_names = vec![name.into()]
                    }
                }
            }
            Go(dst) => self.open_path(dst),
            Refresh => {
                self.extra.text = None;
                self.thumbs.clear();
                self.pm().load(&bus)
            }
            Begin(kind) => self.begin(kind),
            Confirm => self.accept(),
            Cancel if self.authenticating() => self.cancel_mount(),
            Cancel => {
                if self.edit.take().is_none() {
                    self.dismiss_worker_question();
                    if let Some(ctx) = &self.job {
                        ctx.cancel.cancel();
                        ctx.cancel.resume()
                    }
                }
            }
            Pause => {
                if let Some(ctx) = &self.job {
                    if ctx.cancel.is_paused() {
                        ctx.cancel.resume()
                    } else {
                        ctx.cancel.pause()
                    }
                }
            }
            Open => {
                if self.picker.is_some() && self.p().selected.len() > 1 {
                    self.decide_pick();
                    return;
                }
                if self.p().selected.len() > 1 {
                    self.panel("open-all");
                    return;
                }
                if let Some(file) = self.p().files().first() {
                    if self.options.separate && self.picker.is_none() && file.is_dir() {
                        if let Err(e) =
                            env::current_exe().and_then(|exe| spawn(Command::new(exe).arg(file)))
                        {
                            self.status = e.to_string()
                        }
                    } else {
                        self.open_path(file.clone())
                    }
                }
            }
            All => self.pm().selected = (0..self.p().rows.len()).collect(),
            CopyPath => {
                if self.p().selected.is_empty() {
                    u.action = Action::Copy(path.display().to_string());
                    return;
                }
                u.action = Action::Copy(
                    self.p()
                        .files()
                        .iter()
                        .map(|f| f.display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            }
            Copy | Cut => {
                let files = self.p().files();
                if files.is_empty() {
                    return;
                }
                let offers = match ox_core::browser::exchange::offer(&files, a == Cut) {
                    Ok(payloads) => payloads,
                    Err(e) => {
                        self.status = e;
                        return;
                    }
                };
                self.cut = if a == Cut {
                    offers
                        .iter()
                        .find(|p| p.0 == ox_core::clipboard::GNOME)
                        .map(|p| p.1.clone())
                        .unwrap_or_default()
                } else {
                    vec![]
                };
                u.action = Action::Publish(offers);
                self.status = format!("{} elementos en el portapapeles", files.len())
            }
            Paste => {
                if !self.p().query.is_empty() || !self.p().error.is_empty() {
                    self.status = "Abre la carpeta de destino para pegar".into();
                    return;
                }
                self.paste_target = Some(path);
                u.action = Action::Paste
            }
            Duplicate => {
                let f = self.p().files();
                if !f.is_empty() {
                    self.start(Job::Duplicate(f), 0)
                }
            }
            Details => self.details = !self.details,
            Mode(v) => {
                self.pm().view = v;
                self.pm().scroll = 0
            }
            Order(s) => {
                let p = self.pm();
                p.rev = p.sort == s && !p.rev;
                p.sort = s;
                if s != Sort::Type {
                    p.grouped = false
                }
                p.scroll = 0;
                p.load(&bus)
            }
            Hidden => {
                let p = self.pm();
                p.hidden = !p.hidden;
                p.load(&bus)
            }
            Theme => match ox_core::browser::profile::Marker::Light.set(&config(), !self.light) {
                Ok(()) => self.light = !self.light,
                Err(e) => self.status = e.to_string(),
            },
            Pin => {
                let path = if self.p().machine.is_some() {
                    let files = self.p().files();
                    if files.len() != 1 || !self.pins.contains(&files[0]) {
                        return;
                    }
                    files[0].clone()
                } else {
                    path
                };
                if path.to_str().is_none_or(|s| s.contains('\n')) {
                    return;
                }
                match ox_core::browser::profile::toggle_pin(&config(), path) {
                    Err(e) => self.status = e.to_string(),
                    Ok(pins) => {
                        self.pins = pins;
                        for p in self
                            .tabs
                            .iter_mut()
                            .flat_map(|t| &mut t.panes)
                            .filter(|p| p.machine.is_some() && p.places.is_none())
                        {
                            p.load(&bus)
                        }
                    }
                }
            }
            Split => {
                let t = &mut self.tabs[self.active];
                if t.panes.len() == 1 {
                    let mut p = Pane::new(path);
                    p.apply_view();
                    p.load(&bus);
                    t.panes.push(p);
                    t.focus = 1
                } else {
                    t.panes.remove(1 - t.focus);
                    t.focus = 0
                }
            }
            Terminal => {
                thread::spawn(move || {
                    let result = glib::MainContext::new().block_on(
                        ox_core::browser::terminal::open_terminal(
                            uri(&path),
                            &glib::user_config_dir().join("winspace"),
                            ox_core::integration::Sandbox::detect(),
                        ),
                    );
                    bus.send(Msg::TerminalResult(
                        result.unwrap_or_else(|e| e.to_string()),
                    ));
                });
            }
            Item(_) => (),
            Menu(6) => {
                let (item_path, is_dir, is_archive) = self
                    .p()
                    .selected
                    .first()
                    .and_then(|&i| self.p().rows.get(i))
                    .map(|e| {
                        (
                            self.p().path.join(&e.name),
                            e.dir,
                            e.kind == FileKind::Archive,
                        )
                    })
                    .unwrap_or_else(|| (self.p().path.clone(), true, false));
                let favs: Vec<PathBuf> = workspace::read("favorites.json");
                let target = context_menu::ContextTarget::Item {
                    is_dir,
                    is_archive,
                    is_fav: favs.contains(&item_path),
                    is_pinned: self.pins.contains(&item_path),
                };
                self.open_context_menu(target, Some(&item_path), 6, u.cursor.0, u.cursor.1);
            }
            Menu(7) => {
                let cur_path = self.p().path.clone();
                self.open_context_menu(
                    context_menu::ContextTarget::Empty,
                    Some(&cur_path),
                    7,
                    u.cursor.0,
                    u.cursor.1,
                );
            }
            Menu(kind) => self.menu = Some((kind, u.cursor.0, u.cursor.1)),
            Bar(k) => {
                self.scroll_drag = Some(k);
                self.move_bar(k, u)
            }
            Empty(k) => {
                if k < self.tabs[self.active].panes.len() {
                    self.tabs[self.active].focus = k;
                    self.pm().selected.clear()
                }
            }
            Row(k, i) => {
                if k >= self.tabs[self.active].panes.len() {
                    return;
                }
                self.tabs[self.active].focus = k;
                let p = self.pm();
                if i >= p.rows.len() {
                    return;
                }
                if !p.selected.contains(&i) || u.ctrl() || u.shift() {
                    p.select(i, u.ctrl(), u.shift())
                }
                if self.picker.is_none() && self.job.is_none() {
                    self.drag = Some((k, i, u.cursor.0, u.cursor.1))
                }
            }
        }
        if remember || prefs {
            self.write_view(remember)
        }
    }
    fn move_bar(&mut self, k: usize, u: &Ui) {
        if let Some(p) = self.tabs[self.active].panes.get_mut(k) {
            let total = p.rows.len().div_ceil(p.stride);
            let y = (u.cursor.1 - 172).max(0) as usize;
            p.scroll = (total * y / (u.height - 202).max(1) as usize)
                .saturating_sub(p.page / 2)
                .min(total.saturating_sub(p.page))
        }
    }
    pub fn handle(&mut self, u: &mut Ui, e: Input) {
        if let Input::Composition(commit, preview) = e {
            self.preedit.clear();
            if self.text_cursor(u).is_some() {
                if !commit.is_empty() {
                    self.paste_text(String::new(), commit)
                }
                self.preedit = preview
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(4096)
                    .collect();
            }
            u.dirty();
            return;
        }
        if (self.settings_open() || self.p().machine.is_some() || self.p().places.is_some())
            && matches!(
                e,
                Input::DropFiles(..) | Input::Paste(..) | Input::PasteBytes(..)
            )
            && self.edit.is_none()
        {
            return;
        }
        if self.picker.is_some() && matches!(e, Input::DropFiles(..)) {
            return;
        }
        if self.panels.page.is_some() {
            self.panel_input(u, e);
            u.dirty();
            return;
        }
        if let Input::Motion = e {
            if let Some((id, track, min, max)) = self.extra.slider_drag {
                let val = settings_views::slider_value_from_x(track, u.cursor.0, min, max);
                self.apply_slider_live(id, val);
                u.dirty();
                return;
            }
            if self.extra.text_drag.is_some() {
                let pos = self.text_byte_at_x(u.cursor.0);
                self.text_sel.caret = pos;
                u.dirty();
                return;
            }
            if let Some((_, sx, sy)) = self.extra.pin_drag {
                if (u.cursor.0 - sx).abs() + (u.cursor.1 - sy).abs() > 6 {
                    let slot = self
                        .extra
                        .pin_rects
                        .iter()
                        .filter(|(_, r)| u.cursor.1 > r.1 + r.3 / 2)
                        .count();
                    self.extra.pin_drop_idx = Some(slot);
                    u.dirty();
                    return;
                }
            }
            if let Some((_, _, x, y)) = self.drag {
                let (a, b) = u.cursor;
                if (x - a).abs() + (y - b).abs() > 10
                    && (u.alt() || a < 8 || b < 8 || a >= u.width - 8 || b >= u.height - 8)
                {
                    self.drag = None;
                    let f = self.p().files();
                    if !f.is_empty() {
                        match ox_core::browser::exchange::offer(&f, false) {
                            Ok(offers) => u.action = Action::Drag(offers),
                            Err(e) => self.status = e,
                        }
                    }
                    return;
                }
            }
            if let Some(i) = self.extra.tab_drag {
                if let Some(Switch(j)) = self.hit_at(u)
                    && i != j
                    && i < self.tabs.len()
                    && j < self.tabs.len()
                {
                    let t = self.tabs.remove(i);
                    self.tabs.insert(j, t);
                    self.active = j;
                    self.extra.tab_drag = Some(j);
                    u.dirty();
                    return;
                }
            }
            if let Some(which) = self.extra.resize_drag {
                if which == 0 {
                    self.extra.side_width = u.cursor.0.clamp(160, 380);
                } else {
                    self.extra.details_width = (u.width - u.cursor.0).clamp(200, 420);
                }
                u.dirty();
                return;
            }
            if self.extra.band.is_some() {
                self.selection_band(u);
                u.dirty();
                return;
            }
        }
        let modal = matches!(
            self.edit,
            Some(
                Edit::Overwrite
                    | Edit::DropFiles
                    | Edit::Restore
                    | Edit::Form(_)
                    | Edit::Indexed
                    | Edit::File
                    | Edit::WebLink
                    | Edit::Folder
                    | Edit::Compress
                    | Edit::Extract
                    | Edit::Rename
                    | Edit::Delete
                    | Edit::Trash
                    | Edit::Undo
                    | Edit::Redo
            )
        );
        match e {
            Input::Key(k, text) => self.key(u, k, text),
            Input::DropFiles(mime, s, x, y, action) => {
                if self.edit.is_some() || self.job.is_some() || self.menu.is_some() {
                    return;
                }
                let t = &self.tabs[self.active];
                let dir = match self
                    .hits
                    .iter()
                    .rev()
                    .find(|(r, _)| r.has(x, y))
                    .map(|(_, c)| c)
                {
                    Some(Row(k, i)) => t.panes.get(*k).map(|p| {
                        p.rows
                            .get(*i)
                            .filter(|e| e.dir)
                            .map_or_else(|| p.path.clone(), |e| p.path.join(&e.name))
                    }),
                    Some(Empty(k)) => t
                        .panes
                        .get(*k)
                        .filter(|p| p.machine.is_none() && p.places.is_none())
                        .map(|p| p.path.clone()),
                    Some(Go(p)) => Some(p.clone()),
                    _ => None,
                };
                if let Some(dir) = dir {
                    self.targets = ox_core::browser::exchange::receive(&mime, s.as_bytes(), &[])
                        .map(|p| p.0)
                        .unwrap_or_default();
                    if let Some(first) = self.targets.first() {
                        self.value = format!(
                            "{} · {} → {}",
                            self.targets.len(),
                            label(first),
                            dir.display()
                        );
                        self.extra.drop_dir = dir;
                        self.extra.drop_action = action;
                        self.edit = Some(Edit::DropFiles);
                        self.text_sel = ox_core::browser::text_edit::TextSelection::collapsed(0);
                    }
                }
            }
            Input::Paste(..) | Input::PasteBytes(..)
                if self.picker.is_some() && self.edit.is_none() => {}
            Input::Paste(mime, s) => self.paste_text(mime, s),
            Input::PasteBytes(mime, bytes) => {
                if self.edit.is_none() && self.job.is_none() {
                    if let Some(target) = self.paste_target.take() {
                        self.start(Job::PasteImage(target, mime, bytes), 0);
                    }
                }
            }
            Input::Motion => {
                if let Some(k) = self.scroll_drag {
                    self.move_bar(k, u)
                } else {
                    let over = self.hit_at(u);
                    if over == self.hovering {
                        return;
                    }
                    self.hovering = over
                }
            }
            Input::Focus(false) => {
                self.drag = None;
                self.extra.band = None;
                self.extra.tab_drag = None;
                self.extra.slider_drag = None;
                self.extra.text_drag = None;
                self.extra.pin_drag = None;
                self.extra.pin_drop_idx = None;
                self.scroll_drag = None;
                self.menu = None
            }
            Input::Wheel(n) if !modal && self.settings_open() => {
                if self.settings.category == 1 && self.settings.query.is_empty() {
                    let max_s = (1320 - (u.height - 140)).max(0);
                    self.settings.appearance_scroll =
                        (self.settings.appearance_scroll + n * 48).clamp(0, max_s);
                } else {
                    let count = self.options_list().len();
                    self.settings.scroll = self
                        .settings
                        .scroll
                        .saturating_add_signed(n as isize * 2)
                        .min(count.saturating_sub(Self::settings_rows(u.height)));
                }
            }
            Input::Wheel(n) if !modal => {
                if u.ctrl() {
                    self.zoom = (self.zoom - n).clamp(-1, 14);
                    self.write_view(false)
                } else if u.cursor.0 < self.sidebar_width(u.width) && u.cursor.1 > 138 {
                    if self.extra.tree {
                        self.extra.tree_scroll = self
                            .extra
                            .tree_scroll
                            .saturating_add_signed(n as isize * 3)
                            .min(self.extra.tree_items.saturating_sub(1));
                        u.dirty();
                        return;
                    }
                    let tree_extra: i32 = self
                        .extra
                        .nodes
                        .values()
                        .map(|v| v.len() as i32)
                        .sum::<i32>()
                        .min(60)
                        * 29;
                    self.side_scroll = (self.side_scroll + 36 * n).clamp(
                        0,
                        (694 + self.pins.len() as i32 * 32 + tree_extra - u.height).max(0),
                    )
                } else {
                    if let Some(
                        Row(k, _)
                        | Empty(k)
                        | Bar(k)
                        | Drive(k, _)
                        | DriveGroup(k, _)
                        | Choose(k, _),
                    ) = self.hit_at(u)
                    {
                        if k < self.tabs[self.active].panes.len() {
                            self.tabs[self.active].focus = k
                        }
                    }
                    let p = self.pm();
                    if let Some(view) = &mut p.places {
                        if places::is_home(&view.key) {
                            view.scroll = view.scroll.saturating_add_signed(n as isize * 3);
                            return;
                        }
                        if view.key == "network:///" {
                            view.scroll = view
                                .scroll
                                .saturating_add_signed(n as isize * p.stride as isize);
                            return;
                        }
                        view.scroll = view.scroll.saturating_add_signed(n as isize * 3).min(
                            view.items
                                .len()
                                .saturating_sub(((u.height - 208) / 34).max(1) as usize),
                        );
                    } else {
                        p.scroll = p.scroll.saturating_add_signed(n as isize * 3)
                    }
                }
            }
            Input::Button(272, false) => {
                if let Some((id, _, _, _)) = self.extra.slider_drag.take() {
                    self.commit_slider(id);
                }
                self.extra.text_drag = None;
                if let Some((from, sx, sy)) = self.extra.pin_drag.take() {
                    let drop_slot = self.extra.pin_drop_idx.take();
                    if let Some(slot) = drop_slot
                        && (u.cursor.0 - sx).abs() + (u.cursor.1 - sy).abs() > 6
                    {
                        let to = if slot > from {
                            slot.saturating_sub(1)
                        } else {
                            slot
                        };
                        match ox_core::browser::pin_order::reorder_pins(&config(), from, to) {
                            Ok(pins) => self.pins = pins,
                            Err(e) => self.status = e.to_string(),
                        }
                    } else if let Some(p) = self.pins.get(from).cloned() {
                        self.open_path(p);
                    }
                    u.dirty();
                    return;
                }
                self.scroll_drag = None;
                self.extra.band = None;
                if let Some(0) = self.extra.resize_drag.take()
                    && self.extra.side_width > 0
                {
                    let before = self.options.clone();
                    self.options.side_width = self.extra.side_width;
                    if let Ok(new) = self.options.commit(&before, &config()) {
                        self.options = new;
                    }
                }
                if let Some(i) = self.extra.tab_drag.take() {
                    if let Some(Switch(j)) = self.hit_at(u) {
                        if i != j && i < self.tabs.len() && j < self.tabs.len() {
                            let t = self.tabs.remove(i);
                            self.tabs.insert(j, t);
                            self.active = j
                        }
                    }
                }
                if let Some((k, i, x, y)) = self.drag.take() {
                    let dest = self.hit_at(u);
                    if (x - u.cursor.0).abs() + (y - u.cursor.1).abs() > 9 {
                        let t = &self.tabs[self.active];
                        let dir = match dest {
                            Some(Row(k, j)) => t.panes.get(k).and_then(|p| {
                                p.rows
                                    .get(j)
                                    .filter(|e| e.dir)
                                    .map(|e| p.path.join(&e.name))
                            }),
                            Some(Empty(j)) if j != k => t
                                .panes
                                .get(j)
                                .filter(|p| p.machine.is_none() && p.places.is_none())
                                .map(|p| p.path.clone()),
                            Some(Go(ref p)) => Some(p.clone()),
                            _ => None,
                        };
                        if let Some(Location(ref loc)) = dest
                            && loc == "trash:///"
                        {
                            let f = self.p().files();
                            if !f.is_empty() {
                                self.start(
                                    Job::Transfer(f, self.p().path.clone(), TransferMode::Trash),
                                    0,
                                );
                            }
                        } else if let Some(dst) = dir {
                            let f = self.p().files();
                            if !f.is_empty() {
                                if u.alt() || (u.shift() && u.ctrl()) {
                                    self.start(Job::Links(f, dst), 0)
                                } else if u.shift() {
                                    self.start(Job::Transfer(f, dst, TransferMode::Move), 0)
                                } else {
                                    self.start(Job::Transfer(f, dst, TransferMode::Copy), 0)
                                }
                            }
                        }
                    } else if !u.shift() && !u.ctrl() && dest == Some(Row(k, i)) {
                        self.pm().select(i, false, false)
                    }
                }
            }
            Input::Button(button, true) => {
                let hit = self.hit_at(u);
                if modal && button != 272 {
                    return;
                }
                if button == 272
                    && !modal
                    && self.menu.is_none()
                    && !self.settings_open()
                    && u.cursor.1 > 138
                    && u.cursor.1 < u.height - 30
                {
                    let sw = self.sidebar_width(u.width);
                    if sw > 0 && (u.cursor.0 - sw).abs() <= 5 {
                        self.extra.resize_drag = Some(0);
                        return;
                    }
                    if self.details && self.p().places.is_none() {
                        let dw = if self.extra.details_width > 0 {
                            self.extra.details_width
                        } else {
                            246
                        };
                        if (u.cursor.0 - (u.width - dw)).abs() <= 5 {
                            self.extra.resize_drag = Some(1);
                            return;
                        }
                    }
                }
                if button == 272
                    && !modal
                    && self.menu.is_none()
                    && self.settings_open()
                    && self.settings.category == 1
                    && self.settings.query.is_empty()
                {
                    if let Some(&(id, track, _, min, max)) = self
                        .extra
                        .slider_rects
                        .iter()
                        .find(|(_, _, hit_track, _, _)| hit_track.has(u.cursor.0, u.cursor.1))
                    {
                        let val = settings_views::slider_value_from_x(track, u.cursor.0, min, max);
                        self.apply_slider_live(id, val);
                        self.extra.slider_drag = Some((id, track, min, max));
                        u.dirty();
                        return;
                    }
                }
                if button == 272 && self.menu.is_none() {
                    if let Some(kind @ (Edit::Path | Edit::Search)) = self.edit
                        && hit == Some(Begin(kind))
                    {
                        let pos = self.text_byte_at_x(u.cursor.0);
                        let double = self.last.as_ref().is_some_and(|(cmd, t)| {
                            *cmd == Begin(kind) && t.elapsed() < Duration::from_millis(375)
                        });
                        if double {
                            self.text_sel.select_word_at(&self.value, pos);
                            self.last = None;
                        } else if u.shift() {
                            self.text_sel.caret = pos;
                            self.extra.text_drag = Some(kind);
                        } else {
                            self.text_sel =
                                ox_core::browser::text_edit::TextSelection::collapsed(pos);
                            self.extra.text_drag = Some(kind);
                            self.last = Some((Begin(kind), Instant::now()));
                        }
                        u.dirty();
                        return;
                    }
                    if modal
                        && let Some(kind) = self.edit
                        && matches!(
                            kind,
                            Edit::Form(_)
                                | Edit::Indexed
                                | Edit::Folder
                                | Edit::File
                                | Edit::Compress
                                | Edit::Extract
                                | Edit::Rename
                        )
                        && Rect(u.width / 2 - 203, u.height / 2 - 28, 406, 38)
                            .has(u.cursor.0, u.cursor.1)
                    {
                        let pos = self.text_byte_at_x(u.cursor.0);
                        let double = self.last.as_ref().is_some_and(|(cmd, t)| {
                            *cmd == Begin(kind) && t.elapsed() < Duration::from_millis(375)
                        });
                        if double {
                            self.text_sel.select_word_at(&self.value, pos);
                            self.last = None;
                        } else if u.shift() {
                            self.text_sel.caret = pos;
                            self.extra.text_drag = Some(kind);
                        } else {
                            self.text_sel =
                                ox_core::browser::text_edit::TextSelection::collapsed(pos);
                            self.extra.text_drag = Some(kind);
                            self.last = Some((Begin(kind), Instant::now()));
                        }
                        u.dirty();
                        return;
                    }
                }
                if self.menu.take().is_some() {
                    if let Some(a) = hit {
                        self.command(u, a)
                    }
                    u.dirty();
                    return;
                }
                if !modal {
                    self.edit = None
                }
                if modal && !matches!(hit, Some(Confirm | Cancel)) {
                    return;
                }
                if self.picker.is_some() && button != 272 {
                    return;
                }
                if button == 272 && !modal && !self.settings_open() && self.picker.is_none() {
                    if let Some(&(pin_idx, _)) = self
                        .extra
                        .pin_rects
                        .iter()
                        .find(|(_, r)| r.has(u.cursor.0, u.cursor.1))
                    {
                        self.extra.pin_drag = Some((pin_idx, u.cursor.0, u.cursor.1));
                        self.extra.pin_drop_idx = None;
                        u.dirty();
                        return;
                    }
                }
                if button == 273 && self.settings_open() && !matches!(hit, Some(Switch(_))) {
                    return;
                }
                if button == 273 {
                    if !self.settings_open()
                        && let Some((_, sp, is_drive)) = self
                            .extra
                            .sidebar_rects
                            .iter()
                            .rev()
                            .find(|(r, _, _)| r.has(u.cursor.0, u.cursor.1))
                            .cloned()
                    {
                        let target = context_menu::ContextTarget::SidebarFolder {
                            path: sp.clone(),
                            is_pinned: self.pins.contains(&sp),
                            is_drive,
                        };
                        self.open_context_menu(target, Some(&sp), 16, u.cursor.0, u.cursor.1);
                        u.dirty();
                        return;
                    }
                    let mut kind = if self.p().machine.is_some() { 13 } else { 7 };
                    if let Some(Choose(k, i)) = hit {
                        self.command(u, Choose(k, i));
                        kind = if self
                            .p()
                            .places
                            .as_ref()
                            .is_some_and(|v| v.key.starts_with("trash:"))
                        {
                            15
                        } else {
                            14
                        };
                    }
                    if let Some(Drive(k, i)) = hit {
                        self.tabs[self.active].focus = k;
                        if !self.p().selected.contains(&i) {
                            self.drive_selection(i, false, false)
                        }
                        kind = 11;
                    }
                    if let Some(DriveGroup(k, g)) = hit {
                        self.tabs[self.active].focus = k;
                        if let Some(pc) = &mut self.pm().machine {
                            pc.group = g;
                        }
                        kind = 12;
                    }
                    if let Some(Switch(i)) = hit {
                        if i < self.tabs.len() {
                            self.active = i;
                            kind = 9
                        }
                    }
                    if matches!(hit, Some(Back | Next)) {
                        self.history_list();
                        u.dirty();
                        return;
                    }
                    if let Some(Row(k, i)) = hit {
                        if k < self.tabs[self.active].panes.len() {
                            self.tabs[self.active].focus = k;
                            if !self.p().selected.contains(&i) {
                                self.pm().select(i, false, false)
                            }
                            let (item_path, is_dir, is_archive) = self
                                .p()
                                .rows
                                .get(i)
                                .map(|e| {
                                    (
                                        self.p().path.join(&e.name),
                                        e.dir,
                                        e.kind == FileKind::Archive,
                                    )
                                })
                                .unwrap_or_else(|| (self.p().path.clone(), true, false));
                            let favs: Vec<PathBuf> = workspace::read("favorites.json");
                            let is_fav = favs.contains(&item_path);
                            let is_pinned = self.pins.contains(&item_path);
                            let target = context_menu::ContextTarget::Item {
                                is_dir,
                                is_archive,
                                is_fav,
                                is_pinned,
                            };
                            self.open_context_menu(
                                target,
                                Some(&item_path),
                                6,
                                u.cursor.0,
                                u.cursor.1,
                            );
                            u.dirty();
                            return;
                        }
                    }
                    if kind == 7 && self.p().places.is_none() && self.p().machine.is_none() {
                        let cur_path = self.p().path.clone();
                        self.open_context_menu(
                            context_menu::ContextTarget::Empty,
                            Some(&cur_path),
                            7,
                            u.cursor.0,
                            u.cursor.1,
                        );
                        u.dirty();
                        return;
                    }
                    self.menu_index = None;
                    self.menu = Some((kind, u.cursor.0, u.cursor.1))
                } else if button == 274 {
                    match hit {
                        Some(Switch(i)) => self.command(u, CloseTab(i)),
                        Some(Row(k, i)) => {
                            if let Some(p) = self.tabs[self.active].panes.get(k) {
                                if let Some(e) = p.rows.get(i).filter(|e| e.dir) {
                                    self.tab(p.path.join(&e.name))
                                }
                            }
                        }
                        Some(Choose(k, i)) => {
                            if let Some(p) = self.tabs[self.active].panes.get(k)
                                && p.places.as_ref().is_some_and(|v| v.key == "Historial")
                                && let Some(target) = p
                                    .history
                                    .iter()
                                    .rev()
                                    .chain(p.ahead.iter().rev())
                                    .nth(i)
                                    .cloned()
                            {
                                self.visit_tab(target)
                            } else if let Some(row) = self.tabs[self.active]
                                .panes
                                .get(k)
                                .and_then(|p| p.places.as_ref())
                                .and_then(|v| v.items.get(i))
                                && row.dir
                                && let Some(path) = gio::File::for_uri(&row.uri).path()
                            {
                                self.tabs.push(Tab::new(path, &self.bus));
                            }
                        }
                        Some(Drive(k, i)) => {
                            self.tabs[self.active].focus = k;
                            self.open_drive(i, true)
                        }
                        Some(Computer) => self.tabs.push(Tab::new(computer::PC.into(), &self.bus)),
                        Some(Go(p)) => self.tab(p),
                        Some(Back) => {
                            if let Some(dir) = self.p().history.last() {
                                self.visit_tab(dir.clone())
                            }
                        }
                        Some(Next) => {
                            if let Some(dir) = self.p().ahead.last() {
                                self.visit_tab(dir.clone())
                            }
                        }
                        _ => (),
                    }
                } else if let Some(a) = match button {
                    275 => Some(Back),
                    276 => Some(Next),
                    272 => hit,
                    _ => None,
                } {
                    if self.picker.is_none()
                        && let Switch(i) = a
                    {
                        self.extra.tab_drag = Some(i)
                    }
                    if let Empty(k) = a
                        && self.tabs[self.active]
                            .panes
                            .get(k)
                            .is_some_and(|p| p.machine.is_none() && p.places.is_none())
                    {
                        self.extra.band = Some((u.cursor.0, u.cursor.1, k))
                    }
                    if (!self.options.ctrl_boxes || u.ctrl())
                        && let Row(k, i) = a
                        && k < self.tabs[self.active].panes.len()
                        && self
                            .hits
                            .iter()
                            .any(|(r, c)| *c == a && u.cursor.0 < r.0 + 18)
                    {
                        self.tabs[self.active].focus = k;
                        self.pm().select(i, true, false);
                        u.dirty();
                        return;
                    }
                    let double = self.last.as_ref().is_some_and(|(cmd, t)| {
                        cmd == &a && t.elapsed() < Duration::from_millis(375)
                    });
                    self.last = Some((a.clone(), Instant::now()));
                    if double && matches!(a, Row(..) | Drive(..) | Choose(..)) {
                        self.last = None;
                        self.command(u, Open)
                    } else if self.options.single_click
                        && !u.ctrl()
                        && !u.shift()
                        && matches!(a, Row(..))
                    {
                        self.command(u, a);
                        self.command(u, Open);
                    } else {
                        self.command(u, a)
                    }
                }
            }
            _ => return,
        }
        u.dirty()
    }
    fn key(&mut self, u: &mut Ui, k: u32, text: String) {
        if k == 1
            && self.mounting.is_some()
            && (self.authenticating() || self.edit.is_none() && self.panels.page.is_none())
        {
            self.cancel_mount();
            return;
        }
        if self.menu.is_some() {
            let n = self.hits.len();
            match k {
                1 | 105 | 14 => {
                    self.menu = None;
                    self.menu_index = None
                }
                103 | 108 | 15 | 102 | 107 if n > 0 => {
                    let prev = k == 103 || (k == 15 && u.shift());
                    self.menu_index = Some(match k {
                        102 => 0,
                        107 => n - 1,
                        _ if prev => self.menu_index.map_or(n - 1, |i| (i + n - 1) % n),
                        _ => self.menu_index.map_or(0, |i| (i + 1) % n),
                    });
                }
                28 | 96 | 57 | 106 => {
                    if let Some((_, a)) = self.hits.get(self.menu_index.unwrap_or(0)).cloned()
                        && (k != 106 || matches!(a, Menu(_)))
                    {
                        self.command(u, a)
                    }
                }
                _ => (),
            }
            return;
        }
        if self.edit.is_none() && self.place_key(u, k) {
            return;
        }
        if self.edit.is_none() && self.menu.is_none() && self.settings_open() {
            if self.settings_key(u, k, &text) {
                return;
            }
            if !(u.ctrl() && matches!(k, 2..=10 | 15 | 17 | 20 | 49 | 51 | 104 | 109)) {
                return;
            }
        }
        if self.picker.is_some() && self.edit.is_none() {
            if k == 1 {
                self.command(u, AbortPick);
                return;
            }
            if (k == 28 || k == 96) && u.ctrl() {
                self.command(u, Pick);
                return;
            }
            if k == 68 {
                self.command(u, ChoicePick);
                return;
            }
            if k == 127 || k == 59 {
                return;
            }
        }
        if k == 1 {
            if self.menu.take().is_none() && self.edit.take().is_none() {
                if !self.p().query.is_empty() {
                    self.command(u, Back)
                } else {
                    self.pm().selected.clear();
                    self.status.clear()
                }
            }
            return;
        }
        if u.ctrl() && k == 20 && matches!(self.edit, Some(Edit::Path | Edit::Search)) {
            self.edit = None;
            self.command(u, Plus);
            return;
        }
        if let Some(kind) = self.edit {
            if k == 28 || k == 96 {
                self.accept();
                return;
            }
            if !matches!(
                kind,
                Edit::Search
                    | Edit::Form(_)
                    | Edit::Indexed
                    | Edit::Path
                    | Edit::Compress
                    | Edit::Extract
                    | Edit::Rename
                    | Edit::File
                    | Edit::WebLink
                    | Edit::Folder
            ) {
                return;
            }
            if u.ctrl() {
                match k {
                    30 => self.text_sel.select_all(&self.value),
                    47 => {
                        self.paste_target = None;
                        u.action = Action::Paste
                    }
                    46 if !self.authenticating() => {
                        if self.text_sel.has_selection() {
                            u.action =
                                Action::Copy(self.text_sel.selected_str(&self.value).to_owned());
                        }
                    }
                    45 if !self.authenticating() => {
                        if let Some(cut) = self.text_sel.cut(&mut self.value) {
                            u.action = Action::Copy(cut);
                        }
                    }
                    105 => self.text_sel.move_left(&self.value, u.shift(), true),
                    106 => self.text_sel.move_right(&self.value, u.shift(), true),
                    _ => (),
                }
                return;
            }
            match k {
                64 => {
                    // ACC-015: F6 cycles focus out of Address/Search bar to next region.
                    if kind == Edit::Path {
                        self.edit = None;
                        self.begin(Edit::Search);
                    } else {
                        self.edit = None;
                    }
                    return;
                }
                15 if kind == Edit::Path => {
                    // NAV-030: Tab autocompletes directory/file names in the address bar.
                    let cur = self.value.trim();
                    let expanded = if let Some(rest) = cur.strip_prefix("~/") {
                        self.home.join(rest)
                    } else {
                        PathBuf::from(cur)
                    };
                    let (dir, prefix) = if cur.ends_with('/') {
                        (expanded, String::new())
                    } else {
                        (
                            expanded.parent().map_or_else(|| PathBuf::from("/"), Path::to_path_buf),
                            expanded
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase(),
                        )
                    };
                    if let Ok(rd) = fs::read_dir(&dir) {
                        let mut matches: Vec<PathBuf> = rd
                            .flatten()
                            .map(|e| e.path())
                            .filter(|p| {
                                p.file_name()
                                    .and_then(|s| s.to_str())
                                    .is_some_and(|n| n.to_ascii_lowercase().starts_with(&prefix))
                            })
                            .collect();
                        matches.sort();
                        if let Some(first) = matches.first() {
                            let mut s = first.display().to_string();
                            if first.is_dir() && !s.ends_with('/') {
                                s.push('/');
                            }
                            self.value = s;
                            self.text_sel.move_end(&self.value, false);
                        }
                    }
                    return;
                }
                15 if kind == Edit::Rename => {
                    let prev = u.shift();
                    self.accept();
                    let len = self.p().rows.len();
                    if len > 1 {
                        let next = if prev {
                            (self.p().lead + len - 1) % len
                        } else {
                            (self.p().lead + 1) % len
                        };
                        self.pm().select(next, false, false);
                        self.pm().reveal(next);
                        self.begin(Edit::Rename);
                    }
                    return;
                }
                14 => self.text_sel.backspace(&mut self.value),
                111 => self.text_sel.delete_forward(&mut self.value),
                102 => self.text_sel.move_home(u.shift()),
                107 => self.text_sel.move_end(&self.value, u.shift()),
                105 => self.text_sel.move_left(&self.value, u.shift(), false),
                106 => self.text_sel.move_right(&self.value, u.shift(), false),
                _ if !text.is_empty() => self.paste_text(String::new(), text),
                _ => (),
            }
            return;
        }
        self.menu = None;
        if self.drive_keys(k, u) {
            return;
        }
        if (u.shift() && k == 68) || k == 127 {
            if self.options.classic {
                self.command(u, Menu(if self.p().selected.is_empty() { 7 } else { 6 }))
            } else {
                self.panel("context-menu");
            }
            return;
        }
        if k == 59 {
            self.panel("keyboard-shortcuts");
            return;
        }
        if u.ctrl() && u.shift() && (2..=9).contains(&k) {
            self.command(
                u,
                Mode(match k {
                    2..=4 => View::Grid,
                    5 | 6 => View::Compact,
                    _ => View::Details,
                }),
            );
            return;
        }
        let action = if u.ctrl() {
            match k {
                20 if u.shift() => Reopen,
                20 => Plus,
                2..=10 => Switch((k - 2) as usize),
                24 if u.shift() => CopyTab,
                23 if !u.shift() => Inversion,
                31 if u.shift() => SaveSession,
                31 => SaveSearch,
                25 if u.shift() => Tree,
                104 if u.shift() => TabLeft,
                109 if u.shift() => TabRight,
                104 => Switch((self.active + self.tabs.len() - 1) % self.tabs.len()),
                109 => Switch((self.active + 1) % self.tabs.len()),
                18 if u.shift() => Begin(Edit::Extract),
                44 if u.shift() => Begin(Edit::Compress),
                17 => CloseTab(self.active),
                15 => Switch(
                    (self.active + if u.shift() { self.tabs.len() - 1 } else { 1 })
                        % self.tabs.len(),
                ),
                49 if u.shift() => Begin(Edit::Folder),
                49 => NewWindow,
                38 => Begin(Edit::Path),
                33 if u.shift() => Begin(Edit::Indexed),
                23 if u.shift() => Index,
                51 => Advanced("settings"),
                33 => Begin(Edit::Search),
                35 => Hidden,
                30 => All,
                46 => Copy,
                45 => Cut,
                47 => Paste,
                32 => Duplicate,
                44 => Begin(Edit::Undo),
                21 => Begin(Edit::Redo),
                19 => Refresh,
                78 => {
                    // VIEW-072: Ctrl+Numpad+ resets/auto-fits Details columns.
                    let before = self.options.clone();
                    self.options.col_date_w = 0;
                    self.options.col_type_w = 0;
                    self.options.col_size_w = 0;
                    if let Ok(new) = self.options.commit(&before, &config()) {
                        self.options = new;
                    }
                    self.status = "Columnas ajustadas automáticamente".into();
                    return;
                }
                13 | 12 | 11 => {
                    self.zoom = if k == 11 {
                        0
                    } else {
                        (self.zoom + if k == 13 { 1 } else { -1 }).clamp(-1, 14)
                    };
                    self.write_view(false);
                    return;
                }
                _ => return,
            }
        } else if u.alt() {
            match k {
                102 => self.home_command(),
                105 => Back,
                106 => Next,
                103 => Up,
                28 => Advanced("properties"),
                32 => Begin(Edit::Path),
                _ => return,
            }
        } else {
            match k {
                15 => {
                    if self.options.tab_switches_split.unwrap_or(true) {
                        let t = &mut self.tabs[self.active];
                        t.focus = (t.focus + 1) % t.panes.len();
                    }
                    return;
                }
                28 | 96 => Open,
                172 => self.home_command(),
                14 if self.typeahead("\u{8}") => return,
                14 => Back,
                60 => Begin(Edit::Rename),
                61 => Split,
                63 => Refresh,
                64 => Begin(Edit::Path),
                111 if u.shift() => Begin(Edit::Delete),
                111 => Begin(Edit::Trash),
                87 => Max,
                57 => Details,
                103 | 108 | 105 | 106 | 102 | 107 | 104 | 109 => {
                    let p = self.pm();
                    if p.rows.is_empty() {
                        return;
                    }
                    let i = p.lead;
                    let step = p.stride;
                    let j = match k {
                        103 => i.saturating_sub(step),
                        108 => i + step,
                        105 => i.saturating_sub(1),
                        106 => i + 1,
                        102 => 0,
                        107 => p.rows.len() - 1,
                        104 => i.saturating_sub(step * p.page),
                        _ => i + step * p.page,
                    }
                    .min(p.rows.len() - 1);
                    let j = if p.selected.is_empty() && matches!(k, 103 | 108 | 105 | 106) {
                        0
                    } else {
                        j
                    };
                    p.select(j, false, u.shift());
                    p.reveal(j);
                    return;
                }
                _ => {
                    if !text.is_empty() && text.chars().all(|c| !c.is_control()) {
                        if self.options.type_search && self.p().places.is_none() {
                            self.begin(Edit::Search);
                            self.paste_text(String::new(), text)
                        } else {
                            self.typeahead(&text);
                        }
                    }
                    return;
                }
            }
        };
        self.command(u, action)
    }
}
