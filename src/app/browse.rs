//! Páginas de artista, álbum e playlist.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn draw_artist(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let view = match &self.artist_view {
            LoadState::Ready(view) => view.clone(),
            LoadState::Failed(err) => {
                paint::paint_page_message(ui, screen, top, err, theme);
                return;
            }
            _ => {
                paint::paint_page_message(ui, screen, top, tr("Carregando perfil do artista…"), theme);
                return;
            }
        };

        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        self.ensure_image(&format!("ar-{}", view.id), view.image_url.as_deref());
        for album in view.albums.iter().take(10) {
            self.ensure_image(&format!("ab-{}", album.id), album.cover_url.as_deref());
        }
        for album in view.singles.iter().take(10) {
            self.ensure_image(&format!("ab-{}", album.id), album.cover_url.as_deref());
        }
        for playlist in view.playlists.iter().take(10) {
            self.ensure_image(
                &format!("pl-{}", playlist.id),
                playlist.cover_url.as_deref(),
            );
        }
        for artist in view.related.iter().take(10) {
            self.ensure_image(&format!("ar-{}", artist.id), artist.image_url.as_deref());
        }
        let local: Vec<Track> = {
            let key = view
                .name
                .split(',')
                .next()
                .unwrap_or(&view.name)
                .trim()
                .to_lowercase();
            self.library_tracks
                .iter()
                .filter(|t| t.artist.to_lowercase().contains(&key))
                .cloned()
                .collect()
        };

        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        let mut open_artist: Option<String> = None;
        let mut open_album: Option<String> = None;
        let mut open_playlist: Option<String> = None;
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut radio = false;
        let mut toggle_follow = false;
        let following = self.settings.followed_artists.iter().any(|id| *id == view.id);

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("artist-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let header_h = if width < 640.0 { 200.0 } else { 168.0 };
                    let (header, _) =
                        ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                    let art_size = if width < 640.0 { 96.0 } else { 148.0 };
                    let art = Rect::from_min_size(
                        Pos2::new(header.left() + 2.0, header.top() + 4.0),
                        Vec2::splat(art_size),
                    );
                    paint::paint_cover(
                        &p,
                        art,
                        covers.get(&format!("ar-{}", view.id)),
                        theme,
                        Icon::Music,
                    );
                    let info_x = art.right() + 18.0;
                    let info_w = (header.right() - info_x - 4.0).max(120.0);
                    let mut y = header.top() + 6.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.name, info_w, 24.0, Weight::SemiBold),
                        24.0,
                        Weight::SemiBold,
                        theme.text,
                    );
                    y += 32.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        tr("ARTISTA"),
                        8.5,
                        Weight::SemiBold,
                        theme.accent,
                    );
                    if let Some(listeners) = view.listeners {
                        text(
                            &p,
                            Pos2::new(info_x + 58.0, y),
                            crate::tr_fmt!("{} ouvintes mensais", "{} monthly listeners", "{} oyentes mensuales", human_count(listeners)),
                            10.5,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    }
                    y += 16.0;
                    if !view.description.is_empty() {
                        let summary: String = view.description.chars().take(260).collect();
                        let galley =
                            p.layout(summary, font(11.5, Weight::Regular), theme.text_dim, info_w);
                        let h = galley.size().y.min(52.0);
                        p.with_clip_rect(Rect::from_min_size(
                            Pos2::new(info_x, y),
                            Vec2::new(info_w, h),
                        ))
                        .galley(
                            Pos2::new(info_x, y),
                            galley,
                            theme.text_dim,
                        );
                        y += h + 8.0;
                    }
                    if view.radio_id.is_some() && y + 30.0 < header.bottom() {
                        let btn = Rect::from_min_size(Pos2::new(info_x, y), Vec2::new(148.0, 30.0));
                        if button(ui, btn, tr("Rádio do artista"), ButtonKind::Primary, theme).clicked()
                        {
                            radio = true;
                        }
                        if !view.top_tracks.is_empty() {
                            let btn = Rect::from_min_size(
                                Pos2::new(btn.right() + 8.0, y),
                                Vec2::new(112.0, 30.0),
                            );
                            if button(ui, btn, tr("Tocar tudo"), ButtonKind::Outline, theme).clicked() {
                                play = Some((view.top_tracks.clone(), 0, Page::Artist));
                            }
                        }
                    }
                    // Seguir o artista: a escrita vai para a conta, o botão muda na hora.
                    if y + 30.0 < header.bottom() {
                        let x = if view.radio_id.is_some() {
                            info_x + 276.0
                        } else {
                            info_x
                        };
                        if x + 124.0 <= header.right() {
                            let btn = Rect::from_min_size(
                                Pos2::new(x, y),
                                Vec2::new(124.0, 30.0),
                            );
                            let label = if following {
                                tr("Seguindo ✓")
                            } else {
                                tr("Seguir artista")
                            };
                            if button(ui, btn, label, ButtonKind::Outline, theme).clicked() {
                                toggle_follow = true;
                            }
                        }
                    }
                    ui.add_space(8.0);

                    if !view.top_tracks.is_empty() {
                        paint::paint_section_title(ui, width, tr("MÚSICAS POPULARES"), theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &view.top_tracks,
                            covers,
                            &mut cover_reqs,
                            theme,
                            "artist-top",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((view.top_tracks.clone(), i, Page::Artist));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((view.top_tracks.clone(), ci, cpos));
                        }
                        ui.add_space(8.0);
                    }

                    if !view.albums.is_empty() {
                        paint::paint_section_title(ui, width, tr("ÁLBUNS E EPs"), theme);
                        let cards = album_cards(&view.albums);
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-albums")
                        {
                            open_album = Some(view.albums[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !view.singles.is_empty() {
                        paint::paint_section_title(ui, width, tr("SINGLES"), theme);
                        let cards = album_cards(&view.singles);
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-singles")
                        {
                            open_album = Some(view.singles[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !view.playlists.is_empty() {
                        paint::paint_section_title(ui, width, tr("PLAYLISTS COM O ARTISTA"), theme);
                        let cards: Vec<(String, String, String)> = view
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
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-lists")
                        {
                            open_playlist = Some(view.playlists[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !view.related.is_empty() {
                        paint::paint_section_title(ui, width, tr("ARTISTAS RELACIONADOS"), theme);
                        let cards: Vec<(String, String, String)> = view
                            .related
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
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-related")
                        {
                            open_artist = Some(view.related[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !local.is_empty() {
                        paint::paint_section_title(ui, width, tr("NA SUA BIBLIOTECA"), theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &local,
                            covers,
                            &mut cover_reqs,
                            theme,
                            "artist-local",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((local.clone(), i, Page::Artist));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((local.clone(), ci, cpos));
                        }
                    }
                    ui.add_space(14.0);
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if toggle_follow {
            let channel_id = view.id.clone();
            let follow = !following;
            if follow {
                self.settings.followed_artists.push(channel_id.clone());
            } else {
                self.settings.followed_artists.retain(|id| *id != channel_id);
            }
            crate::storage::save_settings(&self.settings);
            self.yt.send(YtCommand::FollowArtist {
                channel_id,
                follow,
            });
            self.set_status(if follow {
                tr("Seguindo artista na sua conta…")
            } else {
                tr("Deixando de seguir o artista…")
            });
        }
        if radio {
            if let Some(id) = view.radio_id.clone() {
                self.yt_loading = true;
                self.yt.send(YtCommand::ArtistRadio(id));
            }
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

    pub(super) fn draw_album(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let view = match &self.album_view {
            LoadState::Ready(view) => view.clone(),
            LoadState::Failed(err) => {
                paint::paint_page_message(ui, screen, top, err, theme);
                return;
            }
            _ => {
                paint::paint_page_message(ui, screen, top, tr("Carregando álbum…"), theme);
                return;
            }
        };

        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        let cache_id = format!("ab-{}", view.id);
        self.ensure_image(&cache_id, view.cover_url.as_deref());
        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        let mut open_artist: Option<String> = None;
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut play_all = false;
        let mut toggle_save = false;
        let album_saved = view
            .playlist_id
            .as_ref()
            .map(|id| self.settings.saved_collections.iter().any(|s| s == id))
            .unwrap_or(false);

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("album-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let header_h = if width < 640.0 { 200.0 } else { 168.0 };
                    let (header, _) =
                        ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                    let art_size = if width < 640.0 { 96.0 } else { 148.0 };
                    let art = Rect::from_min_size(
                        Pos2::new(header.left() + 2.0, header.top() + 4.0),
                        Vec2::splat(art_size),
                    );
                    paint::paint_cover(&p, art, covers.get(&cache_id), theme, Icon::Music);
                    let info_x = art.right() + 18.0;
                    let info_w = (header.right() - info_x - 4.0).max(120.0);
                    let mut y = header.top() + 6.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.name, info_w, 24.0, Weight::SemiBold),
                        24.0,
                        Weight::SemiBold,
                        theme.text,
                    );
                    y += 32.0;
                    let artist_rect = Rect::from_min_size(
                        Pos2::new(info_x, y - 2.0),
                        Vec2::new(info_w.min(320.0), 20.0),
                    );
                    let artist_resp = ui
                        .interact(
                            artist_rect,
                            ui.scope_id().with("album-artist"),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.artist, info_w, 13.0, Weight::Medium),
                        13.0,
                        Weight::Medium,
                        if artist_resp.hovered() {
                            theme.accent
                        } else {
                            theme.text_dim
                        },
                    );
                    if artist_resp.clicked() {
                        if let Some(id) = view.artist_id.clone() {
                            open_artist = Some(id);
                        }
                    }
                    y += 22.0;
                    let meta = match view.year {
                        Some(year) => crate::tr_fmt!(
                            "{} · {} faixas · {}", "{} · {} tracks · {}", "{} · {} pistas · {}",
                            year,
                            view.tracks.len(),
                            fmt_duration(view.duration())
                        ),
                        None => crate::tr_fmt!(
                            "{} faixas · {}", "{} tracks · {}", "{} pistas · {}",
                            view.tracks.len(),
                            fmt_duration(view.duration())
                        ),
                    };
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &meta, info_w, 10.5, Weight::Regular),
                        10.5,
                        Weight::Regular,
                        theme.text_faint,
                    );
                    y += 24.0;
                    if !view.tracks.is_empty() {
                        let btn = Rect::from_min_size(Pos2::new(info_x, y), Vec2::new(128.0, 30.0));
                        if button(ui, btn, tr("Tocar álbum"), ButtonKind::Primary, theme).clicked() {
                            play_all = true;
                        }
                        if view.playlist_id.is_some() {
                            let btn = Rect::from_min_size(
                                Pos2::new(info_x + 136.0, y),
                                Vec2::new(112.0, 30.0),
                            );
                            let label = if album_saved { tr("Salvo ✓") } else { tr("Salvar") };
                            if button(ui, btn, label, ButtonKind::Outline, theme).clicked() {
                                toggle_save = true;
                            }
                        }
                    }
                    ui.add_space(8.0);
                    paint::paint_section_title(ui, width, tr("FAIXAS"), theme);
                    let hit = paint_track_list(
                        ui,
                        width,
                        &view.tracks,
                        covers,
                        &mut cover_reqs,
                        theme,
                        "album-tracks",
                        now_id.as_deref(),
                    );
                    if let Some(i) = hit.clicked {
                        play = Some((view.tracks.clone(), i, Page::Album));
                    }
                    if let Some((ci, cpos)) = hit.ctx {
                        ctx_req = Some((view.tracks.clone(), ci, cpos));
                    }
                    ui.add_space(14.0);
                });
        });

        if let Some(id) = open_artist {
            self.open_artist(id);
        }
        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if toggle_save {
            if let Some(id) = view.playlist_id.clone() {
                let saved = self.settings.saved_collections.iter().any(|s| *s == id);
                if saved {
                    self.settings.saved_collections.retain(|s| *s != id);
                } else {
                    self.settings.saved_collections.push(id.clone());
                }
                crate::storage::save_settings(&self.settings);
                self.yt.send(YtCommand::SaveCollection {
                    playlist_id: id,
                    saved: !saved,
                });
                self.set_status(if saved {
                    tr("Álbum removido da biblioteca")
                } else {
                    tr("Álbum salvo na biblioteca")
                });
            }
        }
        if play_all {
            self.play_queue(view.tracks.clone(), 0, Page::Album);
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

    pub(super) fn draw_playlist(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let view = match &self.playlist_view {
            LoadState::Ready(view) => view.clone(),
            LoadState::Failed(err) => {
                paint::paint_page_message(ui, screen, top, err, theme);
                return;
            }
            _ => {
                paint::paint_page_message(ui, screen, top, tr("Carregando playlist…"), theme);
                return;
            }
        };

        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        let cache_id = format!("pl-{}", view.id);
        self.ensure_image(&cache_id, view.cover_url.as_deref());
        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut play_all = false;
        let mut toggle_save = false;
        let playlist_saved = self.settings.saved_collections.iter().any(|s| *s == view.id);

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("playlist-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let header_h = if width < 640.0 { 210.0 } else { 172.0 };
                    let (header, _) =
                        ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                    let art_size = if width < 640.0 { 96.0 } else { 148.0 };
                    let art = Rect::from_min_size(
                        Pos2::new(header.left() + 2.0, header.top() + 4.0),
                        Vec2::splat(art_size),
                    );
                    paint::paint_cover(&p, art, covers.get(&cache_id), theme, Icon::Music);
                    let info_x = art.right() + 18.0;
                    let info_w = (header.right() - info_x - 4.0).max(120.0);
                    let mut y = header.top() + 6.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.name, info_w, 23.0, Weight::SemiBold),
                        23.0,
                        Weight::SemiBold,
                        theme.text,
                    );
                    y += 32.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(
                            &p,
                            &crate::tr_fmt!("Playlist · {} · {} faixas", "Playlist · {} · {} tracks", "Playlist · {} · {} pistas", view.author, view.tracks.len()),
                            info_w,
                            10.5,
                            Weight::Regular,
                        ),
                        10.5,
                        Weight::Regular,
                        theme.text_faint,
                    );
                    y += 20.0;
                    if !view.description.is_empty() {
                        let summary: String = view.description.chars().take(200).collect();
                        let galley =
                            p.layout(summary, font(11.0, Weight::Regular), theme.text_dim, info_w);
                        let h = galley.size().y.min(40.0);
                        p.with_clip_rect(Rect::from_min_size(
                            Pos2::new(info_x, y),
                            Vec2::new(info_w, h),
                        ))
                        .galley(
                            Pos2::new(info_x, y),
                            galley,
                            theme.text_dim,
                        );
                        y += h + 6.0;
                    }
                    if !view.tracks.is_empty() && y + 30.0 < header.bottom() {
                        let btn = Rect::from_min_size(Pos2::new(info_x, y), Vec2::new(136.0, 30.0));
                        if button(ui, btn, tr("Tocar playlist"), ButtonKind::Primary, theme).clicked() {
                            play_all = true;
                        }
                        let btn = Rect::from_min_size(
                            Pos2::new(info_x + 144.0, y),
                            Vec2::new(112.0, 30.0),
                        );
                        let label = if playlist_saved { tr("Salvo ✓") } else { tr("Salvar") };
                        if button(ui, btn, label, ButtonKind::Outline, theme).clicked() {
                            toggle_save = true;
                        }
                    }
                    ui.add_space(8.0);
                    paint::paint_section_title(ui, width, tr("FAIXAS"), theme);
                    let hit = paint_track_list(
                        ui,
                        width,
                        &view.tracks,
                        covers,
                        &mut cover_reqs,
                        theme,
                        "playlist-tracks",
                        now_id.as_deref(),
                    );
                    if let Some(i) = hit.clicked {
                        play = Some((view.tracks.clone(), i, Page::Playlist));
                    }
                    if let Some((ci, cpos)) = hit.ctx {
                        ctx_req = Some((view.tracks.clone(), ci, cpos));
                    }
                    ui.add_space(14.0);
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if toggle_save {
            let saved = self.settings.saved_collections.iter().any(|s| *s == view.id);
            if saved {
                self.settings.saved_collections.retain(|s| *s != view.id);
            } else {
                self.settings.saved_collections.push(view.id.clone());
            }
            crate::storage::save_settings(&self.settings);
            self.yt.send(YtCommand::SaveCollection {
                playlist_id: view.id.clone(),
                saved: !saved,
            });
            self.set_status(if saved {
                tr("Playlist removida da biblioteca")
            } else {
                tr("Playlist salva na biblioteca")
            });
        }
        if play_all {
            self.play_queue(view.tracks.clone(), 0, Page::Playlist);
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
