//! Aba do equalizador nos Ajustes.
//!
//! A UI só mexe em `AppSettings`; o áudio aplica a curva de verdade em
//! `crate::dsp::EqSource`.

use crate::i18n::tr;
use crate::dsp::{BAND_COUNT, BAND_LABELS};
use crate::model::{AppSettings, AudioEffect};
use crate::ui::{self, alpha, Icon, Theme, Weight};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

const PRESETS: [(&str, [f32; BAND_COUNT]); 6] = [
    ("Plano", [0.0; BAND_COUNT]),
    ("Graves", [7.0, 6.0, 4.5, 2.0, 0.0, -1.0, -1.5, -1.0, 0.0, 1.0]),
    ("Rock", [5.0, 3.5, 1.5, -0.5, -1.5, 0.5, 3.0, 4.0, 4.5, 4.0]),
    ("Pop", [-1.5, 0.5, 3.0, 4.5, 3.5, 0.5, -1.0, -1.5, -1.0, -0.5]),
    ("Voz", [-3.0, -2.0, 0.0, 2.5, 4.0, 4.5, 3.0, 1.0, -1.0, -2.0]),
    ("Eletrônico", [6.0, 5.0, 2.0, 0.5, -1.0, 1.5, 3.0, 4.0, 5.0, 4.5]),
];

/// Curva dedicada do efeito Bass Boost (mais agressiva que um preset comum).
pub(crate) const BASS_BOOST_GAINS: [f32; BAND_COUNT] = [11.0, 9.0, 7.0, 4.0, 1.0, -2.0, -3.0, -2.0, 0.0, 2.0];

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
        CornerRadius::same(12),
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
        CornerRadius::same(10),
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
            CornerRadius::same(2),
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
            CornerRadius::same(2),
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
            CornerRadius::same(6),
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

    // ================= Efeitos de reprodução =================
    let ey = py + 34.0;
    let effect_row = Rect::from_min_size(
        Pos2::new(body.left(), ey),
        Vec2::new(body.width(), 66.0),
    );
    p.rect(
        effect_row,
        CornerRadius::same(8),
        theme.panel_hi,
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    ui::icon(
        p,
        Pos2::new(effect_row.left() + 22.0, effect_row.top() + 16.0),
        16.0,
        Icon::Visualizer,
        if settings.audio_effect != AudioEffect::None {
            theme.accent
        } else {
            theme.text_dim
        },
        1.6,
    );
    ui::text(
        p,
        Pos2::new(effect_row.left() + 46.0, effect_row.top() + 10.0),
        tr("Efeito de reprodução"),
        10.5,
        Weight::Medium,
        theme.text,
    );
    ui::text(
        p,
        Pos2::new(effect_row.left() + 46.0, effect_row.top() + 28.0),
        tr("Grave reforçado, desacelerado, reverb ou ambos"),
        9.0,
        Weight::Regular,
        theme.text_faint,
    );
    let effect_options = [
        (AudioEffect::None, tr("Nenhum")),
        (AudioEffect::BassBoost, tr("Bass Boost")),
        (AudioEffect::Slowed, tr("Slowed")),
        (AudioEffect::Reverb, tr("Reverb")),
        (AudioEffect::SlowedReverb, tr("Slowed + Reverb")),
    ];
    let mut ex = effect_row.right() - 14.0;
    let btn_w = 96.0;
    let btn_h = 34.0;
    let btn_y = effect_row.center().y - btn_h / 2.0;
    for (effect, label) in effect_options {
        let label_w = p
            .layout_no_wrap(label.to_string(), ui::font(9.0, Weight::Regular), theme.text)
            .size()
            .x
            + 14.0;
        let w = label_w.max(btn_w);
        ex -= w + 8.0;
        let r = Rect::from_min_size(Pos2::new(ex, btn_y), Vec2::new(w, btn_h));
        let active = settings.audio_effect == effect;
        let hovered = ui
            .interact(
                r,
                ui.scope_id().with(("audio-effect", format!("{:?}", effect))),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .hovered();
        p.rect(
            r,
            CornerRadius::same(8),
            if active {
                alpha(theme.accent, 40)
            } else if hovered {
                Color32::from_white_alpha(10)
            } else {
                theme.panel_hi
            },
            Stroke::new(
                1.0,
                if active { alpha(theme.accent, 180) } else { theme.border_soft },
            ),
            StrokeKind::Inside,
        );
        ui::text_center(
            p,
            r.center(),
            label,
            9.5,
            Weight::Medium,
            if active { theme.accent } else { theme.text_dim },
        );
        if hovered && ui.input(|i| i.pointer.any_click()) {
            if settings.audio_effect != effect {
                settings.audio_effect = effect;
                changed = true;
            }
        }
    }

    // ================= Normalização de volume =================
    let ny = ey + 86.0;
    let normal = Rect::from_min_size(
        Pos2::new(body.left(), ny),
        Vec2::new(body.width(), 46.0),
    );
    p.rect(
        normal,
        CornerRadius::same(8),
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
        CornerRadius::same(12),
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

    // Fechar minimizando (mantém a música tocando).
    let my = ny + 54.0;
    let close_row = Rect::from_min_size(
        Pos2::new(body.left(), my),
        Vec2::new(body.width(), 46.0),
    );
    p.rect(
        close_row,
        CornerRadius::same(8),
        theme.panel_hi,
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    ui::icon(
        p,
        Pos2::new(close_row.left() + 22.0, close_row.center().y),
        14.0,
        Icon::Close,
        if settings.minimize_on_close {
            theme.accent
        } else {
            theme.text_dim
        },
        1.6,
    );
    ui::text(
        p,
        Pos2::new(close_row.left() + 42.0, close_row.top() + 9.0),
        tr("Fechar minimizando"),
        10.5,
        Weight::Medium,
        theme.text,
    );
    ui::text(
        p,
        Pos2::new(close_row.left() + 42.0, close_row.top() + 25.0),
        tr("Ao fechar, a janela minimiza e a música continua"),
        9.0,
        Weight::Regular,
        theme.text_faint,
    );
    let mswitch = Rect::from_center_size(
        Pos2::new(close_row.right() - 26.0, close_row.center().y),
        Vec2::new(44.0, 24.0),
    );
    let mresp = ui
        .interact(mswitch, ui.scope_id().with("eq-minimize"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let mon = settings.minimize_on_close;
    p.rect_filled(
        mswitch,
        CornerRadius::same(12),
        if mon {
            theme.accent
        } else {
            theme.panel_hi
        },
    );
    p.circle_filled(
        Pos2::new(
            mswitch.left() + if mon { 32.0 } else { 12.0 },
            mswitch.center().y,
        ),
        8.0,
        if mon { theme.text } else { theme.text_dim },
    );
    if mresp.clicked() {
        settings.minimize_on_close = !settings.minimize_on_close;
        changed = true;
    }

    if preset_from_sliders && !on {
        settings.eq_enabled = true;
        changed = true;
    }
    changed
}
