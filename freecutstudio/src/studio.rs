//! The studio: SVG designs on layers. Each layer is cut or scored with its own material
//! settings, in the order of the layer list (top first).

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, RichText, Sense, Stroke};

use crate::job::{self, CutSettings, MAT_LENGTH_MM, MAT_WIDTH_MM, Plan, PlanPart};
use crate::mat::{self, Colors, Drag, Placeable};
use crate::materials::{self, Library, Material, Tool};
use crate::optimize::{self, Stats};
use crate::project::{self, ItemFile, LayerFile, OptimizeFile, ProjectFile};
use crate::shapes::Point;
use crate::svgimport;

/// Flattening tolerance for curves on import (mm). The optimizer simplifies afterwards.
const IMPORT_TOLERANCE_MM: f64 = 0.02;

/// Shared, immutable outlines; compared by identity so change detection stays cheap.
#[derive(Clone, Debug, Default)]
pub struct Geometry(pub Arc<Vec<Vec<Point>>>);

impl PartialEq for Geometry {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub tool: Tool,
    pub material: u64,
    pub visible: bool,
    pub pause_before: bool,
    pub overcut_mm: f64,
    pub color: Color32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub layer: u64,
    raw: Geometry,
    /// Size of the raw outlines (mm), before scaling and turning.
    raw_size: (f64, f64),
    pub opt: optimize::Options,
    optimized: Geometry,
    optimized_for: Option<optimize::Options>,
    stats: Stats,
    pub u: f64,
    pub v: f64,
    pub scale: f64,
    /// Quarter turns clockwise.
    pub turns: u8,
    pub mirror: bool,
}

impl Item {
    fn size(&self) -> (f64, f64) {
        let (w, h) = self.raw_size;
        let (w, h) = if self.turns % 2 == 1 { (h, w) } else { (w, h) };
        (w * self.scale, h * self.scale)
    }

    fn reoptimize(&mut self) {
        if self.optimized_for != Some(self.opt) {
            let (paths, stats) = optimize::optimize(&self.raw.0, &self.opt);
            self.optimized = Geometry(Arc::new(paths));
            self.stats = stats;
            self.optimized_for = Some(self.opt);
        }
    }

    /// The optimized outlines placed on the mat (mm).
    pub fn placed(&self) -> Vec<Vec<Point>> {
        let (w0, h0) = self.raw_size;
        let s = self.scale;
        let turns = self.turns % 4;
        self.optimized
            .0
            .iter()
            .map(|p| {
                p.iter()
                    .map(|&(mut x, mut y)| {
                        if self.mirror {
                            x = w0 - x;
                        }
                        let (mut w, mut h) = (w0, h0);
                        for _ in 0..turns {
                            // a quarter turn clockwise (y points down)
                            (x, y) = (h - y, x);
                            (w, h) = (h, w);
                        }
                        (self.u + x * s, self.v + y * s)
                    })
                    .collect()
            })
            .collect()
    }
}

impl Placeable for Item {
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

const COLORS: [Color32; 6] = [
    Color32::from_rgb(46, 160, 90),
    Color32::from_rgb(40, 110, 200),
    Color32::from_rgb(150, 80, 200),
    Color32::from_rgb(200, 120, 40),
    Color32::from_rgb(30, 160, 170),
    Color32::from_rgb(190, 60, 120),
];

#[derive(PartialEq)]
struct PlanKey {
    layers: Vec<Layer>,
    items: Vec<(u64, u64, f64, f64, f64, u8, bool, Geometry)>,
    materials: Vec<Material>,
    unload: bool,
}

#[derive(Clone, PartialEq)]
pub struct DocKey {
    layers: Vec<Layer>,
    items: Vec<ItemKey>,
}

#[derive(Clone, PartialEq)]
struct ItemKey {
    id: u64,
    name: String,
    layer: u64,
    raw: Geometry,
    opt: optimize::Options,
    pos: (f64, f64, f64),
    turns: u8,
    mirror: bool,
}

pub enum Action {
    EditMaterial(u64),
    OpenShapeLibrary,
}

pub struct Studio {
    layers: Vec<Layer>,
    items: Vec<Item>,
    selected_layer: u64,
    selected_item: Option<u64>,
    next_id: u64,
    drag: Option<Drag>,
    pub snap: bool,
    /// The copied item, and the text put on the system clipboard to recognise it on paste.
    clipboard: Option<Item>,
    clip_marker: String,
    cache: Option<(PlanKey, Result<Arc<Plan>, String>)>,
    /// Messages for the log.
    pub messages: Vec<String>,
}

impl Studio {
    pub fn new(lib: &Library) -> Self {
        let m = lib.materials[0].id;
        let mut s = Self {
            layers: Vec::new(),
            items: Vec::new(),
            selected_layer: 0,
            selected_item: None,
            next_id: 1,
            drag: None,
            snap: true,
            clipboard: None,
            clip_marker: String::new(),
            cache: None,
            messages: Vec::new(),
        };
        s.add_layer(Tool::Score, m);
        s.add_layer(Tool::Cut, m);
        s
    }

    // ------------------------------------------------------------------ project files

    /// Everything that is saved in a project; compared to tell whether there are unsaved changes.
    pub fn doc_key(&self) -> DocKey {
        DocKey {
            layers: self.layers.clone(),
            items: self
                .items
                .iter()
                .map(|i| ItemKey {
                    id: i.id,
                    name: i.name.clone(),
                    layer: i.layer,
                    raw: i.raw.clone(),
                    opt: i.opt,
                    pos: (i.u, i.v, i.scale),
                    turns: i.turns,
                    mirror: i.mirror,
                })
                .collect(),
        }
    }

    pub fn to_project(&self, lib: &Library, unload: bool) -> ProjectFile {
        let mut materials: Vec<Material> = Vec::new();
        for l in &self.layers {
            let m = lib.get(l.material);
            if !materials.iter().any(|x| x.id == m.id) {
                materials.push(m.clone());
            }
        }
        ProjectFile {
            format: project::FORMAT.into(),
            version: project::VERSION,
            unload,
            materials,
            layers: self
                .layers
                .iter()
                .map(|l| LayerFile {
                    id: l.id,
                    name: l.name.clone(),
                    tool: l.tool,
                    // a layer whose material was deleted uses the first one; save that
                    material: lib.get(l.material).id,
                    visible: l.visible,
                    pause_before: l.pause_before,
                    overcut_mm: l.overcut_mm,
                    color: [l.color.r(), l.color.g(), l.color.b()],
                })
                .collect(),
            items: self
                .items
                .iter()
                .map(|i| ItemFile {
                    id: i.id,
                    name: i.name.clone(),
                    layer: i.layer,
                    u: i.u,
                    v: i.v,
                    scale: i.scale,
                    turns: i.turns,
                    mirror: i.mirror,
                    optimize: OptimizeFile {
                        smoothing_mm: i.opt.smoothing_mm,
                        min_size_mm: i.opt.min_size_mm,
                        join_mm: i.opt.join_mm,
                    },
                    outlines: project::round_outlines(&i.raw.0),
                })
                .collect(),
        }
    }

    /// Build a studio from a project file. Materials are matched to the library by name; ones
    /// the library doesn't have are added to it. Returns notes for the log.
    pub fn from_project(p: ProjectFile, lib: &mut Library) -> (Studio, Vec<String>) {
        let mut notes = Vec::new();
        let mut material_map = std::collections::HashMap::new();
        for m in &p.materials {
            let id = match lib.materials.iter().find(|x| x.name == m.name) {
                Some(x) => {
                    if x.cut != m.cut || x.score != m.score || x.blade != m.blade {
                        notes.push(format!(
                            "Material \"{}\": using the settings from your library, which differ from the ones saved in the project.",
                            m.name
                        ));
                    }
                    x.id
                }
                None => {
                    notes.push(format!(
                        "Added material \"{}\" from the project to your library.",
                        m.name
                    ));
                    lib.add(m.clone())
                }
            };
            material_map.insert(m.id, id);
        }
        let first_material = lib.materials[0].id;

        let mut s = Studio::new(lib);
        s.layers = p
            .layers
            .iter()
            .map(|l| Layer {
                id: l.id,
                name: l.name.clone(),
                tool: l.tool,
                material: material_map
                    .get(&l.material)
                    .copied()
                    .unwrap_or(first_material),
                visible: l.visible,
                pause_before: l.pause_before,
                overcut_mm: l.overcut_mm,
                color: Color32::from_rgb(l.color[0], l.color[1], l.color[2]),
            })
            .collect();
        let fallback_layer = s.layers.last().unwrap().id;
        let mut dropped = 0;
        s.items = p
            .items
            .into_iter()
            .filter_map(|i| {
                let outlines: Vec<Vec<Point>> =
                    i.outlines.into_iter().filter(|p| p.len() > 1).collect();
                let Some((_, _, w, h)) = job::bbox(&outlines) else {
                    dropped += 1;
                    return None;
                };
                let layer = if p.layers.iter().any(|l| l.id == i.layer) {
                    i.layer
                } else {
                    fallback_layer
                };
                Some(Item {
                    id: i.id,
                    name: i.name,
                    layer,
                    raw: Geometry(Arc::new(outlines)),
                    raw_size: (w, h),
                    opt: optimize::Options {
                        smoothing_mm: i.optimize.smoothing_mm,
                        min_size_mm: i.optimize.min_size_mm,
                        join_mm: i.optimize.join_mm,
                    },
                    optimized: Geometry::default(),
                    optimized_for: None,
                    stats: Stats::default(),
                    u: i.u,
                    v: i.v,
                    scale: if i.scale > 0.0 { i.scale } else { 1.0 },
                    turns: i.turns % 4,
                    mirror: i.mirror,
                })
            })
            .collect();
        if dropped > 0 {
            notes.push(format!("{dropped} shape(s) without outlines were skipped."));
        }
        for it in &mut s.items {
            it.reoptimize();
        }
        let max_id = s
            .layers
            .iter()
            .map(|l| l.id)
            .chain(s.items.iter().map(|i| i.id))
            .max()
            .unwrap_or(0);
        s.next_id = max_id + 1;
        s.selected_layer = s.layers[0].id;
        (s, notes)
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    fn add_layer(&mut self, tool: Tool, material: u64) {
        let id = self.id();
        let n = self.layers.iter().filter(|l| l.tool == tool).count();
        let name = if n == 0 {
            tool.label().to_string()
        } else {
            format!("{} {}", tool.label(), n + 1)
        };
        let color = COLORS[self.layers.len() % COLORS.len()];
        let layer = Layer {
            id,
            name,
            tool,
            material,
            visible: true,
            pause_before: false,
            overcut_mm: 1.0,
            color,
        };
        // score layers go before the cut layers by default: score while the paper is still whole
        let pos = match tool {
            Tool::Score => self
                .layers
                .iter()
                .position(|l| l.tool == Tool::Cut)
                .unwrap_or(self.layers.len()),
            Tool::Cut => self.layers.len(),
        };
        self.layers.insert(pos, layer);
        self.selected_layer = id;
    }

    fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// Import SVG files. Each keeps its position on its SVG page when that fits on the mat, so
    /// files drawn on the same page (a cut and a score file) line up. Otherwise the files are
    /// moved, and scaled down if needed, together as one group to the top right of the mat.
    pub fn import_files(&mut self, paths: &[PathBuf]) {
        let mut loaded = Vec::new();
        for path in paths {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            match svgimport::load_file(path, IMPORT_TOLERANCE_MM) {
                Err(e) => self.messages.push(e),
                Ok(imp) if imp.polylines.is_empty() => {
                    self.messages
                        .push(format!("{name}: no outlines found to cut."));
                }
                Ok(imp) => {
                    self.messages
                        .extend(imp.notes.iter().map(|n| format!("{name}: {n}")));
                    let (_, _, w, h) = job::bbox(&imp.polylines).unwrap();
                    loaded.push((name, imp, w, h));
                }
            }
        }
        if loaded.is_empty() {
            return;
        }

        // the files together, as they lie on their pages
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (_, imp, w, h) in &loaded {
            x0 = x0.min(imp.origin.0);
            y0 = y0.min(imp.origin.1);
            x1 = x1.max(imp.origin.0 + w);
            y1 = y1.max(imp.origin.1 + h);
        }
        let fits = x0 >= 0.0 && y0 >= 0.0 && x1 <= MAT_WIDTH_MM && y1 <= MAT_LENGTH_MM;
        let (gw, gh) = (x1 - x0, y1 - y0);
        let scale = if fits {
            1.0
        } else {
            let f = ((MAT_WIDTH_MM - 10.0) / gw).min((MAT_LENGTH_MM - 10.0) / gh);
            if f < 1.0 {
                (f * 1000.0).floor() / 1000.0
            } else {
                1.0
            }
        };
        if scale < 1.0 {
            self.messages.push(format!(
                "The design is {gw:.0} × {gh:.0} mm; scaled to {:.1}% to fit the mat.",
                scale * 100.0
            ));
        }
        // where the group's top left goes
        let (gu, gv) = if fits {
            (x0, y0)
        } else {
            ((MAT_WIDTH_MM - 5.0 - gw * scale).max(0.0).round(), 5.0)
        };

        for (name, imp, w, h) in loaded {
            let id = self.id();
            let layer = self.layer_for(&name);
            let mut item = Item {
                id,
                name: name.clone(),
                layer,
                raw: Geometry(Arc::new(imp.polylines)),
                raw_size: (w, h),
                opt: optimize::Options::default(),
                optimized: Geometry::default(),
                optimized_for: None,
                stats: Stats::default(),
                u: gu + (imp.origin.0 - x0) * scale,
                v: gv + (imp.origin.1 - y0) * scale,
                scale,
                turns: 0,
                mirror: false,
            };
            item.reoptimize();
            let st = item.stats;
            let layer_name = self
                .layer(layer)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            self.messages.push(format!(
                "Imported {name} on {layer_name}: {:.1} × {:.1} mm, {} paths; optimized for the cutter: {} → {} points.",
                w * scale,
                h * scale,
                st.paths_after,
                st.points_before,
                st.points_after
            ));
            self.items.push(item);
            self.selected_item = Some(id);
            self.selected_layer = layer;
        }
    }

    /// A file called "...score..." goes on the first score layer, "...cut..." on the first cut
    /// layer; anything else on the selected layer.
    fn layer_for(&self, name: &str) -> u64 {
        let lower = name.to_lowercase();
        let by_tool = |t: Tool| self.layers.iter().find(|l| l.tool == t).map(|l| l.id);
        let guess = if lower.contains("score") || lower.contains("fold") {
            by_tool(Tool::Score)
        } else if lower.contains("cut") {
            by_tool(Tool::Cut)
        } else {
            None
        };
        guess
            .or_else(|| self.layer(self.selected_layer).map(|l| l.id))
            .unwrap_or_else(|| self.layers.last().unwrap().id)
    }

    /// Add a shape from the library to the selected layer, in the first free spot near the
    /// blade's start point, with its longest side `pick.size_mm`.
    pub fn add_library_shape(&mut self, pick: crate::library::Pick) {
        let Some((_, _, w, h)) = job::bbox(&pick.polylines) else {
            return;
        };
        let scale = pick.size_mm / w.max(h);
        let (sw, sh) = (w * scale, h * scale);
        let layer = self
            .layer(self.selected_layer)
            .map_or_else(|| self.layers.last().unwrap().id, |l| l.id);
        let taken: Vec<_> = self
            .items
            .iter()
            .filter(|i| self.layer_visible(i.layer))
            .map(|i| i.bbox())
            .collect();
        let free = |u: f64, v: f64| {
            taken.iter().all(|&(x, y, bw, bh)| {
                u + sw + 2.0 <= x || u >= x + bw + 2.0 || v + sh + 2.0 <= y || v >= y + bh + 2.0
            })
        };
        // scan rows from the top, right to left
        let mut spot = None;
        let mut v = 5.0;
        'rows: while v + sh <= MAT_LENGTH_MM {
            let mut u = (MAT_WIDTH_MM - 5.0 - sw).floor();
            while u >= 0.0 {
                if free(u, v) {
                    spot = Some((u, v));
                    break 'rows;
                }
                u -= 5.0;
            }
            v += 5.0;
        }
        let (u, v) = spot.unwrap_or(((MAT_WIDTH_MM - 5.0 - sw).max(0.0).floor(), 5.0));
        let id = self.id();
        let mut item = Item {
            id,
            name: pick.name.clone(),
            layer,
            raw: Geometry(Arc::new(pick.polylines)),
            raw_size: (w, h),
            opt: optimize::Options::default(),
            optimized: Geometry::default(),
            optimized_for: None,
            stats: Stats::default(),
            u,
            v,
            scale,
            turns: 0,
            mirror: false,
        };
        item.reoptimize();
        let layer_name = self
            .layer(layer)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        self.messages.push(format!(
            "Added {} ({sw:.0} × {sh:.0} mm) to {layer_name}.",
            pick.name
        ));
        self.items.push(item);
        self.selected_item = Some(id);
    }

    // ------------------------------------------------------------------ clipboard

    /// Copy the selected item. The system clipboard gets a short marker text, so that ⌘V
    /// (which egui only reports when there is text on the clipboard) comes back to us.
    pub fn copy_selected(&mut self, ctx: Option<&egui::Context>) {
        let Some(it) = self
            .selected_item
            .and_then(|id| self.items.iter().find(|i| i.id == id))
        else {
            return;
        };
        self.clip_marker = format!("Freecut Studio: {} (copied shape)", it.name);
        if let Some(ctx) = ctx {
            ctx.copy_text(self.clip_marker.clone());
        }
        self.clipboard = Some(it.clone());
    }

    pub fn cut_selected(&mut self, ctx: Option<&egui::Context>) {
        self.copy_selected(ctx);
        self.delete_selected();
    }

    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some()
    }

    /// Paste onto the selected layer. In place when that spot is free on this layer (so a
    /// copy on another layer lines up exactly), otherwise 5 mm further each time.
    pub fn paste(&mut self) {
        let Some(src) = self.clipboard.clone() else {
            return;
        };
        let layer = self
            .layer(self.selected_layer)
            .map_or_else(|| self.layers.last().unwrap().id, |l| l.id);
        let (mut u, mut v) = (src.u, src.v);
        let same = |i: &Item, u: f64, v: f64| {
            i.layer == layer
                && i.raw == src.raw
                && (i.u - u).abs() < 1e-6
                && (i.v - v).abs() < 1e-6
                && i.scale == src.scale
                && i.turns == src.turns
                && i.mirror == src.mirror
        };
        while self.items.iter().any(|i| same(i, u, v)) {
            u += 5.0;
            v += 5.0;
        }
        let mut item = src;
        item.id = self.id();
        item.layer = layer;
        (item.u, item.v) = (u, v);
        let layer_name = self
            .layer(layer)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        self.messages
            .push(format!("Pasted {} on {layer_name}.", item.name));
        self.selected_item = Some(item.id);
        self.items.push(item);
    }

    pub fn duplicate_selected(&mut self) {
        let Some(mut copy) = self
            .selected_item
            .and_then(|id| self.items.iter().find(|i| i.id == id))
            .cloned()
        else {
            return;
        };
        copy.u += 5.0;
        copy.v += 5.0;
        copy.id = self.id();
        self.selected_item = Some(copy.id);
        self.items.push(copy);
    }

    /// Text pasted with ⌘V: our own marker pastes the copied item; SVG code is imported.
    pub fn paste_text(&mut self, text: &str) {
        if self.clipboard.is_some() && text == self.clip_marker {
            self.paste();
            return;
        }
        let t = text.trim_start();
        if !(t.starts_with("<svg") || t.starts_with("<?xml")) {
            return;
        }
        match svgimport::load_data(t.as_bytes(), None, IMPORT_TOLERANCE_MM) {
            Ok(imp) if !imp.polylines.is_empty() => {
                let (_, _, w, h) = job::bbox(&imp.polylines).unwrap();
                let fit = ((MAT_WIDTH_MM - 10.0) / w)
                    .min((MAT_LENGTH_MM - 10.0) / h)
                    .min(1.0);
                self.add_library_shape(crate::library::Pick {
                    name: "Pasted SVG".into(),
                    polylines: imp.polylines,
                    size_mm: w.max(h) * fit,
                });
            }
            Ok(_) => self
                .messages
                .push("The pasted SVG has no outlines to cut.".into()),
            Err(e) => self.messages.push(format!("Could not paste: {e}")),
        }
    }

    fn layer_visible(&self, id: u64) -> bool {
        self.layer(id).is_some_and(|l| l.visible)
    }

    pub fn selected_layer_name(&self) -> String {
        self.layer(self.selected_layer)
            .map(|l| l.name.clone())
            .unwrap_or_default()
    }

    pub fn import_dialog(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("SVG", &["svg"])
            .pick_files()
        {
            self.import_files(&files);
        }
    }

    /// The plan, rebuilt only when something that affects it changed.
    pub fn plan(&mut self, lib: &Library, unload: bool) -> &Result<Arc<Plan>, String> {
        for it in &mut self.items {
            it.reoptimize();
        }
        let key = PlanKey {
            layers: self.layers.clone(),
            items: self
                .items
                .iter()
                .map(|i| {
                    (
                        i.id,
                        i.layer,
                        i.u,
                        i.v,
                        i.scale,
                        i.turns,
                        i.mirror,
                        i.optimized.clone(),
                    )
                })
                .collect(),
            materials: lib.materials.clone(),
            unload,
        };
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let plan = self.build_plan(lib, unload).map(Arc::new);
            self.cache = Some((key, plan));
        }
        &self.cache.as_ref().unwrap().1
    }

    fn build_plan(&self, lib: &Library, unload: bool) -> Result<Plan, String> {
        let mut parts = Vec::new();
        for layer in self.layers.iter().filter(|l| l.visible) {
            let polys: Vec<Vec<Point>> = self
                .items
                .iter()
                .filter(|i| i.layer == layer.id)
                .flat_map(|i| i.placed())
                .collect();
            if polys.is_empty() {
                continue;
            }
            let m = lib.get(layer.material);
            let t = m.settings(layer.tool);
            let settings = CutSettings {
                speed: t.speed,
                pressure: t.pressure,
                passes: t.passes,
                overcut_mm: if layer.tool == Tool::Cut {
                    layer.overcut_mm
                } else {
                    0.0
                },
                ..Default::default()
            };
            let job = job::build(polys, &settings).map_err(|e| format!("{}: {e}", layer.name))?;
            parts.push(PlanPart {
                label: format!(
                    "{}: {} on {} (blade {})",
                    layer.name,
                    layer.tool.label().to_lowercase(),
                    m.name,
                    m.blade
                ),
                pause_before: layer.pause_before,
                job,
            });
        }
        if parts.is_empty() {
            return Err("Nothing to cut yet: import an SVG (or drop one on the window).".into());
        }
        Ok(Plan { parts, unload })
    }

    // ------------------------------------------------------------------ panels

    pub fn side_panel(&mut self, ui: &mut egui::Ui, lib: &Library, busy: bool) -> Option<Action> {
        let mut action = None;
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                if ui.button("📂 Import SVG…").clicked() {
                    self.import_dialog();
                }
                if ui
                    .button("⭐ Shapes…")
                    .on_hover_text("Ready-made shapes from the library")
                    .clicked()
                {
                    action = Some(Action::OpenShapeLibrary);
                }
            });
            ui.weak("You can also drop SVG files on the window.");

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading("Layers");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let m = self
                        .layer(self.selected_layer)
                        .map_or(lib.materials[0].id, |l| l.material);
                    if ui.small_button("+ Cut").clicked() {
                        self.add_layer(Tool::Cut, m);
                    }
                    if ui.small_button("+ Score").clicked() {
                        self.add_layer(Tool::Score, m);
                    }
                });
            });
            ui.weak("Done in this order, top first.");
            self.layer_list(ui, lib);

            if let Some(a) = self.layer_editor(ui, lib) {
                action = Some(a);
            }

            ui.add_space(8.0);
            self.item_list(ui);
            self.item_editor(ui);
        });
        action
    }

    fn layer_list(&mut self, ui: &mut egui::Ui, lib: &Library) {
        let n = self.layers.len();
        let mut swap = None;
        let mut delete = None;
        for (i, layer) in self.layers.iter_mut().enumerate() {
            let count = self.items.iter().filter(|it| it.layer == layer.id).count();
            ui.horizontal(|ui| {
                ui.checkbox(&mut layer.visible, "")
                    .on_hover_text("Show and cut this layer");
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                ui.painter().rect_filled(r, 2.0, layer.color);
                let m = lib.get(layer.material);
                let text = format!("{}. {}  ·  {}  ({count})", i + 1, layer.name, m.name);
                let text = if layer.visible {
                    RichText::new(text)
                } else {
                    RichText::new(text).weak()
                };
                if ui
                    .selectable_label(self.selected_layer == layer.id, text)
                    .clicked()
                {
                    self.selected_layer = layer.id;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(n > 1 && count == 0, egui::Button::new("🗑").small())
                        .on_hover_text("Delete (only empty layers)")
                        .clicked()
                    {
                        delete = Some(layer.id);
                    }
                    if ui
                        .add_enabled(i + 1 < n, egui::Button::new("⏷").small())
                        .clicked()
                    {
                        swap = Some(i);
                    }
                    if ui
                        .add_enabled(i > 0, egui::Button::new("⏶").small())
                        .clicked()
                    {
                        swap = Some(i - 1);
                    }
                });
            });
        }
        if let Some(i) = swap {
            self.layers.swap(i, i + 1);
        }
        if let Some(id) = delete {
            self.layers.retain(|l| l.id != id);
            if self.selected_layer == id {
                self.selected_layer = self.layers[0].id;
            }
        }
    }

    fn layer_editor(&mut self, ui: &mut egui::Ui, lib: &Library) -> Option<Action> {
        let mut action = None;
        let Some(layer) = self.layers.iter_mut().find(|l| l.id == self.selected_layer) else {
            return None;
        };
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("layer").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut layer.name);
                ui.end_row();
                ui.label("Tool");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut layer.tool, Tool::Cut, "✂ Cut");
                    ui.selectable_value(&mut layer.tool, Tool::Score, "┄ Score");
                });
                ui.end_row();
                ui.label("Material");
                ui.horizontal(|ui| {
                    lib.picker(ui, "layer_material", &mut layer.material);
                    if ui.small_button("✏").on_hover_text("Edit materials").clicked() {
                        action = Some(Action::EditMaterial(layer.material));
                    }
                });
                ui.end_row();
                if layer.tool == Tool::Cut {
                    ui.label("Overcut").on_hover_text("Cut past the start of closed shapes so they come loose.");
                    ui.add(egui::DragValue::new(&mut layer.overcut_mm).range(0.0..=5.0).speed(0.1).suffix(" mm"));
                    ui.end_row();
                }
                ui.label("Pause before");
                ui.checkbox(&mut layer.pause_before, "")
                    .on_hover_text("Stop before this layer (blade up, at the start point), e.g. to change the blade depth.");
                ui.end_row();
            });
            let m = lib.get(layer.material);
            let t = m.settings(layer.tool);
            ui.colored_label(materials::tested_color(t.tested), m.summary(layer.tool));
        });
        action
    }

    fn item_list(&mut self, ui: &mut egui::Ui) {
        let layer_name = self
            .layer(self.selected_layer)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.heading(format!("On {layer_name}"));
            if ui
                .add_enabled(self.can_paste(), egui::Button::new("Paste").small())
                .on_hover_text("⌘V: paste the copied shape on this layer, in the same place")
                .clicked()
            {
                self.paste();
            }
        });
        let mut any = false;
        for it in self.items.iter().filter(|i| i.layer == self.selected_layer) {
            any = true;
            let (w, h) = it.size();
            if ui
                .selectable_label(
                    self.selected_item == Some(it.id),
                    format!("{}  {:.0} × {:.0} mm", it.name, w, h),
                )
                .clicked()
            {
                self.selected_item = Some(it.id);
            }
        }
        if !any {
            ui.weak("Nothing on this layer. Import an SVG while it is selected.");
        }
    }

    fn item_editor(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected_item else { return };
        let layers: Vec<(u64, String)> =
            self.layers.iter().map(|l| (l.id, l.name.clone())).collect();
        let snap = self.snap;
        let Some(it) = self.items.iter_mut().find(|i| i.id == id) else {
            return;
        };
        let mut copy = false;
        let mut cut = false;
        let mut duplicate = false;
        let mut delete = false;
        ui.separator();
        ui.heading(&it.name);
        let step = if snap { 1.0 } else { 0.1 };
        egui::Grid::new("item")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Layer");
                let current = layers
                    .iter()
                    .find(|l| l.0 == it.layer)
                    .map(|l| l.1.clone())
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("item_layer")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (lid, name) in &layers {
                            ui.selectable_value(&mut it.layer, *lid, name);
                        }
                    });
                ui.end_row();
                ui.label("From left edge");
                ui.add(
                    egui::DragValue::new(&mut it.u)
                        .speed(step)
                        .suffix(" mm")
                        .max_decimals(2),
                );
                ui.end_row();
                ui.label("From top");
                ui.add(
                    egui::DragValue::new(&mut it.v)
                        .speed(step)
                        .suffix(" mm")
                        .max_decimals(2),
                );
                ui.end_row();

                // size with a locked aspect ratio, through the scale
                let (w, h) = it.size();
                let (mut nw, mut nh) = (w, h);
                ui.label("Width");
                ui.add(
                    egui::DragValue::new(&mut nw)
                        .range(1.0..=MAT_LENGTH_MM)
                        .speed(step)
                        .suffix(" mm")
                        .max_decimals(2),
                );
                ui.end_row();
                ui.label("Height");
                ui.add(
                    egui::DragValue::new(&mut nh)
                        .range(1.0..=MAT_LENGTH_MM)
                        .speed(step)
                        .suffix(" mm")
                        .max_decimals(2),
                );
                ui.end_row();
                if (nw - w).abs() > 1e-9 && w > 0.0 {
                    it.scale *= nw / w;
                } else if (nh - h).abs() > 1e-9 && h > 0.0 {
                    it.scale *= nh / h;
                }
                let mut pct = it.scale * 100.0;
                ui.label("Scale");
                if ui
                    .add(
                        egui::DragValue::new(&mut pct)
                            .range(1.0..=1000.0)
                            .speed(0.5)
                            .suffix(" %")
                            .max_decimals(1),
                    )
                    .changed()
                {
                    it.scale = pct / 100.0;
                }
                ui.end_row();
                ui.label("Turn / mirror");
                ui.horizontal(|ui| {
                    if ui
                        .button("⟲")
                        .on_hover_text("Turn a quarter anticlockwise")
                        .clicked()
                    {
                        it.turns = (it.turns + 3) % 4;
                    }
                    if ui
                        .button("⟳")
                        .on_hover_text("Turn a quarter clockwise")
                        .clicked()
                    {
                        it.turns = (it.turns + 1) % 4;
                    }
                    ui.checkbox(&mut it.mirror, "Mirror");
                });
                ui.end_row();
            });
        if ui.button("Center across").clicked() {
            it.u = ((MAT_WIDTH_MM - it.size().0) / 2.0 * 10.0).round() / 10.0;
        }

        ui.add_space(6.0);
        ui.strong("Optimize for the cutter");
        egui::Grid::new("opt")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Smoothing").on_hover_text(
                    "Leave out points that are closer than this to a straight line. \
                 Up to 0.1 mm is invisible; higher values cut faster but round off detail.",
                );
                ui.add(
                    egui::Slider::new(&mut it.opt.smoothing_mm, 0.0..=0.5)
                        .suffix(" mm")
                        .step_by(0.01),
                );
                ui.end_row();
                ui.label("Remove specks")
                    .on_hover_text("Skip outlines smaller than this: dust from traced images.");
                ui.add(
                    egui::Slider::new(&mut it.opt.min_size_mm, 0.0..=5.0)
                        .suffix(" mm")
                        .step_by(0.1),
                );
                ui.end_row();
            });
        let st = &it.stats;
        let mut lines = vec![format!(
            "{} → {} points, {} → {} paths",
            st.points_before, st.points_after, st.paths_before, st.paths_after
        )];
        if st.joined > 0 {
            lines.push(format!("{} pieces joined into longer cuts", st.joined));
        }
        if st.removed_small > 0 {
            lines.push(format!("{} specks removed", st.removed_small));
        }
        if st.removed_duplicates > 0 {
            lines.push(format!(
                "{} duplicate outlines removed",
                st.removed_duplicates
            ));
        }
        ui.weak(lines.join("\n"));

        ui.horizontal(|ui| {
            copy = ui
                .button("Copy")
                .on_hover_text("⌘C. Paste on another layer to get an exact copy there.")
                .clicked();
            cut = ui.button("Cut").on_hover_text("⌘X").clicked();
            duplicate = ui.button("Duplicate").on_hover_text("⌘D").clicked();
            delete = ui.button("Delete").clicked();
        });
        let ctx = ui.ctx().clone();
        if copy {
            self.copy_selected(Some(&ctx));
        }
        if cut {
            self.cut_selected(Some(&ctx));
        }
        if duplicate {
            self.duplicate_selected();
        }
        if delete {
            self.delete_selected();
        }
    }

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected_item.take() {
            self.items.retain(|i| i.id != id);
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
        let view = mat::draw_mat(ui, &painter, resp.rect);
        let c = Colors::new(ui);
        if show_travel && let Some(plan) = plan {
            mat::draw_travel(&painter, &view, plan, c.error);
        }
        // last layer underneath, first layer on top
        for layer in self.layers.iter().rev().filter(|l| l.visible) {
            for it in self.items.iter().filter(|i| i.layer == layer.id) {
                let selected = self.selected_item == Some(it.id);
                let color = if mat::outside_mat(it.bbox()) {
                    c.error
                } else if selected {
                    c.selected
                } else {
                    layer.color
                };
                let width = if layer.tool == Tool::Score { 1.0 } else { 1.5 };
                for pl in it.placed() {
                    if layer.tool == Tool::Score {
                        let pts: Vec<_> = pl.iter().map(|&p| view.to_screen(p)).collect();
                        painter.extend(egui::Shape::dashed_line(
                            &pts,
                            Stroke::new(width, color),
                            4.0,
                            2.0,
                        ));
                    } else {
                        view.polyline(&painter, &pl, Stroke::new(width, color));
                    }
                }
                if selected {
                    mat::draw_selection(&painter, &view, it.bbox(), c.selected);
                }
            }
        }
        if let Some(pos) = blade {
            mat::draw_blade(&painter, &view, pos, c.selected);
            return;
        }
        let visible: Vec<u64> = self
            .layers
            .iter()
            .filter(|l| l.visible)
            .map(|l| l.id)
            .collect();
        let before = self.selected_item;
        mat::interact(
            ui,
            &resp,
            &view,
            &mut self.drag,
            self.snap,
            &mut self.items,
            |it| visible.contains(&it.layer),
            &mut self.selected_item,
        );
        if self.selected_item != before
            && let Some(it) = self
                .selected_item
                .and_then(|id| self.items.iter().find(|i| i.id == id))
        {
            self.selected_layer = it.layer;
        }
        if let Some((del, dx, dy)) = mat::keys(ui.ctx()) {
            // clipboard shortcuts, only while no text field has the focus
            let ctx = ui.ctx().clone();
            let events = ctx.input(|i| i.events.clone());
            for e in events {
                match e {
                    egui::Event::Copy => self.copy_selected(Some(&ctx)),
                    egui::Event::Cut => self.cut_selected(Some(&ctx)),
                    egui::Event::Paste(text) => self.paste_text(&text),
                    _ => {}
                }
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
                self.duplicate_selected();
            }
            if del {
                self.delete_selected();
            } else if let Some(it) = self
                .selected_item
                .and_then(|id| self.items.iter_mut().find(|i| i.id == id))
            {
                it.u += dx;
                it.v += dy;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(turns: u8, mirror: bool) -> Item {
        let raw = vec![vec![(0.0, 0.0), (20.0, 0.0), (20.0, 10.0)]];
        let mut it = Item {
            id: 1,
            name: "t".into(),
            layer: 1,
            raw: Geometry(Arc::new(raw)),
            raw_size: (20.0, 10.0),
            opt: optimize::Options {
                smoothing_mm: 0.0,
                min_size_mm: 0.0,
                join_mm: 0.0,
            },
            optimized: Geometry::default(),
            optimized_for: None,
            stats: Stats::default(),
            u: 100.0,
            v: 50.0,
            scale: 2.0,
            turns,
            mirror,
        };
        it.reoptimize();
        it
    }

    #[test]
    fn placing_scales_and_moves() {
        let it = item(0, false);
        assert_eq!(
            it.placed()[0],
            vec![(100.0, 50.0), (140.0, 50.0), (140.0, 70.0)]
        );
        assert_eq!(it.size(), (40.0, 20.0));
    }

    #[test]
    fn quarter_turn_clockwise_stays_in_its_box() {
        let it = item(1, false);
        // the top edge (0,0)-(20,0) becomes the right edge, running downwards
        assert_eq!(
            it.placed()[0],
            vec![(120.0, 50.0), (120.0, 90.0), (100.0, 90.0)]
        );
        assert_eq!(it.size(), (20.0, 40.0));
    }

    #[test]
    fn mirror_flips_left_and_right() {
        let it = item(0, true);
        assert_eq!(
            it.placed()[0],
            vec![(140.0, 50.0), (100.0, 50.0), (100.0, 70.0)]
        );
    }
}

#[cfg(test)]
mod snowman {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_project_survives_saving_and_opening() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cricut-python/designs/snowman");
        let mut lib = Library::default();
        let mut s = Studio::new(&lib);
        s.import_files(&[dir.join("card-cut.svg"), dir.join("card-score.svg")]);
        let heart = crate::library_data::SHAPES
            .iter()
            .find(|x| x.name == "Heart")
            .unwrap();
        s.selected_layer = s.layers[1].id;
        s.add_library_shape(crate::library::Pick {
            name: heart.name.into(),
            polylines: crate::library::outlines_of(heart),
            size_mm: 30.0,
        });
        {
            let it = s.items.last_mut().unwrap();
            it.turns = 1;
            it.mirror = true;
            it.opt.smoothing_mm = 0.2;
        }
        s.layers[1].pause_before = true;
        s.layers[0].name = "Fold lines".into();
        s.add_layer(Tool::Cut, 2);
        let plan_before = s.plan(&lib, true).clone().unwrap();

        let saved = s.to_project(&lib, true);
        let json = saved.to_json();
        let back = ProjectFile::from_json(&json).unwrap();
        assert_eq!(back, saved);
        let (mut opened, notes) = Studio::from_project(back, &mut lib);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(
            lib.materials.len(),
            3,
            "no materials added for a project from this library"
        );

        // the same document, and the same commands for the cutter
        assert_eq!(opened.to_project(&lib, true), saved);
        let plan_after = opened.plan(&lib, true).clone().unwrap();
        assert_eq!(plan_after.all_commands(), plan_before.all_commands());
        assert!(opened.next_id > opened.items.iter().map(|i| i.id).max().unwrap());
    }

    /// `EXAMPLE_PROJECT=projects/snowman-card.freecut cargo test example_project -- --ignored`
    /// writes the snowman card as an example project.
    #[test]
    #[ignore]
    fn example_project() {
        let Some(out) = std::env::var_os("EXAMPLE_PROJECT") else {
            return;
        };
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cricut-python/designs/snowman");
        let lib = Library::default();
        let mut s = Studio::new(&lib);
        s.import_files(&[dir.join("card-cut.svg"), dir.join("card-score.svg")]);
        s.layers[0].name = "Fold lines".into();
        s.layers[1].name = "Card".into();
        s.to_project(&lib, true).save(Path::new(&out)).unwrap();
    }

    #[test]
    fn opening_a_project_brings_its_materials_along() {
        let lib = Library::default();
        let mut s = Studio::new(&lib);
        s.layers[1].material = 1;
        let mut p = s.to_project(&lib, false);
        // as if saved on another computer with a material this library doesn't have
        p.materials[0].name = "Kraft paper 300 g".into();
        p.materials[0].cut.pressure = 123;
        let mut other_lib = Library::default();
        let (opened, notes) = Studio::from_project(p, &mut other_lib);
        assert_eq!(other_lib.materials.len(), 4);
        assert!(notes[0].contains("Kraft paper"));
        let m = other_lib.get(opened.layers[1].material);
        assert_eq!(
            (m.name.as_str(), m.cut.pressure),
            ("Kraft paper 300 g", 123)
        );
    }

    #[test]
    fn bad_project_files_are_refused() {
        assert!(ProjectFile::from_json("{}").is_err());
        assert!(
            ProjectFile::from_json(r#"{"format":"something-else","version":1,"layers":[]}"#)
                .is_err()
        );
        let newer = r#"{"format":"freecut-studio-project","version":99,"layers":[{"id":1,"name":"Cut","tool":"Cut","material":1,"color":[0,0,0]}]}"#;
        assert!(ProjectFile::from_json(newer).unwrap_err().contains("newer"));
        // the smallest valid file: one layer, defaults for the rest
        let min = newer.replace("99", "1");
        assert_eq!(ProjectFile::from_json(&min).unwrap().layers.len(), 1);
    }

    #[test]
    fn copy_paste_between_layers_keeps_the_position() {
        let lib = Library::default();
        let mut s = Studio::new(&lib);
        let (score, cut) = (s.layers[0].id, s.layers[1].id);
        s.selected_layer = cut;
        let star = crate::library_data::SHAPES
            .iter()
            .find(|x| x.name == "Star")
            .unwrap();
        s.add_library_shape(crate::library::Pick {
            name: star.name.into(),
            polylines: crate::library::outlines_of(star),
            size_mm: 40.0,
        });
        let original = s.items[0].bbox();
        s.copy_selected(None);

        // on another layer: exactly in place
        s.selected_layer = score;
        s.paste();
        assert_eq!(s.items.len(), 2);
        assert_eq!(s.items[1].layer, score);
        assert_eq!(s.items[1].bbox(), original);

        // again on the same layer: 5 mm further, and again
        s.paste();
        s.paste();
        assert_eq!(
            (s.items[2].u, s.items[2].v),
            (original.0 + 5.0, original.1 + 5.0)
        );
        assert_eq!(
            (s.items[3].u, s.items[3].v),
            (original.0 + 10.0, original.1 + 10.0)
        );

        // back on the original layer: the spot is taken, so it moves
        s.selected_layer = cut;
        s.paste();
        assert_eq!(s.items[4].layer, cut);
        assert_eq!(
            (s.items[4].u, s.items[4].v),
            (original.0 + 5.0, original.1 + 5.0)
        );

        // cut + paste moves a shape to another layer in place
        s.selected_item = Some(s.items[0].id);
        s.cut_selected(None);
        s.selected_layer = score;
        s.paste();
        let moved = s.items.last().unwrap();
        assert_eq!(moved.layer, score);
        assert_eq!(moved.bbox().0, original.0 + 15.0); // in place was taken three times on score

        // the marker text pastes the item, SVG code is imported, other text is ignored
        let n = s.items.len();
        s.paste_text("hello");
        assert_eq!(s.items.len(), n);
        let marker = s.clip_marker.clone();
        s.paste_text(&marker);
        assert_eq!(s.items.len(), n + 1);
        s.paste_text(r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><rect width="20" height="10"/></svg>"#);
        assert_eq!(s.items.len(), n + 2);
        let pasted = s.items.last().unwrap().bbox();
        assert!((pasted.2 - 20.0).abs() < 0.01 && (pasted.3 - 10.0).abs() < 0.01);
    }

    #[test]
    fn library_shapes_go_side_by_side_on_the_selected_layer() {
        let lib = Library::default();
        let mut s = Studio::new(&lib);
        let cut = s.layers[1].id;
        s.selected_layer = cut;
        let heart = crate::library_data::SHAPES
            .iter()
            .find(|x| x.name == "Heart")
            .unwrap();
        for _ in 0..3 {
            s.add_library_shape(crate::library::Pick {
                name: heart.name.into(),
                polylines: crate::library::outlines_of(heart),
                size_mm: 40.0,
            });
        }
        assert_eq!(s.items.len(), 3);
        let boxes: Vec<_> = s.items.iter().map(|i| i.bbox()).collect();
        for b in &boxes {
            assert!((b.2.max(b.3) - 40.0).abs() < 1e-6);
            assert!(!crate::mat::outside_mat(*b));
        }
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let overlap =
                    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
                assert!(!overlap, "{a:?} overlaps {b:?}");
            }
        }
        assert!(s.items.iter().all(|i| i.layer == cut));
        assert!(s.plan(&lib, false).is_ok());
    }

    /// The snowman card from cricut-python: score layer first, then the cut layer.
    #[test]
    fn snowman_card_plans_score_then_cut() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cricut-python/designs/snowman");
        let lib = Library::default();
        let mut s = Studio::new(&lib);
        s.import_files(&[dir.join("card-cut.svg"), dir.join("card-score.svg")]);
        for m in &s.messages {
            println!("{m}");
        }
        assert_eq!(s.items.len(), 2);
        // both files are on the same mat-sized page: they keep their places and line up
        let cut = s.items.iter().find(|i| i.name == "card-cut").unwrap();
        let score = s.items.iter().find(|i| i.name == "card-score").unwrap();
        assert_eq!(cut.layer, s.layers[1].id);
        assert_eq!(score.layer, s.layers[0].id);
        assert_eq!(cut.scale, 1.0);
        assert!((score.u - 13.0).abs() < 0.01, "score at {}", score.u);
        let plan = s.plan(&lib, false).clone().unwrap();
        assert_eq!(plan.parts.len(), 2);
        assert!(plan.parts[0].label.starts_with("Score"));
        assert!(plan.parts[1].label.starts_with("Cut"));
        for p in &plan.parts {
            println!(
                "{}: {} paths, {} commands",
                p.label,
                p.job.paths.len(),
                p.job.commands.len()
            );
        }
    }
}
