//! Laço por frame: atualização de estado, tempo e eventos.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    fn check_sleep_timer(&mut self) {
        if let Some(deadline) = self.sleep_deadline {
            if std::time::Instant::now() >= deadline {
                self.sleep_deadline = None;
                if self.playback.playing {
                    self.toggle_play();
                }
                self.status = tr("Timer de sono: reprodução pausada").into();
            }
        }
    }

    /// Versão de `tick` para quando a janela está oculta (outra área de trabalho,
    /// dashboard por cima, minimizada). O eframe não roda `ui` nesses casos, mas
    /// continua chamando `logic`; aqui mantemos a reprodução andando, o fim de
    /// faixa sendo detectado e o MPRIS (botões da barra/Hyprland) respondendo.
    pub(super) fn tick_hidden(&mut self, ctx: &egui::Context) {
        crate::logger::heartbeat();
        let _tick_slow = crate::logger::slow("logic.tick_hidden", 120);
        let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
        {
            let _slow = crate::logger::slow("tick_hidden.poll_yt", 60);
            self.poll_yt(ctx);
        }
        self.poll_background_tasks();
        {
            let _slow = crate::logger::slow("tick_hidden.poll_library", 60);
            self.poll_library();
        }
        self.poll_tray(ctx);

        if self.playback.playing && !self.tracks.is_empty() {
            self.ensure_audio();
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
        self.check_sleep_timer();

        // Janela oculta: mantém o heartbeat vivo para o watchdog não acionar,
        // mas não há motivo para repintar a tela. 250 ms é suficiente.
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        crate::logger::heartbeat();
        let _tick_slow = crate::logger::slow("logic.tick", 80);
        let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
        self.spec_time += dt;
        {
            let _slow = crate::logger::slow("tick.poll_yt", 40);
            self.poll_yt(ctx);
        }
        self.poll_background_tasks();
        {
            let _slow = crate::logger::slow("tick.poll_library", 40);
            self.poll_library();
        }
        self.request_missing_durations();
        self.poll_tray(ctx);
        self.poll_startup(ctx);
        {
            let _slow = crate::logger::slow("tick.sync_dock", 40);
            self.sync_dock();
        }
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
            self.ensure_audio();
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
        self.check_sleep_timer();
        self.sync_discord();

        // Visualizador: com a janela de ajustes aberta vale o rascunho, para a
        // pré-visualização acompanhar o que está sendo escolhido.
        let (viz_on, viz_style, viz_fps) = self.visualizer_config();
        // Janela minimizada ou coberta: nada de FFT nem animação.
        let (visible, focused) = ctx.input(|i| {
            let v = i.viewport();
            (v.visible() != Some(false), v.focused != Some(false))
        });
        if viz_on && visible {
            let playing = self.playback.playing;
            // Suavização independente da taxa de quadros (calibrada para 60 fps),
            // senão limitar o FPS deixaria as barras mais "lentas".
            let smooth = |per_frame: f64| (1.0 - (1.0 - per_frame).powf(dt * 60.0)) as f32;
            match viz_style {
                crate::model::VisualizerStyle::Bars => {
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
                crate::model::VisualizerStyle::Wave => {
                    let live = if playing {
                        self.audio
                            .as_ref()
                            .map(|a| a.waveform(self.wave.len()))
                            .unwrap_or_else(|| vec![0.0; self.wave.len()])
                    } else {
                        vec![0.0; self.wave.len()]
                    };
                    // Alisa o contorno (2 passadas de [1 2 1]/4) para a linha ficar
                    // com ondulações arredondadas, sem dentes.
                    let mut live = live;
                    if live.len() >= 3 {
                        for _ in 0..2 {
                            let src = live.clone();
                            for i in 1..src.len() - 1 {
                                live[i] = (src[i - 1] + 2.0 * src[i] + src[i + 1]) * 0.25;
                            }
                        }
                    }
                    let k = smooth(if playing { 0.55 } else { 0.16 });
                    for (index, point) in self.wave.iter_mut().enumerate() {
                        let target = live.get(index).copied().unwrap_or(0.0);
                        *point += (target - *point) * k;
                    }
                }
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

        {
            let _slow = crate::logger::slow("tick.sync_mpris", 40);
            self.sync_mpris();
        }

        let busy = self.yt_loading || self.stream_pending.is_some();
        let wallpaper_animating = self.wallpaper.as_ref().map_or(false, |w| w.frames.len() > 1);
        let needs_frequent_repaint = self.playback.playing || busy || wallpaper_animating || viz_on;

        if !visible {
            // Janela oculta: mantém reprodução e MPRIS vivos, mas sem pressa.
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if needs_frequent_repaint {
            // Se o wallpaper está animando, respeita o tempo do próximo frame
            // em vez de um FPS fixo, evitando "show de slide".
            if wallpaper_animating {
                if let Some(wallpaper) = &self.wallpaper {
                    let elapsed = (ctx.input(|i| i.time) - self.wallpaper_started) as f32;
                    let (_, remaining) = wallpaper.frame_at(elapsed);
                    ctx.request_repaint_after(Duration::from_secs_f32(remaining.max(0.016)));
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
            } else {
                // FPS limitado (0 = automático, até 60). Sem foco cai para 20,
                // e sem visualizador o progresso da faixa fica liso com 20.
                let mut fps = if !viz_on {
                    20
                } else if viz_fps == 0 {
                    60
                } else {
                    viz_fps
                };
                if !focused {
                    fps = fps.min(20);
                }
                ctx.request_repaint_after(Duration::from_secs_f64(1.0 / fps as f64));
            }
        } else {
            // Nada tocando, sem wallpaper animado, sem visualizador, sem rede:
            // repinte só quando o usuário interagir. 500ms é suficiente para não
            // parecer travado e não acionar o watchdog, mas ainda reduz a
            // quantidade de despertares da UI em 4x comparado aos 33-60ms de
            // reprodução ativa.
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }
}
