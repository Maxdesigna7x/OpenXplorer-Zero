// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub use ox_core::browser::{
    listing::{Entry, FileKind, SearchOptions, Sort, View, classify, list, text_preview},
    operation::{Job, Outcome, Report},
    uri,
};
use std::sync::atomic::{AtomicBool, Ordering};
pub fn versions() -> Arc<ox_core::versions::PreviousVersions> {
    Arc::new(ox_core::versions::PreviousVersions::new(
        &glib::user_config_dir().join("winspace"),
    ))
}
pub fn report(r: Report) -> String {
    match r {
        Report::Linked => "Enlace creado".into(),
        Report::Permissions => "Permisos actualizados".into(),
        Report::Created => "Creado".into(),
        Report::Renamed => "Nombre actualizado".into(),
        Report::Compressed(n, k) => format!("{n} comprimidos · {k} omitidos"),
        Report::Extracted(name) => format!("Extraído en {name}"),
        Report::Transfer(r) => {
            let mut text = format!(
                "{} completados · {} omitidos",
                r.done.len(),
                r.skipped.len()
            );
            if r.cancelled {
                text.push_str(" · Cancelado")
            }
            for line in r.errors.iter().chain(&r.recovery) {
                text.push_str(" · ");
                text.push_str(line)
            }
            text
        }
    }
}
pub struct Pane {
    pub prefix: ox_core::browser::typeahead::Controller,
    pub places: Option<Locations>,
    pub archive: Option<(String, String)>,
    pub place_filter: String,
    pub all_places: Option<Vec<places::Place>>,
    pub request: u64,
    pub machine: Option<Box<computer::ComputerView>>,
    pub reveal_names: Vec<PathBuf>,
    pub restore_scroll: Option<usize>,
    pub path: PathBuf,
    pub before_history: Option<places::Visit>,
    pub history: Vec<places::Visit>,
    pub positions: HashMap<PathBuf, (usize, Vec<PathBuf>)>,
    pub ahead: Vec<places::Visit>,
    pub query: String,
    pub hidden: bool,
    pub grouped: bool,
    pub view: View,
    pub sort: Sort,
    pub rev: bool,
    pub rows: Vec<Entry>,
    pub selected: BTreeSet<usize>,
    pub lead: usize,
    pub anchor: usize,
    pub scroll: usize,
    pub stride: usize,
    pub page: usize,
    pub id: u64,
    pub loading: bool,
    pub stop: Arc<AtomicBool>,
    pub stamp: Option<std::time::SystemTime>,
    pub error: String,
}
impl Drop for Pane {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Pane {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            prefix: Default::default(),
            places: None,
            archive: None,
            place_filter: String::new(),
            all_places: None,
            request: 0,
            machine: None,
            reveal_names: vec![],
            restore_scroll: None,
            before_history: None,
            history: vec![],
            positions: HashMap::new(),
            ahead: vec![],
            query: String::new(),
            hidden: false,
            grouped: false,
            view: View::Details,
            sort: Sort::Name,
            rev: false,
            rows: vec![],
            selected: BTreeSet::new(),
            lead: 0,
            anchor: 0,
            scroll: 0,
            stride: 1,
            page: 10,
            id: 0,
            loading: false,
            stop: Arc::default(),
            stamp: None,
            error: String::new(),
        }
    }
    pub fn load(&mut self, bus: &Bus) {
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Arc::default();
        self.id = SERIAL.fetch_add(1, Ordering::Relaxed);
        self.machine = None;
        if self.path == Path::new(computer::PC) {
            self.loading = false;
            self.stamp = None;
            self.error.clear();
            self.rows.clear();
            self.selected.clear();
            self.lead = 0;
            self.machine = Some(computer::ComputerView::read(self.id, bus));
            return;
        }
        self.loading = true;
        self.error.clear();
        let (id, path, q, h, s, r, stop, b) = (
            self.id,
            self.path.clone(),
            self.query.clone(),
            self.hidden,
            self.sort,
            self.rev,
            self.stop.clone(),
            bus.clone(),
        );
        thread::spawn(move || {
            let stamp = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let options = if q.is_empty() {
                SearchOptions::default()
            } else {
                let o = workspace::read::<settings::Options>("options.json");
                SearchOptions {
                    shallow: o.shallow,
                    contents: o.search_contents,
                }
            };
            let result = list(&path, &q, h, s, r, options, &stop);
            if !stop.load(Ordering::Relaxed) {
                b.send(Msg::Rows(id, result, stamp))
            }
        });
    }
    pub fn go(&mut self, path: PathBuf, b: &Bus) {
        self.record(&places::Visit::Folder(path.clone()));
        self.replace(path, b)
    }
    pub fn remember_position(&mut self) {
        if self.query.is_empty() && !self.loading && self.machine.is_none() {
            if self.positions.len() > 128 {
                self.positions.clear()
            }
            self.positions.insert(
                self.path.clone(),
                (
                    self.scroll,
                    self.selected
                        .iter()
                        .take(128)
                        .filter_map(|i| self.rows.get(*i))
                        .map(|e| e.name.clone())
                        .collect(),
                ),
            );
        }
    }
    pub fn replace(&mut self, path: PathBuf, b: &Bus) {
        self.prefix.reset();
        self.leave_place();
        self.remember_position();
        self.path = path;
        self.grouped = false;
        self.apply_view();
        self.query.clear();
        self.reset(b);
        if let Some((scroll, names)) = self.positions.get(&self.path) {
            self.restore_scroll = Some(*scroll);
            self.reveal_names = names.clone()
        }
    }
    pub fn reset(&mut self, b: &Bus) {
        self.rows.clear();
        self.reveal_names.clear();
        self.restore_scroll = None;
        self.scroll = 0;
        self.anchor = 0;
        self.selected.clear();
        self.load(b)
    }
    pub fn files(&self) -> Vec<PathBuf> {
        if let Some(pc) = &self.machine {
            return self
                .selected
                .iter()
                .filter_map(|i| pc.drives.get(*i))
                .filter(|d| !d.uri.is_empty())
                .filter_map(|d| gio::File::for_uri(&d.uri).path())
                .collect();
        }
        self.selected
            .iter()
            .filter_map(|&i| self.rows.get(i))
            .map(|e| self.path.join(&e.name))
            .collect()
    }
    pub fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
        if i >= self.rows.len() {
            return;
        }
        self.lead = i;
        if !ctrl {
            self.selected.clear()
        }
        if shift {
            self.selected
                .extend(i.min(self.anchor)..=i.max(self.anchor))
        } else {
            self.anchor = i;
            if !self.selected.insert(i) {
                self.selected.remove(&i);
            }
        }
    }
    pub fn reveal(&mut self, i: usize) {
        let row = i / self.stride;
        self.scroll = self
            .scroll
            .min(row)
            .max((row + 1).saturating_sub(self.page));
    }
}
fn extract_video_frame(path: &Path, seek: &str, max_w: u32, max_h: u32) -> Option<image::RgbaImage> {
    let scale = format!("scale={max_w}:{max_h}:force_original_aspect_ratio=decrease");
    let output = Command::new("timeout")
        .args([
            "-k",
            "1",
            "5",
            "ffmpeg",
            "-v",
            "error",
            "-nostdin",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            "mov,matroska,webm,avi,ogg",
            "-threads",
            "1",
            "-ss",
            seek,
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &scale,
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    Some(
        image::load_from_memory_with_format(&output.stdout, image::ImageFormat::Png)
            .ok()?
            .into_rgba8(),
    )
}

/// Add filmstrip side rails with sprocket holes to a video thumbnail, matching original OpenXplorer.
pub fn add_filmstrip(src: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = src.dimensions();
    if w < 16 || h < 16 {
        return src.clone();
    }
    let rail = (w.min(h) / 14).clamp(6, 12);
    let mut out = image::RgbaImage::from_pixel(w + rail * 2, h, image::Rgba([20, 20, 24, 255]));
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(x + rail, y, *src.get_pixel(x, y));
        }
    }
    let hole_w = (rail / 2).max(2);
    let hole_h = (hole_w + 1).max(3);
    let step = (hole_h * 2 + 2).max(7);
    let pad_x = (rail - hole_w) / 2;
    let mut y = 3;
    while y + hole_h < h.saturating_sub(2) {
        for dy in 0..hole_h {
            for dx in 0..hole_w {
                let px = image::Rgba([215, 218, 224, 230]);
                out.put_pixel(pad_x + dx, y + dy, px);
                out.put_pixel(w + rail + pad_x + dx, y + dy, px);
            }
        }
        y += step;
    }
    out
}

/// Extract up to 6 short hover-preview frames for a video file.
pub fn video_hover_frames(path: &Path) -> Option<Vec<image::RgbaImage>> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut frames = Vec::new();
    for sec in ["1", "3", "6", "10", "15", "22"] {
        if let Some(im) = extract_video_frame(path, sec, 240, 180) {
            frames.push(add_filmstrip(&im));
        } else if frames.is_empty() {
            if let Some(im) = extract_video_frame(path, "0", 240, 180) {
                frames.push(add_filmstrip(&im));
            }
            break;
        } else {
            break;
        }
    }
    (!frames.is_empty()).then_some(frames)
}

fn decode_ico_png(bytes: &[u8]) -> Option<image::RgbaImage> {
    // Parse ICO directory and decode the largest embedded PNG entry (Vista+ / modern Linux icons).
    if bytes.len() < 6 || bytes[0] != 0 || bytes[1] != 0 || bytes[2] != 1 || bytes[3] != 0 {
        return None;
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut best: Option<(usize, &[u8])> = None;
    for i in 0..count.min(32) {
        let off = 6 + i * 16;
        if off + 16 > bytes.len() {
            break;
        }
        let size = u32::from_le_bytes(bytes[off + 8..off + 12].try_into().ok()?) as usize;
        let data_off = u32::from_le_bytes(bytes[off + 12..off + 16].try_into().ok()?) as usize;
        if data_off + size <= bytes.len() && size > 8 && &bytes[data_off..data_off + 8] == b"\x89PNG\r\n\x1a\n" {
            let slice = &bytes[data_off..data_off + size];
            if best.is_none_or(|(b, _)| size > b) {
                best = Some((size, slice));
            }
        }
    }
    let (_, png) = best?;
    Some(
        image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .ok()?
            .into_rgba8(),
    )
}

fn decode_image_thumb(path: &Path, max_w: u32, max_h: u32) -> Option<image::RgbaImage> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "ico" {
        let bytes = fs::read(path).ok()?;
        let img = decode_ico_png(&bytes)?;
        return Some(image::DynamicImage::ImageRgba8(img).thumbnail(max_w, max_h).into_rgba8());
    }
    if ext == "svg" {
        let out = Command::new("timeout")
            .args(["-k", "1", "2", "rsvg-convert", "-w", &max_w.to_string(), "-h", &max_h.to_string(), "--keep-aspect-ratio"])
            .arg(path)
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if out.status.success() && !out.stdout.is_empty() {
            return Some(
                image::load_from_memory_with_format(&out.stdout, image::ImageFormat::Png)
                    .ok()?
                    .into_rgba8(),
            );
        }
        return None;
    }
    let mut r = image::ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(64 << 20);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    r.limits(limits);
    Some(r.decode().ok()?.thumbnail(max_w, max_h).into_rgba8())
}

/// Read GVfs `metadata::custom-icon`, `metadata::custom-icon-name`, or `.directory` `Icon=` for a folder.
fn custom_folder_icon(dir: &Path, theme: ox_core::browser::icon_theme::ThemeChoice) -> Option<PathBuf> {
    if let Ok(info) = gio::File::for_path(dir).query_info(
        "metadata::custom-icon,metadata::custom-icon-name",
        gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
        gio::Cancellable::NONE,
    ) {
        if let Some(raw) = info.attribute_as_string("metadata::custom-icon") {
            let s = raw.as_str().trim();
            if !s.is_empty() {
                if let Some(p) = gio::File::for_uri(s).path() {
                    if p.exists() {
                        return Some(fs::canonicalize(&p).unwrap_or(p));
                    }
                }
                let p = PathBuf::from(s);
                if p.exists() {
                    return Some(fs::canonicalize(&p).unwrap_or(p));
                }
            }
        }
        if let Some(raw) = info.attribute_as_string("metadata::custom-icon-name") {
            let name = raw.as_str().trim();
            if !name.is_empty() {
                if let Some(found) =
                    ox_core::browser::icon_theme::find_icon_file(theme, &[name], 128).or_else(
                        || {
                            ox_core::browser::icon_theme::find_icon_file(
                                ox_core::browser::icon_theme::ThemeChoice::PapirusDark,
                                &[name],
                                128,
                            )
                        },
                    )
                {
                    return Some(fs::canonicalize(&found).unwrap_or(found));
                }
            }
        }
    }
    let dot_dir = dir.join(".directory");
    if let Ok(text) = fs::read_to_string(&dot_dir) {
        for line in text.lines() {
            if let Some(val) = line.strip_prefix("Icon=") {
                let val = val.trim();
                let p = PathBuf::from(val);
                if p.is_absolute() && p.exists() {
                    return Some(fs::canonicalize(&p).unwrap_or(p));
                }
                let rel = dir.join(val);
                if rel.exists() {
                    return Some(fs::canonicalize(&rel).unwrap_or(rel));
                }
                if !val.is_empty() {
                    if let Some(found) =
                        ox_core::browser::icon_theme::find_icon_file(theme, &[val], 128).or_else(
                            || {
                                ox_core::browser::icon_theme::find_icon_file(
                                    ox_core::browser::icon_theme::ThemeChoice::PapirusDark,
                                    &[val],
                                    128,
                                )
                            },
                        )
                    {
                        return Some(fs::canonicalize(&found).unwrap_or(found));
                    }
                }
            }
        }
    }
    None
}

fn fill_rounded_rgba(
    img: &mut image::RgbaImage,
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    rad: i32,
    col: [u8; 4],
) {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let r = rad.min(w / 2).min(h / 2).max(0) as f32;
    for y in y0.max(0)..(y0 + h).min(ih) {
        for x in x0.max(0)..(x0 + w).min(iw) {
            let lx = (x - x0) as f32 + 0.5;
            let ly = (y - y0) as f32 + 0.5;
            let dx = (r - lx).max(0.0).max(lx - (w as f32 - r));
            let dy = (r - ly).max(0.0).max(ly - (h as f32 - r));
            let d = (dx * dx + dy * dy).sqrt() - r;
            if d <= 0.5 {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let a = (col[3] as f32 * cov).round() as u32;
                if a == 0 {
                    continue;
                }
                let dst = img.get_pixel_mut(x as u32, y as u32);
                let inv = 255 - a;
                dst[0] = ((dst[0] as u32 * inv + col[0] as u32 * a) / 255) as u8;
                dst[1] = ((dst[1] as u32 * inv + col[1] as u32 * a) / 255) as u8;
                dst[2] = ((dst[2] as u32 * inv + col[2] as u32 * a) / 255) as u8;
                dst[3] = (dst[3] as u32 + (a * (255 - dst[3] as u32)) / 255).min(255) as u8;
            }
        }
    }
}

fn blit_fit_rgba(dst: &mut image::RgbaImage, src: &image::RgbaImage, rx: i32, ry: i32, rw: i32, rh: i32) {
    let (sw, sh) = (src.width() as f64, src.height() as f64);
    if sw <= 0.0 || sh <= 0.0 || rw <= 0 || rh <= 0 {
        return;
    }
    let scale = (rw as f64 / sw).max(rh as f64 / sh);
    let (dw, dh) = (sw * scale, sh * scale);
    let ox = (dw - rw as f64) * 0.5;
    let oy = (dh - rh as f64) * 0.5;
    for y in 0..rh {
        let dy = ry + y;
        if dy < 0 || dy >= dst.height() as i32 {
            continue;
        }
        let sy = (((y as f64 + oy) / scale) as u32).min(src.height() - 1);
        for x in 0..rw {
            let dx = rx + x;
            if dx < 0 || dx >= dst.width() as i32 {
                continue;
            }
            let sx = (((x as f64 + ox) / scale) as u32).min(src.width() - 1);
            let p = *src.get_pixel(sx, sy);
            if p[3] > 0 {
                dst.put_pixel(dx as u32, dy as u32, p);
            }
        }
    }
}

/// Compose a folder icon with 1–2 peeking media thumbnails inside, tinted with the chosen folder colour.
fn compose_folder_preview(previews: &[image::RgbaImage], folder_color: usize) -> image::RgbaImage {
    const PALETTE: [([u8; 4], [u8; 4], [u8; 4]); 9] = [
        ([214, 148, 30, 255], [250, 198, 64, 255], [255, 222, 118, 200]), // Amarillo
        ([37, 99, 235, 255], [59, 130, 246, 255], [147, 197, 253, 200]),  // Azul
        ([22, 163, 74, 255], [34, 197, 94, 255], [134, 239, 172, 200]),   // Verde
        ([220, 38, 38, 255], [239, 68, 68, 255], [252, 165, 165, 200]),   // Rojo
        ([234, 88, 12, 255], [249, 115, 22, 255], [253, 186, 116, 200]),  // Naranja
        ([147, 51, 234, 255], [168, 85, 247, 255], [216, 180, 254, 200]), // Morado
        ([203, 213, 225, 255], [241, 245, 249, 255], [255, 255, 255, 220]), // Blanco
        ([71, 85, 105, 255], [100, 116, 139, 255], [148, 163, 184, 200]), // Gris
        ([30, 41, 59, 255], [51, 65, 85, 255], [100, 116, 139, 200]),     // Oscuro
    ];
    let (back, front, hi) = PALETTE[folder_color % PALETTE.len()];
    let s = 192u32;
    let mut out = image::RgbaImage::from_pixel(s, s, image::Rgba([0, 0, 0, 0]));
    fill_rounded_rgba(&mut out, 12, 22, 72, 34, 10, back);
    fill_rounded_rgba(&mut out, 12, 34, 168, 134, 14, back);
    fill_rounded_rgba(&mut out, 18, 44, 156, 70, 8, [28, 28, 32, 235]);
    if previews.len() == 1 {
        fill_rounded_rgba(&mut out, 28, 44, 136, 86, 6, [240, 240, 244, 255]);
        blit_fit_rgba(&mut out, &previews[0], 30, 46, 132, 82);
    } else if previews.len() >= 2 {
        fill_rounded_rgba(&mut out, 24, 48, 84, 78, 6, [236, 236, 240, 255]);
        blit_fit_rgba(&mut out, &previews[0], 26, 50, 80, 74);
        fill_rounded_rgba(&mut out, 86, 42, 84, 82, 6, [245, 245, 248, 255]);
        blit_fit_rgba(&mut out, &previews[1], 88, 44, 80, 78);
    }
    fill_rounded_rgba(&mut out, 10, 78, 172, 92, 14, front);
    fill_rounded_rgba(&mut out, 14, 78, 164, 4, 2, hi);
    out
}

pub fn thumb(path: &Path) -> Option<image::RgbaImage> {
    let meta = path.symlink_metadata().ok()?;
    if meta.is_dir() {
        let opts = workspace::read::<settings::Options>("options.json");
        let theme = ox_core::browser::icon_theme::ThemeChoice::from_index(opts.icon_theme);
        if let Some(icon_path) = custom_folder_icon(path, theme) {
            if let Some(im) = decode_image_thumb(&icon_path, 256, 256) {
                return Some(im);
            }
        }
        let mode = opts.folder_preview % 3;
        if mode == 2 {
            return None;
        }
        let max_previews = if mode == 1 { 1 } else { 2 };
        let mut previews = Vec::new();
        if let Ok(rd) = fs::read_dir(path) {
            for entry in rd.flatten().take(28) {
                let p = entry.path();
                let Ok(m) = p.symlink_metadata() else {
                    continue;
                };
                if !m.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let im = if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
                    decode_image_thumb(&p, 140, 110)
                } else if matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "avi") {
                    extract_video_frame(&p, "1", 140, 110)
                        .or_else(|| extract_video_frame(&p, "0", 140, 110))
                } else {
                    None
                };
                if let Some(im) = im {
                    previews.push(im);
                    if previews.len() >= max_previews {
                        break;
                    }
                }
            }
        }
        if !previews.is_empty() {
            return Some(compose_folder_preview(&previews, opts.folder_color));
        }
        return None;
    }
    if !meta.is_file() {
        return None;
    }
    if matches!(
        path.extension()?
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "mp4" | "mkv" | "avi" | "webm" | "mov" | "m4v" | "ogv"
    ) {
        let frame = extract_video_frame(path, "1", 256, 200)
            .or_else(|| extract_video_frame(path, "0", 256, 200))?;
        return Some(add_filmstrip(&frame));
    }
    decode_image_thumb(path, 256, 256)
}

/// Resolve and decode a Freedesktop icon theme image for `kind` under `theme_idx`.
/// Returns `None` if the theme is not installed or no icon file is found (caller falls back to embedded SVG).
pub fn load_theme_icon(theme_idx: usize, kind: FileKind) -> Option<image::RgbaImage> {
    use ox_core::browser::icon_theme::{ThemeChoice, find_icon_file, mime_icon_names, theme_installed};
    let choice = ThemeChoice::from_index(theme_idx);
    if choice == ThemeChoice::System || !theme_installed(choice) {
        return None;
    }
    let icon_path = find_icon_file(choice, mime_icon_names(kind), 64)?;
    decode_image_thumb(&icon_path, 128, 128)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let path =
            env::temp_dir().join(format!("ox-zero-test-{}-{}", std::process::id(), now_us()));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn text_is_limited_and_does_not_follow_links() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sample.txt");
        fs::write(
            &p,
            "línea de prueba".repeat(80) + "\n" + "abc\n".repeat(100).as_str(),
        )
        .unwrap();
        let preview = text_preview(&p).unwrap();
        assert_eq!(preview.len(), 8);
        assert_eq!(preview[0].chars().count(), 64);
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert!(text_preview(&link).is_none());
        fs::write(&p, [0, 1, 2, 3]).unwrap();
        assert!(text_preview(&p).is_none());
    }

    #[test]
    fn local_video_poster_is_bounded() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("poster.mp4");
        assert!(
            Command::new("ffmpeg")
                .args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=red:size=320x240:duration=0.1",
                    "-c:v",
                    "mpeg4"
                ])
                .arg(&p)
                .status()
                .unwrap()
                .success()
        );
        let im = thumb(&p).unwrap();
        assert!(im.width() <= 280 && im.height() <= 200);
        assert!(im.get_pixel(im.width() / 2, im.height() / 2)[0] > 200);
    }
    #[test]
    fn names_hidden_nested_and_cycles() {
        let root = fixture();
        for f in ["note10.txt", "note2.txt", ".secret", "Ñandú"] {
            fs::write(root.join(f), "contenido").unwrap()
        }
        let sub = root.join("docs");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("Note5.txt"), "hola").unwrap();
        std::os::unix::fs::symlink(&root, sub.join("cycle")).unwrap();
        let run = |s, h| {
            list(
                &root,
                s,
                h,
                Sort::Name,
                false,
                SearchOptions::default(),
                &AtomicBool::new(false),
            )
            .unwrap()
        };
        let r = run("", false);
        assert_eq!(r.len(), 4);
        assert!(r[0].dir);
        assert_eq!(r[1].name, Path::new("note2.txt"));
        assert_eq!(r[2].name, Path::new("note10.txt"));
        assert_eq!(run("", true).len(), 5);
        assert_eq!(run("NOTE", false).len(), 3);
        assert_eq!(run("ñ", false).len(), 1);
        fs::remove_dir_all(root).unwrap()
    }
    #[test]
    fn thumbnails_are_bounded_and_ignore_symlinks() {
        let root = fixture();
        let path = root.join("a.png");
        image::RgbaImage::new(400, 200).save(&path).unwrap();
        let out = thumb(&path).unwrap();
        assert_eq!(out.dimensions(), (256, 128));
        let alias = root.join("alias.png");
        std::os::unix::fs::symlink(&path, &alias).unwrap();
        assert!(thumb(&alias).is_none());
        // Folder with an image inside produces a composed folder preview
        let folder_thumb = thumb(&root).unwrap();
        assert_eq!(folder_thumb.dimensions(), (192, 192));
        fs::remove_dir_all(root).unwrap()
    }
    #[test]
    fn select_range_toggle_and_scroll() {
        let mut p = Pane::new("/".into());
        p.rows = (0..100)
            .map(|i| Entry {
                name: i.to_string().into(),
                dir: false,
                bytes: 1,
                time: 0,
                kind: FileKind::File,
            })
            .collect();
        p.select(11, false, false);
        p.select(17, false, true);
        p.select(14, true, false);
        assert_eq!(p.files().len(), 6);
        assert!(!p.selected.contains(&14));
        p.stride = 3;
        p.page = 4;
        p.reveal(99);
        assert_eq!(p.scroll, 30);
        p.reveal(2);
        assert_eq!(p.scroll, 0);
    }
}
