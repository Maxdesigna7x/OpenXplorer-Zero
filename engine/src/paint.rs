//! Software rasterizer. Coordinates in logical pixels, pixels in premultiplied ARGB.
use ab_glyph::{Font, FontRef, VariableFont, point};
use std::collections::HashMap;

pub const BG: u32 = 0x181818;
pub const SIDE: u32 = 0x202020;
pub const WHITE: u32 = 0xf5f5f6;
pub const DIM: u32 = 0xa4a4ad;
pub const TEXT: u32 = 0xc9c9ce;
pub const ACCENT: u32 = 0x338ae8;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
impl Rect {
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
    pub fn inset(self, n: i32) -> Self {
        Self(self.0 + n, self.1 + n, self.2 - 2 * n, self.3 - 2 * n)
    }
    pub fn scale(self, k: i32) -> Self {
        Self(self.0 * k, self.1 * k, self.2 * k, self.3 * k)
    }
    pub fn mid(self) -> (i32, i32) {
        (self.0 + self.2 / 2, self.1 + self.3 / 2)
    }
}

#[inline]
pub fn mix(a: u32, b: u32, n: u32) -> u32 {
    let i = 256 - n;
    let rb = ((a & 0xff00ff) * i + (b & 0xff00ff) * n) >> 8;
    let g = ((a & 0xff00) * i + (b & 0xff00) * n) >> 8;
    (((255 * n + (a >> 24) * i).min(65280) >> 8) << 24) | (rb & 0xff00ff) | (g & 0xff00)
}
struct Mask {
    ox: i32,
    oy: i32,
    advance: f32,
    pixels: Vec<(i16, i16, u8)>,
}
pub struct Type {
    faces: [FontRef<'static>; 3],
    cache: HashMap<(char, i32), Mask>,
}
impl Type {
    pub fn new(mono: bool) -> Self {
        let path = std::env::var("ZERO_FONT").unwrap_or_default();
        let bytes = [
            path.as_str(),
            if mono {
                "/usr/share/fonts/Adwaita/AdwaitaMono-Regular.ttf"
            } else {
                "/usr/share/fonts/cantarell/Cantarell-VF.otf"
            },
            if mono {
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
            } else {
                ""
            },
            if mono {
                "/usr/share/fonts/TTF/DejaVuSansMono.ttf"
            } else {
                ""
            },
            "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .expect("Define ZERO_FONT con la ruta de una fuente TrueType");
        // A single shared backing allocation for the three variable font weights.
        let base = FontRef::try_from_slice(bytes.leak()).expect("Fuente no compatible");
        let mut medium = base.clone();
        medium.set_variation(b"wght", 550.);
        let mut bold = base.clone();
        bold.set_variation(b"wght", 680.);
        Self {
            faces: [base, medium, bold],
            cache: HashMap::new(),
        }
    }
    fn get(&mut self, c: char, style: i32, k: i32) -> &Mask {
        let index = (style / 100) as usize;
        let px = (style % 100) * k;
        if self.cache.len() > 4096 {
            self.cache.clear();
        }
        self.cache
            .entry((c, px + index as i32 * 256))
            .or_insert_with(|| {
                let f = &self.faces[index];
                let id = f.glyph_id(c);
                let factor = px as f32 / f.units_per_em().unwrap_or(1000.);
                let adv = f.h_advance_unscaled(id) * factor
                    - if px >= 26 * k { 0.55 * k as f32 } else { 0. };
                let mut mask = Mask {
                    ox: 0,
                    oy: 0,
                    advance: adv,
                    pixels: Vec::new(),
                };
                if let Some(out) = f.outline_glyph(
                    id.with_scale_and_position(f.height_unscaled() * factor, point(0., 0.)),
                ) {
                    let b = out.px_bounds();
                    mask.ox = b.min.x as i32;
                    mask.oy = b.min.y as i32;
                    out.draw(|x, y, a| {
                        if a > 0. {
                            mask.pixels
                                .push((x as i16, y as i16, (a * 255.).round() as u8))
                        }
                    });
                }
                mask
            })
    }
}

pub struct Canvas<'a> {
    pub p: &'a mut [u32],
    pub w: i32,
    pub h: i32,
    pub k: i32,
    pub text_scale: f32,
    pub clip: Option<Rect>,
    pub font: &'a mut Type,
}
impl Canvas<'_> {
    #[inline]
    fn clip_px(&self) -> (i32, i32, i32, i32) {
        let (w, h) = (self.w * self.k, self.h * self.k);
        if let Some(r) = self.clip {
            let s = r.scale(self.k);
            (
                s.0.max(0).min(w),
                s.1.max(0).min(h),
                (s.0 + s.2).max(0).min(w),
                (s.1 + s.3).max(0).min(h),
            )
        } else {
            (0, 0, w, h)
        }
    }
    #[inline]
    fn scaled_style(&self, style: i32) -> i32 {
        if (self.text_scale - 1.0).abs() < 0.01 {
            return style;
        }
        let weight = (style / 100) * 100;
        let base_px = (style % 100).max(8) as f32;
        let px = (base_px * self.text_scale).round().clamp(9.0, 38.0) as i32;
        weight + px
    }
    pub fn stride(&self) -> i32 {
        self.w * self.k
    }
    #[inline]
    pub fn dot(&mut self, x: i32, y: i32, ink: u32, alpha: u32) {
        let (cx0, cy0, cx1, cy1) = self.clip_px();
        if x >= cx0 && y >= cy0 && x < cx1 && y < cy1 {
            let stride = self.stride();
            let d = &mut self.p[(y * stride + x) as usize];
            *d = mix(*d, ink, alpha);
        }
    }
    pub fn rect(&mut self, r: Rect, ink: u32) {
        let Rect(x, y, w, h) = r.scale(self.k);
        let (cx0, cy0, cx1, cy1) = self.clip_px();
        let stride = self.stride();
        let x1 = x.max(cx0);
        let x2 = (x + w).min(cx1);
        if x2 <= x1 {
            return;
        }
        for j in y.max(cy0)..(y + h).min(cy1) {
            self.p[(j * stride + x1) as usize..(j * stride + x2) as usize].fill(ink | 0xff000000);
        }
    }
    pub fn rounded(&mut self, r: Rect, rad: i32, col: u32) {
        let Rect(x, y, w, h) = r.scale(self.k);
        let (cx0, cy0, cx1, cy1) = self.clip_px();
        let stride = self.stride();
        let radius = (rad * self.k).min(w / 2).min(h / 2).max(0);
        for j in y.max(cy0)..(y + h).min(cy1) {
            let dy = radius - (j - y).min(y + h - 1 - j);
            let edge = if dy > 0 {
                radius as f32 - ((radius * radius) as f32 - (dy as f32 - 0.5).powi(2)).sqrt()
            } else {
                0.
            };
            let pad = edge.ceil() as i32;
            let a = (x + pad).max(cx0);
            let b = (x + w - pad).min(cx1);
            if a < b {
                self.p[(j * stride + a) as usize..(j * stride + b) as usize].fill(col | 0xff000000)
            }
            if pad > 0 {
                let coverage = ((pad as f32 - edge) * 256.) as u32;
                self.dot(x + pad - 1, j, col, coverage);
                self.dot(x + w - pad, j, col, coverage)
            }
        }
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thick: f32, col: u32) {
        let (x, y, u, v) = (x0 * self.k, y0 * self.k, x1 * self.k, y1 * self.k);
        let (dx, dy) = ((u - x) as f32, (v - y) as f32);
        let r = thick * self.k as f32 * 0.5 + 0.5;
        let pad = r.ceil() as i32;
        let norm = (dx * dx + dy * dy).max(1.);
        for j in y.min(v) - pad..=y.max(v) + pad {
            for i in x.min(u) - pad..=x.max(u) + pad {
                let (a, b) = ((i - x) as f32, (j - y) as f32);
                let t = ((a * dx + b * dy) / norm).clamp(0., 1.);
                let q = r - ((a - t * dx).powi(2) + (b - t * dy).powi(2)).sqrt();
                if q > 0. {
                    self.dot(i, j, col, (q.min(1.) * 256.) as u32)
                }
            }
        }
    }
    pub fn width(&mut self, s: &str, style: i32) -> i32 {
        let style = self.scaled_style(style);
        (s.chars()
            .take(512)
            .map(|ch| self.font.get(ch, style, self.k).advance)
            .sum::<f32>()
            / self.k as f32)
            .ceil() as i32
    }
    // style = weight index * 100 + font size. align = -1 left, 0 center, 1 right.
    pub fn text(&mut self, r: Rect, s: &str, style: i32, color: u32, align: i32) {
        if s.is_empty() || r.2 < 4 {
            return;
        }
        let style = self.scaled_style(style);
        let stride = self.stride();
        let k = self.k;
        let width = self.width(s, style);
        let clipped = width > r.2;
        let reserve = if clipped {
            self.width("…", style) * k
        } else {
            0
        };
        let (cx0, cy0, cx1, cy1) = self.clip_px();
        let mut pen = (r.0 + (r.2 - width).max(0) * (align + 1) / 2) * k;
        let end = ((r.0 + r.2) * k).min(cx1);
        let baseline = (r.1 + r.3 / 2) * k + ((style % 100) * k * 37 + 50) / 100;
        let mut at = pen as f32;
        for ch in s.chars().take(512) {
            let last = clipped && at + self.font.get(ch, style, k).advance > (end - reserve) as f32;
            let m = self.font.get(if last { '…' } else { ch }, style, k);
            for &(dx, dy, alpha) in &m.pixels {
                let x = pen + m.ox + dx as i32;
                let y = baseline + m.oy + dy as i32;
                if x >= cx0 && x < end && y >= cy0 && y < cy1 {
                    let p = &mut self.p[(y * stride + x) as usize];
                    *p = mix(*p, color, alpha as u32);
                }
            }
            if last {
                break;
            }
            at += m.advance;
            pen = at.round() as i32;
        }
    }
    pub fn left(&mut self, r: Rect, s: &str, style: i32, color: u32) {
        self.text(r, s, style, color, -1)
    }
    pub fn center(&mut self, r: Rect, s: &str, style: i32, color: u32) {
        self.text(r, s, style, color, 0)
    }
    /// Draw a 1px antialiased rounded outline around `r`.
    pub fn outline(&mut self, r: Rect, rad: i32, col: u32) {
        let Rect(x, y, w, h) = r.scale(self.k);
        if w < 2 || h < 2 {
            return;
        }
        let radius = (rad * self.k).min(w / 2).min(h / 2).max(0) as f32;
        let thick = self.k as f32;
        let cx0 = x as f32 + radius;
        let cx1 = (x + w) as f32 - radius;
        let cy0 = y as f32 + radius;
        let cy1 = (y + h) as f32 - radius;
        let pad = (radius + thick + 1.0).ceil() as i32;
        for j in y.max(0)..(y + h).min(self.h * self.k) {
            let py = j as f32 + 0.5;
            let in_top_bot = j < y + pad || j >= y + h - pad;
            let x_start = x.max(0);
            let x_end = (x + w).min(self.stride());
            if !in_top_bot {
                for t in 0..self.k {
                    self.dot(x + t, j, col, 255);
                    self.dot(x + w - 1 - t, j, col, 255);
                }
                continue;
            }
            for i in x_start..x_end {
                let px = i as f32 + 0.5;
                let dx = (cx0 - px).max(0.0).max(px - cx1);
                let dy = (cy0 - py).max(0.0).max(py - cy1);
                let dist = (dx * dx + dy * dy).sqrt() - radius;
                if dist <= 0.5 && dist >= -(thick + 0.5) {
                    let outer = (0.5 - dist).clamp(0.0, 1.0);
                    let inner = (dist + thick + 0.5).clamp(0.0, 1.0);
                    let a = (outer.min(inner) * 255.0).round() as u32;
                    if a > 0 {
                        self.dot(i, j, col, a);
                    }
                }
            }
        }
    }
    /// Centered text wrapped up to 2 lines with ellipsis on the second line.
    pub fn center_wrap2(&mut self, r: Rect, s: &str, style: i32, color: u32) {
        if s.is_empty() || r.2 < 8 {
            return;
        }
        if self.width(s, style) <= r.2 {
            self.center(Rect(r.0, r.1, r.2, r.3 / 2 + 2), s, style, color);
            return;
        }
        let max_px = r.2 as f32 * self.k as f32;
        let scaled = self.scaled_style(style);
        let mut split = 0usize;
        let mut last_break = 0usize;
        let mut acc = 0.0f32;
        for (idx, ch) in s.char_indices() {
            let adv = self.font.get(ch, scaled, self.k).advance;
            if acc + adv > max_px && idx > 0 {
                split = if last_break > 0 { last_break } else { idx };
                break;
            }
            acc += adv;
            if matches!(ch, ' ' | '-' | '_' | '.') {
                last_break = idx + ch.len_utf8();
            }
        }
        if split == 0 {
            self.center(Rect(r.0, r.1, r.2, r.3 / 2 + 2), s, style, color);
            return;
        }
        let first = s[..split].trim_end();
        let rest = s[split..].trim_start();
        let lh = (r.3 / 2).max(14);
        self.center(Rect(r.0, r.1, r.2, lh), first, style, color);
        if !rest.is_empty() {
            self.center(Rect(r.0, r.1 + lh, r.2, lh), rest, style, color);
        }
    }
    pub fn right(&mut self, r: Rect, s: &str, style: i32, color: u32) {
        self.text(r, s, style, color, 1)
    }

    pub fn glyph(
        &mut self,
        x: i32,
        baseline: i32,
        ch: char,
        px: i32,
        ink: u32,
        bold: bool,
        italic: bool,
    ) {
        let k = self.k;
        let step = self.stride();
        let mask = self.font.get(ch, px, k);
        for &(a, b, t) in &mask.pixels {
            let y = mask.oy + b as i32;
            let xx = x * k + mask.ox + a as i32 - if italic { y / 5 } else { 0 };
            let yy = baseline * k + y;
            if xx >= 0 && xx < step && yy >= 0 && yy < self.h * k {
                let i = (yy * step + xx) as usize;
                self.p[i] = mix(self.p[i], ink, t as u32);
                if bold && xx + 1 < step {
                    self.p[i + 1] = mix(self.p[i + 1], ink, t as u32 * 2 / 3);
                }
            }
        }
    }
}
