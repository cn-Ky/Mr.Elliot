#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Mr. Elliot — RAM-only, cross-platform GUI OSINT suite.
//! Tüm sorgular herkese açık kaynaklara yapılır; hiçbir sonuç diske yazılmaz.
//!
//! CLI modu:  mr-elliot --cli <modül> <hedef>
//! Modüller:  user | email | domain | ip | github | phone | archive
//! Anahtarlar (yalnızca RAM'de): MRELLIOT_HIBP, MRELLIOT_SHODAN,
//!                               MRELLIOT_NUMVERIFY, MRELLIOT_GITHUB

mod app;
mod cli;
mod modules;
mod types;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "--cli" {
        return cli::run(&args[2..]);
    }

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
