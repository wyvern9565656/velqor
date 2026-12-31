//! Tela cheia de letras no estilo do Spotify: capa grande e controles à
//! esquerda, letra grande à direita. Tem dois estilos: "Letra" (linha atual
//! em destaque) e "Karaokê" (a linha atual é preenchida conforme é cantada).

use crate::i18n::tr;
use super::*;
use crate::lyrics::ParsedLyrics;

/// Disco com a capa estampada: anel com textura (o furo é vazado de verdade),
/// borda de vinil, sulcos e o anel central. `angle` em radianos.
pub(super) fn draw_disc(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    angle: f32,
    // Textura e proporção (largura/altura); a imagem é cortada ao centro.
    cover: Option<(egui::TextureId, f32)>,
    base: Color32,
) {
    const SEG: u32 = 120;
    let hole = radius * 0.07;
    let mut mesh = egui::epaint::Mesh::with_texture(cover.map(|(id, _)| id).unwrap_or_default());
    let tint = if cover.is_some() { Color32::WHITE } else { base };
    for i in 0..=SEG {
        let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
        for r in [hole, radius] {
            let (s, c) = (a + angle).sin_cos();
            let uv = if let Some((_, aspect)) = cover {
                let k = 0.5 * r / radius;
                Pos2::new(
                    0.5 + k * a.cos() * (1.0 / aspect).min(1.0),
                    0.5 + k * a.sin() * aspect.min(1.0),
                )
            } else {
                egui::epaint::WHITE_UV
            };
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center + Vec2::new(c, s) * r,
                uv,
                color: tint,
            });
        }
    }
    for i in 0..SEG {
        let v = i * 2;
        mesh.add_triangle(v, v + 1, v + 3);
        mesh.add_triangle(v, v + 3, v + 2);
    }
    p.add(egui::Shape::mesh(mesh));
    // Borda de vinil e sulcos.
    let rim = radius * 0.04;
    p.circle_stroke(center, radius - rim * 0.5, Stroke::new(rim, Color32::from_rgb(14, 14, 16)));
    p.circle_stroke(center, radius, Stroke::new(1.0, Color32::from_white_alpha(50)));
    for k in [0.42_f32, 0.54, 0.66, 0.77, 0.87] {
        p.circle_stroke(center, radius * k, Stroke::new(1.0, Color32::from_black_alpha(55)));
    }
    // Anel central e contorno do furo.
    let hub = radius * 0.21;
    p.circle_stroke(
        center,
        (hub + hole) * 0.5,
        Stroke::new(hub - hole, Color32::from_black_alpha(95)),
    );
    p.circle_stroke(center, hub, Stroke::new(1.5, Color32::from_white_alpha(110)));
    p.circle_stroke(center, hole, Stroke::new(2.0, Color32::from_white_alpha(170)));
}

/// Pinta `galley` já recortado até `frac` (0..1) do texto, linha a linha.
/// `fill` precisa ter sido montado com a cor do preenchimento.
fn karaoke_fill(
    p: &egui::Painter,
    pos: Pos2,
    fill: &std::sync::Arc<egui::Galley>,
    frac: f32,
) {
    let total: usize = fill.rows.iter().map(|r| r.row.glyphs.len()).sum();
    if total == 0 {
        return;
    }
    let mut left = frac.clamp(0.0, 1.0) * total as f32;
    for placed in fill.rows.iter() {
        let n = placed.row.glyphs.len() as f32;
        if n <= 0.0 {
            continue;
        }
        let f = (left / n).clamp(0.0, 1.0);
        left = (left - n).max(0.0);
        if f <= 0.0 {
            break;
        }
        let r = placed.rect().translate(pos.to_vec2());
        let clip = Rect::from_min_max(
            r.left_top(),
            Pos2::new(r.left() + r.width() * f, r.bottom()),
        );
        p.with_clip_rect(clip.intersect(p.clip_rect()))
            .galley(pos, fill.clone(), Color32::WHITE);
    }
}

impl VelqorApp {
    pub(crate) fn draw_immersive(&mut self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.immersive = false;
            return;
        }
        let p = ui.painter().clone();
        let p = &p;
        // Fundo na cor predominante da capa; destaque na segunda cor dela.
        // Capa sem cor mantém o destaque dos Ajustes.
        let mut tint = self
            .current_cover()
            .map(|(_, c)| c)
            .unwrap_or(theme.accent);
        let mut own = theme.clone();
        let accent = self
            .current()
            .and_then(|t| self.cover_accents.get(&t.id))
            .copied();
        if let Some(c) = accent {
            tint = ui::tuned(tint, (0.45, 0.80), (0.35, 0.55));
            let mut a = ui::tuned(c, (0.35, 0.80), (0.85, 1.0));
            // Azul e roxo puros são escuros demais para ler: clareia.
            let luma = 0.21 * a.r() as f32 + 0.72 * a.g() as f32 + 0.07 * a.b() as f32;
            if luma < 130.0 {
                a = lighten(a, (130.0 - luma) / 200.0);
            }
            own.accent = a;
            own.on_accent = Color32::from_rgb(12, 12, 14);
        }
        let theme = &own;
        let cover = self.current_cover();

        // Cobre a tela inteira e engole os cliques que iriam para baixo.
        ui.interact(
            screen,
            ui.scope_id().with("immersive-bg"),
            Sense::click_and_drag(),
        );
        p.rect_filled(screen, crate::ui::cr(0), theme.bg);
        ui::gradient(
            p,
            screen,
            alpha(mix(theme.bg, tint, 0.55), 255),
            alpha(mix(theme.bg, tint, 0.10), 255),
        );
        p.circle_filled(
            Pos2::new(screen.left() + screen.width() * 0.22, screen.center().y),
            screen.height() * 0.62,
            alpha(tint, 22),
        );

        let pad = 36.0;
        let mut close = false;
        if icon_button(
            ui,
            Rect::from_center_size(
                Pos2::new(screen.right() - pad, screen.top() + pad),
                Vec2::splat(36.0),
            ),
            Icon::Close,
            16.0,
            theme.text,
            false,
            theme,
        )
        .on_hover_text(tr("Fechar (Esc)"))
        .clicked()
        {
            close = true;
        }

        // Seletor de estilo (Letra / Karaokê).
        let chip_w = 84.0;
        let chip_h = 26.0;
        let chips_x = screen.right() - pad - 36.0 - 16.0 - chip_w * 2.0;
        for (i, (label, karaoke)) in [(tr("Letra"), false), (tr("Karaokê"), true)].into_iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(chips_x + i as f32 * chip_w, screen.top() + pad - chip_h * 0.5),
                Vec2::new(chip_w, chip_h),
            );
            let resp = ui
                .interact(r, ui.scope_id().with(("immersive-style", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = self.karaoke == karaoke;
            p.rect(
                r,
                crate::ui::cr(13),
                if active {
                    alpha(theme.accent, 220)
                } else if resp.hovered() {
                    Color32::from_white_alpha(26)
                } else {
                    Color32::from_white_alpha(12)
                },
                Stroke::NONE,
                StrokeKind::Inside,
            );
            text_center(
                p,
                r.center(),
                label,
                10.5,
                Weight::SemiBold,
                if active { theme.on_accent } else { theme.text },
            );
            if resp.clicked() {
                self.karaoke = karaoke;
                self.imm_lyric_last = None;
            }
        }

        // Ajuste fino da sincronia (vale só para esta faixa e fica salvo).
        {
            let y0 = screen.top() + pad + chip_h * 0.5 + 10.0;
            let mut delta = 0.0_f64;
            let minus = Rect::from_center_size(Pos2::new(chips_x + 14.0, y0 + 10.0), Vec2::new(26.0, 22.0));
            let plus = Rect::from_center_size(Pos2::new(chips_x + 14.0 + 94.0, y0 + 10.0), Vec2::new(26.0, 22.0));
            for (r, label, d) in [(minus, "−", -0.25), (plus, "+", 0.25)] {
                let resp = ui
                    .interact(r, ui.scope_id().with(("immersive-offset", label)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(if d < 0.0 { tr("Letra mais cedo (0,25 s)") } else { tr("Letra mais tarde (0,25 s)") });
                p.rect_filled(
                    r,
                    crate::ui::cr(8),
                    Color32::from_white_alpha(if resp.hovered() { 28 } else { 14 }),
                );
                text_center(p, r.center(), label, 13.0, Weight::SemiBold, theme.text);
                if resp.clicked() {
                    delta = d;
                }
            }
            let lbl = crate::tr_fmt!("Sincronia {:+.2} s", "Sync {:+.2} s", "Sincronía {:+.2} s", self.lyric_offset);
            text_center(
                p,
                Pos2::new(chips_x + 14.0 + 47.0, y0 + 10.0),
                lbl,
                9.5,
                Weight::Medium,
                theme.text_dim,
            );
            if delta != 0.0 {
                self.lyric_offset = ((self.lyric_offset + delta) * 100.0).round() / 100.0;
                self.imm_lyric_last = None;
                if let Some(id) = self.dock_track.clone() {
                    if self.lyric_offset.abs() < 0.001 {
                        self.settings.lyric_offsets.remove(&id);
                    } else {
                        self.settings.lyric_offsets.insert(id, self.lyric_offset);
                    }
                    save_settings(&self.settings);
                }
            }
            if let Some(diff) = self.lyric_mismatch {
                text_right(
                    p,
                    Pos2::new(screen.right() - pad - 36.0, y0 + 30.0),
                    crate::tr_fmt!(
                        "Esta letra é de uma versão {:.0} s {} que a faixa; ajuste a sincronia se estiver fora de tempo", "This lyric is from a version {:.0} s {} than the track; adjust the sync if it's off", "Esta letra es de una versión {:.0} s {} que la pista; ajusta la sincronía si va desfasada",
                        diff.abs(),
                        if diff > 0.0 { tr("mais longa") } else { tr("mais curta") }
                    ),
                    9.5,
                    Weight::Regular,
                    theme.text_faint,
                );
            }
        }

        // ---------- Coluna esquerda: capa, título, controles ----------
        let lx = screen.left() + pad * 1.6;
        let lw = (screen.width() * 0.36).clamp(240.0, 460.0);
        let size = lw.min((screen.height() - 330.0).max(140.0));
        let art_top = (screen.top() + (screen.height() - size - 190.0) * 0.5).max(screen.top() + 70.0);
        // Disco: 0 = recolhido atrás da capa, 1 = para fora (metade à mostra).
        // Para caber sem invadir a letra, a capa encolhe e vai para a esquerda.
        let t = ctx.animate_bool_with_time(ui.scope_id().with("disc-slide"), self.disc_out, 0.55);
        let t = t * t * (3.0 - 2.0 * t);
        let out_size = size.min(lw / 1.5);
        let art_size = egui::lerp(size..=out_size, t);
        let art = Rect::from_min_size(
            Pos2::new(
                egui::lerp(lx + (lw - size) * 0.5..=lx, t),
                art_top + (size - art_size) * 0.5,
            ),
            Vec2::splat(art_size),
        );
        let radius = art_size * 0.48;
        // Recolhido ainda sobra uma beirada, para lembrar que dá para puxar.
        let disc_center = Pos2::new(
            art.right() - radius + egui::lerp(art_size * 0.06..=radius, t),
            art.center().y,
        );
        let spinning = self.playback.playing && !self.is_buffering();
        if spinning {
            let dt = ui.input(|i| i.stable_dt).min(0.1);
            self.disc_angle = (self.disc_angle + dt * 1.6) % std::f32::consts::TAU;
            ctx.request_repaint();
        }
        let hit = art.union(Rect::from_center_size(disc_center, Vec2::splat(radius * 2.0)));
        if ui
            .interact(hit, ui.scope_id().with("immersive-disc"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.disc_out = !self.disc_out;
        }
        draw_disc(
            p,
            disc_center,
            radius,
            self.disc_angle,
            cover.as_ref().map(|(tex, _)| (tex.id(), 1.0)),
            mix(theme.panel_hi, tint, 0.45),
        );
        p.rect_filled(
            art.translate(Vec2::new(0.0, 8.0)).expand(2.0),
            crate::ui::cr(16),
            Color32::from_black_alpha(70),
        );
        p.rect_filled(art, crate::ui::cr(14), mix(theme.panel_hi, tint, 0.2));
        match &cover {
            Some((texture, color)) => {
                p.image(
                    texture.id(),
                    art,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                p.rect_stroke(
                    art,
                    crate::ui::cr(14),
                    Stroke::new(1.0, alpha(*color, 90)),
                    StrokeKind::Inside,
                );
            }
            None => icon(p, art.center(), size * 0.3, Icon::Music, theme.accent, 1.6),
        }

        let mut open_artist_track: Option<Track> = None;
        let mut open_album_track: Option<Track> = None;
        let mut y = art_top + size + 22.0;
        if let Some(t) = self.current().cloned() {
            let title = fit(p, &t.title, lw, 22.0, Weight::Bold);
            let tw = p
                .layout_no_wrap(title.clone(), font(22.0, Weight::Bold), theme.text)
                .size()
                .x;
            let title_hit = ui
                .interact(
                    Rect::from_min_size(Pos2::new(lx, y - 2.0), Vec2::new(tw.max(20.0), 30.0)),
                    ui.scope_id().with("immersive-title"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            text(
                p,
                Pos2::new(lx, y),
                title,
                22.0,
                Weight::Bold,
                if title_hit.hovered() { theme.accent } else { theme.text },
            );
            if title_hit.clicked() {
                open_album_track = Some(t.clone());
            }
            y += 32.0;
            let artist = fit(p, &t.artist, lw, 13.5, Weight::Medium);
            let aw = p
                .layout_no_wrap(artist.clone(), font(13.5, Weight::Medium), theme.text_dim)
                .size()
                .x;
            let artist_hit = ui
                .interact(
                    Rect::from_min_size(Pos2::new(lx, y - 2.0), Vec2::new(aw.max(20.0), 22.0)),
                    ui.scope_id().with("immersive-artist"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            text(
                p,
                Pos2::new(lx, y),
                artist,
                13.5,
                Weight::Medium,
                if artist_hit.hovered() { theme.accent } else { theme.text_dim },
            );
            if artist_hit.clicked() {
                open_artist_track = Some(t.clone());
            }
        } else {
            text(p, Pos2::new(lx, y), tr("Nada tocando"), 20.0, Weight::Bold, theme.text);
        }
        y += 34.0;

        // Barra de progresso.
        let duration = self.duration().max(0.1);
        let position = self.playback.position.clamp(0.0, duration);
        let bar = Rect::from_min_size(Pos2::new(lx, y), Vec2::new(lw, 4.0));
        p.rect_filled(bar, crate::ui::cr(2), alpha(theme.text, 50));
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * (position / duration) as f32, 4.0)),
            crate::ui::cr(2),
            theme.text,
        );
        let bar_hit = ui
            .interact(
                bar.expand2(Vec2::new(4.0, 9.0)),
                ui.scope_id().with("immersive-seek"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if bar_hit.clicked() || bar_hit.drag_stopped() {
            if let Some(pos) = bar_hit.interact_pointer_pos() {
                let f = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                self.seek_to(f as f64 * duration);
            }
        }
        text(p, Pos2::new(lx, y + 10.0), fmt_time(position), 9.5, Weight::Regular, theme.text_dim);
        text_right(
            p,
            Pos2::new(lx + lw, y + 10.0),
            if self.duration_known() {
                fmt_time(duration)
            } else {
                "–:––".to_string()
            },
            9.5,
            Weight::Regular,
            theme.text_dim,
        );
        y += 46.0;

        // Controles.
        let cx = lx + lw * 0.5;
        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx - 70.0, y), Vec2::splat(36.0)),
            Icon::Prev,
            20.0,
            theme.text,
            false,
            theme,
        )
        .clicked()
        {
            self.step_track(-1);
        }
        let play_rect = Rect::from_center_size(Pos2::new(cx, y), Vec2::splat(52.0));
        let play_resp = ui
            .interact(play_rect, ui.scope_id().with("immersive-play"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.circle_filled(
            play_rect.center(),
            26.0,
            if play_resp.hovered() { lighten(theme.accent, 0.12) } else { theme.accent },
        );
        if self.is_buffering() {
            ui::spinner(p, play_rect.center(), 12.0, theme.on_accent, self.spec_time, 2.4);
        } else {
            icon(
                p,
                play_rect.center() + Vec2::new(if self.playback.playing { 0.0 } else { 1.5 }, 0.0),
                20.0,
                if self.playback.playing { Icon::Pause } else { Icon::Play },
                theme.on_accent,
                2.0,
            );
        }
        if play_resp.clicked() {
            self.toggle_play();
        }
        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx + 70.0, y), Vec2::splat(36.0)),
            Icon::Next,
            20.0,
            theme.text,
            false,
            theme,
        )
        .clicked()
        {
            self.step_track(1);
        }

        // ---------- Coluna direita: letra ----------
        let rx = (lx + lw + pad * 2.0).max(screen.center().x - 20.0);
        let rw = (screen.right() - pad * 1.6 - rx).max(200.0);
        let area = Rect::from_min_max(
            Pos2::new(rx, screen.top() + pad * 2.0),
            Pos2::new(rx + rw, screen.bottom() - pad),
        );

        let (body, message): (Option<String>, String) = match &self.lyrics {
            LoadState::Ready(b) => (Some(b.clone()), String::new()),
            LoadState::Failed(m) => (None, m.clone()),
            _ => (None, tr("Buscando letra…").to_string()),
        };
        let karaoke = self.karaoke;
        let pos_now = self.playback.position - self.lyric_offset;
        let last = self.imm_lyric_last;
        let mut new_last = last;
        let mut seek: Option<f64> = None;

        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("immersive-lyrics")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.set_width(rw);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let p = &p;
                    let Some(body) = body else {
                        ui.add_space(area.height() * 0.35);
                        let galley = p.layout(
                            message.clone(),
                            font(20.0, Weight::SemiBold),
                            theme.text_dim,
                            rw,
                        );
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(rw, galley.size().y), Sense::hover());
                        p.galley(row.left_top(), galley, theme.text_dim);
                        return;
                    };
                    let parsed = ParsedLyrics::parse(&body);
                    if !parsed.timed {
                        ui.add_space(24.0);
                        let (hint, _) =
                            ui.allocate_exact_size(Vec2::new(rw, 22.0), Sense::hover());
                        text(
                            p,
                            hint.left_top(),
                            tr("Letra sem sincronização: o karaokê precisa de letra com tempo."),
                            10.5,
                            Weight::Medium,
                            theme.text_faint,
                        );
                        let galley = p.layout(
                            parsed.plain.clone(),
                            font(22.0, Weight::SemiBold),
                            alpha(theme.text, 220),
                            rw,
                        );
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(rw, galley.size().y), Sense::hover());
                        p.galley(row.left_top(), galley, alpha(theme.text, 220));
                        ui.add_space(80.0);
                        return;
                    }
                    let current = parsed.current_index(pos_now);
                    let (active_size, other_size) = if karaoke { (34.0, 26.0) } else { (30.0, 28.0) };
                    ui.add_space(area.height() * 0.38);
                    for (i, line) in parsed.lines.iter().enumerate() {
                        let is_active = current == Some(i);
                        let text_value = if line.text.trim().is_empty() {
                            "♪".to_string()
                        } else {
                            line.text.clone()
                        };
                        let dist = current.map(|c| (c as i64 - i as i64).unsigned_abs()).unwrap_or(9);
                        let base_a = if is_active {
                            255
                        } else {
                            (150.0 - dist as f32 * 22.0).clamp(60.0, 150.0) as u8
                        };
                        let size = if is_active { active_size } else { other_size };
                        let weight = Weight::Bold;
                        let color = if is_active && !karaoke {
                            theme.text
                        } else {
                            alpha(theme.text, if is_active { 120 } else { base_a })
                        };
                        let galley = p.layout(text_value.clone(), font(size, weight), color, rw);
                        let h = galley.size().y;
                        let (row, resp) = ui.allocate_exact_size(
                            Vec2::new(rw, h + 22.0),
                            Sense::click(),
                        );
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let text_pos = Pos2::new(row.left(), row.top() + 11.0);
                        if resp.hovered() && !is_active {
                            p.rect_filled(
                                row.shrink2(Vec2::new(-10.0, 4.0)),
                                crate::ui::cr(10),
                                Color32::from_white_alpha(10),
                            );
                        }
                        if is_active && karaoke {
                            p.galley(text_pos, galley, color);
                            let next = parsed
                                .lines
                                .get(i + 1)
                                .map(|n| n.time)
                                .unwrap_or(line.time + 5.0);
                            let span = (next - line.time).max(0.3);
                            // O LRC só marca o início de cada linha. Em linhas
                            // seguidas, o preenchimento acompanha o intervalo até a
                            // próxima (é o melhor tempo real que tem). Só quando o
                            // intervalo é bem maior que o esperado para o texto
                            // (pausa instrumental) ele é limitado, e mesmo assim
                            // com folga, para não correr à frente da voz.
                            let chars = text_value.chars().filter(|c| !c.is_whitespace()).count() as f64;
                            let expected = (chars / 9.0).clamp(1.5, 8.0);
                            let sung = if span <= expected * 2.0 {
                                span * 0.95
                            } else {
                                (expected * 1.6).min(span * 0.95)
                            };
                            let frac = (((pos_now - line.time) / sung) as f32).clamp(0.0, 1.0);
                            let fill = p.layout(text_value, font(size, weight), theme.accent, rw);
                            karaoke_fill(p, text_pos, &fill, frac);
                        } else {
                            p.galley(text_pos, galley, color);
                        }
                        if is_active && new_last != current {
                            ui.scroll_to_rect(row, Some(egui::Align::Center));
                            new_last = current;
                        }
                        if resp.clicked() {
                            seek = Some(line.time);
                        }
                    }
                    ui.add_space(area.height() * 0.5);
                });
        });
        self.imm_lyric_last = new_last;
        if let Some(t) = seek {
            self.seek_to(t);
        }

        if close {
            self.immersive = false;
        }
        if let Some(t) = open_artist_track {
            self.immersive = false;
            self.open_artist_of(&t);
        } else if let Some(t) = open_album_track {
            self.immersive = false;
            self.open_album_of(&t);
        }
    }
}
