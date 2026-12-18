//! Aba Idioma dos ajustes.

use super::*;
use crate::i18n::{self, Lang};

impl VelqorApp {
    pub(super) fn draw_language_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let x = body.left();
        let w = body.width();
        text(&p, Pos2::new(x, body.top()), tr("Escolha o idioma do Velqor"), 11.5, Weight::Medium, theme.text_dim);

        let current = Lang::from_code(&self.draft.language);
        let mut y = body.top() + 28.0;
        for lang in Lang::ALL {
            let row = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w.min(460.0), 52.0));
            let resp = ui
                .interact(row, ui.scope_id().with(("language", lang.code())), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let selected = lang == current;
            p.rect(
                row,
                CornerRadius::same(12),
                if selected {
                    alpha(theme.accent, 28)
                } else if resp.hovered() {
                    theme.panel_hi
                } else {
                    Color32::from_white_alpha(8)
                },
                Stroke::new(1.0, if selected { alpha(theme.accent, 160) } else { theme.border_soft }),
                StrokeKind::Inside,
            );
            // marcador de seleção (rádio)
            let dot = Pos2::new(row.left() + 26.0, row.center().y);
            p.circle_stroke(dot, 8.0, Stroke::new(1.5, if selected { theme.accent } else { theme.text_faint }));
            if selected {
                p.circle_filled(dot, 4.0, theme.accent);
            }
            text(&p, Pos2::new(row.left() + 52.0, row.center().y - 9.0), lang.native_name(), 14.0, Weight::Medium, theme.text);
            text_right(
                &p,
                Pos2::new(row.right() - 18.0, row.center().y - 6.0),
                lang.code().to_uppercase(),
                10.5,
                Weight::SemiBold,
                theme.text_faint,
            );
            if resp.clicked() && !selected {
                self.draft.language = lang.code().to_string();
                // Vale na hora; "Cancelar" volta ao idioma salvo.
                i18n::set_lang(lang);
            }
            y += 60.0;
        }

        text(
            &p,
            Pos2::new(x, y + 6.0),
            ui::fit(&p, tr("A troca vale na hora. Textos que vêm do YouTube Music mudam de idioma ao reiniciar o Velqor."), w.min(560.0), 10.5, Weight::Regular),
            10.5,
            Weight::Regular,
            theme.text_faint,
        );
    }
}
