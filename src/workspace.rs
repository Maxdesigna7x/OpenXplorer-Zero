// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub use ox_core::browser::profile::{Choices, Layout, Session};
#[derive(Default)]
pub struct Extra {
    pub session: bool,
    pub size: (i32, i32),
    pub closed: Vec<Layout>,
    pub tab_drag: Option<usize>,
    pub tree: bool,
    pub nodes: HashMap<PathBuf, Vec<PathBuf>>,
    pub tree_scroll: usize,
    pub tree_items: usize,

    pub saved: Vec<(PathBuf, String)>,
    pub video: bool,
    pub band: Option<(i32, i32, usize)>,
    pub boxes: bool,
    pub hide_ext: bool,
    pub contrast: bool,
    pub text: Option<(PathBuf, Option<Vec<String>>)>,
    pub columns: u8,
    pub root: PathBuf,
    pub drop_dir: PathBuf,
    pub drop_action: DropAction,
    pub grid_gap: i32,
    pub grid_padding: i32,
    pub corner_radius: i32,
    pub folder_color: usize,
    pub side_width: i32,
    pub details_width: i32,
    pub resize_drag: Option<u8>,
    pub compress_submenu: bool,
    pub text_char_xs: Vec<(usize, i32)>,
    pub text_drag: Option<Edit>,
    pub pin_rects: Vec<(usize, Rect)>,
    pub pin_drag: Option<(usize, i32, i32)>,
    pub pin_drop_idx: Option<usize>,
    pub sidebar_rects: Vec<(Rect, PathBuf, bool)>,
    pub ctx_target: Option<context_menu::ContextTarget>,
    pub ctx_entries: Vec<context_menu::MenuEntry>,
    pub slider_rects: Vec<(u8, Rect, Rect, i32, i32)>,
    pub slider_drag: Option<(u8, Rect, i32, i32)>,
    pub theme_icons: HashMap<(usize, u8), Option<image::RgbaImage>>,
}
impl Tab {
    pub fn layout(&self) -> Layout {
        let mut s = Layout {
            focus: self.focus,
            ..Default::default()
        };
        for p in &self.panes {
            s.paths.push(p.path.clone());
            let v = p.visit();
            s.locations.push(v.restorable().then_some(v));
            s.groups.push(p.grouped);
            s.views.push(p.view);
            s.hidden.push(p.hidden);
            s.sorting.push((p.sort, p.rev));
            s.selections.push(
                p.selected
                    .iter()
                    .take(256)
                    .filter_map(|i| p.rows.get(*i))
                    .map(|v| v.name.clone())
                    .collect(),
            );
            s.scrolls.push(p.scroll);
            s.searches.push(p.query.clone())
        }
        s
    }
    pub fn restore(s: Layout, b: &Bus) -> Option<Self> {
        let mut panes = vec![];
        for (i, path) in s.paths.into_iter().take(2).enumerate() {
            if !path.is_absolute() && path != Path::new(computer::PC) {
                continue;
            }
            let mut p = Pane::new(path);
            p.grouped = s.groups.get(i).copied().unwrap_or_default();
            p.view = s.views.get(i).copied().unwrap_or_default();
            p.hidden = s.hidden.get(i).copied().unwrap_or_default();
            if let Some(&(col, rev)) = s.sorting.get(i) {
                p.sort = col;
                p.rev = rev
            }
            p.reveal_names = s.selections.get(i).cloned().unwrap_or_default();
            p.restore_scroll = s.scrolls.get(i).copied();
            p.query = s.searches.get(i).cloned().unwrap_or_default();
            p.load(b);
            panes.push(p)
        }
        if panes.is_empty() {
            return None;
        }
        Some(Tab {
            settings: false,
            origin: false,
            focus: s.focus.min(panes.len() - 1),
            panes,
        })
    }
}
pub fn save<T: serde::Serialize>(file: &str, value: &T) -> io::Result<()> {
    ox_core::browser::profile::save(&config().join(file), value)
}
pub fn read<T: serde::de::DeserializeOwned + Default>(file: &str) -> T {
    ox_core::browser::profile::read(&config().join(file))
}
impl Browser {
    pub fn save_session(&mut self) -> io::Result<()> {
        let s = Session {
            tabs: self
                .tabs
                .iter()
                .filter(|t| !t.settings || self.tabs.len() == 1)
                .map(Tab::layout)
                .collect(),
            active: {
                let i = if self.settings_open() {
                    self.settings_origin()
                } else {
                    self.active
                };
                self.tabs[..i].iter().filter(|t| !t.settings).count()
            },
            details: self.details,
            zoom: self.zoom,
            size: self.extra.size,
            tree: self.extra.tree,
        };
        save("session.json", &s)
    }
    fn restore_locations(&mut self, tab: usize, locations: Vec<Option<places::Visit>>) {
        let active = self.active;
        self.active = tab;
        let focus = self.tabs[tab].focus;
        for (k, loc) in locations
            .into_iter()
            .take(self.tabs[tab].panes.len())
            .enumerate()
        {
            self.tabs[tab].focus = k;
            match loc.filter(|v| v.restorable()) {
                Some(places::Visit::Location(key)) => self.location(key),
                Some(places::Visit::Archive(key, prefix)) => self.browse(key, prefix),
                _ => (),
            }
        }
        self.tabs[tab].focus = focus;
        self.active = active;
    }
    pub fn restore_session(&mut self) -> Option<(i32, i32)> {
        let s: Session = read("session.json");
        let mut tabs = vec![];
        let mut views = vec![];
        for mut layout in s.tabs.into_iter().take(64) {
            let saved = std::mem::take(&mut layout.locations);
            if let Some(t) = Tab::restore(layout, &self.bus) {
                if t.panes.len() == saved.len() {
                    views.push((tabs.len(), saved))
                }
                tabs.push(t)
            }
        }
        if tabs.is_empty() {
            return None;
        }
        self.tabs = tabs;
        self.active = s.active.min(self.tabs.len() - 1);
        for (i, saved) in views {
            self.restore_locations(i, saved)
        }
        self.details = s.details;
        self.zoom = s.zoom.clamp(-1, 14);
        self.extra.tree = false;
        if s.tree {
            self.toggle_tree()
        }
        Some((s.size.0.clamp(640, 4096), s.size.1.clamp(400, 2160)))
    }
    pub fn remember_tab(&mut self, i: usize) {
        if self.extra.closed.len() >= 24 {
            self.extra.closed.remove(0);
        }
        self.extra.closed.push(self.tabs[i].layout())
    }
    pub fn reopen(&mut self, duplicate: bool) {
        let s = if duplicate {
            Some(self.tabs[self.active].layout())
        } else {
            self.extra.closed.pop()
        };
        if let Some(mut layout) = s {
            let saved = std::mem::take(&mut layout.locations);
            let Some(t) = Tab::restore(layout, &self.bus) else {
                return;
            };
            self.active += 1;
            self.tabs.insert(self.active, t);
            self.restore_locations(self.active, saved)
        }
    }
    pub fn expand(&mut self, path: PathBuf) {
        if self.extra.nodes.remove(&path).is_some() {
            return;
        }
        self.extra.nodes.insert(path.clone(), vec![]);
        let b = self.bus.clone();
        let h = self.p().hidden;
        thread::spawn(move || {
            let folders = ox_core::browser::listing::subfolders(&path, h);
            b.send(Msg::Tree(path, folders))
        });
    }
    pub fn toggle_tree(&mut self) {
        self.extra.tree = !self.extra.tree;
        self.extra.tree_scroll = 0;
        if self.extra.tree {
            self.extra.nodes.clear();
            let base = if self.p().path.starts_with(&self.home) {
                self.home.clone()
            } else {
                self.p().path.clone()
            };
            self.extra.root = base.clone();
            self.expand(base)
        }
    }
    pub fn save_search(&mut self) {
        let x = (self.p().path.clone(), self.p().query.clone());
        if x.1.is_empty() {
            self.status = "Primero realiza una búsqueda".into();
            return;
        }
        let mut saved: Vec<(PathBuf, String)> = read("searches.json");
        saved.retain(|v| v != &x);
        saved.insert(0, x);
        saved.truncate(50);
        self.status = match save("searches.json", &saved) {
            Ok(()) => "Búsqueda guardada".into(),
            Err(e) => e.to_string(),
        }
    }
    pub fn saved_searches(&mut self) {
        self.pm().place_request();
        self.extra.saved = read("searches.json");
        self.pm().archive = None;
        let items = self
            .extra
            .saved
            .iter()
            .map(|(p, q)| places::Place {
                name: q.clone(),
                note: p.display().to_string(),
                dir: false,
                uri: String::new(),
            })
            .collect();
        self.pm().places = Some(Locations {
            key: "Búsquedas guardadas".into(),
            items,
            selected: 0,
            scroll: 0,
            note: "Intro para repetir la búsqueda".into(),
        })
    }
    pub fn typeahead(&mut self, text: &str) -> bool {
        let p = self.pm();
        let mut consumed = false;
        for ch in text.chars() {
            let rows = ox_core::browser::typeahead::Rows {
                count: p.rows.len() as u32,
                current: (!p.selected.is_empty()).then_some(p.lead as u32),
                name_at: |i: u32| p.rows[i as usize].name.to_string_lossy(),
            };
            let now = Duration::from_micros(now_us() as u64);
            let hit = if ch == '\u{8}' {
                p.prefix.backspace(&rows, now)
            } else {
                p.prefix.push(&ch.to_string(), &rows, now)
            };
            if let Some(hit) = hit {
                consumed = true;
                if let Some(i) = hit.row {
                    p.select(i as usize, false, false);
                    p.reveal(i as usize)
                }
            }
        }
        if consumed {
            self.status = format!("Seleccionar · {}", p.prefix.prefix())
        }
        consumed
    }
    pub fn selection_band(&mut self, u: &Ui) {
        let Some((x, y, k)) = self.extra.band else {
            return;
        };
        let pr = self.pane_rect(u.width, u.height, k);
        let x1 = x.clamp(pr.0, pr.0 + pr.2 - 1);
        let y1 = y.clamp(pr.1, pr.1 + pr.3 - 1);
        let x2 = u.cursor.0.clamp(pr.0, pr.0 + pr.2 - 1);
        let y2 = u.cursor.1.clamp(pr.1, pr.1 + pr.3 - 1);
        let selected = self
            .hits
            .iter()
            .filter_map(|(r, c)| match c {
                Row(j, i)
                    if *j == k
                        && r.0 <= x1.max(x2)
                        && r.1 <= y1.max(y2)
                        && r.0 + r.2 >= x1.min(x2)
                        && r.1 + r.3 >= y1.min(y2) =>
                {
                    Some(*i)
                }
                _ => None,
            })
            .collect();
        if let Some(p) = self.tabs[self.active].panes.get_mut(k) {
            p.selected = selected
        }
    }
}

impl Pane {
    pub fn apply_view(&mut self) {
        if read::<settings::Options>("options.json").no_views {
            return;
        }
        let prefs: Choices = read("view.json");
        if let Some((v, s, r, h, g)) = prefs.for_path(&self.path) {
            self.view = v;
            self.sort = s;
            self.rev = r;
            self.hidden = h;
            self.grouped = g;
        }
    }
}
impl Browser {
    pub fn read_view(&mut self) {
        let prefs: Choices = read("view.json");
        self.extra.contrast = prefs.contrast;
        self.extra.boxes = prefs.boxes;
        self.extra.hide_ext = prefs.hide_ext;
        self.extra.video = prefs.video;
        self.extra.columns = prefs.columns;
        self.details |= prefs.details;
        self.zoom = prefs.zoom.clamp(-1, 14);
        if prefs.tree {
            self.toggle_tree()
        }
    }
    pub fn write_view(&mut self, folder: bool) {
        let mut prefs: Choices = read("view.json");
        if folder && !self.options.no_views {
            let p = self.p();
            prefs.remember(p.path.clone(), p.view, p.sort, p.rev, p.hidden, p.grouped);
        }
        prefs.contrast = self.extra.contrast;
        prefs.boxes = self.extra.boxes;
        prefs.hide_ext = self.extra.hide_ext;
        prefs.video = self.extra.video;
        prefs.columns = self.extra.columns;
        prefs.details = self.details;
        prefs.zoom = self.zoom;
        prefs.tree = self.extra.tree;
        if let Err(e) = save("view.json", &prefs) {
            self.status = e.to_string()
        }
    }
}
