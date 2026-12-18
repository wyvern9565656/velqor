//! Painéis laterais: barra lateral, introdução da página, "tocando agora" e rodapé.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn draw_sidebar(&mut self, ui: &mut Ui, screen: Rect, bottom: f32, theme: &Theme) {
        let x = screen.left() + SIDEBAR_X;
        let y = screen.top() + 74.0;
        let w = SIDEBAR_W;
        let panel = Rect::from_min_max(Pos2::new(x, y), Pos2::new(x + w, bottom));
        let p = ui.painter().clone();
        let p = &p;
        self.paint_shell(p, panel, CornerRadius::same(16), theme);
        p.circle_filled(
            Pos2::new(panel.left() + 22.0, panel.top() + 28.0),
            90.0,
            alpha(theme.accent, 7),
        );

        let mut open_library = false;
        let mut rescan = false;
        let mut connect = false;

        let inset = 10.0;
        let row_w = w - inset * 2.0;
        let connected = self.yt_connected == Some(true);

        // 1. Navegação.
        let mut nav_cursor = y + 14.0;
        let mut target_page: Option<Page> = None;
        let nav_items = [
            (Page::Home, Icon::Home, tr("Início")),
            (Page::Liked, Icon::Heart, tr("Curtidas")),
            (Page::Playlists, Icon::Playlist, "Playlists"),
            (Page::History, Icon::History, tr("Histórico")),
            (Page::Local, Icon::Library, tr("Biblioteca")),
            (Page::Offline, Icon::Offline, tr("Offline")),
            (Page::Stats, Icon::Pie, tr("Estatísticas")),
        ];
        for (page, ic, label) in nav_items {
            let rect =
                Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 32.0));
            let resp = ui
                .interact(
                    rect,
                    ui.scope_id().with(("sidebar-nav", label)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = self.page == page;
            if active {
                p.rect(
                    rect,
                    CornerRadius::same(9),
                    alpha(theme.accent, 34),
                    Stroke::new(1.0, alpha(theme.accent, 80)),
                    StrokeKind::Inside,
                );
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(rect.left() + 1.0, rect.center().y - 9.0),
                        Vec2::new(2.5, 18.0),
                    ),
                    CornerRadius::same(2),
                    theme.accent,
                );
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(9), Color32::from_black_alpha(70));
            }
            icon(
                p,
                Pos2::new(rect.left() + 20.0, rect.center().y),
                15.0,
                ic,
                if active { theme.accent } else { theme.text_dim },
                1.4,
            );
            text(
                p,
                Pos2::new(rect.left() + 38.0, rect.center().y - 7.0),
                label,
                12.0,
                if active {
                    Weight::SemiBold
                } else {
                    Weight::Regular
                },
                if active { theme.text } else { theme.text_dim },
            );
            if resp.clicked() {
                target_page = Some(page);
            }
            nav_cursor += 34.0;
        }
        nav_cursor += 6.0;
        p.hline(
            (x + inset + 4.0)..=(x + w - inset - 4.0),
            nav_cursor,
            Stroke::new(1.0, alpha(theme.border_soft, 170)),
        );
        nav_cursor += 16.0;

        // 2. Fontes.
        text(
            p,
            Pos2::new(x + inset + 4.0, nav_cursor),
            tr("FONTES"),
            8.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        let rescan_btn = Rect::from_center_size(
            Pos2::new(x + w - inset - 10.0, nav_cursor + 4.0),
            Vec2::splat(22.0),
        );
        if icon_button(
            ui,
            rescan_btn,
            Icon::Rescan,
            12.0,
            theme.text_faint,
            false,
            theme,
        )
        .on_hover_text(tr("Reescanear biblioteca"))
        .clicked()
        {
            rescan = true;
        }
        nav_cursor += 22.0;

        let local_row =
            Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 29.0));
        let local_resp = ui
            .interact(
                local_row,
                ui.scope_id().with("sidebar-local"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if local_resp.hovered() || self.page == Page::Local {
            p.rect_filled(
                local_row,
                CornerRadius::same(8),
                if local_resp.hovered() {
                    alpha(theme.accent, 26)
                } else {
                    Color32::from_black_alpha(60)
                },
            );
        }
        p.circle_filled(
            Pos2::new(local_row.left() + 12.0, local_row.center().y),
            3.0,
            alpha(theme.accent, 220),
        );
        text(
            p,
            Pos2::new(local_row.left() + 24.0, local_row.center().y - 7.0),
            "Local",
            11.5,
            Weight::Medium,
            theme.text,
        );
        text_right(
            p,
            Pos2::new(local_row.right() - 4.0, local_row.center().y - 6.0),
            crate::tr_fmt!("{} faixas", "{} tracks", "{} pistas", self.library_tracks.len()),
            9.0,
            Weight::Regular,
            theme.text_faint,
        );
        if local_resp.clicked() {
            target_page = Some(Page::Local);
        }
        nav_cursor += 31.0;

        let yt_row = Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 29.0));
        let yt_resp = ui
            .interact(yt_row, ui.scope_id().with("sidebar-yt"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if yt_resp.hovered() {
            p.rect_filled(yt_row, CornerRadius::same(8), alpha(theme.accent, 26));
        }
        p.circle_filled(
            Pos2::new(yt_row.left() + 12.0, yt_row.center().y),
            3.0,
            if connected {
                alpha(theme.accent, 220)
            } else {
                theme.text_faint
            },
        );
        text(
            p,
            Pos2::new(yt_row.left() + 24.0, yt_row.center().y - 7.0),
            "YouTube Music",
            11.5,
            Weight::Medium,
            theme.text,
        );
        text_right(
            p,
            Pos2::new(yt_row.right() - 4.0, yt_row.center().y - 6.0),
            if connected { tr("Conectada") } else { tr("Conectar") },
            9.0,
            Weight::Medium,
            if connected {
                theme.accent
            } else {
                theme.text_faint
            },
        );
        if yt_resp.clicked() {
            if connected {
                // Conectada: leva ao conteúdo do YouTube Music em vez de reabrir o login.
                target_page = Some(Page::Home);
            } else {
                connect = true;
            }
        }
        nav_cursor += 32.0;

        // 3. Adicionar pasta.
        nav_cursor += 8.0;
        let add_folder =
            Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 32.0));
        let add_resp = ui
            .interact(
                add_folder,
                ui.scope_id().with("sidebar-add-folder"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect(
            add_folder,
            CornerRadius::same(9),
            if add_resp.hovered() {
                Color32::from_black_alpha(80)
            } else {
                Color32::from_black_alpha(40)
            },
            Stroke::new(1.0, alpha(theme.border_soft, 200)),
            StrokeKind::Inside,
        );
        let plus = Pos2::new(add_folder.left() + 18.0, add_folder.center().y);
        p.line_segment(
            [plus + Vec2::new(-5.0, 0.0), plus + Vec2::new(5.0, 0.0)],
            Stroke::new(1.5, theme.text_dim),
        );
        p.line_segment(
            [plus + Vec2::new(0.0, -5.0), plus + Vec2::new(0.0, 5.0)],
            Stroke::new(1.5, theme.text_dim),
        );
        text(
            p,
            Pos2::new(add_folder.left() + 32.0, add_folder.center().y - 7.0),
            tr("Adicionar pasta"),
            11.0,
            Weight::Regular,
            theme.text_dim,
        );
        if add_resp.clicked() {
            open_library = true;
        }

        if let Some(page) = target_page {
            self.set_page(page);
        }
        if open_library {
            self.tab = Tab::Library;
            self.open_settings();
        }
        if rescan {
            self.reload_library();
            self.refresh_counts();
            self.set_status(tr("Biblioteca reescaneada"));
        }
        if connect {
            self.connect_open = true;
            self.yt_error = None;
            self.cookie_auto_msg = None;
        }
    }

    pub(super) fn draw_page_intro(&mut self, ui: &mut Ui, screen: Rect, top: f32, height: f32, theme: &Theme) {
        let left = screen.left() + CONTENT_X;
        let right = screen.right() - RIGHT_PAD;
        let p = ui.painter().clone();
        let p = &p;

        let title = match self.page {
            Page::Local => tr("Sua biblioteca").to_string(),
            Page::Home => greeting().to_string(),
            Page::Liked => tr("Músicas curtidas").to_string(),
            Page::History => tr("Ouvidas recentemente").to_string(),
            Page::Search => tr("Busca").to_string(),
            Page::Artist => self
                .artist_view
                .ready()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| tr("Artista").into()),
            Page::Album => self
                .album_view
                .ready()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| tr("Álbum").into()),
            Page::Playlist => self
                .playlist_view
                .ready()
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Playlist".into()),
            Page::Playlists => tr("Suas playlists").to_string(),
            Page::Offline => tr("Offline").to_string(),
            Page::Stats => tr("Estatísticas").to_string(),
            Page::UserPlaylist => self
                .user_playlist_id
                .as_ref()
                .and_then(|id| self.user_playlists.iter().find(|p| &p.id == id))
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Playlist".into()),
        };
        let count = if self.page == Page::Local {
            self.library_tracks.len()
        } else {
            self.tracks.len()
        };
        let subtitle = match self.page {
            Page::Local => {
                let mut albums: Vec<&str> = self
                    .library_tracks
                    .iter()
                    .map(|t| t.album.as_str())
                    .filter(|a| !a.is_empty())
                    .collect();
                albums.sort_unstable();
                albums.dedup();
                let mut artists: Vec<&str> = self
                    .library_tracks
                    .iter()
                    .map(|t| t.artist.as_str())
                    .filter(|a| !a.is_empty())
                    .collect();
                artists.sort_unstable();
                artists.dedup();
                crate::tr_fmt!(
                    "{} faixas · {} álbuns · {} artistas", "{} tracks · {} albums · {} artists", "{} pistas · {} álbumes · {} artistas",
                    count,
                    albums.len(),
                    artists.len()
                )
            }
            Page::Home => tr("Sua coleção local e o YouTube Music").to_string(),
            Page::Offline => {
                if self.settings.cache_enabled {
                    crate::tr_fmt!(
                        "{count} faixas guardadas · {} em uso", "{count} tracks saved · {} in use", "{count} pistas guardadas · {} en uso",
                        crate::cache::format_bytes(self.cache_usage)
                    )
                } else {
                    tr("O cache está desligado. Ative em Ajustes › Cache para ouvir offline.").to_string()
                }
            }
            Page::Stats => tr("O que você mais ouve, em números e fotos.").to_string(),
            Page::Liked => crate::tr_fmt!("{count} faixas que você curtiu.", "{count} tracks you liked.", "{count} pistas que te gustaron."),
            Page::History => tr("Continue de onde parou.").to_string(),
            Page::Search => {
                if self.search.trim().is_empty() {
                    tr("Pesquise no YouTube Music e pressione Enter.").to_string()
                } else {
                    crate::tr_fmt!("Resultados para \"{}\"", "Results for \"{}\"", "Resultados para \"{}\"", self.search.trim())
                }
            }
            Page::Artist => self
                .artist_view
                .ready()
                .map(|a| {
                    if a.description.is_empty() {
                        tr("Artista do YouTube Music").to_string()
                    } else {
                        fit(
                            p,
                            a.description.lines().next().unwrap_or_default(),
                            (right - left - 40.0).max(200.0),
                            11.5,
                            Weight::Regular,
                        )
                    }
                })
                .unwrap_or_else(|| tr("Carregando perfil…").into()),
            Page::Album => self
                .album_view
                .ready()
                .map(|a| {
                    let mut parts = vec![tr("Álbum").to_string(), a.artist.clone()];
                    if let Some(year) = a.year {
                        parts.push(year.to_string());
                    }
                    parts.push(crate::tr_fmt!("{} faixas", "{} tracks", "{} pistas", a.tracks.len()));
                    parts.join(" · ")
                })
                .unwrap_or_else(|| tr("Carregando álbum…").into()),
            Page::Playlist => self
                .playlist_view
                .ready()
                .map(|p| {
                    let mut parts = vec!["Playlist".to_string()];
                    if !p.author.is_empty() {
                        parts.push(p.author.clone());
                    }
                    parts.push(crate::tr_fmt!("{} faixas", "{} tracks", "{} pistas", p.tracks.len()));
                    parts.join(" · ")
                })
                .unwrap_or_else(|| tr("Carregando playlist…").into()),
            Page::Playlists => tr("Crie, organize e toque suas próprias playlists.").to_string(),
            Page::UserPlaylist => {
                let n = self
                    .user_playlist_id
                    .as_ref()
                    .and_then(|id| self.user_playlists.iter().find(|p| &p.id == id))
                    .map(|p| p.tracks.len())
                    .unwrap_or(0);
                crate::tr_fmt!("{n} faixas", "{n} tracks", "{n} pistas")
            }
        };

        if matches!(self.page, Page::Artist | Page::Album | Page::Playlist | Page::UserPlaylist) {
            let back =
                Rect::from_min_size(Pos2::new(right - 92.0, top + 2.0), Vec2::new(88.0, 26.0));
            if button(ui, back, tr("← Voltar"), ButtonKind::Outline, theme).clicked() {
                let target = self.back_page;
                self.set_page(target);
                return;
            }
        }

        p.circle_filled(
            Pos2::new(left + 18.0, top + 34.0),
            58.0,
            alpha(theme.accent, 8),
        );
        p.rect_filled(
            Rect::from_min_size(Pos2::new(left, top + 9.0), Vec2::new(3.0, 27.0)),
            CornerRadius::same(2),
            theme.accent,
        );
        text(
            p,
            Pos2::new(left + 14.0, top + 4.0),
            title,
            25.0,
            Weight::SemiBold,
            theme.text,
        );
        let stacked = screen.width() < 820.0;
        if self.page == Page::Home && !stacked {
            // Única contagem da tela, com a origem explícita.
            text_right(
                p,
                Pos2::new(right, top + 1.0),
                tr("BIBLIOTECA LOCAL"),
                8.0,
                Weight::SemiBold,
                theme.text_faint,
            );
            text_right(
                p,
                Pos2::new(right, top + 15.0),
                &self.library_stats(),
                11.0,
                Weight::Medium,
                theme.text_dim,
            );
        }
        let subtitle_w = if stacked {
            right - left - 30.0
        } else {
            (right - left - 300.0).max(260.0)
        };
        text(
            p,
            Pos2::new(left + 15.0, top + 36.0),
            fit(p, &subtitle, subtitle_w, 11.5, Weight::Regular),
            11.5,
            Weight::Regular,
            theme.text_faint,
        );

        p.hline(
            left..=right,
            top + height - 2.0,
            Stroke::new(1.0, alpha(theme.border_soft, 120)),
        );
    }

    pub(super) fn draw_now_playing(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        main_top: f32,
        main_h: f32,
        theme: &Theme,
    ) {
        if screen.width() < 1050.0 {
            return;
        }
        let left = screen.left() + CONTENT_X;
        let content_w = (screen.right() - RIGHT_PAD - left).max(320.0);
        let col_w = (content_w * 0.29).clamp(200.0, 248.0);
        let card = Rect::from_min_max(
            Pos2::new(left - 10.0, main_top - 6.0),
            Pos2::new(left + col_w + 10.0, main_top + main_h),
        );

        // Tudo é recortado ao cartão: em janelas baixas o texto não escorre
        // para baixo do player.
        let painter = ui.painter().clone().with_clip_rect(card.expand(2.0));
        let p = &painter;
        let cover = self.current_cover();
        let cover_color = self.shell.cover;
        let card_fill = mix(theme.panel, self.shell.tint, 0.22);
        // O cartão nunca fica invisível: mesmo com opacidade zero há um véu.
        let card_fill = if self.settings.glass {
            alpha(
                card_fill,
                (70.0 + self.settings.glass_opacity.clamp(0.0, 1.0) * 150.0) as u8,
            )
        } else {
            card_fill
        };
        // Sombra suave: o cartão fica claramente à frente do fundo.
        p.rect_filled(
            card.translate(Vec2::new(0.0, 3.0)).expand(1.0),
            CornerRadius::same(17),
            Color32::from_black_alpha(40),
        );
        p.rect(
            card,
            CornerRadius::same(16),
            card_fill,
            Stroke::new(1.0, alpha(cover_color, 38)),
            StrokeKind::Inside,
        );

        let size = (col_w - 20.0).min((main_h - 196.0).max(84.0)).min(col_w);
        let art = Rect::from_min_size(
            Pos2::new(card.center().x - size * 0.5, card.top() + 10.0),
            Vec2::splat(size),
        );
        let base = mix(theme.bg, [255, 255, 255], 0.055);
        p.rect(
            art,
            CornerRadius::same(12),
            base,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if let Some((texture, color)) = &cover {
            p.circle_filled(art.center(), art.width() * 0.47, alpha(*color, 22));
            p.image(
                texture.id(),
                art.shrink(1.0),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect_stroke(
                art,
                CornerRadius::same(12),
                Stroke::new(1.0, alpha(*color, 110)),
                StrokeKind::Inside,
            );
        } else {
            // Fallback: a quiet vinyl when the track has no embedded art.
            p.circle_filled(art.center(), art.width() * 0.46, alpha(theme.accent, 10));
            let center = art.center();
            let radius = art.width().min(art.height()) * 0.34;
            p.circle_filled(center, radius, mix(base, [0, 0, 0], 0.35));
            for i in 0..6 {
                let r = radius * (0.26 + i as f32 * 0.13);
                p.circle_stroke(
                    center,
                    r,
                    Stroke::new(1.0, alpha(theme.accent, 48 + i as u8 * 14)),
                );
            }
            p.circle_filled(center, radius * 0.11, theme.accent);
            p.circle_filled(center, radius * 0.045, mix(base, [0, 0, 0], 0.3));
            for i in 0..14 {
                let a = -2.5 + i as f32 * 0.045;
                let r = radius * 0.82;
                p.circle_filled(
                    center + Vec2::new(r * a.cos(), r * a.sin()),
                    1.2,
                    alpha(Color32::WHITE, 26),
                );
            }
        }

        let art_play = Rect::from_center_size(
            art.right_bottom() + Vec2::new(-22.0, -22.0),
            Vec2::splat(40.0),
        );
        let art_play_resp = ui
            .interact(art_play, ui.scope_id().with("cover-play"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.circle_filled(
            art_play.center() + Vec2::new(0.0, 2.0),
            20.0,
            Color32::from_black_alpha(70),
        );
        p.circle_filled(
            art_play.center(),
            19.0,
            if art_play_resp.hovered() {
                lighten(theme.accent, 0.10)
            } else {
                theme.accent
            },
        );
        let buffering = self.is_buffering();
        if buffering {
            ui::spinner(p, art_play.center(), 8.0, theme.on_accent, self.spec_time, 2.0);
        } else {
            icon(
                p,
                art_play.center() + Vec2::new(if self.playback.playing { 0.0 } else { 1.0 }, 0.0),
                14.0,
                if self.playback.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                theme.on_accent,
                1.8,
            );
        }
        if art_play_resp.clicked() {
            self.toggle_play();
        }

        let mx = card.left() + 14.0;
        let mw = card.width() - 28.0;
        let mut y = art.bottom() + 16.0;
        let eq = Rect::from_min_size(Pos2::new(mx, y + 1.0), Vec2::new(12.0, 11.0));
        if buffering {
            ui::spinner(p, eq.center(), 5.0, theme.accent, self.spec_time, 1.6);
        } else if self.playback.playing {
            ui::equalizer(p, eq, theme.accent, self.spec_time);
        } else {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(mx, y + 5.0), Vec2::new(12.0, 2.0)),
                CornerRadius::same(1),
                theme.accent,
            );
        }
        text(
            p,
            Pos2::new(mx + 18.0, y - 1.0),
            if buffering { tr("CARREGANDO…") } else { tr("TOCANDO AGORA") },
            8.8,
            Weight::SemiBold,
            theme.accent,
        );
        y += 20.0;

        let mut open_artist_track: Option<Track> = None;
        let mut open_album_track: Option<Track> = None;
        if let Some(track) = self.current() {
            let title_font = font(20.0, Weight::SemiBold);
            let galley = p.layout(track.title.clone(), title_font, theme.text, mw);
            let title_rect = Rect::from_min_size(
                Pos2::new(mx, y),
                Vec2::new(galley.size().x.min(mw).max(24.0), galley.size().y.min(52.0)),
            );
            let title_resp = ui
                .interact(title_rect, ui.scope_id().with("now-playing-title"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let title_color = if title_resp.hovered() { theme.accent } else { theme.text };
            let title_galley = p.layout(
                track.title.clone(),
                font(20.0, Weight::SemiBold),
                title_color,
                mw,
            );
            p.galley(Pos2::new(mx, y), title_galley, title_color);
            if title_resp.clicked() {
                open_album_track = Some(track.clone());
            }
            y += galley.size().y.min(52.0) + 7.0;
            let artist_label = fit(p, &track.artist, mw, 12.5, Weight::Regular);
            let label_w = p
                .layout_no_wrap(
                    artist_label.clone(),
                    font(12.5, Weight::Regular),
                    theme.text_dim,
                )
                .size()
                .x;
            let artist_rect = Rect::from_min_size(
                Pos2::new(mx, y - 3.0),
                Vec2::new(label_w.max(24.0).min(mw), 20.0),
            );
            let artist_resp = ui.interact(
                artist_rect,
                ui.scope_id().with("now-playing-artist"),
                Sense::click(),
            );
            let can_open = !track.artist.trim().is_empty();
            if can_open && artist_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            text(
                p,
                Pos2::new(mx, y),
                artist_label,
                12.5,
                Weight::Regular,
                if can_open && artist_resp.hovered() {
                    theme.accent
                } else {
                    theme.text_dim
                },
            );
            if can_open && artist_resp.clicked() {
                open_artist_track = Some(track.clone());
            }
            y += 21.0;
            let meta = match track.year {
                Some(year) => format!("{} · {}", track.album, year),
                None => track.album.clone(),
            };
            text(
                p,
                Pos2::new(mx, y),
                fit(p, &meta, mw, 10.5, Weight::Regular),
                10.5,
                Weight::Regular,
                theme.text_faint,
            );
            y += 25.0;
            let pill_y = y;
            let mut x = mx;
            let room_for_pills = pill_y + 20.0 <= card.bottom() - 6.0;
            if room_for_pills && !track.format.is_empty() {
                x += pill(p, Pos2::new(x, pill_y), &track.format, theme) + 6.0;
            }
            if room_for_pills && track.bits > 0 {
                x += pill(
                    p,
                    Pos2::new(x, pill_y),
                    &format!("{} bits", track.bits),
                    theme,
                ) + 6.0;
            }
            if room_for_pills && track.sample_rate > 0 {
                x += pill(
                    p,
                    Pos2::new(x, pill_y),
                    &format!("{} kHz", track.sample_rate / 1000),
                    theme,
                ) + 6.0;
            }
            if room_for_pills
                && track.source == TrackSource::YouTube
                && x + 54.0 < card.right() - 14.0
            {
                let _ = pill(p, Pos2::new(x, pill_y), "YouTube", theme);
            }
        } else {
            text(
                p,
                Pos2::new(mx, y),
                tr("Nada tocando"),
                18.0,
                Weight::SemiBold,
                theme.text,
            );
        }
        if let Some(t) = open_artist_track {
            self.open_artist_of(&t);
        } else if let Some(t) = open_album_track {
            self.open_album_of(&t);
        }
    }

    pub(super) fn draw_footer(&self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let y = screen.bottom() - 27.0;
        let hint = tr("Espaço tocar/pausar  ·  F3 ajustes  ·  Ctrl F buscar");
        let galley = p.layout_no_wrap(hint.to_string(), font(9.5, Weight::Regular), theme.text_dim);
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(screen.left() + 16.0, y - 6.0),
                galley.size() + Vec2::new(12.0, 12.0),
            ),
            CornerRadius::same(7),
            Color32::from_black_alpha(140),
        );
        text(
            p,
            Pos2::new(screen.left() + 22.0, y),
            hint,
            9.5,
            Weight::Regular,
            theme.text_dim,
        );
        text_right(
            p,
            Pos2::new(screen.right() - 22.0, y),
            &self.status,
            9.5,
            Weight::Medium,
            theme.accent,
        );
    }
}
