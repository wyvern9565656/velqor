//! Laço por frame: atualização de estado, tempo e eventos.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    /// Versão de `tick` para quando a janela está oculta (outra área de trabalho,
    /// dashboard por cima, minimizada). O eframe não roda `ui` nesses casos, mas
    /// continua chamando `logic`; aqui mantemos a reprodução andando, o fim de
    /// faixa sendo detectado e o MPRIS (botões da barra/Hyprland) respondendo.
    pub(super) fn tick_hidden(&mut self, ctx: &egui::Context) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
        self.poll_yt(ctx);
        self.poll_library();

        if self.playback.playing && !self.tracks.is_empty() {
            if self.is_real() && self.audio.is_some() {
                self.ensure_loaded();
                if let Some(a) = &self.audio {
                    self.playback.position = a.position();
                }
            } else if !self.is_buffering() {
                self.playback.position += dt;
            }
            if self.reached_end() {
                self.on_track_end();
            }
        }
        self.track_listening(dt);
        self.remember_last_track();
        self.sync_discord();
        self.sync_mpris();

        ctx.request_repaint_after(Duration::from_millis(250));
    }

    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
        self.spec_time += dt;
        self.poll_yt(ctx);
        self.poll_library();
        self.sync_dock();
        // Pastas da biblioteca mudaram: relê a lista sozinho.
        if self
            .library_watcher
            .as_mut()
            .map(|w| w.poll())
            .unwrap_or(false)
        {
            self.reload_library();
            self.set_status(tr("Biblioteca atualizada"));
        }

        if self.playback.playing && !self.tracks.is_empty() {
            if self.is_real() && self.audio.is_some() {
                self.ensure_loaded();
                if let Some(a) = &self.audio {
                    self.playback.position = a.position();
                }
            } else if !self.is_buffering() {
                self.playback.position += dt;
            }
            if self.reached_end() {
                self.on_track_end();
            }
        }
        self.track_listening(dt);
        self.remember_last_track();
        // Timer de sono: para a reprodução quando o prazo vence.
        if let Some(deadline) = self.sleep_deadline {
            if std::time::Instant::now() >= deadline {
                self.sleep_deadline = None;
                if self.playback.playing {
                    self.toggle_play();
                }
                self.status = tr("Timer de sono: reprodução pausada").into();
            }
        }
        self.sync_discord();

        let live = if self.playback.playing {
            self.audio
                .as_mut()
                .map(|a| a.spectrum(self.spectrum.len()))
                .unwrap_or_else(|| vec![0.0; self.spectrum.len()])
        } else {
            vec![0.0; self.spectrum.len()]
        };
        for (index, band) in self.spectrum.iter_mut().enumerate() {
            let target = live.get(index).copied().unwrap_or(0.0);
            *band += (target - *band) * if self.playback.playing { 0.45 } else { 0.16 };
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.settings_open {
                self.close_settings(false);
            } else if self.connect_open {
                self.connect_open = false;
            }
        }

        if !self.settings_open && !self.connect_open && ctx.input(|i| i.key_pressed(egui::Key::F3))
        {
            self.open_settings();
        }
        let typing = ctx.egui_wants_keyboard_input();
        if !self.settings_open && !typing {
            if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                self.toggle_play();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.step_track(1);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.step_track(-1);
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
                self.search_focus = true;
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            let mut dirs: Vec<PathBuf> = Vec::new();
            let mut wallpaper: Option<PathBuf> = None;
            for path in dropped {
                if path.is_dir() {
                    dirs.push(path);
                } else if is_wallpaper_file(&path) {
                    wallpaper = Some(path);
                }
            }
            if let Some(path) = wallpaper {
                let raw = path.to_string_lossy().into_owned();
                self.apply_wallpaper(ctx, &raw);
            }
            if !dirs.is_empty() {
                let target = if self.settings_open {
                    &mut self.draft.scan_dirs
                } else {
                    &mut self.settings.scan_dirs
                };
                dirs.retain(|d| !target.contains(d));
                target.extend(dirs);
                if self.settings_open {
                    self.refresh_counts();
                } else {
                    save_settings(&self.settings);
                    self.reload_library();
                }
                self.set_status(tr("Pasta adicionada"));
            }
        }

        if let Some(wallpaper) = &self.wallpaper {
            if wallpaper.frames.len() > 1 {
                let elapsed = (ctx.input(|i| i.time) - self.wallpaper_started) as f32;
                let (_, remaining) = wallpaper.frame_at(elapsed);
                ctx.request_repaint_after(Duration::from_secs_f32(remaining.max(0.016)));
            }
        }

        self.sync_mpris();

        if self.playback.playing || self.yt_loading || self.stream_pending.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}
