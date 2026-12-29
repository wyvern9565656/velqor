//! Cabeçalho: logo, barra de busca e dropdown de sugestões.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    // ---------------------------------------------------------------------
    // main screen
    // ---------------------------------------------------------------------

    pub(super) fn draw_header(&mut self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let left = screen.left() + RIGHT_PAD;
        let top = screen.top() + 14.0;

        let logo_rect =
            Rect::from_center_size(Pos2::new(left + 8.0, top + 19.0), Vec2::splat(38.0));
        p.image(
            self.logo_mark.id(),
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            self.settings.logo_color.map(ui::rgb).unwrap_or(theme.accent),
        );
        text(
            p,
            Pos2::new(left + 33.0, top + 5.0),
            "Velqor",
            18.0,
            Weight::SemiBold,
            theme.text,
        );
        text(
            p,
            Pos2::new(left + 33.0, top + 27.0),
            tr("SEU PLAYER"),
            7.5,
            Weight::SemiBold,
            theme.text_faint,
        );

        let gear = Rect::from_min_size(
            Pos2::new(screen.right() - RIGHT_PAD - 36.0, top + 4.0),
            Vec2::splat(34.0),
        );
        // A contagem da biblioteca aparece uma única vez, no cartão do Início,
        // rotulada como "Biblioteca local" — nada de números duplicados aqui.

        p.rect(
            gear,
            crate::ui::cr(8),
            theme.panel,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if icon_button(ui, gear, Icon::Gear, 16.0, theme.text_dim, false, theme).clicked() {
            self.open_settings();
        }
        p.hline(
            (screen.left() + RIGHT_PAD)..=(screen.right() - RIGHT_PAD),
            screen.top() + 62.0,
            Stroke::new(1.0, alpha(theme.border_soft, 130)),
        );

        let search_w = (screen.width() * 0.40).clamp(280.0, 560.0);
        let search = Rect::from_min_size(
            Pos2::new(left + 142.0, top),
            Vec2::new(search_w, 38.0),
        );
        ui.painter().rect(
            search,
            crate::ui::cr(10),
            mix(theme.panel, [255, 255, 255], 0.012),
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let key_w = 44.0;
        let key = Rect::from_min_size(
            Pos2::new(search.right() + 8.0, search.center().y - 10.0),
            Vec2::new(key_w, 20.0),
        );
        p.rect(
            key,
            crate::ui::cr(6),
            theme.panel,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text_center(
            p,
            key.center(),
            "Ctrl F",
            8.0,
            Weight::Medium,
            theme.text_faint,
        );
        icon(
            ui.painter(),
            Pos2::new(search.left() + 18.0, search.center().y),
            16.0,
            Icon::Search,
            theme.text_faint,
            1.5,
        );
        let edit_rect = Rect::from_min_max(
            Pos2::new(search.left() + 36.0, search.top()),
            Pos2::new(search.right() - 34.0, search.bottom()),
        );
        // O TextEdit não centraliza sozinho dentro de um retângulo alto:
        // damos a ele exatamente a altura de uma linha, centrada no campo.
        let row_h = ui
            .painter()
            .layout_no_wrap("Ag".to_string(), font(13.5, Weight::Regular), theme.text)
            .size()
            .y;
        let text_rect = Rect::from_center_size(
            Pos2::new(edit_rect.center().x, search.center().y),
            Vec2::new(edit_rect.width(), row_h + 2.0),
        );
        if self.search.is_empty() {
            let hint = match self.page {
                Page::Local => tr("Buscar na biblioteca"),
                Page::Liked => tr("Buscar nas curtidas"),
                Page::Offline => tr("Buscar nas músicas offline"),
                Page::History => tr("Buscar no histórico"),
                _ => tr("Buscar músicas, artistas, álbuns, playlists"),
            };
            text(
                ui.painter(),
                Pos2::new(edit_rect.left() + 2.0, edit_rect.center().y - 8.0),
                hint,
                13.5,
                Weight::Regular,
                theme.text_faint,
            );
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(font(13.5, Weight::Regular))
            .text_color(theme.text)
            .desired_width(text_rect.width())
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO);
        let resp = ui.put(text_rect, edit);
        if self.search_focus {
            resp.request_focus();
            self.search_focus = false;
        }
        if !self.search.is_empty() {
            let clear = Rect::from_center_size(
                Pos2::new(search.right() - 18.0, search.center().y),
                Vec2::splat(24.0),
            );
            let hit = ui
                .interact(clear, egui::Id::new("search-clear"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            icon(
                ui.painter(),
                clear.center(),
                12.0,
                Icon::Close,
                if hit.hovered() { theme.text } else { theme.text_faint },
                1.6,
            );
            if hit.clicked() {
                self.search.clear();
                self.suggest_terms.clear();
                self.suggest_artists.clear();
                self.suggest_tracks.clear();
                self.suggest_albums.clear();
                self.suggest_sent = None;
                self.suggest_open = true;
                self.search_focus = true;
            }
        }
        // Nas listas próprias a busca só filtra a página: nada vai ao YouTube.
        let local_filter = super::navigation::searches_in_page(self.page);
        if local_filter {
            self.suggest_open = false;
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) && resp.lost_focus() {
                self.search.clear();
            }
            return;
        }
        if resp.changed() {
            self.suggest_changed_at = self.spec_time;
            self.suggest_open = true;
        } else if resp.gained_focus() {
            self.suggest_open = true;
        }

        let query = self.search.trim().to_string();
        let lower = query.to_lowercase();
        if self.suggest_open
            && query.chars().count() >= 2
            && self.suggest_sent.as_deref() != Some(query.as_str())
            && self.spec_time - self.suggest_changed_at >= 0.25
        {
            self.suggest_sent = Some(query.clone());
            self.suggest_artists.clear();
            self.suggest_tracks.clear();
            self.suggest_albums.clear();
            self.yt.send(YtCommand::Suggest(query.clone()));
            self.yt.send(YtCommand::SuggestResults(query.clone()));
        }

        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if enter && (resp.has_focus() || resp.lost_focus()) && !query.is_empty() {
            self.submit_search(query.clone());
        } else if escape {
            self.suggest_open = false;
        }

        // Orçamento de altura: o dropdown nunca passa do fundo da janela (sem
        // barra de rolagem). Cada seção custa o título (22) + suas linhas.
        let mut budget = (screen.bottom() - search.bottom() - 70.0).max(150.0) - 18.0;
        let mut fit = |want: usize, row_h: f32| -> usize {
            let label = 22.0;
            if want == 0 || budget < label + row_h {
                return 0;
            }
            let n = (((budget - label) / row_h).floor() as usize).min(want);
            budget -= label + n as f32 * row_h;
            n
        };
        let recents_all: Vec<String> = self
            .settings
            .recent_searches
            .iter()
            .filter(|r| lower.is_empty() || r.to_lowercase().contains(&lower))
            .take(if lower.is_empty() { 5 } else { 2 })
            .cloned()
            .collect();
        let terms_all: Vec<String> = self
            .suggest_terms
            .iter()
            .filter(|term| !recents_all.iter().any(|r| r.eq_ignore_ascii_case(term)))
            .take(if lower.is_empty() { 0 } else { 4 })
            .cloned()
            .collect();
        let (n_recents, n_terms, n_tracks, n_artists, n_albums);
        if lower.is_empty() {
            n_recents = fit(recents_all.len(), 30.0);
            n_terms = 0;
            n_tracks = 0;
            n_artists = 0;
            n_albums = 0;
        } else {
            n_terms = fit(terms_all.len().min(3), 30.0);
            n_tracks = fit(self.suggest_tracks.len().min(4), 50.0);
            n_artists = fit(self.suggest_artists.len().min(1), 50.0);
            n_albums = fit(self.suggest_albums.len().min(1), 50.0);
            n_recents = fit(recents_all.len(), 30.0);
        }
        let recents: Vec<String> = recents_all.into_iter().take(n_recents).collect();
        let terms: Vec<String> = terms_all.into_iter().take(n_terms).collect();
        let quick_artists: Vec<_> = self.suggest_artists.iter().take(n_artists).cloned().collect();
        let quick_albums: Vec<_> = self.suggest_albums.iter().take(n_albums).cloned().collect();
        let quick_tracks: Vec<Track> = self.suggest_tracks.iter().take(n_tracks).cloned().collect();
        let has_quick = !quick_tracks.is_empty() || !quick_artists.is_empty() || !quick_albums.is_empty();

        // Capas e fotos do que aparece no dropdown.
        for a in &quick_artists {
            self.ensure_image(&format!("ar-{}", a.id), a.image_url.as_deref());
        }
        for al in &quick_albums {
            self.ensure_image(&format!("ab-{}", al.id), al.cover_url.as_deref());
        }
        for t in &quick_tracks {
            self.ensure_cover(t);
        }

        let mut picked: Option<String> = None;
        let mut picked_artist: Option<String> = None;
        let mut picked_album: Option<String> = None;
        let mut picked_track: Option<usize> = None;
        let mut dropdown_rect: Option<Rect> = None;
        let show = self.suggest_open && (!recents.is_empty() || !terms.is_empty() || has_quick);
        if show {
            let covers = &self.covers;
            // Mesma largura da barra de busca: o dropdown "nasce" dela.
            let dd_w = search.width();
            let area = egui::Area::new(egui::Id::unique("search-suggestions"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(search.left(), search.bottom() + 6.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE
                        .fill(theme.panel)
                        .stroke(Stroke::new(1.0, theme.border_soft))
                        .corner_radius(crate::ui::cr(12))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(dd_w - 12.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            {
                                {
                                    let label = |ui: &mut Ui, title: &str, first: bool| {
                                        if !first {
                                            ui.add_space(6.0);
                                        }
                                        ui.label(
                                            egui::RichText::new(title)
                                                .size(9.0)
                                                .color(theme.text_faint),
                                        );
                                        ui.add_space(2.0);
                                    };
                                    let mut first = true;
                                    if !recents.is_empty() {
                                        label(ui, tr("BUSCAS RECENTES"), first);
                                        first = false;
                                        for term in &recents {
                                            if term_row(ui, Icon::History, term, theme) {
                                                picked = Some(term.clone());
                                            }
                                        }
                                    }
                                    if !terms.is_empty() {
                                        label(ui, tr("SUGESTÕES"), first);
                                        first = false;
                                        for term in &terms {
                                            if term_row(ui, Icon::Search, term, theme) {
                                                picked = Some(term.clone());
                                            }
                                        }
                                    }
                                    if !quick_artists.is_empty() {
                                        label(ui, tr("ARTISTAS"), first);
                                        first = false;
                                        for a in &quick_artists {
                                            let sub = match a.listeners {
                                                Some(n) => crate::tr_fmt!("Artista · {} ouvintes", "Artist · {} listeners", "Artista · {} oyentes", human_count(n)),
                                                None => tr("Artista").to_string(),
                                            };
                                            if rich_suggestion_row(
                                                ui,
                                                covers.get(&format!("ar-{}", a.id)),
                                                Icon::Music,
                                                &a.name,
                                                &sub,
                                                "",
                                                theme,
                                            ) {
                                                picked_artist = Some(a.id.clone());
                                            }
                                        }
                                    }
                                    if !quick_tracks.is_empty() {
                                        label(ui, tr("MÚSICAS"), first);
                                        first = false;
                                        for (i, t) in quick_tracks.iter().enumerate() {
                                            if rich_suggestion_row(
                                                ui,
                                                covers.get(&t.id),
                                                Icon::Music,
                                                &t.title,
                                                &crate::tr_fmt!("Música · {}", "Song · {}", "Canción · {}", t.artist),
                                                &fmt_track_time(t.duration),
                                                theme,
                                            ) {
                                                picked_track = Some(i);
                                            }
                                        }
                                    }
                                    if !quick_albums.is_empty() {
                                        label(ui, tr("ÁLBUNS"), first);
                                        for al in &quick_albums {
                                            let sub = match al.year {
                                                Some(y) => format!("{} · {} · {}", al.kind, al.artist, y),
                                                None => format!("{} · {}", al.kind, al.artist),
                                            };
                                            if rich_suggestion_row(
                                                ui,
                                                covers.get(&format!("ab-{}", al.id)),
                                                Icon::Music,
                                                &al.name,
                                                &sub,
                                                "",
                                                theme,
                                            ) {
                                                picked_album = Some(al.id.clone());
                                            }
                                        }
                                    }
                                }
                            }
                        });
                });
            dropdown_rect = Some(area.response.rect);
        }
        if let Some(term) = picked {
            self.submit_search(term);
        } else if let Some(id) = picked_artist {
            self.close_suggestions();
            self.open_artist(id);
        } else if let Some(id) = picked_album {
            self.close_suggestions();
            self.open_album(id);
        } else if let Some(i) = picked_track {
            self.close_suggestions();
            self.play_queue(quick_tracks, i, Page::Search);
        } else if self.suggest_open {
            // Fecha ao clicar fora do campo e do dropdown (o foco do TextEdit
            // some no próprio clique, então não dá para usar lost_focus aqui).
            let outside = ui.input(|i| {
                i.pointer
                    .any_click()
                    .then(|| i.pointer.interact_pos())
                    .flatten()
            });
            if let Some(pos) = outside {
                let inside_field = search.expand(4.0).contains(pos);
                let inside_list = dropdown_rect.is_some_and(|r| r.contains(pos));
                if !inside_field && !inside_list && !enter {
                    self.suggest_open = false;
                }
            }
        }
    }
}
