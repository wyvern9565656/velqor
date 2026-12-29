//! Biblioteca local, histórico, curtidas e abertura/fechamento dos ajustes.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn open_settings(&mut self) {
        self.draft = self.settings.clone();
        self.accent_hex = hex(self.draft.accent);
        self.bg_hex = hex(self.draft.background);
        self.glass_hex = self.draft.glass_color.map(hex).unwrap_or_default();
        self.text_hex = self.draft.text_color.map(hex).unwrap_or_default();
        self.add_folder.clear();
        self.add_folder_focus = false;
        self.refresh_counts();
        let mb = self.draft.cache_limit_mb;
        self.cache_limit_gb = mb >= 1024;
        self.cache_limit_text = if mb >= 1024 && mb % 1024 == 0 {
            (mb / 1024).to_string()
        } else if mb >= 1024 {
            format!("{:.1}", mb as f64 / 1024.0)
        } else {
            mb.to_string()
        };
        self.cache_usage = crate::cache::usage_bytes();
        self.settings_open = true;
    }

    pub(super) fn close_settings(&mut self, save: bool) {
        if save {
            let changed_dirs = self.draft.scan_dirs != self.settings.scan_dirs;
            self.draft.volume = self.volume;
            self.draft.theme_version = THEME_VERSION;
            self.settings = self.draft.clone();
            if let Some(a) = &self.audio {
                a.set_eq(&self.settings);
                a.set_speed(self.settings.playback_speed);
            }
            save_settings(&self.settings);
            self.draft.cache_limit_mb = self.draft.cache_limit_mb.max(crate::cache::MIN_LIMIT_MB);
            self.settings.cache_limit_mb = self.draft.cache_limit_mb;
            if self.settings.cache_enabled {
                self.maintain_cache(None);
            } else {
                // Desligado: as faixas guardadas deixam de ser mantidas.
                self.cache_startup();
            }
            if changed_dirs {
                self.watch_library();
                self.reload_library();
            }
            self.set_status(tr("Ajustes salvos"));
        } else {
            if let Some(a) = &self.audio {
                a.volume(self.settings.volume);
                a.set_eq(&self.settings);
                a.set_speed(self.settings.playback_speed);
            }
            self.volume = self.settings.volume;
            crate::i18n::set_lang(crate::i18n::Lang::from_code(&self.settings.language));
            self.set_status(tr("Alterações descartadas"));
        }
        self.settings_open = false;
        self.add_folder_focus = false;
    }

    pub(super) fn refresh_counts(&mut self) {
        let dirs = self.draft.scan_dirs.clone();
        // Mantém os números antigos (ou zero) até a contagem nova chegar.
        self.folder_counts.resize(dirs.len(), 0);
        let (tx, rx) = channel();
        self.counts_rx = Some(rx);
        std::thread::spawn(move || {
            let counts: Vec<usize> = dirs.iter().map(|d| library::count_audio_files(d)).collect();
            let _ = tx.send(counts);
        });
    }

    pub(super) fn poll_library(&mut self) {
        if let Some(rx) = &self.counts_rx {
            match rx.try_recv() {
                Ok(counts) => {
                    // Descarta resposta velha se a lista de pastas mudou no meio.
                    if counts.len() == self.draft.scan_dirs.len() {
                        self.folder_counts = counts;
                    }
                    self.counts_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => self.counts_rx = None,
            }
        }
        if let Some(rx) = &self.library_rx {
            match rx.try_recv() {
                Ok(tracks) => {
                    self.library_rx = None;
                    self.apply_library(tracks);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => self.library_rx = None,
            }
        }
    }

    pub(super) fn add_folder_path(&mut self, raw: &str) {
        let raw = raw.trim();
        let mut path = PathBuf::from(raw);
        if let Some(rest) = raw.strip_prefix("~/") {
            if let Some(home) = dirs::home_dir() {
                path = home.join(rest);
            }
        }
        if path.as_os_str().is_empty() {
            return;
        }
        if !path.is_dir() {
            self.set_status(tr("Pasta não encontrada"));
            return;
        }
        if self.draft.scan_dirs.iter().any(|d| d == &path) {
            self.set_status(tr("Essa pasta já está na biblioteca"));
            return;
        }
        self.draft.scan_dirs.push(path);
        self.refresh_counts();
        self.add_folder.clear();
        self.add_folder_focus = false;
        self.set_status(tr("Pasta adicionada"));
    }

    /// Relê as pastas em segundo plano; o resultado entra em `apply_library`.
    pub(super) fn reload_library(&mut self) {
        let dirs = self.settings.scan_dirs.clone();
        let (tx, rx) = channel();
        // Um pedido novo substitui o anterior (o receptor antigo é descartado).
        self.library_rx = Some(rx);
        std::thread::spawn(move || {
            // A varredura incremental roda aqui: só relê tags do que mudou.
            let _ = tx.send(crate::index::sync(&dirs));
        });
    }

    /// Instala a biblioteca recém-lida sem mexer no que está tocando: antes a
    /// releitura zerava a posição e recarregava a faixa, então qualquer
    /// mudança na pasta reiniciava a música.
    pub(super) fn apply_library(&mut self, mut tracks: Vec<Track>) {
        if tracks.is_empty() {
            tracks = Track::demo();
        }
        self.recent_added = newest_tracks(&tracks, 8);
        self.library_tracks = tracks;
        // Na primeira execução a fila ainda é a de demonstração.
        let demo = self.tracks.first().is_some_and(|t| t.id.starts_with("demo"));
        if self.page == Page::Local || (demo && !self.playback.playing) {
            let current_id = self.current().map(|t| t.id.clone());
            self.tracks = self.library_tracks.clone();
            let found = current_id.and_then(|id| self.tracks.iter().position(|t| t.id == id));
            match found {
                Some(pos) => self.selected = pos,
                None if self.selected >= self.tracks.len() => self.selected = 0,
                None => {}
            }
            if demo {
                self.playback.track = self.tracks.get(self.selected).cloned();
            }
        }
    }

    pub(super) fn library_stats(&self) -> String {
        let mut albums: Vec<&str> = self
            .library_tracks
            .iter()
            .map(|t| t.album.as_str())
            .filter(|a| !a.is_empty())
            .collect();
        albums.sort_unstable();
        albums.dedup();
        let mut artists: Vec<&str> = self
            .library_tracks
            .iter()
            .map(|t| t.artist.as_str())
            .filter(|a| !a.is_empty())
            .collect();
        artists.sort_unstable();
        artists.dedup();
        crate::tr_fmt!(
            "{} faixas · {} álbuns · {} artistas", "{} tracks · {} albums · {} artists", "{} pistas · {} álbumes · {} artistas",
            self.library_tracks.len(),
            albums.len(),
            artists.len()
        )
    }

    /// Grava a faixa atual no histórico local (usado pelo Histórico do app).
    pub(super) fn record_history(&mut self) {
        let Some(track) = self.current().cloned() else {
            return;
        };
        self.local_history.retain(|t| t.id != track.id);
        self.local_history.insert(0, track);
        self.local_history.truncate(100);
        save_history(&self.local_history);
        self.refresh_history();
    }

    pub(super) fn refresh_history(&mut self) {
        let mut merged = self.local_history.clone();
        for track in &self.remote_history {
            if !merged.iter().any(|t| t.id == track.id) {
                merged.push(track.clone());
            }
        }
        self.history_tracks = merged;
    }

    pub(super) fn is_liked(&self, id: &str) -> bool {
        self.settings.liked.iter().any(|liked| liked == id)
            || self.remote_liked.iter().any(|track| track.id == id)
    }

    /// Curtidas do app (locais e do YouTube) + as curtidas da conta, sem
    /// duplicar. É o que a página Curtidas mostra.
    pub(super) fn refresh_liked(&mut self) {
        let mut list: Vec<Track> = Vec::new();
        for track in self.library_tracks.iter().chain(self.recent_added.iter()) {
            if self.is_liked(&track.id) && !list.iter().any(|t| t.id == track.id) {
                list.push(track.clone());
            }
        }
        if let Some(track) = self.playback.track.clone() {
            if self.is_liked(&track.id) && !list.iter().any(|t| t.id == track.id) {
                list.push(track);
            }
        }
        for track in &self.remote_liked {
            if !list.iter().any(|t| t.id == track.id) {
                list.push(track.clone());
            }
        }
        self.liked_tracks = list;
    }

    pub(super) fn toggle_like(&mut self) {
        let Some(track) = self.current().cloned() else {
            self.set_status(tr("Nada tocando para curtir"));
            return;
        };
        self.toggle_like_track(track);
    }

    /// Curte/descurte qualquer faixa (o coração das listas usa esta).
    pub(crate) fn toggle_like_track(&mut self, track: Track) {
        let was_liked = self.is_liked(&track.id);
        let liked = !was_liked;
        // Aplica na hora para a interface responder, e só depois fala com a conta.
        self.remote_liked.retain(|t| t.id != track.id);
        if liked {
            self.remote_liked.insert(0, track.clone());
        }
        // Uma faixa do YouTube não fica guardada só no app: quem manda é a conta,
        // senão a curtida some no próximo "LoadLiked" (era o bug de fechar e sumir).
        if let Some(video_id) = track.video_id.clone() {
            if let Some(pos) = self.settings.liked.iter().position(|id| *id == track.id) {
                self.settings.liked.remove(pos);
                save_settings(&self.settings);
            }
            self.yt.send(YtCommand::Rate { video_id, liked });
            self.set_status(if liked {
                tr("Curtindo no YouTube Music…")
            } else {
                tr("Removendo a curtida no YouTube Music…")
            });
        } else {
            if let Some(pos) = self.settings.liked.iter().position(|id| *id == track.id) {
                self.settings.liked.remove(pos);
            }
            if liked {
                self.settings.liked.push(track.id.clone());
            }
            save_settings(&self.settings);
            self.set_status(if liked {
                tr("Adicionada às músicas curtidas")
            } else {
                tr("Removida das músicas curtidas")
            });
        }
        self.refresh_liked();
        if self.page == Page::Liked {
            // A lista mudou de tamanho: mantém o índice apontando para a faixa que
            // está tocando, senão "próxima" pularia ou repetiria uma música.
            self.tracks = self.liked_tracks.clone();
            let playing = self.playback.track.as_ref().map(|t| t.id.clone());
            if let Some(pos) = playing.and_then(|id| self.tracks.iter().position(|t| t.id == id)) {
                self.selected = pos;
            } else if self.selected >= self.tracks.len() {
                self.selected = self.tracks.len().saturating_sub(1);
            }
        }
    }
}
