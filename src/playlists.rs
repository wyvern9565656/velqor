use crate::i18n::tr;
use crate::app::{paint_track_list, CoverArt, VelqorApp, CONTENT_X, RIGHT_PAD};
use std::collections::HashMap;
use crate::model::{Track, UserPlaylist};
use crate::storage::save_playlists;
use crate::ui::{self, Theme, Weight};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};

impl VelqorApp {
    fn persist_playlists(&self) {
        save_playlists(&self.user_playlists);
    }

    /// Cria uma playlist vazia e devolve o id.
    pub(crate) fn create_playlist(&mut self, name: String) -> String {
        let name = name.trim().to_string();
        let name = if name.is_empty() {
            tr("Nova playlist").to_string()
        } else {
            name
        };
        let id = format!(
            "pl-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        self.user_playlists.push(UserPlaylist {
            id: id.clone(),
            name,
            tracks: Vec::new(),
        });
        self.persist_playlists();
        id
    }

    /// Abre o diálogo de nova playlist, já com uma faixa para adicionar.
    pub(crate) fn begin_playlist_with(&mut self, track: Track) {
        self.playlist_creating = true;
        self.playlist_name.clear();
        self.pending_playlist_track = Some(track);
    }

    pub(crate) fn add_to_playlist(&mut self, id: &str, track: Track) {
        let Some(pl) = self.user_playlists.iter_mut().find(|p| p.id == id) else {
            return;
        };
        if pl.tracks.iter().any(|t| t.id == track.id) {
            self.set_status(tr("Já está nessa playlist"));
            return;
        }
        let name = pl.name.clone();
        pl.tracks.push(track);
        self.persist_playlists();
        self.set_status(crate::tr_fmt!("Adicionada em {name}", "Added to {name}", "Añadida a {name}"));
    }

    pub(crate) fn remove_from_playlist(&mut self, id: &str, track: &Track) {
        let Some(pl) = self.user_playlists.iter_mut().find(|p| p.id == id) else {
            return;
        };
        pl.tracks.retain(|t| t.id != track.id);
        self.persist_playlists();
        self.set_status(tr("Removida da playlist"));
    }

    pub(crate) fn open_user_playlist(&mut self, id: String) {
        self.user_playlist_id = Some(id);
        self.back_page = crate::app::Page::Playlists;
        self.set_page(crate::app::Page::UserPlaylist);
    }

    fn delete_playlist(&mut self, id: &str) {
        self.user_playlists.retain(|p| p.id != id);
        if self.user_playlist_id.as_deref() == Some(id) {
            self.user_playlist_id = None;
        }
        self.persist_playlists();
        self.set_status(tr("Playlist removida"));
    }

    /// Página "Playlists": lista as playlists do usuário e o botão de criar.
    pub(crate) fn draw_playlists_page(
        &mut self,
        ui: &mut egui::Ui,
        screen: Rect,
        top: f32,
        main_h: f32,
        theme: &Theme,
    ) {
        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(300.0);
        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        let list = self.user_playlists.clone();
        let confirm_id = self.playlist_confirm_delete.clone();
        let mut open: Option<String> = None;
        let mut delete: Option<String> = None;
        let mut ask_delete: Option<Option<String>> = None;
        let mut play: Option<String> = None;
        let mut create = false;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let covers = &self.covers;

        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("playlists-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    let btn = Rect::from_min_size(ui.cursor().min, Vec2::new(160.0, 32.0));
                    if ui::button(ui, btn, tr("＋  Nova playlist"), ui::ButtonKind::Primary, theme).clicked()
                    {
                        create = true;
                    }
                    // `ui::button` desenha num retângulo fixo; avança o cursor
                    // para o texto vazio não cair por cima do botão.
                    ui.allocate_space(Vec2::new(width, 42.0));
                    if list.is_empty() {
                        let msg = tr("Você ainda não tem playlists. Crie uma e adicione faixas pelo clique direito em qualquer música.");
                        let galley = ui.painter().layout(
                            msg.to_string(),
                            ui::font(11.5, Weight::Regular),
                            theme.text_faint,
                            width - 20.0,
                        );
                        let (row, _) = ui.allocate_exact_size(
                            Vec2::new(width, galley.size().y + 10.0),
                            Sense::hover(),
                        );
                        ui.painter().galley(row.min, galley, theme.text_faint);
                        return;
                    }
                    for pl in &list {
                        let (row, resp) =
                            ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let bg = row.shrink2(Vec2::new(0.0, 3.0));
                        {
                            let p = ui.painter();
                            p.rect_filled(
                                bg,
                                egui::CornerRadius::same(12),
                                if resp.hovered() {
                                    Color32::from_white_alpha(12)
                                } else {
                                    Color32::from_black_alpha(40)
                                },
                            );
                        }
                        let art = Rect::from_center_size(
                            Pos2::new(bg.left() + 32.0, bg.center().y),
                            Vec2::splat(48.0),
                        );
                        for t in pl.tracks.iter().take(4) {
                            if !covers.contains_key(&t.id) {
                                cover_reqs.push(t.clone());
                            }
                        }
                        paint_mosaic(ui.painter(), art, &pl.tracks, covers, theme);

                        let total: f64 = pl.tracks.iter().map(|t| t.duration).sum();
                        let p = ui.painter();
                        ui::text(
                            p,
                            Pos2::new(bg.left() + 68.0, bg.center().y - 16.0),
                            ui::fit(p, &pl.name, width - 230.0, 13.0, Weight::Medium),
                            13.0,
                            Weight::Medium,
                            theme.text,
                        );
                        let count = pl.tracks.len();
                        ui::text(
                            p,
                            Pos2::new(bg.left() + 68.0, bg.center().y + 3.0),
                            format!(
                                "{} {} · {}",
                                count,
                                if count == 1 { tr("faixa") } else { tr("faixas") },
                                playlist_duration(total)
                            ),
                            10.0,
                            Weight::Regular,
                            theme.text_faint,
                        );

                        // Botões à direita: tocar e apagar (com confirmação).
                        let asking = confirm_id.as_deref() == Some(pl.id.as_str());
                        let del = Rect::from_center_size(
                            Pos2::new(bg.right() - 26.0, bg.center().y),
                            Vec2::splat(28.0),
                        );
                        let play_btn = Rect::from_center_size(
                            Pos2::new(bg.right() - 62.0, bg.center().y),
                            Vec2::splat(30.0),
                        );
                        if asking {
                            let yes = Rect::from_center_size(
                                Pos2::new(bg.right() - 100.0, bg.center().y),
                                Vec2::new(78.0, 28.0),
                            );
                            let no = Rect::from_center_size(
                                Pos2::new(bg.right() - 36.0, bg.center().y),
                                Vec2::new(56.0, 28.0),
                            );
                            if ui::button(ui, yes, tr("Apagar"), ui::ButtonKind::Primary, theme).clicked() {
                                delete = Some(pl.id.clone());
                            } else if ui::button(ui, no, tr("Não"), ui::ButtonKind::Outline, theme).clicked() {
                                ask_delete = Some(None);
                            }
                            continue;
                        }
                        let del_resp = ui.interact(
                            del,
                            ui.scope_id().with(("del-pl", pl.id.as_str())),
                            Sense::click(),
                        );
                        let play_resp = ui.interact(
                            play_btn,
                            ui.scope_id().with(("play-pl", pl.id.as_str())),
                            Sense::click(),
                        );
                        {
                            let p = ui.painter();
                            if !pl.tracks.is_empty() {
                                p.circle_filled(
                                    play_btn.center(),
                                    14.0,
                                    if play_resp.hovered() {
                                        ui::lighten(theme.accent, 0.12)
                                    } else {
                                        theme.accent
                                    },
                                );
                                ui::icon(
                                    p,
                                    play_btn.center() + Vec2::new(1.0, 0.0),
                                    12.0,
                                    ui::Icon::Play,
                                    theme.on_accent,
                                    1.6,
                                );
                            }
                            if del_resp.hovered() || resp.hovered() {
                                if del_resp.hovered() {
                                    p.rect_filled(
                                        del,
                                        egui::CornerRadius::same(7),
                                        Color32::from_white_alpha(18),
                                    );
                                }
                                ui::icon(
                                    p,
                                    del.center(),
                                    11.0,
                                    ui::Icon::Trash,
                                    theme.text_dim,
                                    1.3,
                                );
                            }
                        }
                        if del_resp.clicked() {
                            ask_delete = Some(Some(pl.id.clone()));
                        } else if play_resp.clicked() && !pl.tracks.is_empty() {
                            play = Some(pl.id.clone());
                        } else if resp.clicked() {
                            open = Some(pl.id.clone());
                        }
                    }
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if let Some(state) = ask_delete {
            self.playlist_confirm_delete = state;
        }
        if create {
            self.playlist_creating = true;
            self.playlist_name.clear();
            self.pending_playlist_track = None;
        }
        if let Some(id) = delete {
            self.playlist_confirm_delete = None;
            self.delete_playlist(&id);
        }
        if let Some(id) = play {
            if let Some(pl) = self.user_playlists.iter().find(|p| p.id == id).cloned() {
                self.user_playlist_id = Some(id);
                self.play_queue(pl.tracks, 0, crate::app::Page::UserPlaylist);
            }
        }
        if let Some(id) = open {
            self.open_user_playlist(id);
        }
    }

    /// Página de uma playlist do usuário: renomear, tocar e remover faixas.
    pub(crate) fn draw_user_playlist_page(
        &mut self,
        ui: &mut egui::Ui,
        screen: Rect,
        top: f32,
        main_h: f32,
        theme: &Theme,
    ) {
        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(300.0);
        let Some(id) = self.user_playlist_id.clone() else {
            return;
        };
        let Some(pl) = self.user_playlists.iter().find(|p| p.id == id).cloned() else {
            return;
        };

        let tracks = pl.tracks.clone();
        let mut play: Option<usize> = None;
        let mut play_all = false;
        let mut play_shuffled = false;
        let mut ctx_req: Option<(usize, Pos2)> = None;
        let mut commit_name = false;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        // O campo de nome precisa de um texto que sobreviva entre quadros: antes
        // ele era recriado a cada quadro a partir do nome salvo, então tudo o
        // que se digitava era desfeito na hora e renomear nunca funcionava.
        if self.playlist_edit.as_ref().map(|(i, _)| i != &id).unwrap_or(true) {
            self.playlist_edit = Some((id.clone(), pl.name.clone()));
        }
        let mut name_buf = self
            .playlist_edit
            .as_ref()
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| pl.name.clone());
        let total: f64 = tracks.iter().map(|t| t.duration).sum();
        let summary = format!(
            "{} {} · {}",
            tracks.len(),
            if tracks.len() == 1 { tr("faixa") } else { tr("faixas") },
            playlist_duration(total)
        );

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("user-playlist-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let edit = egui::TextEdit::singleline(&mut name_buf)
                        .font(egui::FontId::proportional(15.0))
                        .desired_width(260.0)
                        .text_color(theme.text);
                    let resp = ui.add(edit);
                    if resp.lost_focus() {
                        commit_name = true;
                    }
                    ui.label(
                        egui::RichText::new(summary.as_str())
                            .size(10.5)
                            .color(theme.text_faint),
                    );
                    ui.add_space(4.0);
                    let (btn_row, _) =
                        ui.allocate_exact_size(Vec2::new(width.min(330.0), 30.0), Sense::hover());
                    let btn = Rect::from_min_size(btn_row.min, Vec2::new(150.0, 30.0));
                    if ui::button(ui, btn, tr("▶  Tocar playlist"), ui::ButtonKind::Primary, theme)
                        .clicked()
                        && !tracks.is_empty()
                    {
                        play_all = true;
                    }
                    let shuffle_btn =
                        Rect::from_min_size(btn.right_top() + Vec2::new(10.0, 0.0), Vec2::new(140.0, 30.0));
                    if ui::button(ui, shuffle_btn, tr("⇄  Aleatório"), ui::ButtonKind::Outline, theme)
                        .clicked()
                        && !tracks.is_empty()
                    {
                        play_shuffled = true;
                    }
                    ui.add_space(6.0);
                    if tracks.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                tr("Playlist vazia. Clique com o botão direito em uma música para adicioná-la aqui."),
                            )
                            .size(11.5)
                            .color(theme.text_faint),
                        );
                    }
                    let hit = paint_track_list(
                        ui,
                        width,
                        &tracks,
                        &self.covers,
                        &mut cover_reqs,
                        theme,
                        "user-playlist-tracks",
                        now_id.as_deref(),
                    );
                    if let Some(i) = hit.clicked {
                        play = Some(i);
                    }
                    if let Some((i, pos)) = hit.ctx {
                        ctx_req = Some((i, pos));
                    }
                });
        });

        self.playlist_edit = Some((id.clone(), name_buf.clone()));
        if commit_name {
            let name = name_buf.trim().to_string();
            if name.is_empty() {
                // Nome vazio volta ao anterior em vez de salvar uma playlist sem nome.
                self.playlist_edit = Some((id.clone(), pl.name.clone()));
            } else if name != pl.name {
                if let Some(target) = self.user_playlists.iter_mut().find(|p| p.id == id) {
                    target.name = name;
                }
                self.persist_playlists();
            }
        }
        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if let Some((i, pos)) = ctx_req {
            if let Some(track) = tracks.get(i).cloned() {
                self.open_track_menu_in_playlist(track, pos, id.clone());
            }
        }
        if play_all {
            self.play_queue(tracks.clone(), 0, crate::app::Page::UserPlaylist);
        }
        if play_shuffled {
            self.shuffle = true;
            let start = (self.next_random() as usize) % tracks.len().max(1);
            self.play_queue(tracks.clone(), start, crate::app::Page::UserPlaylist);
            self.set_status(tr("Modo aleatório ativado"));
        }
        if let Some(i) = play {
            self.play_queue(tracks.clone(), i, crate::app::Page::UserPlaylist);
        }
    }

    /// Diálogo de criação de playlist (usado também ao adicionar uma faixa).
    pub(crate) fn draw_playlist_dialog(&mut self, ctx: &egui::Context, theme: &Theme) {
        if !self.playlist_creating {
            self.playlist_dialog_focused = false;
            return;
        }
        let mut close = false;
        let mut confirm = false;
        let screen = ctx.content_rect();
        let size = Vec2::new(320.0, 150.0);
        let rect = Rect::from_center_size(screen.center(), size);
        egui::Area::new(egui::Id::unique("new-playlist-dialog"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(Color32::from_rgb(25, 25, 33))
                    .stroke(egui::Stroke::new(1.0, theme.border))
                    .inner_margin(egui::Margin::same(14))
                    .corner_radius(egui::CornerRadius::same(12))
                    .show(ui, |ui| {
                        ui.set_width(size.x - 28.0);
                        ui.label(
                            egui::RichText::new(tr("Nova playlist"))
                                .size(13.0)
                                .color(theme.text),
                        );
                        ui.add_space(6.0);
                        let edit = egui::TextEdit::singleline(&mut self.playlist_name)
                            .hint_text(tr("Nome da playlist"))
                            .desired_width(f32::INFINITY)
                            .text_color(theme.text);
                        let resp = ui.add(edit);
                        if !self.playlist_dialog_focused {
                            resp.request_focus();
                            self.playlist_dialog_focused = true;
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button(tr("Cancelar")).clicked() {
                                close = true;
                            }
                            if ui.button(tr("Criar")).clicked()
                                || (resp.lost_focus()
                                    && ctx.input(|i| i.key_pressed(egui::Key::Enter)))
                            {
                                confirm = true;
                            }
                        });
                    });
            });
        if confirm {
            let id = self.create_playlist(self.playlist_name.clone());
            if let Some(track) = self.pending_playlist_track.take() {
                self.add_to_playlist(&id, track);
            }
            self.open_user_playlist(id);
            close = true;
        }
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.playlist_dialog_focused = false;
            self.playlist_creating = false;
            self.playlist_name.clear();
            self.pending_playlist_track = None;
        }
    }
}

impl VelqorApp {
    /// Move uma faixa da fila de `from` para `to`, preservando a que toca.
    pub(crate) fn move_queue_item(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return;
        }
        let playing_id = self.tracks.get(self.selected).map(|t| t.id.clone());
        let item = self.tracks.remove(from);
        self.tracks.insert(to, item);
        if let Some(id) = playing_id {
            if let Some(pos) = self.tracks.iter().position(|t| t.id == id) {
                self.selected = pos;
            }
        }
        self.set_status(tr("Fila reordenada"));
    }

    /// Remove uma faixa da fila pelo índice.
    pub(crate) fn remove_from_queue(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        let was_current = index == self.selected;
        self.tracks.remove(index);
        if index < self.selected {
            self.selected = self.selected.saturating_sub(1);
        }
        if self.tracks.is_empty() {
            self.selected = 0;
            self.playback.stop();
            self.playback.track = None;
            if let Some(a) = &self.audio {
                a.pause();
            }
            self.set_status(tr("Fila vazia"));
            return;
        }
        self.selected = self.selected.min(self.tracks.len() - 1);
        if was_current {
            self.playback.start(self.tracks.get(self.selected).cloned());
            self.loaded_track = None;
            self.streaming_track = None;
            self.ensure_loaded();
            if let Some(a) = &self.audio {
                a.play();
            }
        }
        self.set_status(tr("Removida da fila"));
    }
}

/// "1 h 05 min" / "42 min" para o resumo da playlist.
fn playlist_duration(secs: f64) -> String {
    let mins = (secs / 60.0).round() as u64;
    if mins >= 60 {
        format!("{} h {:02} min", mins / 60, mins % 60)
    } else {
        format!("{} min", mins.max(if secs > 0.0 { 1 } else { 0 }))
    }
}

/// Capa da playlist: grade 2x2 com as capas das primeiras faixas.
fn paint_mosaic(
    p: &egui::Painter,
    rect: Rect,
    tracks: &[Track],
    covers: &HashMap<String, CoverArt>,
    theme: &Theme,
) {
    p.rect_filled(
        rect,
        egui::CornerRadius::same(9),
        ui::mix(theme.panel, theme.accent, 0.18),
    );
    let have: Vec<&CoverArt> = tracks
        .iter()
        .take(4)
        .filter_map(|t| covers.get(&t.id))
        .collect();
    if have.is_empty() {
        ui::icon(p, rect.center(), 18.0, ui::Icon::Playlist, theme.accent, 1.5);
        return;
    }
    let half = rect.width() / 2.0;
    for (i, track) in tracks.iter().take(4).enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(
                rect.left() + (i % 2) as f32 * half,
                rect.top() + (i / 2) as f32 * half,
            ),
            Vec2::splat(half),
        );
        let radius = egui::CornerRadius {
            nw: if i == 0 { 9 } else { 0 },
            ne: if i == 1 { 9 } else { 0 },
            sw: if i == 2 { 9 } else { 0 },
            se: if i == 3 { 9 } else { 0 },
        };
        match covers.get(&track.id) {
            Some(c) => {
                p.image(
                    c.texture.id(),
                    cell,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                p.rect_filled(cell, radius, ui::mix(theme.panel, theme.accent, 0.10));
            }
        }
    }
    // Com 1 a 3 capas a grade 2x2 fica manca: usa só a primeira, inteira.
    if tracks.len() < 4 {
        if let Some(c) = have.first() {
            p.rect_filled(rect, egui::CornerRadius::same(9), theme.panel);
            p.image(
                c.texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(9),
        egui::Stroke::new(1.0, Color32::from_white_alpha(22)),
        egui::StrokeKind::Inside,
    );
}
