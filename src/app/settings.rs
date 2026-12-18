use crate::i18n::tr;
use crate::ui::{self, Theme, Weight};
use eframe::egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};

pub(crate) fn draw_shortcuts(ui: &mut Ui, body: Rect, theme: &Theme) {
    let p = ui.painter().clone();
    let p = &p;
    let rows = [
        (tr("Tocar / pausar"), tr("Espaço")),
        (tr("Faixa anterior"), "←"),
        (tr("Próxima faixa"), "→"),
        (tr("Buscar na biblioteca"), "Ctrl F"),
        (tr("Abrir ajustes"), "F3"),
        (tr("Fechar ajustes"), "Esc"),
    ];
    for (i, (label, key)) in rows.iter().enumerate() {
        let y = body.top() + i as f32 * 46.0;
        let row = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 38.0));
        p.rect(
            row,
            CornerRadius::same(7),
            if i % 2 == 0 { Color32::from_white_alpha(4) } else { Color32::TRANSPARENT },
            Stroke::NONE,
            StrokeKind::Inside,
        );
        ui::text(p, Pos2::new(row.left() + 14.0, row.center().y - 7.0), *label, 10.5, Weight::Regular, theme.text_dim);
        let kw = p.layout_no_wrap(key.to_string(), ui::font(9.5, Weight::Medium), theme.text_dim).size().x + 18.0;
        let key_rect = Rect::from_min_size(Pos2::new(row.right() - kw - 10.0, row.center().y - 11.0), Vec2::new(kw, 22.0));
        p.rect(key_rect, CornerRadius::same(5), theme.panel_hi, Stroke::new(1.0, theme.border), StrokeKind::Inside);
        ui::text_center(p, key_rect.center(), *key, 9.5, Weight::Medium, theme.text);
    }
}
