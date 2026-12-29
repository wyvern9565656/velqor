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
        self.track_listening();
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
        self.request_missing_durations();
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
        self.track_listening();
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

        // Visualizador. O app usa só o que está SALVO; o rascunho da janela de ajustes
        // só alimenta a pré-visualização (`wave_preview`), nada muda no player antes
        // de "Salvar".
        let (viz_on, viz_style, viz_fps) = self.visualizer_config();
        let wave_smooth = self.settings.visualizer_smooth;
        let preview = if self.settings_open && self.draft.visualizer_enabled {
            Some((self.draft.visualizer_style, self.draft.visualizer_smooth))
        } else {
            None
        };
        use crate::model::VisualizerStyle as Viz;
        let need_bars = (viz_on && viz_style == Viz::Bars)
            || matches!(preview, Some((Viz::Bars, _)));
        let need_wave = (viz_on && viz_style == Viz::Wave)
            || matches!(preview, Some((Viz::Wave, _)));
        let playing = self.playback.playing;
        // Suavização independente da taxa de quadros (calibrada para 60 fps),
        // senão limitar o FPS deixaria as barras mais "lentas".
        let smooth = |per_frame: f64| (1.0 - (1.0 - per_frame).powf(dt * 60.0)) as f32;
        if need_bars {
            let live = if playing {
                self.audio
                    .as_mut()
                    .map(|a| a.spectrum(self.spectrum.len()))
                    .unwrap_or_else(|| vec![0.0; self.spectrum.len()])
            } else {
                vec![0.0; self.spectrum.len()]
            };
            let k = smooth(if playing { 0.45 } else { 0.16 });
            for (index, band) in self.spectrum.iter_mut().enumerate() {
                let target = live.get(index).copied().unwrap_or(0.0);
                *band += (target - *band) * k;
            }
        }
        if need_wave {
            let raw = if playing {
                self.audio
                    .as_ref()
                    .map(|a| a.waveform(self.wave.len()))
                    .unwrap_or_else(|| vec![0.0; self.wave.len()])
            } else {
                vec![0.0; self.wave.len()]
            };
            if viz_on && viz_style == Viz::Wave {
                advance_wave(&mut self.wave, &raw, wave_smooth, playing, smooth);
            }
            if let Some((Viz::Wave, preview_smooth)) = preview {
                advance_wave(&mut self.wave_preview, &raw, preview_smooth, playing, smooth);
            }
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
            // FPS limitado: redesenha só no intervalo escolhido (0 = automático,
            // na taxa do monitor). Sem visualizador não há por que redesenhar a
            // 60+ quadros: o progresso da faixa fica liso em 30.
            let fps = if viz_on { viz_fps } else { 30 };
            if self.playback.playing && fps > 0 {
                ctx.request_repaint_after(Duration::from_secs_f64(1.0 / fps as f64));
            } else {
                ctx.request_repaint();
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

/// Avança uma forma de onda em direção a `raw`. Com `smooth` alisa o contorno
/// (2 passadas de [1 2 1]/4) e também no tempo; sem ele a onda vai crua.
fn advance_wave(
    buf: &mut [f32],
    raw: &[f32],
    smooth_on: bool,
    playing: bool,
    smooth: impl Fn(f64) -> f32,
) {
    let mut live = raw.to_vec();
    if smooth_on && live.len() >= 3 {
        for _ in 0..2 {
            let src = live.clone();
            for i in 1..src.len() - 1 {
                live[i] = (src[i - 1] + 2.0 * src[i] + src[i + 1]) * 0.25;
            }
        }
    }
    let k = if !smooth_on && playing {
        1.0
    } else {
        smooth(if playing { 0.55 } else { 0.16 })
    };
    for (index, point) in buf.iter_mut().enumerate() {
        let target = live.get(index).copied().unwrap_or(0.0);
        *point += (target - *point) * k;
    }
}
