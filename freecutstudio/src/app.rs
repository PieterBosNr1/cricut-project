//! The Freecut Studio window: mode tabs and connection on top, the mode's own panel on the left,
//! the mat in the middle, the job and the machine on the right.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, Color32, Key, RichText, Vec2};

use crate::bench::Bench;
use crate::job::{self, Plan};
use crate::keypad::KeypadWindow;
use crate::library::ShapeLibrary;
use crate::machine::{self, Event, Machine, Request, RunPart};
use crate::materials::{Library, LibraryWindow};
use crate::project::{self, ProjectFile};
use crate::studio::{self, DocKey, Studio};

#[derive(PartialEq)]
enum Link {
    Disconnected,
    Connecting,
    Connected { version: String },
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Studio,
    Bench,
}

struct Run {
    sent: usize,
    total: usize,
    pos: Option<(i32, i32)>,
    paused: Option<String>,
}

pub struct App {
    machine: Machine,
    ports: Vec<String>,
    port: Option<String>,
    link: Link,
    run: Option<Run>,
    log: Vec<String>,
    manual_command: String,
    display_text: String,

    lib: Library,
    lib_window: LibraryWindow,
    shape_library: ShapeLibrary,
    keypad: KeypadWindow,
    mode: Mode,
    bench: Bench,
    studio: Studio,
    unload: bool,
    show_travel: bool,
    confirm_cut: Option<Arc<Plan>>,

    /// The open project file, and what it held when last saved or opened.
    project_path: Option<PathBuf>,
    saved: (DocKey, bool),
    /// Waiting for "save changes?" before doing this.
    pending: Option<FileAction>,
    quitting: bool,
    title: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let ports = machine::list_ports();
        let lib = Library::load();
        let studio = Studio::new(&lib);
        let studio_key = studio.doc_key();
        Self {
            machine: Machine::spawn(move || ctx.request_repaint()),
            port: ports.first().cloned(),
            ports,
            link: Link::Disconnected,
            run: None,
            log: Vec::new(),
            manual_command: String::new(),
            display_text: String::new(),
            bench: Bench::new(&lib),
            studio,
            lib,
            lib_window: LibraryWindow::default(),
            shape_library: ShapeLibrary::default(),
            keypad: KeypadWindow::default(),
            mode: Mode::Studio,
            unload: false,
            show_travel: true,
            confirm_cut: None,
            project_path: None,
            saved: (studio_key, false),
            pending: None,
            quitting: false,
            title: String::new(),
        }
    }

    fn busy(&self) -> bool {
        self.run.is_some()
    }

    fn plan(&mut self) -> Result<Arc<Plan>, String> {
        match self.mode {
            Mode::Bench => self.bench.plan(self.unload).map(Arc::new),
            Mode::Studio => self.studio.plan(&self.lib, self.unload).clone(),
        }
    }

    // ------------------------------------------------------------------ machine

    fn handle_events(&mut self) {
        while let Ok(ev) = self.machine.rx.try_recv() {
            match ev {
                Event::Connected { port, version } => {
                    self.log.push(format!("Connected to {port}: {version}"));
                    self.link = Link::Connected { version };
                }
                Event::Disconnected { reason } => {
                    self.log.push(match reason {
                        Some(r) => format!("Disconnected: {r}"),
                        None => "Disconnected.".into(),
                    });
                    self.link = Link::Disconnected;
                    self.run = None;
                }
                Event::Log(l) => self.log.push(l),
                Event::Progress { sent, total, pos } => {
                    if let Some(r) = &mut self.run {
                        (r.sent, r.total, r.pos) = (sent, total, pos);
                    }
                }
                Event::Paused(label) => {
                    self.log.push(format!("Paused before {label}."));
                    if let Some(r) = &mut self.run {
                        r.paused = Some(label);
                        r.pos = Some((0, 0));
                    }
                }
                Event::Resumed => {
                    if let Some(r) = &mut self.run {
                        r.paused = None;
                    }
                }
                Event::Finished => {
                    self.log.push("Done.".into());
                    self.run = None;
                }
                Event::Aborted { by_stop } => {
                    self.log.push(if by_stop {
                        "Cut stopped with STOP on the machine. The blade is up; the next job or \
                         machine button carries on from here."
                            .into()
                    } else {
                        "Aborted. Blade up and back to the start point.".into()
                    });
                    self.run = None;
                }
                Event::Stop => {
                    self.keypad.stop_pressed();
                    self.log.push("STOP pressed on the machine.".into());
                }
                Event::Error(e) => {
                    self.log.push(format!("Error: {e}"));
                    self.run = None;
                }
                Event::Key(code) => {
                    self.keypad.pressed(code);
                    let paused = self.run.as_ref().is_some_and(|r| r.paused.is_some());
                    if paused && self.keypad.is_continue(code) {
                        self.log.push(format!(
                            "Key {} on the machine: continuing.",
                            self.keypad.describe(code)
                        ));
                        self.machine.resume();
                    } else {
                        self.log.push(format!(
                            "Key {} pressed on the machine.",
                            self.keypad.describe(code)
                        ));
                    }
                }
                Event::Heard(line) => {
                    self.log.push(format!("Machine says: {line}"));
                    self.keypad.heard(line);
                }
            }
        }
        self.log.append(&mut self.studio.messages);
        if self.log.len() > 500 {
            self.log.drain(..self.log.len() - 500);
        }
    }

    fn start_cut(&mut self, plan: &Plan) {
        let mut parts: Vec<RunPart> = plan
            .parts
            .iter()
            .map(|p| RunPart {
                label: p.label.clone(),
                pause_before: p.pause_before,
                commands: p.job.commands.clone(),
            })
            .collect();
        parts.push(RunPart {
            label: "end".into(),
            pause_before: false,
            commands: vec![plan.end_command()],
        });
        self.log.push(format!(
            "Cutting {} part(s), {} paths, {} commands.",
            plan.parts.len(),
            plan.total_paths(),
            plan.total_commands()
        ));
        self.run = Some(Run {
            sent: 0,
            total: plan.total_commands(),
            pos: None,
            paused: None,
        });
        self.machine.request(Request::Run {
            title: self.project_name(),
            parts,
        });
    }

    // ------------------------------------------------------------------ panels

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Freecut Studio");
            ui.separator();
            ui.add_enabled_ui(!self.busy(), |ui| {
                ui.menu_button("File", |ui| {
                    if ui
                        .add(egui::Button::new("New project").shortcut_text("⌘N"))
                        .clicked()
                    {
                        self.request(FileAction::New);
                    }
                    if ui
                        .add(egui::Button::new("Open project…").shortcut_text("⌘O"))
                        .clicked()
                    {
                        self.request(FileAction::Open(None));
                    }
                    ui.separator();
                    if ui
                        .add(egui::Button::new("Save").shortcut_text("⌘S"))
                        .clicked()
                    {
                        self.save();
                    }
                    if ui
                        .add(egui::Button::new("Save as…").shortcut_text("⇧⌘S"))
                        .clicked()
                    {
                        self.save_as();
                    }
                    ui.separator();
                    if ui.button("Import SVG…").clicked() {
                        self.mode = Mode::Studio;
                        self.studio.import_dialog();
                    }
                });
            });
            ui.add_enabled_ui(!self.busy(), |ui| {
                ui.selectable_value(
                    &mut self.mode,
                    Mode::Studio,
                    RichText::new("🗐 Studio").size(15.0),
                );
                ui.selectable_value(
                    &mut self.mode,
                    Mode::Bench,
                    RichText::new("🔬 Test bench").size(15.0),
                );
            });
            ui.separator();
            if ui.button("Materials…").clicked() {
                self.lib_window.open = !self.lib_window.open;
            }
            if ui
                .button("Keypad…")
                .on_hover_text("See which keys on the machine send what, and name them")
                .clicked()
            {
                self.keypad.open = !self.keypad.open;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match &self.link {
                    Link::Disconnected => {
                        ui.colored_label(Color32::GRAY, "● not connected");
                        if ui
                            .add_enabled(self.port.is_some(), egui::Button::new("Connect"))
                            .clicked()
                        {
                            self.link = Link::Connecting;
                            self.machine
                                .request(Request::Connect(self.port.clone().unwrap()));
                        }
                    }
                    Link::Connecting => {
                        ui.label("connecting…");
                        ui.spinner();
                    }
                    Link::Connected { version } => {
                        ui.colored_label(Color32::from_rgb(40, 170, 80), format!("● {version}"));
                        if ui
                            .add_enabled(!self.busy(), egui::Button::new("Disconnect"))
                            .clicked()
                        {
                            self.machine.request(Request::Disconnect);
                        }
                    }
                }
                let connected = self.link != Link::Disconnected;
                ui.add_enabled_ui(!connected, |ui| {
                    if ui
                        .button("⟳")
                        .on_hover_text("Look for serial ports again")
                        .clicked()
                    {
                        self.ports = machine::list_ports();
                        if self.port.as_ref().is_none_or(|p| !self.ports.contains(p)) {
                            self.port = self.ports.first().cloned();
                        }
                    }
                    egui::ComboBox::from_id_salt("port")
                        .width(220.0)
                        .selected_text(self.port.as_deref().unwrap_or("no serial port found"))
                        .show_ui(ui, |ui| {
                            for p in &self.ports {
                                ui.selectable_value(&mut self.port, Some(p.clone()), p);
                            }
                        });
                });
            });
        });
    }

    fn job_panel(&mut self, ui: &mut egui::Ui, plan: &Result<Arc<Plan>, String>) {
        let busy = self.busy();
        ui.heading("Job");
        match plan {
            Ok(plan) => {
                for (i, p) in plan.parts.iter().enumerate() {
                    ui.label(RichText::new(format!("{}. {}", i + 1, p.label)).strong());
                    ui.weak(format!(
                        "{}{} paths, {} commands, about {}",
                        if p.pause_before {
                            "⏸ pause first · "
                        } else {
                            ""
                        },
                        p.job.paths.len(),
                        p.job.commands.len(),
                        job::format_duration(p.job.estimated_seconds)
                    ));
                }
                ui.label(format!(
                    "Total about {}",
                    job::format_duration(plan.estimated_seconds())
                ));
            }
            Err(e) => {
                ui.colored_label(Color32::from_rgb(220, 80, 60), e);
            }
        }
        ui.add_enabled(
            !busy,
            egui::Checkbox::new(&mut self.unload, "Roll the mat out when done"),
        );

        ui.add_space(6.0);
        if let Some(run) = &self.run {
            let frac = if run.total > 0 {
                run.sent as f32 / run.total as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(frac).text(format!("{}/{} commands", run.sent, run.total)),
            );
            if let Some(label) = &run.paused {
                ui.colored_label(
                    Color32::from_rgb(210, 150, 30),
                    format!("⏸ Paused. Next: {label}."),
                );
                ui.label(format!(
                    "Change the blade or its depth now, then continue (here, or with the {} key on the machine).",
                    crate::keypad::CONTINUE_NAME
                ));
                if ui
                    .add(
                        egui::Button::new("▶ Continue")
                            .min_size(Vec2::new(ui.available_width(), 30.0)),
                    )
                    .clicked()
                {
                    self.machine.resume();
                }
            }
            if ui
                .add(egui::Button::new("■ Abort").fill(Color32::from_rgb(190, 50, 40)))
                .clicked()
            {
                self.machine.abort();
            }
        } else {
            let connected = matches!(self.link, Link::Connected { .. });
            let button = egui::Button::new(RichText::new("✂ Cut").size(18.0))
                .min_size(Vec2::new(ui.available_width(), 36.0));
            let resp = ui.add_enabled(connected && plan.is_ok(), button);
            let resp = if connected {
                resp
            } else {
                resp.on_disabled_hover_text("Connect to the cutter first.")
            };
            if resp.clicked()
                && let Ok(p) = plan
            {
                self.confirm_cut = Some(p.clone());
            }
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(plan.is_ok(), egui::Button::new("Copy commands"))
                .clicked()
                && let Ok(p) = plan
            {
                ui.ctx().copy_text(p.all_commands().join("\n"));
                self.log.push("Commands copied to the clipboard.".into());
            }
            if ui
                .add_enabled(plan.is_ok(), egui::Button::new("Save commands…"))
                .on_hover_text("A text file that `cricut.py run` can also send")
                .clicked()
                && let Ok(p) = plan
                && let Some(file) = rfd::FileDialog::new()
                    .add_filter("Text", &["txt"])
                    .set_file_name("job.txt")
                    .save_file()
            {
                let text = p.all_commands().join("\n") + "\n";
                self.log.push(match std::fs::write(&file, text) {
                    Ok(()) => format!("Commands written to {}", file.display()),
                    Err(e) => format!("Could not write {}: {e}", file.display()),
                });
            }
        });
    }

    fn machine_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Machine");
        let ready = matches!(self.link, Link::Connected { .. }) && !self.busy();
        ui.add_enabled_ui(ready, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Home")
                    .on_hover_text("Blade up, back to the start point")
                    .clicked()
                {
                    self.machine.request(Request::Send(machine::home()));
                }
                if ui.button("Unload mat").clicked() {
                    self.machine.request(Request::Send(machine::unload()));
                }
            });
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.manual_command)
                        .hint_text("e.g. move 400 400")
                        .desired_width(150.0),
                );
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if (ui.button("Send").clicked() || enter) && !self.manual_command.trim().is_empty()
                {
                    let cmd = self.manual_command.trim().to_string();
                    self.machine.request(Request::Send(vec![cmd]));
                    self.manual_command.clear();
                }
            });
            let newer = matches!(&self.link, Link::Connected { version }
                if machine::is_newer_firmware(version));
            ui.add_enabled_ui(newer, |ui| {
                ui.horizontal(|ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.display_text)
                            .hint_text("text for the display")
                            .char_limit(machine::DISPLAY_WIDTH)
                            .desired_width(150.0),
                    );
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if ui
                        .button("Show")
                        .on_hover_text(
                            "Shows up to 16 characters on the machine's display; empty clears it",
                        )
                        .clicked()
                        || enter
                    {
                        self.machine
                            .request(Request::Display(self.display_text.clone()));
                    }
                })
                .response
                .on_disabled_hover_text("Needs Freecut 0.2 or later on the machine");
            });
        });
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(plan) = self.confirm_cut.clone() else {
            return;
        };
        let modal = egui::Modal::new(egui::Id::unique("confirm_cut")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading("Ready to cut?");
            ui.label("Is the mat loaded with the material on it?");
            ui.add_space(4.0);
            for (i, p) in plan.parts.iter().enumerate() {
                ui.label(format!("{}. {}", i + 1, p.label));
            }
            if plan
                .parts
                .windows(2)
                .any(|w| !w[1].pause_before && part_blade(&w[0]) != part_blade(&w[1]))
            {
                ui.colored_label(
                    Color32::from_rgb(210, 150, 30),
                    "Layers need different blade dial settings without a pause in between. \
                     Turn on \"Pause before\" on the layer to change the dial.",
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("✂ Cut").clicked() {
                    self.confirm_cut = None;
                    self.start_cut(&plan);
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_cut = None;
                }
            });
        });
        if modal.should_close() {
            self.confirm_cut = None;
        }
    }

    fn dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<_> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if files.is_empty() || self.busy() {
            return;
        }
        self.mode = Mode::Studio;
        let (projects, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| {
            f.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(project::EXTENSION))
        });
        if let Some(p) = projects.into_iter().next() {
            self.request(FileAction::Open(Some(p)));
        }
        let (svgs, other): (Vec<_>, Vec<_>) = files
            .into_iter()
            .partition(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")));
        for f in other {
            self.log
                .push(format!("{} is not an SVG or project file.", f.display()));
        }
        self.studio.import_files(&svgs);
    }
}

#[derive(Clone, PartialEq)]
enum FileAction {
    New,
    /// Open this file, or ask which one.
    Open(Option<PathBuf>),
    Quit,
}

impl App {
    fn dirty(&self) -> bool {
        self.studio.doc_key() != self.saved.0 || self.unload != self.saved.1
    }

    fn mark_saved(&mut self) {
        self.saved = (self.studio.doc_key(), self.unload);
    }

    fn project_name(&self) -> String {
        self.project_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into())
    }

    /// Do `action`, but first ask to save when there are unsaved changes.
    fn request(&mut self, action: FileAction) {
        if self.dirty() {
            self.pending = Some(action);
        } else {
            self.perform(action);
        }
    }

    fn perform(&mut self, action: FileAction) {
        match action {
            FileAction::New => {
                self.studio = Studio::new(&self.lib);
                self.project_path = None;
                self.unload = false;
                self.mode = Mode::Studio;
                self.mark_saved();
                self.log.push("New project.".into());
            }
            FileAction::Open(path) => {
                let path = path.or_else(|| {
                    rfd::FileDialog::new()
                        .add_filter("Freecut Studio project", &[project::EXTENSION])
                        .pick_file()
                });
                if let Some(p) = path {
                    self.open_path(&p);
                }
            }
            FileAction::Quit => {
                self.quitting = true;
                // the close request is sent from `ui`, where the context is at hand
            }
        }
    }

    fn open_path(&mut self, path: &Path) {
        match ProjectFile::load(path) {
            Ok(p) => {
                let unload = p.unload;
                let (studio, notes) = Studio::from_project(p, &mut self.lib);
                self.studio = studio;
                self.unload = unload;
                self.project_path = Some(path.to_path_buf());
                self.mode = Mode::Studio;
                self.mark_saved();
                self.log.push(format!("Opened {}.", path.display()));
                self.log.extend(notes);
            }
            Err(e) => self.log.push(e),
        }
    }

    /// Save to the current file, or ask for one. Returns false when nothing was saved.
    fn save(&mut self) -> bool {
        match self.project_path.clone() {
            Some(p) => self.write(&p),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) -> bool {
        let name = format!("{}.{}", self.project_name(), project::EXTENSION);
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Freecut Studio project", &[project::EXTENSION])
            .set_file_name(name);
        if let Some(dir) = self.project_path.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(dir);
        }
        let Some(mut path) = dialog.save_file() else {
            return false;
        };
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case(project::EXTENSION))
        {
            path.set_extension(project::EXTENSION);
        }
        self.write(&path)
    }

    fn write(&mut self, path: &Path) -> bool {
        match self.studio.to_project(&self.lib, self.unload).save(path) {
            Ok(()) => {
                self.project_path = Some(path.to_path_buf());
                self.mark_saved();
                self.log.push(format!("Saved {}.", path.display()));
                true
            }
            Err(e) => {
                self.log.push(e);
                false
            }
        }
    }

    fn file_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{KeyboardShortcut, Modifiers};
        if self.busy() || self.pending.is_some() {
            return;
        }
        let cmd = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let cmd_shift = |k| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
        // check the longer shortcut first: ⌘S would also match ⇧⌘S
        if ctx.input_mut(|i| i.consume_shortcut(&cmd_shift(Key::S))) {
            self.save_as();
        } else if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::S))) {
            self.save();
        } else if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::O))) {
            self.request(FileAction::Open(None));
        } else if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::N))) {
            self.request(FileAction::New);
        }
    }

    /// Window close button: ask to save first.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(FileAction::Quit);
        }
        if self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn save_changes_dialog(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending.clone() else {
            return;
        };
        let name = self.project_name();
        let modal = egui::Modal::new(egui::Id::unique("save_changes")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading(format!("Save changes to \"{name}\"?"));
            ui.label("Your changes will be lost if you don't save them.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    self.pending = None;
                    if self.save() {
                        self.perform(action.clone());
                    }
                }
                if ui.button("Don't save").clicked() {
                    self.pending = None;
                    self.perform(action.clone());
                }
                if ui.button("Cancel").clicked() {
                    self.pending = None;
                }
            });
        });
        if modal.should_close() {
            self.pending = None;
        }
        if self.quitting {
            ctx.request_repaint();
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = format!(
            "{}{} — Freecut Studio",
            self.project_name(),
            if self.dirty() { " • unsaved" } else { "" }
        );
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// The blade dial a part's label asks for ("… (blade 6)").
fn part_blade(p: &job::PlanPart) -> Option<&str> {
    p.label.rsplit_once("(blade ").map(|(_, b)| b)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_events();
        self.dropped_files(&ctx);
        self.file_shortcuts(&ctx);
        self.handle_close(&ctx);

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        let busy = self.busy();
        let mut action = None;
        egui::Panel::left("side")
            .default_size(320.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.mode {
                    Mode::Studio => action = self.studio.side_panel(ui, &self.lib, busy),
                    Mode::Bench => self.bench.side_panel(ui, &mut self.lib, busy),
                });
            });
        match action {
            Some(studio::Action::EditMaterial(id)) => self.lib_window.open_at(id),
            Some(studio::Action::OpenShapeLibrary) => {
                self.shape_library.open = !self.shape_library.open
            }
            None => {}
        }

        let plan = self.plan();
        egui::Panel::right("job")
            .default_size(300.0)
            .show(ui, |ui| {
                self.job_panel(ui, &plan);
                ui.add_space(8.0);
                self.machine_panel(ui);
                ui.add_space(8.0);
                ui.heading("Log");
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for l in &self.log {
                            ui.monospace(l);
                        }
                    });
            });
        egui::Panel::bottom("view").show(ui, |ui| {
            ui.horizontal(|ui| {
                let snap = match self.mode {
                    Mode::Studio => &mut self.studio.snap,
                    Mode::Bench => &mut self.bench.snap,
                };
                ui.checkbox(snap, "Snap to 1 mm");
                ui.checkbox(&mut self.show_travel, "Show blade-up moves");
                ui.separator();
                ui.weak("Drag to move · arrows nudge 1 mm (shift: 10 mm) · Delete removes");
            });
        });

        let blade = self.run.as_ref().and_then(|r| r.pos);
        let plan_ref = plan.as_deref().ok();
        egui::CentralPanel::default().show(ui, |ui| match self.mode {
            Mode::Studio => self.studio.canvas(ui, plan_ref, blade, self.show_travel),
            Mode::Bench => self.bench.canvas(ui, plan_ref, blade, self.show_travel),
        });

        self.lib_window.show(&ctx, &mut self.lib);
        if self.mode == Mode::Studio
            && !self.busy()
            && let Some(pick) = self
                .shape_library
                .show(&ctx, &self.studio.selected_layer_name())
        {
            self.studio.add_library_shape(pick);
        }
        let connected = matches!(self.link, Link::Connected { .. });
        self.keypad.show(&ctx, connected);
        if let Some(e) = self.lib.save_if_changed() {
            self.log.push(e);
        }
        if let Some(e) = self.keypad.save_if_changed() {
            self.log.push(e);
        }
        self.confirm_dialog(&ctx);
        self.save_changes_dialog(&ctx);
        self.update_title(&ctx);
    }
}
