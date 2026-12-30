// SPDX-License-Identifier: AGPL-3.0-only
mod computer;
mod context_menu;
mod library;
mod mounts;
mod panels;
mod places;
mod settings;
mod settings_views;
mod workspace;
use places::Locations;
mod data;
mod desktop;
mod events;
mod ui;
use data::*;
use gio::prelude::*;
use ox_core::{
    browser::operation::{WorkerAnswer, WorkerQuestion},
    ops::{JournalDirection, JournalEntry, OperationContext, UndoJournal},
    transfer::{ConflictPolicy, TransferMode},
};
use randy_wayland::{
    Action, App, DropAction, Input, Options, Ui,
    paint::{Canvas, Rect},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    env, fs, io,
    os::{fd::AsRawFd, unix::net::UnixDatagram},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
enum Msg {
    Conflict(Job, usize, String),
    DrivesChanged(u64),
    Capacity(u64, String, u64, u64),
    Panel(u64, Result<panels::Page, String>),
    Mounted(Result<String, String>),
    Released(Result<(), String>),
    Text(PathBuf, bool, Option<Vec<String>>),
    Tree(PathBuf, Vec<PathBuf>),
    Indexed(String),
    WatchError(String),
    TerminalResult(String),
    Preview(u64, String),
    Places(u64, Locations),
    Rows(u64, io::Result<Vec<Entry>>, Option<std::time::SystemTime>),
    Thumb(PathBuf, bool, Option<image::RgbaImage>),
    VideoFrames(PathBuf, Vec<image::RgbaImage>),
    Progress(String),
    Done(i8, Outcome),
    ArchiveDone(Result<PathBuf, String>),
    Unfinished(String, String),
    Question(WorkerQuestion, mpsc::SyncSender<WorkerAnswer>),
}
#[derive(Clone)]
struct Bus {
    tx: mpsc::Sender<Msg>,
    wake: Arc<UnixDatagram>,
}
impl Bus {
    fn send(&self, m: Msg) {
        if self.tx.send(m).is_ok() {
            let _ = self.wake.send(&[1]);
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Edit {
    Overwrite,
    Form(&'static str),
    Delete,
    DropFiles,
    Indexed,
    Path,
    Search,
    File,
    WebLink,
    Folder,
    Rename,
    Restore,
    Compress,
    Extract,
    Trash,
    Undo,
    Redo,
}
#[derive(Clone, PartialEq, Debug)]
enum Cmd {
    Contrast,
    Fav,
    OpenSet,
    Pick,
    AbortPick,
    FilterPick,
    ChoicePick,
    Associate(&'static str),
    Category(usize),
    OptionRow(usize),
    Setting(&'static str),
    SetTheme(bool),
    SetFolderColor(usize),
    SetIconTheme(usize),
    SetFolderPreview(usize),
    SetStartupPc(bool),
    SetLayout(u8, i32),
    CompressFormat(&'static str),
    CtxAction(&'static str, String),
    OpenAdmin,
    SettingsSearch,
    Files,
    QuitConfirmed,
    Computer,
    Drive(usize, usize),
    DriveTab,
    ReleaseDrive(bool),
    DriveGroup(usize, usize),
    Collapse(bool),
    History,
    Column(u8),
    Reopen,
    CopyTab,
    OtherTabs,
    RightTabs,
    TabLeft,
    TabRight,
    SaveSession,
    RestoreSession,
    SessionAuto,
    Tree,
    Expand(PathBuf),
    Inversion,
    NoneSelected,
    SaveSearch,
    SavedSearches,
    ToggleBoxes,
    ToggleExt,
    Group,
    ToggleVideo,
    Advanced(&'static str),
    Index,
    Browse,
    TrashAction(bool, bool),
    PreviousFolder,
    Location(String),
    Choose(usize, usize),
    Title,
    Min,
    Max,
    Close,
    Switch(usize),
    CloseTab(usize),
    Plus,
    Back,
    Next,
    Up,
    Refresh,
    Go(PathBuf),
    Begin(Edit),
    Cut,
    Copy,
    Paste,
    Open,
    All,
    Duplicate,
    Details,
    Mode(View),
    Order(Sort),
    Hidden,
    Theme,
    Split,
    Terminal,
    Item(usize),
    Menu(u8),
    Row(usize, usize),
    Empty(usize),
    Confirm,
    Cancel,
    Pause,
    Pin,
    Bar(usize),
    CopyPath,
    NewWindow,
    FromTemplate(PathBuf),
    OtherPane(bool),
}
use Cmd::*;
struct Tab {
    settings: bool,
    origin: bool,
    panes: Vec<Pane>,
    focus: usize,
}
impl Tab {
    fn new(path: PathBuf, b: &Bus) -> Self {
        let mut p = Pane::new(path);
        p.apply_view();
        p.load(b);
        Self {
            settings: false,
            origin: false,
            panes: vec![p],
            focus: 0,
        }
    }
}
struct Browser {
    mounting: Option<mounts::Mounting>,
    releasing: bool,
    services: Option<desktop::Services>,
    picker: Option<desktop::Picker>,
    panels: panels::State,
    options: settings::Options,
    settings: settings::Page,
    extra: workspace::Extra,
    watcher: Option<(usize, mpsc::Sender<usize>)>,
    indexing: Option<Arc<std::sync::atomic::AtomicBool>>,
    restore: String,
    home: PathBuf,
    tabs: Vec<Tab>,
    active: usize,
    details: bool,
    light: bool,
    pins: Vec<PathBuf>,
    hits: Vec<(Rect, Cmd)>,
    menu_index: Option<usize>,
    menu: Option<(u8, i32, i32)>,
    edit: Option<Edit>,
    value: String,
    text_sel: ox_core::browser::text_edit::TextSelection,
    preedit: String,
    hovering: Option<Cmd>,
    usage: f64,
    targets: Vec<PathBuf>,
    last: Option<(Cmd, Instant)>,
    status: String,
    job: Option<OperationContext>,
    journal: UndoJournal,
    pending_journal: Option<(JournalDirection, JournalEntry)>,
    a11y: ox_core::browser::accessibility::Announcer,
    bus: Bus,
    rx: mpsc::Receiver<Msg>,
    socket: UnixDatagram,
    watch: Instant,
    thumbs: HashMap<PathBuf, Option<image::RgbaImage>>,
    pending: HashSet<PathBuf>,
    hover_video: Option<(PathBuf, Instant, Vec<image::RgbaImage>)>,
    hover_video_req: Option<PathBuf>,
    images: mpsc::SyncSender<(PathBuf, bool)>,
    preview_network: bool,
    first: bool,
    listed: bool,
    bench: bool,
    drag: Option<(usize, usize, i32, i32)>,
    scroll_drag: Option<usize>,
    cut: Vec<u8>,
    paste_target: Option<PathBuf>,
    side_scroll: i32,
    zoom: i32,
}
fn disk_usage() -> f64 {
    ox_core::browser::devices::capacity("file:///")
        .map_or(0., |(size, free)| 1. - free as f64 / size as f64)
}
fn now_us() -> i64 {
    glib::monotonic_time()
}
fn config() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("openxplorer-zero")
}
impl Browser {
    fn p(&self) -> &Pane {
        let t = &self.tabs[self.active];
        &t.panes[t.focus]
    }
    fn pm(&mut self) -> &mut Pane {
        let t = &mut self.tabs[self.active];
        &mut t.panes[t.focus]
    }
    fn new(home: PathBuf, path: PathBuf) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let (socket, w) = UnixDatagram::pair()?;
        socket.set_nonblocking(true)?;
        w.set_nonblocking(true)?;
        let bus = Bus {
            tx,
            wake: Arc::new(w),
        };
        let (images, requests) = mpsc::sync_channel::<(PathBuf, bool)>(40);
        let b = bus.clone();
        thread::spawn(move || {
            while let Ok((path, network)) = requests.recv() {
                let allowed =
                    network || !ox_core::browser::network_fs::is_on_network_filesystem(&path);
                if matches!(classify(&path, false), FileKind::Code | FileKind::Text) {
                    let lines = if allowed { text_preview(&path) } else { None };
                    b.send(Msg::Text(path, network, lines));
                    continue;
                }
                let img = if allowed { thumb(&path) } else { None };
                b.send(Msg::Thumb(path, network, img))
            }
        });
        if env::var_os("OX_TIMING").is_none() {
            let b_left = bus.clone();
            thread::spawn(move || {
                if let Some((title, message)) =
                    ox_core::browser::operation::collect_unfinished_leftovers()
                {
                    b_left.send(Msg::Unfinished(title, message));
                }
            });
        }
        let pins = ox_core::browser::profile::pins(&config());
        let mut tab = Tab::new(path, &bus);
        if env::var("OPENXPLORER_VIEW").as_deref() == Ok("large") {
            tab.panes[0].view = View::Grid;
        }
        let light = env::var("OPENXPLORER_THEME").map_or_else(
            |_| ox_core::browser::profile::Marker::Light.enabled(&config()),
            |s| s == "light",
        );
        Ok(Self {
            mounting: None,
            releasing: false,
            services: None,
            picker: None,
            panels: Default::default(),
            options: workspace::read("options.json"),
            settings: Default::default(),
            extra: workspace::Extra::default(),
            watcher: None,
            indexing: None,
            restore: String::new(),
            home,
            tabs: vec![tab],
            active: 0,
            details: env::var_os("OX_SAMPLE").is_some(),
            light,
            pins,
            hits: vec![],
            menu_index: None,
            menu: None,
            edit: None,
            value: String::new(),
            text_sel: ox_core::browser::text_edit::TextSelection::default(),
            preedit: String::new(),
            hovering: None,
            usage: disk_usage(),
            targets: vec![],
            last: None,
            status: String::new(),
            job: None,
            journal: UndoJournal::new(),
            pending_journal: None,
            a11y: ox_core::browser::accessibility::Announcer::start(),
            bus,
            rx,
            socket,
            watch: Instant::now() + Duration::from_secs(2),
            thumbs: HashMap::new(),
            preview_network: false,
            pending: HashSet::new(),
            hover_video: None,
            hover_video_req: None,
            images,
            first: false,
            listed: false,
            bench: env::var_os("OX_TIMING").is_some(),
            drag: None,
            scroll_drag: None,
            cut: vec![],
            paste_target: None,
            side_scroll: 0,
            zoom: 0,
        })
    }
    fn message(&mut self, m: Msg) {
        let pick_id = self.p().id;
        let filter = self
            .picker
            .as_ref()
            .and_then(|p| p.filter.and_then(|i| p.call.request.filters.get(i)));
        match m {
            Msg::DrivesChanged(id) => {
                if self.mounting.is_none()
                    && !self.releasing
                    && let Some(p) = self
                        .tabs
                        .iter_mut()
                        .flat_map(|t| &mut t.panes)
                        .find(|p| p.id == id && p.machine.is_some())
                {
                    p.load(&self.bus)
                }
            }
            Msg::Capacity(id, key, size, free) => {
                for p in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
                    if p.id == id
                        && let Some(pc) = &mut p.machine
                        && let Some(d) = pc.drives.iter_mut().find(|v| v.uri == key)
                    {
                        d.space = Some((size, free));
                    }
                }
            }
            Msg::Panel(id, answer) => {
                if self.panels.serial == id && self.panels.page.is_some() {
                    match answer {
                        Ok(page) => self.show_page(page),
                        Err(e) => self.show_page(panels::Page::notice("No se pudo completar", e)),
                    }
                }
            }
            Msg::Mounted(res) => {
                self.mounted(res);
                for p in self
                    .tabs
                    .iter_mut()
                    .flat_map(|t| &mut t.panes)
                    .filter(|p| p.machine.is_some())
                {
                    p.load(&self.bus)
                }
            }
            Msg::Released(result) => {
                self.releasing = false;
                self.status = result.map_or_else(|e| e, |()| "Unidad desconectada".into());
                for p in self
                    .tabs
                    .iter_mut()
                    .flat_map(|t| &mut t.panes)
                    .filter(|p| p.machine.is_some())
                {
                    p.load(&self.bus)
                }
            }
            Msg::Text(path, network, lines) => {
                self.pending.remove(&path);
                if network != self.options.network_previews {
                    return;
                }
                self.extra.text = Some((path, lines));
            }
            Msg::Tree(key, list) => {
                if let Some(entry) = self.extra.nodes.get_mut(&key) {
                    *entry = list
                }
            }
            Msg::WatchError(e) | Msg::TerminalResult(e) => self.status = e,
            Msg::Indexed(text) => {
                self.indexing = None;
                self.status = text
            }
            Msg::Preview(id, text) => {
                if let Some(v) = self
                    .tabs
                    .iter_mut()
                    .flat_map(|t| &mut t.panes)
                    .find(|p| p.request == id)
                    .and_then(|p| p.places.as_mut())
                {
                    v.note = text;
                }
            }
            Msg::Places(id, v) => {
                if let Some(p) = self.tabs.iter_mut().flat_map(|t| &mut t.panes).find(|p| {
                    p.request == id && p.places.as_ref().is_some_and(|old| old.key == v.key)
                }) {
                    let mut v = v;
                    if (v.key == "network:///" || places::is_home(&v.key))
                        && let Some(old) = &p.places
                    {
                        v.scroll = old.scroll;
                        v.selected = old
                            .items
                            .get(old.selected)
                            .and_then(|r| v.items.iter().position(|item| item.uri == r.uri))
                            .unwrap_or_default();
                    }
                    p.places = Some(v);
                    p.all_places = None;
                    if !p.place_filter.is_empty() {
                        p.filter_place(p.place_filter.clone())
                    }
                }
            }
            Msg::Rows(id, result, stamp) => {
                for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
                    if pane.id != id {
                        continue;
                    }
                    self.last = None;
                    pane.loading = false;
                    pane.stamp = stamp;
                    match result {
                        Ok(mut rows) => {
                            if let Some(filter) = filter
                                && id == pick_id
                            {
                                rows.retain(|e| {
                                    e.dir
                                        || filter.matches(
                                            &e.name.to_string_lossy(),
                                            Some(&gio::content_type_guess(Some(&e.name), None).0),
                                        )
                                })
                            }

                            if !pane.selected.is_empty() {
                                let selected: HashSet<_> = pane
                                    .selected
                                    .iter()
                                    .filter_map(|i| pane.rows.get(*i))
                                    .map(|e| &e.name)
                                    .collect();
                                pane.selected = rows
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, e)| selected.contains(&e.name))
                                    .map(|(i, _)| i)
                                    .collect();
                            }
                            if !pane.reveal_names.is_empty() {
                                let names: HashSet<_> = pane.reveal_names.drain(..).collect();
                                pane.selected = rows
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, r)| names.contains(&r.name))
                                    .map(|(i, _)| i)
                                    .collect();
                            }
                            if let Some(n) = pane.restore_scroll.take() {
                                pane.scroll = n
                            } else if let Some(&i) = pane.selected.first() {
                                if pane.rows.is_empty() {
                                    pane.reveal(i)
                                }
                            }
                            pane.anchor = pane.selected.first().copied().unwrap_or(0);
                            pane.lead = pane.anchor;
                            pane.rows = rows;
                            if self.bench && !self.listed {
                                eprintln!("Zero rows {}", pane.rows.len())
                            }
                            if env::var_os("OX_SAMPLE").is_some() {
                                pane.select(1, false, false)
                            }
                        }
                        Err(e) => {
                            pane.rows.clear();
                            pane.selected.clear();
                            if matches!(
                                e.kind(),
                                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                            ) && pane.places.is_none()
                                && !pane.path.is_dir()
                                && let Some(parent) = pane
                                    .path
                                    .ancestors()
                                    .skip(1)
                                    .find(|p| p.is_dir())
                                    .map(Path::to_owned)
                            {
                                self.status = format!(
                                    "La ubicación ya no está disponible · {}",
                                    pane.path.display()
                                );
                                pane.replace(parent, &self.bus)
                            } else {
                                pane.error = e.to_string()
                            }
                        }
                    }
                    break;
                }
            }
            Msg::Thumb(path, network, img) => {
                self.pending.remove(&path);
                if network != self.options.network_previews {
                    return;
                }
                if self.thumbs.len() >= 240 {
                    self.thumbs.clear()
                }
                self.thumbs.insert(path, img);
            }
            Msg::VideoFrames(path, frames) => {
                if self.hover_video_req.as_ref() == Some(&path) && !frames.is_empty() {
                    self.hover_video = Some((path, Instant::now(), frames));
                }
            }
            Msg::Conflict(job, n, name) => {
                let cancelled = self.job.take().is_none_or(|ctx| ctx.cancel.is_cancelled());
                if cancelled
                    || self.edit.is_some()
                    || self.panels.page.is_some()
                    || self.picker.is_some()
                {
                    self.status = "Transferencia cancelada antes de modificar archivos".into();
                } else {
                    self.conflict(job, n, name);
                }
            }
            Msg::Unfinished(title, message) => {
                if self.picker.is_none() && self.panels.page.is_none() {
                    self.show_page(panels::Page::notice(&title, message));
                } else {
                    self.status = title;
                }
            }
            Msg::Question(question, reply) => {
                self.ask_worker_question(question, reply);
            }
            Msg::ArchiveDone(res) => {
                match res {
                    Ok(dst) => {
                        self.status = format!("Comprimido en {}", ui::label(&dst));
                        self.thumbs.clear();
                        for t in &mut self.tabs {
                            if t.settings {
                                continue;
                            }
                            for p in &mut t.panes {
                                p.load(&self.bus);
                            }
                        }
                    }
                    Err(e) => self.status = e,
                }
            }
            Msg::Progress(s) => self.status = s,
            Msg::Done(dir, result) => {
                self.job = None;
                self.dismiss_worker_question();
                let pending = self.pending_journal.take();
                match result {
                    Err(e) => {
                        if let Some((jdir, entry)) = pending {
                            self.journal.put_back(jdir, entry);
                        }
                        self.status = e;
                    }
                    Ok((rec, text)) => {
                        self.status = report(text);
                        self.a11y.say(
                            &self.status,
                            ox_core::browser::accessibility::Politeness::Polite,
                        );
                        self.cut.clear();
                        self.usage = disk_usage();
                        if dir == 0 {
                            if let Some(rec) = rec {
                                self.journal.record(rec);
                            }
                        } else if let Some((jdir, entry)) = pending {
                            self.journal.record_reversal(jdir, entry.operation, rec);
                        }
                    }
                }
                self.thumbs.clear();
                for t in &mut self.tabs {
                    if t.settings {
                        continue;
                    }
                    for p in &mut t.panes {
                        p.load(&self.bus)
                    }
                }
                if self
                    .p()
                    .places
                    .as_ref()
                    .is_some_and(|v| v.key.starts_with("trash:"))
                {
                    self.location("trash:///".into())
                }
            }
        }
    }
    fn start(&mut self, j: Job, dir: i8) {
        self.start_with(j, dir, None)
    }
    fn start_with(&mut self, j: Job, dir: i8, policy: Option<ConflictPolicy>) {
        if self.job.is_some() {
            return;
        }
        let b_q = self.bus.clone();
        let ctx = ox_core::browser::operation::with_questions(
            ox_core::browser::operation::context(&versions()),
            move |q| {
                let (tx, rx) = mpsc::sync_channel(1);
                b_q.send(Msg::Question(q, tx));
                rx.recv().ok()
            },
        );
        self.job = Some(ctx.clone());
        let b = self.bus.clone();
        self.status = "Preparando…".into();
        thread::spawn(move || {
            let j = if policy.is_none() {
                match j.prepare(&ctx) {
                    Err(e) => {
                        b.send(Msg::Done(dir, Err(e)));
                        return;
                    }
                    Ok(j) => j,
                }
            } else {
                j
            };
            if policy.is_none()
                && let Job::Planned(scan, _) = &j
                && let Some(first) = scan.conflicts.first()
            {
                let name = gio::File::for_uri(&first.incoming_uri)
                    .basename()
                    .unwrap_or_default()
                    .display()
                    .to_string();
                let n = scan.conflicts.len();
                b.send(Msg::Conflict(j, n, name));
                return;
            }
            let progress = b.clone();
            let result = j.run(
                ctx,
                versions(),
                policy.unwrap_or(ConflictPolicy::KeepBoth),
                move |p| {
                    progress.send(Msg::Progress(format!(
                        "{} · {:.0} %",
                        p.label,
                        p.fraction * 100.
                    )))
                },
            );
            b.send(Msg::Done(dir, result))
        });
    }
}
impl App for Browser {
    fn text_cursor(&self, u: &Ui) -> Option<(i32, i32)> {
        if self.panels.page.is_some() || self.edit == Some(Edit::Form("secret")) {
            return None;
        }
        let (x, y) = match self.edit? {
            Edit::Path => (256, 56),
            Edit::Search => (u.width - 200, 56),
            Edit::Form(_)
            | Edit::Indexed
            | Edit::Folder
            | Edit::File
            | Edit::WebLink
            | Edit::Compress
            | Edit::Extract
            | Edit::Rename => (u.width / 2 - 192, u.height / 2 - 18),
            _ => return None,
        };
        let caret = self.text_sel.caret.min(self.value.len());
        let mut snap = caret;
        while snap > 0 && !self.value.is_char_boundary(snap) {
            snap -= 1;
        }
        let offset = self.value.get(..snap)?.chars().count().min(100) as i32 * 7;
        Some(((x + offset).clamp(0, u.width - 1), y))
    }
    fn close_requested(&mut self, u: &mut Ui) {
        self.command(u, Close);
        u.dirty()
    }
    fn tick(&mut self, u: &mut Ui, now: Instant, fds: &mut Vec<libc::pollfd>) -> Instant {
        while self.socket.recv(&mut [0; 8]).is_ok() {}
        while let Ok(m) = self.rx.try_recv() {
            self.message(m);
            u.dirty()
        }
        if self.panels.pending.is_some() && !self.p().loading {
            let id = self.panels.pending.take().unwrap();
            self.panel(&id);
            u.dirty()
        }
        fds.push(libc::pollfd {
            fd: self.socket.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        });
        if let Some((_, started, frames)) = &self.hover_video
            && frames.len() > 1
        {
            let next_frame = now + Duration::from_millis(350);
            if now.duration_since(*started).as_millis() % 350 < 40 {
                u.dirty();
            }
            return next_frame.min(self.watch);
        }
        if now >= self.watch {
            self.watch = now + Duration::from_secs(2);
            let options = workspace::read::<settings::Options>("options.json");
            let light = if env::var_os("OPENXPLORER_THEME").is_none() {
                ox_core::browser::profile::Marker::Light.enabled(&config())
            } else {
                self.light
            };
            if options != self.options || light != self.light {
                self.options = options;
                self.sync_watcher();
                self.light = light;
                u.dirty()
            }
            if !self.settings_open() && self.job.is_none() && self.edit.is_none() {
                for p in &mut self.tabs[self.active].panes {
                    if p.machine.is_none()
                        && p.places.is_none()
                        && !p.loading
                        && fs::metadata(&p.path).and_then(|s| s.modified()).ok() != p.stamp
                    {
                        p.load(&self.bus);
                        self.thumbs.clear()
                    }
                }
            }
        }
        if self.services.is_some()
            || self.mounting.is_some()
            || self.releasing
            || self
                .tabs
                .iter()
                .any(|t| t.panes.iter().any(|p| p.machine.is_some()))
        {
            if self.services.is_some() {
                self.desktop_events(u)
            } else {
                let ctx = glib::MainContext::default();
                for _ in 0..12 {
                    if !ctx.iteration(false) {
                        break;
                    }
                }
            }
            self.request_login(u);
            self.watch.min(
                now + Duration::from_millis(
                    if self.services.is_none() && self.mounting.is_none() && !self.releasing {
                        350
                    } else {
                        32
                    },
                ),
            )
        } else {
            self.watch
        }
    }
    fn input(&mut self, u: &mut Ui, event: Input) {
        self.handle(u, event)
    }
    fn draw(&mut self, u: &Ui, c: &mut Canvas, _: usize, _: bool) {
        if !u.max {
            self.extra.size = (c.w, c.h)
        }
        let t = now_us();
        self.paint(u, c);
        if env::var_os("OX_TRACE").is_some() {
            if self.settings_open() {
                eprintln!(
                    "tab=Configuración category={} rows={}",
                    self.settings.category,
                    self.options_list().len()
                )
            }
            if let Some(page) = &self.panels.page {
                eprintln!(
                    "panel={} items={} current={}",
                    page.title,
                    page.rows.len(),
                    page.index
                )
            }
            eprintln!(
                "tabs={} panes={} rows={} selected={} tree={} locations={:?} msg={} pc={}",
                self.tabs.len(),
                self.tabs[self.active].panes.len(),
                self.p().rows.len(),
                self.p().selected.len(),
                self.extra.tree,
                self.p()
                    .places
                    .as_ref()
                    .map(|v| (&v.key, v.items.len(), &v.note)),
                self.status,
                self.p().machine.is_some()
            )
        }

        if self.bench {
            if !self.first {
                self.first = true;
                eprintln!("Zero first frame at {t} us")
            }
            if !self.listed && !self.p().loading {
                self.listed = true;
                eprintln!("Zero first listing at {t} us")
            }
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or("/".into()));
    let mut params = env::args_os().skip(1).peekable();
    let mut page = None;
    let mut manager = false;
    let mut chooser = false;
    let mut flags = true;
    let mut paths = vec![];
    let defaults: settings::Options = workspace::read("options.json");
    let mut split = defaults.split;
    let mut select = false;
    let mut restore = false;
    while let Some(arg) = params.next() {
        if flags {
            match arg.to_str() {
                Some("-V") => {
                    println!("openxplorer-zero {}", env!("CARGO_PKG_VERSION"));
                    return Ok(());
                }
                Some("--diagnose" | "--check") => {
                    let theme = ox_core::browser::icon_theme::detect_system_icon_theme();
                    let wayland = env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "unset".into());
                    let has = |bin: &str| {
                        Command::new("which")
                            .arg(bin)
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status()
                            .is_ok_and(|s| s.success())
                    };
                    println!("openxplorer-zero {}", env!("CARGO_PKG_VERSION"));
                    println!("wayland_display={wayland}");
                    println!("icon_theme={theme}");
                    println!(
                        "tools: ffmpeg={} tar={} 7z={} rsvg-convert={} wl-copy={}",
                        has("ffmpeg"),
                        has("tar"),
                        has("7z"),
                        has("rsvg-convert"),
                        has("wl-copy")
                    );
                    return Ok(());
                }
                Some("--") => {
                    flags = false;
                    continue;
                }
                Some("--help" | "-h") => {
                    println!(
                        "OpenXplorer Zero [--split | --restore | --select] [RUTA …]\n  --settings       Preferencias\n  --file-manager   Atender FileManager1 en la sesión\n  --chooser        Atender FileChooser en la sesión"
                    );
                    return Ok(());
                }
                Some("--version") => {
                    println!("OpenXplorer Zero {}", env!("CARGO_PKG_VERSION"));
                    return Ok(());
                }
                Some("--file-manager") => {
                    manager = true;
                    continue;
                }
                Some("--chooser") => {
                    chooser = true;
                    continue;
                }
                Some("--new-window") => continue,
                Some("--select") => {
                    select = true;
                    continue;
                }
                Some("--split") => {
                    split = true;
                    continue;
                }
                Some("--restore") => {
                    restore = true;
                    continue;
                }
                Some("--settings") => {
                    page = Some("settings".to_string());
                    continue;
                }
                Some("--full") => continue,
                Some("--panel") => {
                    page = Some(
                        params
                            .next()
                            .ok_or("Falta panel")?
                            .into_string()
                            .map_err(|_| "Panel inválido")?,
                    );
                    continue;
                }
                _ => {}
            }
        }
        paths.push(arg)
    }
    if select && paths.is_empty() {
        return Err("Falta la ruta de --select".into());
    }
    let auto = ox_core::browser::profile::Marker::Restore.enabled(&config());
    let resume =
        restore || (auto && paths.is_empty() && env::var_os("OPENXPLORER_START").is_none());
    if paths.is_empty() {
        paths.push(env::var_os("OPENXPLORER_START").unwrap_or_else(|| {
            if defaults.startup_pc {
                computer::PC.into()
            } else if defaults.home_quick {
                "ox:home".into()
            } else {
                home.clone().into()
            }
        }))
    }
    let mut folders: Vec<(PathBuf, Vec<PathBuf>)> = vec![];
    let mut remote = None;
    for arg in paths {
        if arg == "ox:home" || arg == "home:" {
            if defaults.home_quick {
                remote = Some(places::HOME.into());
            }
            folders.push((home.clone(), vec![]));
            continue;
        }
        if arg == "network:" {
            remote = Some("network:///".into());
            continue;
        }
        if arg == "ox:settings" {
            page = Some("settings".into());
            continue;
        }
        if arg
            .to_str()
            .is_some_and(|a| matches!(a, "pc:" | "ox:pc" | "computer:///" | "computer://"))
        {
            folders.push((computer::PC.into(), vec![]));
            continue;
        }
        let f = gio::File::for_commandline_arg(&arg);
        if let Some(path) = f.path() {
            let item = select || !path.is_dir();
            let dir = if item {
                path.parent().ok_or("Ruta inválida")?
            } else {
                &path
            }
            .canonicalize()?;
            let name = if item {
                path.file_name().map(PathBuf::from)
            } else {
                None
            };
            if let Some(n) = name.as_ref() {
                if let Some((_, v)) = folders.iter_mut().find(|(p, _)| *p == dir) {
                    v.push(n.clone());
                    continue;
                }
            }
            folders.push((dir, name.into_iter().collect()))
        } else {
            remote = Some(f.uri().to_string())
        }
    }
    if folders.is_empty() {
        folders.push((home.clone(), vec![]))
    }
    let mut model = Browser::new(home, folders[0].0.clone())?;
    model.sync_watcher();
    model.extra.session = auto;
    model.read_view();
    for (i, (dir, names)) in folders.into_iter().enumerate() {
        if i != 0 {
            if split && i % 2 == 1 {
                let mut p = Pane::new(dir);
                p.apply_view();
                p.load(&model.bus);
                model.tabs.last_mut().unwrap().panes.push(p)
            } else {
                model.tabs.push(Tab::new(dir, &model.bus))
            }
        }
        let p = model.tabs.last_mut().unwrap().panes.last_mut().unwrap();
        p.reveal_names = names;
        if p.reveal_names
            .iter()
            .any(|n| n.as_os_str().as_encoded_bytes().starts_with(b"."))
        {
            p.hidden = true;
            p.load(&model.bus)
        }
    }
    if split && model.tabs.last().unwrap().panes.len() == 1 {
        let mut p = Pane::new(model.tabs.last().unwrap().panes[0].path.clone());
        p.load(&model.bus);
        model.tabs.last_mut().unwrap().panes.push(p)
    }
    let size = if resume {
        model.restore_session().unwrap_or((1080, 620))
    } else {
        (1080, 620)
    };
    if let Some(uri) = remote {
        model.location(uri)
    }
    if manager || chooser {
        model.services = Some(desktop::Services::connect(manager, chooser)?)
    }
    model.panels.pending = page;
    let preview = env::var("ZERO_SNAPSHOT")
        .ok()
        .map(|p| (Instant::now() + Duration::from_millis(600), p));
    randy_wayland::run(
        model,
        Options {
            title: "OpenXplorer Zero",
            id: "openxplorer-zero",
            size,
            min: (640, 400),
            fixed: false,
            bench: None,
            preview,
        },
    )
}
