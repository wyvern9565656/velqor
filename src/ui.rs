use crate::model::{AppSettings, PanelStyle};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use eframe::egui::{
    CornerRadius,
    self, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Mesh,
    Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::f32::consts::TAU;

pub const FONT_REG: &str = "outfit";
pub const FONT_SEMI: &str = "outfit-semibold";
pub const FONT_BOLD: &str = "outfit-bold";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

pub fn font(size: f32, weight: Weight) -> FontId {
    let family = match weight {
        Weight::Regular => FONT_REG,
        Weight::Medium => FONT_SEMI,
        Weight::SemiBold => FONT_SEMI,
        Weight::Bold => FONT_BOLD,
    };
    FontId::new(size, FontFamily::Name(family.into()))
}

static CORNER_SCALE: AtomicU32 = AtomicU32::new(100);
/// 0 = cor padrão; senão 0x01RRGGBB.
static TEXT_COLOR: AtomicU32 = AtomicU32::new(0);
static AMOLED: AtomicBool = AtomicBool::new(false);

/// Cantos arredondados seguindo o ajuste "Arredondamento".
pub fn cr(radius: u8) -> CornerRadius {
    let scale = CORNER_SCALE.load(Ordering::Relaxed) as f32 / 100.0;
    CornerRadius::same((radius as f32 * scale).round().min(255.0) as u8)
}

/// Publica os ajustes de estilo usados pelas funções de desenho.
pub fn set_style(s: &AppSettings) {
    CORNER_SCALE.store((s.corner_scale.clamp(0.0, 2.0) * 100.0) as u32, Ordering::Relaxed);
    let text = s.text_color.map_or(0, |[r, g, b]| {
        0x0100_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
    });
    TEXT_COLOR.store(text, Ordering::Relaxed);
    AMOLED.store(!s.glass && s.panel_style == PanelStyle::Amoled, Ordering::Relaxed);
}

/// Uma família de fonte instalada no sistema.
#[derive(Clone)]
pub struct SystemFont {
    pub family: String,
    pub regular: PathBuf,
    pub bold: Option<PathBuf>,
}

/// Fontes TTF/OTF do sistema, via `fc-list`. O resultado é cacheado: rodar
/// `fc-list` a cada abertura de janela custava centenas de milissegundos.
pub fn system_fonts() -> Vec<SystemFont> {
    static CACHE: std::sync::OnceLock<Vec<SystemFont>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let started = std::time::Instant::now();
            let Ok(out) = std::process::Command::new("fc-list")
                .args(["--format", "%{family[0]}\t%{style[0]}\t%{file}\n"])
                .output()
            else {
                crate::log_warn!("fc-list indisponível; usando só a fonte embutida");
                return Vec::new();
            };
            let fonts = parse_fc_list(&String::from_utf8_lossy(&out.stdout));
            let ms = started.elapsed().as_millis();
            if ms >= 100 {
                crate::log_info!("fc-list: {} fontes em {} ms", fonts.len(), ms);
            }
            fonts
        })
        .clone()
}

fn parse_fc_list(text: &str) -> Vec<SystemFont> {
    let mut map: BTreeMap<String, (Option<PathBuf>, Option<PathBuf>)> = BTreeMap::new();
    for line in text.lines() {
        let mut cols = line.split('\t');
        let (Some(family), Some(style), Some(file)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        let lower = file.to_ascii_lowercase();
        if !(lower.ends_with(".ttf") || lower.ends_with(".otf")) {
            continue;
        }
        let slot = map.entry(family.to_string()).or_default();
        match style {
            "Regular" | "Book" | "Roman" | "Medium" if slot.0.is_none() || style == "Regular" => {
                slot.0 = Some(file.into())
            }
            "Bold" => slot.1 = Some(file.into()),
            _ => {}
        }
    }
    map.into_iter()
        .filter_map(|(family, (regular, bold))| {
            Some(SystemFont { family, regular: regular?, bold })
        })
        .collect()
}

/// Instala as fontes da interface. `family` vazio usa a Outfit embutida.
pub fn install_fonts(ctx: &egui::Context, family: &str) {
    let mut fonts = FontDefinitions::default();
    let custom = (!family.is_empty())
        .then(|| system_fonts().into_iter().find(|f| f.family == family))
        .flatten();
    let faces: [(&str, &[u8]); 3] = [
        (
            FONT_REG,
            include_bytes!("../assets/fonts/Outfit-Regular.ttf"),
        ),
        (
            FONT_SEMI,
            include_bytes!("../assets/fonts/Outfit-SemiBold.ttf"),
        ),
        (FONT_BOLD, include_bytes!("../assets/fonts/Outfit-Bold.ttf")),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.to_owned(), FontData::from_static(bytes).into());
    }
    // A fonte escolhida entra na frente; a Outfit fica de reserva.
    let mut chosen: [Option<String>; 3] = Default::default();
    if let Some(custom) = custom {
        if let Ok(bytes) = std::fs::read(&custom.regular) {
            fonts
                .font_data
                .insert("custom".into(), FontData::from_owned(bytes).into());
            chosen = [Some("custom".into()), Some("custom".into()), Some("custom".into())];
            if let Some(Ok(bold)) = custom.bold.map(std::fs::read) {
                fonts
                    .font_data
                    .insert("custom-bold".into(), FontData::from_owned(bold).into());
                chosen[1] = Some("custom-bold".into());
                chosen[2] = Some("custom-bold".into());
            }
        }
    }

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut proportional: Vec<String> = chosen[0].iter().cloned().collect();
    proportional.push(FONT_REG.to_owned());
    proportional.extend(fallback.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);

    for (family, face) in [FONT_REG, FONT_SEMI, FONT_BOLD].into_iter().zip(chosen) {
        let mut list: Vec<String> = face.into_iter().collect();
        list.push(family.to_owned());
        list.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }

    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_hi: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_mid: Color32,
    pub on_accent: Color32,
    pub overlay: Color32,
}

impl Theme {
    pub fn new(accent: [u8; 3], bg: [u8; 3]) -> Self {
        let accent = rgb(accent);
        let bg = if AMOLED.load(Ordering::Relaxed) { [0, 0, 0] } else { bg };
        let custom = TEXT_COLOR.load(Ordering::Relaxed);
        let (text, text_dim, text_faint) = if custom == 0 {
            (
                Color32::from_rgb(242, 242, 246),
                Color32::from_rgb(198, 206, 218),
                Color32::from_rgb(170, 178, 192),
            )
        } else {
            let t = Color32::from_rgb((custom >> 16) as u8, (custom >> 8) as u8, custom as u8);
            (t, mix(t, bg, 0.16), mix(t, bg, 0.30))
        };
        Self {
            bg: rgb(bg),
            panel: mix(bg, [255, 255, 255], 0.035),
            panel_hi: mix(bg, [255, 255, 255], 0.075),
            border: mix(bg, [255, 255, 255], 0.10),
            border_soft: mix(bg, [255, 255, 255], 0.055),
            text,
            text_dim,
            text_faint,
            accent,
            accent_soft: alpha(accent, 26),
            accent_mid: alpha(accent, 90),
            on_accent: Color32::from_rgb(8, 12, 8),
            overlay: Color32::from_black_alpha(190),
        }
    }
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub trait IntoColor {
    fn into_color(self) -> Color32;
}

impl IntoColor for Color32 {
    fn into_color(self) -> Color32 {
        self
    }
}

impl IntoColor for [u8; 3] {
    fn into_color(self) -> Color32 {
        rgb(self)
    }
}

pub fn mix(a: impl IntoColor, b: impl IntoColor, t: f32) -> Color32 {
    let (a, b) = (a.into_color(), b.into_color());
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub fn lighten(c: Color32, t: f32) -> Color32 {
    mix(c, Color32::WHITE, t)
}

/// Interpola duas cores preservando o alfa (o `mix` devolve opaco).
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Matiz, saturação e brilho (0–1) de uma cor sRGB.
pub fn rgb_to_hsv(c: Color32) -> (f32, f32, f32) {
    let (r, g, b) = (
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, if max <= f32::EPSILON { 0.0 } else { d / max }, max)
}

/// Mantém o matiz e prende saturação e brilho numa faixa. Usado nas tintas
/// vindas de capas: evita tons lamacentos (quase cinza) e berrantes.
pub fn tuned(c: Color32, sat: (f32, f32), val: (f32, f32)) -> Color32 {
    let (h, s, v) = rgb_to_hsv(c);
    rgb(hsv_to_rgb(h, s.clamp(sat.0, sat.1), v.clamp(val.0, val.1)))
}

pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
    ])
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = (h.rem_euclid(1.0)) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    ]
}

pub fn text(
    p: &Painter,
    pos: Pos2,
    value: impl ToString,
    size: f32,
    weight: Weight,
    color: Color32,
) -> Rect {
    p.text(pos, Align2::LEFT_TOP, value, font(size, weight), color)
}

pub fn text_right(
    p: &Painter,
    pos: Pos2,
    value: impl ToString,
    size: f32,
    weight: Weight,
    color: Color32,
) -> Rect {
    p.text(pos, Align2::RIGHT_TOP, value, font(size, weight), color)
}

pub fn text_center(
    p: &Painter,
    pos: Pos2,
    value: impl ToString,
    size: f32,
    weight: Weight,
    color: Color32,
) -> Rect {
    p.text(pos, Align2::CENTER_CENTER, value, font(size, weight), color)
}

pub fn fit(p: &Painter, value: &str, max_w: f32, size: f32, weight: Weight) -> String {
    let f = font(size, weight);
    if p.layout_no_wrap(value.to_owned(), f.clone(), Color32::WHITE)
        .size()
        .x
        <= max_w
    {
        return value.to_owned();
    }
    let chars: Vec<char> = value.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut probe: String = chars[..mid].iter().collect();
        probe.push('…');
        let w = p.layout_no_wrap(probe, f.clone(), Color32::WHITE).size().x;
        if w <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

/// Gradiente vertical dentro de um retângulo arredondado. O `gradient` normal
/// pinta os cantos vivos e a tinta escapa do raio.
pub fn gradient_round(p: &Painter, rect: Rect, radius: u8, from: Color32, to: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let r = (radius as f32)
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let half = std::f32::consts::FRAC_PI_2;
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -half),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), half),
        (Pos2::new(rect.left() + r, rect.top() + r), half * 2.0),
    ];
    let color_at = |y: f32| {
        let t = ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        blend(from, to, t)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), blend(from, to, 0.5));
    let mut count = 0u32;
    for (center, start) in corners {
        for i in 0..=6 {
            let a = start + half * i as f32 / 6.0;
            let pt = center + Vec2::angled(a) * r;
            mesh.colored_vertex(pt, color_at(pt.y));
            count += 1;
        }
    }
    for i in 0..count {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count);
    }
    p.add(Shape::mesh(mesh));
}

pub fn gradient(p: &Painter, rect: Rect, from: Color32, to: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), from);
    mesh.colored_vertex(rect.right_top(), to);
    mesh.colored_vertex(rect.right_bottom(), to);
    mesh.colored_vertex(rect.left_bottom(), from);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Search,
    Gear,
    Play,
    Pause,
    Prev,
    Next,
    Shuffle,
    Repeat,
    Volume,
    Folder,
    Trash,
    Rescan,
    Close,
    Reset,
    Music,
    Keyboard,
    Youtube,
    Home,
    Heart,
    History,
    Library,
    Playlist,
    Equalizer,
    Pie,
    Offline,
    HeartFilled,
    More,
    Globe,
}

/// Contorno fechado do coração, centrado em `c`; `w` é a largura do desenho.
/// Dois círculos (os lóbulos) unidos por tangentes até a ponta de baixo.
fn heart_outline(c: Pos2, w: f32) -> Vec<Pos2> {
    const ARC: usize = 20;
    let (a, b, r, h) = (0.25f32, 0.05f32, 0.30f32, 0.62f32);
    let k = w / (2.0 * (a + r));
    let cy = (h - (b + r)) * 0.5;
    // Tangente externa da ponta (0, h) ao círculo da direita (centro (a, -b)).
    let (dx, dy) = (a, -b - h);
    let d = (dx * dx + dy * dy).sqrt();
    let ang = dy.atan2(dx) + (r / d).asin();
    let len = (d * d - r * r).sqrt();
    let tp = (len * ang.cos(), h + len * ang.sin());
    let start = (-(r * r - a * a).sqrt()).atan2(-a);
    let end = (tp.1 + b).atan2(tp.0 - a);
    let right: Vec<(f32, f32)> = (0..=ARC)
        .map(|i| {
            let t = start + (end - start) * i as f32 / ARC as f32;
            (a + r * t.cos(), -b + r * t.sin())
        })
        .collect();
    let mut pts: Vec<(f32, f32)> = right.clone();
    pts.push((0.0, h));
    pts.extend(right.iter().skip(1).rev().map(|&(x, y)| (-x, y)));
    pts.into_iter()
        .map(|(x, y)| c + Vec2::new(x, y - cy) * k)
        .collect()
}

pub fn icon(p: &Painter, c: Pos2, size: f32, kind: Icon, color: Color32, width: f32) {
    let s = size;
    let st = Stroke::new(width.max(1.3), color);
    let line = |pts: Vec<Pos2>| {
        p.add(Shape::line(pts, st));
    };
    match kind {
        Icon::Search => {
            p.circle_stroke(c + Vec2::new(-s * 0.08, -s * 0.08), s * 0.26, st);
            line(vec![
                c + Vec2::new(s * 0.10, s * 0.10),
                c + Vec2::new(s * 0.36, s * 0.36),
            ]);
        }
        Icon::Gear => {
            p.circle_stroke(c, s * 0.19, st);
            p.circle_filled(c, s * 0.045, color);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                line(vec![
                    c + Vec2::angled(a) * s * 0.27,
                    c + Vec2::angled(a) * s * 0.40,
                ]);
            }
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(-s * 0.20, -s * 0.30),
                    c + Vec2::new(s * 0.31, 0.0),
                    c + Vec2::new(-s * 0.20, s * 0.30),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let w = s * 0.11;
            let h = s * 0.30;
            p.rect_filled(
                Rect::from_center_size(c + Vec2::new(-s * 0.12, 0.0), Vec2::new(w, h * 2.0)),
                crate::ui::cr(2),
                color,
            );
            p.rect_filled(
                Rect::from_center_size(c + Vec2::new(s * 0.12, 0.0), Vec2::new(w, h * 2.0)),
                crate::ui::cr(2),
                color,
            );
        }
        Icon::Prev => {
            p.rect_filled(
                Rect::from_center_size(
                    c + Vec2::new(-s * 0.27, 0.0),
                    Vec2::new(s * 0.07, s * 0.54),
                ),
                crate::ui::cr(2),
                color,
            );
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(s * 0.27, -s * 0.28),
                    c + Vec2::new(s * 0.27, s * 0.28),
                    c + Vec2::new(-s * 0.13, 0.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Next => {
            p.rect_filled(
                Rect::from_center_size(c + Vec2::new(s * 0.27, 0.0), Vec2::new(s * 0.07, s * 0.54)),
                crate::ui::cr(2),
                color,
            );
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(-s * 0.27, -s * 0.28),
                    c + Vec2::new(-s * 0.27, s * 0.28),
                    c + Vec2::new(s * 0.13, 0.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Shuffle => {
            let a = s * 0.32;
            line(vec![
                c + Vec2::new(-a, a * 0.62),
                c + Vec2::new(-a * 0.3, a * 0.62),
                c + Vec2::new(a * 0.45, -a * 0.62),
                c + Vec2::new(a, -a * 0.62),
            ]);
            line(vec![
                c + Vec2::new(a * 0.55, -a * 0.88),
                c + Vec2::new(a, -a * 0.62),
                c + Vec2::new(a * 0.55, -a * 0.30),
            ]);
            line(vec![
                c + Vec2::new(-a, -a * 0.62),
                c + Vec2::new(-a * 0.3, -a * 0.62),
                c + Vec2::new(a * 0.45, a * 0.62),
                c + Vec2::new(a, a * 0.62),
            ]);
            line(vec![
                c + Vec2::new(a * 0.55, a * 0.30),
                c + Vec2::new(a, a * 0.62),
                c + Vec2::new(a * 0.55, a * 0.88),
            ]);
        }
        Icon::Repeat => {
            let arc = |from: f32, to: f32, radius: f32| {
                let mut pts = Vec::new();
                for i in 0..=18 {
                    let a = from + (to - from) * i as f32 / 18.0;
                    pts.push(c + Vec2::new(radius * a.cos(), radius * a.sin()));
                }
                p.add(Shape::line(pts, st));
            };
            arc(-2.9, 0.25, s * 0.31);
            arc(0.25, 2.9, s * 0.31);
            line(vec![
                c + Vec2::new(s * 0.20, -s * 0.40),
                c + Vec2::new(s * 0.31, -s * 0.23),
                c + Vec2::new(s * 0.11, -s * 0.20),
            ]);
        }
        Icon::Home => {
            line(vec![
                c + Vec2::new(-s * 0.34, -s * 0.02),
                c + Vec2::new(0.0, -s * 0.30),
                c + Vec2::new(s * 0.34, -s * 0.02),
            ]);
            line(vec![
                c + Vec2::new(-s * 0.24, -s * 0.11),
                c + Vec2::new(-s * 0.24, s * 0.28),
                c + Vec2::new(s * 0.24, s * 0.28),
                c + Vec2::new(s * 0.24, -s * 0.11),
            ]);
        }
        Icon::Heart => {
            // Contorno limpo; o traço engrossa um pouco para não sumir em 14-17 px.
            p.add(Shape::closed_line(
                heart_outline(c, s * 0.78),
                Stroke::new(width.max(1.6), color),
            ));
        }
        Icon::HeartFilled => {
            // Preenchido por leque de triângulos a partir do centro (o coração é
            // "estrelado" nesse ponto) + um fio da mesma cor para suavizar a borda.
            let pts = heart_outline(c, s * 0.78);
            let n = pts.len() as u32;
            let mut mesh = Mesh::default();
            mesh.colored_vertex(c, color);
            for pt in &pts {
                mesh.colored_vertex(*pt, color);
            }
            for i in 0..n {
                mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
            }
            p.add(Shape::mesh(mesh));
            p.add(Shape::closed_line(pts, Stroke::new(1.2, color)));
        }
        Icon::Globe => {
            let r = s * 0.38;
            p.circle_stroke(c, r, st);
            line(vec![c - Vec2::new(r, 0.0), c + Vec2::new(r, 0.0)]);
            let meridian: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = i as f32 / 24.0 * TAU;
                    c + Vec2::new(a.cos() * r * 0.45, a.sin() * r)
                })
                .collect();
            p.add(Shape::closed_line(meridian, st));
        }
        Icon::More => {
            // Três bolinhas na horizontal.
            for dx in [-0.28f32, 0.0, 0.28] {
                p.circle_filled(c + Vec2::new(s * dx, 0.0), (s * 0.08).max(1.5), color);
            }
        }
        Icon::History => {
            p.circle_stroke(c, s * 0.29, st);
            line(vec![c, c + Vec2::new(0.0, -s * 0.16)]);
            line(vec![c, c + Vec2::new(s * 0.13, s * 0.07)]);
        }
        Icon::Equalizer => {
            for (i, h) in [0.30f32, -0.10, 0.18, -0.26].iter().enumerate() {
                let x = c.x + (i as f32 - 1.5) * s * 0.22;
                line(vec![
                    Pos2::new(x, c.y - s * 0.36),
                    Pos2::new(x, c.y + s * 0.36),
                ]);
                p.circle_filled(Pos2::new(x, c.y + s * 0.36 * h), s * 0.09, color);
            }
        }
        Icon::Playlist => {
            for i in 0..3 {
                // `y` é um deslocamento a partir do centro; antes somava `c.y`
                // duas vezes e as linhas apareciam longe do ícone (o "≡" solto
                // perto de FONTES na lateral).
                let y = (i as f32 - 1.0) * s * 0.24;
                line(vec![
                    c + Vec2::new(-s * 0.34, y),
                    c + Vec2::new(s * 0.10, y),
                ]);
            }
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(s * 0.14, -s * 0.14),
                    c + Vec2::new(s * 0.40, 0.0),
                    c + Vec2::new(s * 0.14, s * 0.14),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pie => {
            let r = s * 0.36;
            p.circle_stroke(c, r, st);
            line(vec![c, c + Vec2::new(0.0, -r)]);
            line(vec![c, c + Vec2::angled(0.55) * r]);
            p.add(Shape::convex_polygon(
                vec![
                    c,
                    c + Vec2::new(0.0, -r),
                    c + Vec2::angled(-1.0) * r,
                    c + Vec2::angled(-0.55) * r,
                ],
                color.gamma_multiply(0.55),
                Stroke::NONE,
            ));
        }
        Icon::Offline => {
            // Seta para baixo sobre uma base: "guardado no aparelho".
            line(vec![
                c + Vec2::new(0.0, -s * 0.34),
                c + Vec2::new(0.0, s * 0.14),
            ]);
            line(vec![
                c + Vec2::new(-s * 0.18, -s * 0.04),
                c + Vec2::new(0.0, s * 0.16),
                c + Vec2::new(s * 0.18, -s * 0.04),
            ]);
            line(vec![
                c + Vec2::new(-s * 0.32, s * 0.34),
                c + Vec2::new(s * 0.32, s * 0.34),
            ]);
        }
        Icon::Library => {
            let h = s * 0.54;
            let base = c.y + h * 0.5;
            for i in 0..3 {
                let x = c.x - s * 0.27 + i as f32 * s * 0.19;
                p.rect_stroke(
                    Rect::from_min_size(Pos2::new(x, base - h), Vec2::new(s * 0.14, h)),
                    crate::ui::cr(1),
                    st,
                    StrokeKind::Inside,
                );
            }
        }
        Icon::Volume => {
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(-s * 0.34, -s * 0.10),
                    c + Vec2::new(-s * 0.15, -s * 0.10),
                    c + Vec2::new(s * 0.02, -s * 0.30),
                    c + Vec2::new(s * 0.02, s * 0.30),
                    c + Vec2::new(-s * 0.15, s * 0.10),
                    c + Vec2::new(-s * 0.34, s * 0.10),
                ],
                Color32::TRANSPARENT,
                st,
            ));
            for r in [s * 0.18, s * 0.30] {
                let mut pts = Vec::new();
                for i in 0..=10 {
                    let a = -0.9 + 1.8 * i as f32 / 10.0;
                    pts.push(c + Vec2::new(r * a.cos() + s * 0.02, r * a.sin()));
                }
                p.add(Shape::line(pts, st));
            }
        }
        Icon::Folder => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.76, s * 0.58));
            p.rect_stroke(r, crate::ui::cr(3), st, StrokeKind::Inside);
            line(vec![
                r.left_top() + Vec2::new(0.0, s * 0.10),
                r.left_top() + Vec2::new(s * 0.12, -s * 0.10),
                c + Vec2::new(s * 0.06, -s * 0.36),
            ]);
        }
        Icon::Trash => {
            line(vec![
                c + Vec2::new(-s * 0.30, -s * 0.24),
                c + Vec2::new(s * 0.30, -s * 0.24),
            ]);
            line(vec![
                c + Vec2::new(-s * 0.10, -s * 0.24),
                c + Vec2::new(-s * 0.08, -s * 0.36),
                c + Vec2::new(s * 0.08, -s * 0.36),
                c + Vec2::new(s * 0.10, -s * 0.24),
            ]);
            line(vec![
                c + Vec2::new(-s * 0.23, -s * 0.24),
                c + Vec2::new(-s * 0.19, s * 0.34),
                c + Vec2::new(s * 0.19, s * 0.34),
                c + Vec2::new(s * 0.23, -s * 0.24),
            ]);
            line(vec![
                c + Vec2::new(-s * 0.06, -s * 0.12),
                c + Vec2::new(-s * 0.05, s * 0.22),
            ]);
            line(vec![
                c + Vec2::new(s * 0.06, -s * 0.12),
                c + Vec2::new(s * 0.05, s * 0.22),
            ]);
        }
        Icon::Rescan => {
            let mut pts = Vec::new();
            for i in 0..=22 {
                let a = -2.6 + 4.6 * i as f32 / 22.0;
                pts.push(c + Vec2::new(s * 0.30 * a.cos(), s * 0.30 * a.sin()));
            }
            p.add(Shape::line(pts, st));
            line(vec![
                c + Vec2::new(s * 0.12, -s * 0.42),
                c + Vec2::new(s * 0.34, -s * 0.26),
                c + Vec2::new(s * 0.10, -s * 0.16),
            ]);
        }
        Icon::Close => {
            line(vec![
                c + Vec2::new(-s * 0.26, -s * 0.26),
                c + Vec2::new(s * 0.26, s * 0.26),
            ]);
            line(vec![
                c + Vec2::new(s * 0.26, -s * 0.26),
                c + Vec2::new(-s * 0.26, s * 0.26),
            ]);
        }
        Icon::Reset => {
            let mut pts = Vec::new();
            for i in 0..=20 {
                let a = 0.6 + 4.8 * i as f32 / 20.0;
                pts.push(c + Vec2::new(s * 0.28 * a.cos(), s * 0.28 * a.sin()));
            }
            p.add(Shape::line(pts, st));
            line(vec![
                c + Vec2::new(-s * 0.32, -s * 0.22),
                c + Vec2::new(s * 0.02, -s * 0.34),
                c + Vec2::new(-s * 0.02, s * 0.02),
            ]);
        }
        Icon::Music => {
            p.circle_stroke(c, s * 0.32, st);
            p.circle_stroke(c, s * 0.21, Stroke::new(1.0, alpha(color, 120)));
            p.circle_filled(c, s * 0.10, color);
            p.circle_filled(c, s * 0.035, alpha(color, 200));
        }
        Icon::Youtube => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.82, s * 0.58));
            p.rect_stroke(r, crate::ui::cr(4), st, StrokeKind::Inside);
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(-s * 0.10, -s * 0.14),
                    c + Vec2::new(s * 0.16, 0.0),
                    c + Vec2::new(-s * 0.10, s * 0.14),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Keyboard => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.52));
            p.rect_stroke(r, crate::ui::cr(3), st, StrokeKind::Inside);
            for i in 0..3 {
                p.circle_filled(
                    Pos2::new(
                        r.left() + s * 0.16 + i as f32 * s * 0.15,
                        r.top() + s * 0.16,
                    ),
                    1.0,
                    color,
                );
                p.circle_filled(
                    Pos2::new(
                        r.left() + s * 0.16 + i as f32 * s * 0.15,
                        r.top() + s * 0.29,
                    ),
                    1.0,
                    color,
                );
            }
            line(vec![
                Pos2::new(r.left() + s * 0.20, r.bottom() - s * 0.13),
                Pos2::new(r.right() - s * 0.20, r.bottom() - s * 0.13),
            ]);
        }
    }
}

/// Círculo girando que indica carregamento (faixa do YouTube ainda baixando).
pub fn spinner(p: &Painter, center: Pos2, radius: f32, color: Color32, time: f64, width: f32) {
    p.circle_stroke(
        center,
        radius,
        Stroke::new(width, color.gamma_multiply(0.22)),
    );
    let start = (time * 4.4) as f32 % TAU;
    // O arco "respira" para o giro parecer vivo mesmo com o app parado.
    let sweep = TAU * (0.28 + 0.22 * ((time * 2.1).sin() as f32 * 0.5 + 0.5));
    let steps = 24;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start + sweep * i as f32 / steps as f32;
            center + Vec2::new(radius * a.cos(), radius * a.sin())
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(width, color)));
}

pub fn equalizer(p: &Painter, rect: Rect, color: Color32, time: f64) {
    let bw = rect.width() / 5.0;
    for i in 0..3 {
        let phase = (time * 3.2 + i as f64 * 0.9).sin().abs() as f32;
        let h = rect.height() * (0.30 + 0.70 * phase);
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + i as f32 * bw * 1.7, rect.bottom() - h),
            Pos2::new(rect.left() + i as f32 * bw * 1.7 + bw, rect.bottom()),
        );
        p.rect_filled(bar, crate::ui::cr(1), color);
    }
}

pub fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    kind: Icon,
    icon_size: f32,
    color: Color32,
    selected: bool,
    theme: &Theme,
) -> Response {
    let id = ui.scope_id().with((
        "icon-button",
        rect.left().to_bits(),
        rect.top().to_bits(),
        kind as u8,
    ));
    let resp = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            crate::ui::cr(8),
            Color32::from_white_alpha(10),
        );
    }
    let c = if selected { theme.accent } else { color };
    icon(
        ui.painter(),
        rect.center(),
        icon_size,
        kind,
        c,
        if selected { 2.0 } else { 1.7 },
    );
    resp
}

pub enum ButtonKind {
    Primary,
    Outline,
}

pub fn button(ui: &mut Ui, rect: Rect, label: &str, kind: ButtonKind, theme: &Theme) -> Response {
    let id = ui
        .scope_id()
        .with(("button", label, rect.left().to_bits(), rect.top().to_bits()));
    let resp = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    match kind {
        ButtonKind::Primary => {
            let fill = if resp.hovered() {
                lighten(theme.accent, 0.10)
            } else {
                theme.accent
            };
            p.rect_filled(rect, crate::ui::cr(8), fill);
            text_center(
                p,
                rect.center(),
                label,
                12.0,
                Weight::SemiBold,
                theme.on_accent,
            );
        }
        ButtonKind::Outline => {
            p.rect(
                rect,
                crate::ui::cr(8),
                if resp.hovered() {
                    theme.panel_hi
                } else {
                    Color32::TRANSPARENT
                },
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            text_center(p, rect.center(), label, 12.0, Weight::Medium, theme.text);
        }
    }
    resp
}

pub fn pill(p: &Painter, pos: Pos2, value: &str, theme: &Theme) -> f32 {
    let font = font(9.5, Weight::Medium);
    let galley = p.layout_no_wrap(value.to_owned(), font, theme.text_dim);
    let w = galley.size().x + 16.0;
    let r = Rect::from_min_size(pos, Vec2::new(w, 21.0));
    p.rect(
        r,
        crate::ui::cr(5),
        Color32::TRANSPARENT,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
    p.galley(
        Pos2::new(
            r.center().x - galley.size().x * 0.5,
            r.center().y - galley.size().y * 0.5,
        ),
        galley,
        theme.text_dim,
    );
    w
}

pub fn scroll_style(ctx: &egui::Context, theme: &Theme) {
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals.panel_fill = theme.bg;
    style.visuals.window_fill = theme.panel;
    style.visuals.extreme_bg_color = theme.panel_hi;
    style.visuals.override_text_color = Some(theme.text);
    style.visuals.selection.bg_fill = theme.accent_mid;
    style.visuals.selection.stroke = Stroke::new(1.0, theme.text);
    style.visuals.widgets.noninteractive.bg_fill = theme.panel;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.text_dim);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme.text_dim);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme.text);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, theme.text);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.interact_size.y = 28.0;
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui::ThemePreference::Dark);
}

/// Manter a UI igual o restante.
pub fn slider(ui: &mut Ui, label: &str, value: &mut f32, min: f32, max: f32, step: f32, suffix: f32, theme: &Theme) -> bool {
    let size = eframe::egui::Vec2::new(ui.available_width(), 38.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let mut changed = false;
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let mut v = min + ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0) * (max - min);
            if step > 0.0 {
                v = (v / step).round() * step;
            }
            changed = v != *value;
            *value = v;
        }
    }
    let p = ui.painter();
    let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    text(p, Pos2::new(r.left(), r.top() + 2.0), label, 10.5, Weight::Medium, theme.text_dim);
    text_right(p, Pos2::new(r.right(), r.top() + 2.0), format!("{:.0}%", *value * suffix), 10.5, Weight::Medium, theme.accent);
    let bar = Rect::from_min_size(Pos2::new(r.left(), r.top() + 26.0), eframe::egui::Vec2::new(r.width(), 4.0));
    p.rect_filled(bar, cr(2), theme.panel_hi);
    let mut fill = bar;
    fill.set_width(bar.width() * t);
    p.rect_filled(fill, cr(2), theme.accent);
    p.circle_filled(Pos2::new(fill.right(), bar.center().y), 6.0, theme.text);
    resp.on_hover_cursor(CursorIcon::PointingHand);
    changed
}
