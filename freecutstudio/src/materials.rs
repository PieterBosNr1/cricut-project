//! A library of materials with tested cut and score settings, saved as JSON.

use std::path::PathBuf;

use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolSettings {
    /// 0 = maximum pressure, 1023 = minimum.
    pub pressure: i32,
    /// Lower = faster; 100 is safe, below 60 the motors skip steps.
    pub speed: i32,
    pub passes: u32,
    /// Confirmed on the machine.
    pub tested: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: u64,
    pub name: String,
    /// The dial on the blade holder (higher = more blade sticking out). Mechanical: set by hand.
    pub blade: u32,
    pub cut: ToolSettings,
    pub score: ToolSettings,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    Cut,
    Score,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::Cut => "Cut",
            Tool::Score => "Score",
        }
    }
}

impl Material {
    pub fn settings(&self, tool: Tool) -> &ToolSettings {
        match tool {
            Tool::Cut => &self.cut,
            Tool::Score => &self.score,
        }
    }

    pub fn summary(&self, tool: Tool) -> String {
        let s = self.settings(tool);
        format!(
            "blade {} · pressure {} · speed {}{}{}",
            self.blade,
            s.pressure,
            s.speed,
            if s.passes > 1 {
                format!(" · {} passes", s.passes)
            } else {
                String::new()
            },
            if s.tested {
                " · ✔ tested"
            } else {
                " · untested"
            }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub materials: Vec<Material>,
    #[serde(skip)]
    saved: Option<Vec<Material>>,
}

fn tool(pressure: i32, speed: i32, passes: u32, tested: bool) -> ToolSettings {
    ToolSettings {
        pressure,
        speed,
        passes,
        tested,
    }
}

impl Default for Library {
    /// Starting points from the measurements in cricut-python/FLASHING-WITH-ARDUINO.md, step 9.
    fn default() -> Self {
        let materials = vec![
            Material {
                id: 1,
                name: "Cardstock 0.3 mm".into(),
                blade: 6,
                cut: tool(150, 100, 1, true),
                score: tool(450, 100, 1, false),
                notes: "Blade 6: pressure 200 did not go through, 150 cut cleanly (4 Dec 2026).".into(),
            },
            Material {
                id: 2,
                name: "Printer paper 80 g".into(),
                blade: 3,
                cut: tool(200, 100, 1, false),
                score: tool(500, 100, 1, false),
                notes: "Blade 3: pressure 700 → 250 only scored, deeper as the number dropped. \
                        Blade 1 did nothing. Cutting needs more blade or pressure: run a pressure ladder."
                    .into(),
            },
            Material {
                id: 3,
                name: "Thin cardboard (untested)".into(),
                blade: 6,
                cut: tool(100, 120, 2, false),
                score: tool(400, 100, 1, false),
                notes: "A guess to start from. Run a pressure ladder on a scrap first.".into(),
            },
        ];
        Self {
            saved: Some(materials.clone()),
            materials,
        }
    }
}

/// Where the app keeps its own files (materials, key names).
pub fn data_dir() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let dir = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Freecut Studio")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?).join("Freecut Studio")
    } else {
        home.join(".local/share/freecut-studio")
    };
    Some(dir)
}

fn path() -> Option<PathBuf> {
    Some(data_dir()?.join("materials.json"))
}

impl Library {
    pub fn load() -> Self {
        let lib = path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|d| serde_json::from_slice::<Library>(&d).ok())
            .filter(|l| !l.materials.is_empty());
        match lib {
            Some(mut l) => {
                l.saved = Some(l.materials.clone());
                l
            }
            None => Self::default(),
        }
    }

    pub fn file_path() -> String {
        path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "?".into())
    }

    /// Save when something changed since the last save. Returns an error message on failure.
    pub fn save_if_changed(&mut self) -> Option<String> {
        if self.saved.as_ref() == Some(&self.materials) {
            return None;
        }
        self.saved = Some(self.materials.clone());
        let p = path()?;
        let res = std::fs::create_dir_all(p.parent()?)
            .and_then(|_| std::fs::write(&p, serde_json::to_vec_pretty(self).unwrap()));
        res.err()
            .map(|e| format!("Could not save the materials to {}: {e}", p.display()))
    }

    pub fn get(&self, id: u64) -> &Material {
        self.materials
            .iter()
            .find(|m| m.id == id)
            .unwrap_or(&self.materials[0])
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Material> {
        self.materials.iter_mut().find(|m| m.id == id)
    }

    pub fn next_id(&self) -> u64 {
        self.materials.iter().map(|m| m.id).max().unwrap_or(0) + 1
    }

    pub fn add(&mut self, mut m: Material) -> u64 {
        m.id = self.next_id();
        let id = m.id;
        self.materials.push(m);
        id
    }

    /// A combo box to pick a material.
    pub fn picker(&self, ui: &mut egui::Ui, id_salt: &str, selected: &mut u64) {
        let current = self.get(*selected).name.clone();
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(current)
            .width(200.0)
            .show_ui(ui, |ui| {
                for m in &self.materials {
                    ui.selectable_value(selected, m.id, &m.name);
                }
            });
    }
}

/// The materials window: list on the left, editor on the right.
pub struct LibraryWindow {
    pub open: bool,
    selected: u64,
}

impl Default for LibraryWindow {
    fn default() -> Self {
        Self {
            open: false,
            selected: 1,
        }
    }
}

impl LibraryWindow {
    pub fn open_at(&mut self, id: u64) {
        self.open = true;
        self.selected = id;
    }

    pub fn show(&mut self, ctx: &egui::Context, lib: &mut Library) {
        let mut open = self.open;
        egui::Window::new("Materials").open(&mut open).default_width(560.0).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(180.0);
                    for m in &lib.materials {
                        let tested = m.cut.tested || m.score.tested;
                        let label = if tested { format!("✔ {}", m.name) } else { m.name.clone() };
                        if ui.selectable_label(self.selected == m.id, label).clicked() {
                            self.selected = m.id;
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("New").clicked() {
                            let mut m = lib.get(self.selected).clone();
                            m.name = "New material".into();
                            m.notes.clear();
                            m.cut.tested = false;
                            m.score.tested = false;
                            self.selected = lib.add(m);
                        }
                        if ui.button("Duplicate").clicked() {
                            let mut m = lib.get(self.selected).clone();
                            m.name = format!("{} (copy)", m.name);
                            self.selected = lib.add(m);
                        }
                        if ui.add_enabled(lib.materials.len() > 1, egui::Button::new("Delete")).clicked() {
                            lib.materials.retain(|m| m.id != self.selected);
                            self.selected = lib.materials[0].id;
                        }
                    });
                    ui.add_space(6.0);
                    ui.small(format!("Saved in {}", Library::file_path()));
                });
                ui.separator();
                ui.vertical(|ui| {
                    let Some(m) = lib.get_mut(self.selected) else { return };
                    egui::Grid::new("material").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut m.name);
                        ui.end_row();
                        ui.label("Blade dial").on_hover_text(
                            "The dial on top of the blade holder: higher = more blade. Set it by hand.",
                        );
                        ui.add(egui::Slider::new(&mut m.blade, 1..=6));
                        ui.end_row();
                    });
                    for (title, t) in [("Cut", &mut m.cut), ("Score", &mut m.score)] {
                        ui.add_space(6.0);
                        ui.strong(title);
                        tool_editor(ui, title, t);
                    }
                    ui.add_space(6.0);
                    ui.label("Notes");
                    ui.add(egui::TextEdit::multiline(&mut m.notes).desired_rows(3).desired_width(f32::INFINITY));
                });
            });
        });
        self.open = open;
    }
}

pub fn tool_editor(ui: &mut egui::Ui, id: &str, t: &mut ToolSettings) {
    egui::Grid::new(("tool", id))
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("Pressure")
                .on_hover_text("0 = maximum, 1023 = minimum.");
            ui.add(egui::Slider::new(&mut t.pressure, 0..=1023));
            ui.end_row();
            ui.label("Speed")
                .on_hover_text("Lower = faster. 100 is safe; below 60 the motors skip steps.");
            ui.add(egui::Slider::new(&mut t.speed, 60..=250));
            ui.end_row();
            ui.label("Passes");
            ui.add(egui::DragValue::new(&mut t.passes).range(1..=5));
            ui.end_row();
            ui.label("");
            ui.checkbox(&mut t.tested, "Tested on the machine");
            ui.end_row();
        });
}

/// Colour for a tested / untested hint.
pub fn tested_color(tested: bool) -> Color32 {
    if tested {
        Color32::from_rgb(40, 170, 80)
    } else {
        Color32::from_rgb(210, 150, 30)
    }
}
