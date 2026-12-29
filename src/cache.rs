//! Cache de áudio do YouTube Music: opcional (desligado por padrão), com
//! limite de tamanho, remoção das faixas mais antigas e lista offline.

use crate::i18n::tr;
use crate::app::{Page, VelqorApp};
use crate::model::{Track, TrackSource};
use crate::storage::config_dir;
use crate::ui::{self, alpha, font, icon, text, text_right, Icon, Theme, Weight};
use crate::ytmusic;
use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MIN_LIMIT_MB: u64 = 64;
const PRESETS_MB: [(u64, &str); 6] = [
    (512, "512 MB"),
    (1024, "1 GB"),
    (2048, "2 GB"),
    (5120, "5 GB"),
    (10240, "10 GB"),
    (20480, "20 GB"),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CacheEntry {
    pub track: Track,
    /// Segundos desde a época Unix do último uso (ordem de remoção).
    pub last_used: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CacheIndex {
    #[serde(default)]
    pub entries: Vec<CacheEntry>,
}

fn index_path() -> PathBuf {
    config_dir().join("cache_index.json")
}

pub fn load_index() -> CacheIndex {
    let mut index: CacheIndex = crate::storage::read_json(&index_path()).unwrap_or_default();
    for entry in &mut index.entries {
        ytmusic::fill_cached_duration(&mut entry.track);
    }
    index
}

fn save_index(index: &CacheIndex) {
    crate::storage::write_json(&index_path(), index);
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn audio_dir() -> PathBuf {
    ytmusic::data_dir().join("audio")
}

/// Arquivos de áudio completos do cache (ignora downloads em andamento).
/// Ordem em que os arquivos do cache seriam removidos: do menos usado para o mais
/// usado (o que não está no índice conta como o mais antigo), sem os protegidos
/// (faixa tocando / acabada de baixar). Pura: não toca o disco.
fn eviction_order<K: Ord>(
    mut files: Vec<(PathBuf, u64)>,
    last_used: impl Fn(&Path) -> K,
    is_protected: impl Fn(&Path) -> bool,
) -> Vec<(PathBuf, u64)> {
    files.retain(|(p, _)| !is_protected(p));
    files.sort_by_key(|(p, _)| last_used(p));
    files
}

fn audio_files() -> Vec<(PathBuf, u64)> {
    let Ok(rd) = std::fs::read_dir(audio_dir()) else {
        return Vec::new();
    };
    rd.flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.to_string();
            if !name.ends_with(".aac") || name.contains(".part") {
                return None;
            }
            let size = e.metadata().ok()?.len();
            Some((path, size))
        })
        .collect()
}

pub fn usage_bytes() -> u64 {
    audio_files().iter().map(|(_, s)| *s).sum()
}

pub fn format_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.0} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

pub fn format_limit(mb: u64) -> String {
    if mb >= 1024 && mb % 1024 == 0 {
        format!("{} GB", mb / 1024)
    } else if mb >= 1024 {
        format!("{:.1} GB", mb as f64 / 1024.0)
    } else {
        format!("{mb} MB")
    }
}

impl VelqorApp {
    fn cache_current_path(&self) -> Option<PathBuf> {
        self.current().map(|t| t.path.clone())
    }

    /// Chamado quando uma faixa do YouTube vai ser baixada/tocada.
    pub(crate) fn cache_note_stream(&mut self, track: &Track) {
        self.cache_pending.insert(track.id.clone(), track.clone());
        if self.settings.cache_enabled {
            self.maintain_cache(Some(track.path.clone()));
        } else {
            // Sem cache: o arquivo da faixa anterior era só temporário.
            if let Some(prev) = self.cache_temp.take() {
                if prev != track.path && Some(&prev) != self.cache_current_path().as_ref() {
                    let _ = std::fs::remove_file(&prev);
                }
            }
            self.cache_temp = Some(track.path.clone());
        }
    }

    /// O download terminou: registra a faixa no índice (se o cache estiver ligado).
    pub(crate) fn cache_on_ready(&mut self, id: &str, path: &Path) {
        let track = self
            .cache_pending
            .remove(id)
            .or_else(|| self.current().filter(|t| t.id == id).cloned());
        if !self.settings.cache_enabled || !path.exists() {
            return;
        }
        if let Some(track) = track {
            self.cache_register(track);
        }
        self.maintain_cache(None);
    }

    fn cache_register(&mut self, mut track: Track) {
        if track.source != TrackSource::YouTube {
            return;
        }
        track.path = track.path.clone();
        let now = now_secs();
        if let Some(e) = self.cache_index.entries.iter_mut().find(|e| e.track.id == track.id) {
            e.last_used = now;
            e.track = track;
        } else {
            self.cache_index.entries.push(CacheEntry { track, last_used: now });
        }
        save_index(&self.cache_index);
    }

    /// Atualiza a duração de uma faixa no índice e nos downloads pendentes.
    pub(crate) fn cache_update_duration(&mut self, id: &str, secs: f64) {
        let mut changed = false;
        if let Some(t) = self.cache_pending.get_mut(id) {
            if (t.duration - secs).abs() > 1.0 {
                t.duration = secs;
                changed = true;
            }
        }
        for entry in &mut self.cache_index.entries {
            if entry.track.id == id && (entry.track.duration - secs).abs() > 1.0 {
                entry.track.duration = secs;
                changed = true;
            }
        }
        if changed {
            save_index(&self.cache_index);
        }
    }

    /// Faixa carregada do disco: marca como usada (e adota arquivos antigos).
    pub(crate) fn cache_touch(&mut self, track: &Track) {
        if self.settings.cache_enabled && track.source == TrackSource::YouTube {
            self.cache_register(track.clone());
        }
    }

    /// Aplica o limite: remove as mais antigas (ou, com a remoção desligada,
    /// descarta a faixa que estourou o limite) e atualiza o uso exibido.
    pub(crate) fn maintain_cache(&mut self, protect: Option<PathBuf>) {
        let limit = self.settings.cache_limit_mb.max(MIN_LIMIT_MB) * 1024 * 1024;
        // Entradas cujo arquivo sumiu saem do índice.
        let before = self.cache_index.entries.len();
        self.cache_index.entries.retain(|e| e.track.path.exists());
        let mut dirty = before != self.cache_index.entries.len();

        let files = audio_files();
        let mut total: u64 = files.iter().map(|(_, s)| *s).sum();
        if total > limit {
            let current = self.cache_current_path();
            let is_protected = |p: &Path| {
                Some(p) == current.as_deref() || Some(p) == protect.as_deref()
            };
            // Mais antigas primeiro; arquivos fora do índice contam como as mais antigas.
            let last_used = |p: &Path| {
                self.cache_index
                    .entries
                    .iter()
                    .find(|e| e.track.path == p)
                    .map(|e| e.last_used)
                    .unwrap_or(0)
            };
            if self.settings.cache_evict_old {
                for (path, size) in eviction_order(files, last_used, is_protected) {
                    if total <= limit {
                        break;
                    }
                    if std::fs::remove_file(&path).is_ok() {
                        total = total.saturating_sub(size);
                        self.cache_index.entries.retain(|e| e.track.path != path);
                        dirty = true;
                    }
                }
            } else if let Some(newest) = self
                .cache_index
                .entries
                .iter()
                .max_by_key(|e| e.last_used)
                .map(|e| e.track.path.clone())
            {
                // Limite cheio e sem remoção automática: a faixa nova não fica guardada.
                if !is_protected(&newest) {
                    if let Ok(meta) = std::fs::metadata(&newest) {
                        if std::fs::remove_file(&newest).is_ok() {
                            total = total.saturating_sub(meta.len());
                            self.cache_index.entries.retain(|e| e.track.path != newest);
                            dirty = true;
                        }
                    }
                }
            }
        }
        if dirty {
            save_index(&self.cache_index);
        }
        self.cache_usage = total;
    }

    /// Apaga todo o áudio guardado (menos a faixa que está tocando).
    pub(crate) fn clear_cache(&mut self) {
        let current = self.cache_current_path();
        let mut removed = 0u64;
        for (path, size) in audio_files() {
            if Some(&path) == current.as_ref() {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                removed += size;
            }
        }
        self.cache_index.entries.retain(|e| e.track.path.exists());
        save_index(&self.cache_index);
        self.cache_usage = usage_bytes();
        self.set_status(crate::tr_fmt!("Cache limpo ({} liberados)", "Cache cleared ({} freed)", "Caché limpiada ({} liberados)", format_bytes(removed)));
        if self.page == Page::Offline {
            self.tracks = self.offline_tracks();
        }
    }

    /// Faixas disponíveis sem internet, das mais recentes para as mais antigas.
    pub(crate) fn offline_tracks(&self) -> Vec<Track> {
        let mut list: Vec<&CacheEntry> = self
            .cache_index
            .entries
            .iter()
            .filter(|e| e.track.path.exists())
            .collect();
        list.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        list.into_iter().map(|e| e.track.clone()).collect()
    }

    /// Ao iniciar: com o cache desligado, descarta o que sobrou de sessões antigas.
    pub(crate) fn cache_startup(&mut self) {
        if self.settings.cache_enabled {
            self.maintain_cache(None);
        } else {
            for (path, _) in audio_files() {
                let _ = std::fs::remove_file(path);
            }
            self.cache_index.entries.clear();
            save_index(&self.cache_index);
            self.cache_usage = 0;
        }
    }

    // ---------- aba "Cache" dos ajustes ----------
    pub(crate) fn draw_cache_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let w = body.width();
        let accent = ui::rgb(self.draft.accent);

        // Interruptor principal.
        let enabled = self.draft.cache_enabled;
        let row = Rect::from_min_size(body.min, Vec2::new(w, 56.0));
        p.rect(row, CornerRadius::same(8), theme.panel_hi, Stroke::new(1.0, theme.border_soft), StrokeKind::Inside);
        text(p, Pos2::new(row.left() + 16.0, row.top() + 12.0), tr("Guardar músicas no cache"), 11.5, Weight::Medium, theme.text);
        text(
            p,
            Pos2::new(row.left() + 16.0, row.top() + 31.0),
            tr("Ouça offline e comece mais rápido as faixas já tocadas"),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        draw_switch(p, Rect::from_center_size(Pos2::new(row.right() - 36.0, row.center().y), Vec2::new(38.0, 20.0)), enabled, accent, theme);
        if ui
            .interact(row, ui.scope_id().with("cache-enabled"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.draft.cache_enabled = !enabled;
        }

        let dim = if enabled { theme.text_dim } else { theme.text_faint };

        // Uso atual.
        let uy = row.bottom() + 20.0;
        let limit_mb = self.draft.cache_limit_mb.max(MIN_LIMIT_MB);
        let used = self.cache_usage;
        text(p, Pos2::new(body.left(), uy), tr("Em uso"), 10.5, Weight::Medium, theme.text_dim);
        text_right(
            p,
            Pos2::new(body.right(), uy),
            crate::tr_fmt!("{} de {}", "{} of {}", "{} de {}", format_bytes(used), format_limit(limit_mb)),
            10.5,
            Weight::Medium,
            theme.accent,
        );
        let bar = Rect::from_min_size(Pos2::new(body.left(), uy + 22.0), Vec2::new(w, 6.0));
        p.rect_filled(bar, CornerRadius::same(3), theme.panel_hi);
        let frac = (used as f64 / (limit_mb as f64 * 1024.0 * 1024.0)).clamp(0.0, 1.0) as f32;
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, 6.0)),
            CornerRadius::same(3),
            if frac > 0.92 { Color32::from_rgb(240, 150, 110) } else { accent },
        );

        // Limite.
        let ly = bar.bottom() + 26.0;
        text(p, Pos2::new(body.left(), ly), tr("Limite de espaço"), 10.5, Weight::Medium, dim);
        let mut x = body.left();
        let chip_y = ly + 22.0;
        for (mb, label) in PRESETS_MB {
            let tw = p.layout_no_wrap(label.to_string(), font(10.0, Weight::Medium), dim).size().x;
            let chip = Rect::from_min_size(Pos2::new(x, chip_y), Vec2::new(tw + 22.0, 28.0));
            let active = self.draft.cache_limit_mb == mb;
            p.rect(
                chip,
                CornerRadius::same(8),
                if active { alpha(accent, 40) } else { theme.panel_hi },
                Stroke::new(1.0, if active { alpha(accent, 140) } else { theme.border_soft }),
                StrokeKind::Inside,
            );
            ui::text_center(p, chip.center(), label, 10.0, Weight::Medium, if active { theme.text } else { dim });
            let resp = ui
                .interact(chip, ui.scope_id().with(("cache-preset", mb)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.cache_limit_mb = mb;
                let (v, gb) = if mb >= 1024 && mb % 1024 == 0 { (mb / 1024, true) } else { (mb, false) };
                self.cache_limit_text = v.to_string();
                self.cache_limit_gb = gb;
            }
            x += chip.width() + 8.0;
        }

        // Valor personalizado: número + unidade.
        let cy = chip_y + 44.0;
        text(p, Pos2::new(body.left(), cy + 6.0), tr("Personalizado"), 10.0, Weight::Regular, dim);
        let input = Rect::from_min_size(Pos2::new(body.left() + 100.0, cy), Vec2::new(90.0, 28.0));
        p.rect(input, CornerRadius::same(6), theme.panel, Stroke::new(1.0, theme.border), StrokeKind::Inside);
        let edit = egui::TextEdit::singleline(&mut self.cache_limit_text)
            .font(font(10.5, Weight::Regular))
            .text_color(theme.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(9, 6))
            // Preenche a caixa e centraliza o texto nela (senão o número fica
            // colado no topo do campo).
            .min_size(Vec2::new(0.0, input.height()))
            .align(egui::Align2::LEFT_CENTER);
        let resp = ui.put(input, edit);
        let mut changed = resp.changed();
        for (i, label) in ["MB", "GB"].into_iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(input.right() + 10.0 + i as f32 * 46.0, cy),
                Vec2::new(40.0, 28.0),
            );
            let active = self.cache_limit_gb == (i == 1);
            p.rect(
                r,
                CornerRadius::same(7),
                if active { alpha(accent, 40) } else { theme.panel_hi },
                Stroke::new(1.0, if active { alpha(accent, 140) } else { theme.border_soft }),
                StrokeKind::Inside,
            );
            ui::text_center(p, r.center(), label, 10.0, Weight::Medium, if active { theme.text } else { dim });
            if ui
                .interact(r, ui.scope_id().with(("cache-unit", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.cache_limit_gb = i == 1;
                changed = true;
            }
        }
        if changed {
            let raw = self.cache_limit_text.trim().replace(',', ".");
            if let Ok(v) = raw.parse::<f64>() {
                let mb = if self.cache_limit_gb { v * 1024.0 } else { v };
                if mb.is_finite() && mb > 0.0 {
                    self.draft.cache_limit_mb = (mb.round() as u64).max(MIN_LIMIT_MB);
                }
            }
        }

        // Remoção automática das mais antigas.
        let ey = cy + 46.0;
        let evict = self.draft.cache_evict_old;
        let erow = Rect::from_min_size(Pos2::new(body.left(), ey), Vec2::new(w, 56.0));
        p.rect(erow, CornerRadius::same(8), theme.panel_hi, Stroke::new(1.0, theme.border_soft), StrokeKind::Inside);
        text(p, Pos2::new(erow.left() + 16.0, erow.top() + 12.0), tr("Apagar músicas antigas"), 11.5, Weight::Medium, if enabled { theme.text } else { theme.text_dim });
        text(
            p,
            Pos2::new(erow.left() + 16.0, erow.top() + 31.0),
            if evict {
                tr("Ao encher, remove as menos ouvidas para abrir espaço")
            } else {
                tr("Ao encher, para de guardar faixas novas (nada é apagado)")
            },
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        draw_switch(p, Rect::from_center_size(Pos2::new(erow.right() - 36.0, erow.center().y), Vec2::new(38.0, 20.0)), evict, accent, theme);
        if ui
            .interact(erow, ui.scope_id().with("cache-evict"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.draft.cache_evict_old = !evict;
        }

        // Limpar agora.
        let by = erow.bottom() + 16.0;
        let btn = Rect::from_min_size(Pos2::new(body.left(), by), Vec2::new(150.0, 30.0));
        if ui::button(ui, btn, tr("Limpar cache agora"), ui::ButtonKind::Outline, theme).clicked() {
            self.clear_cache();
        }
        text(
            p,
            Pos2::new(btn.right() + 14.0, btn.center().y - 6.0),
            tr("Suas faixas offline ficam na página Offline"),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        let _ = icon;
        let _ = Icon::Folder;
    }
}

fn draw_switch(p: &egui::Painter, switch: Rect, on: bool, accent: Color32, theme: &Theme) {
    p.rect_filled(switch, CornerRadius::same(10), if on { accent } else { theme.border });
    let knob_x = if on { switch.right() - 10.0 } else { switch.left() + 10.0 };
    p.circle_filled(
        Pos2::new(knob_x, switch.center().y),
        7.0,
        if on { Color32::WHITE } else { theme.text_faint },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, size: u64) -> (PathBuf, u64) {
        (PathBuf::from(name), size)
    }

    #[test]
    fn remove_primeiro_o_menos_usado() {
        let files = vec![f("novo.m4a", 10), f("velho.m4a", 10), f("meio.m4a", 10)];
        let used = |p: &Path| match p.to_str().unwrap() {
            "velho.m4a" => 100u64,
            "meio.m4a" => 200,
            _ => 300,
        };
        let order = eviction_order(files, used, |_| false);
        let names: Vec<_> = order.iter().map(|(p, _)| p.to_str().unwrap()).collect();
        assert_eq!(names, ["velho.m4a", "meio.m4a", "novo.m4a"]);
    }

    #[test]
    fn arquivo_fora_do_indice_e_o_primeiro_a_sair() {
        let files = vec![f("indexado.m4a", 5), f("orfao.m4a", 5)];
        let used = |p: &Path| if p.to_str() == Some("indexado.m4a") { 50u64 } else { 0 };
        let order = eviction_order(files, used, |_| false);
        assert_eq!(order[0].0, PathBuf::from("orfao.m4a"));
    }

    #[test]
    fn faixa_protegida_nunca_e_candidata() {
        let files = vec![f("tocando.m4a", 99), f("outra.m4a", 1)];
        let order = eviction_order(files, |_| 0u64, |p| p.to_str() == Some("tocando.m4a"));
        assert_eq!(order, vec![f("outra.m4a", 1)]);
    }
}
