//! Estatísticas de escuta: registro das reproduções e a página com ranking,
//! tempo por dia e horários em que você mais ouve.

use crate::i18n::tr;
use crate::app::{CoverArt, VelqorApp, CONTENT_X, RIGHT_PAD};
use crate::model::{Track, TrackSource};
use crate::storage::config_dir;
use crate::ui::{self, alpha, text, text_center, text_right, Theme, Weight};
use crate::ytmusic::YtCommand;
use eframe::egui::{
    self, epaint, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const MAX_EVENTS: usize = 20_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayEvent {
    pub ts: u64,
    pub secs: f32,
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
}

impl PlayEvent {
    fn is_local(&self) -> bool {
        self.id.starts_with("file-")
    }

    /// Faixa mínima só para buscar a capa (id, caminho ou URL).
    fn track(&self) -> Track {
        let local = self.is_local();
        Track {
            id: self.id.clone(),
            path: if local {
                std::path::PathBuf::from(self.id.trim_start_matches("file-"))
            } else {
                std::path::PathBuf::new()
            },
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration: 0.0,
            format: String::new(),
            sample_rate: 0,
            bits: 0,
            year: None,
            source: if local { TrackSource::Local } else { TrackSource::YouTube },
            video_id: self.id.strip_prefix("yt-").map(|s| s.to_string()),
            cover_url: self.cover_url.clone(),
            artist_id: self.artist_id.clone(),
            album_id: None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct StatsStore {
    #[serde(default)]
    pub events: Vec<PlayEvent>,
    /// URL da foto de cada artista (id do canal -> imagem), guardada para uso offline.
    #[serde(default)]
    pub artist_images: HashMap<String, String>,
}

fn stats_path() -> std::path::PathBuf {
    config_dir().join("stats.json")
}

impl StatsStore {
    pub fn load() -> Self {
        crate::storage::read_json(&stats_path()).unwrap_or_default()
    }

    pub fn save(&self) {
        crate::storage::write_json_async(&stats_path(), self);
    }
}

/// Resultado do último `aggregate` da página Estatísticas, reaproveitado
/// entre quadros enquanto eventos, filtro e minuto não mudarem. Agregar os
/// eventos (milhares) a cada quadro era trabalho repetido à toa.
pub(crate) struct AggCache {
    kind: u8,
    period: u8,
    len: usize,
    first_ts: u64,
    last_ts: u64,
    minute: u64,
    items: Vec<Item>,
    sum: Summary,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Artists,
    Tracks,
    Albums,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Period {
    All,
    Days30,
    Days7,
}

#[derive(Clone)]
struct Item {
    label: String,
    sub: String,
    plays: u32,
    secs: f64,
    artist_id: Option<String>,
    sample: Track,
}

#[derive(Default, Clone)]
struct Summary {
    secs: f64,
    plays: u32,
    artists: usize,
    tracks: usize,
}

/// Só o primeiro artista de um crédito com vários ("A, B", "A feat. B").
/// "&" e "x" ficam de fora de propósito: fazem parte de muitos nomes de duplas
/// e bandas ("Jorge & Mateus").
pub fn primary_artist(credit: &str) -> &str {
    let mut end = credit.len();
    let lower = credit.to_ascii_lowercase();
    for sep in [",", ";", " / ", " feat. ", " feat ", " ft. ", " ft ", " featuring ", " (feat", " (ft"] {
        if let Some(i) = lower.find(sep) {
            end = end.min(i);
        }
    }
    let first = credit[..end].trim();
    if first.is_empty() {
        credit.trim()
    } else {
        first
    }
}

fn aggregate(events: &[PlayEvent], period: Period, kind: Kind) -> (Vec<Item>, Summary) {
    let now = now_secs();
    let since = match period {
        Period::All => 0,
        Period::Days30 => now.saturating_sub(30 * 86_400),
        Period::Days7 => now.saturating_sub(7 * 86_400),
    };
    let mut map: HashMap<String, Item> = HashMap::new();
    let mut artists = std::collections::HashSet::new();
    let mut tracks = std::collections::HashSet::new();
    let mut sum = Summary::default();
    for e in events.iter().filter(|e| e.ts >= since) {
        sum.secs += e.secs as f64;
        sum.plays += 1;
        let artist = primary_artist(&e.artist);
        artists.insert(artist.to_lowercase());
        tracks.insert(e.id.clone());
        let (key, label, sub) = match kind {
            Kind::Artists => (artist.to_lowercase(), artist.to_string(), String::new()),
            Kind::Tracks => (e.id.clone(), e.title.clone(), e.artist.clone()),
            Kind::Albums => (
                format!("{}|{}", e.album.to_lowercase(), artist.to_lowercase()),
                if e.album.is_empty() { tr("Sem álbum").to_string() } else { e.album.clone() },
                artist.to_string(),
            ),
        };
        let item = map.entry(key).or_insert_with(|| Item {
            label,
            sub,
            plays: 0,
            secs: 0.0,
            artist_id: e.artist_id.clone(),
            sample: e.track(),
        });
        item.plays += 1;
        item.secs += e.secs as f64;
        if item.artist_id.is_none() {
            item.artist_id = e.artist_id.clone();
        }
    }
    sum.artists = artists.len();
    sum.tracks = tracks.len();
    let mut items: Vec<Item> = map.into_values().collect();
    items.sort_by(|a, b| {
        b.plays
            .cmp(&a.plays)
            .then_with(|| b.secs.total_cmp(&a.secs))
            .then_with(|| a.label.cmp(&b.label))
    });
    (items, sum)
}

fn fmt_hours(secs: f64) -> String {
    let mins = (secs / 60.0).round() as u64;
    if mins >= 60 {
        format!("{} h {:02} min", mins / 60, mins % 60)
    } else {
        format!("{mins} min")
    }
}

const FALLBACK: [[u8; 3]; 6] = [
    [133, 255, 133],
    [124, 200, 248],
    [245, 201, 123],
    [240, 166, 200],
    [139, 232, 200],
    [190, 160, 250],
];

/// Deslocamento do fuso local em segundos (para agrupar por dia/hora locais).
fn local_offset() -> i64 {
    // SAFETY: `localtime_r` só escreve em `tm`, que é nosso.
    unsafe {
        let t: libc::time_t = now_secs() as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            0
        } else {
            tm.tm_gmtoff as i64
        }
    }
}

/// Dias desde 1970-01-01 -> (ano, mês, dia).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// Segundos ouvidos por dia (últimos `n` dias, o último é hoje) e por hora do dia.
fn series(events: &[PlayEvent], period: Period, n: usize) -> (Vec<f64>, [f64; 24]) {
    let off = local_offset();
    let now = now_secs();
    let since = match period {
        Period::All => 0,
        Period::Days30 => now.saturating_sub(30 * 86_400),
        Period::Days7 => now.saturating_sub(7 * 86_400),
    };
    let today = (now as i64 + off).div_euclid(86_400);
    let mut days = vec![0.0; n];
    let mut hours = [0.0; 24];
    for e in events {
        let local = e.ts as i64 + off;
        let ago = today - local.div_euclid(86_400);
        if ago >= 0 && (ago as usize) < n {
            days[n - 1 - ago as usize] += e.secs as f64;
        }
        if e.ts >= since {
            hours[(local.rem_euclid(86_400) / 3600) as usize] += e.secs as f64;
        }
    }
    (days, hours)
}

/// Foto redonda (recorte "cover" centralizado) feita com uma malha em leque.
fn paint_circle_image(p: &egui::Painter, center: Pos2, r: f32, art: &CoverArt) {
    let size = art.texture.size_vec2();
    let (su, sv) = if size.x > size.y {
        (size.y / size.x, 1.0)
    } else {
        (1.0, size.x / size.y.max(1.0))
    };
    let steps = 40usize;
    let mut mesh = epaint::Mesh::with_texture(art.texture.id());
    mesh.vertices.push(epaint::Vertex {
        pos: center,
        uv: Pos2::new(0.5, 0.5),
        color: Color32::WHITE,
    });
    for i in 0..=steps {
        let a = std::f32::consts::TAU * i as f32 / steps as f32;
        let (s, c) = a.sin_cos();
        mesh.vertices.push(epaint::Vertex {
            pos: center + Vec2::new(c, s) * r,
            uv: Pos2::new(0.5 + 0.5 * c * su, 0.5 + 0.5 * s * sv),
            color: Color32::WHITE,
        });
    }
    for i in 0..steps as u32 {
        mesh.indices.extend_from_slice(&[0, i + 1, i + 2]);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Cartão com gráfico de barras. `summary` aparece no canto; ao passar o mouse
/// numa barra, o canto mostra o valor dela (`hover_label`).
#[allow(clippy::too_many_arguments)]
fn bar_chart(
    ui: &Ui,
    rect: Rect,
    title: &str,
    summary: String,
    values: &[f64],
    peak: Option<usize>,
    hover_label: &dyn Fn(usize) -> String,
    axis: &[(usize, String)],
    theme: &Theme,
) {
    let p = ui.painter();
    p.rect(
        rect,
        crate::ui::cr(12),
        Color32::from_black_alpha(46),
        Stroke::new(1.0, theme.border_soft),
        StrokeKind::Inside,
    );
    text(p, Pos2::new(rect.left() + 14.0, rect.top() + 10.0), title, 8.3, Weight::SemiBold, theme.text_faint);

    let n = values.len().max(1);
    let bars = Rect::from_min_max(
        Pos2::new(rect.left() + 14.0, rect.top() + 28.0),
        Pos2::new(rect.right() - 14.0, rect.bottom() - 18.0),
    );
    let gap = if n > 24 { 2.0 } else { 3.0 };
    let bw = ((bars.width() - gap * (n as f32 - 1.0)) / n as f32).max(1.0);
    let max = values.iter().cloned().fold(0.0_f64, f64::max);

    let hover = ui.input(|i| i.pointer.hover_pos()).and_then(|pos| {
        let area = bars.expand2(Vec2::new(gap, 6.0));
        if area.contains(pos) {
            Some((((pos.x - bars.left()) / (bw + gap)).floor().max(0.0) as usize).min(n - 1))
        } else {
            None
        }
    });

    for (i, v) in values.iter().enumerate() {
        let x = bars.left() + i as f32 * (bw + gap);
        let h = if max > 0.0 { (*v / max) as f32 * bars.height() } else { 0.0 };
        let h = if *v > 0.0 { h.max(3.0) } else { 1.5 };
        let r = Rect::from_min_max(Pos2::new(x, bars.bottom() - h), Pos2::new(x + bw, bars.bottom()));
        let hot = hover == Some(i);
        let col = if hot {
            theme.accent
        } else if *v <= 0.0 {
            Color32::from_white_alpha(14)
        } else if peak == Some(i) {
            alpha(theme.accent, 230)
        } else {
            alpha(theme.accent, 110)
        };
        p.rect_filled(r, crate::ui::cr(2), col);
    }
    for (i, label) in axis {
        let x = bars.left() + *i as f32 * (bw + gap) + bw * 0.5;
        text_center(p, Pos2::new(x, rect.bottom() - 9.0), label.as_str(), 8.5, Weight::Regular, theme.text_faint);
    }
    let corner = match hover {
        Some(i) => (hover_label(i), theme.text),
        None => (summary, theme.text_dim),
    };
    text_right(p, Pos2::new(rect.right() - 14.0, rect.top() + 9.0), corner.0, 9.5, Weight::Medium, corner.1);
}

fn chip(ui: &mut Ui, rect: Rect, label: &str, active: bool, theme: &Theme, salt: &str) -> bool {
    let resp = ui
        .interact(rect, ui.scope_id().with(("stats-chip", salt, label)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    p.rect(
        rect,
        crate::ui::cr(9),
        if active {
            alpha(theme.accent, 40)
        } else if resp.hovered() {
            Color32::from_white_alpha(12)
        } else {
            Color32::from_black_alpha(40)
        },
        Stroke::new(1.0, if active { alpha(theme.accent, 140) } else { theme.border_soft }),
        StrokeKind::Inside,
    );
    text_center(
        p,
        rect.center(),
        label,
        10.5,
        Weight::Medium,
        if active { theme.text } else { theme.text_dim },
    );
    resp.clicked()
}

impl VelqorApp {
    /// Soma o tempo realmente ouvido da faixa atual. Usa o relógio monotônico
    /// (`Instant`), então conta certo com a janela visível ou oculta; o
    /// `stable_dt` do egui fica congelado quando a janela está escondida.
    pub(crate) fn track_listening(&mut self) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.listen_clock).as_secs_f64().min(2.0);
        self.listen_clock = now;
        let cur = self.current().cloned();
        let cur_id = cur.as_ref().map(|t| t.id.clone());
        let prev_id = self.listen_track.as_ref().map(|t| t.id.clone());
        if cur_id != prev_id {
            self.flush_listening();
            self.listen_track = cur;
            self.listen_secs = 0.0;
        }
        if self.playback.playing && !self.is_buffering() && !self.scrubbing && self.listen_track.is_some() {
            self.listen_secs += dt;
        }
    }

    /// Fecha a escuta atual: conta como reprodução depois de 30 s (ou metade
    /// de uma faixa curta), como nos serviços de streaming.
    pub(crate) fn flush_listening(&mut self) {
        let secs = self.listen_secs;
        self.listen_secs = 0.0;
        let Some(t) = self.listen_track.take() else {
            return;
        };
        if t.id.starts_with("demo-") {
            return;
        }
        let threshold = (t.duration * 0.5).clamp(5.0, 30.0);
        if secs < threshold {
            return;
        }
        self.stats.events.push(PlayEvent {
            ts: now_secs(),
            secs: secs as f32,
            id: t.id.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            artist_id: t.artist_id.clone(),
            cover_url: t.cover_url.clone(),
        });
        if self.stats.events.len() > MAX_EVENTS {
            let extra = self.stats.events.len() - MAX_EVENTS;
            self.stats.events.drain(..extra);
        }
        self.stats.save();
    }

    pub(crate) fn on_artist_image(&mut self, id: String, url: Option<String>) {
        if let Some(url) = url {
            self.stats.artist_images.insert(id.clone(), url.clone());
            self.stats.save();
            self.ensure_image(&format!("art-{id}"), Some(&url));
        }
    }

    pub(crate) fn draw_stats_page(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        top: f32,
        main_h: f32,
        theme: &Theme,
    ) {
        let left = screen.left() + CONTENT_X;
        let right = screen.right() - RIGHT_PAD;
        let width = (right - left).max(320.0);
        let p = ui.painter().clone();
        let p = &p;

        let kind = match self.stats_kind {
            1 => Kind::Tracks,
            2 => Kind::Albums,
            _ => Kind::Artists,
        };
        let period = match self.stats_period {
            1 => Period::Days30,
            2 => Period::Days7,
            _ => Period::All,
        };
        let minute = now_secs() / 60;
        let first_ts = self.stats.events.first().map(|e| e.ts).unwrap_or(0);
        let last_ts = self.stats.events.last().map(|e| e.ts).unwrap_or(0);
        let cache_ok = self.stats_cache.as_ref().is_some_and(|c| {
            c.kind == self.stats_kind
                && c.period == self.stats_period
                && c.len == self.stats.events.len()
                && c.first_ts == first_ts
                && c.last_ts == last_ts
                && c.minute == minute
        });
        let (items, sum) = if cache_ok {
            let cache = self.stats_cache.as_ref().unwrap();
            (cache.items.clone(), cache.sum.clone())
        } else {
            let _slow = crate::logger::slow("stats.aggregate", 20);
            let (items, sum) = aggregate(&self.stats.events, period, kind);
            self.stats_cache = Some(AggCache {
                kind: self.stats_kind,
                period: self.stats_period,
                len: self.stats.events.len(),
                first_ts,
                last_ts,
                minute,
                items: items.clone(),
                sum: sum.clone(),
            });
            (items, sum)
        };

        // ---- Resumo ----
        let cards = [
            (tr("TEMPO OUVIDO"), fmt_hours(sum.secs)),
            (tr("REPRODUÇÕES"), sum.plays.to_string()),
            (tr("ARTISTAS"), sum.artists.to_string()),
            (tr("MÚSICAS"), sum.tracks.to_string()),
        ];
        let gap = 10.0;
        let cw = (width - gap * 3.0) / 4.0;
        for (i, (label, value)) in cards.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(left + i as f32 * (cw + gap), top),
                Vec2::new(cw, 58.0),
            );
            p.rect(
                r,
                crate::ui::cr(12),
                Color32::from_black_alpha(46),
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            text(p, Pos2::new(r.left() + 14.0, r.top() + 11.0), *label, 8.3, Weight::SemiBold, theme.text_faint);
            text(p, Pos2::new(r.left() + 14.0, r.top() + 27.0), value.as_str(), 16.0, Weight::SemiBold, theme.text);
        }

        // ---- Filtros ----
        let fy = top + 72.0;
        let mut x = left;
        for (i, label) in [tr("Artistas"), tr("Músicas"), tr("Álbuns")].into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(x, fy), Vec2::new(86.0, 28.0));
            if chip(ui, r, label, self.stats_kind as usize == i, theme, "kind") {
                self.stats_kind = i as u8;
            }
            x += 94.0;
        }
        let mut x = right;
        for (i, label) in [(2usize, tr("7 dias")), (1, tr("30 dias")), (0, tr("Sempre"))] {
            let r = Rect::from_min_max(Pos2::new(x - 78.0, fy), Pos2::new(x, fy + 28.0));
            if chip(ui, r, label, self.stats_period as usize == i, theme, "period") {
                self.stats_period = i as u8;
            }
            x -= 86.0;
        }

        // ---- Corpo ----
        let area_top = fy + 40.0;
        let area = Rect::from_min_max(Pos2::new(left, area_top), Pos2::new(right, top + main_h));
        if items.is_empty() {
            text_center(
                p,
                area.center(),
                tr("Ouça algumas músicas (30 s ou mais) para ver suas estatísticas aqui."),
                12.0,
                Weight::Regular,
                theme.text_faint,
            );
            return;
        }

        // Coluna da direita: tempo por dia e horários. Coluna da esquerda: ranking.
        let col_gap = 16.0;
        let chart_w = (width * 0.34).clamp(250.0, 380.0);
        let list_w = width - chart_w - col_gap;
        let chart_x = left + list_w + col_gap;

        // ---- Ranking ----
        let row_h = 40.0;
        let footer_h = 18.0;
        let max_rows = (((area.height() - footer_h) / row_h).floor() as usize).clamp(3, 10);
        let shown = items.len().min(max_rows);
        let top_plays = items[0].plays.max(1) as f32;
        let all_plays = sum.plays.max(1) as f32;
        let shown_plays: u32 = items.iter().take(shown).map(|i| i.plays).sum();

        // Pede fotos/capas do que aparece (artistas: foto do canal; demais: capa).
        let mut want_images: Vec<(String, Option<String>)> = Vec::new();
        let mut cover_reqs: Vec<Track> = Vec::new();
        for it in items.iter().take(shown) {
            cover_reqs.push(it.sample.clone());
            if kind == Kind::Artists {
                if let Some(id) = &it.artist_id {
                    want_images.push((id.clone(), self.stats.artist_images.get(id).cloned()));
                }
            }
        }
        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        for (id, url) in want_images {
            match url {
                Some(url) => self.ensure_image(&format!("art-{id}"), Some(&url)),
                None => {
                    if self.stats_requested.insert(id.clone()) {
                        self.yt.send(YtCommand::ArtistImage(id));
                    }
                }
            }
        }

        let image_for = |app: &VelqorApp, it: &Item| -> Option<CoverArt> {
            let art = if kind == Kind::Artists {
                it.artist_id
                    .as_ref()
                    .and_then(|id| app.covers.get(&format!("art-{id}")))
            } else {
                None
            };
            art.or_else(|| app.covers.get(&it.sample.id)).map(|c| CoverArt {
                texture: c.texture.clone(),
                color: c.color,
            })
        };

        let pointer = ui.input(|i| i.pointer.hover_pos());
        let mut ly = area.top();
        for (i, it) in items.iter().take(shown).enumerate() {
            let row = Rect::from_min_size(Pos2::new(left, ly), Vec2::new(list_w, row_h - 6.0));
            let hot = pointer.map_or(false, |pos| row.contains(pos));
            let swatch = ui::rgb(FALLBACK[i % FALLBACK.len()]);
            p.rect(
                row,
                crate::ui::cr(11),
                if hot { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(40) },
                Stroke::new(
                    1.0,
                    if i == 0 { alpha(theme.accent, 110) } else if hot { alpha(theme.accent, 70) } else { theme.border_soft },
                ),
                StrokeKind::Inside,
            );
            // Barra proporcional ao mais ouvido, dentro da própria linha.
            let frac = it.plays as f32 / top_plays;
            let bar_w = ((row.width() - 2.0) * frac).max(22.0);
            let bar = Rect::from_min_size(row.min + Vec2::splat(1.0), Vec2::new(bar_w, row.height() - 2.0));
            p.rect_filled(bar, crate::ui::cr(10), alpha(theme.accent, if i == 0 { 38 } else { 22 }));

            text_center(p, Pos2::new(row.left() + 16.0, row.center().y), format!("{}", i + 1), 11.0, Weight::SemiBold, if i == 0 { theme.accent } else { theme.text_faint });

            let tsize = row.height() - 8.0;
            let thumb = Rect::from_center_size(Pos2::new(row.left() + 44.0, row.center().y), Vec2::splat(tsize));
            match image_for(self, it) {
                Some(art) if kind == Kind::Artists => {
                    paint_circle_image(p, thumb.center(), tsize * 0.5, &art);
                    p.circle_stroke(thumb.center(), tsize * 0.5, Stroke::new(1.5, alpha(swatch, 190)));
                }
                Some(art) => {
                    p.image(art.texture.id(), thumb, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    p.rect_stroke(thumb, crate::ui::cr(6), Stroke::new(1.5, alpha(swatch, 190)), StrokeKind::Inside);
                }
                None => {
                    let initial: String = it.label.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
                    if kind == Kind::Artists {
                        p.circle_filled(thumb.center(), tsize * 0.5, alpha(swatch, 90));
                    } else {
                        p.rect_filled(thumb, crate::ui::cr(6), alpha(swatch, 90));
                    }
                    text_center(p, thumb.center(), initial, 11.0, Weight::SemiBold, theme.text);
                }
            }

            let tx = thumb.right() + 12.0;
            let name_w = (row.right() - 120.0 - tx).max(60.0);
            text(
                p,
                Pos2::new(tx, row.center().y - if it.sub.is_empty() { 7.0 } else { 14.0 }),
                ui::fit(p, &it.label, name_w, 12.0, Weight::Medium),
                12.0,
                Weight::Medium,
                theme.text,
            );
            if !it.sub.is_empty() {
                text(
                    p,
                    Pos2::new(tx, row.center().y + 1.0),
                    ui::fit(p, &it.sub, name_w, 10.0, Weight::Regular),
                    10.0,
                    Weight::Regular,
                    theme.text_faint,
                );
            }
            text_right(
                p,
                Pos2::new(row.right() - 14.0, row.center().y - 14.0),
                format!("{:.1}%", it.plays as f32 / all_plays * 100.0),
                12.0,
                Weight::SemiBold,
                theme.accent,
            );
            text_right(
                p,
                Pos2::new(row.right() - 14.0, row.center().y + 1.0),
                format!(
                    "{} {} · {}",
                    it.plays,
                    if it.plays == 1 { tr("vez") } else { tr("vezes") },
                    fmt_hours(it.secs)
                ),
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
            ly += row_h;
        }
        if items.len() > shown {
            let noun = match kind {
                Kind::Artists => tr("artistas"),
                Kind::Tracks => tr("músicas"),
                Kind::Albums => tr("álbuns"),
            };
            text(
                p,
                Pos2::new(left + 4.0, ly),
                crate::tr_fmt!(
                    "Top {shown} de {} {noun} · {:.0}% das reproduções", "Top {shown} of {} {noun} · {:.0}% of plays", "Top {shown} de {} {noun} · {:.0}% de las reproducciones",
                    items.len(),
                    shown_plays as f32 / all_plays * 100.0
                ),
                10.0,
                Weight::Regular,
                theme.text_faint,
            );
        }

        // ---- Gráficos ----
        let n_days = if period == Period::Days7 { 7 } else { 30 };
        let (days, hours) = series(&self.stats.events, period, n_days);
        let today = (now_secs() as i64 + local_offset()).div_euclid(86_400);
        let date_of = |i: usize| {
            let (_, m, d) = civil_from_days(today - (n_days as i64 - 1 - i as i64));
            format!("{d:02}/{m:02}")
        };
        let ch_h = ((area.height() - 10.0) / 2.0).max(80.0);

        let day_peak = days
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.0)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i);
        let day_axis: Vec<(usize, String)> = if n_days == 7 {
            vec![(0, date_of(0)), (3, date_of(3)), (6, tr("hoje").to_string())]
        } else {
            vec![(0, date_of(0)), (10, date_of(10)), (20, date_of(20)), (29, tr("hoje").to_string())]
        };
        bar_chart(
            ui,
            Rect::from_min_size(Pos2::new(chart_x, area.top()), Vec2::new(chart_w, ch_h)),
            tr("TEMPO POR DIA"),
            fmt_hours(days.iter().sum()),
            &days,
            day_peak,
            &|i| format!("{} · {}", date_of(i), fmt_hours(days[i])),
            &day_axis,
            theme,
        );

        let hour_peak = hours
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.0)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i);
        let hour_summary = match hour_peak {
            Some(h) => crate::tr_fmt!("pico às {}h", "peak at {}h", "pico a las {}h", h),
            None => String::new(),
        };
        let hour_axis: Vec<(usize, String)> =
            [0usize, 6, 12, 18, 23].iter().map(|h| (*h, format!("{h}h"))).collect();
        bar_chart(
            ui,
            Rect::from_min_size(Pos2::new(chart_x, area.top() + ch_h + 10.0), Vec2::new(chart_w, ch_h)),
            tr("HORÁRIOS DO DIA"),
            hour_summary,
            &hours,
            hour_peak,
            &|h| format!("{h}h · {}", fmt_hours(hours[h])),
            &hour_axis,
            theme,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, artist: &str, ts: u64) -> PlayEvent {
        PlayEvent {
            ts,
            secs: 100.0,
            id: id.into(),
            title: id.into(),
            artist: artist.into(),
            album: String::new(),
            artist_id: None,
            cover_url: None,
        }
    }

    #[test]
    fn conta_so_o_primeiro_artista() {
        assert_eq!(primary_artist("Matuê, Teto"), "Matuê");
        assert_eq!(primary_artist("Ado feat. Reol"), "Ado");
        assert_eq!(primary_artist("Jorge & Mateus"), "Jorge & Mateus");
        assert_eq!(primary_artist("Radiohead"), "Radiohead");
        let events = vec![ev("1", "Alpha, Beta", 1), ev("2", "Alpha", 2), ev("3", "alpha ft. Zed", 3)];
        let (items, sum) = aggregate(&events, Period::All, Kind::Artists);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].plays, 3);
        assert_eq!(sum.artists, 1);
    }

    #[test]
    fn ranks_artists_by_plays_and_filters_period() {
        let now = now_secs();
        let events = vec![
            ev("a", "X", now),
            ev("b", "X", now),
            ev("c", "Y", now),
            ev("d", "Z", now - 40 * 86_400),
        ];
        let (items, sum) = aggregate(&events, Period::All, Kind::Artists);
        assert_eq!(items[0].label, "X");
        assert_eq!(items[0].plays, 2);
        assert_eq!(sum.plays, 4);
        let (items, sum) = aggregate(&events, Period::Days30, Kind::Artists);
        assert_eq!(items.len(), 2);
        assert_eq!(sum.plays, 3);
    }
}
