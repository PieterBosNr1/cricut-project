//! The mat canvas shared by the test bench and the studio: drawing the mat, the plan's
//! blade-up moves and the blade, and selecting / dragging things on it.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, Painter, Pos2, Rect, Response, Shape as Draw,
    Stroke, Vec2,
};

use crate::job::{MAT_LENGTH_MM, MAT_WIDTH_MM, Plan, machine_to_mat};
use crate::shapes::Point;

pub struct Colors {
    pub cut: Color32,
    pub selected: Color32,
    pub error: Color32,
    pub text: Color32,
}

impl Colors {
    pub fn new(ui: &egui::Ui) -> Self {
        let dark = ui.visuals().dark_mode;
        Self {
            cut: if dark {
                Color32::from_rgb(120, 200, 255)
            } else {
                Color32::from_rgb(20, 50, 90)
            },
            selected: Color32::from_rgb(255, 140, 30),
            error: Color32::from_rgb(220, 60, 50),
            text: if dark {
                Color32::from_gray(150)
            } else {
                Color32::from_gray(110)
            },
        }
    }
}

#[derive(Clone, Copy)]
pub struct MatView {
    pub mat: Rect,
    pub scale: f32,
}

impl MatView {
    pub fn to_screen(&self, (u, v): Point) -> Pos2 {
        Pos2::new(
            self.mat.left() + u as f32 * self.scale,
            self.mat.top() + v as f32 * self.scale,
        )
    }

    pub fn to_mat(&self, p: Pos2) -> Point {
        (
            ((p.x - self.mat.left()) / self.scale) as f64,
            ((p.y - self.mat.top()) / self.scale) as f64,
        )
    }

    pub fn rect(&self, (u, v, w, h): (f64, f64, f64, f64)) -> Rect {
        Rect::from_two_pos(self.to_screen((u, v)), self.to_screen((u + w, v + h)))
    }

    pub fn polyline(&self, painter: &Painter, pts: &[Point], stroke: Stroke) {
        let pts: Vec<Pos2> = pts.iter().map(|&p| self.to_screen(p)).collect();
        painter.add(Draw::line(pts, stroke));
    }
}

/// Draw the mat (grid every 10 mm, stronger every 50 mm) in `area`.
pub fn draw_mat(ui: &egui::Ui, painter: &Painter, area: Rect) -> MatView {
    let margin = 40.0;
    let scale = ((area.width() - 2.0 * margin) / MAT_WIDTH_MM as f32)
        .min((area.height() - 2.0 * margin) / MAT_LENGTH_MM as f32)
        .max(0.1);
    let size = Vec2::new(MAT_WIDTH_MM as f32, MAT_LENGTH_MM as f32) * scale;
    let view = MatView {
        mat: Rect::from_center_size(area.center(), size),
        scale,
    };
    let mat = view.mat;

    let dark = ui.visuals().dark_mode;
    let (fill, minor, major) = if dark {
        (
            Color32::from_rgb(34, 40, 46),
            Color32::from_gray(48),
            Color32::from_gray(70),
        )
    } else {
        (
            Color32::from_rgb(244, 241, 234),
            Color32::from_gray(222),
            Color32::from_gray(190),
        )
    };
    let c = Colors::new(ui);
    let font = FontId::proportional(11.0);

    painter.rect_filled(mat, CornerRadius::same(3), fill);
    let mut d = 10;
    while (d as f64) < MAT_LENGTH_MM {
        let col = if d % 50 == 0 { major } else { minor };
        if (d as f64) < MAT_WIDTH_MM {
            let x = mat.left() + d as f32 * scale;
            painter.line_segment(
                [Pos2::new(x, mat.top()), Pos2::new(x, mat.bottom())],
                Stroke::new(1.0, col),
            );
        }
        let y = mat.top() + d as f32 * scale;
        painter.line_segment(
            [Pos2::new(mat.left(), y), Pos2::new(mat.right(), y)],
            Stroke::new(1.0, col),
        );
        if d % 50 == 0 {
            if (d as f64) < MAT_WIDTH_MM {
                painter.text(
                    view.to_screen((d as f64, 0.0)) - Vec2::Y * 4.0,
                    Align2::CENTER_BOTTOM,
                    d,
                    font.clone(),
                    c.text,
                );
            }
            painter.text(
                view.to_screen((0.0, d as f64)) - Vec2::X * 6.0,
                Align2::RIGHT_CENTER,
                d,
                font.clone(),
                c.text,
            );
        }
        d += 10;
    }
    painter.rect_stroke(
        mat,
        CornerRadius::same(3),
        Stroke::new(1.0, major),
        egui::StrokeKind::Outside,
    );
    painter.text(
        mat.left_top() - Vec2::new(6.0, 4.0),
        Align2::RIGHT_BOTTOM,
        "mm",
        font.clone(),
        c.text,
    );
    painter.text(
        mat.center_bottom() + Vec2::Y * 6.0,
        Align2::CENTER_TOP,
        "↓ the mat rolls this way",
        font.clone(),
        c.text,
    );
    // the blade's start point: top right, where the head parks
    painter.circle_filled(mat.right_top(), 4.0, c.error);
    painter.text(
        mat.right_top() + Vec2::new(8.0, 0.0),
        Align2::LEFT_CENTER,
        "blade\nstart",
        font,
        c.text,
    );
    view
}

/// Dashed blade-up moves between the plan's paths.
pub fn draw_travel(painter: &Painter, view: &MatView, plan: &Plan, color: Color32) {
    let mut pos = view.to_screen(machine_to_mat((0, 0)));
    for part in &plan.parts {
        for p in &part.job.paths {
            let start = view.to_screen(machine_to_mat(p[0]));
            if start.distance(pos) > 1.0 {
                painter.extend(Draw::dashed_line(
                    &[pos, start],
                    Stroke::new(1.0, color.gamma_multiply(0.6)),
                    4.0,
                    4.0,
                ));
            }
            painter.circle_filled(start, 2.0, color);
            pos = view.to_screen(machine_to_mat(p[p.len() - 1]));
        }
    }
}

pub fn draw_blade(painter: &Painter, view: &MatView, steps: (i32, i32), color: Color32) {
    let p = view.to_screen(machine_to_mat(steps));
    painter.circle(p, 6.0, color.gamma_multiply(0.4), Stroke::new(2.0, color));
}

pub fn draw_selection(
    painter: &Painter,
    view: &MatView,
    bbox: (f64, f64, f64, f64),
    color: Color32,
) {
    let r = view.rect(bbox).expand(3.0);
    painter.extend(Draw::dashed_line(
        &[
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ],
        Stroke::new(1.0, color),
        3.0,
        3.0,
    ));
    painter.text(
        r.center_bottom() + Vec2::Y * 4.0,
        Align2::CENTER_TOP,
        format!("{:.1} × {:.1} mm", bbox.2, bbox.3),
        FontId::proportional(11.0),
        color,
    );
}

/// Something that can be selected and dragged on the mat by its bounding box.
pub trait Placeable {
    fn id(&self) -> u64;
    /// (u, v, width, height) in mat mm.
    fn bbox(&self) -> (f64, f64, f64, f64);
    fn set_pos(&mut self, u: f64, v: f64);
}

pub struct Drag {
    id: u64,
    start: Point,
    pointer: Pos2,
}

#[allow(clippy::too_many_arguments)]
/// Click to select, drag to move. `hittable` filters out things that can't be picked (hidden layers).
pub fn interact<T: Placeable>(
    ui: &egui::Ui,
    resp: &Response,
    view: &MatView,
    drag: &mut Option<Drag>,
    snap: bool,
    items: &mut [T],
    hittable: impl Fn(&T) -> bool,
    selected: &mut Option<u64>,
) {
    let hit = |items: &[T], p: Pos2| -> Option<u64> {
        let (u, v) = view.to_mat(p);
        // smallest box first, so a shape inside another one can still be picked
        items
            .iter()
            .filter(|t| hittable(t))
            .filter(|t| {
                let (x, y, w, h) = t.bbox();
                u >= x && u <= x + w && v >= y && v <= y + h
            })
            .min_by(|a, b| {
                let (_, _, aw, ah) = a.bbox();
                let (_, _, bw, bh) = b.bbox();
                (aw * ah).total_cmp(&(bw * bh))
            })
            .map(|t| t.id())
    };

    if resp.drag_started()
        && let Some(p) = resp.interact_pointer_pos()
        && let Some(id) = hit(items, p)
    {
        let t = items.iter().find(|t| t.id() == id).unwrap();
        let (u, v, _, _) = t.bbox();
        *selected = Some(id);
        *drag = Some(Drag {
            id,
            start: (u, v),
            pointer: p,
        });
    }
    if let (Some(d), Some(p)) = (drag.as_ref(), resp.interact_pointer_pos()) {
        let delta = (p - d.pointer) / view.scale;
        let (mut u, mut v) = (d.start.0 + delta.x as f64, d.start.1 + delta.y as f64);
        if snap {
            (u, v) = (u.round(), v.round());
        }
        if let Some(t) = items.iter_mut().find(|t| t.id() == d.id) {
            t.set_pos(u, v);
        }
    }
    if resp.drag_stopped() {
        *drag = None;
    }
    if resp.clicked() {
        *selected = resp.interact_pointer_pos().and_then(|p| hit(items, p));
    }
    if let Some(p) = resp.hover_pos()
        && hit(items, p).is_some()
    {
        ui.ctx().set_cursor_icon(if drag.is_some() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }
}

/// Keyboard: Delete/Backspace and arrow nudges (shift: 10 mm). None while typing in a field.
pub fn keys(ctx: &egui::Context) -> Option<(bool, f64, f64)> {
    if ctx.memory(|m| m.focused().is_some()) {
        return None;
    }
    Some(ctx.input(|i| {
        let step = if i.modifiers.shift { 10.0 } else { 1.0 };
        let mut d = (0.0, 0.0);
        if i.key_pressed(Key::ArrowLeft) {
            d.0 -= step;
        }
        if i.key_pressed(Key::ArrowRight) {
            d.0 += step;
        }
        if i.key_pressed(Key::ArrowUp) {
            d.1 -= step;
        }
        if i.key_pressed(Key::ArrowDown) {
            d.1 += step;
        }
        (
            i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
            d.0,
            d.1,
        )
    }))
}

pub fn outside_mat((u, v, w, h): (f64, f64, f64, f64)) -> bool {
    let eps = 1e-6;
    u < -eps || v < -eps || u + w > MAT_WIDTH_MM + eps || v + h > MAT_LENGTH_MM + eps
}
