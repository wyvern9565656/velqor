//! Splash, "shell" colorido dos painéis e papel de parede.

use crate::i18n::tr;
use super::*;
use crate::model::PanelStyle;

impl VelqorApp {

    /// Avança a animação de abertura. Devolve `Some(alpha)` enquanto ela estiver
    /// em cena (1.0 = totalmente visível) e `None` quando terminou.
    pub(super) fn step_splash(&mut self, ctx: &egui::Context) -> Option<f32> {
        let (total, fade_done, alpha) = {
            let Some(splash) = self.splash.as_mut() else {
                return None;
            };
            let now = ctx.input(|i| i.time);
            let short = self.settings.splash_mode == crate::model::SplashMode::Short;
            let start = crate::splash::START_FRAME.min(splash.frame_count().saturating_sub(1));
            let frames = splash.frame_count().saturating_sub(start).max(1);
            // Curta: os mesmos quadros em menos de um segundo (pulando alguns).
            let fps = if short {
                frames as f32 / 0.8
            } else {
                crate::splash::FPS * crate::splash::SPEED
            };
            let total = frames as f32 / fps;
            let started = *splash.started.get_or_insert(now);
            let skip = ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { pressed: true, .. }
                            | egui::Event::PointerButton { pressed: true, .. }
                    )
                })
            });
            if skip {
                splash.started = Some(now - total as f64);
            }
            let elapsed = (now - splash.started.unwrap_or(started)) as f32;
            let idx = start + (elapsed * fps) as usize;
            let idx = idx.min(splash.frame_count().saturating_sub(1));
            if idx != splash.index || splash.texture.is_none() {
                if let Some(image) = crate::splash::decode(idx) {
                    match &mut splash.texture {
                        Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                        None => {
                            splash.texture = Some(ctx.load_texture(
                                "velqor-splash",
                                image,
                                egui::TextureOptions::LINEAR,
                            ))
                        }
                    }
                    splash.index = idx;
                }
            }
            let fade_secs = if short { 0.2 } else { crate::splash::FADE };
            let fade = ((elapsed - total) / fade_secs).clamp(0.0, 1.0);
            let alpha = 1.0 - fade;
            (total, fade >= 1.0, alpha)
        };
        if fade_done {
            self.splash = None;
            return None;
        }
        ctx.request_repaint();
        let _ = total;
        Some(alpha)
    }

    /// Pinta o quadro da animação de abertura com alpha (1 = visível).
    pub(super) fn paint_splash(&self, p: &egui::Painter, screen: Rect, theme: &Theme, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let Some(splash) = &self.splash else {
            return;
        };
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        p.rect_filled(screen, crate::ui::cr(0), ui::alpha(theme.bg, a));
        let green = Color32::from_rgb(0x85, 0xFF, 0x85);
        let side = (screen.width().min(screen.height()) * 0.44).clamp(170.0, 320.0);
        let center = screen.center();
        p.circle_filled(center, side * 0.95, ui::alpha(green, (14.0 * alpha) as u8));
        p.circle_filled(center, side * 0.68, ui::alpha(green, (20.0 * alpha) as u8));
        if let Some(tex) = &splash.texture {
            p.image(
                tex.id(),
                Rect::from_center_size(center, Vec2::splat(side)),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_white_alpha(a),
            );
        }
    }

    /// Monta a paleta dos painéis: a capa entra pelo matiz, mas com peso
    /// proporcional à saturação dela (capa cinza não apaga o destaque) e o
    /// resultado é preso numa faixa de saturação/brilho para não ficar
    /// lamacento.
    pub(super) fn build_shell(&self, theme: &Theme) -> Shell {
        // Cores dinâmicas desligadas: painéis e cards ficam só com o destaque.
        let cover = if self.settings.dynamic_colors {
            self.current_cover().map(|(_, c)| c).unwrap_or(theme.accent)
        } else {
            theme.accent
        };
        let (_, sat, _) = ui::rgb_to_hsv(cover);
        let weight = 0.25 + 0.45 * sat.clamp(0.0, 1.0);
        let base = mix(theme.accent, cover, weight);
        Shell {
            cover,
            colorful: mix(cover, theme.accent, 0.50),
            tint: ui::tuned(base, (0.32, 0.56), (0.34, 0.50)),
        }
    }

    /// Fundo dos painéis do app (sidebar, conteúdo, fila e player): todos usam
    /// a mesma tinta, em degradê vertical para dar profundidade à superfície.
    /// No modo vidro a tinta fica sobre um véu escuro (o papel de parede
    /// aparece, mas o texto continua legível) e o véu acompanha a opacidade.
    pub(super) fn paint_shell(&self, p: &egui::Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
        let shell = self.shell;
        let r = radius.nw.max(radius.ne).max(radius.sw).max(radius.se);
        let mut edge = shell.tint;
        let (stroke_alpha, highlight) = if self.look().glass {
            // A opacidade controla o véu de verdade, e a cor escolhida tinge o
            // vidro (antes o véu escuro era quase opaco e tudo ficava preto).
            let k = self.look().glass_opacity.clamp(0.0, 1.0);
            let chosen = self.look().glass_color.map(ui::rgb);
            let tint = chosen.unwrap_or(shell.tint);
            edge = tint;
            let veil = match chosen {
                Some(c) => mix(theme.bg, c, 0.45),
                None => mix(theme.bg, shell.tint, 0.22),
            };
            p.rect_filled(rect, radius, alpha(veil, (45.0 + k * 175.0) as u8));
            ui::gradient_round(
                p,
                rect,
                r,
                alpha(tint, (52.0 + k * 60.0) as u8),
                alpha(tint, (14.0 + k * 34.0) as u8),
            );
            (70, 34)
        } else {
            match self.look().panel_style {
                PanelStyle::Gradient => {
                    ui::gradient_round(
                        p,
                        rect,
                        r,
                        mix(theme.panel, shell.tint, 0.34),
                        mix(theme.bg, shell.tint, 0.12),
                    );
                    (46, 16)
                }
                PanelStyle::Solid => {
                    p.rect_filled(rect, radius, mix(theme.panel, shell.tint, 0.14));
                    (0, 0)
                }
                PanelStyle::Outline => {
                    p.rect_filled(rect, radius, alpha(theme.bg, 120));
                    (130, 0)
                }
                PanelStyle::Amoled => {
                    p.rect_filled(rect, radius, Color32::BLACK);
                    (38, 0)
                }
            }
        };
        let shell = Shell { tint: edge, ..shell };
        p.hline(
            rect.x_range().shrink(r as f32),
            rect.top() + 1.0,
            Stroke::new(1.0, alpha(shell.tint, highlight)),
        );
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, alpha(shell.tint, stroke_alpha)),
            StrokeKind::Inside,
        );
    }

    pub(super) fn apply_wallpaper(&mut self, ctx: &egui::Context, raw: &str) {
        let raw = raw.trim();
        if raw.is_empty() {
            self.clear_wallpaper();
            return;
        }
        let mut path = PathBuf::from(raw);
        if let Some(rest) = raw.strip_prefix("~/") {
            if let Some(home) = dirs::home_dir() {
                path = home.join(rest);
            }
        }
        if !path.is_file() {
            self.set_status(tr("Arquivo de papel de parede não encontrado"));
            return;
        }
        match Wallpaper::load(ctx, &path) {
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
    }

    pub(super) fn clear_wallpaper(&mut self) {
        self.wallpaper = None;
        self.wallpaper_input.clear();
        self.settings.wallpaper = None;
        self.draft.wallpaper = None;
        save_settings(&self.settings);
        self.set_status(tr("Papel de parede removido"));
    }
}
