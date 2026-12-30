// SPDX-License-Identifier: AGPL-3.0-only
use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};
fn main() {
    let root = "assets/icons/hicolor/scalable";
    println!("cargo:rerun-if-changed={root}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut code = String::from("fn sprite(name:&str)->(&'static [u8],usize){match name {");
    let mut icons = std::collections::BTreeMap::new();
    for d in fs::read_dir(root).unwrap().flatten() {
        if !d.path().is_dir() {
            continue;
        }
        for f in fs::read_dir(d.path()).unwrap().flatten() {
            let filename = f.file_name().into_string().unwrap();
            let Some(n) = filename.strip_prefix("ox-") else {
                continue;
            };
            let (key, size) = if n == "file-folder-flat.svg" {
                ("folder-color".into(), 160)
            } else if let Some(s) = n
                .strip_suffix("-20-symbolic.svg")
                .or_else(|| n.strip_suffix("-16-symbolic.svg"))
                .or_else(|| n.strip_suffix("-24-symbolic.svg"))
            {
                (s.into(), 48)
            } else if let Some(s) = n.strip_suffix("-20-color.svg") {
                (format!("{s}-color"), 160)
            } else {
                continue;
            };
            if n.contains("-20-") || !icons.contains_key(&key) {
                icons.insert(key, (f.path(), size));
            }
        }
    }
    for (key, (path, size)) in icons {
        let svg =
            usvg::Tree::from_data(&fs::read(path).unwrap(), &usvg::Options::default()).unwrap();
        let mut pix = tiny_skia::Pixmap::new(size, size).unwrap();
        let k = size as f32 / svg.size().width();
        resvg::render(
            &svg,
            tiny_skia::Transform::from_scale(k, k),
            &mut pix.as_mut(),
        );
        let name = format!("{key}.bin");
        fs::write(out.join(&name), pix.data()).unwrap();
        code +=
            &format!("{key:?}=>(include_bytes!(concat!(env!(\"OUT_DIR\"),\"/{name}\")),{size}),");
    }
    code += "_=>( &[],0)}}";
    fs::write(out.join("sprites.rs"), code).unwrap();
}
