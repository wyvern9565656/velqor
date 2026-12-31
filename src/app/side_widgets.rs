//! Coluna de widgets das páginas de lista (Biblioteca, Curtidas, Histórico,
//! Offline): relógio, imagem/GIF com molduras e disco.

use super::*;
use crate::i18n::tr;
use crate::model::{ClockStyle, ImageFrame, SideWidget, WidgetKind};
use egui::epaint::{Mesh, TextShape, Vertex};
use std::f32::consts::{PI, TAU};

const MAX_WIDGETS: usize = 3;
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
        let look = self.look();
        let glass_on = look.glass;
        let glass_strength = look.glass_opacity.clamp(0.0, 1.0);
        let glass_color = look.glass_color.map(ui::rgb);
        for widget in widgets.iter().take(MAX_WIDGETS) {
            let h = free * weight(widget) / total;
            let card = Rect::from_min_size(Pos2::new(left - 10.0, y), Vec2::new(width, h));
            y += h + gap;
            let p = ui.painter().clone().with_clip_rect(card);
            let fill = if glass_on {
                let veil = match glass_color {
                    Some(c) => mix(theme.bg, c, 0.45),
                    None => mix(theme.bg, self.shell.tint, 0.22),
                };
                alpha(veil, (45.0 + glass_strength * 175.0) as u8)
            } else {
                alpha(mix(theme.panel, self.shell.tint, 0.22), 190)
            };
            p.rect_filled(card, crate::ui::cr(14), fill);
            let inner = card.shrink(10.0);
            match widget.kind {
                WidgetKind::Clock => draw_clock(ui.ctx(), &p, inner, widget.clock, theme),
                WidgetKind::Image => self.draw_image_widget(ui, &p, inner, widget, theme),
                WidgetKind::Disc => self.draw_disc_widget(ui.ctx(), &p, inner, widget, theme),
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
                // As metades se juntam tocando e se afastam na pausa.
                let joined = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("heart-locket"),
                    self.playback.playing,
                    0.7,
                );
                draw_locket(p, area, first, second, joined, theme);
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
        p.circle_filled(center, radius, Color32::from_rgb(18, 18, 20));
        match image {
            Some((id, aspect)) => {
                let art = radius * 0.86;
                let points: Vec<Pos2> = (0..=64)
                    .map(|i| center + Vec2::angled(i as f32 / 64.0 * TAU) * art)
                    .collect();
                // O UV gira junto, então a imagem roda dentro do círculo.
                let uv_of = move |pos: Pos2| {
                    let d = rotate(pos, center, -angle) - center;
                    Pos2::new(
                        0.5 + d.x / (2.0 * art) * (1.0 / aspect).min(1.0),
                        0.5 + d.y / (2.0 * art) * aspect.min(1.0),
                    )
                };
                fan(p, id, center, &points, uv_of);
            }
            None => {
                p.circle_filled(center, radius * 0.86, mix(theme.panel, theme.accent, 0.3));
            }
        }
        for ring in [0.9, 0.95] {
            p.circle_stroke(
                center,
                radius * ring,
                Stroke::new(1.0, Color32::from_white_alpha(20)),
            );
        }
        p.circle_filled(center, radius * 0.09, Color32::from_rgb(18, 18, 20));
        p.circle_filled(center, radius * 0.035, theme.accent);
        if self.playback.playing {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    /// Janela onde a pessoa escolhe o que vai na coluna.
    pub(super) fn draw_widget_editor(&mut self, ctx: &egui::Context) {
        if !self.side.editor_open {
            return;
        }
        let mut open = true;
        let mut list = self.settings.side_widgets.clone();
        egui::Window::new(tr("Widgets"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    if list.is_empty() {
                        ui.label(tr("Sem widgets: a lista usa a largura toda."));
                    }
                    let mut remove = None;
                    let mut up = None;
                    for (i, w) in list.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.selectable_value(&mut w.kind, WidgetKind::Clock, tr("Relógio"));
                                    ui.selectable_value(&mut w.kind, WidgetKind::Image, tr("Imagem"));
                                    ui.selectable_value(&mut w.kind, WidgetKind::Disc, tr("Disco"));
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
                                            ui.add(
                                                egui::TextEdit::singleline(&mut w.caption)
                                                    .hint_text(tr("Legenda"))
                                                    .char_limit(28),
                                            );
                                        }
                                    }
                                    WidgetKind::Disc => {
                                        path_field(ui, &mut w.image, tr("Vazio = capa da música atual"));
                                    }
                                }
                                ui.horizontal(|ui| {
                                    if i > 0 && ui.button(tr("Subir")).clicked() {
                                        up = Some(i);
                                    }
                                    if ui.button(tr("Remover")).clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                        });
                    }
                    if let Some(i) = up {
                        list.swap(i, i - 1);
                    }
                    if let Some(i) = remove {
                        list.remove(i);
                    }
                    if list.len() < MAX_WIDGETS && ui.button(tr("Adicionar widget")).clicked() {
                        list.push(SideWidget::default());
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

/// Leque de triângulos a partir de `center`, texturizado.
fn fan(
    p: &egui::Painter,
    texture: egui::TextureId,
    center: Pos2,
    points: &[Pos2],
    uv: impl Fn(Pos2) -> Pos2,
) {
    let mut mesh = Mesh::with_texture(texture);
    for &pos in std::iter::once(&center).chain(points) {
        mesh.vertices.push(Vertex { pos, uv: uv(pos), color: Color32::WHITE });
    }
    for i in 1..points.len() as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    p.add(mesh);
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

/// Medalhão de coração. Com uma imagem, ela é dividida no meio; com duas, cada
/// metade mostra a sua.
fn draw_locket(
    p: &egui::Painter,
    area: Rect,
    first: (egui::TextureId, f32),
    second: Option<(egui::TextureId, f32)>,
    joined: f32,
    theme: &Theme,
) {
    let gap = (1.0 - joined) * 14.0;
    // A curva vai de x -16..16 e y -17..12.
    let scale = ((area.width() - 20.0) / 32.0).min((area.height() - 14.0) / 29.0);
    let center = Pos2::new(area.center().x, area.center().y - 2.0 * scale + 4.0);
    let whole = Rect::from_min_max(
        center + Vec2::new(-16.0, -12.0) * scale,
        center + Vec2::new(16.0, 17.0) * scale,
    );
    for (side, shift) in [(-1.0_f32, -gap * 0.5), (1.0, gap * 0.5)] {
        let offset = Vec2::new(shift, 0.0);
        let points: Vec<Pos2> = (0..=48)
            .map(|i| {
                let t = i as f32 / 48.0 * PI;
                let x = 16.0 * t.sin().powi(3);
                let y = 13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos();
                center + Vec2::new(side * x, -y) * scale + offset
            })
            .collect();
        let (image, target) = match second {
            Some(second) => {
                let half = if side < 0.0 {
                    Rect::from_min_max(whole.min, Pos2::new(center.x, whole.bottom()))
                } else {
                    Rect::from_min_max(Pos2::new(center.x, whole.top()), whole.max)
                };
                (if side < 0.0 { first } else { second }, half)
            }
            None => (first, whole),
        };
        fan(p, image.0, center + offset, &points, |pos| {
            cover_uv(pos - offset, target, image.1)
        });
        let mut outline = points.clone();
        outline.push(points[0]);
        p.add(egui::Shape::line(outline, Stroke::new(2.0, theme.accent)));
    }
    // Argola e corrente.
    let top = center + Vec2::new(0.0, -5.0) * scale;
    p.line_segment(
        [Pos2::new(area.center().x, area.top() - 10.0), top],
        Stroke::new(1.0, alpha(theme.accent, 120)),
    );
    p.circle_stroke(top, 3.0, Stroke::new(1.5, theme.accent));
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
