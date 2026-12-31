//! Eventos vindos do YouTube Music (`poll_yt`), login e listas remotas.

use crate::i18n::tr;
use super::*;
use super::lifecycle;

impl VelqorApp {

    pub(super) fn start_google_login(&mut self) {
        if self.login_pending {
            self.set_status(tr("Login do Google já está aberto"));
            return;
        }
        let helper = std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name("velqor-login"));
        let Some(helper) = helper else {
            log_warn!("não consegui localizar o executável atual para abrir o login");
            self.yt_error = Some(tr("Não foi possível localizar o login do Google.").into());
            return;
        };
        if !helper.exists() {
            log_warn!("componente de login ausente em {}", helper.display());
            self.yt_error = Some(crate::tr_fmt!(
                "Componente de login não encontrado: {}", "Sign-in component not found: {}", "Componente de inicio de sesión no encontrado: {}",
                helper.display()
            ));
            return;
        }
        let output = crate::storage::config_dir().join("youtube-login-cookies.txt");
        let _ = std::fs::remove_file(&output);
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("velqor")
            .join("webview");
        let _ = std::fs::create_dir_all(&data_dir);
        let tx = self.login_tx.clone();
        let output_clone = output.clone();
        self.login_pending = true;
        self.cookie_auto_msg = Some(tr("Abrindo janela de login do Google…").into());
        self.yt_error = None;
        self.set_status(tr("Abrindo login do Google…"));
        log_info!("abrindo login do Google ({})", helper.display());
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let mut child = std::process::Command::new(&helper)
                    .arg("--output")
                    .arg(&output_clone)
                    .arg("--data-dir")
                    .arg(&data_dir)
                    .spawn()
                    .map_err(|e| crate::tr_fmt!("Não foi possível abrir o login do Google: {e}", "Couldn't open Google sign-in: {e}", "No se pudo abrir el inicio de sesión de Google: {e}"))?;
                let status = child
                    .wait()
                    .map_err(|e| crate::tr_fmt!("Falha ao aguardar o login do Google: {e}", "Failed while waiting for Google sign-in: {e}", "Error al esperar el inicio de sesión de Google: {e}"))?;
                if !status.success() && !output_clone.exists() {
                    return Err(tr("Login do Google cancelado ou falhou.").into());
                }
                let cookies = std::fs::read_to_string(&output_clone)
                    .map_err(|_| tr("Nenhum cookie foi capturado do login do Google.").to_string())?;
                if cookies.trim().is_empty() {
                    return Err(tr("Nenhum cookie foi capturado do login do Google.").into());
                }
                Ok(cookies)
            })();
            let _ = tx.send(result);
        });
    }

    pub(super) fn set_remote_tracks(&mut self, page: Page, tracks: Vec<Track>) {
        match page {
            Page::Home => {
                self.home_tracks = tracks;
                self.yt_loading = false;
                // Não troca a fila embaixo do player.
                if self.page == Page::Home && !self.playback.playing {
                    self.tracks = self.home_tracks.clone();
                }
                return;
            }
            Page::Liked => self.liked_tracks = tracks.clone(),
            Page::History => {
                self.remote_history = tracks;
                self.refresh_history();
                self.yt_loading = false;
                // Evita trocar as faixas embaixo do player enquanto toca.
                if self.page == Page::History && !self.playback.playing {
                    self.tracks = self.history_tracks.clone();
                }
                return;
            }
            Page::Search => self.search_tracks = tracks.clone(),
            Page::Local | Page::Artist | Page::Album | Page::Playlist | Page::Playlists
            | Page::UserPlaylist | Page::Offline | Page::Stats => {}
        }
        if self.page == page {
            self.tracks = tracks;
            self.yt_loading = false;
        }
    }

    pub(super) fn poll_yt(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        while let Some(event) = self.yt.try_recv() {
            events.push(event);
        }
        if events.len() > 64 {
            log_debug!("drenando {} eventos do YouTube neste quadro", events.len());
        }
        for event in events {
            crate::logger::heartbeat();
            match event {
                YtEvent::AuthStatus(ok) => {
                    log_info!("conta do YouTube Music: {}", if ok { "conectada" } else { "sem sessão" });
                    self.yt_connected = Some(ok);
                    if ok && self.page != Page::Local {
                        self.load_page(self.page);
                    }
                    if ok && !std::mem::replace(&mut self.home_refreshed, true) {
                        // Com o "Início" vazio, `load_page` já pediu.
                        if self.page != Page::Home || !self.home_tracks.is_empty() {
                            self.yt.send(YtCommand::LoadHome);
                        }
                    }
                    // Curtidas que a versão antiga guardou só no app: manda uma vez
                    // para a conta, que passa a ser a dona delas.
                    if ok && !self.settings.liked_migrated {
                        let pending: Vec<String> = self
                            .settings
                            .liked
                            .iter()
                            .filter(|id| id.starts_with("yt-"))
                            .cloned()
                            .collect();
                        for id in &pending {
                            if let Some(video_id) = id.strip_prefix("yt-") {
                                self.yt.send(YtCommand::Rate {
                                    video_id: video_id.to_string(),
                                    liked: true,
                                });
                            }
                        }
                        self.settings.liked.retain(|id| !pending.contains(id));
                        self.settings.liked_migrated = true;
                        save_settings(&self.settings);
                        if !pending.is_empty() {
                            self.set_status(tr("Curtidas antigas enviadas para o YouTube Music"));
                        }
                    }
                }
                YtEvent::AuthResult(Ok(())) => {
                    log_info!("login do YouTube Music concluído");
                    self.yt_connected = Some(true);
                    self.connect_open = false;
                    self.cookie_input.clear();
                    self.cookie_auto_msg = None;
                    self.yt_error = None;
                    self.set_status(tr("YouTube Music conectado"));
                    if self.page != Page::Local {
                        self.load_page(self.page);
                    }
                }
                YtEvent::AuthResult(Err(err)) => {
                    log_warn!("falha ao conectar no YouTube Music: {err}");
                    self.yt_connected = Some(false);
                    self.yt_error = Some(err);
                    self.yt_loading = false;
                }
                YtEvent::Search(results) if self.pending_artist.is_some() => {
                    let name = self.pending_artist.take().unwrap_or_default();
                    self.yt_loading = false;
                    let pick = results
                        .artists
                        .iter()
                        .find(|a| a.name.eq_ignore_ascii_case(&name))
                        .or_else(|| results.artists.first())
                        .map(|a| a.id.clone());
                    match pick {
                        Some(id) => self.open_artist(id),
                        None => self.set_status(tr("Artista não encontrado no YouTube Music")),
                    }
                }
                YtEvent::Search(results) => {
                    self.search_started = None;
                    self.search_results = results;
                    self.search_tracks = self.search_results.tracks.clone();
                    if self.page == Page::Search {
                        self.tracks = self.search_tracks.clone();
                    }
                    self.yt_loading = false;
                }
                YtEvent::Artist(result) => {
                    self.yt_loading = false;
                    match result {
                        Ok(view) => {
                            if self.page == Page::Artist {
                                self.tracks = view.top_tracks.clone();
                            }
                            self.artist_view = LoadState::Ready(view);
                        }
                        Err(err) => {
                            log_warn!("falha ao carregar artista: {err}");
                            self.yt_error = Some(err.clone());
                            self.artist_view = LoadState::Failed(err);
                        }
                    }
                }
                YtEvent::Album(result) => {
                    self.yt_loading = false;
                    match result {
                        Ok(view) => {
                            if self.page == Page::Album {
                                self.tracks = view.tracks.clone();
                            }
                            self.album_view = LoadState::Ready(view);
                        }
                        Err(err) => {
                            log_warn!("falha ao carregar álbum: {err}");
                            self.yt_error = Some(err.clone());
                            self.album_view = LoadState::Failed(err);
                        }
                    }
                }
                YtEvent::Playlist(result) => {
                    self.yt_loading = false;
                    match result {
                        Ok(view) => {
                            if self.page == Page::Playlist {
                                self.tracks = view.tracks.clone();
                            }
                            self.playlist_view = LoadState::Ready(view);
                        }
                        Err(err) => {
                            log_warn!("falha ao carregar playlist: {err}");
                            self.yt_error = Some(err.clone());
                            self.playlist_view = LoadState::Failed(err);
                        }
                    }
                }
                YtEvent::ArtistRadio(result) => match result {
                    Ok(tracks) if !tracks.is_empty() => {
                        self.play_queue(tracks, 0, self.page);
                        self.set_status(tr("Rádio do artista iniciada"));
                    }
                    Ok(_) => {
                        self.set_status(tr("O YouTube não retornou faixas para esta rádio"));
                    }
                    Err(err) => {
                        self.yt_error = Some(err.clone());
                        self.set_status(err);
                    }
                },
                YtEvent::Suggestions { query, terms } => {
                    if self.search.trim() == query.trim() {
                        self.suggest_terms = terms;
                    }
                }
                YtEvent::QuickResults {
                    query,
                    tracks,
                    artists,
                    albums,
                } => {
                    if self.search.trim() == query.trim() {
                        self.suggest_tracks = tracks;
                        self.suggest_artists = artists;
                        self.suggest_albums = albums;
                    }
                }
                YtEvent::ArtistSuggestions { query, artists } => {
                    if self.search.trim() == query.trim() {
                        self.suggest_artists = artists;
                    }
                }
                YtEvent::Home(tracks) => {
                    lifecycle::save_home(&tracks);
                    self.set_remote_tracks(Page::Home, tracks)
                }
                YtEvent::Liked(tracks) => {
                    self.remote_liked = tracks;
                    crate::storage::save_liked_tracks(&self.remote_liked);
                    self.refresh_liked();
                    if self.page == Page::Liked {
                        self.tracks = self.liked_tracks.clone();
                    }
                    self.yt_loading = false;
                }
                YtEvent::Rated { liked, result } => match result {
                    Ok(()) => {
                        crate::storage::save_liked_tracks(&self.remote_liked);
                        self.refresh_liked();
                        if self.page == Page::Liked {
                            self.tracks = self.liked_tracks.clone();
                        }
                        self.set_status(if liked {
                            tr("Curtida salva na sua conta")
                        } else {
                            tr("Curtida removida da sua conta")
                        });
                    }
                    Err(err) => {
                        self.set_status(err);
                        if self.yt_connected == Some(true) {
                            self.yt.send(YtCommand::LoadLiked);
                        }
                    }
                },
                YtEvent::CollectionSaved {
                    playlist_id,
                    saved,
                    result,
                } => match result {
                    Ok(()) => self.set_status(if saved {
                        tr("Salvo na sua biblioteca")
                    } else {
                        tr("Removido da sua biblioteca")
                    }),
                    Err(err) => {
                        if saved {
                            self.settings
                                .saved_collections
                                .retain(|id| *id != playlist_id);
                        } else {
                            self.settings.saved_collections.push(playlist_id);
                        }
                        crate::storage::save_settings(&self.settings);
                        self.set_status(err);
                    }
                },
                YtEvent::ArtistFollowed {
                    channel_id,
                    follow,
                    result,
                } => match result {
                    Ok(()) => self.set_status(if follow {
                        tr("Seguindo artista na sua conta")
                    } else {
                        tr("Deixou de seguir o artista")
                    }),
                    Err(err) => {
                        if follow {
                            self.settings
                                .followed_artists
                                .retain(|id| *id != channel_id);
                        } else {
                            self.settings.followed_artists.push(channel_id);
                        }
                        crate::storage::save_settings(&self.settings);
                        self.set_status(err);
                    }
                },
                YtEvent::Lyrics { id, body, error } => {
                    let current = self
                        .current()
                        .and_then(|t| t.video_id.clone())
                        .unwrap_or_default();
                    if current == id && !self.synced_lyrics {
                        self.lyrics = match (body, error) {
                            (Some(body), _) => LoadState::Ready(body),
                            (None, Some(err)) => LoadState::Failed(err),
                            (None, None) => LoadState::Failed(tr("Letra indisponível").into()),
                        };
                    }
                }
                YtEvent::SyncedLyrics { track_id, body, lrc_duration } => {
                    let is_current = self.current().map(|t| t.id.as_str()) == Some(track_id.as_str());
                    if let (true, Some(body)) = (is_current, body) {
                        if crate::lyrics::ParsedLyrics::parse(&body).timed {
                            self.lyrics = LoadState::Ready(body);
                            self.synced_lyrics = true;
                            let own = self.current().map(|t| t.duration).unwrap_or(0.0);
                            self.lyric_mismatch = lrc_duration
                                .filter(|d| own > 0.0 && (*d - own).abs() > 2.0)
                                .map(|d| d - own);
                            self.dock_lyric_last = None;
                            self.imm_lyric_last = None;
                        }
                    }
                }
                YtEvent::Comments { id, items, error } => {
                    let current = self
                        .current()
                        .and_then(|t| t.video_id.clone())
                        .unwrap_or_default();
                    if current == id {
                        self.comments = match error {
                            Some(err) => LoadState::Failed(err),
                            None if items.is_empty() => {
                                LoadState::Failed(tr("Nenhum comentário nesta faixa").into())
                            }
                            None => LoadState::Ready(items),
                        };
                    }
                }
                YtEvent::History(tracks) => self.set_remote_tracks(Page::History, tracks),
                YtEvent::StreamDuration { id, secs } => self.set_track_duration(&id, secs),
                YtEvent::StreamPartial {
                    id,
                    part,
                    final_path,
                } => {
                    if self.stream_pending.as_deref() == Some(id.as_str()) {
                        self.stream_pending = None;
                    }
                    if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
                        log_info!("parcial de '{}' disponível; iniciando reprodução", id);
                        self.loaded_track = Some(id.clone());
                        let started = if let Some(audio) = &mut self.audio {
                            if audio.load_stream(&part, &final_path) {
                                audio.volume(self.volume);
                                audio.set_speed(self.settings.playback_speed);
                                if self.playback.playing {
                                    audio.play();
                                } else {
                                    audio.pause();
                                }
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if started {
                            self.streaming_track = Some(id);
                            self.set_status(tr("Reproduzindo do YouTube"));
                        } else {
                            log_warn!("não consegui iniciar o parcial de '{}'", id);
                            self.streaming_track = None;
                            self.loaded_track = None;
                            let err = tr("Não consegui iniciar o áudio do YouTube").to_string();
                            self.yt_error = Some(err.clone());
                            self.set_status(err);
                        }
                    }
                }
                YtEvent::StreamReady { id, path, result } => {
                    if self.stream_pending.as_deref() == Some(id.as_str()) {
                        self.stream_pending = None;
                    }
                    match result {
                        Ok(()) if !path.exists() => {
                            self.playback.playing = false;
                            self.streaming_track = None;
                            let err =
                                tr("O áudio baixou, mas o arquivo não foi encontrado.").to_string();
                            self.yt_error = Some(err.clone());
                            self.set_status(err);
                        }
                        Ok(()) => {
                            log_info!("stream de '{}' pronto em {}", id, path.display());
                            self.cache_on_ready(&id, &path);
                            // Áudio completo: o tempo real vem do arquivo, não do
                            // palpite de 3 minutos.
                            if let Some(d) = crate::library::probe_duration(&path) {
                                self.set_track_duration(&id, d);
                            }
                            // Download pedido pelo menu de contexto: cópia fora
                            // da thread da interface, como no menu de contexto.
                            let pending_match = self
                                .pending_download
                                .as_ref()
                                .map(|(track, _)| track.id == id)
                                .unwrap_or(false);
                            if pending_match {
                                if let Some((_, dest)) = self.pending_download.take() {
                                    let (tx, rx) = std::sync::mpsc::channel();
                                    self.copy_rx = Some(rx);
                                    self.copy_reload = true;
                                    self.set_status(tr("Copiando faixa…"));
                                    let source = path.clone();
                                    std::thread::spawn(move || {
                                        let started = std::time::Instant::now();
                                        let result = match std::fs::copy(&source, &dest) {
                                            Ok(_) => Ok(crate::tr_fmt!(
                                                "Baixado em {}", "Downloaded to {}", "Descargado en {}",
                                                dest.display()
                                            )),
                                            Err(err) => Err(crate::tr_fmt!(
                                                "Falha ao salvar o download: {err}",
                                                "Failed to save the download: {err}",
                                                "Error al guardar la descarga: {err}"
                                            )),
                                        };
                                        crate::log_info!(
                                            "cópia do download de '{}' terminou em {} ms (ok: {})",
                                            source.display(),
                                            started.elapsed().as_millis(),
                                            result.is_ok()
                                        );
                                        let _ = tx.send(result);
                                    });
                                }
                            }
                            if self.streaming_track.as_deref() == Some(id.as_str()) {
                                self.streaming_track = None;
                                if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
                                    self.set_status(tr("Reproduzindo do YouTube"));
                                }
                            } else if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
                                self.loaded_track = None;
                                self.ensure_loaded();
                                if self.playback.playing {
                                    if let Some(audio) = &self.audio {
                                        audio.play();
                                    }
                                }
                                self.set_status(tr("Reproduzindo do YouTube"));
                            }
                        }
                        Err(err) => {
                            log_warn!("falha no stream de '{}': {err}", id);
                            if self
                                .pending_download
                                .as_ref()
                                .map(|(track, _)| track.id == id)
                                .unwrap_or(false)
                            {
                                self.pending_download = None;
                                self.set_status(crate::tr_fmt!("Falha no download: {err}", "Download failed: {err}", "Error en la descarga: {err}"));
                            }
                            // Só interrompe a reprodução se a falha for da faixa atual.
                            let is_current =
                                self.current().map(|t| t.id.as_str()) == Some(id.as_str());
                            if is_current {
                                self.playback.playing = false;
                                self.streaming_track = None;
                                self.loaded_track = None;
                                self.yt_error = Some(err.clone());
                                self.set_status(err);
                            }
                        }
                    }
                }
                YtEvent::ArtistImage { id, url } => self.on_artist_image(id, url),
                YtEvent::StreamCancelled { id } => {
                    if self.stream_pending.as_deref() == Some(id.as_str()) {
                        self.stream_pending = None;
                    }
                    if self.streaming_track.as_deref() == Some(id.as_str()) {
                        self.streaming_track = None;
                    }
                }
                YtEvent::CoverReady { id, bytes } => {
                    let _ = self.cover_jobs.send(CoverJob::Bytes { id, bytes });
                }
                YtEvent::CoverFailed { id, .. } => {
                    log_debug!("capa '{}' falhou (tentativa {})", id, self.cover_retries.get(&id).map(|n| n + 1).unwrap_or(1));
                    self.cover_pending.remove(&id);
                    let attempts = self.cover_retries.get(&id).copied().unwrap_or(1);
                    if attempts >= 6 {
                        // Só desiste depois de várias tentativas espaçadas: com
                        // muitas capas em lote o CDN do YouTube costuma limitar
                        // as primeiras requisições e aceitar as seguintes.
                        self.cover_retries.remove(&id);
                        // Não desiste de vez: o CDN volta a responder depois.
                        self.cover_retry_at.insert(id.clone(), self.spec_time + 600.0);
                        self.cover_missing.insert(id);
                    } else {
                        self.cover_retry_at
                            .insert(id.clone(), self.spec_time + 2.5 * attempts as f64);
                    }
                }
                YtEvent::Error(err) => {
                    log_warn!("erro do serviço do YouTube: {err}");
                    self.search_started = None;
                    self.yt_error = Some(err.clone());
                    self.yt_loading = false;
                    self.set_status(err);
                }
            }
        }

        let mut login_results = Vec::new();
        while let Ok(result) = self.login_rx.try_recv() {
            login_results.push(result);
        }
        for result in login_results {
            self.login_pending = false;
            match result {
                Ok(cookies) => {
                    self.cookie_input = cookies;
                    self.cookie_auto_msg =
                        Some(tr("Login do Google concluído. Clique em Conectar.").into());
                    self.yt_error = None;
                    self.yt_loading = true;
                    self.yt.send(YtCommand::Connect(self.cookie_input.clone()));
                    self.set_status(tr("Login do Google concluído"));
                }
                Err(err) => {
                    log_warn!("login do Google falhou: {err}");
                    self.cookie_auto_msg = None;
                    self.yt_error = Some(err.clone());
                    self.set_status(err);
                }
            }
        }

        while let Ok(cover) = self.cover_rx.try_recv() {
            self.cover_backlog.push_back(cover);
        }
        // Decodificar e subir texturas em rajada congela a UI; instala no máximo
        // duas capas por frame e deixa o resto na fila.
        // Sem janela não há onde pôr texturas: o pedido fica marcado como
        // pendente (para não repetir) e é refeito quando a janela voltar.
        if self.headless {
            self.cover_backlog.clear();
        }
        for _ in 0..4 {
            let Some((id, bitmap)) = self.cover_backlog.pop_front() else {
                break;
            };
            if let Some(bitmap) = bitmap {
                self.install_cover(ctx, id, bitmap);
            } else {
                self.cover_pending.remove(&id);
                self.cover_missing.insert(id);
            }
        }

        if let Some(track) = self.current().cloned() {
            self.ensure_cover(&track);
        }
    }
}
