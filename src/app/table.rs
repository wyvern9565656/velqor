//! Tabela de faixas (Biblioteca, Curtidas, Histórico, Offline).

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn draw_table(&mut self, ui: &mut Ui, screen: Rect, main_top: f32, main_h: f32, theme: &Theme) {
        let left = screen.left() + CONTENT_X;
        let content_w = (screen.right() - RIGHT_PAD - left).max(320.0);
        let col_w = (content_w * 0.29).clamp(200.0, 248.0);
        let table_x = if screen.width() < 1050.0 {
            left
        } else {
            left + col_w + 44.0
        };
        let table_w = screen.right() - RIGHT_PAD - table_x;
        let header_h = 36.0;
        let row_h = 38.0;
        // Espaço extra à direita para o coração e o "⋯" de cada linha.
        let time_w = 54.0 + 56.0;
        let num_w = 26.0;
        let art_w = 36.0;
        let show_album = table_w >= 500.0;
        let album_w = if show_album {
            (table_w * 0.25).clamp(100.0, 240.0)
        } else {
            0.0
        };
        let artist_w = (table_w * 0.22).clamp(90.0, 210.0);
        let title_w = (table_w - num_w - art_w - time_w - album_w - artist_w - 46.0).max(120.0);

        let x_num = table_x;
        let x_art = x_num + num_w;
        let x_title = x_art + art_w;
        let x_artist = x_title + title_w + 14.0;
        let x_album = x_artist + artist_w + 12.0;
        let x_time = table_x + table_w;

        let p = ui.painter().clone();
        let p = &p;
        text(
            p,
            Pos2::new(x_num, main_top + 8.0),
            "#",
            10.5,
            Weight::Medium,
            theme.text_faint,
        );
        text(
            p,
            Pos2::new(x_title, main_top + 10.0),
            tr("TÍTULO"),
            9.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        text(
            p,
            Pos2::new(x_artist, main_top + 10.0),
            tr("ARTISTA"),
            9.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        if show_album {
            text(
                p,
                Pos2::new(x_album, main_top + 10.0),
                tr("ÁLBUM"),
                9.0,
                Weight::SemiBold,
                theme.text_faint,
            );
        }
        text_right(
            p,
            Pos2::new(x_time, main_top + 10.0),
            tr("TEMPO"),
            9.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        p.hline(
            table_x..=table_x + table_w,
            main_top + 32.0,
            Stroke::new(1.0, theme.border_soft),
        );

        let rows_top = main_top + header_h;
        let rows_avail = (main_top + main_h - rows_top).max(row_h);
        let rows_h = (rows_avail / row_h).floor() * row_h;
        let rows_rect = Rect::from_min_max(
            Pos2::new(table_x, rows_top),
            Pos2::new(table_x + table_w, rows_top + rows_h),
        );
        let filtered = self.filtered();
        let seeds: Vec<Track> = filtered
            .iter()
            .take(18)
            .map(|&idx| self.tracks[idx].clone())
            .collect();
        for track in seeds {
            self.ensure_cover(&track);
        }
        if filtered.is_empty() {
            let message = if self.page != Page::Local && self.yt_loading {
                tr("Carregando do YouTube Music…")
            } else if self.page != Page::Local {
                self.yt_error
                    .as_deref()
                    .unwrap_or(tr("Nenhuma faixa encontrada"))
            } else {
                tr("Nenhuma faixa encontrada")
            };
            text_center(
                ui.painter(),
                rows_rect.center(),
                message,
                12.0,
                Weight::Regular,
                theme.text_faint,
            );
            return;
        }

        let mut clicked: Option<usize> = None;
        let mut ctx_req: Option<(usize, Pos2)> = None;
        let mut like_req: Option<usize> = None;
        let mut clicked_artist: Option<String> = None;
        let mut clicked_album: Option<String> = None;
        let mut cover_requests: Vec<usize> = Vec::new();
        let current_id = self.current().map(|t| t.id.clone());
        let time = self.spec_time;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("track-rows")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(table_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, &idx) in filtered.iter().enumerate() {
                        // Linhas fora da área visível só reservam espaço: não
                        // pintam, não consultam capas e não criam interação.
                        let clip = ui.clip_rect();
                        let next_top = ui.cursor().top();
                        if next_top + row_h < clip.top() || next_top > clip.bottom() {
                            ui.allocate_space(Vec2::new(table_w, row_h));
                            continue;
                        }
                        let (row, resp) =
                            ui.allocate_exact_size(Vec2::new(table_w, row_h), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let track = &self.tracks[idx];
                        if row.intersects(ui.clip_rect())
                            && !self.covers.contains_key(&track.id)
                            && !self.cover_missing.contains(&track.id)
                        {
                            cover_requests.push(idx);
                        }
                        let is_sel = current_id.as_deref() == Some(track.id.as_str());
                        let painter = ui.painter();
                        let cy = row.center().y;
                        if is_sel {
                            painter.rect_filled(
                                row,
                                crate::ui::cr(9),
                                alpha(theme.accent, 20),
                            );
                            painter.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(row.left(), cy - 12.0),
                                    Pos2::new(row.left() + 3.0, cy + 12.0),
                                ),
                                crate::ui::cr(2),
                                theme.accent,
                            );
                        } else if resp.hovered() {
                            painter.rect_filled(
                                row,
                                crate::ui::cr(9),
                                Color32::from_white_alpha(7),
                            );
                        }
                        if is_sel {
                            let eq = Rect::from_center_size(
                                Pos2::new(row.left() + 16.0, cy),
                                Vec2::new(9.0, 13.0),
                            );
                            ui::equalizer(painter, eq, theme.accent, time + n as f64);
                        } else {
                            text(
                                painter,
                                Pos2::new(row.left() + 7.0, cy - 7.0),
                                format!("{:02}", n + 1),
                                10.0,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }

                        let art = Rect::from_center_size(
                            Pos2::new(row.left() + num_w + art_w * 0.5 - 2.0, cy),
                            Vec2::splat(28.0),
                        );
                        if let Some(cover) = self.covers.get(&track.id) {
                            painter.image(
                                cover.texture.id(),
                                art,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            painter.rect_filled(
                                art,
                                crate::ui::cr(6),
                                mix(theme.panel_hi, theme.accent, 0.10),
                            );
                            icon(
                                painter,
                                art.center(),
                                12.0,
                                Icon::Music,
                                theme.text_faint,
                                1.3,
                            );
                        }
                        if resp.hovered() {
                            painter.rect_filled(
                                art,
                                crate::ui::cr(6),
                                Color32::from_black_alpha(120),
                            );
                            icon(
                                painter,
                                art.center() + Vec2::new(1.0, 0.0),
                                12.0,
                                Icon::Play,
                                Color32::WHITE,
                                1.5,
                            );
                        }

                        text(
                            painter,
                            Pos2::new(row.left() + (x_title - table_x), cy - 8.0),
                            fit(
                                painter,
                                &track.title,
                                title_w - 6.0,
                                if is_sel { 12.5 } else { 12.0 },
                                if is_sel {
                                    Weight::Medium
                                } else {
                                    Weight::Regular
                                },
                            ),
                            if is_sel { 12.5 } else { 12.0 },
                            if is_sel {
                                Weight::Medium
                            } else {
                                Weight::Regular
                            },
                            theme.text,
                        );
                        text(
                            painter,
                            Pos2::new(row.left() + (x_artist - table_x), cy - 7.5),
                            fit(
                                painter,
                                &track.artist,
                                artist_w - 10.0,
                                11.5,
                                Weight::Regular,
                            ),
                            11.5,
                            Weight::Regular,
                            if is_sel {
                                theme.text_dim
                            } else {
                                theme.text_faint
                            },
                        );
                        if show_album {
                            let album_rect = Rect::from_min_size(
                                Pos2::new(row.left() + (x_album - table_x), row.top() + 4.0),
                                Vec2::new(album_w, row_h - 8.0),
                            );
                            let album_resp = ui.interact(
                                album_rect,
                                ui.scope_id().with(("row-album", idx)),
                                Sense::click(),
                            );
                            let clickable = track.album_id.is_some();
                            if clickable {
                                ui.ctx().set_cursor_icon(if album_resp.hovered() {
                                    egui::CursorIcon::PointingHand
                                } else {
                                    egui::CursorIcon::Default
                                });
                            }
                            text(
                                painter,
                                Pos2::new(row.left() + (x_album - table_x), cy - 7.5),
                                fit(painter, &track.album, album_w - 10.0, 11.0, Weight::Regular),
                                11.0,
                                Weight::Regular,
                                if clickable && album_resp.hovered() {
                                    theme.accent
                                } else {
                                    theme.text_faint
                                },
                            );
                            if clickable && album_resp.clicked() {
                                clicked_album = track.album_id.clone();
                            }
                        }
                        if track.artist_id.is_some() {
                            let artist_rect = Rect::from_min_size(
                                Pos2::new(row.left() + (x_artist - table_x), row.top() + 4.0),
                                Vec2::new(artist_w, row_h - 8.0),
                            );
                            let artist_resp = ui.interact(
                                artist_rect,
                                ui.scope_id().with(("row-artist", idx)),
                                Sense::click(),
                            );
                            ui.ctx().set_cursor_icon(if artist_resp.hovered() {
                                egui::CursorIcon::PointingHand
                            } else {
                                egui::CursorIcon::Default
                            });
                            if artist_resp.hovered() {
                                text(
                                    painter,
                                    Pos2::new(row.left() + (x_artist - table_x), cy - 7.5),
                                    fit(
                                        painter,
                                        &track.artist,
                                        artist_w - 10.0,
                                        11.5,
                                        Weight::Medium,
                                    ),
                                    11.5,
                                    Weight::Medium,
                                    theme.accent,
                                );
                            }
                            if artist_resp.clicked() {
                                clicked_artist = track.artist_id.clone();
                            }
                        }
                        text_right(
                            painter,
                            Pos2::new(row.right() - 2.0, cy - 7.0),
                            fmt_track_time(track.duration),
                            10.5,
                            Weight::Regular,
                            theme.text_faint,
                        );

                        // Coração (curtir/descurtir) e "⋯" (compartilhar link e
                        // adicionar à playlist). Criados depois da linha, então
                        // recebem o clique antes dela.
                        let liked_row = self.is_liked(&track.id);
                        let heart_rect = Rect::from_center_size(
                            Pos2::new(row.right() - 78.0, cy),
                            Vec2::splat(26.0),
                        );
                        let heart_resp = ui
                            .interact(heart_rect, ui.scope_id().with(("row-like", idx)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if liked_row {
                                tr("Remover das curtidas")
                            } else {
                                tr("Curtir")
                            });
                        if heart_resp.hovered() {
                            painter.rect_filled(
                                heart_rect,
                                crate::ui::cr(7),
                                Color32::from_white_alpha(14),
                            );
                        }
                        icon(
                            painter,
                            heart_rect.center(),
                            20.0,
                            if liked_row { Icon::HeartFilled } else { Icon::Heart },
                            if liked_row {
                                theme.accent
                            } else if heart_resp.hovered() {
                                theme.text
                            } else {
                                theme.text_faint
                            },
                            1.5,
                        );
                        if heart_resp.clicked() {
                            like_req = Some(idx);
                        }

                        let more_rect = Rect::from_center_size(
                            Pos2::new(row.right() - 52.0, cy),
                            Vec2::splat(26.0),
                        );
                        let more_resp = ui
                            .interact(more_rect, ui.scope_id().with(("row-more", idx)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(tr("Mais opções"));
                        if more_resp.hovered() {
                            painter.rect_filled(
                                more_rect,
                                crate::ui::cr(7),
                                Color32::from_white_alpha(14),
                            );
                        }
                        icon(
                            painter,
                            more_rect.center(),
                            16.0,
                            Icon::More,
                            if more_resp.hovered() { theme.text } else { theme.text_faint },
                            1.5,
                        );
                        if more_resp.clicked() {
                            // O menu abre embaixo do botão, virado para a esquerda.
                            ctx_req = Some((idx, Pos2::new(more_rect.right() - 208.0, more_rect.bottom() + 4.0)));
                        }

                        if resp.clicked() {
                            clicked = Some(idx);
                        }
                        if resp.secondary_clicked() {
                            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                                ctx_req = Some((idx, pos));
                            }
                        }
                    }
                });
        });

        if let Some((idx, pos)) = ctx_req {
            if let Some(track) = self.tracks.get(idx).cloned() {
                self.open_track_menu(track, pos, None);
            }
        }
        if let Some(idx) = like_req {
            if let Some(track) = self.tracks.get(idx).cloned() {
                self.toggle_like_track(track);
            }
        }

        // Limita quantas capas entram na fila por frame para rolagem rápida
        // não disparar dezenas de leituras de arquivo de uma vez.
        for idx in cover_requests.into_iter().take(4) {
            if let Some(track) = self.tracks.get(idx).cloned() {
                self.ensure_cover(&track);
            }
        }

        if let Some(id) = clicked_artist {
            self.open_artist(id);
        } else if let Some(id) = clicked_album {
            self.open_album(id);
        } else if let Some(idx) = clicked {
            self.select(idx);
        }
    }
}
