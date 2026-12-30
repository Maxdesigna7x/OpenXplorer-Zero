// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use ox_core::format::{column_size_text, date_short_time_text, short_size};
include!(concat!(env!("OUT_DIR"), "/sprites.rs"));
fn picture(c: &mut Canvas, r: Rect, rgba: &[u8], w: usize, h: usize, tint: Option<u32>) {
    if w * h == 0 || r.2 <= 0 || r.3 <= 0 {
        return;
    }
    let scale = (r.2 as f64 / w as f64).min(r.3 as f64 / h as f64) * c.k as f64;
    let (dw, dh) = ((w as f64 * scale).round() as i32, (h as f64 * scale).round() as i32);
    if dw <= 0 || dh <= 0 {
        return;
    }
    let left = r.0 * c.k + (r.2 * c.k - dw) / 2;
    let top = r.1 * c.k + (r.3 * c.k - dh) / 2;
    let sx_step = w as f64 / dw as f64;
    let sy_step = h as f64 / dh as f64;
    let down = sx_step > 1.5 || sy_step > 1.5;
    let max_x = (w - 1) as f64;
    let max_y = (h - 1) as f64;
    let sample_bilinear = |fx: f64, fy: f64| -> (f64, f64, f64, f64) {
        let fx = fx.clamp(0.0, max_x);
        let fy = fy.clamp(0.0, max_y);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - x0 as f64;
        let ty = fy - y0 as f64;
        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;
        let p00 = (y0 * w + x0) * 4;
        let p10 = (y0 * w + x1) * 4;
        let p01 = (y1 * w + x0) * 4;
        let p11 = (y1 * w + x1) * 4;
        let a00 = rgba[p00 + 3] as f64;
        let a10 = rgba[p10 + 3] as f64;
        let a01 = rgba[p01 + 3] as f64;
        let a11 = rgba[p11 + 3] as f64;
        let a = a00 * w00 + a10 * w10 + a01 * w01 + a11 * w11;
        if tint.is_some() || a <= 0.5 {
            return (0.0, 0.0, 0.0, a);
        }
        let r = rgba[p00] as f64 * a00 * w00
            + rgba[p10] as f64 * a10 * w10
            + rgba[p01] as f64 * a01 * w01
            + rgba[p11] as f64 * a11 * w11;
        let g = rgba[p00 + 1] as f64 * a00 * w00
            + rgba[p10 + 1] as f64 * a10 * w10
            + rgba[p01 + 1] as f64 * a01 * w01
            + rgba[p11 + 1] as f64 * a11 * w11;
        let b = rgba[p00 + 2] as f64 * a00 * w00
            + rgba[p10 + 2] as f64 * a10 * w10
            + rgba[p01 + 2] as f64 * a01 * w01
            + rgba[p11 + 2] as f64 * a11 * w11;
        (r / a, g / a, b / a, a)
    };
    for j in 0..dh {
        let cy = (j as f64 + 0.5) * sy_step - 0.5;
        for i in 0..dw {
            let cx = (i as f64 + 0.5) * sx_step - 0.5;
            let (rr, gg, bb, aa) = if down {
                let ox = sx_step * 0.25;
                let oy = sy_step * 0.25;
                let s0 = sample_bilinear(cx - ox, cy - oy);
                let s1 = sample_bilinear(cx + ox, cy - oy);
                let s2 = sample_bilinear(cx - ox, cy + oy);
                let s3 = sample_bilinear(cx + ox, cy + oy);
                let a = (s0.3 + s1.3 + s2.3 + s3.3) * 0.25;
                if tint.is_some() || a <= 0.5 {
                    (0.0, 0.0, 0.0, a)
                } else {
                    let sum_a = s0.3 + s1.3 + s2.3 + s3.3;
                    (
                        (s0.0 * s0.3 + s1.0 * s1.3 + s2.0 * s2.3 + s3.0 * s3.3) / sum_a,
                        (s0.1 * s0.3 + s1.1 * s1.3 + s2.1 * s2.3 + s3.1 * s3.3) / sum_a,
                        (s0.2 * s0.3 + s1.2 * s1.3 + s2.2 * s2.3 + s3.2 * s3.3) / sum_a,
                        a,
                    )
                }
            } else {
                sample_bilinear(cx, cy)
            };
            let a = aa.round().clamp(0.0, 255.0) as u32;
            if a == 0 {
                continue;
            }
            let color = tint.unwrap_or_else(|| {
                ((rr.round().clamp(0.0, 255.0) as u32) << 16)
                    | ((gg.round().clamp(0.0, 255.0) as u32) << 8)
                    | (bb.round().clamp(0.0, 255.0) as u32)
            });
            c.dot(left + i, top + j, color, a);
        }
    }
}
fn icon(c: &mut Canvas, name: &str, r: Rect, col: u32) {
    let (pixels, n) = sprite(name);
    picture(
        c,
        r,
        pixels,
        n,
        n,
        (!name.ends_with("-color")).then_some(col),
    )
}
pub fn label(path: &Path) -> String {
    if path == Path::new(computer::PC) {
        return "Este equipo".into();
    }
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
pub fn when(t: i64) -> String {
    date_short_time_text(t.try_into().ok())
}
fn git_branch(dir: &Path) -> Option<String> {
    let mut cur = Some(dir);
    for _ in 0..6 {
        let d = cur?;
        let head = d.join(".git/HEAD");
        if let Ok(s) = fs::read_to_string(&head) {
            let trimmed = s.trim();
            if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
                return Some(branch.to_owned());
            }
            if trimmed.len() >= 7 {
                return Some(trimmed[..7].to_owned());
            }
        }
        cur = d.parent();
    }
    None
}
pub fn when_opt(t: i64, relative: bool) -> String {
    if relative {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let diff = now - t;
        if (0..86_400).contains(&diff) {
            let full = date_short_time_text(t.try_into().ok());
            if let Some((_, time_part)) = full.rsplit_once(' ') {
                return format!("Hoy {time_part}");
            }
            return "Hoy".into();
        } else if (86_400..172_800).contains(&diff) {
            let full = date_short_time_text(t.try_into().ok());
            if let Some((_, time_part)) = full.rsplit_once(' ') {
                return format!("Ayer {time_part}");
            }
            return "Ayer".into();
        }
    }
    when(t)
}
struct Paint<'a, 'b> {
    c: &'a mut Canvas<'b>,
    hits: Vec<(Rect, Cmd)>,
    cursor: (i32, i32),
    fg: u32,
    dim: u32,
    bg: u32,
    surface: u32,
    line: u32,
    hover: u32,
    sel: u32,
    accent: u32,
}
impl Paint<'_, '_> {
    fn hit(&mut self, r: Rect, cmd: Cmd, active: bool) {
        if active || r.has(self.cursor.0, self.cursor.1) {
            self.c
                .rounded(r, 4, if active { self.sel } else { self.hover })
        }
        self.hits.push((r, cmd));
    }
    fn button(&mut self, r: Rect, n: &str, s: &str, cmd: Cmd, active: bool) {
        self.hit(r, cmd, active);
        let (x, y) = r.mid();
        let x = if s.is_empty() { x - 8 } else { r.0 + 9 };
        icon(self.c, n, Rect(x, y - 8, 16, 16), self.fg);
        self.c
            .left(Rect(x + 26, r.1, r.2 - 37, r.3), s, 13, self.fg)
    }
    fn sep(&mut self, x: i32, y: i32, w: i32) {
        self.c.rect(Rect(x, y, w, 1), self.line)
    }
}
#[allow(clippy::too_many_arguments)]
fn draw_editable_text(
    d: &mut Paint,
    r: Rect,
    style: i32,
    fg: u32,
    light: bool,
    contrast: bool,
    value: &str,
    preedit: &str,
    sel: &mut ox_core::browser::text_edit::TextSelection,
    char_xs: &mut Vec<(usize, i32)>,
    masked: bool,
) {
    sel.clamp(value);
    char_xs.clear();
    let display: String;
    let (sel_x0, sel_x1, caret_x) = if masked {
        let total_chars = value.chars().count();
        display = "•".repeat(total_chars);
        let bullet_len = '•'.len_utf8();
        let mut char_idx = 0usize;
        for (byte_idx, _) in value.char_indices() {
            let px = d.c.width(&display[..char_idx * bullet_len], style);
            char_xs.push((byte_idx, r.0 + px));
            char_idx += 1;
        }
        let end_px = d.c.width(&display, style);
        char_xs.push((value.len(), r.0 + end_px));
        let (s0, s1) = sel.range();
        let c0 = value[..s0].chars().count();
        let c1 = value[..s1].chars().count();
        let cc = value[..sel.caret].chars().count();
        (
            d.c.width(&display[..c0 * bullet_len], style),
            d.c.width(&display[..c1 * bullet_len], style),
            d.c.width(&display[..cc * bullet_len], style),
        )
    } else {
        for (byte_idx, _) in value.char_indices() {
            let px = d.c.width(&value[..byte_idx], style);
            char_xs.push((byte_idx, r.0 + px));
        }
        let end_px = d.c.width(value, style);
        char_xs.push((value.len(), r.0 + end_px));
        let (s0, s1) = sel.range();
        let x0 = d.c.width(&value[..s0], style);
        let x1 = d.c.width(&value[..s1], style);
        if !preedit.is_empty() {
            let mut v = value.to_owned();
            if sel.has_selection() {
                v.replace_range(s0..s1, preedit);
                let cx = d.c.width(&v[..s0 + preedit.len()], style);
                display = v;
                (x0, x0, cx)
            } else {
                v.insert_str(sel.caret, preedit);
                let cx = d.c.width(&v[..sel.caret + preedit.len()], style);
                display = v;
                (x0, x1, cx)
            }
        } else {
            let cx = d.c.width(&value[..sel.caret], style);
            display = value.to_owned();
            (x0, x1, cx)
        }
    };
    if sel.has_selection() && sel_x1 > sel_x0 {
        let hx0 = sel_x0.min(r.2);
        let hx1 = sel_x1.min(r.2);
        if hx1 > hx0 {
            let hl = if contrast || light { d.sel } else { 0x1e5384 };
            d.c.rounded(
                Rect(r.0 + hx0, r.1 + 5, (hx1 - hx0).max(2), (r.3 - 10).max(12)),
                3,
                hl,
            );
        }
    }
    d.c.left(r, &display, style, fg);
    let cx = caret_x.clamp(0, (r.2 - 2).max(0));
    d.c.rect(
        Rect(r.0 + cx, r.1 + 6, 2, (r.3 - 12).max(10)),
        d.accent,
    );
}
impl Browser {
    pub fn paint(&mut self, u: &Ui, c: &mut Canvas) {
        if self.preview_network != self.options.network_previews {
            self.preview_network = self.options.network_previews;
            self.thumbs.clear();
            self.extra.text = None;
        }
        self.extra.pin_rects.clear();
        self.extra.sidebar_rects.clear();
        // Calibrated global UI text scale (independent of Ctrl+Scroll grid zoom).
        // 1.045 aligns Zero's 13px base with GTK 4's 11pt (~14.7px) so 110% matches original.
        c.text_scale = (self.text_size_pct() as f32 / 100.0) * 1.045;
        let (w, h) = (c.w, c.h);
        let (bg, top, surface, side, fg, dim, line, hover, sel, accent) = if self.extra.contrast {
            (
                0, 0x090909, 0x101010, 0, 0xffffff, 0xe0e0e0, 0xbfbfbf, 0x003554, 0x004b78,
                0x85edff,
            )
        } else if self.light {
            (
                0xffffff, 0xececec, 0xf5f5f5, 0xf8f8f8, 0x212121, 0x595959, 0xe1e1e1, 0xeceff3,
                0xcbe5ff, 0x0067c0,
            )
        } else {
            (
                0x1b1b1b, 0x111111, 0x161616, 0x141414, 0xeeeeee, 0xababab, 0x363636, 0x2b2b2b,
                0x3e4044, 0x58b4ff,
            )
        };
        let mut d = Paint {
            c,
            hits: vec![],
            cursor: u.cursor,
            fg,
            dim,
            bg,
            surface,
            line,
            hover,
            sel,
            accent,
        };
        d.c.rect(Rect(0, 0, w, h), bg);
        d.c.rect(Rect(0, 0, w, 138), surface);
        d.c.rect(Rect(0, 0, w, 42), top);
        d.hits.push((Rect(0, 0, w, 42), Title));
        let count = self.tabs.len() as i32;
        let tw = ((w - 205) / count).clamp(84, 215);
        let max = ((w - 205) / tw) as usize;
        let start = (self.active + 1).saturating_sub(max);
        let mut x = 9;
        for (i, t) in self.tabs.iter().enumerate().skip(start).take(max) {
            let r = Rect(x, 7, tw, 35);
            d.hit(r, Switch(i), false);
            if i == self.active {
                d.c.rounded(r, 8, surface);
                d.c.rect(Rect(x, 30, tw, 12), surface)
            }
            icon(
                d.c,
                if t.settings {
                    "settings"
                } else if let Some(v) = &t.panes[t.focus].places {
                    match v.key.as_str() {
                        "network:///" => "organization",
                        "recent:///" => "history",
                        "trash:///" => "delete",
                        places::HOME | places::FAVORITES => "home",
                        _ => "folder-color",
                    }
                } else if t.panes[t.focus].machine.is_some() {
                    "laptop"
                } else {
                    "folder-color"
                },
                Rect(x + 14, 16, 17, 17),
                fg,
            );
            d.c.left(
                Rect(x + 41, 7, tw - 73, 35),
                &if t.settings {
                    "Configuración".into()
                } else {
                    t.panes[t.focus].title()
                },
                13,
                fg,
            );
            d.button(
                Rect(x + tw - 32, 11, 24, 26),
                "dismiss",
                "",
                CloseTab(i),
                false,
            );
            x += tw + 2;
        }
        d.button(Rect(x + 4, 9, 34, 30), "add", "", Plus, false);
        for (i, (n, cmd)) in [
            ("subtract", Min),
            (if u.max { "square-multiple" } else { "maximize" }, Max),
            ("dismiss", Close),
        ]
        .into_iter()
        .enumerate()
        {
            d.button(Rect(w - 138 + i as i32 * 46, 1, 45, 40), n, "", cmd, false)
        }
        if self.settings_open() {
            self.paint_settings(&mut d);
            self.overlay(&mut d);
            self.hits = d.hits;
            frame(d.c, u.max);
            return;
        }
        let active_tab = &self.tabs[self.active];
        let p = &active_tab.panes[active_tab.focus];
        let search = (w / 5).clamp(134, 235);
        let field = Rect(218, 49, w - 249 - search, 34);
        for (i, (n, cmd, enabled)) in [
            (
                "arrow-left",
                Back,
                p.places.is_some() || !p.history.is_empty(),
            ),
            ("arrow-right", Next, !p.ahead.is_empty()),
            ("arrow-up", Up, p.places.is_some() || p.machine.is_none()),
            ("arrow-clockwise", Refresh, true),
            (
                "chevron-down",
                History,
                !p.history.is_empty() || !p.ahead.is_empty(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(12 + i as i32 * 40, 49, 35, 34);
            if enabled {
                d.hit(r, cmd, false)
            }
            icon(
                d.c,
                n,
                Rect(r.0 + 9, 58, 16, 16),
                if enabled { fg } else { line },
            );
        }
        let sr = Rect(w - search - 16, 49, search, 34);
        for (r, kind) in [(field, Edit::Path), (sr, Edit::Search)] {
            d.c.rounded(r, 5, line);
            d.c.rounded(r.inset(1), 4, bg);
            d.hits.push((r, Begin(kind)));
            if self.edit == Some(kind) {
                d.c.rect(Rect(r.0 + 3, 81, r.2 - 6, 2), accent)
            }
        }
        icon(
            d.c,
            if let Some(v) = &p.places {
                match v.key.as_str() {
                    "network:///" => "organization",
                    "recent:///" => "history",
                    "trash:///" => "delete",
                    places::HOME | places::FAVORITES => "home",
                    _ => "folder-color",
                }
            } else if p.machine.is_some() {
                "laptop"
            } else {
                "folder-color"
            },
            Rect(231, 58, 17, 17),
            fg,
        );
        if self.edit == Some(Edit::Path) {
            draw_editable_text(
                &mut d,
                Rect(256, 49, field.2 - 76, 34),
                13,
                fg,
                self.light,
                self.extra.contrast,
                &self.value,
                &self.preedit,
                &mut self.text_sel,
                &mut self.extra.text_char_xs,
                false,
            );
        } else if let Some(v) = &p.places {
            d.c.left(Rect(260, 49, field.2 - 76, 34), v.title(), 13, fg)
        } else if p.machine.is_some() {
            d.c.left(Rect(260, 49, field.2 - 76, 34), "Este equipo", 13, fg)
        } else {
            let mut items = vec![];
            let mut room = field.2 - 78;
            for a in p.path.ancestors() {
                let text = if a == self.home && !self.options.full_path {
                    "Inicio".into()
                } else {
                    label(a)
                };
                let len = (d.c.width(&text, 13) + 37).min(room);
                if len < 40 {
                    break;
                }
                items.push((a.to_owned(), text, len));
                room -= len;
                if a == self.home && !self.options.full_path {
                    break;
                }
            }
            let mut xx = 255;
            for (a, text, len) in items.into_iter().rev() {
                icon(d.c, "chevron-right", Rect(xx + 5, 60, 12, 12), dim);
                d.hit(Rect(xx + 23, 52, len - 23, 28), Go(a), false);
                d.c.left(Rect(xx + 29, 49, len - 31, 34), &text, 13, fg);
                xx += len
            }
        }
        d.button(
            Rect(field.0 + field.2 - 34, 51, 30, 30),
            "window-console",
            "",
            Terminal,
            false,
        );
        if self.edit == Some(Edit::Search) {
            draw_editable_text(
                &mut d,
                Rect(sr.0 + 12, 49, search - 50, 34),
                13,
                fg,
                self.light,
                self.extra.contrast,
                &self.value,
                &self.preedit,
                &mut self.text_sel,
                &mut self.extra.text_char_xs,
                false,
            );
        } else {
            let find = if p.places.is_some() && !p.place_filter.is_empty() {
                p.place_filter.clone()
            } else if p.query.is_empty() || p.places.is_some() {
                format!("Buscar en {}", p.title())
            } else {
                p.query.clone()
            };
            d.c.left(Rect(sr.0 + 12, 49, search - 50, 34), &find, 13, dim);
        }
        icon(d.c, "search", Rect(w - 44, 58, 16, 16), dim);
        d.sep(0, 89, w);
        d.sep(0, 137, w);
        if let Some(v) = &p.places {
            d.button(
                Rect(10, 96, 148, 34),
                "arrow-up",
                "Volver",
                PreviousFolder,
                false,
            );
            d.button(
                Rect(162, 96, 155, 34),
                "open",
                if v.key.starts_with("trash:") {
                    "Restaurar"
                } else {
                    "Abrir"
                },
                Open,
                false,
            );
            d.button(
                Rect(320, 96, 154, 34),
                "arrow-clockwise",
                "Actualizar",
                Refresh,
                false,
            );
            if v.key == "network:///" && self.picker.is_none() {
                d.button(
                    Rect(475, 96, if w < 870 { 40 } else { 174 }, 34),
                    "map-network-drive",
                    if w < 870 { "" } else { "Conectar a servidor" },
                    Advanced("connect-address"),
                    false,
                );
                if w >= 870 {
                    d.button(
                        Rect(651, 96, 180, 34),
                        "organization",
                        "Administrar red",
                        Advanced("network"),
                        false,
                    )
                }
            }
            if v.key.starts_with("trash:") && self.picker.is_none() {
                d.button(
                    Rect(475, 96, 38, 34),
                    "more-horizontal",
                    "",
                    Menu(15),
                    false,
                )
            }
        } else if p.machine.is_some() {
            d.button(
                Rect(10, 96, if w < 810 { 168 } else { 202 }, 34),
                "map-network-drive",
                "Conectar unidad",
                Advanced("map-network-location"),
                false,
            );
            d.button(
                Rect(
                    if w < 810 { 180 } else { 215 },
                    96,
                    if w < 810 { 167 } else { 214 },
                    34,
                ),
                "organization",
                "Agregar ubicación",
                Advanced("add-network-location"),
                false,
            );
            d.button(
                Rect(
                    if w < 810 { 355 } else { 438 },
                    96,
                    if w < 810 { 95 } else { 132 },
                    34,
                ),
                "info",
                if w < 810 { "Info" } else { "Propiedades" },
                Advanced("properties"),
                false,
            );
            d.button(
                Rect(if w < 810 { 451 } else { 598 }, 96, 38, 34),
                "more-horizontal",
                "",
                Menu(13),
                false,
            );
        } else {
            d.button(Rect(10, 96, 95, 34), "add", "Nuevo", Menu(1), false);
            icon(d.c, "chevron-down", Rect(85, 107, 13, 13), fg);
            let has = !p.selected.is_empty();
            for (i, (n, cmd)) in [
                ("cut", Cut),
                ("copy", Copy),
                ("clipboard-paste", Paste),
                ("rename", Begin(Edit::Rename)),
                ("share", Advanced("share")),
                ("delete", Begin(Edit::Trash)),
            ]
            .into_iter()
            .enumerate()
            {
                let r = Rect(126 + i as i32 * 39, 96, 34, 34);
                if has || cmd == Paste {
                    d.button(r, n, "", cmd, false)
                } else {
                    icon(d.c, n, r.inset(9), line)
                }
            }
            for x in [116, 365] {
                d.c.rect(Rect(x, 103, 1, 20), line)
            }
            let compact = w < 810;
            for (x, n, s, cmd) in [
                (375, "arrow-sort", "Ordenar", Menu(2)),
                (487, "grid", "Ver", Menu(3)),
            ] {
                let x = if compact && x == 487 { 415 } else { x };
                d.button(
                    Rect(x, 96, if compact { 38 } else { 105 }, 34),
                    n,
                    if compact { "" } else { s },
                    cmd,
                    false,
                );
                if !compact {
                    icon(d.c, "chevron-down", Rect(x + 88, 107, 13, 13), dim)
                }
            }
            d.button(
                Rect(if compact { 455 } else { 598 }, 96, 38, 34),
                "more-horizontal",
                "",
                Menu(4),
                false,
            );
        }
        d.button(
            Rect(w - 142, 96, 36, 34),
            "settings",
            "",
            Advanced("settings"),
            false,
        );
        d.button(
            Rect(w - 105, 96, 97, 34),
            "panel-right",
            "Detalles",
            Details,
            self.details,
        );
        let sw = self.sidebar_width(w);
        let boxes = self.extra.boxes && (!self.options.ctrl_boxes || u.ctrl());
        if sw > 0 && self.extra.tree {
            d.c.rect(Rect(0, 138, sw - 1, h - 168), side);
            d.button(
                Rect(8, 144, sw - 16, 32),
                "back",
                "Árbol de carpetas",
                Tree,
                false,
            );
            d.c.clip = Some(Rect(0, 178, sw - 1, (h - 208).max(1)));
            let mut q = vec![(self.extra.root.as_path(), 0)];
            if self.extra.root != Path::new("/") {
                q.insert(0, (Path::new("/"), 0))
            }
            let mut total = 0;
            while let Some((path, level)) = q.pop() {
                let children = self.extra.nodes.get(path);
                let y = 181 + 30 * (total as i32 - self.extra.tree_scroll as i32);
                if y >= 181 && y < h - 58 {
                    let x = 7 + level.min(7) * 12;
                    d.button(
                        Rect(x, y, 26, 28),
                        if children.is_some() {
                            "chevron-down"
                        } else {
                            "chevron-right"
                        },
                        "",
                        Expand(path.into()),
                        false,
                    );
                    let tr = Rect(x + 27, y, sw - x - 36, 28);
                    d.hit(tr, Go(path.into()), path == p.path);
                    self.extra.sidebar_rects.push((tr, path.to_path_buf(), false));
                    icon(d.c, "folder-color", Rect(x + 31, y + 6, 16, 16), accent);
                    d.c.left(Rect(x + 53, y, (sw - x - 63).max(16), 28), &label(path), 13, fg);
                }
                total += 1;
                if let Some(children) = children {
                    q.extend(children.iter().rev().map(|v| (v.as_path(), level + 1)))
                }
            }
            d.c.clip = None;
            let vis_rows = ((h - 239) / 30).max(1) as usize;
            self.extra.tree_items = total;
            self.extra.tree_scroll = self.extra.tree_scroll.min(total.saturating_sub(vis_rows));
            if total > vis_rows {
                let track_y = 181;
                let track_h = (h - 216).max(32);
                let thumb_h = ((vis_rows as i32 * track_h) / total as i32).clamp(24, track_h);
                let max_s = (total - vis_rows).max(1) as i32;
                let thumb_y =
                    track_y + ((self.extra.tree_scroll as i32 * (track_h - thumb_h)) / max_s);
                d.c.rounded(Rect(sw - 7, track_y, 4, track_h), 2, line);
                d.c.rounded(Rect(sw - 7, thumb_y, 4, thumb_h), 2, dim);
            }
        } else if sw > 0 {
            d.c.rect(Rect(0, 138, sw - 1, h - 168), side);
            d.c.rect(Rect(sw - 1, 138, 1, h - 168), line);
            d.c.clip = Some(Rect(0, 138, sw - 1, (h - 168).max(1)));
            let mut y = 150 - self.side_scroll;
            let mut nav: Vec<(&str, String, Cmd, u32, i32, Option<usize>)> = vec![
                ("home", "Inicio".to_string(), self.home_command(), accent, 0, None),
                ("", "".into(), All, 0, 0, None),
                ("star", "Acceso rápido".into(), Go(self.home.clone()), fg, 0, None),
            ];
            for (path, es, n, color) in standard_dirs(&self.home) {
                nav.push((n, es.into(), Go(path), color, 1, None))
            }
            for (pi, a) in self.pins.iter().enumerate() {
                nav.push(("folder-color", label(a), Go(a.clone()), accent, 1, Some(pi)))
            }
            nav.extend([
                ("", "".into(), All, 0, 0, None),
                ("laptop", "Este equipo".into(), Computer, accent, 0, None),
                ("hard-drive", "Disco local".into(), Go("/".into()), fg, 1, None),
                (
                    "organization",
                    "Red".into(),
                    Location("network:///".into()),
                    accent,
                    0,
                    None,
                ),
                ("", "".into(), All, 0, 0, None),
                (
                    "history",
                    "Recientes".into(),
                    Location("recent:///".into()),
                    dim,
                    0,
                    None,
                ),
                (
                    "delete",
                    "Papelera".into(),
                    Location("trash:///".into()),
                    dim,
                    0,
                    None,
                ),
            ]);
            for (n, text, cmd, col, indent, pin_idx) in nav {
                if n == "history" && self.options.hide_recent {
                    continue;
                }
                if n.is_empty() {
                    if y + 13 >= 138 && y + 13 < h - 30 {
                        d.sep(20, y + 13, sw - 46)
                    }
                    y += 25;
                    continue;
                }
                if y >= 138 && y + 30 <= h - 30 {
                    let x = 28 + indent * 16;
                    let selected = if let Some(v) = &p.places {
                        cmd == Location(v.key.clone()) || (n == "home" && places::is_home(&v.key))
                    } else {
                        cmd == Go(p.path.clone()) || (cmd == Computer && p.machine.is_some())
                    };
                    let pill = Rect(7, y, sw - 20, 31);
                    if let Some(pi) = pin_idx {
                        self.extra.pin_rects.push((pi, pill));
                    }
                    if let Go(ref gp) = cmd {
                        self.extra.sidebar_rects.push((pill, gp.clone(), n == "hard-drive"));
                    }
                    let pill_col = if self.light { sel } else { 0x1e5384 };
                    if selected {
                        d.c.rounded(pill, 10, pill_col);
                        d.hits.push((pill, cmd));
                    } else {
                        d.hit(pill, cmd, false);
                    }
                    if n == "hard-drive" && !self.options.hide_expand_arrows {
                        let expanded = self.extra.nodes.contains_key(Path::new("/"));
                        d.button(
                            Rect(x - 20, y + 6, 18, 18),
                            if expanded {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            },
                            "",
                            Expand(PathBuf::from("/")),
                            false,
                        );
                    }
                    let txt_col = if selected && !self.light { 0xffffff } else { fg };
                    let ico_col = if selected && !self.light { 0xffffff } else { col };
                    icon(d.c, n, Rect(x, y + 8, 16, 16), ico_col);
                    d.c.left(Rect(x + 30, y, sw - x - 57, 31), &text, 13, txt_col);
                    if indent == 1 && n != "hard-drive" {
                        icon(
                            d.c,
                            "pin",
                            Rect(sw - 36, y + 10, 12, 12),
                            if selected && !self.light { 0xffffff } else { dim },
                        )
                    }
                    if n == "hard-drive" && !self.options.hide_expand_arrows {
                        d.c.rect(Rect(74, y + 26, sw - 100, 3), line);
                        {
                            let fill = self.usage;
                            d.c.rect(
                                Rect(74, y + 26, ((sw - 100) as f64 * fill) as i32, 3),
                                if fill > 0.9 { 0xf2523c } else { accent },
                            );
                        }
                    }
                }
                y += 32;
                if n == "hard-drive"
                    && let Some(root_children) = self.extra.nodes.get(Path::new("/"))
                {
                    let mut stack: Vec<(&Path, i32)> = root_children
                        .iter()
                        .rev()
                        .map(|c| (c.as_path(), 2))
                        .collect();
                    let mut shown = 0usize;
                    while let Some((cp, lvl)) = stack.pop() {
                        if shown >= 60 {
                            break;
                        }
                        shown += 1;
                        let kids = self.extra.nodes.get(cp);
                        if y >= 138 && y + 28 <= h - 30 {
                            let tx = 20 + lvl * 14;
                            let sel_node = p.places.is_none() && p.machine.is_none() && cp == p.path;
                            let nr = Rect(7, y, sw - 20, 28);
                            self.extra.sidebar_rects.push((nr, cp.to_path_buf(), false));
                            if sel_node {
                                d.c.rounded(nr, 8, if self.light { sel } else { 0x1e5384 });
                                d.hits.push((nr, Go(cp.to_path_buf())));
                            } else {
                                d.hit(nr, Go(cp.to_path_buf()), false);
                            }
                            d.button(
                                Rect(tx - 16, y + 4, 18, 20),
                                if kids.is_some() {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                "",
                                Expand(cp.to_path_buf()),
                                false,
                            );
                            icon(d.c, "folder-color", Rect(tx + 4, y + 6, 16, 16), accent);
                            d.c.left(
                                Rect(tx + 25, y, (sw - tx - 32).max(20), 28),
                                &label(cp),
                                13,
                                if sel_node && !self.light { 0xffffff } else { fg },
                            );
                        }
                        y += 29;
                        if let Some(kids) = kids {
                            stack.extend(kids.iter().rev().map(|c| (c.as_path(), lvl + 1)));
                        }
                    }
                }
            }
            if self.extra.pin_drag.is_some()
                && let Some(slot) = self.extra.pin_drop_idx
                && !self.extra.pin_rects.is_empty()
            {
                let iy = if let Some((_, r)) = self.extra.pin_rects.get(slot) {
                    r.1 - 1
                } else {
                    let (_, last_r) = self.extra.pin_rects[self.extra.pin_rects.len() - 1];
                    last_r.1 + last_r.3
                };
                if iy >= 138 && iy <= h - 32 {
                    d.c.rounded(Rect(14, iy, sw - 34, 3), 2, accent);
                    d.c.rounded(Rect(10, iy - 2, 7, 7), 3, accent);
                }
            }
            d.c.clip = None;
            let content_h = (y + self.side_scroll - 150).max(0) + 16;
            let vis_h = (h - 168).max(1);
            let max_scroll = (content_h - vis_h).max(0);
            if self.side_scroll > max_scroll {
                self.side_scroll = max_scroll;
            }
            if content_h > vis_h {
                let track_y = 142;
                let track_h = (vis_h - 8).max(32);
                let thumb_h = ((vis_h * track_h) / content_h).clamp(24, track_h);
                let thumb_y = track_y + (self.side_scroll * (track_h - thumb_h)) / max_scroll.max(1);
                d.c.rounded(Rect(sw - 7, track_y, 4, track_h), 2, line);
                d.c.rounded(Rect(sw - 7, thumb_y, 4, thumb_h), 2, dim);
            }
        }
        let focus = self.tabs[self.active].focus;
        let count = self.tabs[self.active].panes.len() as i32;
        let side_w = if self.details && self.p().places.is_none() && w - sw > count * 315 + 225 {
            if self.extra.details_width > 0 {
                self.extra.details_width.min(w - sw - count * 280).max(200)
            } else {
                246
            }
        } else {
            0
        };
        let pw = (w - sw - side_w) / count;
        let mut needs = Vec::new();
        for (k, p) in self.tabs[self.active].panes.iter_mut().enumerate() {
            let x = sw + k as i32 * pw;
            let grid = p.view == View::Grid;
            d.hits.push((Rect(x, 138, pw, h - 168), Empty(k)));
            if count == 2 {
                d.c.rect(Rect(x, 138, 1, h - 168), line);
                if k == focus {
                    d.c.rect(Rect(x, 138, pw, 2), accent)
                }
            }
            if let Some(v) = &mut p.places {
                if places::is_home(&v.key) {
                    let folded = self.options.home_fold;
                    let width = (pw - 28) / 3;
                    for (i, (name, ico, cmd, on)) in [
                        (
                            "Acceso rápido",
                            if folded {
                                "chevron-right"
                            } else {
                                "chevron-down"
                            },
                            Setting("home-fold"),
                            false,
                        ),
                        (
                            "Recientes",
                            "history",
                            Location(places::HOME.into()),
                            v.key == places::HOME,
                        ),
                        (
                            "Favoritos",
                            "star",
                            Location(places::FAVORITES.into()),
                            v.key == places::FAVORITES,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        d.button(
                            Rect(x + 12 + i as i32 * width, 148, width - 4, 34),
                            ico,
                            if width < 106 { "" } else { name },
                            cmd,
                            on,
                        )
                    }
                    d.sep(x + 12, 191, pw - 24);
                    p.page = ((h - 236) / 46).max(1) as usize;
                    v.scroll = v.scroll.min(v.items.len().saturating_sub(p.page));
                    for (i, item) in v.items.iter().enumerate().skip(v.scroll).take(p.page) {
                        let y = 199 + (i - v.scroll) as i32 * 46;
                        d.hit(Rect(x + 12, y, pw - 24, 44), Choose(k, i), v.selected == i);
                        icon(
                            d.c,
                            if item.dir {
                                "folder-color"
                            } else {
                                "document-color"
                            },
                            Rect(x + 24, y + 8, 28, 28),
                            fg,
                        );
                        d.c.left(Rect(x + 64, y + 1, pw - 86, 22), &item.name, 13, fg);
                        d.c.left(Rect(x + 64, y + 22, pw - 86, 19), &item.note, 12, dim);
                    }
                    if v.items.len() < p.page && v.items.iter().all(|r| r.dir) {
                        d.c.left(
                            Rect(x + 20, 202 + v.items.len() as i32 * 46, pw - 40, 32),
                            &v.note,
                            13,
                            dim,
                        )
                    }
                    continue;
                }
                if v.key == "network:///" {
                    let cols = ((pw - 20) / 240).max(1) as usize;
                    let page = ((h - 244) / 70).max(1) as usize;
                    p.stride = cols;
                    p.page = page;
                    v.scroll = (v.scroll / cols)
                        .min(v.items.len().div_ceil(cols).saturating_sub(page))
                        * cols;
                    let width = (pw - 20) / cols as i32;
                    d.c.left(
                        Rect(x + 20, 144, pw - 36, 30),
                        "Red · Equipos y ubicaciones",
                        15,
                        accent,
                    );
                    d.c.left(Rect(x+20,174,pw-36,30),"Si no aparece el servidor, usa Conectar a servidor con su dirección SMB o SFTP.",12,dim);
                    d.sep(x + 10, 206, pw - 20);
                    for (i, r) in v.items.iter().enumerate().skip(v.scroll).take(cols * page) {
                        let l = x + 10 + (i % cols) as i32 * width;
                        let y = 214 + ((i - v.scroll) / cols) as i32 * 70;
                        d.hit(Rect(l, y, width - 5, 64), Choose(k, i), v.selected == i);
                        icon(d.c, "map-network-drive", Rect(l + 10, y + 14, 36, 36), fg);
                        d.c.left(Rect(l + 55, y + 4, width - 68, 28), &r.name, 13, fg);
                        d.c.left(Rect(l + 55, y + 31, width - 68, 25), &r.note, 12, dim);
                    }
                    if v.items.is_empty() {
                        d.c.left(Rect(x + 20, 220, pw - 40, 32), &v.note, 13, dim)
                    }
                    continue;
                }
                let count = ((h - 208) / 34).max(1) as usize;
                v.scroll = v.scroll.min(v.items.len().saturating_sub(count));
                let half = if pw < 440 { pw - 20 } else { pw / 2 };
                d.c.left(Rect(x + 26, 143, half - 35, 32), "Nombre", 13, dim);
                if half < pw - 20 {
                    d.c.left(
                        Rect(x + half, 143, pw - half - 24, 32),
                        if v.key.starts_with("trash:") {
                            "Ubicación original"
                        } else {
                            "Detalles"
                        },
                        13,
                        dim,
                    )
                }
                d.sep(x + 12, 176, pw - 24);
                for (i, r) in v.items.iter().enumerate().skip(v.scroll).take(count) {
                    let y = 180 + (i - v.scroll) as i32 * 34;
                    d.hit(Rect(x + 10, y, pw - 20, 32), Choose(k, i), i == v.selected);
                    icon(
                        d.c,
                        if r.dir {
                            "folder-color"
                        } else {
                            "document-color"
                        },
                        Rect(x + 21, y + 6, 20, 20),
                        fg,
                    );
                    d.c.left(Rect(x + 51, y, half - 58, 32), &r.name, 13, fg);
                    if half < pw - 20 {
                        d.c.left(Rect(x + half, y, pw - half - 28, 32), &r.note, 12, dim);
                    }
                }
                if v.items.is_empty() {
                    d.c.left(Rect(x + 24, 188, pw - 48, 32), &v.note, 13, dim);
                }
                continue;
            }
            if p.machine.is_some() {
                drives(&mut d, p, k, x, pw, h);
                continue;
            }
            let gap = if self.extra.grid_gap > 0 {
                self.extra.grid_gap
            } else if self.options.grid_gap > 0 {
                self.options.grid_gap
            } else {
                10
            };
            let pad = if self.extra.grid_padding > 0 {
                self.extra.grid_padding
            } else if self.options.grid_padding > 0 {
                self.options.grid_padding
            } else {
                12
            };
            let rad = if self.extra.corner_radius > 0 {
                self.extra.corner_radius
            } else if self.options.corner_radius > 0 {
                self.options.corner_radius
            } else {
                10
            };
            let blue_sel = self.options.blue_selection.unwrap_or(true);
            let folder_col_idx = if self.extra.folder_color > 0 {
                self.extra.folder_color
            } else {
                self.options.folder_color
            };
            let compact_sub = if self.options.compact_density { 4 } else { 0 };
            let tiles = p.view == View::Tiles;
            let content = p.view == View::Content;
            let rowh = match p.view {
                View::Grid => 124 + self.zoom * 13 + gap,
                View::Tiles => 64 + gap / 2,
                View::Content => 54,
                View::Compact => (24 + self.zoom.min(6) - compact_sub).max(18),
                View::Details => (32 + self.zoom.min(6) * 2 - compact_sub).max(24),
            };
            let cell_min = if tiles {
                236 + gap
            } else {
                122 + self.zoom * 13 + gap
            };
            let cols = if grid || tiles {
                ((pw - 24) / cell_min).max(1)
            } else {
                1
            } as usize;
            let width = (pw - 24) / cols as i32;
            let start = if grid || tiles || content { 146 } else { 174 };
            let page = ((h - 30 - start) / rowh).max(1) as usize;
            p.stride = cols;
            p.page = page;
            let total = p.rows.len().div_ceil(cols);
            p.scroll = p.scroll.min(total.saturating_sub(page));
            let date_w = if self.options.col_date_w > 0 {
                self.options.col_date_w.clamp(96, 260)
            } else {
                152
            };
            let type_w = if self.options.col_type_w > 0 {
                self.options.col_type_w.clamp(80, 220)
            } else {
                127
            };
            let size_w = if self.options.col_size_w > 0 {
                self.options.col_size_w.clamp(64, 160)
            } else {
                75
            };
            let name_w = if pw >= 660 {
                (pw - date_w - type_w - size_w - 69).max(120)
            } else if pw >= 470 {
                (pw - date_w - size_w - 50).max(120)
            } else {
                (pw - size_w - 42).max(100)
            };
            let mut headers = vec![(22, name_w, Sort::Name, "Nombre")];
            if pw >= 470 && self.extra.columns & 1 == 0 {
                headers.push((22 + name_w, date_w, Sort::Date, "Fecha de modificación"))
            }
            if pw >= 660 && self.extra.columns & 2 == 0 {
                headers.push((22 + name_w + date_w + 16, type_w, Sort::Type, "Tipo"))
            }
            if self.extra.columns & 4 == 0 {
                headers.push((pw - size_w - 12, size_w, Sort::Size, "Tamaño"));
            }
            if !grid && !tiles && !content {
                for (off, sz, col, title) in &headers {
                    d.hit(Rect(x + off, 140, *sz, 28), Order(*col), false);
                    d.c.left(Rect(x + off + 4, 138, *sz - 6, 31), title, 13, dim);
                    if p.sort == *col {
                        icon(
                            d.c,
                            if p.rev { "chevron-down" } else { "chevron-up" },
                            Rect(x + off + sz / 2, 138, 10, 10),
                            dim,
                        )
                    }
                }
                d.sep(x, 169, pw);
            }
            if p.rows.is_empty() {
                let text = if p.loading {
                    "Cargando…"
                } else if !p.error.is_empty() {
                    &p.error
                } else {
                    "Esta carpeta está vacía"
                };
                d.c.center(Rect(x + 10, 195, pw - 20, 40), text, 14, dim)
            }
            for (i, e) in p
                .rows
                .iter()
                .enumerate()
                .skip(p.scroll * cols)
                .take(page * cols)
            {
                let xx = x + 12 + (i % cols) as i32 * width;
                let yy = start + (i / cols - p.scroll) as i32 * rowh;
                let r = if grid {
                    Rect(xx + gap / 2, yy + gap / 2, width - gap, rowh - gap)
                } else {
                    Rect(xx, yy, width, rowh - 2)
                };
                let is_sel = p.selected.contains(&i);
                let is_hov = r.has(u.cursor.0, u.cursor.1);
                if grid {
                    if is_sel {
                        d.c.rounded(
                            r,
                            rad,
                            if blue_sel {
                                if self.light { sel } else { 0x1e5384 }
                            } else {
                                sel
                            },
                        );
                    } else if is_hov {
                        d.c.rounded(r, rad, hover);
                    }
                    d.hits.push((r, Row(k, i)));
                } else {
                    d.hit(r, Row(k, i), is_sel);
                }
                let size = if grid {
                    (r.3 - 42 - pad).min(r.2 - pad * 2).max(40)
                } else {
                    rowh - 14
                };
                let ir = Rect(
                    if grid {
                        r.0 + (r.2 - size) / 2
                    } else {
                        xx + if boxes
                            || (!self.options.ctrl_boxes || u.ctrl())
                                && r.has(u.cursor.0, u.cursor.1)
                                && u.cursor.0 < xx + 18
                        {
                            23
                        } else {
                            13
                        }
                    },
                    if grid { r.1 + pad / 2 + 4 } else { yy + 7 },
                    size,
                    size,
                );
                let path = p.path.join(&e.name);
                let is_ico_or_svg = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("ico") || s.eq_ignore_ascii_case("svg"));
                if !self.options.no_images
                    && grid
                    && (matches!(e.kind, FileKind::Image | FileKind::Video | FileKind::Folder)
                        || is_ico_or_svg)
                {
                    needs.push(path.clone())
                }
                if grid && is_hov && e.kind == FileKind::Video && !self.options.no_images {
                    if self.hover_video_req.as_ref() != Some(&path) {
                        self.hover_video_req = Some(path.clone());
                        self.hover_video = None;
                        let vp = path.clone();
                        let b = self.bus.clone();
                        let net = self.options.network_previews;
                        thread::spawn(move || {
                            if net || !ox_core::browser::network_fs::is_on_network_filesystem(&vp) {
                                if let Some(frames) = video_hover_frames(&vp) {
                                    b.send(Msg::VideoFrames(vp, frames));
                                }
                            }
                        });
                    }
                }
                let hover_frame = if grid && is_hov {
                    self.hover_video
                        .as_ref()
                        .filter(|(vp, _, _)| vp == &path)
                        .and_then(|(_, started, frames)| {
                            let idx = (started.elapsed().as_millis() / 350) as usize % frames.len();
                            frames.get(idx)
                        })
                } else {
                    None
                };
                if !self.options.no_images
                    && let Some(im) = hover_frame.or_else(|| self.thumbs.get(&path).and_then(|v| v.as_ref()))
                {
                    picture(d.c, ir, im, im.width() as usize, im.height() as usize, None)
                } else if e.kind == FileKind::Folder && folder_col_idx > 0 {
                    const PALETTE: [u32; 9] = [
                        0xfac640, 0x3b82f6, 0x22c55e, 0xef4444, 0xf97316, 0xa855f7, 0xf1f5f9,
                        0x64748b, 0x334155,
                    ];
                    let (pixels, n) = sprite("folder-color");
                    picture(
                        d.c,
                        ir,
                        pixels,
                        n,
                        n,
                        Some(PALETTE[folder_col_idx % PALETTE.len()]),
                    )
                } else {
                    let theme_idx = self.options.icon_theme % 4;
                    let themed = if theme_idx > 0 {
                        self.extra
                            .theme_icons
                            .entry((theme_idx, e.kind as u8))
                            .or_insert_with(|| load_theme_icon(theme_idx, e.kind))
                            .as_ref()
                    } else {
                        None
                    };
                    if let Some(im) = themed {
                        picture(d.c, ir, im, im.width() as usize, im.height() as usize, None)
                    } else {
                        icon(d.c, presentation(e.kind).1, ir, accent)
                    }
                }
                if let Ok(sm) = path.symlink_metadata() {
                    if sm.file_type().is_symlink() {
                        let bsz = (size / 3).clamp(12, 18);
                        let br = Rect(ir.0 + 2, ir.1 + ir.3 - bsz - 2, bsz, bsz);
                        d.c.rounded(br, 4, surface);
                        icon(d.c, "arrow-up", br.inset(2), accent);
                    } else if sm.permissions().readonly() && !e.dir {
                        let bsz = (size / 3).clamp(12, 16);
                        let br = Rect(ir.0 + 2, ir.1 + ir.3 - bsz - 2, bsz, bsz);
                        d.c.rounded(br, 4, surface);
                        icon(d.c, "shield-lock", br.inset(2), dim);
                    }
                }
                if boxes
                    || (!self.options.ctrl_boxes || u.ctrl())
                        && (!grid && r.has(u.cursor.0, u.cursor.1) && u.cursor.0 < xx + 18)
                {
                    let check = Rect(xx + 4, yy + rowh / 2 - 7, 14, 14);
                    d.c.rounded(check, 3, dim);
                    d.c.rounded(
                        check.inset(1),
                        2,
                        if p.selected.contains(&i) {
                            accent
                        } else {
                            side
                        },
                    );
                }
                if p.grouped
                    && !grid
                    && p.sort == Sort::Type
                    && (i == 0 || p.rows[i - 1].kind != e.kind)
                {
                    d.c.rect(Rect(xx, yy, width, 1), accent);
                    if pw >= 660 && self.extra.columns & 2 == 0 {
                        d.c.rounded(Rect(x + name_w + 188, yy + 2, 131, rowh - 6), 4, sel)
                    }
                }
                use ox_core::browser::shown_name::{Extensions, shown_name};
                let original = e.name.to_string_lossy();
                let text = shown_name(
                    &original,
                    e.dir,
                    if self.extra.hide_ext {
                        Extensions::Hidden
                    } else {
                        Extensions::Shown
                    },
                );
                if grid {
                    let label_col = if is_sel && !self.light { 0xffffff } else { fg };
                    d.c.center_wrap2(
                        Rect(r.0 + 6, r.1 + r.3 - 38, r.2 - 12, 34),
                        &text,
                        13,
                        label_col,
                    )
                } else if tiles {
                    let label_col = if is_sel && !self.light { 0xffffff } else { fg };
                    let sub_col = if is_sel && !self.light { 0xd8e8fa } else { dim };
                    let tx = r.0 + size + 18;
                    let tw = (r.2 - size - 24).max(40);
                    d.c.left(Rect(tx, r.1 + 8, tw, 22), &text, 113, label_col);
                    let meta = if e.dir {
                        presentation(e.kind).0.to_string()
                    } else {
                        format!("{} · {}", presentation(e.kind).0, short_size(e.bytes))
                    };
                    d.c.left(Rect(tx, r.1 + 30, tw, 20), &meta, 11, sub_col);
                } else if content {
                    let label_col = if is_sel && !self.light { 0xffffff } else { fg };
                    let sub_col = if is_sel && !self.light { 0xd8e8fa } else { dim };
                    let tx = xx + size + 26;
                    let right_w = 210.min(pw / 3);
                    let tw = (pw - size - right_w - 48).max(80);
                    d.c.left(Rect(tx, yy + 6, tw, 22), &text, 113, label_col);
                    d.c.left(Rect(tx, yy + 27, tw, 18), presentation(e.kind).0, 11, sub_col);
                    let rel = self.options.relative_dates.unwrap_or(true);
                    d.c.right(
                        Rect(x + pw - right_w - 18, yy + 6, right_w, 20),
                        &when_opt(e.time, rel),
                        11,
                        sub_col,
                    );
                    if !e.dir {
                        d.c.right(
                            Rect(x + pw - right_w - 18, yy + 27, right_w, 18),
                            &column_size_text(Some(e.bytes)),
                            11,
                            sub_col,
                        );
                    }
                } else {
                    d.c.left(
                        Rect(
                            xx + if boxes { 36 } else { 26 } + size,
                            yy,
                            (name_w - size - 29).max(40),
                            rowh - 2,
                        ),
                        &text,
                        13,
                        fg,
                    );
                    if pw >= 470 && self.extra.columns & 1 == 0 {
                        let rel = self.options.relative_dates.unwrap_or(true);
                        d.c.left(
                            Rect(x + 26 + name_w, yy, date_w, rowh - 2),
                            &when_opt(e.time, rel),
                            13,
                            dim,
                        )
                    }
                    if pw >= 660 && self.extra.columns & 2 == 0 {
                        d.c.left(
                            Rect(x + 26 + name_w + date_w + 16, yy, type_w, rowh - 2),
                            presentation(e.kind).0,
                            12,
                            dim,
                        )
                    }
                    if !e.dir && self.extra.columns & 4 == 0 {
                        d.c.right(
                            Rect(x + pw - size_w - 16, yy, size_w - 6, rowh - 2),
                            &column_size_text(Some(e.bytes)),
                            13,
                            dim,
                        )
                    }
                }
            }
            if total > page {
                let track = h - 34 - start;
                let len = ((track as usize * page / total) as i32).max(28);
                let y = start + ((track - len) as usize * p.scroll / (total - page)) as i32;
                d.c.rounded(Rect(x + pw - 9, y, 5, len), 2, dim);
                d.hits.push((Rect(x + pw - 13, start, 12, track), Bar(k)))
            }
        }
        let active_tab = &self.tabs[self.active];
        let p = &active_tab.panes[active_tab.focus];
        let selected = p.selected.first().and_then(|&i| p.rows.get(i));
        if side_w > 0 {
            let x = w - side_w;
            d.c.rect(Rect(x, 138, 1, h - 168), line);
            d.c.left(Rect(x + 22, 148, 165, 36), "Detalles", 14, fg);
            d.button(Rect(w - 43, 147, 32, 32), "dismiss", "", Details, false);
            d.c.rounded(Rect(x + 20, 196, 206, 150), 7, line);
            d.c.rounded(Rect(x + 21, 197, 204, 148), 6, surface);
            let (name, n) = selected.map_or((label(&p.path), "folder-color"), |e| {
                (label(&e.name), presentation(e.kind).1)
            });
            let path = selected.map(|e| p.path.join(&e.name)).unwrap_or_default();
            if !self.options.no_images && n == "image-color"
                || (n == "video-color" && self.extra.video)
            {
                needs.push(path.clone())
            }
            let preview = self
                .extra
                .text
                .as_ref()
                .filter(|(file, _)| !self.options.no_text && *file == path);
            if selected.is_some_and(|e| matches!(e.kind, FileKind::Text | FileKind::Code))
                && !self.options.no_text
                && preview.is_none()
            {
                needs.push(path.clone())
            }
            if let Some((_, Some(lines))) = preview {
                for (i, s) in lines.iter().enumerate() {
                    d.c.left(Rect(x + 21, 199 + i as i32 * 18, 203, 18), s, 12, fg)
                }
            } else if ((n == "image-color" && !self.options.no_images)
                || (n == "video-color" && self.extra.video))
                && let Some(Some(img)) = self.thumbs.get(&path)
            {
                picture(
                    d.c,
                    Rect(x + 23, 199, 200, 144),
                    img,
                    img.width() as usize,
                    img.height() as usize,
                    None,
                )
            } else {
                icon(d.c, n, Rect(x + 83, 231, 80, 80), accent)
            }
            d.c.left(Rect(x + 21, 357, 206, 30), &name, 216, fg);
            d.c.left(
                Rect(x + 21, 386, 206, 22),
                selected.map_or("Carpeta", |e| presentation(e.kind).0),
                13,
                dim,
            );
            if let Some(e) = selected {
                d.button(Rect(x + 21, 418, 204, 32), "open", "Abrir", Open, true);
                d.hit(Rect(x + 21, 460, 200, 32), Advanced("properties"), false);
                d.c.left(Rect(x + 21, 460, 200, 32), "Propiedades", 113, fg);
                for (i, (k, v)) in [
                    ("Tipo", presentation(e.kind).0.to_string()),
                    ("Tamaño", short_size(e.bytes)),
                    ("Modificado", when(e.time)),
                    (
                        "Ubicación",
                        p.path.strip_prefix(&self.home).map_or_else(
                            |_| p.path.display().to_string(),
                            |p| format!("~/{}", p.display()),
                        ),
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let y = 491 + i as i32 * 23;
                    if y + 26 > h - 30 {
                        break;
                    }
                    d.c.left(Rect(x + 21, y, 77, 26), k, 12, dim);
                    d.c.left(Rect(x + 100, y, 139, 26), v, 12, fg)
                }
            }
        }
        d.c.rect(Rect(0, h - 30, w, 30), bg);
        d.sep(0, h - 30, w);
        let msg = if !self.status.is_empty() {
            self.status.clone()
        } else if let Some(v) = &p.places {
            v.note.clone()
        } else if let Some(pc) = &p.machine {
            let n = pc.visible.len();
            let count = p.selected.len();
            let mut msg = format!("{} {}", n, if n == 1 { "elemento" } else { "elementos" });
            if count > 0 {
                msg.push_str(&format!(
                    "     {} {}",
                    count,
                    if count == 1 {
                        "seleccionado"
                    } else {
                        "seleccionados"
                    }
                ))
            }
            msg
        } else if p.selected.is_empty() {
            format!("{} elementos", p.rows.len())
        } else {
            let total_bytes: u64 = p
                .selected
                .iter()
                .filter_map(|i| p.rows.get(*i))
                .filter(|e| !e.dir)
                .map(|e| e.bytes)
                .sum();
            let size_note = if total_bytes > 0 {
                format!("   {}", short_size(total_bytes))
            } else {
                String::new()
            };
            format!(
                "{} elementos     {}{size_note}{}",
                p.rows.len(),
                if p.selected.len() == 1 {
                    "1 seleccionado".to_string()
                } else {
                    format!("{} seleccionados", p.selected.len())
                },
                git_branch(&p.path)
                    .map(|b| format!("   ·   git: {b}"))
                    .unwrap_or_default(),
            )
        };
        if self.options.show_status_bar.unwrap_or(true) {
            d.c.left(Rect(19, h - 30, w - 175, 30), &msg, 12, dim);
            if let Some(ctx) = &self.job {
                d.button(
                    Rect(w - 144, h - 28, 28, 25),
                    if ctx.cancel.is_paused() {
                        "play"
                    } else {
                        "pause"
                    },
                    "",
                    Pause,
                    false,
                );
                d.button(Rect(w - 111, h - 28, 28, 25), "dismiss", "", Cancel, false)
            }
            d.button(
                Rect(w - 65, h - 27, 26, 24),
                "text-bullet-list-ltr",
                "",
                Mode(View::Details),
                !matches!(p.view, View::Grid),
            );
            d.button(
                Rect(w - 35, h - 27, 26, 24),
                "grid",
                "",
                Mode(View::Grid),
                p.view == View::Grid,
            );
        }
        if let Some(picker) = &self.picker {
            d.c.rect(Rect(0, h - 36, w, 36), surface);
            d.sep(0, h - 36, w);
            let req = &picker.call.request;
            let text = if self.status.is_empty() {
                format!("{} · {}", req.window_title(), picker.call.app_id)
            } else {
                self.status.clone()
            };
            if req.choices.is_empty() {
                d.c.left(Rect(16, h - 34, w - 418, 32), &text, 13, fg);
            } else {
                d.button(
                    Rect(8, h - 32, 140, 28),
                    "settings",
                    "Opciones · F10",
                    ChoicePick,
                    false,
                );
                if w > 590 {
                    d.c.left(Rect(158, h - 34, w - 558, 32), &text, 13, fg);
                }
            }
            if let Some(filter) = picker.filter.and_then(|i| req.filters.get(i)) {
                d.button(
                    Rect(w - 386, h - 32, 133, 28),
                    "chevron-down",
                    &filter.name,
                    FilterPick,
                    false,
                )
            }
            d.button(
                Rect(w - 249, h - 32, 110, 28),
                "dismiss",
                "Cancelar",
                AbortPick,
                false,
            );
            d.button(
                Rect(w - 136, h - 32, 126, 28),
                "open",
                &req.accept_label(),
                Pick,
                true,
            );
        }
        if let Some((x, y, k)) = self.extra.band {
            let pr = self.pane_rect(w, h, k);
            let x1 = x.clamp(pr.0, pr.0 + pr.2 - 1);
            let y1 = y.clamp(pr.1, pr.1 + pr.3 - 1);
            let x2 = u.cursor.0.clamp(pr.0, pr.0 + pr.2 - 1);
            let y2 = u.cursor.1.clamp(pr.1, pr.1 + pr.3 - 1);
            let (l, t) = (x1.min(x2), y1.min(y2));
            let rw = (x2 - x1).abs();
            let rh = (y2 - y1).abs();
            if rw > 0 && rh > 0 {
                for r in [
                    Rect(l, t, rw, 1),
                    Rect(l, t, 1, rh),
                    Rect(l, t + rh, rw, 1),
                    Rect(l + rw, t, 1, rh),
                ] {
                    d.c.rect(r, accent)
                }
            }
        }
        if let Some((_, _, dx, dy)) = self.drag
            && (u.cursor.0 - dx).abs() + (u.cursor.1 - dy).abs() > 9
        {
            let count = self.p().selected.len().max(1);
            let verb = if u.alt() || (u.shift() && u.ctrl()) {
                "Crear enlace"
            } else if u.shift() {
                "Mover aquí"
            } else {
                "Copiar aquí"
            };
            let badge = if count == 1 {
                format!("1 elemento · {verb}")
            } else {
                format!("{count} elementos · {verb}")
            };
            let bw = (d.c.width(&badge, 12) + 24).clamp(110, 240);
            let bx = (u.cursor.0 + 16).min(w - bw - 6).max(4);
            let by = (u.cursor.1 + 16).min(h - 36).max(4);
            let br = Rect(bx, by, bw, 28);
            d.c.rounded(br, 7, accent);
            d.c.rounded(br.inset(1), 6, surface);
            d.c.center(br, &badge, 12, fg);
        }
        self.overlay(&mut d);
        for path in needs {
            if !self.thumbs.contains_key(&path)
                && !self.pending.contains(&path)
                && self
                    .images
                    .try_send((path.clone(), self.options.network_previews))
                    .is_ok()
            {
                self.pending.insert(path);
            }
        }
        self.hits = d.hits;
        frame(d.c, u.max);
    }
    fn overlay(&mut self, d: &mut Paint) {
        let (w, h) = (d.c.w, d.c.h);
        if let Some(page) = &self.panels.page {
            d.hits.clear();
            let count = page.visible(h);
            let width = (w - 52).min(624);
            let offset = if page.folder.is_some() { 42 } else { 0 };
            let height = 106 + offset + count as i32 * 40;
            let x = (w - width) / 2;
            let y = (h - height) / 2;
            let base = Rect(x, y, width, height);
            d.c.rounded(base, 12, d.line);
            d.c.rounded(base.inset(1), 11, d.surface);
            d.c.left(Rect(x + 23, y + 8, width - 84, 44), &page.title, 216, d.fg);
            d.button(
                Rect(x + width - 48, y + 9, 36, 34),
                "dismiss",
                "",
                Cancel,
                false,
            );
            d.sep(x + 16, y + 53, width - 32);
            if let Some(tab) = page.folder {
                let l = (width - 32) / 3;
                for (i, (icon, name)) in [
                    ("settings", "General"),
                    ("grid", "Vista"),
                    ("search", "Buscar"),
                ]
                .into_iter()
                .enumerate()
                {
                    d.button(
                        Rect(x + 16 + l * i as i32, y + 59, l - 4, 32),
                        icon,
                        name,
                        Item(100 + i),
                        i == tab,
                    )
                }
            }
            for (i, row) in page.rows.iter().enumerate().skip(page.scroll).take(count) {
                let top = y + 59 + offset + 40 * (i - page.scroll) as i32;
                let r = Rect(x + 11, top, width - 22, 38);
                if row.active() {
                    d.hit(r, Item(i), i == page.index)
                }
                let half = if row.value.is_empty() {
                    width - 64
                } else {
                    (width * 39 / 100).min(226)
                };
                d.c.left(
                    Rect(x + 24, top, half, 38),
                    &row.name,
                    if row.active() { 113 } else { 13 },
                    d.fg,
                );
                if !row.value.is_empty() {
                    d.c.right(
                        Rect(x + 34 + half, top, width - half - 86, 38),
                        &row.value,
                        13,
                        d.dim,
                    )
                }
                if row.active() {
                    icon(
                        d.c,
                        "chevron-right",
                        Rect(x + width - 39, top + 11, 16, 16),
                        d.accent,
                    )
                }
            }
            let footer = y + height - 43;
            d.sep(x + 16, footer, width - 32);
            if page.folder.is_some() {
                d.c.left(
                    Rect(x + 18, footer, width - 378, 40),
                    "Ctrl+Tab · Cambiar pestaña",
                    12,
                    d.dim,
                );
                for (i, (icon, name, cmd)) in [
                    ("checkmark", "Aceptar", Item(103)),
                    ("dismiss", "Cancelar", Cancel),
                    ("checkmark", "Aplicar", Item(104)),
                ]
                .into_iter()
                .enumerate()
                {
                    d.button(
                        Rect(x + width - 352 + i as i32 * 114, footer + 5, 111, 32),
                        icon,
                        name,
                        cmd,
                        i == 0,
                    )
                }
                return;
            }
            d.c.left(Rect(x + 23, footer, width - 123, 41), &page.hint, 12, d.dim);
            if page.rows.len() > count {
                d.c.right(
                    Rect(x + width - 112, footer, 88, 41),
                    &format!("{} / {}", page.scroll + count, page.rows.len()),
                    12,
                    d.accent,
                )
            }
            return;
        }
        if let Some((kind, x, y)) = self.menu {
            d.hits.clear();
            if matches!(kind, 6 | 7 | 16) && !self.extra.ctx_entries.is_empty() {
                // Unified 1-to-1 Windows 11 / OpenXplorer context menu (Item, Empty, SidebarFolder).
                let show_action_bar = matches!(
                    self.extra.ctx_target,
                    Some(context_menu::ContextTarget::Item { .. })
                );
                let classic_win10 = show_action_bar && self.options.menu_style == 1;
                let compact_bar = show_action_bar && !classic_win10;
                let split_actions = show_action_bar && self.tabs[self.active].panes.len() == 2;
                let mut entries = self.extra.ctx_entries.clone();
                if split_actions {
                    entries.push(context_menu::MenuEntry {
                        icon: "copy",
                        label: "Copiar al otro panel".into(),
                        shortcut: "",
                        submenu: false,
                        separator_before: true,
                        action_id: "copy-other-pane",
                        payload: String::new(),
                    });
                    entries.push(context_menu::MenuEntry {
                        icon: "cut",
                        label: "Mover al otro panel".into(),
                        shortcut: "",
                        submenu: false,
                        separator_before: false,
                        action_id: "move-other-pane",
                        payload: String::new(),
                    });
                }
                if classic_win10 {
                    entries.push(context_menu::MenuEntry {
                        icon: "cut",
                        label: "Cortar".into(),
                        shortcut: "Ctrl+X",
                        submenu: false,
                        separator_before: true,
                        action_id: "cut",
                        payload: String::new(),
                    });
                    entries.push(context_menu::MenuEntry {
                        icon: "copy",
                        label: "Copiar".into(),
                        shortcut: "Ctrl+C",
                        submenu: false,
                        separator_before: false,
                        action_id: "copy",
                        payload: String::new(),
                    });
                    entries.push(context_menu::MenuEntry {
                        icon: "clipboard-paste",
                        label: "Pegar".into(),
                        shortcut: "Ctrl+V",
                        submenu: false,
                        separator_before: false,
                        action_id: "paste",
                        payload: String::new(),
                    });
                    entries.push(context_menu::MenuEntry {
                        icon: "rename",
                        label: "Cambiar nombre".into(),
                        shortcut: "F2",
                        submenu: false,
                        separator_before: false,
                        action_id: "rename",
                        payload: String::new(),
                    });
                    entries.push(context_menu::MenuEntry {
                        icon: "delete",
                        label: "Mover a la Papelera".into(),
                        shortcut: "Supr",
                        submenu: false,
                        separator_before: false,
                        action_id: "trash",
                        payload: String::new(),
                    });
                }
                let mw = 296;
                let sep_h = 9;
                let bar_h = if compact_bar { 56 + sep_h } else { 0 };
                let sep_count = entries.iter().filter(|e| e.separator_before).count() as i32;
                let max_body = (h - bar_h - 28 - sep_count * sep_h).max(entries.len() as i32 * 22);
                let row_h = (max_body / entries.len().max(1) as i32).clamp(24, 32);
                let body_h = entries.len() as i32 * row_h + sep_count * sep_h;
                let total_h = body_h + bar_h + 14;
                let mx = x.min(w - mw - 6).max(4);
                let my = y.min(h - total_h - 6).max(4);
                let box_r = Rect(mx, my, mw, total_h);
                d.c.rounded(box_r, 10, d.line);
                d.c.rounded(box_r.inset(1), 9, d.surface);
                let mut cy = my + 7;
                let mut idx = 0usize;
                let mut compress_y: Option<i32> = None;
                for entry in &entries {
                    if entry.separator_before {
                        d.sep(mx + 12, cy + sep_h / 2, mw - 24);
                        cy += sep_h;
                    }
                    if matches!(entry.action_id, "compress-submenu" | "sidebar-compress") {
                        compress_y = Some(cy);
                    }
                    let rr = Rect(mx + 6, cy, mw - 12, row_h);
                    d.hit(
                        rr,
                        CtxAction(entry.action_id, entry.payload.clone()),
                        self.menu_index == Some(idx),
                    );
                    icon(d.c, entry.icon, Rect(mx + 16, cy + (row_h - 16) / 2, 16, 16), d.fg);
                    d.c.left(Rect(mx + 42, cy, mw - 128, row_h), &entry.label, 13, d.fg);
                    let right_text = if entry.submenu {
                        "▸"
                    } else {
                        entry.shortcut
                    };
                    if !right_text.is_empty() {
                        d.c.right(Rect(mx + mw - 110, cy, 94, row_h), right_text, 11, d.dim);
                    }
                    cy += row_h;
                    idx += 1;
                }
                if compact_bar {
                    d.sep(mx + 12, cy + sep_h / 2, mw - 24);
                    cy += sep_h;
                    let actions: [(&str, &str, Cmd); 5] = [
                        ("cut", "Cortar", Cut),
                        ("copy", "Copiar", Copy),
                        ("clipboard-paste", "Pegar", Paste),
                        ("rename", "Renombrar", Begin(Edit::Rename)),
                        ("delete", "Eliminar", Begin(Edit::Trash)),
                    ];
                    let bw = (mw - 16) / actions.len() as i32;
                    for (j, (ico, title, cmd)) in actions.into_iter().enumerate() {
                        let br = Rect(mx + 8 + j as i32 * bw, cy + 2, bw - 2, 52);
                        d.hit(br, cmd, self.menu_index == Some(idx + j));
                        icon(
                            d.c,
                            ico,
                            Rect(br.0 + (br.2 - 16) / 2, br.1 + 8, 16, 16),
                            d.fg,
                        );
                        d.c.center(Rect(br.0, br.1 + 28, br.2, 20), title, 11, d.dim);
                    }
                }
                // Hover submenu for "Comprimir en ▸"
                if let Some(comp_y) = compress_y {
                    let sub_w = 196;
                    let sub_h = 4 * 32 + 12;
                    let sub_x = if mx + mw + sub_w + 8 <= w {
                        mx + mw + 4
                    } else {
                        (mx - sub_w - 4).max(4)
                    };
                    let sub_y = comp_y.min(h - sub_h - 6).max(4);
                    let sub_r = Rect(sub_x, sub_y, sub_w, sub_h);
                    let over_trigger = Rect(mx + 6, comp_y, mw - 6, row_h).has(d.cursor.0, d.cursor.1);
                    let over_sub = sub_r.has(d.cursor.0, d.cursor.1);
                    if over_trigger || over_sub {
                        d.c.rounded(sub_r, 10, d.line);
                        d.c.rounded(sub_r.inset(1), 9, d.surface);
                        for (si, (ico, name, fmt)) in [
                            ("folder-zip", "Archivo ZIP", "zip"),
                            ("folder-zip", "Archivo TAR (.tar.gz)", "tar"),
                            ("folder-zip", "Archivo 7-Zip (.7z)", "7z"),
                            ("settings", "Opciones adicionales…", "more"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let sy = sub_y + 6 + si as i32 * 32;
                            let sr = Rect(sub_x + 6, sy, sub_w - 12, 32);
                            d.hit(sr, CompressFormat(fmt), false);
                            icon(d.c, ico, Rect(sub_x + 14, sy + 8, 16, 16), d.fg);
                            d.c.left(Rect(sub_x + 38, sy, sub_w - 46, 32), name, 13, d.fg);
                        }
                    }
                }
                return;
            }
            let dyn_items: Vec<(String, Cmd)> = if kind == 1 {
                let mut v: Vec<(String, Cmd)> = vec![
                    ("Carpeta    Ctrl+Mayús+N".into(), Begin(Edit::Folder)),
                    ("Documento de texto".into(), Begin(Edit::File)),
                    ("Enlace web (.desktop)".into(), Begin(Edit::WebLink)),
                    ("Pestaña    Ctrl+T".into(), Plus),
                    ("Ventana    Ctrl+N".into(), NewWindow),
                ];
                if let Some(tpl_dir) = glib::user_special_dir(glib::UserDirectory::Templates)
                    && tpl_dir != self.home
                    && let Ok(rd) = fs::read_dir(&tpl_dir)
                {
                    for entry in rd.flatten().take(8) {
                        let p = entry.path();
                        if p.is_file() {
                            let name = label(&p);
                            if !name.starts_with('.') {
                                v.push((format!("Plantilla · {name}"), FromTemplate(p)));
                            }
                        }
                    }
                }
                v
            } else {
                let static_items: Vec<(&str, Cmd)> = match kind {
                2 => vec![
                    (
                        if self.p().sort == Sort::Name && self.p().rev {
                            "Nombre (Z → A)"
                        } else {
                            "Nombre (A → Z)"
                        },
                        Order(Sort::Name),
                    ),
                    (
                        if self.p().sort == Sort::Date && !self.p().rev {
                            "Fecha (Más antiguo)"
                        } else {
                            "Fecha (Más reciente)"
                        },
                        Order(Sort::Date),
                    ),
                    ("Tipo", Order(Sort::Type)),
                    (
                        if self.p().sort == Sort::Size && !self.p().rev {
                            "Tamaño (Más pequeño)"
                        } else {
                            "Tamaño (Más grande)"
                        },
                        Order(Sort::Size),
                    ),
                ],
                3 => vec![
                    ("Detalles", Mode(View::Details)),
                    ("Compacta", Mode(View::Compact)),
                    ("Mosaicos", Mode(View::Tiles)),
                    ("Contenido", Mode(View::Content)),
                    ("Iconos grandes", Mode(View::Grid)),
                    ("Panel de detalles", Details),
                    ("Árbol de carpetas", Tree),
                    ("Casillas de selección", ToggleBoxes),
                    ("Extensiones de archivo", ToggleExt),
                    ("Separar por tipo", Group),
                    ("Vista previa de vídeos", ToggleVideo),
                    ("Elegir columnas…", Menu(10)),
                    ("Dividir panel    F3", Split),
                    ("Archivos ocultos   Ctrl+H", Hidden),
                ],
                4 => vec![
                    ("Opciones de carpeta", Advanced("folder-options")),
                    ("Configuración    Ctrl+,", Advanced("settings")),
                    ("Más ajustes…", Menu(5)),
                    ("Favoritos", Advanced("favorites")),
                    ("Seleccionar todo    Ctrl+A", All),
                    ("Invertir selección", Inversion),
                    ("Quitar selección", NoneSelected),
                    ("Pestañas y sesión…", Menu(9)),
                    ("Guardar búsqueda", SaveSearch),
                    ("Búsquedas guardadas", SavedSearches),
                    ("Duplicar    Ctrl+D", Duplicate),
                    ("Deshacer    Ctrl+Z", Begin(Edit::Undo)),
                    ("Rehacer    Ctrl+Y", Begin(Edit::Redo)),
                    ("Anclar / quitar carpeta", Pin),
                    ("Abrir en Terminal", Terminal),
                    ("Todas las acciones…", Advanced("context-menu")),
                ],
                5 => vec![
                    ("Cambiar tema", Theme),
                    ("Ver archivos ocultos", Hidden),
                    ("Indexar / detener   Ctrl+Mayús+I", Index),
                    ("Buscar en índice   Ctrl+Mayús+F", Begin(Edit::Indexed)),
                    ("Opciones de carpeta", Advanced("folder-options")),
                    ("Preferencias avanzadas", Advanced("settings")),
                    ("Agregar ubicación de red", Advanced("add-network-location")),
                    ("Opciones del índice", Advanced("search-settings")),
                    ("Conectar unidad de red", Advanced("map-network-location")),
                    ("Atajos del teclado", Advanced("keyboard-shortcuts")),
                    ("Acerca de", Advanced("about")),
                ],
                6 => vec![
                    ("Abrir", Open),
                    ("Cortar    Ctrl+X", Cut),
                    ("Copiar    Ctrl+C", Copy),
                    ("Pegar    Ctrl+V", Paste),
                    ("Copiar ruta", CopyPath),
                    ("Añadir o quitar favorito", Fav),
                    ("Duplicar", Duplicate),
                    ("Cambiar nombre    F2", Begin(Edit::Rename)),
                    ("Comprimir en ZIP", Begin(Edit::Compress)),
                    ("Extraer a carpeta", Begin(Edit::Extract)),
                    ("Mover a la papelera", Begin(Edit::Trash)),
                    ("Propiedades    Alt+Intro", Advanced("properties")),
                    ("Más opciones…", Menu(8)),
                ],
                10 => vec![
                    ("Fecha de modificación", Column(1)),
                    ("Tipo", Column(2)),
                    ("Tamaño", Column(4)),
                    ("Configurar columnas…", Advanced("choose-details")),
                ],
                15 => vec![
                    ("Restaurar elemento", Open),
                    (
                        if self.p().place_filter.is_empty() {
                            "Restaurar todos…"
                        } else {
                            "Restaurar visibles…"
                        },
                        TrashAction(true, false),
                    ),
                    ("Eliminar definitivamente…", TrashAction(false, true)),
                    (
                        if self.p().place_filter.is_empty() {
                            "Vaciar papelera…"
                        } else {
                            "Eliminar visibles…"
                        },
                        TrashAction(true, true),
                    ),
                ],
                14 if self
                    .p()
                    .places
                    .as_ref()
                    .is_some_and(|v| places::is_home(&v.key) || v.key == "recent:///") =>
                {
                    let v = self.p().places.as_ref().unwrap();
                    let fav = workspace::read::<Vec<PathBuf>>("favorites.json");
                    let saved = v
                        .items
                        .get(v.selected)
                        .and_then(|r| gio::File::for_uri(&r.uri).path())
                        .is_some_and(|p| fav.contains(&p));
                    vec![
                        ("Abrir", Open),
                        ("Abrir ubicación del archivo", Advanced("reveal")),
                        (
                            if saved {
                                "Quitar de Favoritos"
                            } else {
                                "Añadir a Favoritos"
                            },
                            Fav,
                        ),
                        ("Copiar ruta", CopyPath),
                        ("Propiedades", Advanced("properties")),
                    ]
                }
                14 => vec![
                    ("Abrir", Open),
                    ("Copiar ruta", CopyPath),
                    ("Volver", Back),
                    ("Actualizar", Refresh),
                ],
                11 => {
                    let mut options = vec![
                        ("Abrir", Open),
                        ("Abrir en otra pestaña", DriveTab),
                        ("Copiar ruta", CopyPath),
                        ("Propiedades    Alt+Intro", Advanced("properties")),
                    ];
                    if let Some(eject) = self
                        .p()
                        .machine
                        .as_ref()
                        .and_then(|pc| pc.drives.get(self.p().lead))
                        .and_then(|d| d.release)
                    {
                        options.push((
                            if eject { "Expulsar…" } else { "Desmontar…" },
                            ReleaseDrive(eject),
                        ))
                    }
                    if self.p().selected.len() == 1
                        && self
                            .p()
                            .files()
                            .first()
                            .is_some_and(|p| self.pins.contains(p))
                    {
                        options.push(("Quitar de acceso rápido", Pin));
                    }
                    options
                }
                12 => {
                    let g = self.p().machine.as_ref().map_or(0, |v| v.group);
                    vec![
                        (
                            "Contraer o expandir grupo",
                            DriveGroup(self.tabs[self.active].focus, g),
                        ),
                        ("Expandir todos", Collapse(false)),
                        ("Contraer todos", Collapse(true)),
                    ]
                }
                13 => vec![
                    ("Actualizar    F5", Refresh),
                    ("Conectar unidad de red", Advanced("map-network-location")),
                    ("Agregar ubicación de red", Advanced("add-network-location")),
                    ("Expandir todos", Collapse(false)),
                    ("Contraer todos", Collapse(true)),
                ],
                9 => vec![
                    ("Duplicar pestaña", CopyTab),
                    ("Reabrir pestaña cerrada", Reopen),
                    ("Mover a la izquierda", TabLeft),
                    ("Mover a la derecha", TabRight),
                    ("Cerrar las demás", OtherTabs),
                    ("Cerrar a la derecha", RightTabs),
                    ("Guardar sesión", SaveSession),
                    ("Restaurar sesión", RestoreSession),
                    (
                        if self.extra.session {
                            "Desactivar restauración"
                        } else {
                            "Restaurar al iniciar"
                        },
                        SessionAuto,
                    ),
                ],
                8 => vec![
                    ("Abrir con…", Advanced("open-with")),
                    ("Versiones anteriores", Advanced("previous-versions")),
                    ("Compartir", Advanced("share")),
                    ("Ver contenido de archivo", Browse),
                    ("Compresión avanzada", Advanced("compress-to")),
                    ("Extracción avanzada", Advanced("extract-all")),
                    ("Crear enlace", Advanced("new-link")),
                    ("Acciones de servicio", Advanced("manage-service-actions")),
                    ("Menú completo", Advanced("context-menu")),
                    ("Vista previa", Advanced("preview-pane")),
                ],
                _ => vec![
                    ("Nueva carpeta", Begin(Edit::Folder)),
                    ("Nuevo archivo", Begin(Edit::File)),
                    ("Pegar", Paste),
                    ("Actualizar    F5", Refresh),
                    ("Abrir en Terminal", Terminal),
                    ("Más opciones…", Menu(8)),
                ],
                };
                static_items
                    .into_iter()
                    .map(|(s, c)| (s.to_owned(), c))
                    .collect()
            };
            let items = dyn_items;
            let mh = 32.min((h - 24) / items.len() as i32);
            let r = Rect(
                x.min(w - 261).max(4),
                y.min(h - 20 - items.len() as i32 * mh).max(4),
                255,
                items.len() as i32 * mh + 12,
            );
            d.c.rounded(r, 9, d.line);
            d.c.rounded(r.inset(1), 8, d.surface);
            for (i, (s, a)) in items.into_iter().enumerate() {
                let yy = r.1 + 6 + i as i32 * mh;
                d.hit(Rect(r.0 + 5, yy, 245, mh), a, self.menu_index == Some(i));
                d.c.left(Rect(r.0 + 18, yy, 230, mh), &s, 13, d.fg)
            }
        }
        let Some(edit) = self.edit else { return };
        let auth_title;
        let title = match edit {
            Edit::Form(field @ ("login" | "domain" | "secret")) => {
                let category = match field {
                    "login" => "Usuario",
                    "domain" => "Dominio",
                    _ => "Contraseña",
                };
                auth_title = format!(
                    "{} · {}",
                    category,
                    self.mounting.as_ref().map_or("", |m| m.name.as_str())
                );
                &auth_title
            }
            Edit::Overwrite => "¿Reemplazar el archivo existente?",
            Edit::Form(key) => panels::form_title(key),
            Edit::DropFiles => match self.extra.drop_action {
                DropAction::Copy => "¿Copiar los archivos aquí?",
                DropAction::Move => "¿Mover los archivos aquí?",
                DropAction::Ask => "¿Crear enlaces simbólicos aquí?",
            },
            Edit::Indexed => "Buscar en el índice de esta carpeta",
            Edit::Restore => "¿Restaurar a su ubicación original?",
            Edit::Folder => "Nueva carpeta",
            Edit::File => "Nuevo documento",
            Edit::Compress => "Comprimir en ZIP",
            Edit::Extract => "Extraer a carpeta",
            Edit::Rename if self.targets.len() > 1 => "Cambiar nombre (varios)",
            Edit::Rename => "Cambiar nombre",
            Edit::WebLink => "Nuevo enlace web (URL)",
            Edit::Delete => "¿Eliminar definitivamente sin papelera?",
            Edit::Trash => "¿Mover a la papelera?",
            Edit::Undo => "¿Deshacer la última operación?",
            Edit::Redo => "¿Rehacer la operación?",
            _ => return,
        };
        d.hits.clear();
        let x = w / 2 - 225;
        let y = h / 2 - 90;
        d.c.rounded(Rect(x - 3, y - 3, 456, 186), 12, d.line);
        d.c.rounded(Rect(x, y, 450, 180), 10, d.surface);
        d.c.left(Rect(x + 22, y + 12, 410, 40), title, 216, d.fg);
        d.c.rounded(Rect(x + 22, y + 62, 406, 38), 5, d.bg);
        if matches!(
            edit,
            Edit::Overwrite
                | Edit::DropFiles
                | Edit::Delete
                | Edit::Trash
                | Edit::Restore
                | Edit::Undo
                | Edit::Redo
        ) {
            d.c.left(Rect(x + 31, y + 62, 389, 38), &self.value, 14, d.fg);
        } else {
            draw_editable_text(
                d,
                Rect(x + 31, y + 62, 389, 38),
                14,
                d.fg,
                self.light,
                self.extra.contrast,
                &self.value,
                &self.preedit,
                &mut self.text_sel,
                &mut self.extra.text_char_xs,
                edit == Edit::Form("secret"),
            );
        }
        for (i, (s, a)) in [
            ("Cancelar", Cancel),
            (
                if edit == Edit::Delete {
                    "Eliminar"
                } else {
                    "Aceptar"
                },
                Confirm,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(x + 148 + i as i32 * 145, y + 125, 135, 34);
            d.hit(r, a, i == 1);
            d.c.center(r, s, 114, if i == 1 { d.accent } else { d.dim })
        }
    }
}

fn frame(c: &mut Canvas, max: bool) {
    if max {
        return;
    }
    for r in [
        Rect(0, 0, c.w, 1),
        Rect(0, c.h - 1, c.w, 1),
        Rect(0, 0, 1, c.h),
        Rect(c.w - 1, 0, 1, c.h),
    ] {
        c.rect(r, 0)
    }
    let radius = 9 * c.k;
    let stride = c.stride();
    for y in 0..radius {
        for x in 0..radius {
            let dist = ((x - radius) as f32 + 0.5).hypot((y - radius) as f32 + 0.5);
            let coverage = (radius as f32 - dist + 0.5).clamp(0., 1.);
            let inside = (radius as f32 - dist + 0.5 - c.k as f32).clamp(0., 1.);
            for row in [y, c.h * c.k - 1 - y] {
                for col in [x, stride - 1 - x] {
                    let pixel = &mut c.p[(row * stride + col) as usize];
                    let alpha = ((coverage * 255.).round() as u32) << 24;
                    *pixel = alpha
                        | (randy_wayland::paint::mix(0, *pixel, (inside * 255.) as u32) & 0xffffff)
                }
            }
        }
    }
}
fn drives(d: &mut Paint, p: &mut Pane, k: usize, x: i32, w: i32, h: i32) {
    let pc = p.machine.as_mut().unwrap();
    let cols = ((w - 20) / 278).max(1) as usize;
    let width = (w - 20) / cols as i32;
    p.stride = cols;
    p.page = ((h - 176) / 38).max(1) as usize;
    pc.visible.clear();
    pc.lines = vec![0; pc.drives.len()];
    let mut groups = Vec::new();
    let mut row = 0;
    for g in [2, 0, 1] {
        let ids: Vec<_> = pc
            .drives
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                (v.group() == g
                    && (p.query.is_empty()
                        || v.name.to_lowercase().contains(&p.query.to_lowercase())))
                .then_some(i)
            })
            .collect();
        if ids.is_empty() {
            continue;
        }
        groups.push((g, row, ids.clone()));
        row += 1;
        if !pc.closed[g] {
            for (n, &i) in ids.iter().enumerate() {
                pc.lines[i] = row + 2 * (n / cols);
                pc.visible.push(i)
            }
            row += 2 * ids.len().div_ceil(cols);
        }
    }
    p.scroll = p.scroll.min(row.saturating_sub(p.page));
    if groups.is_empty() {
        d.c.left(Rect(x + 20, 160, w - 40, 36), "Sin resultados", 14, d.dim);
    }
    for (g, start, ids) in groups {
        let y = 146 + (start as i32 - p.scroll as i32) * 38;
        if y >= 140 && y + 34 < h - 30 {
            d.hit(Rect(x + 8, y, w - 16, 34), DriveGroup(k, g), false);
            icon(
                d.c,
                if pc.closed[g] {
                    "chevron-right"
                } else {
                    "chevron-down"
                },
                Rect(x + 16, y + 9, 16, 16),
                d.dim,
            );
            let label = format!(
                "{} ({})",
                if g == 2 {
                    "Acceso rápido"
                } else if g == 0 {
                    "Dispositivos y unidades"
                } else {
                    "Ubicaciones de red"
                },
                ids.len()
            );
            let size = d.c.width(&label, 14);
            d.c.left(Rect(x + 40, y, w - 58, 34), &label, 14, d.accent);
            if size + 70 < w {
                d.sep(x + 50 + size, y + 17, w - size - 65)
            }
        }
        if pc.closed[g] {
            continue;
        }
        for (n, i) in ids.into_iter().enumerate() {
            let drive = &pc.drives[i];
            let l = x + 10 + (n % cols) as i32 * width;
            let top = y + 38 + (n / cols) as i32 * 76;
            if top < 138 || top + 70 > h - 30 {
                continue;
            }
            d.hit(
                Rect(l, top, width - 5, 70),
                Drive(k, i),
                p.selected.contains(&i),
            );
            icon(
                d.c,
                if drive.pin {
                    "folder-color"
                } else if drive.network {
                    "map-network-drive"
                } else {
                    "hard-drive"
                },
                Rect(l + 10, top + 11, 46, 46),
                d.fg,
            );
            let len = width - 86;
            d.c.left(Rect(l + 68, top + 4, len, 23), &drive.name, 13, d.fg);
            if let Some((size, free)) = drive.space {
                let used = 1. - free as f64 / size as f64;
                d.c.rounded(Rect(l + 68, top + 31, len, 7), 3, d.line);
                let fill = (len as f64 * used) as i32;
                if fill > 0 {
                    d.c.rounded(
                        Rect(l + 68, top + 31, fill, 7),
                        3,
                        if used > 0.9 { 0xf2523c } else { d.accent },
                    )
                }
                d.c.left(
                    Rect(l + 68, top + 40, len, 24),
                    &format!("{} disponibles de {}", short_size(free), short_size(size)),
                    12,
                    d.dim,
                )
            } else {
                d.c.left(
                    Rect(l + 68, top + 30, len, 27),
                    if drive.pin {
                        "Acceso rápido"
                    } else if drive.volume.is_some() {
                        "Conectar unidad"
                    } else if drive.network {
                        "Ubicación de red"
                    } else {
                        &drive.uri
                    },
                    12,
                    d.dim,
                );
            }
        }
    }
}
impl Browser {
    pub fn sidebar_width(&self, w: i32) -> i32 {
        if w < 760 {
            return 0;
        }
        let custom = if self.extra.side_width > 0 {
            self.extra.side_width
        } else {
            self.options.side_width
        };
        if custom > 0 {
            return custom.min(w / 2).max(160);
        }
        match self.options.sidebar % 4 {
            1 => 166,
            2 => 258,
            3 => 0,
            _ if w < 980 => 176,
            _ => 216,
        }
    }
    pub fn pane_rect(&self, w: i32, h: i32, k: usize) -> Rect {
        let sw = self.sidebar_width(w);
        let count = self.tabs[self.active].panes.len().max(1) as i32;
        let side_w = if self.details && self.p().places.is_none() && w - sw > count * 315 + 225 {
            if self.extra.details_width > 0 {
                self.extra.details_width.min(w - sw - count * 280).max(200)
            } else {
                246
            }
        } else {
            0
        };
        let pw = ((w - sw - side_w) / count).max(1);
        Rect(sw + (k as i32).min(count - 1) * pw, 138, pw, (h - 168).max(1))
    }
    fn paint_appearance(&mut self, d: &mut Paint, sw: i32, left: i32, width: i32, h: i32) {
        self.extra.slider_rects.clear();
        let scroll = self.settings.appearance_scroll;
        let clip_rect = Rect(sw + 1, 130, (d.c.w - sw - 1).max(1), (h - 130).max(1));
        d.c.clip = Some(clip_rect);
        let slider_style = settings_views::SliderStyle {
            bg: d.bg,
            surface: d.surface,
            line: d.line,
            fg: d.fg,
            dim: d.dim,
            accent: d.accent,
        };
        let mut y = 136 - scroll;
        let gap = if self.extra.grid_gap > 0 {
            self.extra.grid_gap
        } else if self.options.grid_gap > 0 {
            self.options.grid_gap
        } else {
            10
        };
        let pad = if self.extra.grid_padding > 0 {
            self.extra.grid_padding
        } else if self.options.grid_padding > 0 {
            self.options.grid_padding
        } else {
            12
        };
        let rad = if self.extra.corner_radius > 0 {
            self.extra.corner_radius
        } else if self.options.corner_radius > 0 {
            self.options.corner_radius
        } else {
            10
        };
        let fcol_idx = if self.extra.folder_color > 0 {
            self.extra.folder_color
        } else {
            self.options.folder_color
        };
        let blue_sel = self.options.blue_selection.unwrap_or(true);
        let vis = |top: i32, hh: i32| top + hh > 128 && top < h - 24;

        // 1. Theme cards (System, Light, Dark)
        // 1. Grouped card: Tema (theme cards + text size slider)
        if vis(y, 232) {
            d.c.left(Rect(left, y, width, 24), "Tema", 114, d.fg);
            let card_bg = Rect(left, y + 28, width, 198);
            d.c.rounded(card_bg, 10, d.line);
            d.c.rounded(card_bg.inset(1), 9, d.surface);
            let cw = ((width - 44) / 3).min(196);
            for (idx, (name, is_light, split_half)) in [
                ("Claro", true, false),
                ("Oscuro", false, false),
                ("Alto contraste", false, true),
            ]
            .into_iter()
            .enumerate()
            {
                let cx = left + 14 + idx as i32 * (cw + 8);
                let cy = y + 40;
                let selected = if split_half {
                    self.extra.contrast
                } else {
                    !self.extra.contrast && self.light == is_light
                };
                let preview = Rect(cx, cy, cw, 68);
                d.c.rounded(preview, 8, if selected { d.accent } else { d.line });
                let inner = preview.inset(if selected { 2 } else { 1 });
                let pbg = if split_half {
                    0x090909
                } else if is_light {
                    0xf5f5f5
                } else {
                    0x1c1c1e
                };
                let pside = if split_half {
                    0x000000
                } else if is_light {
                    0xe8e8ec
                } else {
                    0x26262a
                };
                d.c.rounded(inner, 6, pbg);
                d.c.rounded(Rect(inner.0, inner.1, inner.2 / 4, inner.3), 5, pside);
                d.c.rounded(
                    Rect(inner.0 + inner.2 / 4 + 10, inner.1 + 14, inner.2 / 2, 6),
                    3,
                    d.accent,
                );
                d.c.rounded(
                    Rect(inner.0 + inner.2 / 4 + 10, inner.1 + 26, inner.2 / 3, 5),
                    2,
                    d.dim,
                );
                d.c.rounded(
                    Rect(inner.0 + inner.2 / 4 + 10, inner.1 + 36, inner.2 / 2 - 12, 5),
                    2,
                    d.dim,
                );
                let radio = Rect(cx + 2, cy + 76, 14, 14);
                d.c.rounded(radio, 7, if selected { d.accent } else { d.dim });
                d.c.rounded(
                    radio.inset(if selected { 4 } else { 2 }),
                    5,
                    if selected { 0xffffff } else { d.surface },
                );
                d.c.left(Rect(cx + 22, cy + 72, cw - 24, 22), name, 13, d.fg);
                let hit_r = Rect(cx, cy, cw, 96);
                let cmd = if split_half {
                    Contrast
                } else {
                    SetTheme(is_light)
                };
                d.hits.push((hit_r, cmd));
            }
            d.sep(left + 14, y + 148, width - 28);
            let pct = self.text_size_pct() as i32;
            let spec = settings_views::SliderSpec {
                id: 3,
                title: "Tamaño de texto",
                value: pct,
                min: 80,
                max: 200,
                default_val: 100,
                unit: "%",
            };
            let layout = settings_views::slider_layout(left, y + 154, width);
            let dragging = self.extra.slider_drag.is_some_and(|(id, ..)| id == spec.id);
            settings_views::draw_slider_row_inline(d.c, spec, layout, slider_style, dragging);
            if layout.hit_track.1 + layout.hit_track.3 > 130 && layout.hit_track.1 < h {
                self.extra
                    .slider_rects
                    .push((spec.id, layout.track, layout.hit_track, spec.min, spec.max));
                d.hits.push((layout.reset_btn, SetLayout(3, 100)));
            }
        }
        y += 242;

        // 2. Grouped card: Iconos y carpetas (icon themes + folder preview + folder color)
        const PALETTE: [(u32, &str); 9] = [
            (0xfac640, "Amarillo"),
            (0x3b82f6, "Azul"),
            (0x22c55e, "Verde"),
            (0xef4444, "Rojo"),
            (0xf97316, "Naranja"),
            (0xa855f7, "Morado"),
            (0xf1f5f9, "Blanco"),
            (0x64748b, "Gris"),
            (0x334155, "Oscuro"),
        ];
        if vis(y, 286) {
            d.c.left(Rect(left, y, width, 24), "Iconos y carpetas", 114, d.fg);
            let box_r = Rect(left, y + 28, width, 250);
            d.c.rounded(box_r, 10, d.line);
            d.c.rounded(box_r.inset(1), 9, d.surface);
            let cw = ((width - 44) / 4).min(156);
            let cur_theme = self.options.icon_theme % 4;
            for (idx, fcol) in [0x3b82f6u32, 0x4ea1ff, 0xf59e0b, 0x2563eb]
                .into_iter()
                .enumerate()
            {
                let choice = ox_core::browser::icon_theme::ThemeChoice::from_index(idx);
                let installed = ox_core::browser::icon_theme::theme_installed(choice);
                let name = choice.label();
                let sub = if idx == 0 {
                    "Por defecto"
                } else if installed {
                    "Instalado"
                } else {
                    "No instalado"
                };
                let cx = left + 12 + idx as i32 * (cw + 7);
                let cy = y + 38;
                let sel = idx == cur_theme;
                let cr = Rect(cx, cy, cw, 96);
                d.c.rounded(cr, 8, if sel { d.accent } else { d.line });
                d.c.rounded(cr.inset(if sel { 2 } else { 1 }), 6, d.bg);
                let (fp, fn_sz) = sprite("folder-color");
                picture(d.c, Rect(cx + 12, cy + 12, 26, 26), fp, fn_sz, fn_sz, Some(fcol));
                icon(d.c, "document-text-color", Rect(cx + 46, cy + 12, 26, 26), d.fg);
                icon(d.c, "image-color", Rect(cx + 80, cy + 12, 26, 26), d.fg);
                let radio = Rect(cx + 10, cy + 52, 12, 12);
                d.c.rounded(radio, 6, if sel { d.accent } else { d.dim });
                d.c.rounded(
                    radio.inset(if sel { 3 } else { 2 }),
                    4,
                    if sel { 0xffffff } else { d.bg },
                );
                d.c.left(Rect(cx + 28, cy + 48, cw - 34, 20), name, 12, d.fg);
                d.c.left(
                    Rect(cx + 28, cy + 68, cw - 34, 18),
                    sub,
                    10,
                    if installed { d.accent } else { d.dim },
                );
                d.hits.push((cr, SetIconTheme(idx)));
            }
            d.sep(left + 14, y + 144, width - 28);
            let py = y + 150;
            let cur_mode = self.options.folder_preview % 3;
            let bw = 116;
            let btn_area = 3 * bw + 2 * 6 + 24;
            d.c.left(
                Rect(left + 16, py + 8, (width - btn_area - 16).max(160), 26),
                "Previsualización de carpetas",
                113,
                d.fg,
            );
            for (idx, name) in ["2 miniaturas", "Portada única", "Desactivado"]
                .into_iter()
                .enumerate()
            {
                let bx = left + width - 16 - (3 - idx as i32) * (bw + 6);
                let br = Rect(bx, py + 6, bw, 30);
                let sel = idx == cur_mode;
                d.c.rounded(br, 6, if sel { d.accent } else { d.line });
                d.c.rounded(
                    br.inset(1),
                    5,
                    if sel {
                        if self.light { d.sel } else { 0x1e5384 }
                    } else {
                        d.bg
                    },
                );
                d.c.center(
                    br,
                    name,
                    12,
                    if sel && !self.light { 0xffffff } else { d.fg },
                );
                if br.1 + br.3 > 130 && br.1 < h {
                    d.hits.push((br, SetFolderPreview(idx)));
                }
            }
            d.sep(left + 14, y + 196, width - 28);
            let cy_row = y + 202;
            d.c.left(Rect(left + 16, cy_row + 4, 220, 24), "Color de carpetas", 113, d.fg);
            for (i, &(col, _)) in PALETTE.iter().enumerate() {
                let cx = left + 16 + i as i32 * 34;
                let cy = cy_row + 34;
                let cr = Rect(cx, cy, 26, 26);
                let sel = i == fcol_idx % PALETTE.len();
                if sel {
                    d.c.rounded(cr, 13, d.accent);
                    d.c.rounded(cr.inset(2), 11, d.surface);
                    d.c.rounded(cr.inset(4), 9, col);
                } else {
                    d.c.rounded(cr.inset(2), 11, d.line);
                    d.c.rounded(cr.inset(3), 10, col);
                }
                d.hits.push((cr, SetFolderColor(i)));
            }
            d.c.left(
                Rect(left + 16 + 9 * 34 + 8, cy_row + 34, 120, 26),
                PALETTE[fcol_idx % PALETTE.len()].1,
                13,
                d.dim,
            );
        }
        y += 294;

        // 4. Grouped card: Diseño personalizado (Live preview + 3 sliders + Blue selection toggle)
        if vis(y, 412) {
            settings_views::draw_group_header(d.c, Rect(left, y, width, 24), "Diseño personalizado", d.fg);
            let group_y = y + 28;
            let group_h = 376;
            let group_r = Rect(left, group_y, width, group_h);
            d.c.rounded(group_r, 10, d.line);
            d.c.rounded(group_r.inset(1), 9, d.surface);
            d.c.left(Rect(left + 16, group_y + 8, 180, 20), "Vista previa en vivo", 11, d.dim);
            let card_w = (68 + pad).min(96);
            let card_h = (74 + pad / 2).min(88);
            let total_w = card_w * 3 + gap * 2;
            let start_x = left + (width - total_w) / 2;
            let frame_r = Rect(start_x - 18, group_y + 28, total_w + 36, card_h + 12);
            d.c.rounded(frame_r, 10, d.line);
            d.c.rounded(frame_r.inset(1), 9, d.bg);
            let (pixels, n) = sprite("folder-color");
            let tint = (fcol_idx > 0).then_some(PALETTE[fcol_idx % PALETTE.len()].0);
            for (i, name) in ["Documentos", "Fotos", "Notas"].into_iter().enumerate() {
                let cr = Rect(start_x + i as i32 * (card_w + gap), group_y + 34, card_w, card_h);
                if i == 1 {
                    d.c.rounded(
                        cr,
                        rad.min(18),
                        if blue_sel {
                            if self.light { d.sel } else { 0x1e5384 }
                        } else {
                            d.sel
                        },
                    );
                }
                let ico_s = (card_h - 32 - pad / 2).clamp(28, 44);
                picture(
                    d.c,
                    Rect(cr.0 + (cr.2 - ico_s) / 2, cr.1 + 8, ico_s, ico_s),
                    pixels,
                    n,
                    n,
                    tint,
                );
                d.c.center(
                    Rect(cr.0 + 2, cr.1 + cr.3 - 22, cr.2 - 4, 18),
                    name,
                    11,
                    if i == 1 && !self.light { 0xffffff } else { d.fg },
                );
            }
            let mut sy = group_y + 124;
            for (which, title, val, max_v, def_v) in [
                (0u8, "Espaciado de cuadrícula (gap)", gap, 32i32, 10i32),
                (1u8, "Relleno de cuadrícula (padding)", pad, 32i32, 12i32),
                (2u8, "Radio de esquinas (corner radius)", rad, 20i32, 10i32),
            ] {
                d.sep(left + 14, sy, width - 28);
                let spec = settings_views::SliderSpec {
                    id: which,
                    title,
                    value: val,
                    min: 0,
                    max: max_v,
                    default_val: def_v,
                    unit: "px",
                };
                let layout = settings_views::slider_layout(left, sy + 2, width);
                let dragging = self.extra.slider_drag.is_some_and(|(id, ..)| id == which);
                settings_views::draw_slider_row_inline(d.c, spec, layout, slider_style, dragging);
                if layout.hit_track.1 + layout.hit_track.3 > 130 && layout.hit_track.1 < h {
                    self.extra
                        .slider_rects
                        .push((which, layout.track, layout.hit_track, spec.min, spec.max));
                    d.hits.push((layout.reset_btn, SetLayout(which, def_v)));
                }
                sy += 68;
            }
            d.sep(left + 14, sy, width - 28);
            let toggle_r = Rect(left + 2, sy + 2, width - 4, 46);
            d.c.left(
                Rect(left + 16, sy + 2, width - 86, 46),
                "Selección azul de archivos",
                13,
                d.fg,
            );
            let end = left + width - 16;
            d.c.rounded(
                Rect(end - 38, sy + 14, 38, 21),
                11,
                if blue_sel { d.accent } else { d.dim },
            );
            d.c.rounded(
                Rect(end - if blue_sel { 18 } else { 35 }, sy + 17, 15, 15),
                8,
                d.bg,
            );
            if toggle_r.1 + toggle_r.3 > 130 && toggle_r.1 < h {
                d.hits.push((toggle_r, Setting("blue-selection")));
            }
        }
        y += 420;

        // 5. Grouped card: Distribución (compact density, hide arrows, menu style, classic Shift+F10, reset widths)
        let dist_rows: [(&str, Option<bool>, &str, Cmd); 5] = [
            (
                "Vista compacta",
                Some(self.options.compact_density),
                "",
                Setting("compact-density"),
            ),
            (
                "Ocultar flechas de expansión en barra lateral",
                Some(self.options.hide_expand_arrows),
                "",
                Setting("hide-expand-arrows"),
            ),
            (
                "Estilo del menú contextual",
                None,
                if self.options.menu_style == 1 {
                    "Windows 10 clásico"
                } else {
                    "Windows 11 compacto"
                },
                Setting("menu-style"),
            ),
            (
                "Mayús+F10 abre el menú clásico",
                Some(self.options.classic),
                "",
                Setting("classic"),
            ),
            (
                "Restablecer anchos de barra lateral y columnas",
                None,
                "Restablecer",
                Setting("reset-widths"),
            ),
        ];
        let dist_h = dist_rows.len() as i32 * 48 + 4;
        if vis(y, 28 + dist_h) {
            settings_views::draw_group_header(d.c, Rect(left, y, width, 24), "Distribución", d.fg);
            let card_y = y + 28;
            let card_r = Rect(left, card_y, width, dist_h);
            d.c.rounded(card_r, 10, d.line);
            d.c.rounded(card_r.inset(1), 9, d.surface);
            for (idx, (label_s, is_toggle, val_s, cmd)) in dist_rows.into_iter().enumerate() {
                let ry = card_y + 2 + idx as i32 * 48;
                if idx > 0 {
                    d.sep(left + 14, ry, width - 28);
                }
                let rr = Rect(left + 2, ry + 1, width - 4, 46);
                d.c.left(Rect(left + 16, ry + 1, width - 200, 46), label_s, 13, d.fg);
                let end = left + width - 16;
                if let Some(on) = is_toggle {
                    d.c.rounded(
                        Rect(end - 38, ry + 13, 38, 21),
                        11,
                        if on { d.accent } else { d.dim },
                    );
                    d.c.rounded(
                        Rect(end - if on { 18 } else { 35 }, ry + 16, 15, 15),
                        8,
                        d.bg,
                    );
                } else {
                    d.c.right(Rect(end - 180, ry + 1, 162, 46), val_s, 13, d.dim);
                    icon(d.c, "chevron-right", Rect(end - 13, ry + 17, 13, 13), d.dim);
                }
                if rr.1 + rr.3 > 130 && rr.1 < h {
                    d.hits.push((rr, cmd));
                }
            }
        }
        d.c.clip = None;
        // Subtle vertical scrollbar for Appearance
        let content_h = 1280;
        let vis_h = (h - 140).max(1);
        if content_h > vis_h {
            let max_s = (content_h - vis_h).max(1);
            let track_y = 136;
            let track_h = (h - 152).max(40);
            let thumb_h = ((vis_h * track_h) / content_h).clamp(28, track_h);
            let thumb_y = track_y + (scroll.clamp(0, max_s) * (track_h - thumb_h)) / max_s;
            let sx = d.c.w - 8;
            d.c.rounded(Rect(sx, track_y, 4, track_h), 2, d.line);
            d.c.rounded(Rect(sx, thumb_y, 4, thumb_h), 2, d.dim);
        }
    }
    fn paint_settings(&mut self, d: &mut Paint) {
        let (w, h) = (d.c.w, d.c.h);
        let sw = if w < 820 { 208 } else { 256 };
        d.c.rect(Rect(0, 42, w, h - 42), d.bg);
        d.c.rect(Rect(0, 42, sw, h - 42), d.surface);
        d.c.rect(Rect(sw, 42, 1, h - 42), d.line);
        d.c.left(Rect(18, 56, sw - 28, 32), "Configuración", 222, d.fg);
        d.c.left(
            Rect(18, 86, sw - 28, 20),
            "Tu explorador, a tu manera.",
            12,
            d.dim,
        );
        let field = Rect(14, 114, sw - 28, 33);
        d.c.rounded(
            field,
            6,
            if self.settings.searching {
                d.accent
            } else {
                d.line
            },
        );
        d.c.rounded(field.inset(1), 5, d.bg);
        d.hits.push((field, SettingsSearch));
        icon(d.c, "search", Rect(23, 123, 16, 16), d.dim);
        let query = if self.settings.searching {
            format!("{}|", self.settings.query)
        } else if self.settings.query.is_empty() {
            "Buscar ajustes".into()
        } else {
            self.settings.query.clone()
        };
        d.c.left(Rect(47, 114, sw - 68, 33), &query, 13, d.fg);
        let step = ((h - 216) / 8).clamp(26, 40);
        for (i, &(title, symbol, _, ico_col)) in settings::CATEGORIES.iter().enumerate() {
            let y = 160 + i as i32 * step;
            let selected = i == self.settings.category && self.settings.query.is_empty();
            let br = Rect(10, y, sw - 20, step - 2);
            if selected {
                d.c.rounded(br, 7, if self.light { d.sel } else { 0x1e5384 });
                d.hits.push((br, Category(i)));
            } else {
                d.hit(br, Category(i), false);
            }
            let (_, mid_y) = br.mid();
            icon(d.c, symbol, Rect(br.0 + 11, mid_y - 8, 16, 16), ico_col);
            d.c.left(
                Rect(br.0 + 36, br.1, br.2 - 44, br.3),
                title,
                13,
                if selected && !self.light { 0xffffff } else { d.fg },
            );
        }
        d.button(
            Rect(12, h - 44, sw - 24, 32),
            "arrow-left",
            "Volver a archivos",
            Files,
            false,
        );
        let left = sw + ((w - sw - 720) / 2).max(22);
        let width = w - 2 * (left - sw) - sw;
        let (title, _, lead, _) = settings::CATEGORIES[self.settings.category];
        let rows = self.options_list();
        let results = format!("Resultados de configuración ({})", rows.len());
        let searching = !self.settings.query.is_empty();
        d.c.left(
            Rect(left, 62, width, 41),
            if searching { &results } else { title },
            222,
            d.fg,
        );
        d.c.left(
            Rect(left, 100, width, 25),
            if searching {
                "Elige un ajuste para cambiarlo"
            } else {
                lead
            },
            13,
            d.dim,
        );
        if self.settings.category == 1 && !searching {
            self.paint_appearance(d, sw, left, width, h);
            if !self.status.is_empty() {
                d.c.left(Rect(left, h - 30, width, 25), &self.status, 12, d.dim)
            }
            return;
        }

        let count = Self::settings_rows(h);
        self.settings.scroll = self.settings.scroll.min(rows.len().saturating_sub(count));
        if rows.is_empty() {
            d.c.left(
                Rect(left, 150, width, 34),
                "No se encontraron ajustes",
                14,
                d.dim,
            )
        }
        d.c.clip = Some(Rect(sw + 1, 130, (w - sw - 1).max(1), (h - 130).max(1)));
        if !searching && !rows.is_empty() {
            // Grouped container cards with section headers and internal dividers (1-to-1 with original).
            let mut y = 136 - (self.settings.scroll as i32 * 52);
            let mut idx = 0usize;
            while idx < rows.len() {
                let grp = rows[idx].group;
                let start = idx;
                while idx < rows.len() && rows[idx].group == grp {
                    idx += 1;
                }
                let grp_len = idx - start;
                let card_h = grp_len as i32 * 48 + 4;
                if y + 28 + card_h > 130 && y < h {
                    settings_views::draw_group_header(d.c, Rect(left, y, width, 24), grp, d.fg);
                    let card_y = y + 28;
                    let card_r = Rect(left, card_y, width, card_h);
                    d.c.rounded(card_r, 10, d.line);
                    d.c.rounded(card_r.inset(1), 9, d.surface);
                    for (off, i) in (start..idx).enumerate() {
                        let row = &rows[i];
                        let ry = card_y + 2 + off as i32 * 48;
                        if off > 0 {
                            d.sep(left + 14, ry, width - 28);
                        }
                        if self.settings.category == 0 && i == 0 {
                            d.c.left(
                                Rect(left + 16, ry + 1, 230, 46),
                                "Abrir ventanas nuevas en",
                                13,
                                d.fg,
                            );
                            for (ci, (cname, is_pc)) in
                                [("Este equipo", true), ("Inicio", false)]
                                    .into_iter()
                                    .enumerate()
                            {
                                let bw = 132;
                                let bx = left + width - 16 - (2 - ci as i32) * (bw + 8);
                                let br = Rect(bx, ry + 8, bw, 31);
                                let sel = self.options.startup_pc == is_pc;
                                d.c.rounded(br, 6, if sel { d.accent } else { d.line });
                                d.c.rounded(
                                    br.inset(1),
                                    5,
                                    if sel {
                                        if self.light { d.sel } else { 0x1e5384 }
                                    } else {
                                        d.bg
                                    },
                                );
                                let radio = Rect(bx + 10, ry + 18, 12, 12);
                                d.c.rounded(radio, 6, if sel { d.accent } else { d.dim });
                                d.c.rounded(
                                    radio.inset(if sel { 3 } else { 2 }),
                                    4,
                                    if sel { 0xffffff } else { d.bg },
                                );
                                d.c.left(
                                    Rect(bx + 28, ry + 8, bw - 34, 31),
                                    cname,
                                    12,
                                    if sel && !self.light { 0xffffff } else { d.fg },
                                );
                                if br.1 + br.3 > 130 && br.1 < h {
                                    d.hits.push((br, SetStartupPc(is_pc)));
                                }
                            }
                            continue;
                        }
                        let r = Rect(left + 2, ry + 1, width - 4, 46);
                        let active = Some(i) == self.settings.focus;
                        if active || r.has(d.cursor.0, d.cursor.1) {
                            d.c.rounded(
                                r.inset(1),
                                6,
                                if active { d.sel } else { d.hover },
                            );
                        }
                        if r.1 + r.3 > 130 && r.1 < h {
                            d.hits.push((r, OptionRow(i)));
                        }
                        let toggle = matches!(row.value.as_str(), "Activado" | "Desactivado");
                        let right = if toggle { 74 } else { (width / 3).min(206) };
                        d.c.left(
                            Rect(left + 16, ry + 1, width - right - 24, 46),
                            &row.title,
                            13,
                            d.fg,
                        );
                        let end = left + width - 16;
                        if toggle {
                            let on = row.value == "Activado";
                            d.c.rounded(
                                Rect(end - 38, ry + 13, 38, 21),
                                11,
                                if on { d.accent } else { d.dim },
                            );
                            d.c.rounded(
                                Rect(end - if on { 18 } else { 35 }, ry + 16, 15, 15),
                                8,
                                d.bg,
                            );
                        } else {
                            d.c.right(
                                Rect(end - right, ry + 1, right - 18, 46),
                                &row.value,
                                13,
                                d.dim,
                            );
                            icon(d.c, "chevron-right", Rect(end - 13, ry + 17, 13, 13), d.dim)
                        }
                    }
                }
                y += 28 + card_h + 16;
            }
            d.c.clip = None;
            let total_h = (y + self.settings.scroll as i32 * 52) - 136;
            let vis_h = (h - 140).max(1);
            if total_h > vis_h {
                let track_y = 136;
                let track_h = (h - 152).max(40);
                let thumb_h = ((vis_h * track_h) / total_h).clamp(28, track_h);
                let max_scroll = rows.len().saturating_sub(count).max(1) as i32;
                let thumb_y =
                    track_y + (self.settings.scroll as i32 * (track_h - thumb_h)) / max_scroll;
                let sx = d.c.w - 8;
                d.c.rounded(Rect(sx, track_y, 4, track_h), 2, d.line);
                d.c.rounded(Rect(sx, thumb_y, 4, thumb_h), 2, d.dim);
            }
            if !self.status.is_empty() {
                d.c.left(Rect(left, h - 30, width, 25), &self.status, 12, d.dim)
            }
            return;
        }
        for (i, row) in rows
            .iter()
            .enumerate()
            .skip(self.settings.scroll)
            .take(count)
        {
            let y = 139 + 54 * (i - self.settings.scroll) as i32;
            let r = Rect(left, y, width, 49);
            let active = Some(i) == self.settings.focus;
            d.c.rounded(r, 7, if active { d.accent } else { d.line });
            d.c.rounded(
                r.inset(1),
                6,
                if r.has(d.cursor.0, d.cursor.1) {
                    d.hover
                } else {
                    d.surface
                },
            );
            d.hits.push((r, OptionRow(i)));
            let toggle = matches!(row.value.as_str(), "Activado" | "Desactivado");
            let right = if toggle { 74 } else { (width / 3).min(206) };
            d.c.left(
                Rect(
                    left + 15,
                    y + 2,
                    width - right - 22,
                    if searching { 26 } else { 45 },
                ),
                &row.title,
                13,
                d.fg,
            );
            if searching {
                d.c.left(
                    Rect(left + 15, y + 25, width - right - 22, 19),
                    settings::CATEGORIES[row.category].0,
                    11,
                    d.dim,
                )
            }
            let end = left + width - 16;
            if toggle {
                let on = row.value == "Activado";
                d.c.rounded(
                    Rect(end - 38, y + 14, 38, 21),
                    11,
                    if on { d.accent } else { d.dim },
                );
                d.c.rounded(
                    Rect(end - if on { 18 } else { 35 }, y + 17, 15, 15),
                    8,
                    d.bg,
                );
            } else {
                d.c.right(
                    Rect(left + width - right, y, right - 36, 49),
                    &row.value,
                    13,
                    d.dim,
                );
                icon(d.c, "chevron-right", Rect(end - 13, y + 18, 13, 13), d.dim);
            }
        }
        d.c.clip = None;
        if rows.len() > count {
            let len = h - 178;
            let top = self.settings.scroll as i32 * len / rows.len() as i32;
            d.c.rounded(
                Rect(w - 10, 141 + top, 4, len * count as i32 / rows.len() as i32),
                2,
                d.dim,
            );
        }
        if !self.status.is_empty() {
            d.c.left(Rect(left, h - 30, width, 25), &self.status, 12, d.dim)
        }
    }
}
pub fn standard_dirs(home: &Path) -> Vec<(PathBuf, &'static str, &'static str, u32)> {
    let mut out = Vec::new();
    for (en, es, n, color) in [
        ("Desktop", "Escritorio", "desktop", 0x44a7ec),
        ("Downloads", "Descargas", "arrow-download", 0x43c49a),
        ("Documents", "Documentos", "document", 0x5ca8ee),
        ("Pictures", "Imágenes", "image", 0xbe9bee),
        ("Music", "Música", "music-note-2", 0xe88ac3),
        ("Videos", "Vídeos", "video", 0xefb04e),
    ] {
        let standard = match en {
            "Desktop" => glib::UserDirectory::Desktop,
            "Downloads" => glib::UserDirectory::Downloads,
            "Documents" => glib::UserDirectory::Documents,
            "Pictures" => glib::UserDirectory::Pictures,
            "Music" => glib::UserDirectory::Music,
            _ => glib::UserDirectory::Videos,
        };
        let path = glib::user_special_dir(standard)
            .filter(|v| v.is_dir() && v != home)
            .unwrap_or_else(|| home.join(en));
        let path = if path.is_dir() { path } else { home.join(es) };
        out.push((path, es, n, color))
    }
    out
}
fn presentation(kind: FileKind) -> (&'static str, &'static str) {
    match kind {
        FileKind::Folder => ("Carpeta de archivos", "folder-color"),
        FileKind::Image => ("Imagen", "image-color"),
        FileKind::Text => ("Documento de texto", "document-text-color"),
        FileKind::Pdf => ("Documento PDF", "document-color"),
        FileKind::Document => ("Documento", "document-text-color"),
        FileKind::Archive => ("Comprimido", "folder-zip"),
        FileKind::Video => ("Vídeo", "video-color"),
        FileKind::Audio => ("Audio", "headphones-color"),
        FileKind::Code => ("Código", "code-color"),
        FileKind::Sheet => ("Hoja de cálculo", "table-color"),
        FileKind::File => ("Archivo", "document-color"),
    }
}
