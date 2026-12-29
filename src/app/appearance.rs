//! Aba Aparência dos ajustes.

use crate::i18n::tr;
use crate::model::{DisplayMode, FontFamily};
use super::*;

impl VelqorApp {
    /// Aba Aparência, em cartões: Cores → Pré-visualização → Efeitos → Papel de parede.
    pub(super) fn draw_appearance(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) -> bool {
        const PAD: f32 = 16.0;
        let p = ui.painter().clone();
        let p = &p;
        let x = body.left();
        let w = body.width();
        let accent = ui::rgb(self.draft.accent);

        // ================= Cores =================
        let y0 = body.top();
        let cores_h = 188.0;
        section_card(
            p,
            Rect::from_min_size(Pos2::new(x, y0), Vec2::new(w, cores_h)),
            tr("Cores"),
            theme,
        );
        let ct = y0 + 40.0;

        // Seletor S/V + barra de matiz (coluna da esquerda).
        let sv = Rect::from_min_size(Pos2::new(x + PAD, ct), Vec2::new(176.0, 108.0));
        let hue_bar = Rect::from_min_size(Pos2::new(x + PAD, sv.bottom() + 10.0), Vec2::new(176.0, 10.0));
        let (mut h, mut s_v, mut v_v) = ui::rgb_to_hsv(ui::rgb(self.draft.accent));
        let pure_c = ui::rgb(ui::hsv_to_rgb(h, 1.0, 1.0));
        // Gradiente recortado nos cantos arredondados (a malha não respeita
        // o CornerRadius sozinha, por isso é montada coluna a coluna).
        rounded_gradient(p, sv, 6.0, |tx, ty| {
            let v = 1.0 - ty;
            let ch = |white: u8, pure: u8| {
                (v * ((1.0 - tx) * white as f32 + tx * pure as f32))
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            Color32::from_rgb(ch(255, pure_c.r()), ch(255, pure_c.g()), ch(255, pure_c.b()))
        });
        p.rect_stroke(sv, CornerRadius::same(6), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        let sv_knob = Pos2::new(sv.left() + s_v * sv.width(), sv.top() + (1.0 - v_v) * sv.height());
        p.circle_filled(sv_knob, 7.0, ui::rgb(self.draft.accent));
        p.circle_stroke(sv_knob, 10.0, Stroke::new(1.5, Color32::WHITE));
        // barra de matiz: pílula de verdade, com as duas pontas redondas
        rounded_gradient(p, hue_bar, 5.0, |tx, _| {
            ui::rgb(ui::hsv_to_rgb(tx.min(0.9999), 1.0, 1.0))
        });
        p.rect_stroke(hue_bar, CornerRadius::same(5), Stroke::new(1.0, alpha(theme.border, 180)), StrokeKind::Inside);
        let hue_knob = Pos2::new(
            (hue_bar.left() + h * hue_bar.width()).clamp(hue_bar.left() + 5.0, hue_bar.right() - 5.0),
            hue_bar.center().y,
        );
        p.circle_filled(hue_knob, 7.0, pure_c);
        p.circle_stroke(hue_knob, 7.0, Stroke::new(2.0, Color32::WHITE));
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


        // Coluna da direita: três linhas com o mesmo ritmo (rótulo, amostras, hex).
        let rx = x + PAD + 176.0 + 26.0;
        let rw = x + w - PAD - rx;
        let hex_w = 96.0;
        let hex_x = rx + rw - hex_w;

        // Destaque
        let r0 = ct;
        text(p, Pos2::new(rx, r0), tr("Cor de destaque"), 10.0, Weight::Medium, theme.text_dim);
        for (i, (_, color)) in ACCENT_PRESETS.iter().enumerate() {
            let c = Pos2::new(rx + 11.0 + i as f32 * 30.0, r0 + 30.0);
            if self.draft.accent == *color {
                p.circle_stroke(c, 14.0, Stroke::new(1.5, theme.text));
            }
            p.circle_filled(c, 10.5, ui::rgb(*color));
            let resp = ui
                .interact(
                    Rect::from_center_size(c, Vec2::splat(26.0)),
                    ui.scope_id().with(("accent-swatch", i)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.accent = *color;
                self.accent_hex = hex(*color);
            }
        }
        let accent_hex_rect = Rect::from_min_size(Pos2::new(hex_x, r0 + 17.0), Vec2::new(hex_w, 26.0));
        if hex_field(ui, p, accent_hex_rect, &mut self.accent_hex, theme) {
            if let Some(c) = parse_hex(&self.accent_hex) {
                self.draft.accent = c;
            }
        }

        // Fundo
        let r1 = ct + 46.0;
        text(p, Pos2::new(rx, r1), tr("Cor de fundo"), 10.0, Weight::Medium, theme.text_dim);
        for (i, (_, color)) in BACKGROUND_PRESETS.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(rx + i as f32 * 34.0, r1 + 18.0), Vec2::new(26.0, 24.0));
            let selected = self.draft.background == *color;
            p.rect(
                rect,
                CornerRadius::same(6),
                ui::rgb(*color),
                Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { accent } else { theme.border }),
                StrokeKind::Inside,
            );
            let resp = ui
                .interact(rect, ui.scope_id().with(("bg-swatch", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.background = *color;
                self.bg_hex = hex(*color);
            }
        }
        let bg_hex_rect = Rect::from_min_size(Pos2::new(hex_x, r1 + 17.0), Vec2::new(hex_w, 26.0));
        if hex_field(ui, p, bg_hex_rect, &mut self.bg_hex, theme) {
            if let Some(c) = parse_hex(&self.bg_hex) {
                self.draft.background = c;
            }
        }

        // Ícone do app: segue o destaque ou cor própria.
        let r2 = ct + 92.0;
        text(p, Pos2::new(rx, r2), tr("Cor do ícone"), 10.0, Weight::Medium, theme.text_dim);
        let mut logo_opts: Vec<Option<[u8; 3]>> = vec![None, Some([255, 255, 255]), Some([150, 158, 172])];
        logo_opts.extend(ACCENT_PRESETS.iter().map(|(_, c)| Some(*c)));
        for (i, opt) in logo_opts.iter().enumerate() {
            let c = Pos2::new(rx + 11.0 + i as f32 * 30.0, r2 + 30.0);
            if self.draft.logo_color == *opt {
                p.circle_stroke(c, 14.0, Stroke::new(1.5, theme.text));
            }
            match opt {
                Some(col) => {
                    p.circle_filled(c, 10.0, ui::rgb(*col));
                }
                None => {
                    // "Segue o destaque": disco com miolo vazado.
                    p.circle_filled(c, 10.0, accent);
                    p.circle_filled(c, 5.5, mix(theme.bg, [255, 255, 255], 0.05));
                    p.circle_filled(c, 2.5, accent);
                }
            }
            let resp = ui
                .interact(
                    Rect::from_center_size(c, Vec2::splat(26.0)),
                    ui.scope_id().with(("logo-swatch", i)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if opt.is_none() {
                    tr("Segue a cor de destaque")
                } else {
                    tr("Cor fixa para o ícone")
                });
            if resp.clicked() {
                self.draft.logo_color = *opt;
            }
        }

        // ================= Pré-visualização =================
        let y1 = y0 + cores_h + 16.0;
        text(p, Pos2::new(x, y1), tr("Pré-visualização"), 11.5, Weight::SemiBold, theme.text);
        let k = w / MOCK_W;
        let preview = Rect::from_min_size(Pos2::new(x, y1 + 22.0), Vec2::new(w, MOCK_H * k));
        let (ptitle, partist) = self
            .current()
            .map(|t| (t.title.clone(), t.artist.clone()))
            .unwrap_or_else(|| (tr("Nada tocando").into(), "Velqor".into()));
        let mock_theme = Theme::new(self.draft.accent, self.draft.background);
        draw_mini_player(
            p,
            preview,
            &mock_theme,
            self.draft.background,
            self.draft.logo_color.map(ui::rgb).unwrap_or(accent),
            (ptitle.as_str(), partist.as_str()),
            self.playback.playing,
            self.volume,
        );

        // ================= Efeitos =================
        let y2 = preview.bottom() + 16.0;
        section_card(
            p,
            Rect::from_min_size(Pos2::new(x, y2), Vec2::new(w, EFFECTS_H)),
            tr("Efeitos"),
            theme,
        );
        let gy = y2 + 40.0;
        if toggle_switch(ui, p, Pos2::new(x + PAD, gy), self.draft.glass, tr("Modo vidro"), "glass-toggle", accent, theme, None) {
            self.draft.glass = !self.draft.glass;
        }
        if toggle_switch(
            ui,
            p,
            Pos2::new(x + w * 0.5, gy),
            self.draft.dynamic_colors,
            tr("Cores da capa"),
            "dynamic-colors-toggle",
            accent,
            theme,
            Some(tr("Ligado: painéis, cards e o player mudam de cor conforme a capa da música.\nDesligado: usam só a cor de destaque.")),
        ) {
            self.draft.dynamic_colors = !self.draft.dynamic_colors;
        }
        let glass_on = self.draft.glass;
        let oy = gy + 38.0;
        let opacity = self.draft.glass_opacity.clamp(0.0, 1.0);
        let tw = w - 2.0 * PAD;
        let label_col = if glass_on { theme.text_dim } else { theme.text_faint };
        text(p, Pos2::new(x + PAD, oy), tr("Opacidade"), 10.5, Weight::Medium, label_col);
        text_right(
            p,
            Pos2::new(x + PAD + tw, oy),
            format!("{:.0}%", opacity * 100.0),
            10.5,
            Weight::Medium,
            if glass_on { accent } else { theme.text_faint },
        );
        let bar = Rect::from_min_size(Pos2::new(x + PAD, oy + 26.0), Vec2::new(tw, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), theme.panel_hi);
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * opacity, 4.0)),
            CornerRadius::same(2),
            if glass_on { accent } else { theme.text_faint },
        );
        p.circle_filled(Pos2::new(bar.left() + bar.width() * opacity, bar.center().y), 6.0, theme.text);
        let opacity_hit = ui.interact(
            bar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("glass-opacity"),
            Sense::click_and_drag(),
        );
        if opacity_hit.clicked() || opacity_hit.dragged() {
            if let Some(pos) = opacity_hit.interact_pointer_pos() {
                self.draft.glass_opacity = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
            }
        }

        // Modo de exibição.
        let my = oy + 44.0;
        text(p, Pos2::new(x + PAD, my), tr("Modo de exibição"), 10.5, Weight::Medium, theme.text_dim);
        let modes = [
            (DisplayMode::Glass, tr("Vidro")),
            (DisplayMode::Solid, tr("Sólido")),
            (DisplayMode::Translucent, tr("Translúcido")),
            (DisplayMode::Dark, tr("Escuro")),
        ];
        let mut mx = x + PAD;
        for (mode, label) in modes {
            let label_w = p
                .layout_no_wrap(label.to_string(), ui::font(9.0, Weight::Regular), theme.text)
                .size()
                .x
                + 22.0;
            let r = Rect::from_min_size(Pos2::new(mx, my + 16.0), Vec2::new(label_w, 22.0));
            let active = self.draft.display_mode == mode;
            let hovered = ui
                .interact(
                    r,
                    ui.scope_id().with(("display-mode", format!("{:?}", mode))),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .hovered();
            p.rect(
                r,
                CornerRadius::same(6),
                if active {
                    alpha(theme.accent, 40)
                } else if hovered {
                    Color32::from_white_alpha(10)
                } else {
                    theme.panel_hi
                },
                Stroke::new(
                    1.0,
                    if active { alpha(theme.accent, 160) } else { theme.border_soft },
                ),
                StrokeKind::Inside,
            );
            ui::text_center(
                p,
                r.center(),
                label,
                9.0,
                Weight::Medium,
                if active { theme.accent } else { theme.text_dim },
            );
            if hovered && ui.input(|i| i.pointer.any_click()) {
                if self.draft.display_mode != mode {
                    self.draft.display_mode = mode;
                }
            }
            mx += label_w + 6.0;
        }

        // Cor do vidro (só aplica nos modos vidro/translúcido).
        let cy = my + 50.0;
        let glass_active = matches!(
            self.draft.display_mode,
            DisplayMode::Glass | DisplayMode::Translucent
        );
        let glass_col = ui::rgb(self.draft.glass_color);
        text(p, Pos2::new(x + PAD, cy), tr("Cor do vidro"), 10.5, Weight::Medium, if glass_active { theme.text_dim } else { theme.text_faint });
        let sw = Rect::from_center_size(
            Pos2::new(x + PAD + 22.0, cy + 22.0),
            Vec2::splat(20.0),
        );
        let glass_sel = self.draft.display_mode == DisplayMode::Glass || self.draft.display_mode == DisplayMode::Translucent;
        p.rect_filled(sw, CornerRadius::same(5), if glass_sel { glass_col } else { Color32::from_black_alpha(40) });
        p.rect_stroke(sw, CornerRadius::same(5), Stroke::new(1.0, theme.border_soft), StrokeKind::Inside);
        let sw_hit = ui.interact(
            sw.expand(4.0),
            ui.scope_id().with("glass-color"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
        if sw_hit.clicked() && glass_sel {
            // Abre um seletor de matiz simples: ciclo pelas cores de destaque.
            let hues = ACCENT_PRESETS;
            let idx = hues
                .iter()
                .position(|(_, c)| *c == self.draft.glass_color)
                .unwrap_or(0);
            let next = hues[(idx + 1) % hues.len()].1;
            self.draft.glass_color = next;
        }
        text(
            p,
            Pos2::new(sw.right() + 10.0, cy + 17.0),
            if glass_sel { tr("Clique para trocar a cor do vidro") } else { tr("Somente nos modos Vidro e Translúcido") },
            9.0,
            Weight::Regular,
            if glass_sel { theme.text_faint } else { theme.text_faint },
        );

        // Fonte da interface.
        let fy = cy + 44.0;
        text(p, Pos2::new(x + PAD, fy), tr("Fonte da interface"), 10.5, Weight::Medium, theme.text_dim);
        let fonts = [
            (FontFamily::Outfit, tr("Outfit")),
            (FontFamily::System, tr("Sistema")),
            (FontFamily::Mono, tr("Mono")),
        ];
        let mut fx = x + PAD;
        for (font, label) in fonts {
            let label_w = p
                .layout_no_wrap(label.to_string(), ui::font(9.0, Weight::Regular), theme.text)
                .size()
                .x
                + 22.0;
            let r = Rect::from_min_size(Pos2::new(fx, fy + 16.0), Vec2::new(label_w, 22.0));
            let active = self.draft.font == font;
            let hovered = ui
                .interact(
                    r,
                    ui.scope_id().with(("font", format!("{:?}", font))),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .hovered();
            p.rect(
                r,
                CornerRadius::same(6),
                if active {
                    alpha(theme.accent, 40)
                } else if hovered {
                    Color32::from_white_alpha(10)
                } else {
                    theme.panel_hi
                },
                Stroke::new(
                    1.0,
                    if active { alpha(theme.accent, 160) } else { theme.border_soft },
                ),
                StrokeKind::Inside,
            );
            ui::text_center(
                p,
                r.center(),
                label,
                9.0,
                Weight::Medium,
                if active { theme.accent } else { theme.text_dim },
            );
            if hovered && ui.input(|i| i.pointer.any_click()) {
                if self.draft.font != font {
                    self.draft.font = font;
                }
            }
            fx += label_w + 6.0;
        }

        // ================= Papel de parede =================
        let y3 = y2 + EFFECTS_H + 14.0;
        section_card(
            p,
            Rect::from_min_size(Pos2::new(x, y3), Vec2::new(w, WALLPAPER_H)),
            tr("Papel de parede"),
            theme,
        );
        let wy = y3 + 40.0;
        let btn_w = 80.0;
        let input_w = w - 2.0 * PAD - 2.0 * (btn_w + 8.0);
        let input_rect = Rect::from_min_size(Pos2::new(x + PAD, wy), Vec2::new(input_w, 30.0));
        p.rect(
            input_rect,
            CornerRadius::same(7),
            Color32::from_black_alpha(70),
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let wallpaper_edit = egui::TextEdit::singleline(&mut self.wallpaper_input)
            .hint_text(tr("Caminho da imagem ou GIF"))
            .font(font(10.0, Weight::Regular))
            .text_color(theme.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(9, 7))
            .min_size(Vec2::new(0.0, input_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(input_w - 16.0);
        let wallpaper_resp = ui.put(
            Rect::from_min_max(input_rect.min, Pos2::new(input_rect.right() - 6.0, input_rect.bottom())),
            wallpaper_edit,
        );
        let apply_rect = Rect::from_min_size(Pos2::new(input_rect.right() + 8.0, wy), Vec2::new(btn_w, 30.0));
        let mut apply = wallpaper_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if button(ui, apply_rect, tr("Aplicar"), ButtonKind::Primary, theme).clicked() {
            apply = true;
        }
        let remove_rect = Rect::from_min_size(Pos2::new(apply_rect.right() + 8.0, wy), Vec2::new(btn_w, 30.0));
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
            Pos2::new(x + PAD, wy + 38.0),
            tr("PNG, JPG, WebP ou GIF. Também dá para arrastar o arquivo para a janela."),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        false
    }
}

const EFFECTS_H: f32 = 220.0;
const WALLPAPER_H: f32 = 106.0;

/// Cartão de seção: fundo levemente mais claro, borda suave e título.
fn section_card(p: &egui::Painter, rect: Rect, title: &str, theme: &Theme) {
    p.rect(
        rect,
        CornerRadius::same(12),
        alpha(theme.panel_hi, 110),
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    text(p, Pos2::new(rect.left() + 16.0, rect.top() + 13.0), title, 11.5, Weight::SemiBold, theme.text);
}

/// Campo de texto de cor hexadecimal; devolve `true` quando o texto mudou.
fn hex_field(ui: &mut Ui, p: &egui::Painter, rect: Rect, buf: &mut String, theme: &Theme) -> bool {
    p.rect(
        rect,
        CornerRadius::same(7),
        Color32::from_black_alpha(70),
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    let edit = egui::TextEdit::singleline(buf)
        .font(font(11.0, Weight::Regular))
        .text_color(theme.text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(9, 6))
        .min_size(Vec2::new(0.0, rect.height()))
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(rect.width() - 10.0);
    ui.put(rect, edit).changed()
}

/// Interruptor com rótulo; devolve `true` quando foi clicado.
#[allow(clippy::too_many_arguments)]
pub(super) fn toggle_switch(
    ui: &mut Ui,
    p: &egui::Painter,
    pos: Pos2,
    on: bool,
    label: &str,
    id: &str,
    accent: Color32,
    theme: &Theme,
    tip: Option<&str>,
) -> bool {
    let sw = Rect::from_min_size(pos, Vec2::new(38.0, 20.0));
    p.rect_filled(sw, CornerRadius::same(10), if on { accent } else { theme.panel_hi });
    p.circle_filled(
        Pos2::new(if on { sw.right() - 10.0 } else { sw.left() + 10.0 }, sw.center().y),
        7.0,
        if on { Color32::WHITE } else { theme.text_faint },
    );
    text(p, Pos2::new(sw.right() + 10.0, sw.center().y - 7.5), label, 10.5, Weight::Medium, theme.text_dim);
    let mut resp = ui
        .interact(
            Rect::from_min_size(Pos2::new(pos.x - 2.0, pos.y - 4.0), Vec2::new(170.0, 28.0)),
            ui.scope_id().with(id),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(t) = tip {
        resp = resp.on_hover_text(t);
    }
    resp.clicked()
}

/// Tamanho de referência da janela do player (o mock é desenhado nessa escala).
const MOCK_W: f32 = 1328.0;
const MOCK_H: f32 = 671.0;

/// Altura total do conteúdo da aba para uma largura `w` (o mock mantém a proporção do player).
pub(super) fn appearance_height(w: f32) -> f32 {
    492.0 + MOCK_H * (w / MOCK_W)
}

/// Retângulo arredondado preenchido com gradiente. `color_at(tx, ty)` recebe a
/// posição normalizada (0..1) dentro do retângulo.
fn rounded_gradient(
    p: &egui::Painter,
    rect: Rect,
    radius: f32,
    color_at: impl Fn(f32, f32) -> Color32,
) {
    if rect.width() <= 2.0 || rect.height() <= 2.0 {
        return;
    }
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let steps = 10;
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut xs: Vec<f32> = Vec::new();
    for k in 0..steps {
        let th = quarter * k as f32 / steps as f32;
        xs.push(rect.left() + r * (1.0 - th.cos()));
    }
    let mid = ((rect.width() - 2.0 * r) / 1.5).ceil().max(1.0) as usize;
    for k in 0..=mid {
        xs.push(rect.left() + r + (rect.width() - 2.0 * r) * k as f32 / mid as f32);
    }
    for k in (0..steps).rev() {
        let th = quarter * k as f32 / steps as f32;
        xs.push(rect.right() - r * (1.0 - th.cos()));
    }
    let mut mesh = egui::Mesh::default();
    for (i, x) in xs.iter().enumerate() {
        let d = (x - rect.left()).min(rect.right() - x).max(0.0);
        let inset = if d < r {
            r - (r * r - (r - d) * (r - d)).max(0.0).sqrt()
        } else {
            0.0
        };
        let (top, bot) = (rect.top() + inset, rect.bottom() - inset);
        let tx = (x - rect.left()) / rect.width();
        let t0 = (top - rect.top()) / rect.height();
        let t1 = (bot - rect.top()) / rect.height();
        mesh.colored_vertex(Pos2::new(*x, top), color_at(tx, t0));
        mesh.colored_vertex(Pos2::new(*x, bot), color_at(tx, t1));
        if i > 0 {
            let b = (i * 2) as u32;
            mesh.add_triangle(b - 2, b - 1, b);
            mesh.add_triangle(b - 1, b, b + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Miniatura do player: mesma estrutura da janela real (cabeçalho, barra
/// lateral, painel principal com fila, e a barra de reprodução com espectro).
fn draw_mini_player(
    painter: &egui::Painter,
    area: Rect,
    theme: &Theme,
    bg: [u8; 3],
    logo_color: Color32,
    now: (&str, &str),
    playing: bool,
    volume: f32,
) {
    let k = area.width() / MOCK_W;
    let accent = theme.accent;
    let pt = |x: f32, y: f32| Pos2::new(area.left() + x * k, area.top() + y * k);
    let rc = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pt(x, y), Vec2::new(w * k, h * k));
    let fs = |s: f32| (s * k).max(4.4);
    let cr = |r: f32| CornerRadius::same(((r * k).round() as u8).max(1));
    let mock_bg = ui::rgb(bg);
    let panel = mix(mock_bg, [255, 255, 255], 0.040);
    let panel_hi = mix(mock_bg, [255, 255, 255], 0.085);
    let line = alpha(theme.border_soft, 160);
    let stroke = Stroke::new(1.0, line);
    let p = &painter.with_clip_rect(area.intersect(painter.clip_rect()));

    p.rect(area, cr(18.0), mock_bg, Stroke::new(1.0, theme.border_soft), StrokeKind::Inside);

    // ---- cabeçalho ----
    let logo = pt(35.0, 36.0);
    p.circle_stroke(logo, 15.0 * k, Stroke::new(1.5, logo_color));
    text_center(p, logo, "V", fs(19.0), Weight::Bold, logo_color);
    text(p, pt(58.0, 19.0), "Velqor", fs(19.0), Weight::Bold, theme.text);
    text(p, pt(59.0, 44.0), tr("SEU PLAYER"), fs(8.5), Weight::SemiBold, theme.text_faint);
    p.rect(rc(165.0, 15.0, 530.0, 38.0), cr(12.0), alpha(panel_hi, 230), stroke, StrokeKind::Inside);
    icon(p, pt(188.0, 34.0), 17.0 * k, Icon::Search, theme.text_dim, 1.3);
    text(
        p,
        pt(212.0, 26.0),
        tr("Buscar músicas, artistas, álbuns, playlists"),
        fs(13.5),
        Weight::Regular,
        theme.text_faint,
    );
    p.rect(rc(703.0, 22.0, 46.0, 24.0), cr(8.0), panel_hi, stroke, StrokeKind::Inside);
    text_center(p, pt(726.0, 34.0), "Ctrl F", fs(9.5), Weight::SemiBold, theme.text_dim);
    p.rect(rc(1270.0, 20.0, 34.0, 34.0), cr(10.0), alpha(panel_hi, 230), stroke, StrokeKind::Inside);
    icon(p, pt(1287.0, 37.0), 15.0 * k, Icon::Gear, theme.text, 1.3);

    // ---- barra lateral ----
    p.rect(rc(16.0, 75.0, 204.0, 430.0), cr(14.0), panel, stroke, StrokeKind::Inside);
    let items = [
        (Icon::Home, "Início"),
        (Icon::Heart, "Curtidas"),
        (Icon::Playlist, "Playlists"),
        (Icon::History, "Histórico"),
        (Icon::Library, "Biblioteca"),
        (Icon::Offline, "Offline"),
        (Icon::Pie, "Estatísticas"),
    ];
    for (i, (ic, label)) in items.iter().enumerate() {
        let y = 88.0 + i as f32 * 34.0;
        if i == 0 {
            p.rect(rc(26.0, y, 184.0, 32.0), cr(9.0), alpha(accent, 34), Stroke::new(1.0, alpha(accent, 70)), StrokeKind::Inside);
            p.rect_filled(rc(26.0, y + 6.0, 3.0, 20.0), cr(2.0), accent);
        }
        let col = if i == 0 { theme.text } else { theme.text_dim };
        icon(p, pt(48.0, y + 16.0), 15.0 * k, *ic, if i == 0 { accent } else { col }, 1.3);
        text(p, pt(68.0, y + 8.0), tr(label), fs(13.0), if i == 0 { Weight::Medium } else { Weight::Regular }, col);
    }
    text(p, pt(26.0, 347.0), tr("FONTES"), fs(9.0), Weight::SemiBold, theme.text_faint);
    p.circle_filled(pt(36.0, 388.0), 3.0 * k.max(0.9), accent);
    text(p, pt(52.0, 380.0), tr("Local"), fs(12.0), Weight::Medium, theme.text);
    p.circle_filled(pt(36.0, 419.0), 3.0 * k.max(0.9), accent);
    text(p, pt(52.0, 411.0), "YouTube Music", fs(12.0), Weight::Medium, theme.text);
    {
        let t = tr("Conectada");
        text_right(p, pt(206.0, 413.0), t, fs(9.5), Weight::SemiBold, accent);
    }
    p.rect(rc(26.0, 443.0, 184.0, 32.0), cr(9.0), alpha(panel_hi, 200), stroke, StrokeKind::Inside);
    text(p, pt(40.0, 451.0), "+", fs(15.0), Weight::Regular, theme.text_dim);
    text(p, pt(62.0, 452.0), tr("Adicionar pasta"), fs(11.5), Weight::Regular, theme.text_dim);

    // ---- painel principal ----
    p.rect(rc(228.0, 75.0, 1078.0, 430.0), cr(14.0), panel, stroke, StrokeKind::Inside);
    p.rect_filled(rc(240.0, 88.0, 3.0, 30.0), cr(2.0), accent);
    text(p, pt(254.0, 84.0), greeting(), fs(27.0), Weight::Bold, theme.text);
    text(p, pt(255.0, 118.0), tr("Sua coleção local e o YouTube Music"), fs(12.0), Weight::Regular, theme.text_faint);
    text_right(p, pt(1290.0, 82.0), tr("BIBLIOTECA LOCAL"), fs(8.5), Weight::SemiBold, theme.text_faint);

    // cartões rápidos (3 x 2)
    let quick_titles: [Option<&str>; 6] = [
        None,
        Some(tr("Seu mix do YouTube")),
        None,
        Some(tr("Biblioteca no aleatório")),
        Some(tr("Redescobrir curtidas")),
        None,
    ];
    for (i, title) in quick_titles.iter().enumerate() {
        let (col, row) = (i % 3, i / 3);
        let x = 239.0 + col as f32 * 255.0;
        let y = 158.0 + row as f32 * 72.0;
        p.rect(rc(x, y, 244.0, 58.0), cr(10.0), alpha(panel_hi, 200), Stroke::new(1.0, alpha(line, 110)), StrokeKind::Inside);
        let cover = rc(x + 7.0, y + 6.0, 46.0, 46.0);
        match (row, col) {
            (1, 0) | (1, 1) => {
                p.rect_filled(cover, cr(7.0), mix(mock_bg, [255, 255, 255], 0.12));
                icon(p, cover.center(), 18.0 * k, if col == 0 { Icon::Shuffle } else { Icon::Heart }, theme.text, 1.3);
            }
            _ => {
                p.rect_filled(cover, cr(7.0), alpha(accent, 255 - (i as u8) * 26));
            }
        }
        match title {
            Some(t) => {
                text(p, pt(x + 64.0, y + 12.0), *t, fs(12.5), Weight::SemiBold, theme.text);
                p.rect_filled(rc(x + 64.0, y + 34.0, 84.0, 7.0), cr(3.0), alpha(theme.text_faint, 120));
            }
            None => {
                p.rect_filled(rc(x + 64.0, y + 14.0, 150.0, 8.0), cr(3.0), alpha(theme.text, 170));
                p.rect_filled(rc(x + 64.0, y + 32.0, 84.0, 7.0), cr(3.0), alpha(theme.text_faint, 120));
            }
        }
    }

    // tocadas recentemente (corta no limite do painel, como o player real)
    text(p, pt(239.0, 306.0), tr("TOCADAS RECENTEMENTE"), fs(10.0), Weight::SemiBold, theme.text_dim);
    text_right(p, pt(990.0, 306.0), tr("Ver tudo"), fs(10.0), Weight::SemiBold, accent);
    let recent_clip = rc(232.0, 320.0, 762.0, 182.0);
    let pr = &p.with_clip_rect(recent_clip.intersect(p.clip_rect()));
    for i in 0..6 {
        let x = 239.0 + i as f32 * 130.0;
        let cover = rc(x, 326.0, 118.0, 118.0);
        pr.rect_filled(cover, cr(10.0), alpha(accent, 255 - (i as u8) * 30));
        pr.rect_filled(rc(x + 8.0, 334.0, 34.0, 19.0), cr(5.0), Color32::from_rgb(226, 52, 52));
        text_center(pr, pt(x + 25.0, 343.5), "YT", fs(9.0), Weight::Bold, Color32::WHITE);
        pr.rect_filled(rc(x, 455.0, 100.0, 8.0), cr(3.0), alpha(theme.text, 165));
        pr.rect_filled(rc(x, 471.0, 66.0, 7.0), cr(3.0), alpha(theme.text_faint, 120));
    }

    // fila
    p.rect(rc(1006.0, 152.0, 292.0, 348.0), cr(12.0), alpha(mix(mock_bg, [255, 255, 255], 0.05), 235), stroke, StrokeKind::Inside);
    text(p, pt(1021.0, 165.0), tr("Fila"), fs(12.0), Weight::SemiBold, theme.text);
    p.rect_filled(rc(1021.0, 185.0, 24.0, 2.0), cr(1.0), accent);
    text(p, pt(1062.0, 165.0), tr("Letra"), fs(12.0), Weight::Regular, theme.text_faint);
    text(p, pt(1112.0, 165.0), tr("Comentários"), fs(12.0), Weight::Regular, theme.text_faint);
    p.rect_filled(rc(1021.0, 201.0, 130.0, 6.0), cr(3.0), alpha(theme.text_faint, 90));
    let times = ["3:41", "3:51", "1:35", "2:39", "1:33"];
    for (i, t) in times.iter().enumerate() {
        let y = 220.0 + i as f32 * 47.0;
        p.rect_filled(rc(1018.0, y, 40.0, 40.0), cr(6.0), alpha(accent, 255 - (i as u8) * 36));
        p.rect_filled(rc(1068.0, y + 8.0, 128.0, 8.0), cr(3.0), alpha(theme.text, 165));
        p.rect_filled(rc(1068.0, y + 24.0, 78.0, 7.0), cr(3.0), alpha(theme.text_faint, 120));
        text_right(p, pt(1284.0, y + 12.0), *t, fs(10.0), Weight::Regular, theme.text_faint);
    }

    // ---- barra de reprodução ----
    let dock = rc(16.0, 521.0, 1290.0, 110.0);
    p.rect(dock, cr(16.0), mix(mock_bg, [255, 255, 255], 0.055), stroke, StrokeKind::Inside);
    let bars = 78;
    let step = 1262.0 / bars as f32;
    for i in 0..bars {
        let t = i as f32;
        let hgt = 16.0 + 72.0 * ((t * 0.55).sin() * (t * 0.19 + 1.0).cos()).abs();
        let x = 28.0 + t * step;
        let a = if x < 640.0 { 100 } else { 56 };
        p.rect_filled(rc(x, 624.0 - hgt, step * 0.58, hgt), cr(2.0), alpha(accent, a));
    }
    let card = rc(30.0, 526.0, 416.0, 100.0);
    p.rect(card, cr(14.0), alpha(mix(mock_bg, [255, 255, 255], 0.04), 240), Stroke::new(1.0, alpha(accent, 60)), StrokeKind::Inside);
    let art = rc(38.0, 534.0, 84.0, 84.0);
    p.rect_filled(art, cr(10.0), alpha(accent, 110));
    icon(p, art.center(), 30.0 * k, Icon::Music, accent, 1.4);
    let max_w = (446.0 - 136.0 - 14.0) * k;
    text(p, pt(136.0, 540.0), tr("TOCANDO AGORA"), fs(9.0), Weight::SemiBold, accent);
    text(p, pt(136.0, 555.0), fit(p, now.0, max_w, fs(18.0), Weight::Bold), fs(18.0), Weight::Bold, theme.text);
    text(p, pt(136.0, 583.0), fit(p, now.1, max_w, fs(12.5), Weight::Regular), fs(12.5), Weight::Regular, theme.text_dim);
    text(p, pt(136.0, 603.0), "AAC · YouTube Music", fs(9.5), Weight::Regular, theme.text_faint);

    let (cx, cy) = (798.0, 558.0);
    for (dx, ic) in [(-108.0, Icon::Shuffle), (-55.0, Icon::Prev), (55.0, Icon::Next), (108.0, Icon::Repeat)] {
        icon(p, pt(cx + dx, cy), 15.0 * k, ic, theme.text, 1.3);
    }
    p.circle_filled(pt(cx, cy), 23.0 * k, accent);
    icon(
        p,
        pt(cx + if playing { 0.0 } else { 1.5 }, cy),
        15.0 * k,
        if playing { Icon::Pause } else { Icon::Play },
        theme.on_accent,
        1.8,
    );
    let prog = rc(588.0, 598.0, 420.0, 4.0);
    p.rect_filled(prog, cr(2.0), alpha(theme.text_faint, 60));
    p.rect_filled(Rect::from_min_size(prog.min, Vec2::new(prog.width() * 0.62, prog.height())), cr(2.0), accent);
    p.circle_filled(Pos2::new(prog.left() + prog.width() * 0.62, prog.center().y), 5.0 * k.max(0.8), accent);
    text(p, pt(588.0, 605.0), "3:58", fs(10.0), Weight::Regular, theme.text);
    text_right(p, pt(1008.0, 605.0), "-1:06", fs(10.0), Weight::Regular, theme.text_faint);

    p.rect(rc(1161.0, 526.0, 124.0, 22.0), cr(11.0), alpha(accent, 26), Stroke::new(1.0, alpha(accent, 96)), StrokeKind::Inside);
    text_center(p, pt(1223.0, 537.0), tr("Modo letra"), fs(10.5), Weight::SemiBold, accent);
    icon(p, pt(1169.0, 562.0), 15.0 * k, Icon::Volume, theme.text, 1.3);
    let vol = rc(1185.0, 560.0, 70.0, 4.0);
    let vv = volume.clamp(0.0, 1.0);
    p.rect_filled(vol, cr(2.0), alpha(theme.text, 60));
    p.rect_filled(Rect::from_min_size(vol.min, Vec2::new(vol.width() * vv, vol.height())), cr(2.0), accent);
    p.circle_filled(Pos2::new(vol.left() + vol.width() * vv, vol.center().y), 4.5 * k.max(0.8), theme.text);
    text_right(p, pt(1290.0, 555.0), format!("{:.0}", vv * 100.0), fs(10.0), Weight::Regular, theme.text_dim);

    text(
        p,
        pt(24.0, 645.0),
        tr("Espaço tocar/pausar · F3 ajustes · Ctrl F buscar"),
        fs(9.5),
        Weight::Regular,
        theme.text_faint,
    );
}
