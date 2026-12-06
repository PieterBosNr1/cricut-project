//! The machine's keypad, as far as the computer can see it.
//!
//! The Freecut firmware scans a 5 × 16 key matrix (row 0 is the top). It handles two keys
//! itself (load and unload paper) and reports every other key over USB as
//! `# unknown key 2e`, where the code is `row * 16 + column`. Columns 0–13 are the overlay
//! keys, column 14 holds the grey keys (right, left, CUT, up, down). STOP is wired straight to
//! the processor; Freecut 0.2 and later report it as `# stop`. The three dials are never
//! reported.
//!
//! This window shows those codes live, so you can find out which printed key sends which
//! code, and give the keys names. Names are saved in `keypad.json` next to the materials.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Shape, Stroke, Vec2};

pub const ROWS: u8 = 5;
/// Keys the firmware handles itself; it never reports them.
pub const LOAD_PAPER: u8 = 0x4c;
pub const UNLOAD_PAPER: u8 = 0x4d;
/// The name of the key that continues a paused job.
pub const CONTINUE_NAME: &str = "CUT";

const FLASH: Duration = Duration::from_millis(700);

/// Columns 0–13 are the printed overlay; column 14 is the round pad, column 15 is unused.
const OVERLAY_COLS: u8 = 14;
const CUT_KEY: u8 = 0x2e;
/// STOP isn't in the key matrix; this code stands for it here (the matrix ends at 0x4f).
const STOP_KEY: u8 = 0xff;
/// The pad's arrows and where they sit (screen angle, 0 = right, y points down).
const ARROWS: [(u8, f32); 4] = [
    (0x0e, 0.0),                            // right
    (0x4e, std::f32::consts::FRAC_PI_2),    // down
    (0x1e, std::f32::consts::PI),           // left
    (0x3e, -std::f32::consts::FRAC_PI_2),   // up
];
const RING_OUTER: f32 = 72.0;
const RING_INNER: f32 = 32.0;
const CUT_R: f32 = 28.0;
const STOP_R: f32 = 24.0;
/// Half the gap between two arrow segments, in radians.
const GAP: f32 = 0.05;

/// The pad key under a point, relative to the pad's centre.
fn pad_key(d: Vec2) -> Option<u8> {
    let r = d.length();
    if r <= CUT_R {
        return Some(CUT_KEY);
    }
    if !(RING_INNER..=RING_OUTER).contains(&r) {
        return None;
    }
    let a = d.angle();
    ARROWS
        .iter()
        .min_by(|x, y| {
            let dx = angle_between(a, x.1);
            let dy = angle_between(a, y.1);
            dx.total_cmp(&dy)
        })
        .map(|(code, _)| *code)
}

fn angle_between(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d)
}

pub struct KeypadWindow {
    pub open: bool,
    names: BTreeMap<u8, String>,
    saved: BTreeMap<u8, String>,
    started: Instant,
    last: Option<(u8, Instant)>,
    selected: Option<u8>,
    counts: BTreeMap<u8, u32>,
    presses: Vec<(f32, u8)>,
    heard: Vec<(f32, String)>,
    pub follow_selected: bool,
}

impl Default for KeypadWindow {
    fn default() -> Self {
        let names = load().unwrap_or_else(default_names);
        Self {
            open: false,
            saved: names.clone(),
            names,
            started: Instant::now(),
            last: None,
            selected: None,
            counts: BTreeMap::new(),
            presses: Vec::new(),
            heard: Vec::new(),
            follow_selected: true,
        }
    }
}

/// Column 14, the grey keys: checked on the machine (6 December 2026).
fn default_names() -> BTreeMap<u8, String> {
    [
        (0x0e, "Right"),
        (0x1e, "Left"),
        (0x2e, CONTINUE_NAME),
        (0x3e, "Up"),
        (0x4e, "Down"),
        (LOAD_PAPER, "Load paper"),
        (UNLOAD_PAPER, "Unload paper"),
    ]
    .into_iter()
    .map(|(k, n)| (k, n.to_string()))
    .collect()
}

fn path() -> Option<PathBuf> {
    Some(crate::materials::data_dir()?.join("keypad.json"))
}

fn load() -> Option<BTreeMap<u8, String>> {
    let data = std::fs::read(path()?).ok()?;
    let named: BTreeMap<String, String> = serde_json::from_slice(&data).ok()?;
    Some(
        named
            .into_iter()
            .filter_map(|(k, n)| Some((u8::from_str_radix(&k, 16).ok()?, n)))
            .collect(),
    )
}

pub fn code_text(code: u8) -> String {
    format!("{code:02x}")
}

impl KeypadWindow {
    pub fn name(&self, code: u8) -> Option<&str> {
        if code == STOP_KEY {
            return Some("STOP");
        }
        self.names
            .get(&code)
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
    }

    /// The key named "CUT", which continues a paused job.
    pub fn is_continue(&self, code: u8) -> bool {
        self.name(code)
            .is_some_and(|n| n.eq_ignore_ascii_case(CONTINUE_NAME))
    }

    /// "2e (CUT)" or "2e".
    pub fn describe(&self, code: u8) -> String {
        match self.name(code) {
            Some(n) => format!("{} ({n})", code_text(code)),
            None => code_text(code),
        }
    }

    pub fn pressed(&mut self, code: u8) {
        let now = Instant::now();
        self.last = Some((code, now));
        if self.follow_selected {
            self.selected = Some(code);
        }
        *self.counts.entry(code).or_default() += 1;
        self.presses
            .push((now.duration_since(self.started).as_secs_f32(), code));
        if self.presses.len() > 200 {
            self.presses.remove(0);
        }
    }

    /// The STOP button, reported by Freecut 0.2 and later.
    pub fn stop_pressed(&mut self) {
        self.pressed(STOP_KEY);
    }

    pub fn heard(&mut self, line: String) {
        self.heard
            .push((self.started.elapsed().as_secs_f32(), line));
        if self.heard.len() > 100 {
            self.heard.remove(0);
        }
    }

    /// Save the key names when they changed. Returns an error message on failure.
    pub fn save_if_changed(&mut self) -> Option<String> {
        if self.names == self.saved {
            return None;
        }
        self.saved = self.names.clone();
        let p = path()?;
        let named: BTreeMap<String, &String> = self
            .names
            .iter()
            .filter(|(_, n)| !n.trim().is_empty())
            .map(|(k, n)| (code_text(*k), n))
            .collect();
        let res = std::fs::create_dir_all(p.parent()?)
            .and_then(|_| std::fs::write(&p, serde_json::to_vec_pretty(&named).unwrap()));
        res.err()
            .map(|e| format!("Could not save the key names to {}: {e}", p.display()))
    }

    pub fn show(&mut self, ctx: &egui::Context, connected: bool) {
        let mut open = self.open;
        egui::Window::new("Keypad")
            .open(&mut open)
            .default_width(700.0)
            .resizable(true)
            .show(ctx, |ui| self.contents(ui, connected));
        self.open = open;
        if self.last.is_some_and(|(_, t)| t.elapsed() < FLASH) {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui, connected: bool) {
        if !connected {
            ui.colored_label(
                Color32::from_rgb(200, 120, 0),
                "Not connected: connect to the cutter to see its keys.",
            );
        }
        ui.label(
            "Press keys on the machine. Each key the firmware doesn't handle itself lights up \
             here with its code (row × 16 + column). Click a key to name it after what is \
             printed on your overlay.",
        );
        ui.add_space(6.0);
        self.grid(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            legend(
                ui,
                Color32::from_rgb(70, 160, 230),
                "handled by the firmware (never reported)",
            );
            legend(ui, Color32::from_rgb(60, 170, 90), "pressed at least once");
            legend(ui, Color32::from_gray(110), "not seen yet");
        });
        ui.weak(
            "STOP is reported from Freecut 0.2 on. The size, speed and pressure dials are \
                 never reported. Press only one key at a time: two keys in the same row give \
                 garbage.",
        );
        ui.separator();

        ui.columns(2, |cols| {
            self.editor(&mut cols[0]);
            self.history(&mut cols[1]);
        });
    }

    /// Laid out like the machine: the overlay keys on the left, the round arrow pad with
    /// CUT in the middle and STOP above it on the right.
    fn grid(&mut self, ui: &mut egui::Ui) {
        let flash = self
            .last
            .filter(|(_, t)| t.elapsed() < FLASH)
            .map(|(k, _)| k);
        ui.horizontal_top(|ui| {
            egui::Grid::new("keys")
                .spacing(Vec2::splat(4.0))
                .show(ui, |ui| {
                    for row in 0..ROWS {
                        for col in 0..OVERLAY_COLS {
                            let code = row * 16 + col;
                            self.key_button(ui, code, flash == Some(code));
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(16.0);
            self.pad(ui, flash);
        });
    }

    fn key_fill(&self, code: u8, flashing: bool) -> Color32 {
        let firmware = code == LOAD_PAPER || code == UNLOAD_PAPER;
        if flashing {
            Color32::from_rgb(250, 200, 40)
        } else if firmware {
            Color32::from_rgb(70, 160, 230)
        } else if self.counts.contains_key(&code) {
            Color32::from_rgb(60, 170, 90)
        } else {
            Color32::from_gray(110)
        }
    }

    fn hover_text(&self, code: u8) -> String {
        if code == STOP_KEY {
            let count = self.counts.get(&code).copied().unwrap_or(0);
            return format!(
                "STOP · pressed {count}× · lifts the blade and stops the cut. Freecut 0.1 \
                 does that too, but only 0.2 and later tell the computer."
            );
        }
        let mut hover = format!("code {}", code_text(code));
        if let Some(n) = self.name(code) {
            hover += &format!(" · {n}");
        }
        if code == LOAD_PAPER || code == UNLOAD_PAPER {
            hover += " · the firmware handles this key itself";
        } else {
            let count = self.counts.get(&code).copied().unwrap_or(0);
            hover += &format!(" · pressed {count}×");
        }
        hover
    }

    /// The round pad: four arrow segments around CUT, with STOP up and to the right.
    fn pad(&mut self, ui: &mut egui::Ui, flash: Option<u8>) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(200.0, 200.0), Sense::click());
        let center = rect.min + Vec2::new(85.0, 115.0);
        let stop_center = center + Vec2::new(68.0, -68.0);
        let painter = ui.painter_at(rect);
        let outline = Stroke::new(1.0, ui.visuals().strong_text_color());
        let selected = Stroke::new(2.5, ui.visuals().strong_text_color());

        // STOP: wired straight to the processor, not part of the key matrix
        painter.circle(
            stop_center,
            STOP_R,
            self.key_fill(STOP_KEY, flash == Some(STOP_KEY)),
            if self.selected == Some(STOP_KEY) { selected } else { outline },
        );
        painter.text(
            stop_center,
            Align2::CENTER_CENTER,
            "STOP",
            FontId::proportional(13.0),
            Color32::BLACK,
        );

        for &(code, angle) in &ARROWS {
            let fill = self.key_fill(code, flash == Some(code));
            let a0 = angle - 45.0_f32.to_radians() + GAP;
            let a1 = angle + 45.0_f32.to_radians() - GAP;
            let at = |r: f32, a: f32| center + r * Vec2::angled(a);
            // a ring segment isn't convex, so fill it as a row of thin quads
            const STEPS: usize = 12;
            let mut outer = Vec::with_capacity(STEPS + 1);
            let mut inner = Vec::with_capacity(STEPS + 1);
            for i in 0..=STEPS {
                let a = a0 + (a1 - a0) * i as f32 / STEPS as f32;
                outer.push(at(RING_OUTER, a));
                inner.push(at(RING_INNER, a));
            }
            for i in 0..STEPS {
                painter.add(Shape::convex_polygon(
                    vec![inner[i], outer[i], outer[i + 1], inner[i + 1]],
                    fill,
                    Stroke::NONE,
                ));
            }
            let mut border = outer.clone();
            border.extend(inner.iter().rev());
            let stroke = if self.selected == Some(code) { selected } else { outline };
            painter.add(Shape::closed_line(border, stroke));
            // a small triangle pointing outwards
            let mid = (RING_INNER + RING_OUTER) / 2.0;
            let tip = at(mid + 8.0, angle);
            let side = Vec2::angled(angle + std::f32::consts::FRAC_PI_2) * 6.0;
            let base = at(mid - 4.0, angle);
            painter.add(Shape::convex_polygon(
                vec![tip, base + side, base - side],
                Color32::BLACK,
                Stroke::NONE,
            ));
        }

        let cut_flash = flash == Some(CUT_KEY);
        painter.circle(
            center,
            CUT_R,
            self.key_fill(CUT_KEY, cut_flash),
            if self.selected == Some(CUT_KEY) { selected } else { outline },
        );
        painter.text(
            center,
            Align2::CENTER_CENTER,
            self.name(CUT_KEY).unwrap_or("CUT"),
            FontId::proportional(14.0),
            Color32::BLACK,
        );

        let Some(p) = resp.hover_pos() else {
            return;
        };
        let hit = if (p - stop_center).length() <= STOP_R {
            Some(STOP_KEY)
        } else {
            pad_key(p - center)
        };
        if let Some(code) = hit {
            let clicked = resp.clicked();
            resp.on_hover_text(self.hover_text(code));
            if clicked {
                self.selected = Some(code);
            }
        }
    }

    fn key_button(&mut self, ui: &mut egui::Ui, code: u8, flashing: bool) {
        let fill = self.key_fill(code, flashing);
        let text = match self.name(code) {
            Some(n) => short(n),
            None => code_text(code),
        };
        let mut b = egui::Button::new(RichText::new(text).size(11.0).color(Color32::BLACK))
            .fill(fill)
            .min_size(Vec2::new(38.0, 26.0));
        if self.selected == Some(code) {
            b = b.stroke(Stroke::new(2.0, ui.visuals().strong_text_color()));
        }
        let hover = self.hover_text(code);
        if ui.add(b).on_hover_text(hover).clicked() {
            self.selected = Some(code);
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        ui.strong("Key");
        ui.checkbox(
            &mut self.follow_selected,
            "Select the key pressed on the machine",
        );
        let Some(code) = self.selected else {
            ui.weak("Click a key above, or press one on the machine.");
            return;
        };
        if code == STOP_KEY {
            ui.label("STOP");
            ui.weak(
                "Wired straight to the processor, not part of the key matrix. It lifts the \
                 blade and stops the cut; the app stops sending the rest of the job.",
            );
            return;
        }
        let (row, col) = (code / 16, code % 16);
        ui.label(format!("Code {}: row {row}, column {col}", code_text(code)));
        if code == LOAD_PAPER || code == UNLOAD_PAPER {
            ui.weak("The firmware handles this key itself, so the app never hears it.");
        }
        ui.horizontal(|ui| {
            ui.label("Name");
            let name = self.names.entry(code).or_default();
            ui.add(egui::TextEdit::singleline(name).hint_text("as printed on the overlay"));
        });
        ui.weak(format!(
            "A key named \"{CONTINUE_NAME}\" continues a job that is paused (to change the blade)."
        ));
        let named = self.names.values().filter(|n| !n.trim().is_empty()).count();
        ui.add_space(4.0);
        ui.weak(format!(
            "{named} keys named, {} keys seen.",
            self.counts.len()
        ));
        if ui.button("Forget what was pressed").clicked() {
            self.counts.clear();
            self.presses.clear();
            self.heard.clear();
        }
    }

    fn history(&mut self, ui: &mut egui::Ui) {
        ui.strong("Pressed");
        egui::ScrollArea::vertical()
            .id_salt("presses")
            .max_height(140.0)
            .stick_to_bottom(true)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if self.presses.is_empty() {
                    ui.weak("nothing yet");
                }
                for &(t, code) in &self.presses {
                    ui.monospace(format!("{t:7.1} s  {}", self.describe(code)));
                }
            });
        ui.add_space(4.0);
        ui.strong("Other messages from the machine");
        egui::ScrollArea::vertical()
            .id_salt("heard")
            .max_height(90.0)
            .stick_to_bottom(true)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if self.heard.is_empty() {
                    ui.weak("none");
                }
                for (t, line) in &self.heard {
                    ui.monospace(format!("{t:7.1} s  {line}"));
                }
            });
    }
}

/// A name short enough for a key button.
fn short(name: &str) -> String {
    let n: String = name.chars().take(5).collect();
    if n.len() < name.len() {
        format!("{n}…")
    } else {
        n
    }
}

fn legend(ui: &mut egui::Ui, color: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 2.0, color);
    ui.weak(text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_key_continues() {
        let mut k = KeypadWindow {
            names: default_names(),
            ..Default::default()
        };
        assert!(k.is_continue(0x2e));
        assert!(!k.is_continue(0x0e));
        k.names.insert(0x0e, "cut".into());
        assert!(k.is_continue(0x0e));
        assert_eq!(k.describe(0x2e), "2e (CUT)");
        assert_eq!(k.describe(0x05), "05");
    }

    #[test]
    fn the_pad_is_laid_out_like_the_machine() {
        assert_eq!(pad_key(Vec2::ZERO), Some(CUT_KEY));
        assert_eq!(pad_key(Vec2::new(50.0, 0.0)), Some(0x0e)); // right
        assert_eq!(pad_key(Vec2::new(-50.0, 0.0)), Some(0x1e)); // left
        assert_eq!(pad_key(Vec2::new(0.0, -50.0)), Some(0x3e)); // up (screen y points down)
        assert_eq!(pad_key(Vec2::new(0.0, 50.0)), Some(0x4e)); // down
        assert_eq!(pad_key(Vec2::new(30.0, 0.0)), None); // between CUT and the ring
        assert_eq!(pad_key(Vec2::new(80.0, 0.0)), None); // outside the ring
    }
}
