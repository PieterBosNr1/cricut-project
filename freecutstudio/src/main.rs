//! Freecut Studio: design simple shapes on the mat and cut them on a Cricut Personal
//! running the Freecut firmware.

mod app;
mod bench;
#[cfg(test)]
mod icon;
mod job;
mod keypad;
mod library;
mod library_data;
mod machine;
mod mat;
mod materials;
mod optimize;
mod project;
mod shapes;
mod studio;
mod svgimport;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Freecut Studio")
            .with_inner_size([1200.0, 860.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Freecut Studio",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
