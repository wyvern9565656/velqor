//! Visualizador de áudio (barras/onda) e as abas de ajustes "Visualizador" e "Discord".

use super::appearance::toggle_switch;
use super::*;
use crate::i18n::tr;
use crate::model::VisualizerStyle;

/// Opções de FPS do visualizador (0 = automático, na taxa do monitor).
const FPS_CHOICES: [u32; 4] = [30, 60, 120, 0];

impl VelqorApp {
    /// Ligado/estilo/FPS do visualizador **salvos**. O player só muda ao salvar os
    /// ajustes; a pré-visualização da janela usa o rascunho por conta própria.
    pub(super) fn visualizer_config(&self) -> (bool, VisualizerStyle, u32) {
        let s = &self.settings;
        (s.visualizer_enabled, s.visualizer_style, s.visualizer_fps)
    }

    pub(super) fn draw_visualizer_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let w = body.width();
        let accent = theme.accent;

        if toggle_switch(
            ui,
            p,
            Pos2::new(body.left(), body.top()),
            self.draft.visualizer_enabled,
            tr("Mostrar visualizador"),
            "viz-toggle",
            accent,
            theme,
            None,
        ) {
            self.draft.visualizer_enabled = !self.draft.visualizer_enabled;
        }
        let enabled = self.draft.visualizer_enabled;

        // Estilo.
        let sy = body.top() + 46.0;
        label(p, theme, Pos2::new(body.left(), sy), tr("Estilo"), enabled);
        let styles = [
            (VisualizerStyle::Bars, tr("Barras").to_string()),
            (VisualizerStyle::Wave, tr("Onda").to_string()),
        ];
        if let Some(style) = segmented(
            ui,
            p,
            Pos2::new(body.left(), sy + 22.0),
            &styles,
            self.draft.visualizer_style,
            "viz-style",
            enabled,
            theme,
        ) {
            self.draft.visualizer_style = style;
        }
        // Suavizar só faz sentido na onda; fica ao lado do seletor de estilo.
        if enabled && self.draft.visualizer_style == VisualizerStyle::Wave {
            if toggle_switch(
                ui,
                p,
                Pos2::new(body.left() + 212.0, sy + 24.0),
                self.draft.visualizer_smooth,
                tr("Suavizar onda"),
                "viz-smooth",
                accent,
                theme,
                None,
            ) {
                self.draft.visualizer_smooth = !self.draft.visualizer_smooth;
            }
        }

        // FPS.
        let fy = sy + 68.0;
        label(p, theme, Pos2::new(body.left(), fy), tr("Taxa de quadros (FPS)"), enabled);
        let current = self.draft.visualizer_fps;
        text_right(
            p,
            Pos2::new(body.right(), fy),
            if current == 0 { tr("Auto").to_string() } else { format!("{current} fps") },
            10.5,
            Weight::Medium,
            if enabled { accent } else { theme.text_faint },
        );
        let fps_options: Vec<(u32, String)> = FPS_CHOICES
            .iter()
            .map(|f| (*f, if *f == 0 { tr("Auto").to_string() } else { f.to_string() }))
            .collect();
        if let Some(fps) = segmented(
            ui,
            p,
            Pos2::new(body.left(), fy + 22.0),
            &fps_options,
            current,
            "viz-fps",
            enabled,
            theme,
        ) {
            self.draft.visualizer_fps = fps;
        }
        text(
            p,
            Pos2::new(body.left(), fy + 56.0),
            tr("Limita quantas vezes a tela é redesenhada enquanto toca. Menos FPS gasta menos CPU e bateria."),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        // Pré-visualização ao vivo (usa o que está tocando).
        let py = fy + 86.0;
        text(p, Pos2::new(body.left(), py), tr("Pré-visualização"), 10.5, Weight::Medium, theme.text_dim);
        let preview = Rect::from_min_size(Pos2::new(body.left(), py + 22.0), Vec2::new(w, 84.0));
        p.rect(
            preview,
            CornerRadius::same(8),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if !enabled {
            ui::text_center(
                p,
                preview.center(),
                tr("Visualizador desligado"),
                10.0,
                Weight::Regular,
                theme.text_faint,
            );
        } else {
            let zone = preview.shrink2(Vec2::new(10.0, 10.0));
            match self.draft.visualizer_style {
                VisualizerStyle::Bars => draw_bars_in(p, zone, &self.spectrum, accent, 56),
                VisualizerStyle::Wave => draw_wave_in(p, zone, &self.wave_preview, accent, None),
            }
            if !self.playback.playing {
                ui::text_center(
                    p,
                    preview.center(),
                    tr("Toque uma música para ver o visualizador em ação"),
                    9.5,
                    Weight::Regular,
                    theme.text_faint,
                );
            }
        }
    }

    pub(super) fn draw_discord_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let accent = theme.accent;

        if toggle_switch(
            ui,
            p,
            Pos2::new(body.left(), body.top()),
            self.draft.discord_enabled,
            tr("Ativar Rich Presence"),
            "discord-toggle",
            accent,
            theme,
            None,
        ) {
            self.draft.discord_enabled = !self.draft.discord_enabled;
        }
        text(
            p,
            Pos2::new(body.left() + 48.0, body.top() + 28.0),
            tr("Mostra no Discord a música que está tocando, com capa e tempo."),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        let enabled = self.draft.discord_enabled;
        let y2 = body.top() + 74.0;
        if toggle_switch(
            ui,
            p,
            Pos2::new(body.left(), y2),
            self.draft.discord_show_paused && enabled,
            tr("Mostrar mesmo pausado"),
            "discord-paused-toggle",
            if enabled { accent } else { theme.text_faint },
            theme,
            None,
        ) && enabled
        {
            self.draft.discord_show_paused = !self.draft.discord_show_paused;
        }
        text(
            p,
            Pos2::new(body.left() + 48.0, y2 + 28.0),
            if enabled {
                tr("Mantém a música no seu perfil quando você pausa, sem barra de tempo.")
            } else {
                tr("Só vale com o Rich Presence ligado.")
            },
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        let note = Rect::from_min_size(
            Pos2::new(body.left(), y2 + 68.0),
            Vec2::new(body.width(), 54.0),
        );
        p.rect(
            note,
            CornerRadius::same(8),
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text(p, Pos2::new(note.left() + 16.0, note.top() + 13.0), tr("Dica"), 9.5, Weight::SemiBold, accent);
        text(
            p,
            Pos2::new(note.left() + 16.0, note.top() + 30.0),
            tr("Precisa do app do Discord aberto. Desligado, o Velqor não publica nada no seu perfil."),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
    }
}

fn label(p: &egui::Painter, theme: &Theme, pos: Pos2, value: &str, enabled: bool) {
    text(
        p,
        pos,
        value,
        10.5,
        Weight::Medium,
        if enabled { theme.text_dim } else { theme.text_faint },
    );
}

/// Seletor em botões lado a lado; devolve a opção clicada.
#[allow(clippy::too_many_arguments)]
fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: &egui::Painter,
    origin: Pos2,
    options: &[(T, String)],
    current: T,
    id: &str,
    enabled: bool,
    theme: &Theme,
) -> Option<T> {
    let mut picked = None;
    let mut x = origin.x;
    for (index, (value, name)) in options.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(x, origin.y), Vec2::new(84.0, 28.0));
        let resp = ui.interact(
            rect,
            ui.scope_id().with((id, index)),
            if enabled { Sense::click() } else { Sense::hover() },
        );
        let resp = if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        };
        let active = *value == current;
        let (fill, stroke, color) = if active {
            (theme.accent_soft, alpha(theme.accent, 140), theme.accent)
        } else {
            (
                if enabled && resp.hovered() { Color32::from_white_alpha(8) } else { theme.panel_hi },
                theme.border_soft,
                theme.text_dim,
            )
        };
        let color = if enabled { color } else { alpha(color, 90) };
        p.rect(rect, CornerRadius::same(6), fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
        ui::text_center(p, rect.center(), name, 10.0, Weight::Medium, color);
        if enabled && resp.clicked() {
            picked = Some(*value);
        }
        x += 92.0;
    }
    picked
}

/// Barras de espectro dentro de `zone` (usado na pré-visualização).
pub(super) fn draw_bars_in(p: &egui::Painter, zone: Rect, spectrum: &[f32], color: Color32, count: usize) {
    if spectrum.is_empty() || count == 0 {
        return;
    }
    let slot = zone.width() / count as f32;
    let bar_w = (slot * 0.56).clamp(1.5, 6.0);
    for i in 0..count {
        let energy = spectrum[i * spectrum.len() / count].clamp(0.0, 1.0);
        let h = (2.0 + energy * (zone.height() - 2.0)).min(zone.height());
        let x = zone.left() + i as f32 * slot + (slot - bar_w) * 0.5;
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x, zone.bottom() - h), Pos2::new(x + bar_w, zone.bottom())),
            CornerRadius::same(2),
            alpha(color, (60.0 + energy * 150.0) as u8),
        );
    }
}

/// Forma de onda dentro de `zone`: uma linha fina e suave, sem preenchimento.
/// `behind` é o cartão da música: a linha fica bem mais discreta sob ele.
pub(super) fn draw_wave_in(
    p: &egui::Painter,
    zone: Rect,
    wave: &[f32],
    color: Color32,
    behind: Option<Rect>,
) {
    let n = wave.len();
    if n < 2 || zone.width() < 8.0 {
        return;
    }
    let mid = zone.center().y;
    let amp = zone.height() * 0.4;
    let step = zone.width() / (n - 1) as f32;
    let dim_at = |x: f32| -> f32 {
        match behind {
            Some(g) if x > g.left() - 4.0 && x < g.right() + 4.0 => 0.3,
            _ => 1.0,
        }
    };
    let points: Vec<Pos2> = wave
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let level = (*v * 1.5).clamp(-1.0, 1.0);
            Pos2::new(zone.left() + i as f32 * step, mid - level * amp)
        })
        .collect();
    // Trechos contínuos com a mesma transparência (fora/dentro do cartão).
    let mut start = 0;
    while start < n - 1 {
        let d = dim_at((points[start].x + points[start + 1].x) * 0.5);
        let mut end = start + 1;
        while end < n - 1 && dim_at((points[end].x + points[end + 1].x) * 0.5) == d {
            end += 1;
        }
        p.add(egui::Shape::line(
            points[start..=end].to_vec(),
            Stroke::new(1.6, alpha(color, (230.0 * d) as u8)),
        ));
        start = end;
    }
}
