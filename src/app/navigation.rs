//! Navegação entre páginas, abertura de artista/álbum/playlist e envio de busca.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn load_page(&mut self, page: Page) {
        self.yt_error = None;
        self.yt_loading = false;
        match page {
            Page::Local => {
                self.tracks = self.library_tracks.clone();
            }
            Page::Offline => {
                self.cache_usage = crate::cache::usage_bytes();
                self.tracks = self.offline_tracks();
            }
            Page::Stats => {}
            Page::Home => {
                self.tracks = self.home_tracks.clone();
                if self.home_tracks.is_empty() {
                    if self.yt_connected == Some(true) {
                        self.yt_loading = true;
                        self.yt.send(YtCommand::LoadHome);
                    } else if self.yt_connected == Some(false) {
                        self.connect_open = true;
                    }
                }
            }
            Page::Liked => {
                self.refresh_liked();
                self.tracks = self.liked_tracks.clone();
                // A conta é a dona das curtidas: recarrega sempre que a página abre,
                // senão uma curtida dada no celular nunca apareceria aqui.
                if self.yt_connected == Some(true) {
                    self.yt.send(YtCommand::LoadLiked);
                } else if self.yt_connected == Some(false) {
                    self.connect_open = true;
                }
            }
            Page::History => {
                self.tracks = self.history_tracks.clone();
                if self.remote_history.is_empty() {
                    if self.yt_connected == Some(true) {
                        self.yt_loading = true;
                        self.yt.send(YtCommand::LoadHistory);
                    } else if self.yt_connected == Some(false) && self.local_history.is_empty() {
                        self.connect_open = true;
                    }
                }
            }
            Page::Search => {
                self.tracks = self.search_tracks.clone();
                self.search_focus = true;
            }
            Page::Artist | Page::Album | Page::Playlist | Page::Playlists | Page::UserPlaylist => {}
        }
    }

    /// Abre o perfil de um artista do YouTube Music.
    pub(super) fn remember_back_page(&mut self) {
        if !matches!(self.page, Page::Artist | Page::Album | Page::Playlist | Page::UserPlaylist) {
            self.back_page = self.page;
        }
    }

    pub(crate) fn open_artist(&mut self, id: String) {
        self.remember_back_page();
        self.artist_view = LoadState::Loading;
        self.page = Page::Artist;
        self.tracks.clear();
        self.yt_error = None;
        self.yt_loading = true;
        self.yt.send(YtCommand::Artist(id));
    }

    /// Abre o perfil do artista da faixa. Sem `artist_id` (arquivos locais,
    /// histórico antigo) procura o nome no YouTube Music e abre o primeiro
    /// resultado.
    pub(crate) fn open_artist_of(&mut self, track: &Track) {
        if let Some(id) = track.artist_id.clone() {
            self.open_artist(id);
            return;
        }
        let name = track.artist.split(',').next().unwrap_or("").trim().to_string();
        if name.is_empty() {
            self.set_status(tr("Esta faixa não tem artista"));
            return;
        }
        self.pending_artist = Some(name.clone());
        self.yt_loading = true;
        self.yt.send(YtCommand::Search(name));
        self.set_status(tr("Procurando o artista…"));
    }

    /// Abre o álbum da faixa: a página do álbum no YouTube Music, ou, para
    /// arquivos locais, a biblioteca filtrada pelo álbum.
    pub(crate) fn open_album_of(&mut self, track: &Track) {
        if let Some(id) = track.album_id.clone() {
            self.open_album(id);
            return;
        }
        if track.source == TrackSource::Local && !track.album.is_empty() {
            self.set_page(Page::Local);
            self.search = track.album.clone();
            return;
        }
        self.submit_search(format!("{} {}", track.title, track.artist));
    }

    pub(crate) fn open_album(&mut self, id: String) {
        self.remember_back_page();
        self.album_view = LoadState::Loading;
        self.page = Page::Album;
        self.tracks.clear();
        self.yt_error = None;
        self.yt_loading = true;
        self.yt.send(YtCommand::Album(id));
    }

    pub(super) fn open_playlist(&mut self, id: String) {
        self.remember_back_page();
        self.playlist_view = LoadState::Loading;
        self.page = Page::Playlist;
        self.tracks.clear();
        self.yt_error = None;
        self.yt_loading = true;
        self.yt.send(YtCommand::Playlist(id));
    }

    pub(crate) fn set_page(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        if (page == Page::Local) != (self.page == Page::Local) {
            self.search.clear();
        }
        self.page = page;
        self.load_page(page);
    }

    pub(super) fn filtered(&self) -> Vec<usize> {
        if self.page != Page::Local {
            return (0..self.tracks.len()).collect();
        }
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            return (0..self.tracks.len()).collect();
        }
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.title.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Fecha o dropdown da busca e limpa o que ele mostrava.
    pub(super) fn close_suggestions(&mut self) {
        self.suggest_open = false;
        self.suggest_terms.clear();
        self.suggest_artists.clear();
        self.suggest_tracks.clear();
        self.suggest_albums.clear();
    }

    /// Busca contextual: em Curtidas pesquisa só nas curtidas; em Offline
    /// pesquisa só nas faixas baixadas; em qualquer outra página faz a busca
    /// normal (biblioteca + YouTube Music).
    pub(super) fn submit_search(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }
        if matches!(self.page, Page::Liked | Page::Offline) {
            self.search_local_query(&query);
            return;
        }
        self.search = query.clone();
        self.settings.recent_searches.retain(|r| r != &query);
        self.settings.recent_searches.insert(0, query.clone());
        self.settings.recent_searches.truncate(8);
        save_settings(&self.settings);
        self.close_suggestions();
        self.suggest_sent = Some(query.clone());
        self.page = Page::Search;
        self.search_tracks.clear();
        self.tracks.clear();
        self.yt_error = None;
        self.yt_loading = true;
        self.search_started = Some(std::time::Instant::now());
        self.yt.send(YtCommand::Search(query));
    }

    /// Filtra a lista de faixas do contexto atual (Curtidas ou Offline) pelo
    /// termo de busca, sem sair da página.
    fn search_local_query(&mut self, query: &str) {
        let q = query.to_lowercase();
        let list: Vec<Track> = match self.page {
            Page::Liked => self.liked_tracks.iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&q)
                        || t.artist.to_lowercase().contains(&q)
                        || t.album.to_lowercase().contains(&q)
                })
                .cloned()
                .collect(),
            Page::Offline => self.offline_tracks().iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&q)
                        || t.artist.to_lowercase().contains(&q)
                        || t.album.to_lowercase().contains(&q)
                })
                .cloned()
                .collect(),
            Page::History => self.history_tracks.iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&q)
                        || t.artist.to_lowercase().contains(&q)
                        || t.album.to_lowercase().contains(&q)
                })
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        let n = list.len();
        self.search = query.to_string();
        self.tracks = list;
        self.selected = 0;
        self.close_suggestions();
        self.set_status(crate::tr_fmt!(
            "{} resultado(s) para “{}”",
            "{} result(s) for “{}”",
            "{} resultado(s) para “{}”",
            n,
            query
        ));
    }
}
