//! Estatísticas de escuta: registro das reproduções e a página com gráfico de
//! pizza (cada fatia mostra o pedaço da foto do artista/capa correspondente).

use crate::i18n::tr;
use crate::app::{CoverArt, VelqorApp, CONTENT_X, RIGHT_PAD};
use crate::model::{Track, TrackSource};
use crate::storage::config_dir;
use crate::ui::{self, alpha, font, text, text_center, text_right, Theme, Weight};
use crate::ytmusic::YtCommand;
use eframe::egui::{
    self, epaint, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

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
        crate::storage::write_json(&stats_path(), self);
    }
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
    artist_id: Option<String>,
    sample: Track,
}

#[derive(Default)]
struct Summary {
    secs: f64,
    plays: u32,
    artists: usize,
    tracks: usize,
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
        artists.insert(e.artist.to_lowercase());
        tracks.insert(e.id.clone());
        let (key, label, sub) = match kind {
            Kind::Artists => (e.artist.to_lowercase(), e.artist.clone(), String::new()),
            Kind::Tracks => (e.id.clone(), e.title.clone(), e.artist.clone()),
            Kind::Albums => (
                format!("{}|{}", e.album.to_lowercase(), e.artist.to_lowercase()),
                if e.album.is_empty() { tr("Sem álbum").to_string() } else { e.album.clone() },
                e.artist.clone(),
            ),
        };
        let item = map.entry(key).or_insert_with(|| Item {
            label,
            sub,
            plays: 0,
            artist_id: e.artist_id.clone(),
            sample: e.track(),
        });
        item.plays += 1;
        if item.artist_id.is_none() {
            item.artist_id = e.artist_id.clone();
        }
    }
    sum.artists = artists.len();
    sum.tracks = tracks.len();
    let mut items: Vec<Item> = map.into_values().collect();
    items.sort_by(|a, b| b.plays.cmp(&a.plays).then_with(|| a.label.cmp(&b.label)));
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

/// Fatia da pizza com o trecho correspondente da imagem (o círculo inteiro
/// reconstrói a foto quando todas as fatias têm a mesma imagem).
fn paint_slice(
    p: &egui::Painter,
    center: Pos2,
    r: f32,
    a0: f32,
    a1: f32,
    image: Option<&CoverArt>,
    fallback: Color32,
    bright: f32,
) {
    let steps = (((a1 - a0) / 0.05).ceil() as usize).max(2);
    let point = |a: f32| center + Vec2::new(a.cos(), a.sin()) * r;
    match image {
        Some(art) => {
            let size = art.texture.size_vec2();
            // "Cover": recorta o excesso do lado maior, centralizado.
            let (su, sv) = if size.x > size.y {
                (size.y / size.x, 1.0)
            } else {
                (1.0, size.x / size.y.max(1.0))
            };
            let uv = |a: f32| Pos2::new(0.5 + 0.5 * a.cos() * su, 0.5 + 0.5 * a.sin() * sv);
            let tint = Color32::from_white_alpha(255).gamma_multiply(bright);
            let tint = Color32::from_rgba_unmultiplied(
                tint.r(),
                tint.g(),
                tint.b(),
                255,
            );
            let mut mesh = epaint::Mesh::with_texture(art.texture.id());
            mesh.vertices.push(epaint::Vertex {
                pos: center,
                uv: Pos2::new(0.5, 0.5),
                color: tint,
            });
            for i in 0..=steps {
                let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                mesh.vertices.push(epaint::Vertex { pos: point(a), uv: uv(a), color: tint });
            }
            for i in 0..steps as u32 {
                mesh.indices.extend_from_slice(&[0, i + 1, i + 2]);
            }
            p.add(egui::Shape::mesh(mesh));
        }
        None => {
            let mut pts = vec![center];
            for i in 0..=steps {
                pts.push(point(a0 + (a1 - a0) * i as f32 / steps as f32));
            }
            p.add(egui::Shape::convex_polygon(
                pts,
                fallback.gamma_multiply(bright),
                Stroke::NONE,
            ));
        }
    }
}

fn chip(ui: &mut Ui, rect: Rect, label: &str, active: bool, theme: &Theme, salt: &str) -> bool {
    let resp = ui
        .interact(rect, ui.scope_id().with(("stats-chip", salt, label)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(9),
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
    /// Chamado a cada quadro: soma o tempo realmente ouvido da faixa atual.
    pub(crate) fn track_listening(&mut self, dt: f64) {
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
        let (items, sum) = aggregate(&self.stats.events, period, kind);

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
                CornerRadius::same(12),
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

        // ---- Gráfico ----
        let area_top = fy + 44.0;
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

        // A pizza mostra só o top 5, fechando os 100% entre eles. O resto não vira
        // uma fatia "Outros": uma linha embaixo da legenda diz quantos ficaram
        // de fora e quanto das reproduções o top representa.
        let shown = items.len().min(5);
        let all_plays: u32 = items.iter().map(|i| i.plays).sum();
        let total: u32 = items.iter().take(shown).map(|i| i.plays).sum();
        let slices: Vec<(String, String, u32, Option<usize>)> = items
            .iter()
            .take(shown)
            .enumerate()
            .map(|(i, it)| (it.label.clone(), it.sub.clone(), it.plays, Some(i)))
            .collect();
        let footer_h = if items.len() > shown { 20.0 } else { 0.0 };

        // Pede fotos/capas do que aparece (artistas: foto do canal; demais: capa).
        let mut want_images: Vec<(String, Option<String>)> = Vec::new();
        let mut cover_reqs: Vec<Track> = Vec::new();
        for it in items.iter().take(shown + 3) {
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

        let diameter = (area.height() - 36.0).min(width * 0.44).clamp(140.0, 320.0);
        let radius = diameter * 0.5;
        let center = Pos2::new(area.left() + radius + 26.0, area.top() + radius + 6.0);

        // Descobre a fatia sob o mouse.
        let mut hovered: Option<usize> = None;
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
            let d = pos - center;
            if d.length() <= radius + 8.0 {
                let mut ang = d.y.atan2(d.x) + PI / 2.0;
                if ang < 0.0 {
                    ang += TAU;
                }
                let mut acc = 0.0;
                for (i, s) in slices.iter().enumerate() {
                    let sweep = s.2 as f32 / total as f32 * TAU;
                    if ang >= acc && ang < acc + sweep {
                        hovered = Some(i);
                        break;
                    }
                    acc += sweep;
                }
            }
        }

        p.circle_filled(center + Vec2::new(0.0, 4.0), radius + 2.0, Color32::from_black_alpha(50));
        let mut start = -PI / 2.0;
        for (i, s) in slices.iter().enumerate() {
            let sweep = s.2 as f32 / total as f32 * TAU;
            let a0 = start;
            let a1 = start + sweep;
            start = a1;
            let image = s.3.and_then(|idx| image_for(self, &items[idx]));
            let fallback = if s.3.is_some() {
                ui::rgb(FALLBACK[i % FALLBACK.len()])
            } else {
                theme.panel_hi
            };
            let is_hot = hovered == Some(i);
            // Fatia sob o mouse salta um pouco para fora.
            let mid = (a0 + a1) * 0.5;
            let off = if is_hot && slices.len() > 1 {
                Vec2::new(mid.cos(), mid.sin()) * 7.0
            } else {
                Vec2::ZERO
            };
            paint_slice(
                p,
                center + off,
                radius,
                a0,
                a1,
                image.as_ref(),
                fallback,
                if hovered.is_some() && !is_hot { 0.62 } else { 1.0 },
            );
        }
        p.circle_stroke(center, radius, Stroke::new(1.5, alpha(Color32::WHITE, 30)));

        // Legenda.
        let lx = center.x + radius + 44.0;
        let lw = (right - lx).max(180.0);
        let row_h = ((area.height() - 6.0 - footer_h) / slices.len() as f32).clamp(40.0, 52.0);
        let mut ly = area.top() + 4.0;
        for (i, s) in slices.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(lx, ly), Vec2::new(lw, row_h - 6.0));
            let hot = hovered == Some(i);
            p.rect(
                row,
                CornerRadius::same(11),
                if hot { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(40) },
                Stroke::new(1.0, if hot { alpha(theme.accent, 90) } else { theme.border_soft }),
                StrokeKind::Inside,
            );
            let thumb = Rect::from_center_size(
                Pos2::new(row.left() + 26.0, row.center().y),
                Vec2::splat((row_h - 18.0).min(34.0)),
            );
            let swatch = if s.3.is_some() {
                ui::rgb(FALLBACK[i % FALLBACK.len()])
            } else {
                theme.panel_hi
            };
            match s.3.and_then(|idx| image_for(self, &items[idx])) {
                Some(art) => {
                    p.image(
                        art.texture.id(),
                        thumb,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    p.rect_stroke(
                        thumb,
                        CornerRadius::same(8),
                        Stroke::new(1.5, alpha(swatch, 200)),
                        StrokeKind::Inside,
                    );
                }
                None => {
                    p.rect_filled(thumb, CornerRadius::same(8), alpha(swatch, 90));
                    text_center(p, thumb.center(), &format!("{}", i + 1), 11.0, Weight::SemiBold, theme.text);
                }
            }
            let pct = s.2 as f32 / total as f32 * 100.0;
            let tx = thumb.right() + 12.0;
            let name_w = lw - 130.0;
            text(
                p,
                Pos2::new(tx, row.center().y - if s.1.is_empty() { 7.0 } else { 14.0 }),
                ui::fit(p, &s.0, name_w - 40.0, 12.0, Weight::Medium),
                12.0,
                Weight::Medium,
                theme.text,
            );
            if !s.1.is_empty() {
                text(
                    p,
                    Pos2::new(tx, row.center().y + 2.0),
                    ui::fit(p, &s.1, name_w - 40.0, 10.0, Weight::Regular),
                    10.0,
                    Weight::Regular,
                    theme.text_faint,
                );
            }
            text_right(
                p,
                Pos2::new(row.right() - 14.0, row.center().y - 14.0),
                format!("{pct:.1}%"),
                12.0,
                Weight::SemiBold,
                theme.accent,
            );
            text_right(
                p,
                Pos2::new(row.right() - 14.0, row.center().y + 2.0),
                format!("{} {}", s.2, if s.2 == 1 { tr("vez") } else { tr("vezes") }),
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
                Pos2::new(lx + 4.0, ly + 1.0),
                crate::tr_fmt!(
                    "Top {shown} de {} {noun} · {:.0}% das reproduções", "Top {shown} of {} {noun} · {:.0}% of plays", "Top {shown} de {} {noun} · {:.0}% de las reproducciones",
                    items.len(),
                    total as f32 / all_plays.max(1) as f32 * 100.0
                ),
                10.0,
                Weight::Regular,
                theme.text_faint,
            );
        }
        let _ = font;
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
