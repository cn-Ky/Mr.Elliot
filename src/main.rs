// Release derlemesinde Windows'ta konsol penceresi AÇILMAZ (doğrudan GUI).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Mr. Elliot — RAM-only, cross-platform GUI OSINT suite.
//! Tüm sorgular herkese açık kaynaklara yapılır; hiçbir sonuç diske yazılmaz.
//!
//! CLI modu:  mr-elliot --cli [--json] <modül> <hedef>
//! Modüller:  auto | user | email | domain | ip | github | phone | archive | crypto | image
//! Diğer:     --version | --update | --install-desktop | --uninstall-desktop

mod app;
mod cli;
mod integrate;
mod modules;
mod pivots;
mod report;
mod types;
mod update;

use eframe::egui;

/// Pencere/görev çubuğu ikonu (assets/icons/icon-256.png gömülü).
fn window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/icons/icon-256.png"),
        image::ImageFormat::Png,
    )
    .ok()?
    .into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

/// Windows'ta GUI alt sistemiyle derlenen exe, CLI modunda üst sürecin
/// konsoluna bağlanır; böylece terminalden çalıştırınca çıktı görünür.
#[cfg(windows)]
fn attach_parent_console() {
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
#[cfg(not(windows))]
fn attach_parent_console() {}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--cli") => {
            attach_parent_console();
            return cli::run(&args[2..]);
        }
        Some("--version" | "-V" | "version") => {
            attach_parent_console();
            println!("Mr. Elliot {}", update::CURRENT);
            return Ok(());
        }
        Some("--update") => {
            attach_parent_console();
            return cli::run_update();
        }
        Some("--install-desktop") => {
            attach_parent_console();
            match integrate::install() {
                Ok(m) => println!("{m}"),
                Err(e) => {
                    eprintln!("HATA: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("--uninstall-desktop") => {
            attach_parent_console();
            match integrate::uninstall() {
                Ok(m) => println!("{m}"),
                Err(e) => {
                    eprintln!("HATA: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("--help" | "-h") => {
            attach_parent_console();
            print!("{}", cli::USAGE);
            return Ok(());
        }
        _ => {}
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1240.0, 800.0])
        .with_min_inner_size([980.0, 640.0])
        .with_title("Mr. Elliot — OSINT Suite")
        // Linux/Wayland: .desktop dosyasındaki StartupWMClass ile eşleşir (ikon + gruplama)
        .with_app_id("mr-elliot");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "mr-elliot",
        options,
        Box::new(|cc| Box::new(app::App::new(cc))),
    )
}
