//! Vida da janela: abertura, bandeja e o que é carregado em segundo plano.

use super::*;
use crate::model::{CloseAction, SplashMode};
use crate::tray::TrayCommand;

fn home_path() -> PathBuf {
    crate::storage::config_dir().join("home_cache.json")
}

/// "Início" da sessão anterior: aparece na hora, sem esperar a rede.
pub(super) fn load_home() -> Vec<Track> {
    crate::storage::read_json(&home_path()).unwrap_or_default()
}

pub(super) fn save_home(tracks: &[Track]) {
    crate::storage::write_json_async(&home_path(), &tracks);
}

pub(super) fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let mut image = image::load_from_memory(include_bytes!("../../assets/velqor-mark.png"))
        .expect("ícone embutido inválido")
        .to_rgba8();
    // Branca (só o alfa importa) para ser tingida com a cor de destaque.
    for px in image.pixels_mut() {
        px.0[0] = 255;
        px.0[1] = 255;
        px.0[2] = 255;
    }
    let size = [image.width() as usize, image.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture("velqor-mark", pixels, egui::TextureOptions::LINEAR)
}

impl VelqorApp {
    /// Prepara um contexto gráfico novo (primeira abertura ou volta da bandeja).
    pub fn attach(&mut self, ctx: &egui::Context) {
        crate::logger::heartbeat();
        crate::log_info!("janela anexada (primeira abertura ou volta da bandeja)");
        ui::set_style(&self.settings);
        ui::install_fonts(ctx, &self.settings.font_family);
        self.applied_font = self.settings.font_family.clone();
        self.applied_scale = 1.0;
        self.logo_mark = load_logo(ctx);
        self.side.release();
        self.covers.clear();
        self.cover_accents.clear();
        self.cover_order.clear();
        self.cover_pending.clear();
        self.cover_backlog.clear();
        self.ui_frames = 0;
        self.logic_saw_ui = 0;
        self.wallpaper_started = 0.0;
        self.suggest_changed_at = 0.0;
        self.headless = false;
        self.to_tray = false;
        if self.settings.splash_mode == SplashMode::Off {
            self.splash = None;
        }
        // Papel de parede (um GIF pode levar segundos) carrega sem travar a tela.
        if let Some(path) = self.settings.wallpaper.clone() {
            let (tx, rx) = channel();
            self.wallpaper_rx = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let started = std::time::Instant::now();
                let wallpaper = Wallpaper::load(&ctx, &path);
                crate::log_info!(
                    "papel de parede restaurado em {} ms (ok: {})",
                    started.elapsed().as_millis(),
                    wallpaper.is_some()
                );
                let _ = tx.send((wallpaper, None));
                ctx.request_repaint();
            });
        }
    }

    /// A janela fechou. `true` se o app deve continuar na bandeja.
    pub fn detach(&mut self) -> bool {
        if !self.to_tray || self.quitting {
            return false;
        }
        crate::log_info!("janela escondida na bandeja (headless)");
        self.headless = true;
        self.settings_open = false;
        self.connect_open = false;
        self.immersive = false;
        self.ctx_menu = None;
        self.splash = None;
        // Libera o que só serve para desenhar.
        self.wallpaper = None;
        self.wallpaper_rx = None;
        self.side.release();
        self.covers.clear();
        self.cover_accents.clear();
        self.cover_order.clear();
        self.cover_backlog.clear();
        self.system_fonts = None;
        crate::trim_memory();
        true
    }

    /// Laço sem janela. `true` para reabrir, `false` para encerrar.
    pub fn run_in_tray(&mut self) -> bool {
        crate::log_info!("modo bandeja iniciado");
        // Contexto vazio: nunca desenha, só satisfaz a assinatura do laço.
        let ctx = egui::Context::default();
        let mut last = std::time::Instant::now();
        loop {
            crate::logger::heartbeat();
            let wait = if self.playback.playing { 250 } else { 500 };
            let command = self
                .tray
                .rx
                .recv_timeout(Duration::from_millis(wait))
                .ok();
            match command {
                Some(TrayCommand::Show) => {
                    crate::log_info!("pedido para reabrir a janela vindo da bandeja");
                    return true;
                }
                Some(TrayCommand::Quit) => {
                    crate::log_info!("pedido para encerrar vindo da bandeja");
                    break;
                }
                Some(other) => self.apply_tray(other),
                None => {}
            }
            let now = std::time::Instant::now();
            let dt = now.duration_since(last).as_secs_f64();
            last = now;
            // Faixas de demonstração não têm áudio: avançam pelo relógio.
            if self.playback.playing && !self.is_real() {
                self.playback.position += dt;
            }
            self.spec_time += dt;
            self.tick_hidden(&ctx);
        }
        self.flush_listening();
        save_settings(&self.settings);
        crate::storage::flush_writes();
        crate::log_info!("modo bandeja encerrado");
        false
    }

    fn apply_tray(&mut self, command: TrayCommand) {
        match command {
            TrayCommand::PlayPause => self.toggle_play(),
            TrayCommand::Next => self.step_track(1),
            TrayCommand::Previous => self.step_track(-1),
            TrayCommand::Show | TrayCommand::Quit => {}
        }
    }

    /// Comandos da bandeja com a janela aberta.
    pub(super) fn poll_tray(&mut self, ctx: &egui::Context) {
        if self.headless {
            return;
        }
        while let Ok(command) = self.tray.rx.try_recv() {
            match command {
                TrayCommand::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                other => self.apply_tray(other),
            }
        }
    }

    pub(super) fn handle_close(&mut self, ctx: &egui::Context) {
        if self.quitting || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        match self.settings.close_action {
            CloseAction::Tray if self.tray.available() => self.to_tray = true,
            CloseAction::Tray | CloseAction::Minimize => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            CloseAction::Quit => {}
        }
    }

    pub(super) fn watch_library(&mut self) {
        let dirs = self.settings.scan_dirs.clone();
        let (tx, rx) = channel();
        self.watcher_rx = Some(rx);
        std::thread::spawn(move || {
            let watcher = LibraryWatcher::new(&dirs);
            if watcher.is_none() {
                crate::log_warn!("não consegui observar as pastas da biblioteca (notify)");
            }
            let _ = tx.send(watcher);
        });
    }

    /// Resultados de trabalhos que saíram da thread da interface (cópia de
    /// faixa, importação de cookies).
    pub(super) fn poll_background_tasks(&mut self) {
        if let Some(recv) = self.copy_rx.as_ref().map(|rx| rx.try_recv()) {
            match recv {
                Ok(result) => {
                    self.copy_rx = None;
                    let reload = std::mem::take(&mut self.copy_reload);
                    match result {
                        Ok(msg) => {
                            self.set_status(msg);
                            if reload {
                                self.reload_library();
                            }
                        }
                        Err(err) => self.set_status(err),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.copy_rx = None,
            }
        }
        if let Some(recv) = self.browser_cookie_rx.as_ref().map(|rx| rx.try_recv()) {
            match recv {
                Ok(result) => {
                    self.browser_cookie_rx = None;
                    match result {
                        Ok(cookies) => {
                            self.cookie_input = cookies;
                            self.cookie_auto_msg =
                                Some(tr("Sessão encontrada. Clique em Conectar.").into());
                            self.yt_error = None;
                        }
                        Err(err) => {
                            self.cookie_auto_msg = None;
                            self.yt_error = Some(err);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.browser_cookie_rx = None,
            }
        }
    }

    /// Recebe o que foi carregado em segundo plano.
    pub(super) fn poll_startup(&mut self, ctx: &egui::Context) {
        if let Some(Ok(watcher)) = self.watcher_rx.as_ref().map(|rx| rx.try_recv()) {
            self.library_watcher = watcher;
            self.watcher_rx = None;
        }
        if let Some(Ok((wallpaper, requested))) = self.wallpaper_rx.as_ref().map(|rx| rx.try_recv()) {
            self.wallpaper_rx = None;
            crate::trim_memory();
            if let Some(path) = requested {
                match wallpaper {
                    Some(wallpaper) => {
                        self.wallpaper = Some(wallpaper);
                        self.wallpaper_started = ctx.input(|i| i.time);
                        self.wallpaper_input = path.to_string_lossy().into_owned();
                        self.settings.wallpaper = Some(path.clone());
                        self.draft.wallpaper = Some(path);
                        save_settings(&self.settings);
                        self.set_status(tr("Papel de parede aplicado"));
                    }
                    None => self.set_status(tr("Não consegui abrir essa imagem")),
                }
            } else if wallpaper.is_some() {
                self.wallpaper = wallpaper;
                self.wallpaper_started = ctx.input(|i| i.time);
            }
            crate::log_info!("papel de parede aplicado; RSS {:.0} MB", crate::rss_mb());
        }
        // Só depois da primeira tela desenhada e da abertura.
        if self.ui_frames > 2 && self.splash.is_none() {
            self.ensure_audio();
        }
    }

    /// Fonte, escala, cantos e cor do texto seguem os ajustes.
    pub(super) fn apply_look(&mut self, ctx: &egui::Context) {
        ui::set_style(self.look());
        if self.look().font_family != self.applied_font {
            self.applied_font = self.look().font_family.clone();
            ui::install_fonts(ctx, &self.applied_font);
            ctx.request_repaint();
        }
        // A escala só muda ao salvar: mudar arrastando o controle o moveria.
        let scale = self.settings.ui_scale.clamp(0.8, 1.3);
        if (scale - self.applied_scale).abs() > 0.001 {
            self.applied_scale = scale;
            ctx.set_zoom_factor(scale);
        }
    }
}
