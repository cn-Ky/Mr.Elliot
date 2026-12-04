#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Mr. Elliot — RAM-only, cross-platform GUI OSINT suite.
//! Tüm sorgular herkese açık kaynaklara yapılır; hiçbir sonuç diske yazılmaz.

mod app;
mod modules;
mod types;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([960.0, 620.0])
            .with_title("Mr. Elliot — OSINT Suite"),
        ..Default::default()
    };

    eframe::run_native(
        "Mr. Elliot",
        options,
        Box::new(|cc| Box::new(app::App::new(cc))),
    )
}
