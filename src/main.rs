#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod stream;

use std::sync::{Arc, Mutex};

use eframe::egui;
use windows_sys::{Win32::System::Threading::CreateMutexW, w};

use config::Config;
use stream::{Shared, Status, StreamWorker};

/// タイトルバーの文字列。バージョンは Cargo.toml の値を使う
const WINDOW_TITLE: &str = concat!(
    "SwitchBot ドアホン カメラビューア v",
    env!("CARGO_PKG_VERSION")
);

fn main() -> eframe::Result<()> {
    mark_running();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("埋め込みアイコンが不正です");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            // 1280x720 の映像 + ツールバーが収まるサイズ
            .with_inner_size([1296.0, 800.0])
            .with_min_inner_size([480.0, 320.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "SwitchBotDoorPhoneCameraViewer",
        options,
        Box::new(|cc| Ok(Box::new(ViewerApp::new(cc)))),
    )
}

/// 起動中であることをインストーラーに知らせる名前付きミューテックスを作る。
/// 名前は installer/setup.iss の AppMutex と合わせること。
fn mark_running() {
    // ハンドルは閉じず、プロセスの終了時に OS に解放させる
    unsafe {
        CreateMutexW(
            std::ptr::null(),
            0,
            w!("SwitchBotDoorPhoneCameraViewer_Running"),
        )
    };
}

/// Windows のシステムフォントから日本語フォントを読み込む
fn setup_japanese_font(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let candidates = ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"];
    for name in candidates {
        let path = std::path::Path::new(&windir).join("Fonts").join(name);
        if let Ok(data) = std::fs::read(&path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "jp".to_owned(),
                Arc::new(egui::FontData::from_owned(data)),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .push("jp".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

struct ViewerApp {
    config: Config,
    /// 設定ダイアログで編集中の値
    edit_config: Option<Config>,
    shared: Arc<Mutex<Shared>>,
    worker: Option<StreamWorker>,
    status: Status,
    texture: Option<egui::TextureHandle>,
    texture_seq: u64,
    message: Option<String>,
    show_password: bool,
}

impl ViewerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_japanese_font(&cc.egui_ctx);
        let (config, message) = Config::load();
        Self {
            config,
            edit_config: None,
            shared: Arc::new(Mutex::new(Shared::default())),
            worker: None,
            // 起動時は切断状態
            status: Status::Disconnected,
            texture: None,
            texture_seq: 0,
            message,
            show_password: false,
        }
    }

    fn is_active(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| !w.is_finished())
    }

    fn connect(&mut self, ctx: &egui::Context) {
        self.disconnect();
        if self.config.ip_address.trim().is_empty() || self.config.mac_address.trim().is_empty() {
            self.status = Status::Error("IP アドレスと MAC アドレスを設定してください".into());
            return;
        }
        {
            let mut s = self.shared.lock().unwrap();
            s.frame = None;
            s.status = None;
        }
        self.texture = None;
        self.status = Status::Connecting;
        self.worker = Some(StreamWorker::start(
            self.config.clone(),
            self.shared.clone(),
            ctx.clone(),
        ));
    }

    fn disconnect(&mut self) {
        if let Some(mut w) = self.worker.take() {
            w.stop();
        }
        if let Ok(mut s) = self.shared.lock() {
            s.status = None;
        }
        if !matches!(self.status, Status::Error(_)) {
            self.status = Status::Disconnected;
        }
    }

    /// ワーカーからの状態・フレームを取り込む
    fn poll_worker(&mut self, ctx: &egui::Context) {
        let mut s = self.shared.lock().unwrap();
        if let Some(st) = s.status.take() {
            self.status = st;
        }
        if s.frame_seq != self.texture_seq {
            if let Some(frame) = s.frame.take() {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [frame.width, frame.height],
                    &frame.rgba,
                );
                match &mut self.texture {
                    Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        self.texture =
                            Some(ctx.load_texture("camera", image, egui::TextureOptions::LINEAR))
                    }
                }
            }
            self.texture_seq = s.frame_seq;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let active = self.is_active();
            if active {
                if ui.button("⏹ 切断").clicked() {
                    self.status = Status::Disconnected;
                    self.disconnect();
                }
            } else if ui.button("▶ 接続").clicked() {
                let ctx = ui.ctx().clone();
                self.connect(&ctx);
            }
            if ui
                .add_enabled(!active, egui::Button::new("⚙ 設定"))
                .on_disabled_hover_text("切断中のみ変更できます")
                .clicked()
            {
                self.edit_config = Some(self.config.clone());
            }
            ui.separator();
            let (text, color) = match &self.status {
                Status::Disconnected => ("切断中".to_string(), egui::Color32::GRAY),
                Status::Connecting => ("接続中…".to_string(), egui::Color32::from_rgb(220, 170, 0)),
                Status::Streaming => ("受信中".to_string(), egui::Color32::from_rgb(0, 180, 80)),
                Status::Error(e) => (format!("エラー: {e}"), egui::Color32::from_rgb(220, 60, 60)),
            };
            ui.colored_label(color, "●");
            ui.label(text);
        });
        ui.horizontal(|ui| {
            ui.weak(self.config.rtsp_url_masked());
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(edit) = self.edit_config.as_mut() else {
            return;
        };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        egui::Window::new("設定")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("ユーザー名");
                        ui.text_edit_singleline(&mut edit.user);
                        ui.end_row();

                        ui.label("パスワード");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut edit.password)
                                    .password(!self.show_password),
                            );
                            ui.checkbox(&mut self.show_password, "表示");
                        });
                        ui.end_row();

                        ui.label("IP アドレス");
                        ui.text_edit_singleline(&mut edit.ip_address);
                        ui.end_row();

                        ui.label("ポート");
                        ui.add(egui::DragValue::new(&mut edit.port).range(1..=65535));
                        ui.end_row();

                        ui.label("MAC アドレス");
                        ui.text_edit_singleline(&mut edit.mac_address);
                        ui.end_row();

                        ui.label("ストリーム");
                        ui.text_edit_singleline(&mut edit.stream);
                        ui.end_row();

                        ui.label("解像度");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut edit.width).range(16..=7680));
                            ui.label("×");
                            ui.add(egui::DragValue::new(&mut edit.height).range(16..=4320));
                        });
                        ui.end_row();

                        ui.label("トークン");
                        ui.add(
                            egui::TextEdit::singleline(&mut edit.token)
                                .password(!self.show_password)
                                .desired_width(320.0),
                        );
                        ui.end_row();
                    });
                ui.add_space(4.0);
                ui.weak(format!("URL: {}", edit.rtsp_url_masked()));
                ui.weak(format!("保存先: {}", Config::path().display()));
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("保存").clicked() {
                        save = true;
                    }
                    if ui.button("キャンセル").clicked() {
                        cancel = true;
                    }
                });
            });

        if save {
            let new_cfg = edit.clone();
            match new_cfg.save() {
                Ok(()) => {
                    self.config = new_cfg;
                    self.message = Some("設定を保存しました".into());
                    self.edit_config = None;
                }
                Err(e) => self.message = Some(format!("設定の保存に失敗しました: {e}")),
            }
        } else if cancel || !open {
            self.edit_config = None;
        }
    }
}

impl eframe::App for ViewerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker(&ctx);

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            self.toolbar(ui);
            ui.add_space(2.0);
        });

        if let Some(msg) = self.message.clone() {
            egui::Panel::bottom("message").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(msg);
                    if ui.small_button("✖").clicked() {
                        self.message = None;
                    }
                });
            });
        }

        egui::CentralPanel::default_margins().show(ui, |ui| {
            let avail = ui.available_size();
            match (&self.texture, &self.status) {
                (Some(tex), Status::Streaming | Status::Connecting) => {
                    let size = tex.resolution_vec2();
                    let scale = (avail.x / size.x).min(avail.y / size.y);
                    ui.centered_and_justified(|ui| {
                        ui.add(egui::Image::new((tex.id(), size * scale)));
                    });
                }
                _ => {
                    ui.centered_and_justified(|ui| {
                        let text = match &self.status {
                            Status::Connecting => "接続中…",
                            _ => "切断中 — 「▶ 接続」を押すとカメラ映像を表示します",
                        };
                        ui.weak(text);
                    });
                }
            }
        });

        self.settings_window(&ctx);
    }

    fn on_exit(&mut self) {
        self.disconnect();
    }
}
