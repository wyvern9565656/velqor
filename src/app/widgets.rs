use crate::app::CoverArt;
use crate::model::{AlbumCard, Track};
use crate::ui::{self, alpha, fit, font, icon, text, text_right, Icon, Theme, Weight};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Ui, Vec2};
use std::collections::HashMap;

pub(crate) struct TrackListHit {
    pub(crate) clicked: Option<usize>,
    pub(crate) ctx: Option<(usize, Pos2)>,
}

pub(crate) fn paint_track_list(
    ui: &mut Ui,
    width: f32,
    tracks: &[Track],
    covers: &HashMap<String, CoverArt>,
    requests: &mut Vec<Track>,
    theme: &Theme,
    salt: &str,
    now_id: Option<&str>,
) -> TrackListHit {
    const ROW: f32 = 40.0;
    if tracks.is_empty() {
        return TrackListHit { clicked: None, ctx: None };
    }
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, ROW * tracks.len() as f32), Sense::hover());
    let p = ui.painter().clone();
    let mut clicked = None;
    let mut ctx = None;
    for (i, track) in tracks.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(area.left(), area.top() + i as f32 * ROW), Vec2::new(width, ROW));
        if row.intersects(ui.clip_rect()) && !covers.contains_key(&track.id) { requests.push(track.clone()); }
        let resp = ui.interact(row, ui.scope_id().with((salt, i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let is_now = now_id == Some(track.id.as_str());
        if is_now {
            p.rect_filled(row, egui::CornerRadius::same(8), alpha(theme.accent, 18));
            p.rect_filled(Rect::from_min_max(Pos2::new(row.left(), row.center().y - 11.0), Pos2::new(row.left() + 3.0, row.center().y + 11.0)), egui::CornerRadius::same(2), theme.accent);
        } else if resp.hovered() {
            p.rect_filled(row, egui::CornerRadius::same(8), Color32::from_white_alpha(8));
        }
        let cy = row.center().y;
        text(&p, Pos2::new(row.left() + 7.0, cy - 6.5), if resp.hovered() { "▶".to_string() } else { format!("{:02}", i + 1) }, 9.5, Weight::Regular, if resp.hovered() { theme.accent } else { theme.text_faint });
        let art = Rect::from_center_size(Pos2::new(row.left() + 44.0, cy), Vec2::splat(28.0));
        if let Some(cover) = covers.get(&track.id) {
            p.image(cover.texture.id(), art, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        } else {
            p.rect_filled(art, egui::CornerRadius::same(6), theme.panel_hi);
            icon(&p, art.center(), 12.0, Icon::Music, theme.text_faint, 1.3);
        }
        let title_x = row.left() + 64.0;
        let max_title = (width * 0.48).max(80.0);
        let title = fit(&p, &track.title, max_title, if is_now { 12.3 } else { 12.0 }, if is_now { Weight::Medium } else { Weight::Regular });
        let galley = p.layout_no_wrap(title, font(if is_now { 12.3 } else { 12.0 }, if is_now { Weight::Medium } else { Weight::Regular }), theme.text);
        let artist_x = title_x + galley.size().x + 14.0;
        p.galley(Pos2::new(title_x, cy - galley.size().y * 0.5), galley, theme.text);
        let artist_w = (row.right() - 84.0 - artist_x).max(0.0);
        if artist_w > 34.0 { text(&p, Pos2::new(artist_x, cy - 6.5), fit(&p, &track.artist, artist_w, 11.0, Weight::Regular), 11.0, Weight::Regular, theme.text_faint); }
        text_right(&p, Pos2::new(row.right() - 2.0, cy - 6.5), fmt_time(track.duration), 10.5, Weight::Regular, theme.text_faint);
        // "⋯": abre o mesmo menu do clique direito (compartilhar link, adicionar à
        // playlist, fila...), mas visível e sem precisar descobrir o clique direito.
        let more = Rect::from_center_size(Pos2::new(row.right() - 52.0, cy), Vec2::splat(26.0));
        let more_resp = ui
            .interact(more, ui.scope_id().with((salt, "more", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Mais opções");
        if more_resp.hovered() {
            p.rect_filled(more, egui::CornerRadius::same(7), Color32::from_white_alpha(14));
        }
        icon(&p, more.center(), 16.0, Icon::More, if more_resp.hovered() { theme.text } else { theme.text_faint }, 1.5);
        if more_resp.clicked() {
            ctx = Some((i, Pos2::new(more.right() - 208.0, more.bottom() + 4.0)));
        }
        if resp.clicked() { clicked = Some(i); }
        if resp.secondary_clicked() { if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) { ctx = Some((i, pos)); } }
    }
    TrackListHit { clicked, ctx }
}

pub(crate) fn album_cards(albums: &[AlbumCard]) -> Vec<(String, String, String)> {
    albums.iter().take(12).map(|a| {
        let sub = match a.year { Some(year) => format!("{} · {}", a.kind, year), None => a.kind.clone() };
        (format!("ab-{}", a.id), a.name.clone(), sub)
    }).collect()
}

pub(crate) fn human_count(value: u64) -> String {
    let text = if value >= 1_000_000 { format!("{:.1} mi", value as f64 / 1_000_000.0) }
        else if value >= 1_000 { format!("{:.1} mil", value as f64 / 1_000.0) }
        else { value.to_string() };
    text.replace('.', ",")
}

pub(crate) fn fmt_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    if hours > 0 { format!("{hours} h {minutes} min") } else { format!("{minutes} min") }
}

pub(crate) fn fmt_time(secs: f64) -> String {
    let secs = secs.max(0.0) as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub(crate) fn suggestion_row(ui: &mut Ui, term: &str, theme: &Theme) -> bool {
    let button = egui::Button::new(egui::RichText::new(term).size(11.5).color(theme.text_dim)).frame(false).min_size(Vec2::new(ui.available_width(), 22.0));
    ui.add(button).clicked()
}
