//! Mr. Elliot GUI — koyu "fsociety" teması, streaming sonuçlar.
//! Tüm durum RAM'de; program kapanınca her şey kaybolur.
//! Sonuçlar yalnızca kullanıcı açıkça dışa aktarırsa diske yazılır.

use crate::modules::{tasks_for, HttpCfg, Keys, Tab, TaskCtx};
use crate::pivots::{self, Pivot};
use crate::types::{Finding, Status};
use crate::update::{self, Release, UpdateError};
use std::time::{Duration, Instant};
use eframe::egui;
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};

/// Aynı anda açık HTTP görevi üst sınırı — hedef siteleri boğmamak için.
const MAX_CONCURRENCY: usize = 10;

/// Otomatik güncelleme denetim aralığı.
const UPDATE_RECHECK: Duration = Duration::from_secs(6 * 3600);

enum UpdateState {
    Idle,
    Checking,
    Available(Release),
    Downloading(Release),
    Installed(String),
    Failed(String),
    Dismissed,
}

enum UpdateMsg {
    Checked(Result<Option<Release>, UpdateError>),
    Installed(Result<(), UpdateError>),
}

pub struct App {
    update: UpdateState,
    update_rx: Option<mpsc::UnboundedReceiver<UpdateMsg>>,
    update_progress: update::Progress,
    auto_update: bool,
    manual_check: bool,
    last_check: Option<Instant>,
    exe_path: std::path::PathBuf,
    last_query: String,
    last_tab: Tab,
    pivots: Vec<Pivot>,
    desktop_msg: String,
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
    hits_top: bool,
    status_msg: String,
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
        // Giriş kutuları koyu zeminde net görünsün
        visuals.extreme_bg_color = egui::Color32::from_rgb(22, 22, 27);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(64, 64, 74));
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, ACCENT);
        cc.egui_ctx.set_visuals(visuals);

        let auto_update = std::env::var("MRELLIOT_NO_UPDATE").map(|v| v != "1").unwrap_or(true);
        let mut app = Self {
            update: UpdateState::Idle,
            update_rx: None,
            update_progress: update::Progress::default(),
            auto_update,
            manual_check: false,
            last_check: None,
            exe_path: std::env::current_exe().unwrap_or_default(),
            last_query: String::new(),
            last_tab: Tab::Auto,
            pivots: Vec::new(),
            desktop_msg: String::new(),
            tab: Tab::Auto,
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
            hits_top: true,
            status_msg: "Hazır.".to_string(),
            rx: None,
            rt: tokio::runtime::Runtime::new().expect("tokio runtime"),
        };
        if app.auto_update {
            app.start_check(false);
        }
        app
    }

    // ───────────── güncelleme ─────────────

    fn start_check(&mut self, manual: bool) {
        if matches!(self.update, UpdateState::Checking | UpdateState::Downloading(_)) {
            return;
        }
        self.manual_check = manual;
        self.last_check = Some(Instant::now());
        self.update = UpdateState::Checking;
        let cfg = self.ctx().cfg;
        let (tx, rx) = mpsc::unbounded_channel();
        self.update_rx = Some(rx);
        self.rt.spawn(async move {
            let _ = tx.send(UpdateMsg::Checked(update::check(&cfg).await));
        });
    }

    fn start_install(&mut self, rel: Release) {
        let cfg = self.ctx().cfg;
        let progress = update::Progress::default();
        self.update_progress = progress.clone();
        let (tx, rx) = mpsc::unbounded_channel();
        self.update_rx = Some(rx);
        let r = rel.clone();
        self.update = UpdateState::Downloading(rel);
        self.rt.spawn(async move {
            let _ = tx.send(UpdateMsg::Installed(update::install(&r, &cfg, &progress).await));
        });
    }

    fn poll_update(&mut self) {
        let Some(rx) = &mut self.update_rx else { return };
        let Ok(msg) = rx.try_recv() else { return };
        self.update_rx = None;
        let prev = std::mem::replace(&mut self.update, UpdateState::Idle);
        self.update = match (msg, prev) {
            (UpdateMsg::Checked(Ok(Some(rel))), _) => UpdateState::Available(rel),
            (UpdateMsg::Checked(Ok(None)), _) => {
                if self.manual_check {
                    UpdateState::Failed(format!("Mr. Elliot güncel (v{}).", update::CURRENT))
                } else {
                    UpdateState::Idle
                }
            }
            // Arka plandaki otomatik denetimde hata sessizce yutulur (çevrimdışı olabilir)
            (UpdateMsg::Checked(Err(e)), _) => {
                if self.manual_check { UpdateState::Failed(format!("Güncelleme denetimi: {e}")) } else { UpdateState::Idle }
            }
            (UpdateMsg::Installed(Ok(())), UpdateState::Downloading(r)) => UpdateState::Installed(r.version),
            (UpdateMsg::Installed(Ok(())), _) => UpdateState::Installed(String::new()),
            (UpdateMsg::Installed(Err(e)), _) => UpdateState::Failed(format!("Güncelleme kurulamadı: {e}")),
        };
    }

    fn update_banner(&mut self, ctx: &egui::Context) {
        enum Act { None, Install(Release), Restart, Dismiss, Open(String) }
        let mut act = Act::None;
        let show = !matches!(self.update, UpdateState::Idle | UpdateState::Checking | UpdateState::Dismissed);
        if !show {
            return;
        }
        egui::TopBottomPanel::top("update_banner")
            .frame(egui::Frame::none().fill(egui::Color32::from_rgb(40, 8, 12)).inner_margin(egui::Margin::symmetric(10.0, 6.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| match &self.update {
                    UpdateState::Available(r) => {
                        ui.colored_label(ACCENT, format!("⬆ Yeni sürüm hazır: v{} (şu an v{})", r.version, update::CURRENT));
                        if ui.button("Şimdi güncelle").clicked() { act = Act::Install(r.clone()); }
                        if ui.link("Sürüm notları").on_hover_text(crate::modules::util::clip(&r.notes, 400)).clicked() { act = Act::Open(r.page_url.clone()); }
                        if ui.button("Sonra").clicked() { act = Act::Dismiss; }
                    }
                    UpdateState::Downloading(r) => {
                        ui.spinner();
                        ui.label(format!("v{} indiriliyor ve doğrulanıyor…", r.version));
                        ui.add(egui::ProgressBar::new(self.update_progress.fraction()).desired_width(220.0).show_percentage());
                    }
                    UpdateState::Installed(v) => {
                        ui.colored_label(egui::Color32::from_rgb(90, 220, 120), format!("✓ Güncelleme kuruldu{}.", if v.is_empty() { String::new() } else { format!(" (v{v})") }));
                        if ui.button("Yeniden başlat").clicked() { act = Act::Restart; }
                        if ui.button("Sonra").clicked() { act = Act::Dismiss; }
                    }
                    UpdateState::Failed(m) => {
                        ui.label(m);
                        if ui.button("Kapat").clicked() { act = Act::Dismiss; }
                        if m.contains("sürüm sayfasından") && ui.link("Sürüm sayfası").clicked() {
                            act = Act::Open(format!("https://github.com/{}/releases/latest", update::REPO));
                        }
                    }
                    _ => {}
                });
            });
        match act {
            Act::Install(r) => self.start_install(r),
            Act::Dismiss => self.update = UpdateState::Dismissed,
            Act::Open(u) => { let _ = open::that(u); }
            Act::Restart => {
                if update::relaunch(&self.exe_path).is_ok() {
                    std::process::exit(0);
                } else {
                    self.update = UpdateState::Failed("Otomatik yeniden başlatılamadı — programı elle açın.".into());
                }
            }
            Act::None => {}
        }
    }

    fn export_html(&mut self) {
        if self.findings.is_empty() {
            self.status_msg = "Rapor için sonuç yok.".into();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("mr-elliot-rapor.html")
            .add_filter("HTML", &["html"])
            .save_file()
        else {
            return;
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let when = format!("{} {:02}:{:02} UTC", crate::modules::util::fmt_unix(now), (now / 3600) % 24, (now / 60) % 60);
        let html = crate::report::html(&self.last_query, self.last_tab.label(), &self.findings, update::CURRENT, &when);
        self.status_msg = match std::fs::write(&path, html) {
            Ok(_) => format!("Rapor yazıldı: {}", path.display()),
            Err(e) => format!("Rapor yazılamadı: {e}"),
        };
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

        self.last_query = q.clone();
        self.last_tab = self.tab;
        self.pivots.clear();
        let tasks = tasks_for(self.tab, &q, &self.ctx());
        self.total = tasks.len();
        self.done = 0;
        self.findings.clear();
        self.running = true;
        self.status_msg = format!("{} görev başlatıldı (eşzamanlılık: {MAX_CONCURRENCY})", tasks.len());

        let (tx, rx) = mpsc::unbounded_channel();
        self.rx = Some(rx);
        let sem = Arc::new(Semaphore::new(MAX_CONCURRENCY));
        for t in tasks {
            let tx = tx.clone();
            let sem = sem.clone();
            self.rt.spawn(async move {
                let _permit = sem.acquire().await;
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
            let hits = self.findings.iter().filter(|f| f.status == Status::Found).count();
            self.pivots = pivots::extract(&self.findings, &self.last_query);
            self.status_msg = format!("Tamamlandı — {hits} eşleşme bulundu.");
        }
    }

    fn export_csv(&mut self) {
        if self.findings.is_empty() {
            self.status_msg = "Dışa aktarılacak sonuç yok.".into();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("mr-elliot-sonuclar.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        let mut csv = String::from("modul,durum,hedef,detay,url\n");
        for f in &self.findings {
            let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            csv.push_str(&format!(
                "{},{},{},{},{}\n",
                esc(&f.module),
                f.status.label(),
                esc(&f.target),
                esc(&f.detail),
                esc(&f.url)
            ));
        }
        match std::fs::write(&path, csv) {
            Ok(_) => {
                self.status_msg = format!("CSV yazıldı: {}", path.display());
            }
            Err(e) => self.status_msg = format!("CSV yazılamadı: {e}"),
        }
    }

    fn export_json(&mut self) {
        if self.findings.is_empty() {
            self.status_msg = "Dışa aktarılacak sonuç yok.".into();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("mr-elliot-sonuclar.json")
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        match serde_json::to_string_pretty(&self.findings)
            .map_err(|e| e.to_string())
            .and_then(|s| std::fs::write(&path, s).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                self.status_msg = format!("JSON yazıldı: {}", path.display());
            }
            Err(e) => self.status_msg = format!("JSON yazılamadı: {e}"),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        self.poll_update();
        if self.auto_update && self.last_check.map(|t| t.elapsed() > UPDATE_RECHECK).unwrap_or(false) {
            self.start_check(false);
        }
        ctx.request_repaint_after(Duration::from_millis(if self.running || matches!(self.update, UpdateState::Checking | UpdateState::Downloading(_)) { 100 } else { 1000 }));
        self.update_banner(ctx);

        // Üst panel: başlık + sekmeler
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading(
                    egui::RichText::new("MR. ELLIOT")
                        .color(ACCENT)
                        .strong(),
                );
                ui.weak(format!("v{}", update::CURRENT));
            });
            ui.horizontal_wrapped(|ui| {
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
            ui.heading("Güncelleme");
            ui.checkbox(&mut self.auto_update, "Yeni sürümü otomatik denetle");
            if ui.button("Şimdi denetle").clicked() {
                self.start_check(true);
            }
            if matches!(self.update, UpdateState::Checking) {
                ui.horizontal(|ui| { ui.spinner(); ui.small("denetleniyor…"); });
            }
            #[cfg(target_os = "linux")]
            {
                ui.separator();
                if !crate::integrate::is_installed() && ui.button("Uygulama menüsüne ekle").clicked() {
                    self.desktop_msg = crate::integrate::install().unwrap_or_else(|e| format!("HATA: {e}"));
                }
                if !self.desktop_msg.is_empty() {
                    ui.small(&self.desktop_msg);
                }
            }
            ui.separator();
            ui.heading("Filtre");
            ui.text_edit_singleline(&mut self.filter_text);
            ui.checkbox(&mut self.only_hits, "Yalnızca FOUND");
            ui.checkbox(&mut self.hits_top, "FOUND üstte sırala");
            if !self.pivots.is_empty() {
                ui.separator();
                ui.heading("↪ Pivot");
                ui.small("Bulgulardan çıkan varlıklar — tıkla, yeni sorgu başlat");
                let mut go: Option<Pivot> = None;
                egui::ScrollArea::vertical().max_height(220.0).id_source("pivots").show(ui, |ui| {
                    for p in &self.pivots {
                        let kind = match p.tab { Tab::Email => "e-posta", Tab::Ip => "ip", _ => "kullanıcı" };
                        if ui.small_button(format!("{kind}: {} ×{}", p.value, p.count)).clicked() {
                            go = Some(p.clone());
                        }
                    }
                });
                if let Some(p) = go {
                    if !self.running {
                        self.tab = p.tab;
                        self.query = p.value;
                        self.launch();
                    }
                }
            }
        });

        // Alt panel: durum çubuğu
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            if self.running && self.total > 0 {
                ui.add(
                    egui::ProgressBar::new(self.done as f32 / self.total as f32)
                        .show_percentage()
                        .text(format!("{} / {}", self.done, self.total)),
                );
            }
            ui.horizontal(|ui| {
                let hits = self
                    .findings
                    .iter()
                    .filter(|f| f.status == Status::Found)
                    .count();
                let miss = self
                    .findings
                    .iter()
                    .filter(|f| f.status == Status::NotFound)
                    .count();
                let err = self
                    .findings
                    .iter()
                    .filter(|f| matches!(f.status, Status::Error | Status::Info))
                    .count();
                if self.running {
                    ui.spinner();
                }
                ui.label(format!(
                    "✓{hits}  ✗{miss}  ?{err} — {}",
                    self.status_msg
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Rapor (HTML)").clicked() {
                        self.export_html();
                    }
                    if ui.button("JSON").clicked() {
                        self.export_json();
                    }
                    if ui.button("CSV").clicked() {
                        self.export_csv();
                    }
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
                        self.status_msg = "Hazır.".into();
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

                // Görüntü sırası: FOUND üstte isteniyorsa bulunandan başla
                let order: Vec<&Finding> = {
                    let all = self.findings.iter().collect::<Vec<_>>();
                    if self.hits_top {
                        let (a, b): (Vec<&Finding>, Vec<&Finding>) = all
                            .into_iter()
                            .partition(|f| f.status == Status::Found);
                        a.into_iter().chain(b).collect()
                    } else {
                        all
                    }
                };

                egui::Grid::new("results")
                    .striped(true)
                    .min_col_width(90.0)
                    .show(ui, |ui| {
                        ui.strong("Modül");
                        ui.strong("Durum");
                        ui.strong("Detay");
                        ui.strong("Link");
                        ui.end_row();

                        for f in order {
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
