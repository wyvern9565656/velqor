//! Coluna de widgets das páginas de lista (Biblioteca, Curtidas, Histórico,
//! Offline): relógio, imagem/GIF com molduras e disco.

use super::*;
use crate::i18n::tr;
use crate::model::{ClockStyle, ImageFrame, SideWidget, WidgetKind};
use egui::epaint::{Mesh, TextShape, Vertex};
use std::f32::consts::{PI, TAU};

const MAX_WIDGETS: usize = 4;
/// Limites menores que os do papel de parede: o widget é pequeno.
const IMAGE_MAX_DIM: u32 = 480;
const GIF_BUDGET: usize = 48 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct SideState {
    images: HashMap<PathBuf, Option<Wallpaper>>,
    pending: HashMap<PathBuf, Receiver<Option<Wallpaper>>>,
    pub(crate) editor_open: bool,
    angle: f32,
    last_time: f64,
}

impl SideState {
    /// Texturas pertencem ao contexto gráfico: ao ir para a bandeja, solta tudo.
    pub(crate) fn release(&mut self) {
        self.images.clear();
        self.pending.clear();
        self.editor_open = false;
    }
}

/// Largura da coluna (a mesma do antigo card "tocando agora").
pub(super) fn column_width(screen: Rect) -> f32 {
    let content_w = (screen.right() - RIGHT_PAD - screen.left() - CONTENT_X).max(320.0);
    (content_w * 0.29).clamp(200.0, 248.0)
}

impl VelqorApp {
    pub(super) fn has_side_column(&self, screen: Rect) -> bool {
        !self.settings.side_widgets.is_empty() && screen.width() >= 1050.0
    }

    pub(super) fn draw_side_widgets(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        top: f32,
        height: f32,
        theme: &Theme,
    ) {
        if !self.has_side_column(screen) {
            return;
        }
        let left = screen.left() + CONTENT_X;
        let width = column_width(screen) + 20.0;
        let widgets = self.settings.side_widgets.clone();
        let weight = |w: &SideWidget| if w.kind == WidgetKind::Clock { 0.6 } else { 1.0 };
        let total: f32 = widgets.iter().take(MAX_WIDGETS).map(weight).sum();
        let gap = 8.0;
        let count = widgets.len().min(MAX_WIDGETS) as f32;
        let free = height + 6.0 - gap * (count - 1.0);

        let now = ui.input(|i| i.time);
        let dt = (now - self.side.last_time).clamp(0.0, 0.1) as f32;
        self.side.last_time = now;
        if self.playback.playing && !self.is_buffering() {
            self.side.angle = (self.side.angle + dt * 1.6) % TAU;
        }

        let mut y = top - 6.0;
        for widget in widgets.iter().take(MAX_WIDGETS) {
            let h = free * weight(widget) / total;
            let card = Rect::from_min_size(Pos2::new(left - 10.0, y), Vec2::new(width, h));
            y += h + gap;
            let p = ui.painter().clone().with_clip_rect(card);
            // Sem fundo próprio: o cartão de conteúdo atrás já é o painel de
            // vidro, e outra camada por cima deixaria o widget mais claro.
            p.rect_stroke(
                card,
                crate::ui::cr(14),
                Stroke::new(1.0, theme.border_soft),
                egui::StrokeKind::Inside,
            );
            let inner = card.shrink(10.0);
            match widget.kind {
                WidgetKind::Clock => draw_clock(ui.ctx(), &p, inner, widget.clock, theme),
                WidgetKind::Image => self.draw_image_widget(ui, &p, inner, widget, theme),
                WidgetKind::Disc => self.draw_disc_widget(ui.ctx(), &p, inner, widget, theme),
                WidgetKind::Calendar => draw_calendar(&p, inner, theme),
                WidgetKind::Note => draw_note(&p, card, &widget.caption, widget.note_color, theme),
                WidgetKind::Waves => {
                    draw_waves(ui.ctx(), &p, inner, self.playback.playing, theme)
                }
            }
        }
    }

    /// Quadro atual da imagem; carrega em outra thread na primeira vez.
    fn widget_image(
        &mut self,
        ctx: &egui::Context,
        path: Option<&PathBuf>,
    ) -> Option<(egui::TextureId, f32)> {
        let path = path?;
        if let Some(rx) = self.side.pending.get(path) {
            if let Ok(image) = rx.try_recv() {
                self.side.pending.remove(path);
                self.side.images.insert(path.clone(), image);
            }
        } else if !self.side.images.contains_key(path) {
            let (tx, rx) = channel();
            self.side.pending.insert(path.clone(), rx);
            let (ctx, path) = (ctx.clone(), path.clone());
            std::thread::spawn(move || {
                let _ = tx.send(Wallpaper::load_with(&ctx, &path, IMAGE_MAX_DIM, GIF_BUDGET));
                ctx.request_repaint();
            });
        }
        let image = self.side.images.get(path)?.as_ref()?;
        let (index, remaining) = image.frame_at(ctx.input(|i| i.time) as f32);
        if image.frames.len() > 1 {
            ctx.request_repaint_after(Duration::from_secs_f32(remaining.max(0.02)));
        }
        Some((image.frames[index].id(), image.aspect))
    }

    fn draw_image_widget(
        &mut self,
        ui: &mut Ui,
        p: &egui::Painter,
        area: Rect,
        widget: &SideWidget,
        theme: &Theme,
    ) {
        let first = self.widget_image(ui.ctx(), widget.image.as_ref());
        let second = self.widget_image(ui.ctx(), widget.image2.as_ref());
        let Some(first) = first else {
            text_center(
                p,
                area.center(),
                tr("Escolha uma imagem"),
                10.5,
                Weight::Medium,
                theme.text_faint,
            );
            return;
        };
        match widget.frame {
            ImageFrame::Plain => {
                image_rect(p, first, area, area.center(), 0.0);
            }
            ImageFrame::Polaroid => {
                let w = area.width().min(area.height() * 0.85) * 0.94;
                let frame = Rect::from_center_size(area.center(), Vec2::new(w, w / 0.85 * 0.96));
                let tilt = -0.045;
                let center = frame.center();
                solid_quad(p, frame, center, tilt, Color32::from_rgb(244, 241, 234));
                let border = w * 0.055;
                let photo = Rect::from_min_max(
                    frame.min + Vec2::splat(border),
                    Pos2::new(frame.right() - border, frame.bottom() - w * 0.19),
                );
                image_rect(p, first, photo, center, tilt);
                if !widget.caption.is_empty() {
                    let galley = p.layout_no_wrap(
                        widget.caption.clone(),
                        font(11.0, Weight::Medium),
                        Color32::from_rgb(50, 46, 52),
                    );
                    let middle = Pos2::new(center.x, frame.bottom() - w * 0.095);
                    let pos = rotate(middle - galley.size() * 0.5, center, tilt);
                    p.add(
                        TextShape::new(pos, galley, Color32::from_rgb(50, 46, 52))
                            .with_angle(tilt),
                    );
                }
            }
            ImageFrame::Heart => {
                // Fecha quando toca e abre na pausa; o clique troca na hora, até a
                // música mudar entre tocando e pausada.
                let playing = self.playback.playing;
                let id = ui.scope_id().with(("locket", area.min.y as i32));
                let chosen = ui
                    .data(|d| d.get_temp::<(bool, bool)>(id))
                    .filter(|(when, _)| *when == playing);
                let mut is_open = chosen.map_or(!playing, |(_, open)| open);
                if ui
                    .interact(area, id, Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    is_open = !is_open;
                    ui.data_mut(|d| d.insert_temp(id, (playing, is_open)));
                }
                let t = ui.ctx().animate_bool_with_time(id.with("anim"), is_open, 0.7);
                draw_locket(p, area, first, second, t * t * (3.0 - 2.0 * t));
            }
        }
    }

    fn draw_disc_widget(
        &mut self,
        ctx: &egui::Context,
        p: &egui::Painter,
        area: Rect,
        widget: &SideWidget,
        theme: &Theme,
    ) {
        let image = if widget.image.is_some() {
            self.widget_image(ctx, widget.image.as_ref())
        } else {
            if let Some(track) = self.current().cloned() {
                self.ensure_cover(&track);
            }
            self.current_cover().map(|(texture, _)| {
                let size = texture.size_vec2();
                (texture.id(), size.x / size.y.max(1.0))
            })
        };
        let radius = area.width().min(area.height()) * 0.5 - 2.0;
        let center = area.center();
        let angle = self.side.angle;
        // O mesmo disco do modo letra.
        super::immersive::draw_disc(
            p,
            center,
            radius,
            angle,
            image,
            mix(theme.panel_hi, theme.accent, 0.45),
        );
        if self.playback.playing {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    /// Janela onde a pessoa escolhe o que vai na coluna.
    pub(super) fn draw_widget_editor(&mut self, ctx: &egui::Context) {
        if !self.side.editor_open {
            return;
        }
        let look = self.look();
        let theme = &Theme::new(look.accent, look.background);
        let mut open = true;
        let mut list = self.settings.side_widgets.clone();
        let frame = egui::Frame::new()
            .fill(theme.panel)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(crate::ui::cr(14))
            .inner_margin(18);
        egui::Window::new("widgets-editor")
            .title_bar(false)
            .resizable(false)
            .frame(frame)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tr("Widgets")).font(font(17.0, Weight::SemiBold)).color(theme.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Concluir")).clicked() {
                            open = false;
                        }
                        ui.label(egui::RichText::new(format!("{}/{}", list.len(), MAX_WIDGETS)).color(theme.text_dim));
                    });
                });
                // Galeria: um toque adiciona o widget.
                let full = list.len() >= MAX_WIDGETS;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                    for kind in KINDS {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(134.0, 74.0), Sense::click());
                        let hot = resp.hovered() && !full;
                        let p = ui.painter();
                        p.rect(
                            r,
                            crate::ui::cr(10),
                            if hot { theme.accent_soft } else { theme.panel_hi },
                            Stroke::new(1.0, if hot { theme.accent } else { theme.border_soft }),
                            egui::StrokeKind::Inside,
                        );
                        let art = Rect::from_center_size(r.center() - Vec2::new(0.0, 10.0), Vec2::new(36.0, 34.0));
                        preview(p, art, kind, if full { theme.text_faint } else { theme.accent });
                        text_center(p, Pos2::new(r.center().x, r.bottom() - 13.0), kind_name(kind), 10.5, Weight::Medium, if full { theme.text_faint } else { theme.text });
                        if resp.clicked() && !full {
                            list.push(SideWidget { kind, ..Default::default() });
                        }
                    }
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    if list.is_empty() {
                        ui.label(egui::RichText::new(tr("Sem widgets: a lista usa a largura toda.")).color(theme.text_dim));
                    }
                    let (mut remove, mut swap) = (None, None);
                    let len = list.len();
                    for (i, w) in list.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            egui::Frame::new()
                                .fill(theme.panel_hi)
                                .corner_radius(crate::ui::cr(10))
                                .inner_margin(12)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(kind_name(w.kind)).font(font(12.0, Weight::SemiBold)).color(theme.text));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.button(tr("Remover")).clicked() {
                                                remove = Some(i);
                                            }
                                            if i + 1 < len && ui.button(tr("Descer")).clicked() {
                                                swap = Some(i);
                                            }
                                            if i > 0 && ui.button(tr("Subir")).clicked() {
                                                swap = Some(i - 1);
                                            }
                                        });
                                    });
                                    match w.kind {
                                        WidgetKind::Clock => {
                                            ui.horizontal(|ui| {
                                                ui.selectable_value(&mut w.clock, ClockStyle::Digital, tr("Digital"));
                                                ui.selectable_value(&mut w.clock, ClockStyle::Analog, tr("Ponteiros"));
                                            });
                                        }
                                        WidgetKind::Image => {
                                            ui.horizontal(|ui| {
                                                ui.selectable_value(&mut w.frame, ImageFrame::Plain, tr("Simples"));
                                                ui.selectable_value(&mut w.frame, ImageFrame::Polaroid, "Polaroid");
                                                ui.selectable_value(&mut w.frame, ImageFrame::Heart, tr("Medalhão"));
                                            });
                                            path_field(ui, &mut w.image, tr("Caminho da imagem ou GIF"));
                                            if w.frame == ImageFrame::Heart {
                                                path_field(ui, &mut w.image2, tr("Segunda imagem (opcional)"));
                                            }
                                            if w.frame == ImageFrame::Polaroid {
                                                ui.add(egui::TextEdit::singleline(&mut w.caption).hint_text(tr("Legenda")).char_limit(28));
                                            }
                                        }
                                        WidgetKind::Disc => path_field(ui, &mut w.image, tr("Vazio = capa da música atual")),
                                        WidgetKind::Note => {
                                            ui.add(egui::TextEdit::multiline(&mut w.caption).hint_text(tr("Escreva seu recado")).char_limit(120).desired_rows(2));
                                            note_colors(ui, &mut w.note_color);
                                        }
                                        WidgetKind::Calendar | WidgetKind::Waves => {}
                                    }
                                });
                        });
                    }
                    if let Some(i) = swap {
                        list.swap(i, i + 1);
                    }
                    if let Some(i) = remove {
                        list.remove(i);
                    }
                });
            });
        self.side.editor_open = open;
        if list != self.settings.side_widgets {
            self.settings.side_widgets = list;
            save_settings(&self.settings);
        }
    }
}

const KINDS: [WidgetKind; 6] = [
    WidgetKind::Clock,
    WidgetKind::Image,
    WidgetKind::Disc,
    WidgetKind::Calendar,
    WidgetKind::Note,
    WidgetKind::Waves,
];

fn kind_name(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Clock => tr("Relógio"),
        WidgetKind::Image => tr("Imagem"),
        WidgetKind::Disc => tr("Disco"),
        WidgetKind::Calendar => tr("Calendário"),
        WidgetKind::Note => tr("Recado"),
        WidgetKind::Waves => tr("Ondas"),
    }
}

/// Miniatura desenhada de cada widget na galeria.
fn preview(p: &egui::Painter, r: Rect, kind: WidgetKind, color: Color32) {
    let c = r.center();
    let line = Stroke::new(1.8, color);
    let seg = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([c + Vec2::new(a.0, a.1), c + Vec2::new(b.0, b.1)], line);
    };
    let frame = |w: f32, h: f32| {
        p.rect_stroke(Rect::from_center_size(c, Vec2::new(w, h)), crate::ui::cr(4), line, egui::StrokeKind::Inside);
    };
    match kind {
        WidgetKind::Clock => {
            p.circle_stroke(c, 15.0, line);
            seg((0.0, 0.0), (0.0, -10.0));
            seg((0.0, 0.0), (7.0, 3.0));
        }
        WidgetKind::Image => {
            frame(34.0, 28.0);
            seg((-14.0, 10.0), (-4.0, -1.0));
            seg((-4.0, -1.0), (5.0, 9.0));
            p.circle_filled(c + Vec2::new(8.0, -6.0), 3.0, color);
        }
        WidgetKind::Disc => {
            p.circle_stroke(c, 15.0, line);
            p.circle_stroke(c, 5.0, line);
        }
        WidgetKind::Calendar => {
            frame(32.0, 30.0);
            seg((-15.0, -6.0), (15.0, -6.0));
            for x in [-8.0, 0.0, 8.0] {
                for y in [1.0, 8.0] {
                    p.circle_filled(c + Vec2::new(x, y), 1.8, color);
                }
            }
        }
        WidgetKind::Note => {
            frame(28.0, 32.0);
            for y in [-7.0, 0.0, 7.0] {
                seg((-8.0, y), (8.0, y));
            }
        }
        WidgetKind::Waves => {
            for (i, h) in [8.0, 18.0, 28.0, 14.0, 22.0].into_iter().enumerate() {
                let x = (i as f32 - 2.0) * 7.0;
                seg((x, -h * 0.5), (x, h * 0.5));
            }
        }
    }
}

fn draw_calendar(p: &egui::Painter, area: Rect, theme: &Theme) {
    let tm = local_time();
    let year = tm.tm_year + 1900;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match tm.tm_mon {
        1 => 28 + leap as i32,
        3 | 5 | 8 | 10 => 30,
        _ => 31,
    };
    let first = (tm.tm_wday - (tm.tm_mday - 1)).rem_euclid(7);
    let rows = (first + days + 6) / 7;
    let cell = Vec2::new(area.width() / 7.0, area.height() / (rows as f32 + 1.0));
    let size = (cell.y * 0.7).clamp(6.0, 11.0);
    let at = |col: i32, row: i32| {
        area.min + Vec2::new((col as f32 + 0.5) * cell.x, (row as f32 + 0.5) * cell.y)
    };
    for (col, d) in ["D", "S", "T", "Q", "Q", "S", "S"].into_iter().enumerate() {
        text_center(p, at(col as i32, 0), d, size, Weight::SemiBold, theme.text_faint);
    }
    for day in 1..=days {
        let slot = first + day - 1;
        let pos = at(slot % 7, slot / 7 + 1);
        let today = day == tm.tm_mday;
        if today {
            p.circle_filled(pos, cell.x.min(cell.y) * 0.5, theme.accent);
        }
        text_center(p, pos, day.to_string(), size, Weight::Medium, if today { theme.on_accent } else { theme.text });
    }
}

fn draw_note(p: &egui::Painter, card: Rect, note: &str, fill: Option<[u8; 3]>, theme: &Theme) {
    // Com fundo colorido, o texto vira escuro ou claro conforme a luminosidade.
    let ink = fill.map(|c| {
        p.rect_filled(card, crate::ui::cr(14), ui::rgb(c));
        let luma = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
        if luma > 140.0 { Color32::from_rgb(24, 24, 28) } else { Color32::WHITE }
    });
    let (value, color) = if note.trim().is_empty() {
        (tr("Escreva seu recado"), ink.unwrap_or(theme.text_faint))
    } else {
        (note, ink.unwrap_or(theme.text))
    };
    let area = card.shrink(10.0);
    let galley = p.layout(value.to_owned(), font(13.0, Weight::Medium), color, area.width());
    let pos = area.center() - galley.size() * 0.5;
    p.with_clip_rect(area).galley(pos, galley, color);
}

/// Fundo do recado: nenhum, cores prontas ou qualquer outra pelo seletor.
fn note_colors(ui: &mut Ui, value: &mut Option<[u8; 3]>) {
    const PRESETS: [[u8; 3]; 6] = [
        [250, 220, 120],
        [245, 160, 185],
        [150, 215, 170],
        [140, 195, 245],
        [190, 170, 245],
        [60, 64, 84],
    ];
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Cor de fundo"));
        if ui.selectable_label(value.is_none(), tr("Padrão")).clicked() {
            *value = None;
        }
        for color in PRESETS {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            ui.painter().circle_filled(rect.center(), 9.0, ui::rgb(color));
            if *value == Some(color) {
                ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(1.5, Color32::WHITE));
            }
            if resp.clicked() {
                *value = Some(color);
            }
        }
        let mut picked = value.unwrap_or([128, 128, 128]);
        if ui.color_edit_button_srgb(&mut picked).changed() {
            *value = Some(picked);
        }
    });
}

/// Barras decorativas: mexem enquanto toca e ficam baixas na pausa.
fn draw_waves(ctx: &egui::Context, p: &egui::Painter, area: Rect, playing: bool, theme: &Theme) {
    let time = ctx.input(|i| i.time) as f32;
    let step = area.width() / 18.0;
    for i in 0..18 {
        let n = i as f32;
        let level = if playing {
            0.2 + 0.75 * ((time * 3.1 + n * 0.7).sin() * (time * 1.7 + n * 0.31).cos()).abs()
        } else {
            0.06
        };
        let x = area.left() + (n + 0.5) * step;
        let h = area.height() * level * 0.5;
        p.line_segment(
            [Pos2::new(x, area.center().y - h), Pos2::new(x, area.center().y + h)],
            Stroke::new(step * 0.55, theme.accent),
        );
    }
    if playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

/// Campo de caminho; aceita `~/` e aspas coladas do gerenciador de arquivos.
fn path_field(ui: &mut Ui, value: &mut Option<PathBuf>, hint: &str) {
    let mut s = value
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let changed = ui
        .add(egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(280.0))
        .changed();
    if !changed {
        return;
    }
    let clean = s.trim().trim_matches(|c| c == '\'' || c == '"');
    let clean = clean.strip_prefix("file://").unwrap_or(clean);
    let path = match (clean.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(clean),
    };
    *value = (!clean.is_empty()).then_some(path);
}

fn rotate(point: Pos2, center: Pos2, angle: f32) -> Pos2 {
    center + egui::emath::Rot2::from_angle(angle) * (point - center)
}

/// UV que preenche `target` com a imagem sem distorcer (corta as sobras).
fn cover_uv(pos: Pos2, target: Rect, aspect: f32) -> Pos2 {
    let size = if aspect > target.aspect_ratio() {
        Vec2::new(target.height() * aspect, target.height())
    } else {
        Vec2::new(target.width(), target.width() / aspect)
    };
    let d = pos - target.center();
    Pos2::new(0.5 + d.x / size.x, 0.5 + d.y / size.y)
}

fn image_rect(
    p: &egui::Painter,
    (id, aspect): (egui::TextureId, f32),
    rect: Rect,
    pivot: Pos2,
    angle: f32,
) {
    let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    let mut mesh = Mesh::with_texture(id);
    for c in corners {
        mesh.vertices.push(Vertex {
            pos: rotate(c, pivot, angle),
            uv: cover_uv(c, rect, aspect),
            color: Color32::WHITE,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

fn solid_quad(p: &egui::Painter, rect: Rect, pivot: Pos2, angle: f32, color: Color32) {
    let points = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()]
        .map(|c| rotate(c, pivot, angle));
    p.add(egui::Shape::convex_polygon(points.to_vec(), color, Stroke::NONE));
}

/// Ponto do contorno do coração (`i` de 0 a 1 dá a volta inteira), em unidades
/// locais: x de -16 a 16, y de -12 (topo) a 17 (ponta).
fn heart_point(i: f32) -> Vec2 {
    let t = i * TAU;
    Vec2::new(
        // Um pouco de `sin` puro deixa o coração mais gordinho e a ponta macia.
        16.0 * (0.84 * t.sin().powi(3) + 0.16 * t.sin()),
        -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()),
    )
}

const HEART_STEPS: usize = 96;

/// Contorno do coração reduzido por `size`, já levado para a tela por `place`.
fn heart_line(size: f32, place: &impl Fn(Vec2) -> Pos2) -> Vec<Pos2> {
    (0..HEART_STEPS)
        .map(|i| place(heart_point(i as f32 / HEART_STEPS as f32) * size))
        .collect()
}

/// Traça segmento por segmento: as emendas do egui criam farpas na ponta e no
/// vinco do coração.
fn stroke_path(p: &egui::Painter, points: &[Pos2], closed: bool, stroke: Stroke) {
    for pair in points.windows(2) {
        p.line_segment([pair[0], pair[1]], stroke);
    }
    if let (true, Some(&a), Some(&b)) = (closed, points.last(), points.first()) {
        p.line_segment([a, b], stroke);
    }
}

/// Preenche o coração em anéis concêntricos; `paint` dá a UV e a cor de cada
/// ponto local, o que permite o degradê do metal.
fn heart_fill(
    p: &egui::Painter,
    texture: egui::TextureId,
    size: f32,
    place: &impl Fn(Vec2) -> Pos2,
    paint: impl Fn(Vec2) -> (Pos2, Color32),
) {
    const RINGS: usize = 8;
    let mut mesh = Mesh::with_texture(texture);
    for ring in 0..=RINGS {
        let k = ring as f32 / RINGS as f32 * size;
        for i in 0..HEART_STEPS {
            let local = heart_point(i as f32 / HEART_STEPS as f32) * k;
            let (uv, color) = paint(local);
            mesh.vertices.push(Vertex { pos: place(local), uv, color });
        }
    }
    let n = HEART_STEPS as u32;
    for ring in 0..RINGS as u32 {
        for i in 0..n {
            let (a, b) = (ring * n + i, ring * n + (i + 1) % n);
            mesh.add_triangle(a, a + n, b + n);
            mesh.add_triangle(a, b + n, b);
        }
    }
    p.add(mesh);
}

const GOLD_LIGHT: Color32 = Color32::from_rgb(255, 232, 178);
const GOLD: Color32 = Color32::from_rgb(214, 170, 100);
const GOLD_DARK: Color32 = Color32::from_rgb(130, 92, 46);

/// Ouro polido e abaulado: luz vinda de cima à esquerda, bordas mais escuras.
fn gold_at(local: Vec2) -> Color32 {
    let slope = ((local.x + local.y + 6.0) / 36.0 + 0.5).clamp(0.0, 1.0);
    let base = mix(mix(GOLD_LIGHT, GOLD, 0.35), mix(GOLD, GOLD_DARK, 0.45), slope);
    let edge = (local.length() / 17.0).clamp(0.0, 1.0).powi(3);
    let spot = (-(local - Vec2::new(-7.0, -5.0)).length_sq() / 22.0).exp();
    mix(mix(base, GOLD_DARK, edge * 0.35), Color32::from_rgb(255, 252, 238), spot * 0.85)
}

/// Casca de ouro lisa, com aro.
fn gold_shell(p: &egui::Painter, place: &impl Fn(Vec2) -> Pos2) {
    heart_fill(p, egui::TextureId::default(), 1.0, place, |v| (egui::epaint::WHITE_UV, gold_at(v)));
    stroke_path(p, &heart_line(1.0, place), true, Stroke::new(1.6, GOLD_DARK));
}

/// Gravação em relevo: um sulco escuro com o reflexo logo abaixo.
fn engrave(p: &egui::Painter, points: Vec<Pos2>, closed: bool) {
    let light: Vec<Pos2> = points.iter().map(|q| *q + Vec2::new(0.8, 0.9)).collect();
    for (line, color) in [(light, alpha(GOLD_LIGHT, 190)), (points, alpha(GOLD_DARK, 220))] {
        stroke_path(p, &line, closed, Stroke::new(1.1, color));
    }
}

/// Frente do medalhão: filetes na borda e arabescos espelhados.
fn front_details(p: &egui::Painter, place: &impl Fn(Vec2) -> Pos2) {
    engrave(p, heart_line(0.84, place), true);
    engrave(p, heart_line(0.76, place), true);
    for side in [-1.0_f32, 1.0] {
        // Caracol que sai do centro e se enrola em cada lado.
        let curl: Vec<Pos2> = (0..=40)
            .map(|i| {
                let t = i as f32 / 40.0;
                let a = 2.4 - t * 7.2;
                let r = 4.4 * (1.0 - t * 0.78);
                place(Vec2::new(side * (5.4 + a.cos() * r), -1.6 + a.sin() * r))
            })
            .collect();
        engrave(p, curl, false);
        // Duas folhinhas abaixo do arabesco.
        for (from, to) in [(Vec2::new(1.2, 10.5), Vec2::new(6.2, 6.0)), (Vec2::new(0.8, 9.0), Vec2::new(2.4, 5.4))] {
            let normal = (to - from).rot90() * 0.22;
            let leaf: Vec<Pos2> = (0..24)
                .map(|i| {
                    let (t, turn) = if i < 12 { (i as f32 / 12.0, 1.0) } else { (2.0 - i as f32 / 12.0, -1.0) };
                    let v = from + (to - from) * t + normal * (t * PI).sin() * turn;
                    place(Vec2::new(side * v.x, v.y))
                })
                .collect();
            engrave(p, leaf, true);
        }
    }
    // Coraçãozinho central.
    engrave(p, heart_line(0.16, &|v| place(v + Vec2::new(0.0, 2.0))), true);
}

/// Lado de dentro: a foto presa num aro. Sem foto, um coração gravado.
/// `open` dá a posição do ponto com o medalhão todo aberto, para a foto não
/// sair espelhada na tampa.
fn inside(
    p: &egui::Painter,
    place: &impl Fn(Vec2) -> Pos2,
    open: impl Fn(Vec2) -> Vec2,
    image: Option<(egui::TextureId, f32)>,
) {
    gold_shell(p, place);
    match image {
        Some((id, aspect)) => {
            let target = Rect::from_min_max(Pos2::new(-13.5, -10.0), Pos2::new(13.5, 14.0));
            heart_fill(p, id, 0.83, place, |v| {
                (cover_uv(open(v).to_pos2(), target, aspect), Color32::WHITE)
            });
        }
        None => {
            heart_fill(p, egui::TextureId::default(), 0.83, place, |v| {
                (egui::epaint::WHITE_UV, mix(gold_at(-v), GOLD_DARK, 0.12))
            });
            engrave(p, heart_line(0.3, place), true);
        }
    }
    stroke_path(p, &heart_line(0.83, place), true, Stroke::new(1.4, GOLD_DARK));
    stroke_path(p, &heart_line(0.88, place), true, Stroke::new(1.0, alpha(GOLD_LIGHT, 220)));
}

/// Corrente: elos alternando de frente (ovais) e de perfil (traços).
fn chain(p: &egui::Painter, from: Pos2, to: Pos2, sag: f32) {
    let middle = from + (to - from) * 0.5 + Vec2::new(0.0, sag);
    let at = |t: f32| {
        let a = from.lerp(middle, t);
        a.lerp(middle.lerp(to, t), t)
    };
    let links = (from.distance(to) / 4.6).round().max(1.0) as usize;
    for i in 0..links {
        let (a, b) = (at(i as f32 / links as f32), at((i + 1) as f32 / links as f32));
        let (center, dir) = (a.lerp(b, 0.5), (b - a).normalized());
        if i % 2 == 0 {
            let normal = dir.rot90();
            let oval: Vec<Pos2> = (0..12)
                .map(|k| {
                    let (s, c) = (k as f32 / 12.0 * TAU).sin_cos();
                    center + dir * c * 3.4 + normal * s * 2.1
                })
                .collect();
            p.add(egui::Shape::closed_line(oval, Stroke::new(1.2, GOLD)));
        } else {
            p.line_segment([center - dir * 3.2, center + dir * 3.2], Stroke::new(2.0, GOLD_LIGHT));
        }
    }
}

/// Medalhão de coração no colar. Fechado é um coração inteiro, com a frente
/// trabalhada; ao abrir (`open` de 0 a 1) a tampa gira na dobradiça da lateral
/// e mostra as fotos: a primeira no fundo, a segunda por dentro da tampa.
fn draw_locket(
    p: &egui::Painter,
    area: Rect,
    first: (egui::TextureId, f32),
    second: Option<(egui::TextureId, f32)>,
    open: f32,
) {
    // Aberto ocupa o dobro da largura, então a escala acompanha a abertura.
    let room = area.height() - 34.0;
    let closed_scale = ((area.width() - 36.0) / 32.0).min(room / 29.0);
    let open_scale = ((area.width() - 6.0) / 64.0).min(room / 29.0);
    let scale = egui::lerp(closed_scale..=open_scale, open);
    let center = Pos2::new(
        area.center().x + 16.0 * scale * open,
        area.bottom() - 4.0 - 17.0 * scale - (room - 29.0 * scale).max(0.0) * 0.5,
    );
    let back = |v: Vec2| center + v * scale;

    // A tampa gira em torno do eixo vertical x = -16 (a dobradiça).
    let (sin, cos) = (open * PI).sin_cos();
    let lid = |v: Vec2| {
        let reach = v.x + 16.0;
        let depth = 1.0 + sin * reach / 32.0 * 0.16;
        center + Vec2::new(-16.0 + reach * cos, v.y * depth) * scale
    };

    // Sombra e corrente ficam atrás do medalhão.
    let shadow = |v: Vec2| back(v) + Vec2::new(3.0, 5.0);
    heart_fill(p, egui::TextureId::default(), 1.02, &shadow, |_| {
        (egui::epaint::WHITE_UV, Color32::from_black_alpha(70))
    });
    let notch = back(heart_point(0.0));
    let bail = notch - Vec2::new(0.0, 7.0);
    for side in [-1.0_f32, 1.0] {
        let from = Pos2::new(area.center().x + side * area.width() * 0.34, area.top() - 12.0);
        chain(p, from, bail - Vec2::new(-side * 2.0, 4.0), 7.0);
    }

    // Fundo (um pouco deslocado dá a espessura de medalhão fechado).
    let thickness = |v: Vec2| back(v) + Vec2::new(1.6, 2.0);
    gold_shell(p, &thickness);
    if open > 0.0 {
        inside(p, &back, |v| v, Some(first));
    }

    if cos >= 0.0 {
        gold_shell(p, &lid);
        front_details(p, &lid);
    } else {
        inside(p, &lid, |v| Vec2::new(-v.x, v.y), second);
    }

    // Dobradiça.
    let hinge = back(Vec2::new(-16.0, -3.5));
    for k in [-1.0_f32, 0.0, 1.0] {
        let knuckle = Rect::from_center_size(hinge + Vec2::new(0.0, k * 4.6), Vec2::new(4.0, 4.0));
        p.rect(knuckle, CornerRadius::same(2), GOLD, Stroke::new(0.8, GOLD_DARK), egui::StrokeKind::Inside);
    }

    // Argola que prende o coração na corrente.
    p.circle_stroke(bail - Vec2::new(0.0, 3.0), 4.0, Stroke::new(2.0, GOLD));
    let drop = Rect::from_center_size(bail + Vec2::new(0.0, 4.0), Vec2::new(6.0, 11.0));
    p.rect(drop, CornerRadius::same(3), GOLD, Stroke::new(1.0, GOLD_DARK), egui::StrokeKind::Inside);
}

fn local_time() -> libc::tm {
    // SAFETY: `localtime_r` só escreve em `tm`, que é nosso; zerado é válido.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm
    }
}

fn draw_clock(ctx: &egui::Context, p: &egui::Painter, area: Rect, style: ClockStyle, theme: &Theme) {
    let tm = local_time();
    match style {
        ClockStyle::Digital => {
            let size = (area.height() * 0.55).min(area.width() * 0.28);
            text_center(
                p,
                area.center() - Vec2::new(0.0, 7.0),
                format!("{:02}:{:02}", tm.tm_hour, tm.tm_min),
                size,
                Weight::SemiBold,
                theme.text,
            );
            text_center(
                p,
                Pos2::new(area.center().x, area.center().y + size * 0.5),
                format!("{:02}/{:02}", tm.tm_mday, tm.tm_mon + 1),
                11.0,
                Weight::Medium,
                theme.text_dim,
            );
        }
        ClockStyle::Analog => {
            let c = area.center();
            let r = area.width().min(area.height()) * 0.5 - 1.0;
            p.circle_stroke(c, r, Stroke::new(1.5, alpha(theme.accent, 150)));
            for i in 0..12 {
                let dir = Vec2::angled(i as f32 / 12.0 * TAU);
                p.line_segment([c + dir * r * 0.86, c + dir * r * 0.95], Stroke::new(1.0, theme.text_faint));
            }
            let hand = |turn: f32, len: f32, width: f32, color: Color32| {
                let dir = Vec2::angled(turn * TAU - PI * 0.5);
                p.line_segment([c, c + dir * r * len], Stroke::new(width, color));
            };
            let minutes = tm.tm_min as f32 + tm.tm_sec as f32 / 60.0;
            hand((tm.tm_hour as f32 + minutes / 60.0) / 12.0, 0.5, 3.0, theme.text);
            hand(minutes / 60.0, 0.75, 2.0, theme.text);
            hand(tm.tm_sec as f32 / 60.0, 0.82, 1.0, theme.accent);
            p.circle_filled(c, 2.5, theme.accent);
        }
    }
    let wait = match style {
        ClockStyle::Analog => 1,
        ClockStyle::Digital => (60 - tm.tm_sec).clamp(1, 60) as u64,
    };
    ctx.request_repaint_after(Duration::from_secs(wait));
}
