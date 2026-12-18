//! Página de resultados da busca.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    /// Página de busca: categorias, resultados locais e do YouTube Music.
    pub(super) fn draw_search(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        let query = self.search.trim().to_string();
        let lower = query.to_lowercase();

        let local: Vec<Track> = if lower.is_empty() {
            Vec::new()
        } else {
            self.library_tracks
                .iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&lower)
                        || t.artist.to_lowercase().contains(&lower)
                        || t.album.to_lowercase().contains(&lower)
                })
                .take(6)
                .cloned()
                .collect()
        };

        // Enquanto uma busca nova roda, os resultados da anterior ficam escondidos
        // (apareciam misturados com o "Buscando…"); o esqueleto ocupa o lugar.
        // Some sozinho depois de 30 s, caso a resposta nunca chegue.
        let search_busy = self
            .search_started
            .map(|t| t.elapsed().as_secs() < 30)
            .unwrap_or(false);
        let results = if search_busy {
            SearchResults::default()
        } else {
            self.search_results.clone()
        };
        for artist in results.artists.iter().take(10) {
            self.ensure_image(&format!("ar-{}", artist.id), artist.image_url.as_deref());
        }
        for album in results.albums.iter().take(10) {
            self.ensure_image(&format!("ab-{}", album.id), album.cover_url.as_deref());
        }
        for playlist in results.playlists.iter().take(10) {
            self.ensure_image(
                &format!("pl-{}", playlist.id),
                playlist.cover_url.as_deref(),
            );
        }

        let tab = self.search_tab;
        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let recent = self.settings.recent_searches.clone();
        let now_id = self.current().map(|t| t.id.clone());
        let loading = search_busy;
        let error = self.yt_error.clone();

        let mut clicked_tab: Option<SearchTab> = None;
        let mut open_artist: Option<String> = None;
        let mut open_album: Option<String> = None;
        let mut open_playlist: Option<String> = None;
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut run_search: Option<String> = None;

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("search-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    if query.is_empty() {
                        ui.add_space(10.0);
                        for line in [
                            tr("Pesquise músicas, artistas, álbuns e playlists."),
                            tr("Os resultados da sua biblioteca aparecem junto com os do YouTube Music."),
                        ] {
                            let (row, _) = ui.allocate_exact_size(
                                Vec2::new(width, 22.0),
                                Sense::hover(),
                            );
                            text(
                                ui.painter(),
                                Pos2::new(row.left(), row.top()),
                                line,
                                12.0,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }
                        if !recent.is_empty() {
                            ui.add_space(14.0);
                            let (head, _) = ui.allocate_exact_size(
                                Vec2::new(width, 26.0),
                                Sense::hover(),
                            );
                            text(
                                ui.painter(),
                                Pos2::new(head.left(), head.top() + 4.0),
                                tr("BUSCAS RECENTES"),
                                9.0,
                                Weight::SemiBold,
                                theme.text_faint,
                            );
                            let (row, _) = ui.allocate_exact_size(
                                Vec2::new(width, 36.0),
                                Sense::hover(),
                            );
                            let p = ui.painter().clone();
                            let mut x = row.left();
                            for (i, term) in recent.iter().enumerate().take(6) {
                                let galley = p.layout_no_wrap(
                                    term.clone(),
                                    font(11.0, Weight::Medium),
                                    theme.text_dim,
                                );
                                let w = galley.size().x + 24.0;
                                if x + w > row.right() {
                                    break;
                                }
                                let rect = Rect::from_min_size(
                                    Pos2::new(x, row.top() + 4.0),
                                    Vec2::new(w, 27.0),
                                );
                                let resp = ui
                                    .interact(
                                        rect,
                                        ui.scope_id().with(("recent-search", i)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                p.rect(
                                    rect,
                                    CornerRadius::same(8),
                                    if resp.hovered() {
                                        theme.panel_hi
                                    } else {
                                        theme.panel
                                    },
                                    Stroke::new(1.0, theme.border_soft),
                                    StrokeKind::Inside,
                                );
                                p.galley(
                                    rect.center() - galley.size() * 0.5,
                                    galley,
                                    theme.text_dim,
                                );
                                if resp.clicked() {
                                    run_search = Some(term.clone());
                                }
                                x += w + 8.0;
                            }
                        }
                        return;
                    }

                    // Categorias.
                    let (tabs_row, _) =
                        ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
                    let p = ui.painter().clone();
                    let mut x = tabs_row.left();
                    let tab_label = |name: &str, n: usize| -> String {
                        if n > 0 {
                            format!("{name} · {n}")
                        } else {
                            name.to_string()
                        }
                    };
                    for (i, (value, label)) in [
                        (SearchTab::All, tr("Tudo").to_string()),
                        (SearchTab::Tracks, tab_label(tr("Músicas"), results.tracks.len())),
                        (SearchTab::Artists, tab_label(tr("Artistas"), results.artists.len())),
                        (SearchTab::Albums, tab_label(tr("Álbuns"), results.albums.len())),
                        (SearchTab::Playlists, tab_label("Playlists", results.playlists.len())),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let galley = p.layout_no_wrap(
                            label.to_string(),
                            font(11.5, Weight::Medium),
                            theme.text_dim,
                        );
                        let w = galley.size().x + 26.0;
                        let rect = Rect::from_min_size(
                            Pos2::new(x, tabs_row.top() + 4.0),
                            Vec2::new(w, 28.0),
                        );
                        let resp = ui
                            .interact(rect, ui.scope_id().with(("search-tab", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let active = tab == value;
                        p.rect(
                            rect,
                            CornerRadius::same(8),
                            if active {
                                alpha(theme.accent, 26)
                            } else if resp.hovered() {
                                theme.panel_hi
                            } else {
                                theme.panel
                            },
                            Stroke::new(
                                1.0,
                                if active {
                                    alpha(theme.accent, 90)
                                } else {
                                    theme.border_soft
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        p.galley(
                            rect.center() - galley.size() * 0.5,
                            galley,
                            if active { theme.accent } else { theme.text_dim },
                        );
                        if resp.clicked() {
                            clicked_tab = Some(value);
                        }
                        x += w + 8.0;
                    }

                    if let Some(corrected) = &results.corrected {
                        if !corrected.eq_ignore_ascii_case(&query) {
                            let (row, _) =
                                ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
                            text(
                                ui.painter(),
                                Pos2::new(row.left(), row.top() + 4.0),
                                crate::tr_fmt!("Mostrando resultados para \"{corrected}\"", "Showing results for \"{corrected}\"", "Mostrando resultados para \"{corrected}\""),
                                11.0,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }
                    }

                    if loading {
                        // O esqueleto animado é desenhado depois da biblioteca local.
                    } else if let Some(err) = &error {
                        if results.tracks.is_empty() && results.artists.is_empty() {
                            ui.add_space(10.0);
                            let (row, _) =
                                ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
                            text(
                                ui.painter(),
                                Pos2::new(row.left(), row.top()),
                                fit(ui.painter(), err, width, 11.5, Weight::Regular),
                                11.5,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }
                    }

                    let show_all = tab == SearchTab::All;

                    // Melhor resultado: o artista com o nome buscado, ou a 1ª faixa.
                    if show_all && !loading {
                        let top: Option<(bool, usize)> = results
                            .artists
                            .iter()
                            .position(|a| a.name.to_lowercase() == lower)
                            .map(|i| (true, i))
                            .or_else(|| (!results.tracks.is_empty()).then_some((false, 0)));
                        if let Some((is_artist, idx)) = top {
                            paint::paint_section_title(ui, width, tr("MELHOR RESULTADO"), theme);
                            let (row, resp) = ui.allocate_exact_size(
                                Vec2::new(width.min(520.0), 96.0),
                                Sense::click(),
                            );
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let p = ui.painter().clone();
                            let hot = resp.hovered();
                            p.rect(
                                row,
                                CornerRadius::same(14),
                                if hot { theme.panel_hi } else { theme.panel },
                                Stroke::new(
                                    1.0,
                                    if hot { alpha(theme.accent, 90) } else { theme.border_soft },
                                ),
                                StrokeKind::Inside,
                            );
                            let art = Rect::from_min_size(
                                row.min + Vec2::new(14.0, 14.0),
                                Vec2::splat(68.0),
                            );
                            let (title, sub, kind_label) = if is_artist {
                                let a = &results.artists[idx];
                                paint::paint_cover(
                                    &p,
                                    art,
                                    covers.get(&format!("ar-{}", a.id)),
                                    theme,
                                    Icon::Music,
                                );
                                (
                                    a.name.clone(),
                                    a.listeners
                                        .map(|n| crate::tr_fmt!("{} ouvintes", "{} listeners", "{} oyentes", human_count(n)))
                                        .unwrap_or_default(),
                                    tr("ARTISTA"),
                                )
                            } else {
                                let t = &results.tracks[idx];
                                cover_reqs.push(t.clone());
                                paint::paint_cover(&p, art, covers.get(&t.id), theme, Icon::Music);
                                (t.title.clone(), t.artist.clone(), tr("MÚSICA"))
                            };
                            let tx = art.right() + 14.0;
                            let tw = (row.right() - 64.0 - tx).max(60.0);
                            text(
                                &p,
                                Pos2::new(tx, row.top() + 15.0),
                                kind_label,
                                9.0,
                                Weight::SemiBold,
                                theme.accent,
                            );
                            text(
                                &p,
                                Pos2::new(tx, row.top() + 31.0),
                                fit(&p, &title, tw, 15.0, Weight::SemiBold),
                                15.0,
                                Weight::SemiBold,
                                theme.text,
                            );
                            text(
                                &p,
                                Pos2::new(tx, row.top() + 56.0),
                                fit(&p, &sub, tw, 10.5, Weight::Regular),
                                10.5,
                                Weight::Regular,
                                theme.text_faint,
                            );
                            let btn = Pos2::new(row.right() - 34.0, row.center().y);
                            p.circle_filled(btn, 18.0, if hot { theme.accent } else { alpha(theme.accent, 200) });
                            icon(
                                &p,
                                btn + Vec2::new(1.0, 0.0),
                                13.0,
                                if is_artist { Icon::Music } else { Icon::Play },
                                theme.on_accent,
                                1.7,
                            );
                            if resp.clicked() {
                                if is_artist {
                                    open_artist = Some(results.artists[idx].id.clone());
                                } else {
                                    play = Some((results.tracks.clone(), idx, Page::Search));
                                }
                            }
                            ui.add_space(8.0);
                        }
                    }

                    if show_all && !local.is_empty() {
                        paint::paint_section_title(ui, width, tr("NA SUA BIBLIOTECA"), theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &local,
                            covers,
                        &mut cover_reqs,
                            theme,
                            "search-local",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((local.clone(), i, Page::Search));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((local.clone(), ci, cpos));
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Artists) && !results.artists.is_empty() {
                        paint::paint_section_title(ui, width, tr("ARTISTAS"), theme);
                        let cards: Vec<(String, String, String)> = results
                            .artists
                            .iter()
                            .take(12)
                            .map(|a| {
                                (
                                    format!("ar-{}", a.id),
                                    a.name.clone(),
                                    a.listeners
                                        .map(|n| crate::tr_fmt!("{} ouvintes", "{} listeners", "{} oyentes", human_count(n)))
                                        .unwrap_or_else(|| tr("Artista").into()),
                                )
                            })
                            .collect();
                        if let Some(i) = paint::paint_media_cards(
                            ui,
                            width,
                            &cards,
                            covers,
                            theme,
                            "search-artists",
                        ) {
                            open_artist = Some(results.artists[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Albums) && !results.albums.is_empty() {
                        paint::paint_section_title(ui, width, tr("ÁLBUNS E SINGLES"), theme);
                        let cards: Vec<(String, String, String)> = results
                            .albums
                            .iter()
                            .take(12)
                            .map(|a| {
                                let sub = match a.year {
                                    Some(year) => {
                                        format!("{} · {} · {}", a.kind, a.artist, year)
                                    }
                                    None => format!("{} · {}", a.kind, a.artist),
                                };
                                (format!("ab-{}", a.id), a.name.clone(), sub)
                            })
                            .collect();
                        if let Some(i) = paint::paint_media_cards(
                            ui,
                            width,
                            &cards,
                            covers,
                            theme,
                            "search-albums",
                        ) {
                            open_album = Some(results.albums[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Playlists) && !results.playlists.is_empty() {
                        paint::paint_section_title(ui, width, "PLAYLISTS", theme);
                        let cards: Vec<(String, String, String)> = results
                            .playlists
                            .iter()
                            .take(12)
                            .map(|p| {
                                let sub = match p.track_count {
                                    Some(count) => crate::tr_fmt!("{} · {} faixas", "{} · {} tracks", "{} · {} pistas", p.author, count),
                                    None => p.author.clone(),
                                };
                                (format!("pl-{}", p.id), p.name.clone(), sub)
                            })
                            .collect();
                        if let Some(i) = paint::paint_media_cards(
                            ui,
                            width,
                            &cards,
                            covers,
                            theme,
                            "search-playlists",
                        ) {
                            open_playlist = Some(results.playlists[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Tracks) && !results.tracks.is_empty() {
                        let title = if show_all {
                            "YOUTUBE MUSIC"
                        } else {
                            tr("MÚSICAS")
                        };
                        paint::paint_section_title(ui, width, title, theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &results.tracks,
                            covers,
                        &mut cover_reqs,
                            theme,
                            "search-tracks",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((results.tracks.clone(), i, Page::Search));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((results.tracks.clone(), ci, cpos));
                        }
                    }

                    if loading {
                        ui.add_space(6.0);
                        paint::paint_search_skeleton(ui, width, &query, theme);
                    }

                    if results.tracks.is_empty()
                        && results.artists.is_empty()
                        && results.albums.is_empty()
                        && results.playlists.is_empty()
                        && !loading
                        && error.is_none()
                    {
                        ui.add_space(28.0);
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
                        text_center(
                            ui.painter(),
                            row.center() - Vec2::new(0.0, 9.0),
                            crate::tr_fmt!("Nada encontrado para “{}”", "Nothing found for “{}”", "No se encontró nada para “{}”", fit(ui.painter(), &query, width - 160.0, 13.0, Weight::Medium)),
                            13.0,
                            Weight::Medium,
                            theme.text_dim,
                        );
                        text_center(
                            ui.painter(),
                            row.center() + Vec2::new(0.0, 11.0),
                            tr("Confira a ortografia ou tente um termo mais geral."),
                            11.0,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    }
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if let Some(tab) = clicked_tab {
            self.search_tab = tab;
        }
        if let Some(query) = run_search {
            self.submit_search(query);
        }
        if let Some(id) = open_artist {
            self.open_artist(id);
        }
        if let Some(id) = open_album {
            self.open_album(id);
        }
        if let Some(id) = open_playlist {
            self.open_playlist(id);
        }
        if let Some((list, i, pos)) = ctx_req {
            if let Some(track) = list.get(i) {
                self.open_track_menu(track.clone(), pos, None);
            }
        }
        if let Some((list, index, page)) = play {
            self.play_queue(list, index, page);
        }
    }
}
