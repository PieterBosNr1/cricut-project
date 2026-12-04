//! Renders `assets/icon/app-icon.svg` into a macOS iconset (all sizes), for `make-app.sh`:
//!
//! ```sh
//! ICONSET=target/AppIcon.iconset cargo test render_iconset -- --ignored
//! iconutil -c icns target/AppIcon.iconset -o assets/icon/AppIcon.icns
//! ```

#[test]
#[ignore]
fn render_iconset() {
    let Some(dir) = std::env::var_os("ICONSET") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let svg = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon/app-icon.svg")).unwrap();
    let tree = resvg::usvg::Tree::from_data(&svg, &resvg::usvg::Options::default()).unwrap();
    for (name, px) in [
        ("icon_16x16", 16),
        ("icon_16x16@2x", 32),
        ("icon_32x32", 32),
        ("icon_32x32@2x", 64),
        ("icon_128x128", 128),
        ("icon_128x128@2x", 256),
        ("icon_256x256", 256),
        ("icon_256x256@2x", 512),
        ("icon_512x512", 512),
        ("icon_512x512@2x", 1024),
    ] {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px).unwrap();
        let s = px as f32 / tree.size().width();
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pixmap.as_mut());
        pixmap.save_png(dir.join(format!("{name}.png"))).unwrap();
    }
}
