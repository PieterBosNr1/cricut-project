//! Reading SVG files into polylines in mm, with curves flattened for the cutter.
//!
//! usvg resolves transforms, units, viewBox, `<use>`, basic shapes and CSS. Text is turned
//! into outlines with the system fonts; bitmap images are skipped.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use usvg::tiny_skia_path::{PathSegment, Point as SkPoint};

use crate::shapes::Point;

/// SVG user units (px at 96 dpi) to mm.
const MM_PER_PX: f64 = 25.4 / 96.0;

pub struct Imported {
    /// Outlines in mm, in SVG orientation (x right, y down), moved so the top left is at (0, 0).
    pub polylines: Vec<Vec<Point>>,
    /// Where that top left was on the SVG page (mm), to keep files that belong together aligned.
    pub origin: Point,
    pub notes: Vec<String>,
}

fn fontdb() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

pub fn load_file(path: &Path, tolerance_mm: f64) -> Result<Imported, String> {
    let data =
        std::fs::read(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    load_data(&data, path.parent(), tolerance_mm)
}

pub fn load_data(data: &[u8], dir: Option<&Path>, tolerance_mm: f64) -> Result<Imported, String> {
    let opt = usvg::Options {
        resources_dir: dir.map(Path::to_path_buf),
        fontdb: fontdb(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(data, &opt).map_err(|e| format!("Not a usable SVG: {e}"))?;

    let mut out = Imported {
        polylines: Vec::new(),
        origin: (0.0, 0.0),
        notes: Vec::new(),
    };
    let mut images = 0;
    collect(tree.root(), tolerance_mm, &mut out.polylines, &mut images);
    if images > 0 {
        out.notes.push(format!(
            "{images} bitmap image(s) skipped. Trace them first (Inkscape: Path → Trace Bitmap)."
        ));
    }

    // move the top left to (0, 0)
    if let Some((x0, y0, _, _)) = crate::job::bbox(&out.polylines) {
        out.origin = ((x0 * 1000.0).round() / 1000.0, (y0 * 1000.0).round() / 1000.0);
        for p in &mut out.polylines {
            for q in p.iter_mut() {
                q.0 -= x0;
                q.1 -= y0;
            }
        }
    }
    // round to 1 µm once, here: project files store exactly these numbers, so a saved and
    // reopened project gives exactly the same cut
    out.polylines = crate::project::round_outlines(&out.polylines);
    Ok(out)
}

fn collect(group: &usvg::Group, tol: f64, out: &mut Vec<Vec<Point>>, images: &mut usize) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect(g, tol, out, images),
            usvg::Node::Path(p) => {
                if p.is_visible() && (p.fill().is_some() || p.stroke().is_some()) {
                    flatten(p.data(), p.abs_transform(), tol, out);
                }
            }
            // text has already been converted to outlines with the system fonts
            usvg::Node::Text(t) => collect(t.flattened(), tol, out, images),
            usvg::Node::Image(_) => *images += 1,
        }
    }
}

/// Flatten a path into polylines in mm. Curves are split so that the chord never deviates
/// more than `tol` mm from the curve (Wang's formula).
fn flatten(
    path: &usvg::tiny_skia_path::Path,
    ts: usvg::Transform,
    tol: f64,
    out: &mut Vec<Vec<Point>>,
) {
    let tol = tol.max(0.005);
    let map = |p: SkPoint| -> Point {
        let mut q = p;
        ts.map_point(&mut q);
        (q.x as f64 * MM_PER_PX, q.y as f64 * MM_PER_PX)
    };
    let mut current: Vec<Point> = Vec::new();
    let mut start: Option<Point> = None;
    let finish = |current: &mut Vec<Point>, out: &mut Vec<Vec<Point>>| {
        if current.len() > 1 {
            out.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };

    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                finish(&mut current, out);
                let p = map(p);
                current.push(p);
                start = Some(p);
            }
            PathSegment::LineTo(p) => current.push(map(p)),
            PathSegment::QuadTo(c, p) => {
                let p0 = *current.last().unwrap_or(&(0.0, 0.0));
                let (c, p) = (map(c), map(p));
                let dd = len(sub(add(p0, p), scale(c, 2.0)));
                let n = segments(0.25 * dd, tol);
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let mt = 1.0 - t;
                    current.push(add(
                        add(scale(p0, mt * mt), scale(c, 2.0 * mt * t)),
                        scale(p, t * t),
                    ));
                }
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let p0 = *current.last().unwrap_or(&(0.0, 0.0));
                let (c1, c2, p) = (map(c1), map(c2), map(p));
                let d1 = len(sub(add(p0, c2), scale(c1, 2.0)));
                let d2 = len(sub(add(c1, p), scale(c2, 2.0)));
                let n = segments(0.75 * d1.max(d2), tol);
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let mt = 1.0 - t;
                    let q = add(
                        add(scale(p0, mt * mt * mt), scale(c1, 3.0 * mt * mt * t)),
                        add(scale(c2, 3.0 * mt * t * t), scale(p, t * t * t)),
                    );
                    current.push(q);
                }
            }
            PathSegment::Close => {
                if let Some(s) = start {
                    if current.last() != Some(&s) {
                        current.push(s);
                    }
                    finish(&mut current, out);
                    current.push(s);
                }
            }
        }
    }
    finish(&mut current, out);
}

fn segments(m: f64, tol: f64) -> usize {
    ((m / tol).sqrt().ceil() as usize).clamp(1, 1000)
}
fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}
fn scale(a: Point, s: f64) -> Point {
    (a.0 * s, a.1 * s)
}
fn len(a: Point) -> f64 {
    a.0.hypot(a.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_in_mm_keeps_its_size() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="30mm" height="30mm" viewBox="0 0 30 30">
            <path d="M0,0 H30 V30 H0 Z" fill="none" stroke="black"/></svg>"#;
        let imp = load_data(svg, None, 0.05).unwrap();
        assert_eq!(imp.polylines.len(), 1);
        let (x0, y0, x1, y1) = crate::job::bbox(&imp.polylines).unwrap();
        assert!(x0.abs() < 1e-6 && y0.abs() < 1e-6);
        assert!(
            (x1 - 30.0).abs() < 0.01 && (y1 - 30.0).abs() < 0.01,
            "{x1} {y1}"
        );
        assert!(crate::job::is_closed(&imp.polylines[0]));
    }

    #[test]
    fn circle_is_flattened_within_tolerance() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
            <circle cx="50" cy="50" r="40" fill="black"/></svg>"#;
        let imp = load_data(svg, None, 0.05).unwrap();
        let p = &imp.polylines[0];
        assert!(p.len() > 30 && p.len() < 400, "{} points", p.len());
        for q in p {
            let r = (q.0 - 40.0).hypot(q.1 - 40.0);
            assert!((r - 40.0).abs() < 0.06, "r = {r}");
        }
    }

    #[test]
    fn transforms_are_applied() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
            <g transform="scale(2)"><rect x="0" y="0" width="10" height="5"/></g></svg>"#;
        let imp = load_data(svg, None, 0.05).unwrap();
        let (_, _, x1, y1) = crate::job::bbox(&imp.polylines).unwrap();
        assert!((x1 - 20.0).abs() < 0.01 && (y1 - 10.0).abs() < 0.01);
    }

    #[test]
    fn text_becomes_outlines() {
        if fontdb().is_empty() {
            return; // no system fonts on this machine
        }
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40">
            <text x="5" y="30" font-family="Helvetica, Arial, sans-serif" font-size="25">Hi</text></svg>"#;
        let imp = load_data(svg, None, 0.05).unwrap();
        assert!(imp.polylines.len() >= 2, "{} outlines", imp.polylines.len());
    }
}
