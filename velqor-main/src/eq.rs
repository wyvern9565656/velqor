//! Aba do equalizador nos Ajustes.
//!
//! A UI só mexe em `AppSettings`; o áudio aplica a curva de verdade em
//! `crate::dsp::EqSource`.

use crate::i18n::tr;
use crate::dsp::{BAND_COUNT, BAND_LABELS};
use crate::model::AppSettings;
use crate::ui::{self, Icon, Theme, Weight};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

const PRESETS: [(&str, [f32; BAND_COUNT]); 6] = [
    ("Plano", [0.0; BAND_COUNT]),
    ("Graves", [7.0, 6.0, 4.5, 2.0, 0.0, -1.0, -1.5, -1.0, 0.0, 1.0]),
    ("Rock", [5.0, 3.5, 1.5, -0.5, -1.5, 0.5, 3.0, 4.0, 4.5, 4.0]),
    ("Pop", [-1.5, 0.5, 3.0, 4.5, 3.5, 0.5, -1.0, -1.5, -1.0, -0.5]),
    ("Voz", [-3.0, -2.0, 0.0, 2.5, 4.0, 4.5, 3.0, 1.0, -1.0, -2.0]),
    ("Eletrônico", [6.0, 5.0, 2.0, 0.5, -1.0, 1.5, 3.0, 4.0, 5.0, 4.5]),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Normal,
    BassBoost,
    Slowed,
    Reverb,
    SlowedReverb,
    Nightcore,
}

impl Effect {
    const ALL: [Effect; 6] = [
        Effect::Normal,
        Effect::BassBoost,
        Effect::Slowed,
        Effect::Reverb,
        Effect::SlowedReverb,
        Effect::Nightcore,
    ];

    fn label(self) -> &'static str {
        match self {
            Effect::Normal => "Normal",
            Effect::BassBoost => "Bass boost",
            Effect::Slowed => "Slowed",
            Effect::Reverb => "Reverb",
            Effect::SlowedReverb => "Slowed + Reverb",
            Effect::Nightcore => "Nightcore",
        }
    }

    /// (velocidade, reverb, graves reforçados)
    fn values(self) -> (f32, f32, bool) {
        match self {
            Effect::Normal => (1.0, 0.0, false),
            Effect::BassBoost => (1.0, 0.0, true),
            Effect::Slowed => (0.85, 0.0, false),
            Effect::Reverb => (1.0, 0.55, false),
            Effect::SlowedReverb => (0.85, 0.55, false),
            Effect::Nightcore => (1.2, 0.0, false),
        }
    }
}

const BASS_BOOST: [f32; BAND_COUNT] = [9.0, 8.0, 6.0, 3.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0];

fn apply_effect(s: &mut AppSettings, effect: Effect) {
    let (speed, reverb, bass) = effect.values();
    s.playback_speed = speed;
    s.reverb = reverb;
    if bass {
        s.eq_gains = BASS_BOOST;
        s.eq_enabled = true;
    } else if s.eq_gains == BASS_BOOST {
        // Só desfaz a curva que o próprio efeito colocou.
        s.eq_gains = [0.0; BAND_COUNT];
        s.eq_enabled = false;
    }
}

fn current_effect(s: &AppSettings) -> Option<Effect> {
    let boosted = s.eq_enabled && s.eq_gains == BASS_BOOST;
    Effect::ALL.into_iter().find(|e| {
        let (speed, reverb, bass) = e.values();
        (s.playback_speed - speed).abs() < 0.001 && (s.reverb - reverb).abs() < 0.001 && boosted == bass
    })
}

pub(crate) fn draw_tab(
    ui: &mut Ui,
    body: Rect,
    theme: &Theme,
    settings: &mut AppSettings,
) -> bool {
    let p = ui.painter().clone();
    let p = &p;
    let mut changed = false;

    // Cabeçalho: ativar o EQ.
    ui::text(
        p,
        Pos2::new(body.left(), body.top()),
        tr("Equalizador de 10 bandas"),
        10.5,
        Weight::Medium,
        theme.text_dim,
    );
    let switch = Rect::from_center_size(
        Pos2::new(body.right() - 26.0, body.top() + 6.0),
        Vec2::new(44.0, 24.0),
    );
    let resp = ui
        .interact(switch, ui.scope_id().with("eq-enabled"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let on = settings.eq_enabled;
    p.rect_filled(
        switch,
        crate::ui::cr(12),
        if on {
            theme.accent
        } else {
            theme.panel_hi
        },
    );
    p.circle_filled(
        Pos2::new(
            switch.left() + if on { 32.0 } else { 12.0 },
            switch.center().y,
        ),
        8.0,
        if on { theme.text } else { theme.text_dim },
    );
    ui::text(
        p,
        Pos2::new(switch.left() - 96.0, body.top() + 0.0),
        if on { tr("Ativado") } else { tr("Desativado") },
        10.0,
        Weight::Medium,
        if on { theme.accent } else { theme.text_faint },
    );
    if resp.clicked() {
        settings.eq_enabled = !settings.eq_enabled;
        changed = true;
    }

    // Sliders verticais.
    let sliders = Rect::from_min_size(
        Pos2::new(body.left(), body.top() + 30.0),
        Vec2::new(body.width(), 168.0),
    );
    p.rect(
        sliders,
        crate::ui::cr(10),
        theme.panel_hi,
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    let track_h = 108.0;
    let track_top = sliders.top() + 18.0;
    let track_bot = track_top + track_h;
    let center_y = (track_top + track_bot) * 0.5;
    let slot = sliders.width() / BAND_COUNT as f32;
    let mut preset_from_sliders = false;
    for band in 0..BAND_COUNT {
        let cx = sliders.left() + slot * (band as f32 + 0.5);
        let gain = settings.eq_gains[band].clamp(-12.0, 12.0);
        let track = Rect::from_center_size(
            Pos2::new(cx, center_y),
            Vec2::new(4.0, track_h),
        );
        let dim = !on;
        p.rect_filled(
            track,
            crate::ui::cr(2),
            if dim {
                Color32::from_white_alpha(6)
            } else {
                theme.panel
            },
        );
        p.hline(
            track.left() - 6.0..=track.right() + 6.0,
            center_y,
            Stroke::new(1.0, theme.border_soft),
        );
        let knob_y = center_y - (gain / 12.0) * (track_h * 0.5);
        let fill = Rect::from_min_max(
            Pos2::new(track.left(), knob_y.min(center_y)),
            Pos2::new(track.right(), knob_y.max(center_y)),
        );
        p.rect_filled(
            fill,
            crate::ui::cr(2),
            if dim {
                theme.text_faint
            } else {
                theme.accent
            },
        );
        p.circle_filled(
            Pos2::new(cx, knob_y),
            6.0,
            if dim { theme.text_dim } else { theme.text },
        );
        let hit = Rect::from_min_max(
            Pos2::new(cx - slot * 0.5 + 2.0, track_top - 8.0),
            Pos2::new(cx + slot * 0.5 - 2.0, track_bot + 8.0),
        );
        let resp = ui
            .interact(
                hit,
                ui.scope_id().with(("eq-band", band)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let norm = ((center_y - pos.y) / (track_h * 0.5)).clamp(-1.0, 1.0);
                let value = (norm * 12.0).round();
                if (settings.eq_gains[band] - value).abs() > f32::EPSILON {
                    settings.eq_gains[band] = value;
                    settings.eq_enabled = true;
                    preset_from_sliders = true;
                    changed = true;
                }
            }
        }
        ui::text_center(
            p,
            Pos2::new(cx, track_bot + 14.0),
            BAND_LABELS[band],
            8.5,
            Weight::Medium,
            theme.text_faint,
        );
        ui::text_center(
            p,
            Pos2::new(cx, track_bot + 30.0),
            format!("{gain:+.0}"),
            8.5,
            Weight::Regular,
            if gain.abs() < 0.1 {
                theme.text_faint
            } else {
                theme.text_dim
            },
        );
    }

    // Presets.
    let py = sliders.bottom() + 18.0;
    ui::text(
        p,
        Pos2::new(body.left(), py),
        tr("Presets"),
        10.0,
        Weight::Medium,
        theme.text_dim,
    );
    let mut bx = body.left() + 58.0;
    for (name, curve) in PRESETS {
        let label = tr(name).to_string();
        let w = p
            .layout_no_wrap(label.clone(), ui::font(9.0, Weight::Regular), theme.text)
            .size()
            .x
            + 20.0;
        let r = Rect::from_min_size(Pos2::new(bx, py - 5.0), Vec2::new(w, 24.0));
        let hovered = ui
            .interact(
                r,
                ui.scope_id().with(("eq-preset", name)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .hovered();
        p.rect(
            r,
            crate::ui::cr(6),
            if hovered {
                theme.accent_soft
            } else {
                theme.panel_hi
            },
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        ui::text_center(p, r.center(), &label, 9.0, Weight::Regular, theme.text);
        if hovered && ui.input(|i| i.pointer.any_click()) {
            settings.eq_gains = curve;
            changed = true;
        }
        bx += w + 6.0;
    }

    // Normalização de volume.
    let ny = py + 34.0;
    let normal = Rect::from_min_size(
        Pos2::new(body.left(), ny),
        Vec2::new(body.width(), 46.0),
    );
    p.rect(
        normal,
        crate::ui::cr(8),
        theme.panel_hi,
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    ui::icon(
        p,
        Pos2::new(normal.left() + 22.0, normal.center().y),
        14.0,
        Icon::Volume,
        if settings.normalize {
            theme.accent
        } else {
            theme.text_dim
        },
        1.6,
    );
    ui::text(
        p,
        Pos2::new(normal.left() + 42.0, normal.top() + 9.0),
        tr("Normalizar volume"),
        10.5,
        Weight::Medium,
        theme.text,
    );
    ui::text(
        p,
        Pos2::new(normal.left() + 42.0, normal.top() + 25.0),
        tr("Deixa faixas mais baixas no mesmo nível das mais altas"),
        9.0,
        Weight::Regular,
        theme.text_faint,
    );
    let nswitch = Rect::from_center_size(
        Pos2::new(normal.right() - 26.0, normal.center().y),
        Vec2::new(44.0, 24.0),
    );
    let nresp = ui
        .interact(nswitch, ui.scope_id().with("eq-normalize"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let non = settings.normalize;
    p.rect_filled(
        nswitch,
        crate::ui::cr(12),
        if non {
            theme.accent
        } else {
            theme.panel_hi
        },
    );
    p.circle_filled(
        Pos2::new(
            nswitch.left() + if non { 32.0 } else { 12.0 },
            nswitch.center().y,
        ),
        8.0,
        if non { theme.text } else { theme.text_dim },
    );
    if nresp.clicked() {
        settings.normalize = !settings.normalize;
        changed = true;
    }

    // Efeitos prontos (velocidade, reverb e graves).
    let fy = ny + 58.0;
    ui::text(p, Pos2::new(body.left(), fy), tr("Efeitos"), 10.0, Weight::Medium, theme.text_dim);
    let active = current_effect(settings);
    let mut bx = body.left();
    for effect in Effect::ALL {
        let label = tr(effect.label());
        let w = p
            .layout_no_wrap(label.to_string(), ui::font(9.5, Weight::Regular), theme.text)
            .size()
            .x
            + 20.0;
        let r = Rect::from_min_size(Pos2::new(bx, fy + 18.0), Vec2::new(w, 26.0));
        let resp = ui
            .interact(r, ui.scope_id().with(("fx", effect.label())), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let selected = active == Some(effect);
        p.rect(
            r,
            crate::ui::cr(6),
            if selected || resp.hovered() { theme.accent_soft } else { theme.panel_hi },
            Stroke::new(1.0, if selected { theme.accent } else { theme.border_soft }),
            StrokeKind::Inside,
        );
        ui::text_center(p, r.center(), label, 9.5, Weight::Regular, theme.text);
        if resp.clicked() {
            apply_effect(settings, effect);
            changed = true;
        }
        bx += w + 6.0;
    }
    let ry = fy + 52.0;
    let slider = Rect::from_min_size(Pos2::new(body.left(), ry), Vec2::new(body.width(), 20.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(slider), |ui| {
        ui.spacing_mut().slider_width = 260.0;
        ui.visuals_mut().override_text_color = Some(theme.text_dim);
        ui.visuals_mut().widgets.inactive.bg_fill = theme.panel_hi;
        let slider = egui::Slider::new(&mut settings.reverb, 0.0..=1.0)
            .text("Reverb")
            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0));
        if ui.add(slider).changed() {
            changed = true;
        }
    });

    if preset_from_sliders && !on {
        settings.eq_enabled = true;
        changed = true;
    }
    changed
}
