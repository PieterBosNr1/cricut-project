//! The project file (`.freecut`): plain JSON, so it can be read, diffed and fixed by hand.
//!
//! ```json
//! {
//!   "format": "freecut-studio-project",
//!   "version": 1,
//!   "unload": false,
//!   "materials": [ { "id": 1, "name": "Cardstock 0.3 mm", "blade": 6, "cut": {...}, "score": {...} } ],
//!   "layers": [ { "id": 1, "name": "Score", "tool": "Score", "material": 1, "visible": true,
//!                 "pause_before": false, "overcut_mm": 1.0, "color": [46, 160, 90] } ],
//!   "items": [ { "id": 3, "name": "Heart", "layer": 2,
//!                "u": 97.0, "v": 5.0, "scale": 0.21, "turns": 0, "mirror": false,
//!                "optimize": { "smoothing_mm": 0.05, "min_size_mm": 0.5, "join_mm": 0.05 },
//!                "outlines": [ [ [x, y], [x, y], ... ], ... ] } ]
//! }
//! ```
//!
//! Positions are in mm on the mat (from its left and top edges). `outlines` are the shape as
//! imported, in mm with its top left at (0, 0), before scaling, turning and optimizing, so the
//! optimizer settings can still be changed. The materials the layers use are stored too, so a
//! project opened on another computer still knows its settings.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::materials::{Material, Tool};
use crate::shapes::Point;

pub const FORMAT: &str = "freecut-studio-project";
pub const VERSION: u32 = 1;
pub const EXTENSION: &str = "freecut";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub unload: bool,
    #[serde(default)]
    pub materials: Vec<Material>,
    pub layers: Vec<LayerFile>,
    #[serde(default)]
    pub items: Vec<ItemFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerFile {
    pub id: u64,
    pub name: String,
    pub tool: Tool,
    pub material: u64,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub pause_before: bool,
    #[serde(default = "one")]
    pub overcut_mm: f64,
    pub color: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemFile {
    pub id: u64,
    pub name: String,
    pub layer: u64,
    pub u: f64,
    pub v: f64,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default)]
    pub turns: u8,
    #[serde(default)]
    pub mirror: bool,
    pub optimize: OptimizeFile,
    pub outlines: Vec<Vec<Point>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OptimizeFile {
    pub smoothing_mm: f64,
    pub min_size_mm: f64,
    pub join_mm: f64,
}

fn yes() -> bool {
    true
}
fn one() -> f64 {
    1.0
}

/// Outlines rounded to 1 µm: plenty for a cutter, and it keeps the file small and readable.
pub fn round_outlines(polys: &[Vec<Point>]) -> Vec<Vec<Point>> {
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    polys
        .iter()
        .map(|p| p.iter().map(|&(x, y)| (r(x), r(y))).collect())
        .collect()
}

impl ProjectFile {
    pub fn to_json(&self) -> String {
        compact_number_arrays(
            &serde_json::to_string_pretty(self).expect("a project always serializes"),
        )
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let p: ProjectFile =
            serde_json::from_str(text).map_err(|e| format!("Not a Freecut Studio project: {e}"))?;
        if p.format != FORMAT {
            return Err(format!(
                "Not a Freecut Studio project (format \"{}\").",
                p.format
            ));
        }
        if p.version > VERSION {
            return Err(format!(
                "This project was saved by a newer Freecut Studio (file version {}, this app reads up to {VERSION}).",
                p.version
            ));
        }
        if p.layers.is_empty() {
            return Err("The project has no layers.".into());
        }
        Ok(p)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        // write next to it first, so a failed save never leaves a half-written project
        let tmp = path.with_extension("freecut.tmp");
        std::fs::write(&tmp, self.to_json())
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| format!("Could not save {}: {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not open {}: {e}", path.display()))?;
        Self::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Pretty JSON puts every number on its own line. Put arrays of numbers (a point, a colour)
/// and arrays of those (one outline) on a single line, so a project stays readable: one line
/// per outline. Arrays holding objects or strings, and deeper ones, keep their layout.
fn compact_number_arrays(pretty: &str) -> String {
    // all structural characters are ASCII, and UTF-8 continuation bytes never look like ASCII,
    // so scanning bytes is safe; text is copied as whole slices
    let b = pretty.as_bytes();
    let mut out = String::with_capacity(pretty.len());
    let (mut i, mut copied) = (0, 0);
    let mut in_string = false;
    while i < b.len() {
        match b[i] {
            b'\\' if in_string => i += 1,
            b'"' => in_string = !in_string,
            b'[' if !in_string => {
                // find the matching bracket; numbers-only arrays contain no strings or objects
                let (mut depth, mut max_depth, mut j, mut plain) = (0, 0, i, true);
                while j < b.len() {
                    match b[j] {
                        b'[' => {
                            depth += 1;
                            max_depth = max_depth.max(depth);
                        }
                        b']' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        b'"' | b'{' => {
                            plain = false;
                            break;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if plain && max_depth <= 2 && j < b.len() {
                    out.push_str(&pretty[copied..i]);
                    let inner: String = pretty[i..=j].split_whitespace().collect();
                    out.push_str(&inner.replace(',', ", "));
                    i = j + 1;
                    copied = i;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out.push_str(&pretty[copied..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_arrays_go_on_one_line_and_text_is_untouched() {
        let pretty = "{\n  \"name\": \"Café [1,\\\" 2] → ok\",\n  \"c\": [\n    1,\n    2\n  ],\n  \"o\": [\n    [\n      [\n        1.5,\n        2\n      ],\n      [\n        3,\n        4\n      ]\n    ]\n  ]\n}";
        let c = compact_number_arrays(pretty);
        assert!(c.contains("\"name\": \"Café [1,\\\" 2] → ok\""), "{c}");
        assert!(c.contains("\"c\": [1, 2]"), "{c}");
        assert!(c.contains("[[1.5, 2], [3, 4]]"), "{c}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&c).unwrap(),
            serde_json::from_str::<serde_json::Value>(pretty).unwrap()
        );
    }
}
