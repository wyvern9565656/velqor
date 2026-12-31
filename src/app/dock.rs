//! Dock: fila, letras e comentários.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    /// Painel lateral do Início: fila, letra e comentários da faixa atual.
    pub(super) fn draw_dock(&mut self, ui: &mut Ui, rect: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        self.paint_shell(p, rect, crate::ui::cr(14), theme);

        // Abas.
        let tabs = [
            (Dock::Queue, tr("Fila")),
            (Dock::Lyrics, tr("Letra")),
            (Dock::Comments, tr("Comentários")),
        ];
        let mut tab_x = rect.left() + 16.0;
        let mut underline: Option<(f32, f32)> = None;
        for (dock, label) in tabs {
            let w = p
                .layout_no_wrap(label.to_string(), font(10.5, Weight::Medium), theme.text)
                .size()
                .x;
            let tab = Rect::from_min_size(Pos2::new(tab_x, rect.top() + 14.0), Vec2::new(w, 15.0));
            let resp = ui
                .interact(
                    tab.expand2(Vec2::new(7.0, 6.0)),
                    ui.scope_id().with(("dock-tab", label)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = self.dock == dock;
            text(
                p,
                tab.left_top(),
                label,
                10.5,
                if active {
                    Weight::SemiBold
                } else {
                    Weight::Medium
                },
                if active { theme.text } else { theme.text_faint },
            );
            if active {
                underline = Some((tab.left(), tab.right()));
            }
            if resp.clicked() {
                self.dock = dock;
            }
            tab_x += w + 24.0;
        }
        if let Some((x0, x1)) = underline {
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x0, rect.top() + 32.0),
                    Pos2::new(x1, rect.top() + 34.0),
                ),
                crate::ui::cr(1),
                theme.accent,
            );
        }
        p.hline(
            (rect.left() + 16.0)..=(rect.right() - 16.0),
            rect.top() + 34.0,
            Stroke::new(1.0, alpha(theme.border_soft, 160)),
        );

        let inner = Rect::from_min_max(
            Pos2::new(rect.left() + 16.0, rect.top() + 46.0),
            Pos2::new(rect.right() - 16.0, rect.bottom() - 12.0),
        );
        let width = inner.width().max(80.0);

        match self.dock {
            Dock::Queue => {
                if self.tracks.is_empty() && self.history_tracks.is_empty() {
                    text(
                        p,
                        inner.left_top(),
                        tr("A fila está vazia. Abra um álbum ou toque algo."),
                        11.5,
                        Weight::Regular,
                        theme.text_faint,
                    );
                    return;
                }
                // Fila real (reordenável) ou, sem fila, o histórico recente.
                // A fila não é clonada inteira a cada quadro: `show_rows` só
                // entrega as linhas visíveis e cada uma busca sua faixa.
                let from_tracks = !self.tracks.is_empty();
                let queue: Vec<Track> = if from_tracks {
                    Vec::new()
                } else {
                    self.history_tracks.iter().take(60).cloned().collect()
                };
                let total = if from_tracks { self.tracks.len() } else { queue.len() };
                let mut play: Option<usize> = None;
                let mut remove: Option<usize> = None;
                let mut ctx_req: Option<(usize, Pos2)> = None;
                let mut drag_from = self.queue_drag;
                let mut drag_to = self.queue_drop;
                let mut drop_move: Option<(usize, usize)> = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.set_width(width);
                    // Pinta com o recorte do scroll: nada vaza para
                    // fora do painel nem por cima do player.
                    let p = ui.painter().clone();
                    let p = &p;
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let (cap, _) =
                        ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
                    text(
                        p,
                        cap.left_top(),
                        if from_tracks {
                            crate::tr_fmt!("{total} na fila · arraste para reordenar", "{total} in queue · drag to reorder", "{total} en la cola · arrastra para reordenar")
                        } else {
                            crate::tr_fmt!("{total} tocadas recentemente", "{total} recently played", "{total} reproducidas recientemente")
                        },
                        9.0,
                        Weight::SemiBold,
                        theme.text_faint,
                    );
                    egui::ScrollArea::vertical()
                        .id_salt("dock-queue")
                        .auto_shrink([false, false])
                        .show_rows(ui, 44.0, total, |ui, row_range| {
                    for i in row_range {
                                let track = if from_tracks {
                                    match self.tracks.get(i) {
                                        Some(track) => track.clone(),
                                        None => continue,
                                    }
                                } else {
                                    match queue.get(i) {
                                        Some(track) => track.clone(),
                                        None => continue,
                                    }
                                };
                                let track = &track;
                                let (row, resp) = ui.allocate_exact_size(
                                    Vec2::new(width, 44.0),
                                    Sense::click_and_drag(),
                                );
                                self.ensure_cover(track);
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                let playing = self
                                    .playback
                                    .track
                                    .as_ref()
                                    .map(|now| now.id == track.id)
                                    .unwrap_or(false);
                                if from_tracks && drag_from.is_some() && drag_from != Some(i) {
                                    if ui.rect_contains_pointer(row) {
                                        drag_to = Some(i);
                                    }
                                }
                                let bg = Rect::from_min_max(
                                    Pos2::new(row.left(), row.top() + 1.0),
                                    Pos2::new(row.right(), row.bottom() - 1.0),
                                );
                                let dragged = from_tracks && drag_from == Some(i);
                                p.rect_filled(
                                    bg,
                                    crate::ui::cr(8),
                                    if dragged {
                                        alpha(theme.accent, 34)
                                    } else if playing {
                                        alpha(theme.accent, 26)
                                    } else if resp.hovered() {
                                        Color32::from_white_alpha(12)
                                    } else {
                                        Color32::from_black_alpha(50)
                                    },
                                );
                                if from_tracks
                                    && drag_from.is_some()
                                    && drag_from != Some(i)
                                    && drag_to == Some(i)
                                {
                                    p.hline(
                                        row.left()..=row.right(),
                                        row.top(),
                                        Stroke::new(2.0, theme.accent),
                                    );
                                }
                                let art = Rect::from_center_size(
                                    Pos2::new(row.left() + 18.0, row.center().y),
                                    Vec2::splat(30.0),
                                );
                                match self.covers.get(&track.id) {
                                    Some(cover) => {
                                        p.image(
                                            cover.texture.id(),
                                            art,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    }
                                    None => {
                                        p.rect_filled(
                                            art,
                                            crate::ui::cr(6),
                                            mix(theme.panel, theme.accent, 0.12),
                                        );
                                        icon(
                                            p,
                                            art.center(),
                                            12.0,
                                            Icon::Music,
                                            alpha(theme.text_dim, 210),
                                            1.2,
                                        );
                                    }
                                }
                                let text_x = row.left() + 40.0;
                                // O hover da linha some quando o ponteiro entra no
                                // botão X; por isso a visibilidade usa o retângulo
                                // da linha, e não `resp.hovered()`.
                                let row_hovered = ui.rect_contains_pointer(row);
                                let has_remove = from_tracks && (row_hovered || playing);
                                let text_w =
                                    (width - if has_remove { 74.0 } else { 76.0 }).max(60.0);
                                text(
                                    p,
                                    Pos2::new(text_x, row.center().y - 13.0),
                                    fit(p, &track.title, text_w, 11.0, Weight::Medium),
                                    11.0,
                                    Weight::Medium,
                                    if playing { theme.accent } else { theme.text },
                                );
                                text(
                                    p,
                                    Pos2::new(text_x, row.center().y + 2.0),
                                    fit(p, &track.artist, text_w, 9.5, Weight::Regular),
                                    9.5,
                                    Weight::Regular,
                                    theme.text_faint,
                                );
                                let mut time_right = row.right() - 6.0;
                                let del = Rect::from_center_size(
                                    Pos2::new(row.right() - 14.0, row.center().y),
                                    Vec2::splat(22.0),
                                );
                                // Registra o X em toda linha da fila (mesmo
                                // invisível) para o hit-test do próximo quadro
                                // já conhecer a área e o clique não cair na linha.
                                let del_resp = if from_tracks {
                                    Some(ui.interact(
                                        del,
                                        ui.scope_id().with(("queue-del", i)),
                                        Sense::click(),
                                    ))
                                } else {
                                    None
                                };
                                let del_clicked = del_resp
                                    .as_ref()
                                    .map(|r| r.clicked())
                                    .unwrap_or(false);
                                if has_remove {
                                    if del_resp.as_ref().is_some_and(|r| r.hovered()) {
                                        p.rect_filled(
                                            del,
                                            crate::ui::cr(6),
                                            Color32::from_white_alpha(18),
                                        );
                                    }
                                    icon(
                                        p,
                                        del.center(),
                                        10.0,
                                        Icon::Close,
                                        theme.text_dim,
                                        1.3,
                                    );
                                    time_right = row.right() - 30.0;
                                }
                                if del_clicked {
                                    remove = Some(i);
                                }
                                text_right(
                                    p,
                                    Pos2::new(time_right, row.center().y - 5.0),
                                    fmt_track_time(track.duration),
                                    9.0,
                                    Weight::Regular,
                                    theme.text_faint,
                                );
                                if from_tracks && resp.drag_started() {
                                    drag_from = Some(i);
                                    drag_to = Some(i);
                                }
                                if resp.clicked() && !del_clicked {
                                    play = Some(i);
                                }
                                if resp.secondary_clicked() {
                                    if let Some(pos) = ui.input(|inp| inp.pointer.interact_pos()) {
                                        ctx_req = Some((i, pos));
                                    }
                                }
                            }
                    });
                    if from_tracks && drag_from.is_some() {
                        if ui.input(|inp| inp.pointer.any_released()) {
                            if let (Some(from), Some(to)) = (drag_from, drag_to) {
                                if from != to {
                                    drop_move = Some((from, to));
                                }
                            }
                            drag_from = None;
                            drag_to = None;
                        }
                    }
                });
                self.queue_drag = drag_from;
                self.queue_drop = drag_to;
                if let Some((from, to)) = drop_move {
                    self.move_queue_item(from, to);
                }
                if let Some(i) = remove {
                    self.remove_from_queue(i);
                }
                if let Some((i, pos)) = ctx_req {
                    if from_tracks {
                        if let Some(track) = self.tracks.get(i).cloned() {
                            self.open_track_menu(track, pos, Some(i));
                        }
                    }
                }
                if let Some(i) = play {
                    if from_tracks {
                        self.select(i);
                    } else if let Some(track) = queue.get(i).cloned() {
                        self.play_track_now(track);
                    }
                }
            }
            Dock::Lyrics => {
                let title = self.current().map(|t| t.title.clone()).unwrap_or_default();
                let mut dock_seek: Option<f64> = None;
                let mut dock_last = self.dock_lyric_last;
                let mut open_full = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("dock-lyrics")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(width);
                            // Pinta com o recorte do scroll: nada vaza para
                            // fora do painel nem por cima do player.
                            let p = ui.painter().clone();
                            let p = &p;
                            match &self.lyrics {
                                LoadState::Idle | LoadState::Loading => {
                                    let (row, _) = ui.allocate_exact_size(
                                        Vec2::new(width, 18.0),
                                        Sense::hover(),
                                    );
                                    text(
                                        p,
                                        row.left_top(),
                                        tr("Buscando letra…"),
                                        11.0,
                                        Weight::Regular,
                                        theme.text_faint,
                                    );
                                }
                                LoadState::Failed(msg) => {
                                    let galley = p.layout(
                                        msg.clone(),
                                        font(11.0, Weight::Regular),
                                        theme.text_faint,
                                        width,
                                    );
                                    let h = galley.size().y.max(16.0);
                                    let (row, _) =
                                        ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                                    p.galley(row.left_top(), galley, theme.text_faint);
                                }
                                LoadState::Ready(body) => {
                                    let (head, _) = ui.allocate_exact_size(
                                        Vec2::new(width, 20.0),
                                        Sense::hover(),
                                    );
                                    text(
                                        p,
                                        head.left_top(),
                                        fit(p, &title, width - 70.0, 12.0, Weight::SemiBold),
                                        12.0,
                                        Weight::SemiBold,
                                        theme.text,
                                    );
                                    let full = Rect::from_min_size(
                                        Pos2::new(head.right() - 62.0, head.top() - 2.0),
                                        Vec2::new(62.0, 18.0),
                                    );
                                    let full_resp = ui
                                        .interact(
                                            full,
                                            ui.scope_id().with("dock-lyrics-full"),
                                            Sense::click(),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    text_right(
                                        p,
                                        Pos2::new(head.right(), head.top() + 1.0),
                                        tr("Expandir"),
                                        10.0,
                                        Weight::Medium,
                                        if full_resp.hovered() { theme.accent } else { theme.text_faint },
                                    );
                                    if full_resp.clicked() {
                                        open_full = true;
                                    }
                                    let parsed = crate::lyrics::ParsedLyrics::parse(body);
                                    if parsed.timed {
                                        let current = parsed.current_index(self.playback.position - self.lyric_offset);
                                        for (i, line) in parsed.lines.iter().enumerate() {
                                            let active = current == Some(i);
                                            let color =
                                                if active { theme.accent } else { theme.text_dim };
                                            let size = if active { 11.5 } else { 11.0 };
                                            let galley = p.layout(
                                                line.text.clone(),
                                                font(size, Weight::Regular),
                                                color,
                                                width,
                                            );
                                            let h = galley.size().y.max(14.0);
                                            let (row, resp) = ui.allocate_exact_size(
                                                Vec2::new(width, h + 6.0),
                                                Sense::click(),
                                            );
                                            let resp = resp
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            p.galley(
                                                row.left_top(),
                                                galley,
                                                if resp.hovered() { theme.text } else { color },
                                            );
                                            if active && dock_last != current {
                                                ui.scroll_to_rect(row, Some(egui::Align::Center));
                                                dock_last = current;
                                            }
                                            if resp.clicked() {
                                                dock_seek = Some(line.time);
                                            }
                                        }
                                    } else {
                                        let galley = p.layout(
                                            parsed.plain.clone(),
                                            font(11.0, Weight::Regular),
                                            theme.text_dim,
                                            width,
                                        );
                                        let h = galley.size().y;
                                        let (row, _) = ui.allocate_exact_size(
                                            Vec2::new(width, h),
                                            Sense::hover(),
                                        );
                                        p.galley(row.left_top(), galley, theme.text_dim);
                                    }
                                }
                            }
                        });
                });
                self.dock_lyric_last = dock_last;
                if let Some(t) = dock_seek {
                    self.seek_to(t);
                }
                if open_full {
                    self.immersive = true;
                    self.imm_lyric_last = None;
                }
            }
            Dock::Comments => {
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("dock-comments")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(width);
                            // Pinta com o recorte do scroll: nada vaza para
                            // fora do painel nem por cima do player.
                            let p = ui.painter().clone();
                            let p = &p;
                            match &self.comments {
                                LoadState::Idle | LoadState::Loading => {
                                    let (row, _) = ui.allocate_exact_size(
                                        Vec2::new(width, 18.0),
                                        Sense::hover(),
                                    );
                                    text(
                                        p,
                                        row.left_top(),
                                        tr("Carregando comentários…"),
                                        11.0,
                                        Weight::Regular,
                                        theme.text_faint,
                                    );
                                }
                                LoadState::Failed(msg) => {
                                    let galley = p.layout(
                                        msg.clone(),
                                        font(11.0, Weight::Regular),
                                        theme.text_faint,
                                        width,
                                    );
                                    let h = galley.size().y.max(16.0);
                                    let (row, _) =
                                        ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                                    p.galley(row.left_top(), galley, theme.text_faint);
                                }
                                LoadState::Ready(list) => {
                                    for comment in list {
                                        let galley = p.layout(
                                            comment.text.clone(),
                                            font(10.5, Weight::Regular),
                                            theme.text_dim,
                                            width,
                                        );
                                        let block_h = 30.0 + galley.size().y;
                                        let (row, _) = ui.allocate_exact_size(
                                            Vec2::new(width, block_h),
                                            Sense::hover(),
                                        );
                                        text(
                                            p,
                                            row.left_top(),
                                            fit(
                                                p,
                                                &comment.author,
                                                width - 80.0,
                                                10.5,
                                                Weight::SemiBold,
                                            ),
                                            10.5,
                                            Weight::SemiBold,
                                            theme.accent,
                                        );
                                        text_right(
                                            p,
                                            Pos2::new(row.right(), row.top()),
                                            &comment.when,
                                            8.5,
                                            Weight::Regular,
                                            theme.text_faint,
                                        );
                                        p.galley(
                                            Pos2::new(row.left(), row.top() + 15.0),
                                            galley,
                                            theme.text_dim,
                                        );
                                        if comment.likes > 0 {
                                            text_right(
                                                p,
                                                Pos2::new(row.right(), row.bottom() - 12.0),
                                                crate::tr_fmt!("{} curtidas", "{} likes", "{} me gusta", comment.likes),
                                                8.5,
                                                Weight::Medium,
                                                theme.text_faint,
                                            );
                                        }
                                    }
                                }
                            }
                        });
                });
            }
        }
    }
}
