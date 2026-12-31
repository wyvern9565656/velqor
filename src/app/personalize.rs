//! Aba "Personalizar" dos ajustes: estilo, vidro, fonte, escala e janela.

use super::appearance::{hex_field, rounded_gradient};
use super::*;
use crate::i18n::tr;
use crate::model::{CloseAction, PanelStyle, SplashMode};

const GLASS_COLORS: [[u8; 3]; 7] = [
    [124, 200, 248],
    [190, 160, 250],
    [240, 130, 190],
    [245, 120, 110],
    [245, 201, 123],
    [110, 220, 160],
    [220, 225, 235],
];
const TEXT_COLORS: [[u8; 3]; 4] = [[255, 248, 232], [222, 238, 255], [215, 255, 225], [255, 228, 240]];

/// Linha de opções em que uma fica marcada.
fn choices<T: PartialEq + Copy>(ui: &mut Ui, current: &mut T, options: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        for (value, label) in options {
            if ui.selectable_label(*current == *value, *label).clicked() {
                *current = *value;
            }
        }
    });
}

/// Cartão de cor no mesmo modelo da Aparência: quadrado de saturação/brilho e
/// barra de matiz à esquerda; automático, amostras e hex à direita.
/// `fallback` é a cor mostrada enquanto está no automático.
fn color_row(
    ui: &mut Ui,
    value: &mut Option<[u8; 3]>,
    buffer: &mut String,
    presets: &[[u8; 3]],
    auto_label: &str,
    fallback: Color32,
    theme: &Theme,
) {
    let (card, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 158.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(
        card,
        ui::cr(12),
        alpha(theme.panel_hi, 110),
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    let id = ui.id().with(("color-card", auto_label));
    let current = value.map(ui::rgb).unwrap_or(fallback);
    let (mut h, mut s, mut v) = ui::rgb_to_hsv(current);
    // Cinza, branco e preto não têm matiz: guarda a última escolhida na barra.
    if s < 0.01 || v < 0.01 {
        h = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(h);
    }

    let sv = Rect::from_min_size(card.min + Vec2::splat(16.0), Vec2::new(176.0, 108.0));
    let hue_bar = Rect::from_min_size(Pos2::new(sv.left(), sv.bottom() + 10.0), Vec2::new(176.0, 10.0));
    let sv_hit = ui.interact(sv, id.with("sv"), Sense::click_and_drag());
    let hue_hit = ui.interact(hue_bar.expand2(Vec2::new(0.0, 8.0)), id.with("hue"), Sense::click_and_drag());
    let mut picked = false;
    if let Some(pos) = sv_hit.interact_pointer_pos() {
        s = ((pos.x - sv.left()) / sv.width()).clamp(0.0, 1.0);
        v = (1.0 - (pos.y - sv.top()) / sv.height()).clamp(0.0, 1.0);
        picked = true;
    }
    if let Some(pos) = hue_hit.interact_pointer_pos() {
        h = ((pos.x - hue_bar.left()) / hue_bar.width()).clamp(0.0, 0.9999);
        picked = true;
    }
    if picked {
        let color = ui::hsv_to_rgb(h, s, v);
        *value = Some(color);
        *buffer = hex(color);
    }
    ui.data_mut(|d| d.insert_temp(id, h));

    let pure = ui::rgb(ui::hsv_to_rgb(h, 1.0, 1.0));
    rounded_gradient(&p, sv, 6.0, |tx, ty| {
        let ch = |c: u8| ((1.0 - ty) * ((1.0 - tx) * 255.0 + tx * c as f32)).round() as u8;
        Color32::from_rgb(ch(pure.r()), ch(pure.g()), ch(pure.b()))
    });
    rounded_gradient(&p, hue_bar, 5.0, |tx, _| ui::rgb(ui::hsv_to_rgb(tx.min(0.9999), 1.0, 1.0)));
    let knob = Pos2::new(sv.left() + s * sv.width(), sv.top() + (1.0 - v) * sv.height());
    p.circle_filled(knob, 7.0, ui::rgb(ui::hsv_to_rgb(h, s, v)));
    p.circle_stroke(knob, 10.0, Stroke::new(1.5, Color32::WHITE));
    let hue_knob = Pos2::new(hue_bar.left() + h * hue_bar.width(), hue_bar.center().y);
    p.circle_filled(hue_knob, 7.0, pure);
    p.circle_stroke(hue_knob, 7.0, Stroke::new(2.0, Color32::WHITE));

    let right = Rect::from_min_max(Pos2::new(sv.right() + 26.0, sv.top()), card.max - Vec2::splat(16.0));
    // `new_child` não mexe no cursor do pai; `scope_builder` puxava o que vem
    // depois para cima do cartão.
    let mut column = ui.new_child(egui::UiBuilder::new().max_rect(right));
    {
        let ui = &mut column;
        if ui.selectable_label(value.is_none(), auto_label).clicked() {
            *value = None;
            buffer.clear();
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for color in presets {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 10.5, ui::rgb(*color));
                if *value == Some(*color) {
                    ui.painter()
                        .circle_stroke(rect.center(), 13.0, Stroke::new(1.5, theme.text));
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *value = Some(*color);
                    *buffer = hex(*color);
                }
            }
        });
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(96.0, 26.0), Sense::hover());
        let p = ui.painter().clone();
        if hex_field(ui, &p, rect, buffer, theme) {
            if let Some(color) = parse_hex(buffer) {
                *value = Some(color);
            }
        }
    }
}

/// Item da lista de fontes: o nome escrito na própria fonte. Cada uma só é
/// carregada quando a linha aparece na tela.
fn font_row(ui: &mut Ui, current: &mut String, f: &ui::SystemFont, theme: &Theme) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    if resp.clicked() {
        *current = f.family.clone();
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    let name = format!("preview:{}", f.family);
    let family = egui::FontFamily::Name(name.clone().into());
    let loaded = ui.ctx().fonts(|fonts| fonts.definitions().families.contains_key(&family));

    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if *current == f.family || resp.hovered() {
        p.rect_filled(rect, ui::cr(6), theme.panel_hi);
    }
    // Enquanto a fonte não carrega, o nome aparece com a da interface.
    let id = if loaded {
        egui::FontId::new(14.0, family.clone())
    } else {
        font(12.0, Weight::Regular)
    };
    p.text(
        Pos2::new(rect.left() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &f.family,
        id,
        theme.text,
    );
    if loaded {
        return;
    }
    // Arquivo inválido derrubaria o egui: confere a assinatura TTF/OTF antes.
    let Ok(bytes) = std::fs::read(&f.regular) else {
        return;
    };
    if !matches!(bytes.get(..4), Some([0, 1, 0, 0] | b"OTTO" | b"true")) {
        return;
    }
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    ui.ctx().add_font(FontInsert::new(
        &name,
        egui::FontData::from_owned(bytes),
        vec![InsertFontFamily { family: family.clone(), priority: FontPriority::Highest }],
    ));
    // Reserva para fontes sem letras latinas (símbolos, emoji): sem isso o
    // nome viraria quadradinhos.
    ui.ctx().add_font(FontInsert::new(
        &format!("fallback:{name}"),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/Outfit-Regular.ttf")),
        vec![InsertFontFamily { family, priority: FontPriority::Lowest }],
    ));
    ui.ctx().request_repaint();
}

fn heading(ui: &mut Ui, title: &str, theme: &Theme) {
    ui.add_space(12.0);
    ui.label(
        egui::RichText::new(title)
            .font(font(11.5, Weight::SemiBold))
            .color(theme.text),
    );
    ui.add_space(3.0);
}

impl VelqorApp {
    pub(super) fn draw_personalize_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        if self.system_fonts.is_none() && self.fonts_rx.is_none() {
            let (tx, rx) = channel();
            self.fonts_rx = Some(rx);
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let _ = tx.send(ui::system_fonts());
                ctx.request_repaint();
            });
        }
        if let Some(Ok(fonts)) = self.fonts_rx.as_ref().map(|rx| rx.try_recv()) {
            self.system_fonts = Some(fonts);
            self.fonts_rx = None;
        }
        let tray_ok = self.tray.available();

        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            let v = ui.visuals_mut();
            v.override_text_color = Some(theme.text_dim);
            v.selection.bg_fill = alpha(ui::rgb(self.draft.accent), 70);
            v.widgets.inactive.weak_bg_fill = theme.panel_hi;
            v.widgets.inactive.bg_fill = theme.panel_hi;
            v.extreme_bg_color = theme.bg;
            egui::ScrollArea::vertical()
                .id_salt("personalize-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(body.width() - 14.0);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                    ui.spacing_mut().slider_width = 240.0;
                    let d = &mut self.draft;

                    heading(ui, tr("Estilo dos painéis"), theme);
                    let mut style = if d.glass { None } else { Some(d.panel_style) };
                    choices(
                        ui,
                        &mut style,
                        &[
                            (Some(PanelStyle::Gradient), tr("Degradê")),
                            (None, tr("Vidro")),
                            (Some(PanelStyle::Solid), tr("Sólido")),
                            (Some(PanelStyle::Outline), tr("Contorno")),
                            (Some(PanelStyle::Amoled), "AMOLED"),
                        ],
                    );
                    d.glass = style.is_none();
                    if let Some(style) = style {
                        d.panel_style = style;
                    }

                    if d.glass {
                        heading(ui, tr("Cor do vidro"), theme);
                        color_row(ui, &mut d.glass_color, &mut self.glass_hex, &GLASS_COLORS, tr("Automática"), ui::rgb(d.accent), theme);
                        ui::slider(ui, tr("Opacidade"), &mut d.glass_opacity, 0.0, 1.0, 0.0, 100.0, theme);
                    }
                    ui::slider(ui, tr("Escurecer papel de parede"), &mut d.wallpaper_dim, 0.0, 1.0, 0.0, 100.0, theme);

                    heading(ui, tr("Fonte"), theme);
                    let shown = if d.font_family.is_empty() {
                        "Outfit".to_string()
                    } else {
                        d.font_family.clone()
                    };
                    egui::ComboBox::from_id_salt("font-family")
                        .selected_text(shown)
                        .width(280.0)
                        .height(260.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.font_family, String::new(), "Outfit");
                            for f in self.system_fonts.iter().flatten() {
                                font_row(ui, &mut d.font_family, f, theme);
                            }
                        });
                    heading(ui, tr("Cor do texto"), theme);
                    color_row(ui, &mut d.text_color, &mut self.text_hex, &TEXT_COLORS, tr("Padrão"), theme.text, theme);

                    heading(ui, tr("Formas e tamanho"), theme);
                    ui::slider(ui, tr("Arredondamento"), &mut d.corner_scale, 0.0, 2.0, 0.0, 100.0, theme);
                    ui::slider(ui, tr("Escala da interface (ao salvar)"), &mut d.ui_scale, 0.8, 1.3, 0.05, 100.0, theme);

                    heading(ui, tr("Ao fechar a janela"), theme);
                    choices(
                        ui,
                        &mut d.close_action,
                        &[
                            (CloseAction::Tray, tr("Ir para a bandeja")),
                            (CloseAction::Minimize, tr("Minimizar")),
                            (CloseAction::Quit, tr("Encerrar")),
                        ],
                    );
                    if d.close_action == CloseAction::Tray && !tray_ok {
                        ui.label(tr("Nenhuma bandeja encontrada agora: a janela vai minimizar."));
                    }

                    heading(ui, tr("Animação de abertura"), theme);
                    choices(
                        ui,
                        &mut d.splash_mode,
                        &[
                            (SplashMode::Short, tr("Curta")),
                            (SplashMode::Full, tr("Completa")),
                            (SplashMode::Off, tr("Desligada")),
                        ],
                    );
                });
        });
    }
}
