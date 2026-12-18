//! Página inicial.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    /// Painel inicial: acesso rápido, tocadas recentemente, mixes e novidades
    /// da biblioteca local.
    pub(super) fn draw_home(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        top: f32,
        height: f32,
        theme: &Theme,
        right_inset: f32,
    ) {
        enum Action {
            Page(Page),
            Play(Track),
            Queue(Vec<Track>, usize, Page),
            Shuffle(Vec<Track>, Page),
            OpenArtist(Track),
            Search(String),
        }
        struct Quick {
            title: String,
            sub: String,
            color: Color32,
            cover: Option<String>,
            fallback: Icon,
            action: Action,
        }

        let left = screen.left() + CONTENT_X;
        let right = screen.right() - RIGHT_PAD - right_inset;
        let width = (right - left).max(320.0);

        // Só as capas que cabem na largura: nada de vazar para fora do cartão.
        let card_w = 118.0;
        // Mostra várias capas; as que não cabem ficam para a rolagem
        // horizontal (arrastar com o mouse).
        let recent: Vec<Track> = self
            .history_tracks
            .iter()
            .take(40)
            .cloned()
            .collect();
        let newest: Vec<Track> = self.recent_added.iter().take(5).cloned().collect();
        let mut warm = recent.clone();
        warm.extend(newest.iter().cloned());
        for track in &warm {
            self.ensure_cover(track);
        }

        let dynamic_colors = self.settings.dynamic_colors;
        let cover_color = |id: &Option<String>| -> Color32 {
            if !dynamic_colors {
                return theme.accent;
            }
            id.as_ref()
                .and_then(|id| self.covers.get(id))
                .map(|c| c.color)
                .unwrap_or(theme.accent)
        };

        let mut quicks: Vec<Quick> = Vec::new();
        let album_seed = self
            .local_history
            .iter()
            .find(|t| t.source == TrackSource::Local && !t.album.is_empty())
            .cloned()
            .or_else(|| {
                self.library_tracks
                    .iter()
                    .find(|t| !t.album.is_empty())
                    .cloned()
            });
        let mut album_tracks: Vec<Track> = Vec::new();
        let album_cover = album_seed.as_ref().map(|t| t.id.clone());
        let (album_title, album_sub) = if let Some(seed) = &album_seed {
            album_tracks = self
                .library_tracks
                .iter()
                .filter(|t| t.album == seed.album && t.artist == seed.artist)
                .cloned()
                .collect();
            (seed.album.clone(), seed.artist.clone())
        } else {
            (tr("Álbum local").to_string(), tr("Nenhum álbum ainda").to_string())
        };
        quicks.push(Quick {
            title: album_title,
            sub: album_sub,
            color: cover_color(&album_cover),
            cover: album_cover,
            fallback: Icon::Music,
            action: if album_tracks.is_empty() {
                Action::Page(Page::Local)
            } else {
                Action::Queue(album_tracks, 0, Page::Local)
            },
        });

        let yt_cover = self.home_tracks.first().map(|t| t.id.clone());
        quicks.push(Quick {
            title: tr("Seu mix do YouTube").into(),
            sub: if self.home_tracks.is_empty() {
                tr("Conecte sua conta").into()
            } else {
                tr("Para você").into()
            },
            color: cover_color(&yt_cover),
            cover: yt_cover,
            fallback: Icon::Youtube,
            action: if self.home_tracks.is_empty() {
                Action::Page(Page::Home)
            } else {
                Action::Queue(self.home_tracks.clone(), 0, Page::Home)
            },
        });

        let continue_with = self.playback.track.clone();
        let continue_cover = continue_with.as_ref().map(|t| t.id.clone());
        quicks.push(Quick {
            title: continue_with
                .as_ref()
                .map(|t| t.title.clone())
                .unwrap_or_else(|| tr("Continuar ouvindo").into()),
            sub: continue_with
                .as_ref()
                .map(|t| t.artist.clone())
                .unwrap_or_else(|| tr("Histórico").into()),
            color: cover_color(&continue_cover),
            cover: continue_cover,
            fallback: Icon::Play,
            action: continue_with
                .map(Action::Play)
                .unwrap_or(Action::Page(Page::History)),
        });

        let shuffle_cover = self.library_tracks.last().map(|t| t.id.clone());
        quicks.push(Quick {
            title: tr("Biblioteca no aleatório").into(),
            sub: if self.library_tracks.is_empty() {
                tr("Nenhuma faixa local").into()
            } else {
                crate::tr_fmt!("{} faixas", "{} tracks", "{} pistas", self.library_tracks.len())
            },
            color: cover_color(&shuffle_cover),
            cover: shuffle_cover,
            fallback: Icon::Shuffle,
            action: Action::Shuffle(self.library_tracks.clone(), Page::Local),
        });
        let rediscover_cover = self.liked_tracks.last().map(|t| t.id.clone());
        quicks.push(Quick {
            title: tr("Redescobrir curtidas").into(),
            sub: if self.liked_tracks.is_empty() {
                tr("Curta faixas para ver aqui").into()
            } else {
                tr("Suas curtidas, embaralhadas").into()
            },
            color: cover_color(&rediscover_cover),
            cover: rediscover_cover,
            fallback: Icon::Heart,
            action: Action::Shuffle(self.liked_tracks.clone(), Page::Liked),
        });
        let fav_track = self
            .history_tracks
            .iter()
            .find(|t| !t.artist.is_empty())
            .cloned();
        let fav_cover = fav_track.as_ref().map(|t| t.id.clone());
        quicks.push(Quick {
            title: fav_track
                .as_ref()
                .map(|t| crate::tr_fmt!("Mais de {}", "More from {}", "Más de {}", t.artist.split(',').next().unwrap_or("").trim()))
                .unwrap_or_else(|| tr("Artista em destaque").into()),
            sub: tr("Abrir perfil").into(),
            color: cover_color(&fav_cover),
            cover: fav_cover,
            fallback: Icon::Music,
            action: fav_track
                .map(Action::OpenArtist)
                .unwrap_or(Action::Page(Page::History)),
        });

        let artist = self
            .local_history
            .iter()
            .find(|t| t.source == TrackSource::Local && !t.artist.is_empty())
            .or_else(|| self.library_tracks.iter().find(|t| !t.artist.is_empty()))
            .map(|t| t.artist.clone())
            .unwrap_or_else(|| "Velqor".into());
        let mixes = [
            ("Supermix".to_string(), tr("para você").to_string()),
            (tr("Mix de descobertas").to_string(), tr("novas faixas").to_string()),
            (
                crate::tr_fmt!("Rádio {artist}", "{artist} Radio", "Radio de {artist}"),
                tr("baseada no seu gosto").to_string(),
            ),
        ];

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height));
        let mut action: Option<Action> = None;
        let mut clicked_quick: Option<usize> = None;
        let mut clicked_recent: Option<usize> = None;
        let mut clicked_recent_artist: Option<usize> = None;
        let mut clicked_mix: Option<usize> = None;
        let mut clicked_newest: Option<usize> = None;

        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("home-dash")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let p = &p;
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

                    // 1. Grade de acesso rápido (3 x 2).
                    let cols = if width >= 660.0 {
                        3
                    } else if width >= 430.0 {
                        2
                    } else {
                        1
                    };
                    let gap = 10.0;
                    let cell_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
                    let cell_h = 62.0;
                    let rows = quicks.len().div_ceil(cols);
                    let grid_h = rows as f32 * cell_h + rows.saturating_sub(1) as f32 * gap;
                    let (grid, _) =
                        ui.allocate_exact_size(Vec2::new(width, grid_h), Sense::hover());
                    let mut responses = Vec::with_capacity(quicks.len());
                    for i in 0..quicks.len() {
                        let col = i % cols;
                        let row = i / cols;
                        let rect = Rect::from_min_size(
                            Pos2::new(
                                grid.left() + col as f32 * (cell_w + gap),
                                grid.top() + row as f32 * (cell_h + gap),
                            ),
                            Vec2::new(cell_w, cell_h),
                        );
                        let resp = ui
                            .interact(rect, ui.scope_id().with(("home-quick", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        responses.push(resp);
                    }

                    for (i, item) in quicks.iter().enumerate() {
                        let col = i % cols;
                        let row = i / cols;
                        let rect = Rect::from_min_size(
                            Pos2::new(
                                grid.left() + col as f32 * (cell_w + gap),
                                grid.top() + row as f32 * (cell_h + gap),
                            ),
                            Vec2::new(cell_w, cell_h),
                        );
                        let hovered = responses[i].hovered();
                        let fill = if hovered {
                            mix(theme.panel_hi, item.color, 0.16)
                        } else {
                            Color32::from_black_alpha(112)
                        };
                        p.rect(
                            rect,
                            CornerRadius::same(10),
                            fill,
                            Stroke::new(
                                1.0,
                                if hovered {
                                    alpha(item.color, 80)
                                } else {
                                    alpha(theme.border_soft, 90)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        let thumb = Rect::from_min_size(
                            rect.left_top() + Vec2::splat(8.0),
                            Vec2::splat(cell_h - 16.0),
                        );
                        p.rect(
                            thumb,
                            CornerRadius::same(8),
                            mix(theme.panel, item.color, 0.30),
                            Stroke::NONE,
                            StrokeKind::Inside,
                        );
                        match item.cover.as_ref().and_then(|id| self.covers.get(id)) {
                            Some(cover) => {
                                p.image(cover.texture.id(), thumb, uv, Color32::WHITE);
                            }
                            None => icon(
                                p,
                                thumb.center(),
                                16.0,
                                item.fallback,
                                alpha(Color32::WHITE, 210),
                                1.4,
                            ),
                        }
                        let text_x = thumb.right() + 10.0;
                        let text_w = (rect.right() - text_x - 24.0).max(40.0);
                        text(
                            p,
                            Pos2::new(text_x, rect.top() + 13.0),
                            fit(p, &item.title, text_w, 12.0, Weight::SemiBold),
                            12.0,
                            Weight::SemiBold,
                            theme.text,
                        );
                        text(
                            p,
                            Pos2::new(text_x, rect.top() + 32.0),
                            fit(p, &item.sub, text_w, 9.8, Weight::Regular),
                            9.8,
                            Weight::Regular,
                            theme.text_faint,
                        );
                        if hovered {
                            p.circle_filled(
                                Pos2::new(rect.right() - 18.0, rect.center().y),
                                11.0,
                                alpha(item.color, 70),
                            );
                            icon(
                                p,
                                Pos2::new(rect.right() - 17.0, rect.center().y),
                                10.0,
                                Icon::Play,
                                theme.on_accent,
                                1.6,
                            );
                        }
                        if responses[i].clicked() {
                            clicked_quick = Some(i);
                        }
                    }

                    // 2. Tocadas recentemente.
                    ui.add_space(14.0);
                    let (hdr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
                    text(
                        p,
                        Pos2::new(hdr.left(), hdr.top() + 1.0),
                        tr("TOCADAS RECENTEMENTE"),
                        9.5,
                        Weight::SemiBold,
                        theme.text_dim,
                    );
                    if !recent.is_empty() {
                        let more = Rect::from_min_size(
                            Pos2::new(hdr.right() - 64.0, hdr.top() - 4.0),
                            Vec2::new(64.0, 24.0),
                        );
                        let resp = ui
                            .interact(more, ui.scope_id().with("home-history"), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        text_right(
                            p,
                            Pos2::new(hdr.right(), hdr.top() + 1.0),
                            tr("Ver tudo"),
                            10.0,
                            Weight::Medium,
                            if resp.hovered() {
                                theme.text
                            } else {
                                theme.text_faint
                            },
                        );
                        if resp.clicked() {
                            action = Some(Action::Page(Page::History));
                        }
                    }

                    let card_h = 174.0;
                    if recent.is_empty() {
                        let (empty, _) =
                            ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
                        text(
                            p,
                            Pos2::new(empty.left(), empty.top() + 6.0),
                            tr("Toque algo para começar seu histórico."),
                            11.5,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    } else {
                        let (strip, _) =
                            ui.allocate_exact_size(Vec2::new(width, card_h), Sense::hover());
                        ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("home-recent")
                                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                                .auto_shrink([false, false])
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    // Pincel do próprio scroll: recorta as capas que
                                    // saem da faixa (o de fora não é recortado).
                                    let p = ui.painter().clone();
                                    let p = &p;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        for (i, track) in recent.iter().enumerate() {
                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_h),
                                                Sense::click(),
                                            );
                                            let resp = resp
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            let art = Rect::from_min_size(
                                                rect.left_top(),
                                                Vec2::splat(card_w),
                                            );
                                            p.rect(
                                                art,
                                                CornerRadius::same(10),
                                                mix(theme.panel_hi, theme.accent, 0.16),
                                                Stroke::NONE,
                                                StrokeKind::Inside,
                                            );
                                            match self.covers.get(&track.id) {
                                                Some(cover) => {
                                                    p.image(
                                                        cover.texture.id(),
                                                        art,
                                                        uv,
                                                        Color32::WHITE,
                                                    );
                                                }
                                                None => {
                                                    icon(
                                                        p,
                                                        art.center(),
                                                        30.0,
                                                        Icon::Music,
                                                        theme.text_dim,
                                                        1.4,
                                                    );
                                                }
                                            }
                                            if resp.hovered() {
                                                p.rect_filled(
                                                    art,
                                                    CornerRadius::same(10),
                                                    Color32::from_black_alpha(60),
                                                );
                                                p.circle_filled(
                                                    art.right_bottom() + Vec2::new(-24.0, -24.0),
                                                    19.0,
                                                    theme.accent,
                                                );
                                                icon(
                                                    p,
                                                    art.right_bottom() + Vec2::new(-24.0, -24.0),
                                                    14.0,
                                                    Icon::Play,
                                                    theme.on_accent,
                                                    1.8,
                                                );
                                            }
                                            // Selo de origem no canto da capa.
                                            let badge = Rect::from_min_size(
                                                art.left_top() + Vec2::splat(7.0),
                                                Vec2::splat(22.0),
                                            );
                                            match track.source {
                                                TrackSource::Local => {
                                                    p.rect_filled(
                                                        badge,
                                                        CornerRadius::same(6),
                                                        Color32::from_black_alpha(160),
                                                    );
                                                    icon(
                                                        p,
                                                        badge.center(),
                                                        11.0,
                                                        Icon::Folder,
                                                        alpha(Color32::WHITE, 230),
                                                        1.3,
                                                    );
                                                }
                                                TrackSource::YouTube => {
                                                    let yt = Rect::from_min_size(
                                                        art.left_top() + Vec2::splat(7.0),
                                                        Vec2::new(26.0, 18.0),
                                                    );
                                                    p.rect_filled(
                                                        yt,
                                                        CornerRadius::same(5),
                                                        Color32::from_rgb(238, 62, 62),
                                                    );
                                                    text_center(
                                                        p,
                                                        yt.center(),
                                                        "YT",
                                                        8.5,
                                                        Weight::Bold,
                                                        Color32::WHITE,
                                                    );
                                                }
                                            }
                                            text(
                                                p,
                                                Pos2::new(rect.left(), rect.top() + card_w + 6.0),
                                                fit(
                                                    p,
                                                    &track.title,
                                                    card_w - 2.0,
                                                    12.0,
                                                    Weight::Medium,
                                                ),
                                                12.0,
                                                Weight::Medium,
                                                if resp.hovered() {
                                                    theme.text
                                                } else {
                                                    theme.text
                                                },
                                            );
                                            text(
                                                p,
                                                Pos2::new(rect.left(), rect.top() + card_w + 21.0),
                                                fit(
                                                    p,
                                                    &track.artist,
                                                    card_w - 2.0,
                                                    10.5,
                                                    Weight::Regular,
                                                ),
                                                10.5,
                                                Weight::Regular,
                                                theme.text_faint,
                                            );
                                            let artist_w = p
                                                .layout_no_wrap(
                                                    fit(
                                                        p,
                                                        &track.artist,
                                                        card_w - 2.0,
                                                        10.5,
                                                        Weight::Regular,
                                                    ),
                                                    font(10.5, Weight::Regular),
                                                    theme.text_faint,
                                                )
                                                .size()
                                                .x;
                                            let artist_hit = ui
                                                .interact(
                                                    Rect::from_min_size(
                                                        Pos2::new(rect.left(), rect.top() + card_w + 19.0),
                                                        Vec2::new(artist_w.max(16.0), 16.0),
                                                    ),
                                                    ui.scope_id().with(("home-recent-artist", i)),
                                                    Sense::click(),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            if artist_hit.hovered() {
                                                text(
                                                    p,
                                                    Pos2::new(rect.left(), rect.top() + card_w + 21.0),
                                                    fit(
                                                        p,
                                                        &track.artist,
                                                        card_w - 2.0,
                                                        10.5,
                                                        Weight::Regular,
                                                    ),
                                                    10.5,
                                                    Weight::Regular,
                                                    theme.accent,
                                                );
                                            }
                                            if artist_hit.clicked() {
                                                clicked_recent_artist = Some(i);
                                            } else if resp.clicked() {
                                                clicked_recent = Some(i);
                                            }
                                        }
                                    });
                                });
                        });
                    }

                    // 3. Feito para você / mixes do YouTube Music.
                    ui.add_space(22.0);
                    let (mhdr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
                    text(
                        p,
                        Pos2::new(mhdr.left(), mhdr.top() + 1.0),
                        tr("FEITO PARA VOCÊ"),
                        9.5,
                        Weight::SemiBold,
                        theme.text_dim,
                    );
                    let mix_gap = 12.0;
                    let mix_w = (width - mix_gap * 2.0) / 3.0;
                    let mix_h = (mix_w * 0.74).clamp(128.0, 196.0);
                    let (mrow, _) = ui.allocate_exact_size(Vec2::new(width, mix_h), Sense::hover());
                    for (i, (name, tag)) in mixes.iter().enumerate() {
                        let rect = Rect::from_min_size(
                            Pos2::new(mrow.left() + i as f32 * (mix_w + mix_gap), mrow.top()),
                            Vec2::new(mix_w, mix_h),
                        );
                        let resp = ui
                            .interact(rect, ui.scope_id().with(("home-mix", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        // Cartões na mesma família de cor do painel: matiz do
                        // destaque com um desvio pequeno por cartão, em vez de
                        // um tom aleatório que briga com o resto da tela.
                        let (hue, _, _) = ui::rgb_to_hsv(self.shell.tint);
                        let turn = [0.0, 0.07, -0.07][i % 3];
                        let c1 = ui::rgb(ui::hsv_to_rgb(
                            hue + turn,
                            0.52,
                            if resp.hovered() { 0.66 } else { 0.54 },
                        ));
                        let c2 = mix(c1, theme.bg, 0.58);
                        ui::gradient(p, rect, c1, c2);
                        p.rect(
                            rect,
                            CornerRadius::same(10),
                            Color32::TRANSPARENT,
                            Stroke::new(
                                1.0,
                                alpha(Color32::WHITE, if resp.hovered() { 34 } else { 14 }),
                            ),
                            StrokeKind::Inside,
                        );
                        let shade = Rect::from_min_max(
                            Pos2::new(rect.left(), rect.bottom() - mix_h * 0.62),
                            rect.right_bottom(),
                        );
                        let clipped = p.with_clip_rect(rect.intersect(p.clip_rect()));
                        ui::gradient(
                            &clipped,
                            shade,
                            Color32::TRANSPARENT,
                            Color32::from_black_alpha(150),
                        );
                        text(
                            p,
                            Pos2::new(rect.left() + 10.0, rect.top() + 8.0),
                            "YT MUSIC",
                            8.0,
                            Weight::SemiBold,
                            alpha(Color32::WHITE, 200),
                        );
                        let galley = p.layout(
                            name.clone(),
                            font(17.0, Weight::SemiBold),
                            Color32::WHITE,
                            mix_w - 20.0,
                        );
                        p.galley(
                            Pos2::new(rect.left() + 12.0, rect.bottom() - galley.size().y - 27.0),
                            galley,
                            Color32::WHITE,
                        );
                        text(
                            p,
                            Pos2::new(rect.left() + 12.0, rect.bottom() - 19.0),
                            fit(p, tag, mix_w - 24.0, 9.0, Weight::Regular),
                            9.0,
                            Weight::Regular,
                            alpha(Color32::WHITE, 190),
                        );
                        if resp.clicked() {
                            clicked_mix = Some(i);
                        }
                    }

                    // 4. Novidades da biblioteca local.
                    ui.add_space(22.0);
                    let (lhdr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
                    text(
                        p,
                        Pos2::new(lhdr.left(), lhdr.top() + 1.0),
                        tr("ADICIONADOS RECENTEMENTE"),
                        9.5,
                        Weight::SemiBold,
                        theme.text_dim,
                    );
                    let more = Rect::from_min_size(
                        Pos2::new(lhdr.right() - 84.0, lhdr.top() - 4.0),
                        Vec2::new(84.0, 24.0),
                    );
                    let resp = ui
                        .interact(more, ui.scope_id().with("home-local"), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    text_right(
                        p,
                        Pos2::new(lhdr.right(), lhdr.top() + 1.0),
                        tr("Ver biblioteca"),
                        10.0,
                        Weight::Medium,
                        if resp.hovered() {
                            theme.text
                        } else {
                            theme.text_faint
                        },
                    );
                    if resp.clicked() {
                        action = Some(Action::Page(Page::Local));
                    }

                    if newest.is_empty() {
                        let (empty, _) =
                            ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
                        text(
                            p,
                            Pos2::new(empty.left(), empty.top() + 4.0),
                            tr("Nenhum arquivo local encontrado."),
                            11.0,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    } else {
                        for (i, track) in newest.iter().enumerate() {
                            let (row, resp) =
                                ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let bg = Rect::from_min_max(
                                Pos2::new(row.left(), row.top() + 1.0),
                                Pos2::new(row.right(), row.bottom() - 1.0),
                            );
                            p.rect_filled(
                                bg,
                                CornerRadius::same(8),
                                if resp.hovered() {
                                    Color32::from_white_alpha(14)
                                } else {
                                    Color32::from_black_alpha(70)
                                },
                            );
                            let art = Rect::from_center_size(
                                Pos2::new(row.left() + 17.0, row.center().y),
                                Vec2::splat(30.0),
                            );
                            p.rect_filled(
                                art,
                                CornerRadius::same(7),
                                mix(theme.panel, theme.accent, 0.10),
                            );
                            match self.covers.get(&track.id) {
                                Some(cover) => {
                                    p.image(cover.texture.id(), art, uv, Color32::WHITE);
                                }
                                None => {
                                    icon(p, art.center(), 13.0, Icon::Music, theme.text_faint, 1.3)
                                }
                            }
                            let right_block = 128.0;
                            let text_w = (width - 46.0 - right_block).max(80.0);
                            text(
                                p,
                                Pos2::new(row.left() + 40.0, row.center().y - 9.0),
                                fit(p, &track.title, text_w, 11.5, Weight::Medium),
                                11.5,
                                Weight::Medium,
                                theme.text,
                            );
                            text(
                                p,
                                Pos2::new(row.left() + 40.0, row.center().y + 5.0),
                                fit(
                                    p,
                                    &format!("{} · {}", track.artist, track.album),
                                    text_w,
                                    9.5,
                                    Weight::Regular,
                                ),
                                9.5,
                                Weight::Regular,
                                theme.text_dim,
                            );
                            text_right(
                                p,
                                Pos2::new(row.right() - 8.0, row.center().y - 6.0),
                                fmt_track_time(track.duration),
                                10.0,
                                Weight::Regular,
                                theme.text_dim,
                            );
                            if !track.format.is_empty() {
                                let gw =
                                    p.layout_no_wrap(
                                        track.format.clone(),
                                        font(9.5, Weight::Medium),
                                        theme.text_dim,
                                    )
                                    .size()
                                    .x + 16.0;
                                pill(
                                    p,
                                    Pos2::new(row.right() - 58.0 - gw, row.center().y - 10.5),
                                    &track.format,
                                    theme,
                                );
                            }
                            if resp.clicked() {
                                clicked_newest = Some(i);
                            }
                        }
                    }
                    ui.add_space(6.0);
                });
        });

        if let Some(i) = clicked_quick {
            action = Some(quicks.remove(i).action);
        }
        if let Some(i) = clicked_recent {
            action = recent.get(i).cloned().map(Action::Play);
        }
        if let Some(i) = clicked_recent_artist {
            action = recent.get(i).cloned().map(Action::OpenArtist);
        }
        if let Some(i) = clicked_newest {
            action = newest.get(i).cloned().map(Action::Play);
        }
        if let Some(i) = clicked_mix {
            action = match i {
                0 if !self.home_tracks.is_empty() => {
                    self.shuffle = true;
                    self.rng = self
                        .rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let index = ((self.rng >> 33) as usize) % self.home_tracks.len();
                    Some(Action::Queue(self.home_tracks.clone(), index, Page::Home))
                }
                0 => Some(Action::Search("supermix".into())),
                1 => Some(Action::Search("novidades música".into())),
                _ => Some(Action::Search(format!("{artist} rádio"))),
            };
        }

        match action {
            Some(Action::Page(page)) => self.set_page(page),
            Some(Action::Play(track)) => self.play_track_now(track),
            Some(Action::Queue(list, index, page)) => {
                if list.is_empty() {
                    self.set_status(tr("Nada para tocar aqui ainda"));
                } else {
                    self.play_queue(list, index, page);
                }
            }
            Some(Action::Shuffle(list, page)) => {
                if list.is_empty() {
                    self.set_status(tr("Nada para tocar aqui ainda"));
                } else {
                    self.shuffle = true;
                    self.rng = self
                        .rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let index = ((self.rng >> 33) as usize) % list.len();
                    self.play_queue(list, index, page);
                }
            }
            Some(Action::OpenArtist(track)) => self.open_artist_of(&track),
            Some(Action::Search(query)) => self.submit_search(query),
            None => {}
        }
    }
}
