//! Mr. Elliot GUI — koyu "fsociety" teması, streaming sonuçlar.
//! Tüm durum RAM'de; program kapanınca her şey kaybolur.

use crate::modules::{tasks_for, HttpCfg, Keys, Tab, TaskCtx};
use crate::types::{Finding, Status};
use eframe::egui;
use tokio::sync::mpsc;

pub struct App {
    tab: Tab,
    query: String,
    hibp: String,
    shodan: String,
    numverify: String,
    gh_token: String,
    tor: bool,
    proxy: String,
    running: bool,
    total: usize,
    done: usize,
    findings: Vec<Finding>,
    filter_text: String,
    only_hits: bool,
    rx: Option<mpsc::UnboundedReceiver<Finding>>,
    rt: tokio::runtime::Runtime,
}

const ACCENT: egui::Color32 = egui::Color32::from_rgb(232, 62, 62);

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::from_rgb(10, 10, 12);
        visuals.hyperlink_color = ACCENT;
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(232, 62, 62, 90);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
        cc.egui_ctx.set_visuals(visuals);

        Self {
            tab: Tab::Username,
            query: String::new(),
            hibp: String::new(),
            shodan: String::new(),
            numverify: String::new(),
            gh_token: String::new(),
            tor: false,
            proxy: String::new(),
            running: false,
            total: 0,
            done: 0,
            findings: Vec::new(),
            filter_text: String::new(),
            only_hits: false,
            rx: None,
            rt: tokio::runtime::Runtime::new().expect("tokio runtime"),
        }
    }

    fn ctx(&self) -> TaskCtx {
        TaskCtx {
            cfg: HttpCfg {
                tor: self.tor,
                proxy: self.proxy.trim().to_string(),
                timeout_secs: 20,
            },
            keys: Keys {
                hibp: self.hibp.trim().to_string(),
                shodan: self.shodan.trim().to_string(),
                numverify: self.numverify.trim().to_string(),
                github_token: self.gh_token.trim().to_string(),
            },
        }
    }

    fn launch(&mut self) {
        let q = self.query.trim().to_string();
        if q.is_empty() || self.running {
            return;
        }

        let tasks = tasks_for(self.tab, &q, &self.ctx());
        self.total = tasks.len();
        self.done = 0;
        self.findings.clear();
        self.running = true;

        let (tx, rx) = mpsc::unbounded_channel();
        self.rx = Some(rx);
        for t in tasks {
            let tx = tx.clone();
            self.rt.spawn(async move {
                let f = t.await;
                let _ = tx.send(f);
            });
        }
    }

    fn poll(&mut self) {
        if let Some(rx) = &mut self.rx {
            loop {
                match rx.try_recv() {
                    Ok(f) => {
                        self.done += 1;
                        self.findings.push(f);
                    }
                    Err(_) => break,
                }
            }
        }
        if self.running && self.total > 0 && self.done >= self.total {
            self.running = false;
            self.rx = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();

        // Üst panel: başlık + sekmeler
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading(
                    egui::RichText::new("MR. ELLIOT")
                        .color(ACCENT)
                        .strong(),
                );
                ui.separator();
                for t in Tab::ALL {
                    ui.selectable_value(&mut self.tab, t, t.label());
                }
            });
            ui.add_space(2.0);
        });

        // Sağ panel: ayarlar + filtre
        egui::SidePanel::right("settings").show(ctx, |ui| {
            ui.heading("⚙ Ayarlar");
            ui.small("Anahtarlar yalnızca RAM'de tutulur");
            ui.separator();
            ui.checkbox(&mut self.tor, "Tor SOCKS5 (127.0.0.1:9050)");
            ui.horizontal(|ui| {
                ui.label("Proxy:");
                ui.text_edit_singleline(&mut self.proxy);
            });
            ui.separator();
            ui.label("API anahtarları (opsiyonel):");
            ui.horizontal(|ui| {
                ui.label("HIBP:");
                ui.text_edit_singleline(&mut self.hibp);
            });
            ui.horizontal(|ui| {
                ui.label("Shodan:");
                ui.text_edit_singleline(&mut self.shodan);
            });
            ui.horizontal(|ui| {
                ui.label("Numverify:");
                ui.text_edit_singleline(&mut self.numverify);
            });
            ui.horizontal(|ui| {
                ui.label("GitHub:");
                ui.text_edit_singleline(&mut self.gh_token);
            });
            ui.separator();
            ui.heading("Filtre");
            ui.text_edit_singleline(&mut self.filter_text);
            ui.checkbox(&mut self.only_hits, "Yalnızca FOUND");
        });

        // Alt panel: durum çubuğu
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let hits = self
                    .findings
                    .iter()
                    .filter(|f| f.status == Status::Found)
                    .count();
                if self.running {
                    ui.spinner();
                }
                ui.label(format!(
                    "{} / {} görev tamamlandı · {} eşleşme",
                    self.done, self.total, hits
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Sonuçları kopyala").clicked() {
                        let mut txt = String::from("modul\tstatus\tdetail\turl\n");
                        for f in &self.findings {
                            let detail: String = f.detail.replace(['\t', '\n'], " ");
                            txt.push_str(&format!(
                                "{}\t{}\t{}\t{}\n",
                                f.module,
                                f.status.label(),
                                detail,
                                f.url
                            ));
                        }
                        ui.output_mut(|o| o.copied_text = txt);
                    }
                    if ui.button("Temizle").clicked() {
                        self.findings.clear();
                        self.done = 0;
                        self.total = 0;
                    }
                });
            });
        });

        // Merkez: sorgu + sonuç tablosu
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                let hint = self.tab.hint();
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(hint)
                        .desired_width(420.0),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.launch();
                }
                if ui
                    .add_enabled(
                        !self.running,
                        egui::Button::new(egui::RichText::new("▶ Sorgula").strong()),
                    )
                    .clicked()
                {
                    self.launch();
                }
            });
            ui.add_space(6.0);

            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let needle = self.filter_text.to_lowercase();
                egui::Grid::new("results")
                    .striped(true)
                    .min_col_width(90.0)
                    .show(ui, |ui| {
                        ui.strong("Modül");
                        ui.strong("Durum");
                        ui.strong("Detay");
                        ui.strong("Link");
                        ui.end_row();

                        for f in &self.findings {
                            if self.only_hits && f.status != Status::Found {
                                continue;
                            }
                            if !needle.is_empty() && !f.matches(&needle) {
                                continue;
                            }
                            ui.label(&f.module);
                            let color = match f.status {
                                Status::Found => egui::Color32::from_rgb(90, 220, 120),
                                Status::NotFound => egui::Color32::GRAY,
                                Status::Info => egui::Color32::from_rgb(230, 200, 90),
                                Status::Error => egui::Color32::from_rgb(232, 90, 90),
                            };
                            ui.colored_label(color, f.status.label());
                            ui.label(&f.detail);
                            if !f.url.is_empty() && ui.link("aç").clicked() {
                                let _ = open::that(&f.url);
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    }
}
