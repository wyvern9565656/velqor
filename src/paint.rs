use eframe::egui;
use eframe::egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashMap;
use std::f32::consts::TAU;
use crate::app::{CONTENT_X, CoverArt, RIGHT_PAD};
use crate::ui::Icon;
use crate::ui::Theme;
use crate::ui::{alpha, fit, icon, mix, text, text_center, Weight};

pub fn paint_section_title(ui: &mut Ui, width: f32, title: &str, theme: &Theme) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    let p = ui.painter();
    text(
        p,
        Pos2::new(row.left(), row.top() + 8.0),
        title,
        9.5,
        Weight::SemiBold,
        theme.text_faint,
    );
    p.hline(
        (row.left() + 96.0)..=(row.right() - 2.0),
        row.center().y + 2.0,
        Stroke::new(1.0, alpha(theme.border_soft, 110)),
    );
}

pub fn paint_page_message(ui: &mut Ui, screen: Rect, top: f32, message: &str, theme: &Theme) {
    let area = Rect::from_min_max(
        Pos2::new(screen.left() + CONTENT_X, top),
        Pos2::new(screen.right() - RIGHT_PAD, top + 120.0),
    );
    text_center(
        ui.painter(),
        area.center(),
        message,
        12.5,
        Weight::Regular,
        theme.text_faint,
    );
}

pub fn paint_cover(
    p: &egui::Painter,
    rect: Rect,
    cover: Option<&CoverArt>,
    theme: &Theme,
    fallback: Icon,
) {
    p.rect(
        rect,
        CornerRadius::same(12),
        mix(theme.bg, [255, 255, 255], 0.055),
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    if let Some(cover) = cover {
        p.circle_filled(rect.center(), rect.width() * 0.47, alpha(cover.color, 20));
        p.image(
            cover.texture.id(),
            rect.shrink(1.0),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        p.rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0, alpha(cover.color, 100)),
            StrokeKind::Inside,
        );
    } else {
        icon(
            p,
            rect.center(),
            rect.width().min(48.0) * 0.7,
            fallback,
            theme.text_faint,
            1.4,
        );
    }
}

/// Cartões quadrados (álbuns, artistas, playlists) com uma linha cada.
pub fn paint_media_cards(
    ui: &mut Ui,
    width: f32,
    cards: &[(String, String, String)],
    covers: &HashMap<String, CoverArt>,
    theme: &Theme,
    salt: &str,
) -> Option<usize> {
    const CARD: f32 = 124.0;
    const CARD_H: f32 = CARD + 44.0;
    if cards.is_empty() {
        return None;
    }
    let slots = (((width + 12.0) / (CARD + 12.0)).floor() as usize)
        .max(1)
        .min(cards.len());
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, CARD_H), Sense::hover());
    let p = ui.painter().clone();
    let mut clicked = None;
    for (i, (cache_id, title, subtitle)) in cards.iter().take(slots).enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(row.left() + i as f32 * (CARD + 12.0), row.top()),
            Vec2::new(CARD, CARD_H),
        );
        let resp = ui
            .interact(rect, ui.scope_id().with((salt, i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let art = Rect::from_min_size(rect.min, Vec2::splat(CARD));
        paint_cover(&p, art, covers.get(cache_id), theme, Icon::Music);
        if resp.hovered() {
            p.rect_filled(art, CornerRadius::same(12), Color32::from_black_alpha(110));
            p.circle_filled(art.center(), 18.0, theme.accent);
            icon(
                &p,
                art.center() + Vec2::new(1.0, 0.0),
                13.0,
                Icon::Play,
                theme.on_accent,
                1.7,
            );
        }
        text(
            &p,
            Pos2::new(rect.left(), rect.top() + CARD + 5.0),
            fit(&p, title, CARD, 11.8, Weight::Medium),
            11.8,
            Weight::Medium,
            theme.text,
        );
        text(
            &p,
            Pos2::new(rect.left(), rect.top() + CARD + 22.0),
            fit(&p, subtitle, CARD, 10.0, Weight::Regular),
            10.0,
            Weight::Regular,
            theme.text_faint,
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}


/// Cor de um bloco do esqueleto: uma onda de brilho que atravessa a tela.
fn shimmer(x_norm: f32, time: f64) -> Color32 {
    let wave = ((x_norm * TAU * 0.8) - time as f32 * 2.6).sin() * 0.5 + 0.5;
    Color32::from_white_alpha((9.0 + 20.0 * wave.powi(3)) as u8)
}

fn skel(p: &egui::Painter, rect: Rect, radius: u8, left: f32, width: f32, time: f64) {
    let x = ((rect.center().x - left) / width.max(1.0)).clamp(0.0, 1.0);
    p.rect_filled(rect, CornerRadius::same(radius), shimmer(x, time));
}

/// Esqueleto da busca: cabeçalho com spinner, uma fileira de cartões e linhas de
/// faixas, todos "respirando" enquanto o YouTube Music responde.
pub fn paint_search_skeleton(ui: &mut Ui, width: f32, query: &str, theme: &Theme) {
    let time = ui.input(|i| i.time);
    ui.ctx().request_repaint();
    let p = ui.painter().clone();

    let (head, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    crate::ui::spinner(
        &p,
        Pos2::new(head.left() + 9.0, head.center().y + 2.0),
        7.0,
        theme.accent,
        time,
        2.0,
    );
    let dots = ".".repeat(1 + (time * 2.5) as usize % 3);
    text(
        &p,
        Pos2::new(head.left() + 26.0, head.center().y - 5.0),
        crate::tr_fmt!("Buscando “{}”{}", "Searching “{}”{}", "Buscando “{}”{}", fit(&p, query, (width - 140.0).max(60.0), 11.5, Weight::Regular), dots),
        11.5,
        Weight::Regular,
        theme.text_dim,
    );

    // Cartões (artistas/álbuns).
    let (title, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    skel(
        &p,
        Rect::from_min_size(Pos2::new(title.left(), title.top() + 10.0), Vec2::new(92.0, 8.0)),
        4,
        title.left(),
        width,
        time,
    );
    const CARD: f32 = 124.0;
    let cards = (((width + 12.0) / (CARD + 12.0)).floor() as usize).clamp(1, 6);
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, CARD + 44.0), Sense::hover());
    for i in 0..cards {
        let x = row.left() + i as f32 * (CARD + 12.0);
        skel(&p, Rect::from_min_size(Pos2::new(x, row.top()), Vec2::splat(CARD)), 12, row.left(), width, time);
        skel(&p, Rect::from_min_size(Pos2::new(x, row.top() + CARD + 8.0), Vec2::new(CARD * 0.72, 9.0)), 4, row.left(), width, time);
        skel(&p, Rect::from_min_size(Pos2::new(x, row.top() + CARD + 25.0), Vec2::new(CARD * 0.46, 8.0)), 4, row.left(), width, time);
    }

    // Linhas de faixas.
    let (title, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    skel(
        &p,
        Rect::from_min_size(Pos2::new(title.left(), title.top() + 10.0), Vec2::new(110.0, 8.0)),
        4,
        title.left(),
        width,
        time,
    );
    for i in 0..6 {
        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 52.0), Sense::hover());
        let l = r.left();
        skel(&p, Rect::from_min_size(Pos2::new(l + 2.0, r.center().y - 20.0), Vec2::splat(40.0)), 8, l, width, time);
        let w1 = width * (0.24 + 0.05 * ((i * 3) % 4) as f32);
        let w2 = width * (0.14 + 0.03 * ((i * 5) % 3) as f32);
        skel(&p, Rect::from_min_size(Pos2::new(l + 54.0, r.center().y - 13.0), Vec2::new(w1, 10.0)), 5, l, width, time);
        skel(&p, Rect::from_min_size(Pos2::new(l + 54.0, r.center().y + 5.0), Vec2::new(w2, 8.0)), 4, l, width, time);
        skel(&p, Rect::from_min_size(Pos2::new(r.right() - 36.0, r.center().y - 4.0), Vec2::new(30.0, 8.0)), 4, l, width, time);
    }
}
