//! The shape library window: a grid of ready-made shapes to put on a layer.
//! Previews show the outlines as the blade will cut them.

use eframe::egui::{self, Pos2, Rect, Sense, Stroke, Vec2};

use crate::library_data::{LibShape, SHAPES};
use crate::optimize;
use crate::shapes::Point;
use crate::svgimport;

/// A shape picked in the library, ready to be placed.
pub struct Pick {
    pub name: String,
    /// Outlines in mm with the top left at (0, 0), as in the SVG (scale 1).
    pub polylines: Vec<Vec<Point>>,
    /// Requested size of the longest side, mm.
    pub size_mm: f64,
}

pub struct ShapeLibrary {
    pub open: bool,
    search: String,
    category: Option<&'static str>,
    size_mm: f64,
    outlines: Vec<Option<Vec<Vec<Point>>>>,
}

impl Default for ShapeLibrary {
    fn default() -> Self {
        Self {
            open: false,
            search: String::new(),
            category: None,
            size_mm: 50.0,
            outlines: vec![None; SHAPES.len()],
        }
    }
}

/// The outlines of a library shape, flattened and optimized like an imported file.
pub fn outlines_of(shape: &LibShape) -> Vec<Vec<Point>> {
    match svgimport::load_data(shape.svg, None, 0.02) {
        Ok(imp) => optimize::optimize(&imp.polylines, &optimize::Options::default()).0,
        Err(_) => Vec::new(),
    }
}

fn categories() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for s in SHAPES {
        if !out.contains(&s.category) {
            out.push(s.category);
        }
    }
    out
}

impl ShapeLibrary {
    fn outlines(&mut self, i: usize) -> &[Vec<Point>] {
        self.outlines[i].get_or_insert_with(|| outlines_of(&SHAPES[i]))
    }

    /// Show the window; returns a shape when one was clicked.
    pub fn show(&mut self, ctx: &egui::Context, target: &str) -> Option<Pick> {
        let mut open = self.open;
        let mut pick = None;
        egui::Window::new("Shape library")
            .open(&mut open)
            .default_size([520.0, 560.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("🔍 Search shapes")
                            .desired_width(160.0),
                    );
                    ui.label("Size");
                    ui.add(
                        egui::DragValue::new(&mut self.size_mm)
                            .range(5.0..=150.0)
                            .suffix(" mm"),
                    );
                    ui.weak(format!("Click a shape to add it to {target}."));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.category, None, "All");
                    for c in categories() {
                        ui.selectable_value(&mut self.category, Some(c), c);
                    }
                });
                ui.separator();

                let search = self.search.to_lowercase();
                let shown: Vec<usize> = (0..SHAPES.len())
                    .filter(|&i| self.category.is_none_or(|c| SHAPES[i].category == c))
                    .filter(|&i| {
                        search.is_empty()
                            || SHAPES[i].name.to_lowercase().contains(&search)
                            || SHAPES[i].category.to_lowercase().contains(&search)
                    })
                    .collect();
                if shown.is_empty() {
                    ui.weak("No shapes match.");
                }
                let stroke_color = ui.visuals().text_color();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                            for i in shown {
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(72.0, 84.0), Sense::click());
                                let hovered = resp.hovered();
                                let painter = ui.painter_at(rect);
                                let bg = if hovered {
                                    ui.visuals().widgets.hovered.bg_fill
                                } else {
                                    ui.visuals().faint_bg_color
                                };
                                painter.rect_filled(rect, 6.0, bg);
                                let icon = Rect::from_min_size(
                                    rect.min + Vec2::new(10.0, 6.0),
                                    Vec2::splat(52.0),
                                );
                                draw_outlines(
                                    &painter,
                                    icon,
                                    self.outlines(i),
                                    Stroke::new(1.2, stroke_color),
                                );
                                painter.text(
                                    Pos2::new(rect.center().x, rect.bottom() - 6.0),
                                    egui::Align2::CENTER_BOTTOM,
                                    SHAPES[i].name,
                                    egui::FontId::proportional(10.0),
                                    ui.visuals().weak_text_color(),
                                );
                                if resp.clicked() {
                                    pick = Some(Pick {
                                        name: SHAPES[i].name.to_string(),
                                        polylines: self.outlines(i).to_vec(),
                                        size_mm: self.size_mm,
                                    });
                                }
                                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            }
                        });
                    });
                ui.add_space(4.0);
                ui.small("Shapes: Phosphor Icons (MIT licence).");
            });
        self.open = open;
        pick
    }
}

/// Draw outlines scaled to fit `rect`, centred.
pub fn draw_outlines(painter: &egui::Painter, rect: Rect, polys: &[Vec<Point>], stroke: Stroke) {
    let Some((x0, y0, x1, y1)) = crate::job::bbox(polys) else {
        return;
    };
    let (w, h) = ((x1 - x0).max(1e-6), (y1 - y0).max(1e-6));
    let s = (rect.width() as f64 / w).min(rect.height() as f64 / h);
    let off = rect.center() - Vec2::new((w * s / 2.0) as f32, (h * s / 2.0) as f32);
    for p in polys {
        let pts: Vec<Pos2> = p
            .iter()
            .map(|&(x, y)| off + Vec2::new(((x - x0) * s) as f32, ((y - y0) * s) as f32))
            .collect();
        painter.add(egui::Shape::line(pts, stroke));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_loads_with_outlines() {
        for s in SHAPES {
            let o = outlines_of(s);
            assert!(!o.is_empty(), "{} has no outlines", s.name);
            assert!(o.iter().all(|p| p.len() > 1));
        }
    }

    /// `CONTACT_SHEET=/path/sheet.svg cargo test contact_sheet -- --ignored` writes all shapes as
    /// cut lines (what the blade follows), to check them by eye.
    #[test]
    #[ignore]
    fn contact_sheet() {
        let Some(path) = std::env::var_os("CONTACT_SHEET") else {
            return;
        };
        let cols = 12;
        let cell = 60.0;
        let mut out = vec![format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" style="background:white">"#,
            cols as f64 * cell,
            (SHAPES.len().div_ceil(cols)) as f64 * cell
        )];
        for (i, s) in SHAPES.iter().enumerate() {
            let o = outlines_of(s);
            let (x0, y0, x1, y1) = crate::job::bbox(&o).unwrap();
            let k = 40.0 / (x1 - x0).max(y1 - y0);
            let (cx, cy) = (
                (i % cols) as f64 * cell + 10.0,
                (i / cols) as f64 * cell + 4.0,
            );
            for p in &o {
                let d: Vec<String> = p
                    .iter()
                    .map(|&(x, y)| format!("{:.2},{:.2}", cx + (x - x0) * k, cy + (y - y0) * k))
                    .collect();
                out.push(format!(
                    r#"<polyline points="{}" fill="none" stroke="black" stroke-width="0.6"/>"#,
                    d.join(" ")
                ));
            }
            out.push(format!(
                r##"<text x="{}" y="{}" font-size="7" text-anchor="middle" fill="#c33">{}</text>"##,
                cx + 20.0,
                cy + 53.0,
                s.name
            ));
        }
        out.push("</svg>".into());
        std::fs::write(path, out.join("\n")).unwrap();
    }
}
