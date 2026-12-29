//! Aba "Personalizar" dos ajustes: estilo, vidro, fonte, escala e janela.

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

/// Amostras de cor + campo hexadecimal; a primeira opção volta ao automático.
fn color_row(
    ui: &mut Ui,
    value: &mut Option<[u8; 3]>,
    buffer: &mut String,
    presets: &[[u8; 3]],
    auto_label: &str,
) {
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(value.is_none(), auto_label).clicked() {
            *value = None;
            buffer.clear();
        }
        for color in presets {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            ui.painter().circle_filled(rect.center(), 9.0, ui::rgb(*color));
            if *value == Some(*color) {
                ui.painter()
                    .circle_stroke(rect.center(), 11.0, Stroke::new(1.5, Color32::WHITE));
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *value = Some(*color);
                *buffer = hex(*color);
            }
        }
        // Qualquer outra cor: seletor completo.
        let mut picked = value.unwrap_or([128, 128, 128]);
        if ui.color_edit_button_srgb(&mut picked).changed() {
            *value = Some(picked);
            *buffer = hex(picked);
        }
        let edit = egui::TextEdit::singleline(buffer)
            .hint_text("#RRGGBB")
            .desired_width(76.0);
        if ui.add(edit).changed() {
            if let Some(color) = parse_hex(buffer) {
                *value = Some(color);
            }
        }
    });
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
                        color_row(ui, &mut d.glass_color, &mut self.glass_hex, &GLASS_COLORS, tr("Automática"));
                        ui.add(
                            egui::Slider::new(&mut d.glass_opacity, 0.0..=1.0)
                                .text(tr("Opacidade"))
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                        );
                    }
                    ui.add(
                        egui::Slider::new(&mut d.wallpaper_dim, 0.0..=1.0)
                            .text(tr("Escurecer papel de parede"))
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    );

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
                                ui.selectable_value(&mut d.font_family, f.family.clone(), &f.family);
                            }
                        });
                    heading(ui, tr("Cor do texto"), theme);
                    color_row(ui, &mut d.text_color, &mut self.text_hex, &TEXT_COLORS, tr("Padrão"));

                    heading(ui, tr("Formas e tamanho"), theme);
                    ui.add(
                        egui::Slider::new(&mut d.corner_scale, 0.0..=2.0)
                            .text(tr("Arredondamento"))
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    );
                    ui.add(
                        egui::Slider::new(&mut d.ui_scale, 0.8..=1.3)
                            .step_by(0.05)
                            .text(tr("Escala da interface (ao salvar)"))
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    );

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
