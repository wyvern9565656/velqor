//! Aba Aparência dos ajustes.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn draw_appearance(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) -> bool {
        let reset = false;
        let p = ui.painter().clone();
        let p = &p;
        let x = body.left();
        let w = body.width();

        text(
            p,
            Pos2::new(x, body.top()),
            tr("Cor de destaque"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );

        // Seletor S/V (o retângulo) + barra de matiz.
        let sv = Rect::from_min_size(Pos2::new(x, body.top() + 22.0), Vec2::new(176.0, 82.0));
        let hue_bar = Rect::from_min_size(Pos2::new(x, sv.bottom() + 7.0), Vec2::new(176.0, 9.0));
        let (mut h, mut s_v, mut v_v) = ui::rgb_to_hsv(ui::rgb(self.draft.accent));
        let pure = ui::rgb(ui::hsv_to_rgb(h, 1.0, 1.0));
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(sv.left_top(), Color32::WHITE);
        mesh.colored_vertex(sv.right_top(), pure);
        mesh.colored_vertex(sv.right_bottom(), Color32::BLACK);
        mesh.colored_vertex(sv.left_bottom(), Color32::BLACK);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        p.rect_stroke(sv, CornerRadius::same(6), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        p.circle_filled(
            Pos2::new(sv.left() + s_v * sv.width(), sv.top() + (1.0 - v_v) * sv.height()),
            7.0,
            ui::rgb(self.draft.accent),
        );
        p.circle_stroke(
            Pos2::new(sv.left() + s_v * sv.width(), sv.top() + (1.0 - v_v) * sv.height()),
            10.0,
            Stroke::new(1.5, Color32::WHITE),
        );
        // barra de matiz
        let stops = 24;
        for i in 0..stops {
            let t0 = i as f32 / stops as f32;
            let t1 = (i + 1) as f32 / stops as f32;
            let c0 = ui::rgb(ui::hsv_to_rgb(t0, 1.0, 1.0));
            let c1 = ui::rgb(ui::hsv_to_rgb(t1, 1.0, 1.0));
            let a = Rect::from_min_max(
                Pos2::new(hue_bar.left() + t0 * hue_bar.width(), hue_bar.top()),
                Pos2::new(hue_bar.left() + t1 * hue_bar.width(), hue_bar.bottom()),
            );
            ui::gradient(p, a, c0, c1);
        }
        p.rect_stroke(hue_bar, CornerRadius::same(4), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        p.circle_filled(
            Pos2::new(hue_bar.left() + h * hue_bar.width(), hue_bar.center().y),
            6.0,
            Color32::WHITE,
        );
        p.circle_stroke(
            Pos2::new(hue_bar.left() + h * hue_bar.width(), hue_bar.center().y),
            6.0,
            Stroke::new(1.0, Color32::BLACK),
        );
        let sv_hit = ui.interact(sv, ui.scope_id().with("sv-picker"), Sense::click_and_drag());
        if sv_hit.clicked() || sv_hit.dragged() {
            if let Some(pos) = sv_hit.interact_pointer_pos() {
                s_v = ((pos.x - sv.left()) / sv.width()).clamp(0.0, 1.0);
                v_v = (1.0 - (pos.y - sv.top()) / sv.height()).clamp(0.0, 1.0);
                self.draft.accent = ui::hsv_to_rgb(h, s_v, v_v);
                self.accent_hex = hex(self.draft.accent);
            }
        }
        let hue_hit = ui.interact(
            hue_bar.expand2(Vec2::new(0.0, 8.0)),
            ui.scope_id().with("hue-picker"),
            Sense::click_and_drag(),
        );
        if hue_hit.clicked() || hue_hit.dragged() {
            if let Some(pos) = hue_hit.interact_pointer_pos() {
                h = ((pos.x - hue_bar.left()) / hue_bar.width()).clamp(0.0, 0.9999);
                self.draft.accent = ui::hsv_to_rgb(h, s_v, v_v);
                self.accent_hex = hex(self.draft.accent);
            }
        }

        let sw_x = x + 214.0;
        let sw_y = body.top() + 30.0;
        for (i, (_, color)) in ACCENT_PRESETS.iter().enumerate() {
            let c = Pos2::new(sw_x + i as f32 * 35.0 + 12.0, sw_y);
            let selected = self.draft.accent == *color;
            if selected {
                p.circle_stroke(c, 14.0, Stroke::new(1.5, theme.text));
            }
            p.circle_filled(c, 11.5, ui::rgb(*color));
            let id = ui.scope_id().with(("accent-swatch", i));
            let resp = ui
                .interact(
                    Rect::from_center_size(c, Vec2::splat(26.0)),
                    id,
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.accent = *color;
                self.accent_hex = hex(*color);
            }
        }

        let hex_rect = Rect::from_min_size(
            Pos2::new(sw_x, sw_y + 28.0),
            Vec2::new(w - (sw_x - x) - 44.0, 30.0),
        );
        p.rect(
            hex_rect,
            CornerRadius::same(7),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let hex_edit = egui::TextEdit::singleline(&mut self.accent_hex)
            .font(font(11.0, Weight::Regular))
            .text_color(theme.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(10, 7))
            // Preenche a caixa para o texto ficar centralizado nela.
            .min_size(Vec2::new(0.0, hex_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(hex_rect.width() - 10.0);
        let hex_resp = ui.put(hex_rect, hex_edit);
        if hex_resp.changed() {
            if let Some(c) = parse_hex(&self.accent_hex) {
                self.draft.accent = c;
            }
        }
        // Modo vidro e opacidade (o mesmo controle usado pelo player).
        let accent = ui::rgb(self.draft.accent);
        let glass_on = self.draft.glass;
        let gy = hex_rect.bottom() + 14.0;
        let switch = Rect::from_min_size(Pos2::new(sw_x, gy + 4.0), Vec2::new(38.0, 20.0));
        p.rect_filled(
            switch,
            CornerRadius::same(10),
            if glass_on { accent } else { theme.panel_hi },
        );
        let knob_x = if glass_on {
            switch.right() - 10.0
        } else {
            switch.left() + 10.0
        };
        p.circle_filled(
            Pos2::new(knob_x, switch.center().y),
            7.0,
            if glass_on {
                Color32::WHITE
            } else {
                theme.text_faint
            },
        );
        text(
            p,
            Pos2::new(switch.right() + 10.0, switch.center().y - 7.5),
            tr("Modo vidro"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let toggle_hit = ui
            .interact(
                Rect::from_min_size(Pos2::new(sw_x, gy), Vec2::new(160.0, 28.0)),
                ui.scope_id().with("glass-toggle"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if toggle_hit.clicked() {
            self.draft.glass = !glass_on;
        }

        // Cores dinâmicas: painéis, cards e player seguem a capa que toca.
        // Fica na mesma linha do Modo vidro, à direita.
        let dyn_on = self.draft.dynamic_colors;
        let dyn_switch =
            Rect::from_min_size(Pos2::new(sw_x + 178.0, gy + 4.0), Vec2::new(38.0, 20.0));
        p.rect_filled(
            dyn_switch,
            CornerRadius::same(10),
            if dyn_on { accent } else { theme.panel_hi },
        );
        p.circle_filled(
            Pos2::new(
                if dyn_on { dyn_switch.right() - 10.0 } else { dyn_switch.left() + 10.0 },
                dyn_switch.center().y,
            ),
            7.0,
            if dyn_on { Color32::WHITE } else { theme.text_faint },
        );
        text(
            p,
            Pos2::new(dyn_switch.right() + 10.0, dyn_switch.center().y - 7.5),
            tr("Cores da capa"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let dyn_hit = ui
            .interact(
                Rect::from_min_size(Pos2::new(sw_x + 172.0, gy), Vec2::new(140.0, 28.0)),
                ui.scope_id().with("dynamic-colors-toggle"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(
                tr("Ligado: painéis, cards e o player mudam de cor conforme a capa da música.\nDesligado: usam só a cor de destaque."),
            );
        if dyn_hit.clicked() {
            self.draft.dynamic_colors = !dyn_on;
        }

        let oy = gy + 38.0;
        let opacity = self.draft.glass_opacity.clamp(0.0, 1.0);
        let track_w = (w - (sw_x - x)).clamp(120.0, 240.0);
        text(
            p,
            Pos2::new(sw_x, oy),
            tr("Opacidade"),
            10.5,
            Weight::Medium,
            if glass_on {
                theme.text_dim
            } else {
                theme.text_faint
            },
        );
        text_right(
            p,
            Pos2::new(sw_x + track_w, oy),
            format!("{:.0}%", opacity * 100.0),
            10.5,
            Weight::Medium,
            if glass_on { accent } else { theme.text_faint },
        );
        let bar = Rect::from_min_size(Pos2::new(sw_x, oy + 22.0), Vec2::new(track_w, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), theme.panel_hi);
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * opacity, 4.0)),
            CornerRadius::same(2),
            if glass_on { accent } else { theme.text_faint },
        );
        p.circle_filled(
            Pos2::new(bar.left() + bar.width() * opacity, bar.center().y),
            6.0,
            theme.text,
        );
        let opacity_hit = ui.interact(
            bar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("glass-opacity"),
            Sense::click_and_drag(),
        );
        if opacity_hit.clicked() || opacity_hit.dragged() {
            if let Some(pos) = opacity_hit.interact_pointer_pos() {
                let v = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                self.draft.glass_opacity = v;
            }
        }

        // background colour
        let by = body.top() + 156.0;
        text(
            p,
            Pos2::new(x, by),
            tr("Cor de fundo"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        for (i, (_, color)) in BACKGROUND_PRESETS.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(x + i as f32 * 40.0, by + 20.0),
                Vec2::new(32.0, 28.0),
            );
            p.rect(
                rect,
                CornerRadius::same(6),
                ui::rgb(*color),
                Stroke::new(
                    if self.draft.background == *color {
                        1.5
                    } else {
                        1.0
                    },
                    if self.draft.background == *color {
                        accent
                    } else {
                        theme.border
                    },
                ),
                StrokeKind::Inside,
            );
            let id = ui.scope_id().with(("bg-swatch", i));
            let resp = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.background = *color;
                self.bg_hex = hex(*color);
            }
        }
        let bg_hex_rect =
            Rect::from_min_size(Pos2::new(x + w - 142.0, by + 20.0), Vec2::new(142.0, 28.0));
        p.rect(
            bg_hex_rect,
            CornerRadius::same(6),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let bg_edit = egui::TextEdit::singleline(&mut self.bg_hex)
            .font(font(10.5, Weight::Regular))
            .text_color(theme.text_dim)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(9, 6))
            .min_size(Vec2::new(0.0, bg_hex_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(112.0);
        let bg_resp = ui.put(
            Rect::from_min_max(
                bg_hex_rect.min,
                Pos2::new(bg_hex_rect.right() - 8.0, bg_hex_rect.bottom()),
            ),
            bg_edit,
        );
        if bg_resp.changed() {
            if let Some(c) = parse_hex(&self.bg_hex) {
                self.draft.background = c;
            }
        }

        // preview
        let py = by + 56.0;
        text(
            p,
            Pos2::new(x, py),
            tr("Pré-visualização"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let preview = Rect::from_min_size(Pos2::new(x, py + 20.0), Vec2::new(w, 200.0));
        let mock_bg = ui::rgb(self.draft.background);
        let accent = ui::rgb(self.draft.accent);
        p.rect(
            preview,
            CornerRadius::same(8),
            mock_bg,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );

        // Miniatura da aplicação: mesma hierarquia da tela inicial.
        let nav_w = (preview.width() * 0.19).clamp(82.0, 104.0);
        let queue_w = (preview.width() * 0.22).clamp(92.0, 126.0);
        let header_h = 26.0;
        let player_h = 38.0;
        let nav = Rect::from_min_max(
            preview.min,
            Pos2::new(preview.left() + nav_w, preview.bottom()),
        );
        p.rect_filled(
            Rect::from_min_max(
                nav.min,
                Pos2::new(nav.right(), nav.bottom()),
            ),
            CornerRadius { nw: 8, ne: 0, sw: 8, se: 0 },
            mix(mock_bg, [255, 255, 255], 0.025),
        );
        p.vline(nav.right(), nav.y_range(), Stroke::new(1.0, alpha(theme.border_soft, 110)));
        p.circle_filled(Pos2::new(nav.left() + 13.0, nav.top() + 14.0), 8.0, alpha(accent, 55));
        icon(p, Pos2::new(nav.left() + 13.0, nav.top() + 14.0), 7.0, Icon::Music, accent, 1.4);
        text(p, Pos2::new(nav.left() + 25.0, nav.top() + 8.0), "Velqor", 8.5, Weight::Bold, theme.text);
        text(p, Pos2::new(nav.left() + 25.0, nav.top() + 18.0), "SD PLAYER", 4.8, Weight::Bold, theme.text_faint);
        text(p, Pos2::new(nav.left() + 8.0, nav.top() + 31.0), tr("MENU"), 5.0, Weight::SemiBold, theme.text_faint);
        for (i, (label, selected)) in [
            ("Início", true),
            ("Curtidas", false),
            ("Playlists", false),
            ("Histórico", false),
            ("Biblioteca", false),
        ].iter().enumerate() {
            let y = nav.top() + 45.0 + i as f32 * 18.0;
            if *selected {
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(nav.left() + 6.0, y - 5.0), Vec2::new(nav.width() - 12.0, 16.0)),
                    CornerRadius::same(4),
                    alpha(accent, 46),
                );
                p.vline(nav.left() + 6.0, (y - 5.0)..=(y + 11.0), Stroke::new(2.0, accent));
            }
            icon(p, Pos2::new(nav.left() + 13.0, y + 3.0), 7.0, if i == 0 { Icon::Home } else { Icon::Music }, if *selected { accent } else { theme.text_faint }, 1.4);
            text(p, Pos2::new(nav.left() + 24.0, y - 3.0), label, 7.2, if *selected { Weight::Medium } else { Weight::Regular }, if *selected { accent } else { theme.text_faint });
        }

        let content = Rect::from_min_max(
            Pos2::new(nav.right(), preview.top()),
            Pos2::new(preview.right(), preview.bottom() - player_h),
        );
        p.rect_filled(content, CornerRadius::same(0), mock_bg);

        let queue = Rect::from_min_max(
            Pos2::new(content.right() - queue_w, content.top()),
            content.max,
        );
        p.vline(queue.left(), queue.y_range(), Stroke::new(1.0, alpha(theme.border_soft, 90)));
        p.rect_filled(Rect::from_min_size(Pos2::new(queue.left(), queue.top()), Vec2::new(queue.width(), header_h)), CornerRadius::same(0), alpha(theme.panel_hi, 45));

        let main = Rect::from_min_max(
            content.min,
            Pos2::new(queue.left(), content.bottom()),
        );
        p.rect_filled(
            Rect::from_min_size(main.min, Vec2::new(main.width(), header_h)),
            CornerRadius::same(0),
            alpha(theme.panel_hi, 35),
        );
        p.rect_filled(
            Rect::from_min_size(Pos2::new(main.left() + 8.0, main.top() + 5.0), Vec2::new((main.width() * 0.58).min(190.0).max(70.0), 16.0)),
            CornerRadius::same(5),
            alpha(theme.text_faint, 18),
        );
        text(p, Pos2::new(main.left() + 14.0, main.top() + 9.0), tr("Buscar músicas, artistas, álbuns, playlists"), 6.2, Weight::Regular, theme.text_faint);
        p.circle_filled(Pos2::new(main.right() - 12.0, main.top() + 13.0), 7.0, alpha(theme.text_faint, 28));
        icon(p, Pos2::new(main.right() - 12.0, main.top() + 13.0), 6.0, Icon::Gear, theme.text_faint, 1.4);

        text(p, Pos2::new(main.left() + 12.0, main.top() + header_h + 8.0), tr("Boa tarde"), 13.0, Weight::Bold, theme.text);
        text(p, Pos2::new(main.left() + 12.0, main.top() + header_h + 24.0), tr("Sua coleção local e o YouTube Music"), 6.5, Weight::Regular, theme.text_faint);

        let quick_y = main.top() + header_h + 37.0;
        let quick_gap = 6.0;
        let quick_w = (main.width() - 30.0 - quick_gap * 2.0) / 3.0;
        let quick_h = 24.0;
        for i in 0..3 {
            let x = main.left() + 12.0 + i as f32 * (quick_w + quick_gap);
            p.rect(
                Rect::from_min_size(Pos2::new(x, quick_y), Vec2::new(quick_w, quick_h)),
                CornerRadius::same(5),
                alpha(theme.panel_hi, 170),
                Stroke::new(1.0, alpha(theme.border_soft, 70)),
                StrokeKind::Inside,
            );
            p.rect_filled(Rect::from_min_size(Pos2::new(x, quick_y), Vec2::new(24.0, quick_h)), CornerRadius { nw: 5, ne: 0, sw: 5, se: 0 }, if i == 0 { accent } else { alpha(accent, 95) });
            p.rect_filled(Rect::from_min_size(Pos2::new(x + 31.0, quick_y + 7.0), Vec2::new((quick_w - 38.0).max(12.0), 3.0)), CornerRadius::same(2), alpha(theme.text, 170));
            p.rect_filled(Rect::from_min_size(Pos2::new(x + 31.0, quick_y + 14.0), Vec2::new((quick_w * 0.45).max(8.0), 2.0)), CornerRadius::same(1), alpha(theme.text_faint, 130));
        }

        text(p, Pos2::new(main.left() + 12.0, quick_y + quick_h + 10.0), tr("TOCADAS RECENTEMENTE"), 6.2, Weight::SemiBold, theme.text_dim);
        let recent_y = quick_y + quick_h + 20.0;
        let recent_gap = 7.0;
        let recent_w = ((main.width() - 24.0 - recent_gap * 5.0) / 6.0).max(30.0);
        let recent_count = ((main.width() - 24.0 + recent_gap) / (recent_w + recent_gap)).floor() as usize;
        let recent_count = recent_count.min(6);
        for i in 0..recent_count {
            let x = main.left() + 12.0 + i as f32 * (recent_w + recent_gap);
            p.rect_filled(
                Rect::from_min_size(Pos2::new(x, recent_y), Vec2::new(recent_w, 34.0)),
                CornerRadius::same(5),
                mix(mock_bg, [255, 255, 255], if i == 0 { 0.09 } else { 0.055 }),
            );
            p.rect_filled(
                Rect::from_min_size(Pos2::new(x + 3.0, recent_y + 3.0), Vec2::splat(28.0)),
                CornerRadius::same(4),
                if i == 0 { accent } else { alpha(accent, 75 + (i as u8 * 12).min(80)) },
            );
            p.rect_filled(Rect::from_min_size(Pos2::new(x, recent_y + 38.0), Vec2::new(recent_w * 0.78, 2.0)), CornerRadius::same(1), alpha(theme.text, 150));
            p.rect_filled(Rect::from_min_size(Pos2::new(x, recent_y + 43.0), Vec2::new(recent_w * 0.52, 2.0)), CornerRadius::same(1), alpha(theme.text_faint, 120));
        }

        text(p, Pos2::new(queue.left() + 8.0, queue.top() + 8.0), "Fila", 7.5, Weight::SemiBold, theme.text);
        for i in 0..5 {
            let y = queue.top() + header_h + 7.0 + i as f32 * 18.0;
            p.rect_filled(Rect::from_min_size(Pos2::new(queue.left() + 8.0, y), Vec2::splat(12.0)), CornerRadius::same(3), if i == 0 { accent } else { alpha(accent, 70) });
            p.rect_filled(Rect::from_min_size(Pos2::new(queue.left() + 25.0, y + 2.0), Vec2::new((queue.width() - 32.0).max(10.0), 2.0)), CornerRadius::same(1), alpha(theme.text, 145));
            p.rect_filled(Rect::from_min_size(Pos2::new(queue.left() + 25.0, y + 7.0), Vec2::new((queue.width() * 0.50).max(8.0), 2.0)), CornerRadius::same(1), alpha(theme.text_faint, 110));
        }

        let player = Rect::from_min_max(
            Pos2::new(nav.right(), preview.bottom() - player_h),
            Pos2::new(preview.right(), preview.bottom()),
        );
        p.rect_filled(
            player,
            CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 },
            mix(mock_bg, [255, 255, 255], 0.045),
        );
        p.hline(player.left()..=player.right(), player.top(), Stroke::new(1.0, alpha(theme.border_soft, 130)));
        p.rect_filled(
            Rect::from_min_size(Pos2::new(player.left() + 12.0, player.top() + 7.0), Vec2::splat(24.0)),
            CornerRadius::same(5),
            alpha(accent, 55),
        );
        icon(p, Pos2::new(player.left() + 24.0, player.top() + 19.0), 12.0, Icon::Music, accent, 1.4);
        let (ptitle, partist) = self
            .current()
            .map(|t| (t.title.clone(), t.artist.clone()))
            .unwrap_or_else(|| (tr("Nada tocando").into(), "Velqor".into()));
        text(p, Pos2::new(player.left() + 43.0, player.top() + 8.0), fit(p, &ptitle, (player.width() * 0.22).max(60.0), 8.5, Weight::Medium), 8.5, Weight::Medium, theme.text);
        text(p, Pos2::new(player.left() + 43.0, player.top() + 22.0), fit(p, &partist, (player.width() * 0.22).max(60.0), 7.0, Weight::Regular), 7.0, Weight::Regular, theme.text_faint);
        let progress = Rect::from_min_size(
            Pos2::new(player.left() + player.width() * 0.36, player.center().y),
            Vec2::new(player.width() * 0.31, 3.0),
        );
        p.rect_filled(progress, CornerRadius::same(2), alpha(theme.text_faint, 55));
        p.rect_filled(Rect::from_min_size(progress.min, Vec2::new(progress.width() * 0.62, progress.height())), CornerRadius::same(2), accent);
        p.circle_filled(Pos2::new(progress.left() + progress.width() * 0.62, progress.center().y), 4.0, accent);
        p.circle_filled(Pos2::new(player.right() - 24.0, player.center().y), 13.0, accent);
        icon(p, Pos2::new(player.right() - 24.0, player.center().y), 10.0, if self.playback.playing { Icon::Pause } else { Icon::Play }, theme.on_accent, 1.8);

        // wallpaper
        let wy = py + 236.0;
        text(
            p,
            Pos2::new(x, wy),
            tr("Papel de parede"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let input_w = (w - 180.0).max(120.0);
        let input_rect = Rect::from_min_size(Pos2::new(x, wy + 20.0), Vec2::new(input_w, 28.0));
        p.rect(
            input_rect,
            CornerRadius::same(6),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let wallpaper_edit = egui::TextEdit::singleline(&mut self.wallpaper_input)
            .hint_text(tr("Caminho da imagem ou GIF"))
            .font(font(10.0, Weight::Regular))
            .text_color(theme.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(9, 6))
            .min_size(Vec2::new(0.0, input_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(input_w - 16.0);
        let wallpaper_resp = ui.put(
            Rect::from_min_max(
                input_rect.min,
                Pos2::new(input_rect.right() - 6.0, input_rect.bottom()),
            ),
            wallpaper_edit,
        );
        let apply_rect = Rect::from_min_size(
            Pos2::new(input_rect.right() + 6.0, wy + 20.0),
            Vec2::new(78.0, 28.0),
        );
        let mut apply =
            wallpaper_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if button(ui, apply_rect, tr("Aplicar"), ButtonKind::Primary, theme).clicked() {
            apply = true;
        }
        let remove_rect = Rect::from_min_size(
            Pos2::new(apply_rect.right() + 6.0, wy + 20.0),
            Vec2::new(78.0, 28.0),
        );
        if self.wallpaper.is_some()
            && button(ui, remove_rect, tr("Remover"), ButtonKind::Outline, theme).clicked()
        {
            self.clear_wallpaper();
        }
        if apply {
            let raw = self.wallpaper_input.clone();
            self.apply_wallpaper(ui.ctx(), &raw);
        }
        text(
            p,
            Pos2::new(x, wy + 54.0),
            tr("PNG, JPG, WebP ou GIF. Também dá para arrastar o arquivo para a janela."),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        reset
    }
}
