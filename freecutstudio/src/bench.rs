//! The test bench: simple shapes and pressure ladders, to try out a material before cutting
//! the real thing. Settings start from a material and can be saved back to it.

use eframe::egui::{self, FontId, Sense, Stroke, Vec2};

use crate::job::{self, CutSettings, MAT_LENGTH_MM, MAT_WIDTH_MM, Plan, PlanPart};
use crate::mat::{self, Colors, Drag, MatView, Placeable};
use crate::materials::{Library, Tool, ToolSettings};
use crate::shapes::{Shape, ShapeKind};

impl Placeable for Shape {
    fn id(&self) -> u64 {
        self.id
    }
    fn bbox(&self) -> (f64, f64, f64, f64) {
        let (w, h) = self.size();
        (self.u, self.v, w, h)
    }
    fn set_pos(&mut self, u: f64, v: f64) {
        (self.u, self.v) = (u, v);
    }
}

struct Ladder {
    largest: f64,
    count: u32,
    pressure: i32,
    step: i32,
}

pub struct Bench {
    shapes: Vec<Shape>,
    selected: Option<u64>,
    next_id: u64,
    drag: Option<Drag>,
    pub snap: bool,
    material: u64,
    tool: Tool,
    /// Working copy of the settings; starts from the material, saved back on request.
    settings: ToolSettings,
    overcut_mm: f64,
    ladder: Ladder,
}

impl Bench {
    pub fn new(lib: &Library) -> Self {
        let m = &lib.materials[0];
        let mut b = Self {
            shapes: Vec::new(),
            selected: None,
            next_id: 1,
            drag: None,
            snap: true,
            material: m.id,
            tool: Tool::Cut,
            settings: m.cut.clone(),
            overcut_mm: 1.0,
            ladder: Ladder {
                largest: 40.0,
                count: 4,
                pressure: 250,
                step: 50,
            },
        };
        b.add_shape(ShapeKind::Rectangle {
            width: 30.0,
            height: 30.0,
            corner_radius: 0.0,
        });
        b
    }

    fn add_shape(&mut self, kind: ShapeKind) {
        let (w, h) = kind.size();
        // first free spot from the top, 5 mm from the right edge (near the blade's start point)
        let u = (MAT_WIDTH_MM - 5.0 - w).max(0.0).round();
        let mut v = 5.0;
        while self.shapes.iter().any(|s| {
            let (x, y, sw, sh) = s.bbox();
            x < u + w && x + sw > u && y < v + h && y + sh > v
        }) && v + h < MAT_LENGTH_MM
        {
            v += 5.0;
        }
        self.selected = Some(self.push(kind, u, v, None));
    }

    fn push(&mut self, kind: ShapeKind, u: f64, v: f64, pressure: Option<i32>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.shapes.push(Shape {
            id,
            kind,
            u,
            v,
            pressure,
        });
        id
    }

    /// Nested squares, each `step` lighter than the next smaller one: the first square that
    /// comes out cleanly gives the pressure for this material.
    fn add_ladder(&mut self) {
        let Ladder {
            largest,
            count,
            pressure,
            step,
        } = self.ladder;
        let u0 = (MAT_WIDTH_MM - 5.0 - largest).max(0.0).round();
        let v0 = self
            .shapes
            .iter()
            .map(|s| s.bbox())
            .filter(|&(x, _, w, _)| x < u0 + largest && x + w > u0)
            .map(|(_, y, _, h)| y + h + 5.0)
            .fold(5.0, f64::max)
            .round();
        for i in 0..count {
            let size = largest - 10.0 * i as f64;
            if size < 2.0 {
                break;
            }
            let inset = (largest - size) / 2.0;
            let p = (pressure - step * i as i32).clamp(0, 1023);
            self.push(
                ShapeKind::Rectangle {
                    width: size,
                    height: size,
                    corner_radius: 0.0,
                },
                u0 + inset,
                v0 + inset,
                Some(p),
            );
        }
        self.selected = None;
    }

    fn selected_mut(&mut self) -> Option<&mut Shape> {
        let id = self.selected?;
        self.shapes.iter_mut().find(|s| s.id == id)
    }

    pub fn plan(&self, unload: bool) -> Result<Plan, String> {
        // one part per pressure; parts with smaller shapes first, so inner squares are cut first
        let mut groups: Vec<(i32, Vec<&Shape>)> = Vec::new();
        for s in &self.shapes {
            let p = s.pressure.unwrap_or(self.settings.pressure);
            match groups.iter_mut().find(|(gp, _)| *gp == p) {
                Some((_, g)) => g.push(s),
                None => groups.push((p, vec![s])),
            }
        }
        let biggest = |g: &[&Shape]| {
            g.iter()
                .map(|s| s.size().0 * s.size().1)
                .fold(0.0, f64::max)
        };
        groups.sort_by(|a, b| biggest(&a.1).total_cmp(&biggest(&b.1)));

        let mut parts = Vec::new();
        for (pressure, shapes) in &groups {
            let settings = CutSettings {
                speed: self.settings.speed,
                pressure: *pressure,
                passes: self.settings.passes,
                overcut_mm: if self.tool == Tool::Cut {
                    self.overcut_mm
                } else {
                    0.0
                },
                ..Default::default()
            };
            let polys = shapes.iter().flat_map(|s| s.polylines()).collect();
            let job = job::build(polys, &settings).map_err(|e| e.to_string())?;
            let label = if groups.len() > 1 {
                format!("pressure {pressure}")
            } else {
                "test".into()
            };
            parts.push(PlanPart {
                label,
                pause_before: false,
                job,
            });
        }
        if parts.is_empty() {
            return Err(job::JobError::Empty.to_string());
        }
        Ok(Plan { parts, unload })
    }

    // ------------------------------------------------------------------ panels

    pub fn side_panel(&mut self, ui: &mut egui::Ui, lib: &mut Library, busy: bool) {
        ui.add_enabled_ui(!busy, |ui| {
            ui.heading("Material");
            let before = (self.material, self.tool);
            lib.picker(ui, "bench_material", &mut self.material);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tool, Tool::Cut, "Cut");
                ui.selectable_value(&mut self.tool, Tool::Score, "Score");
            });
            let m = lib.get(self.material).clone();
            if before != (self.material, self.tool) {
                self.settings = m.settings(self.tool).clone();
            }
            ui.label(format!("Set the blade dial to {}.", m.blade));
            crate::materials::tool_editor(ui, "bench", &mut self.settings);
            if self.tool == Tool::Cut {
                ui.horizontal(|ui| {
                    ui.label("Overcut").on_hover_text("Cut past the start of closed shapes so they come loose.");
                    ui.add(egui::DragValue::new(&mut self.overcut_mm).range(0.0..=5.0).speed(0.1).suffix(" mm"));
                });
            }
            let changed = &self.settings != m.settings(self.tool);
            ui.horizontal(|ui| {
                let name = m.name.clone();
                if ui
                    .add_enabled(changed, egui::Button::new(format!("Save to {}", self.tool.label().to_lowercase())))
                    .on_hover_text(format!("Store these settings in \"{name}\""))
                    .clicked()
                    && let Some(m) = lib.get_mut(self.material)
                {
                    *match self.tool {
                        Tool::Cut => &mut m.cut,
                        Tool::Score => &mut m.score,
                    } = self.settings.clone();
                }
                if ui.add_enabled(changed, egui::Button::new("Reset")).clicked() {
                    self.settings = lib.get(self.material).settings(self.tool).clone();
                }
            });

            ui.add_space(8.0);
            ui.heading("Add");
            ui.horizontal_wrapped(|ui| {
                if ui.button("▢ Square").clicked() {
                    self.add_shape(ShapeKind::Rectangle { width: 30.0, height: 30.0, corner_radius: 0.0 });
                }
                if ui.button("▭ Rectangle").clicked() {
                    self.add_shape(ShapeKind::Rectangle { width: 50.0, height: 25.0, corner_radius: 0.0 });
                }
                if ui.button("◯ Circle").clicked() {
                    self.add_shape(ShapeKind::Circle { diameter: 30.0 });
                }
                if ui.button("⬡ Polygon").clicked() {
                    self.add_shape(ShapeKind::Polygon { sides: 6, diameter: 30.0 });
                }
                if ui.button("☆ Star").clicked() {
                    self.add_shape(ShapeKind::Star { points: 5, diameter: 40.0, inner_ratio: 0.45 });
                }
            });

            ui.add_space(4.0);
            egui::CollapsingHeader::new("Pressure ladder").default_open(true).show(ui, |ui| {
                ui.label("Nested squares, each one cut with more pressure than the one around it. The first square that comes out cleanly gives your setting.");
                egui::Grid::new("ladder").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    let l = &mut self.ladder;
                    ui.label("Largest square");
                    ui.add(egui::DragValue::new(&mut l.largest).range(10.0..=140.0).suffix(" mm"));
                    ui.end_row();
                    ui.label("Squares").on_hover_text("Each one 10 mm smaller");
                    ui.add(egui::DragValue::new(&mut l.count).range(2..=8));
                    ui.end_row();
                    ui.label("Largest at pressure");
                    ui.add(egui::DragValue::new(&mut l.pressure).range(0..=1023));
                    ui.end_row();
                    ui.label("Each smaller one");
                    ui.add(egui::DragValue::new(&mut l.step).range(0..=300).prefix("−"));
                    ui.end_row();
                });
                let l = &self.ladder;
                let n = l.count.min(((l.largest - 2.0) / 10.0) as u32 + 1);
                let list: Vec<String> = (0..n)
                    .map(|i| format!("{:.0} mm @ {}", l.largest - 10.0 * i as f64, (l.pressure - l.step * i as i32).clamp(0, 1023)))
                    .collect();
                ui.weak(list.join(", "));
                if ui.button("Add pressure ladder").clicked() {
                    self.add_ladder();
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading("Shapes");
                if ui.add_enabled(!self.shapes.is_empty(), egui::Button::new("Clear")).clicked() {
                    self.shapes.clear();
                    self.selected = None;
                }
            });
            if self.shapes.is_empty() {
                ui.weak("Nothing on the mat yet.");
            }
            for s in &self.shapes {
                let (w, h) = s.size();
                let mut text = format!("{}  {:.0} × {:.0} mm", s.kind.label(), w, h);
                if let Some(p) = s.pressure {
                    text += &format!("  @ {p}");
                }
                if ui.selectable_label(self.selected == Some(s.id), text).clicked() {
                    self.selected = Some(s.id);
                }
            }

            ui.add_space(8.0);
            let snap = self.snap;
            let default_pressure = self.settings.pressure;
            let mut action = None;
            if let Some(shape) = self.selected_mut() {
                ui.separator();
                ui.heading(shape.kind.label());
                shape_editor(ui, shape, snap, default_pressure);
                ui.horizontal(|ui| {
                    if ui.button("Duplicate").clicked() {
                        action = Some(true);
                    }
                    if ui.button("Delete").clicked() {
                        action = Some(false);
                    }
                });
            } else {
                ui.weak("Select a shape to change it. Drag shapes on the mat to move them.");
            }
            match action {
                Some(true) => {
                    if let Some(s) = self.selected_mut().cloned() {
                        self.selected = Some(self.push(s.kind, s.u + 5.0, s.v + 5.0, s.pressure));
                    }
                }
                Some(false) => self.delete_selected(),
                None => {}
            }
        });
    }

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.shapes.retain(|s| s.id != id);
        }
    }

    pub fn canvas(
        &mut self,
        ui: &mut egui::Ui,
        plan: Option<&Plan>,
        blade: Option<(i32, i32)>,
        show_travel: bool,
    ) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let view: MatView = mat::draw_mat(ui, &painter, resp.rect);
        let c = Colors::new(ui);
        if show_travel && let Some(plan) = plan {
            mat::draw_travel(&painter, &view, plan, c.error);
        }
        for s in &self.shapes {
            let selected = self.selected == Some(s.id);
            let color = if mat::outside_mat(s.bbox()) {
                c.error
            } else if selected {
                c.selected
            } else {
                c.cut
            };
            for pl in s.polylines() {
                view.polyline(
                    &painter,
                    &pl,
                    Stroke::new(if selected { 2.0 } else { 1.5 }, color),
                );
            }
            if let Some(p) = s.pressure {
                let r = view.rect(s.bbox());
                painter.text(
                    r.left_top() + Vec2::new(3.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    p,
                    FontId::proportional(10.0),
                    color.gamma_multiply(0.8),
                );
            }
            if selected {
                mat::draw_selection(&painter, &view, s.bbox(), c.selected);
            }
        }
        if let Some(pos) = blade {
            mat::draw_blade(&painter, &view, pos, c.selected);
            return;
        }
        mat::interact(
            ui,
            &resp,
            &view,
            &mut self.drag,
            self.snap,
            &mut self.shapes,
            |_| true,
            &mut self.selected,
        );
        if let Some((del, dx, dy)) = mat::keys(ui.ctx()) {
            if del {
                self.delete_selected();
            } else if let Some(s) = self.selected_mut() {
                s.u += dx;
                s.v += dy;
            }
        }
    }
}

fn mm(v: &mut f64, lo: f64, hi: f64, step: f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .range(lo..=hi)
        .speed(step)
        .suffix(" mm")
        .max_decimals(2)
}

fn shape_editor(ui: &mut egui::Ui, shape: &mut Shape, snap: bool, default_pressure: i32) {
    let step = if snap { 1.0 } else { 0.1 };
    egui::Grid::new("props")
        .num_columns(2)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            ui.label("From left edge");
            ui.add(mm(&mut shape.u, -500.0, 500.0, step));
            ui.end_row();
            ui.label("From top");
            ui.add(mm(&mut shape.v, -500.0, 500.0, step));
            ui.end_row();
            match &mut shape.kind {
                ShapeKind::Rectangle {
                    width,
                    height,
                    corner_radius,
                } => {
                    ui.label("Width");
                    ui.add(mm(width, 1.0, MAT_LENGTH_MM, step));
                    ui.end_row();
                    ui.label("Height");
                    ui.add(mm(height, 1.0, MAT_LENGTH_MM, step));
                    ui.end_row();
                    let max_r = width.min(*height) / 2.0;
                    ui.label("Corner radius");
                    ui.add(mm(corner_radius, 0.0, max_r, step));
                    ui.end_row();
                }
                ShapeKind::Circle { diameter } => {
                    ui.label("Diameter");
                    ui.add(mm(diameter, 1.0, MAT_LENGTH_MM, step));
                    ui.end_row();
                }
                ShapeKind::Polygon { sides, diameter } => {
                    ui.label("Sides");
                    ui.add(egui::DragValue::new(sides).range(3..=24));
                    ui.end_row();
                    ui.label("Diameter");
                    ui.add(mm(diameter, 1.0, MAT_LENGTH_MM, step));
                    ui.end_row();
                }
                ShapeKind::Star {
                    points,
                    diameter,
                    inner_ratio,
                } => {
                    ui.label("Points");
                    ui.add(egui::DragValue::new(points).range(3..=24));
                    ui.end_row();
                    ui.label("Diameter");
                    ui.add(mm(diameter, 1.0, MAT_LENGTH_MM, step));
                    ui.end_row();
                    ui.label("Inner size");
                    ui.add(egui::Slider::new(inner_ratio, 0.1..=0.9));
                    ui.end_row();
                }
            }
            ui.label("Own pressure");
            ui.horizontal(|ui| {
                let mut own = shape.pressure.is_some();
                if ui.checkbox(&mut own, "").changed() {
                    shape.pressure = own.then_some(default_pressure);
                }
                if let Some(p) = &mut shape.pressure {
                    ui.add(egui::DragValue::new(p).range(0..=1023));
                }
            });
            ui.end_row();
        });
    let (w, _) = shape.size();
    if ui.button("Center across").clicked() {
        shape.u = ((MAT_WIDTH_MM - w) / 2.0 * 10.0).round() / 10.0;
    }
}
