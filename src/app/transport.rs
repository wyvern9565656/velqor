//! Barra de reprodução (controles, progresso, volume).

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn draw_transport(&mut self, ui: &mut Ui, screen: Rect, rect: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let card = rect;
        let cover = self.current_cover();
        let cover_color = self.shell.cover;
        let colorful = self.shell.colorful;
        let buffering = self.is_buffering();
        self.paint_shell(p, card, crate::ui::cr(18), theme);
        let art = Rect::from_min_size(
            Pos2::new(rect.left() + 16.0, rect.top() + 16.0),
            Vec2::splat(84.0),
        );
        let info_x = art.right() + 14.0;
        // Largura fixa (só depende da janela): antes ela seguia o tamanho do
        // título, então a cada faixa nova o grupo mudava de largura e os
        // botões de controle andavam de lugar.
        let info_w = ((rect.width() * 0.24).clamp(176.0, 300.0))
            .min(((rect.center().x - 150.0) - info_x - 12.0).max(150.0));
        let group = Rect::from_min_max(
            Pos2::new(art.left() - 9.0, art.top() - 8.0),
            Pos2::new(info_x + info_w + 10.0, art.bottom() + 9.0),
        );
        // Audio-reactive bars across the player card (the visualizer).
        let (viz_on, viz_style, _) = self.visualizer_config();
        let bars = if viz_on && viz_style == crate::model::VisualizerStyle::Bars { 96usize } else { 0 };
        let slot = card.width() / bars.max(1) as f32;
        let bar_w = (slot * 0.46).clamp(1.5, 5.0);
        let max_h = (card.height() - 22.0).max(18.0);
        if viz_on && viz_style == crate::model::VisualizerStyle::Wave {
            let zone = Rect::from_min_max(
                Pos2::new(card.left() + 4.0, card.bottom() - 6.0 - max_h),
                Pos2::new(card.right() - 4.0, card.bottom() - 6.0),
            );
            super::viz::draw_wave_in(p, zone, &self.wave, colorful, Some(group));
        }
        for i in 0..bars {
            let energy = self.spectrum[i % self.spectrum.len()].clamp(0.0, 1.0);
            let h = (2.0 + energy * max_h).min(max_h);
            let x = card.left() + i as f32 * slot + (slot - bar_w) * 0.5;
            // As barras passam por baixo do cartão da música e aparecem
            // atravessando o fundo translúcido dele. Ali ficam mais discretas
            // para não brigar com o texto.
            let behind_group = x + bar_w > group.left() - 4.0 && x < group.right() + 4.0;
            let a = ((46.0 + energy * 110.0) * if behind_group { 0.5 } else { 1.0 }) as u8;
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x, card.bottom() - 6.0 - h),
                    Pos2::new(x + bar_w, card.bottom() - 6.0),
                ),
                crate::ui::cr(2),
                alpha(colorful, a),
            );
        }
        // Capa e texto dividem a mesma superfície: lidos como uma coisa só.
        // Fundo praticamente opaco e uma sombra suave para o cartão ficar na
        // frente do visualizador e não "afundado" atrás dele.
        // Com o vidro ligado o cartão segue a opacidade configurada e a sombra
        // acompanha, para não sobrar uma mancha escura atrás do grupo.
        let group_alpha: u8 = if self.settings.glass {
            (self.settings.glass_opacity.clamp(0.0, 1.0) * 140.0) as u8
        } else {
            // Sem vidro o cartão fica quase sólido, mas ainda deixa o
            // visualizador transparecer atrás dele.
            200
        };
        p.rect_filled(
            group.translate(Vec2::new(0.0, 3.0)).expand(1.0),
            crate::ui::cr(14),
            Color32::from_black_alpha(group_alpha / 5),
        );
        p.rect(
            group,
            crate::ui::cr(13),
            alpha(mix(theme.panel, cover_color, 0.10), group_alpha),
            Stroke::new(1.0, alpha(cover_color, 60)),
            StrokeKind::Inside,
        );
        p.rect_filled(
            art,
            crate::ui::cr(11),
            mix(theme.panel_hi, cover_color, 0.12),
        );
        if let Some((texture, _)) = &cover {
            p.image(
                texture.id(),
                art,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect_stroke(
                art,
                crate::ui::cr(11),
                Stroke::new(1.0, alpha(cover_color, 100)),
                StrokeKind::Inside,
            );
        } else {
            p.circle_filled(art.center(), 30.0, alpha(theme.accent, 10));
            icon(p, art.center(), 26.0, Icon::Music, theme.accent, 1.5);
        }

        let mut say_like = false;
        let mut open_artist_track: Option<Track> = None;
        let mut open_album_track: Option<Track> = None;
        let mut open_menu: Option<(Track, Pos2)> = None;
        if let Some(t) = self.current() {
            text(
                p,
                Pos2::new(info_x, art.top() + 1.0),
                if buffering { tr("CARREGANDO…") } else { tr("TOCANDO AGORA") },
                8.3,
                Weight::SemiBold,
                theme.accent,
            );
            // Reserva o espaço do coração e do "⋯" ao lado do título.
            let title_s = fit(p, &t.title, info_w - 60.0, 16.0, Weight::SemiBold);
            let title_w = p
                .layout_no_wrap(title_s.clone(), font(16.0, Weight::SemiBold), theme.text)
                .size()
                .x;
            let liked = self.is_liked(&t.id);
            let heart = Rect::from_center_size(
                Pos2::new(info_x + title_w + 20.0, art.top() + 25.0),
                Vec2::splat(24.0),
            );
            if icon_button(
                ui,
                heart,
                if liked { Icon::HeartFilled } else { Icon::Heart },
                22.0,
                if liked { theme.accent } else { theme.text_dim },
                liked,
                theme,
            )
            .on_hover_text(if liked {
                tr("Remover das curtidas")
            } else {
                tr("Curtir")
            })
            .clicked()
            {
                say_like = true;
            }
            let more = Rect::from_center_size(
                Pos2::new(heart.right() + 14.0, art.top() + 25.0),
                Vec2::splat(24.0),
            );
            if icon_button(ui, more, Icon::More, 16.0, theme.text_dim, false, theme)
                .on_hover_text(tr("Mais opções"))
                .clicked()
            {
                open_menu = Some((
                    t.clone(),
                    Pos2::new(more.right() - 208.0, more.bottom() + 4.0),
                ));
            }
            let title_hit = ui
                .interact(
                    Rect::from_min_size(
                        Pos2::new(info_x, art.top() + 13.0),
                        Vec2::new(title_w.max(20.0), 22.0),
                    ),
                    ui.scope_id().with("transport-title"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            text(
                p,
                Pos2::new(info_x, art.top() + 15.0),
                title_s,
                16.0,
                Weight::SemiBold,
                if title_hit.hovered() { theme.accent } else { theme.text },
            );
            if title_hit.clicked() {
                open_album_track = Some(t.clone());
            }
            let artist_s = fit(p, &t.artist, info_w, 11.0, Weight::Regular);
            let artist_w = p
                .layout_no_wrap(artist_s.clone(), font(11.0, Weight::Regular), theme.text_dim)
                .size()
                .x;
            let artist_hit = ui
                .interact(
                    Rect::from_min_size(
                        Pos2::new(info_x, art.top() + 38.0),
                        Vec2::new(artist_w.max(20.0), 16.0),
                    ),
                    ui.scope_id().with("transport-artist"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            text(
                p,
                Pos2::new(info_x, art.top() + 40.0),
                artist_s,
                11.0,
                Weight::Regular,
                if artist_hit.hovered() { theme.accent } else { theme.text_dim },
            );
            if artist_hit.clicked() {
                open_artist_track = Some(t.clone());
            }
            let mut detail = String::new();
            if !t.format.is_empty() {
                detail.push_str(&t.format);
            }
            if t.source == TrackSource::YouTube {
                if !detail.is_empty() {
                    detail.push_str(" · ");
                }
                detail.push_str("YouTube Music");
            }
            if !detail.is_empty() {
                text(
                    p,
                    Pos2::new(info_x, art.top() + 58.0),
                    fit(p, &detail, info_w, 9.0, Weight::Regular),
                    9.0,
                    Weight::Regular,
                    theme.text_dim,
                );
            }
        }
        if say_like {
            self.toggle_like();
        }
        if let Some((t, pos)) = open_menu {
            let queue_index = self.tracks.iter().position(|x| x.id == t.id);
            self.open_track_menu(t, pos, queue_index);
        }
        if let Some(t) = open_artist_track {
            self.open_artist_of(&t);
        } else if let Some(t) = open_album_track {
            self.open_album_of(&t);
        }

        let vol_w = 124.0;
        let vol = Rect::from_min_size(
            Pos2::new(rect.right() - 22.0 - vol_w, rect.top() + 34.0),
            Vec2::new(vol_w, 20.0),
        );
        let vol_bar = Rect::from_min_size(
            Pos2::new(vol.left() + 24.0, vol.center().y - 1.5),
            Vec2::new(vol_w - 54.0, 3.0),
        );
        icon(
            p,
            Pos2::new(vol.left() + 8.0, vol.center().y),
            15.0,
            Icon::Volume,
            theme.text,
            1.5,
        );
        p.rect_filled(vol_bar, crate::ui::cr(2), alpha(theme.text, 58));
        let vw = vol_bar.width() * self.volume;
        p.rect_filled(
            Rect::from_min_size(vol_bar.min, Vec2::new(vw, 3.0)),
            crate::ui::cr(2),
            theme.accent,
        );
        p.circle_filled(
            Pos2::new(vol_bar.left() + vw, vol_bar.center().y),
            3.6,
            theme.text,
        );
        text_right(
            p,
            Pos2::new(vol.right(), vol.center().y - 6.0),
            format!("{:.0}", self.volume * 100.0),
            9.5,
            Weight::Regular,
            theme.text,
        );
        let vol_hit = ui.interact(
            vol_bar.expand2(Vec2::new(6.0, 10.0)),
            ui.scope_id().with("volume-slider"),
            Sense::click_and_drag(),
        );
        if vol_hit.clicked() || vol_hit.dragged() {
            if let Some(pos) = vol_hit.interact_pointer_pos() {
                let v = ((pos.x - vol_bar.left()) / vol_bar.width()).clamp(0.0, 1.0);
                self.set_volume(v);
            }
        }
        if vol_hit.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                self.set_volume(self.volume + scroll.signum() * 0.03);
                save_settings(&self.settings);
            }
        }
        if vol_hit.drag_stopped() || vol_hit.clicked() {
            save_settings(&self.settings);
        }

        // Abre a tela cheia de letras / karaokê.
        let lyr = Rect::from_min_size(
            Pos2::new(vol.left(), rect.top() + 8.0),
            Vec2::new(vol_w, 22.0),
        );
        let lyr_resp = ui
            .interact(lyr, ui.scope_id().with("immersive-open"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect(
            lyr,
            crate::ui::cr(11),
            alpha(theme.accent, if lyr_resp.hovered() { 56 } else { 26 }),
            Stroke::new(1.0, alpha(theme.accent, 96)),
            StrokeKind::Inside,
        );
        text_center(p, lyr.center(), tr("Modo letra"), 10.0, Weight::SemiBold, theme.accent);
        if lyr_resp.clicked() {
            self.immersive = true;
            self.imm_lyric_last = None;
        }

        // Centro fixo do cartão: os controles ficam ancorados no meio da
        // barra, sem depender do título nem da largura dos blocos laterais.
        let cx = rect.center().x;
        let cy = rect.top() + 40.0;

        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx - 108.0, cy), Vec2::splat(30.0)),
            Icon::Shuffle,
            16.0,
            theme.text,
            self.shuffle,
            theme,
        )
        .clicked()
        {
            self.shuffle = !self.shuffle;
            self.set_status(if self.shuffle {
                tr("Modo aleatório ativado")
            } else {
                tr("Modo aleatório desativado")
            });
        }
        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx - 54.0, cy), Vec2::splat(32.0)),
            Icon::Prev,
            18.0,
            theme.text,
            false,
            theme,
        )
        .clicked()
        {
            self.step_track(-1);
        }

        let play_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(46.0));
        let play_resp = ui
            .interact(play_rect, ui.scope_id().with("play-button"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let play_fill = if play_resp.hovered() {
            lighten(theme.accent, 0.12)
        } else {
            theme.accent
        };
        ui.painter()
            .circle_filled(play_rect.center(), 23.0, play_fill);
        if buffering {
            ui::spinner(
                ui.painter(),
                play_rect.center(),
                11.0,
                theme.on_accent,
                self.spec_time,
                2.4,
            );
        } else {
            icon(
                ui.painter(),
                play_rect.center() + Vec2::new(if self.playback.playing { 0.0 } else { 1.5 }, 0.0),
                19.0,
                if self.playback.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                theme.on_accent,
                2.0,
            );
        }
        if play_resp.clicked() {
            self.toggle_play();
        }

        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx + 54.0, cy), Vec2::splat(32.0)),
            Icon::Next,
            18.0,
            theme.text,
            false,
            theme,
        )
        .clicked()
        {
            self.step_track(1);
        }
        let repeat_selected = self.repeat != Repeat::Off;
        let repeat_rect = Rect::from_center_size(Pos2::new(cx + 108.0, cy), Vec2::splat(30.0));
        if icon_button(
            ui,
            repeat_rect,
            Icon::Repeat,
            16.0,
            theme.text,
            repeat_selected,
            theme,
        )
        .clicked()
        {
            self.repeat = match self.repeat {
                Repeat::Off => Repeat::All,
                Repeat::All => Repeat::One,
                Repeat::One => Repeat::Off,
            };
            self.set_status(match self.repeat {
                Repeat::Off => tr("Repetição desativada"),
                Repeat::All => tr("Repetir fila"),
                Repeat::One => tr("Repetir faixa"),
            });
        }
        if self.repeat == Repeat::One {
            let badge = repeat_rect.center() + Vec2::new(8.0, -7.0);
            p.circle_filled(badge, 5.0, theme.accent);
            text_center(p, badge, "1", 7.0, Weight::Bold, theme.on_accent);
        }

        let left_room = (cx - group.right() - 6.0).max(70.0);
        let right_room = (vol.left() - 6.0 - cx).max(70.0);
        let bar_w = (left_room.min(right_room) * 2.0).clamp(140.0, 420.0);
        let bar = Rect::from_min_size(
            Pos2::new(cx - bar_w * 0.5, rect.top() + 79.0),
            Vec2::new(bar_w, 3.0),
        );
        p.rect_filled(bar, crate::ui::cr(2), alpha(theme.text, 58));
        let progress = (self.playback.position / self.duration()).clamp(0.0, 1.0) as f32;
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, 3.0)),
            crate::ui::cr(2),
            theme.accent,
        );
        p.circle_filled(
            Pos2::new(bar.left() + bar.width() * progress, bar.center().y),
            4.2,
            theme.text,
        );
        text(
            p,
            Pos2::new(bar.left(), bar.bottom() + 6.0),
            if buffering {
                tr("Carregando…").to_string()
            } else {
                fmt_time(self.playback.position)
            },
            9.5,
            Weight::Regular,
            if buffering { theme.accent } else { theme.text },
        );
        text_right(
            p,
            Pos2::new(bar.right(), bar.bottom() + 6.0),
            if self.duration_known() {
                format!("-{}", fmt_time((self.duration() - self.playback.position).max(0.0)))
            } else {
                "–:––".to_string()
            },
            9.5,
            Weight::Regular,
            theme.text_dim,
        );
        let seek = ui.interact(
            bar.expand2(Vec2::new(8.0, 10.0)),
            ui.scope_id().with("seek-bar"),
            Sense::click_and_drag(),
        );
        let seeking = seek.clicked() || seek.dragged();
        if seeking && !self.scrubbing {
            // Pausa durante o arrasto para o áudio não ficar tocando no ponto
            // antigo enquanto a barra anda; retoma ao soltar.
            self.scrubbing = true;
            self.resume_after_scrub = self.playback.playing;
            self.playback.playing = false;
            if let Some(a) = &self.audio {
                a.pause();
            }
        }
        if self.scrubbing {
            if let Some(pos) = seek.interact_pointer_pos() {
                let frac = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0) as f64;
                if self.duration_known() {
                    self.playback.position = frac * self.duration();
                }
            }
            if !seek.is_pointer_button_down_on() {
                self.scrubbing = false;
                if self.playback.position >= self.duration() - 0.05 {
                    self.on_track_end();
                } else {
                    self.seek_to(self.playback.position);
                    if self.resume_after_scrub {
                        self.playback.playing = true;
                        self.ensure_loaded();
                        if let Some(a) = &self.audio {
                            a.play();
                        }
                    } else {
                        self.set_status(tr("Pausado"));
                    }
                }
                self.resume_after_scrub = false;
            }
        }
        let _ = screen;
    }
}
