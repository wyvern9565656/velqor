use crate::i18n::tr;
use crate::model::{
    AlbumCard, AlbumView, ArtistCard, ArtistView, CommentView, PlaylistCard, PlaylistView,
    SearchResults, Track, TrackSource,
};
use rustypipe::client::RustyPipe;
use rustypipe::model::richtext::ToPlaintext;
use rustypipe::model::{
    AlbumItem, AlbumType, ArtistId, ArtistItem, MusicItem, MusicPlaylistItem, Thumbnail, TrackItem,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use tokio::sync::mpsc as tokio_mpsc;
use tokio::sync::watch;

#[derive(Debug)]
pub enum YtCommand {
    CheckAuth,
    Connect(String),
    Disconnect,
    Search(String),
    Suggest(String),
    SuggestArtists(String),
    /// Resultados rápidos (faixas, artistas, álbuns com capa) para o dropdown da busca.
    SuggestResults(String),
    Artist(String),
    Album(String),
    Playlist(String),
    ArtistRadio(String),
    /// Só a foto do artista (usada nas estatísticas).
    ArtistImage(String),
    /// Descobre a duração de faixas que vieram sem ela (ex.: "músicas populares"
    /// do perfil do artista). Cada resposta chega como `YtEvent::StreamDuration`.
    Durations(Vec<String>),
    LoadHome,
    LoadLiked,
    LoadHistory,
    Rate {
        video_id: String,
        liked: bool,
    },
    SaveCollection {
        playlist_id: String,
        saved: bool,
    },
    FollowArtist {
        channel_id: String,
        follow: bool,
    },
    Stream { video_id: String, path: PathBuf },
    CancelStream,
    Cover { id: String, url: String },
    Lyrics { video_id: String },
    /// Letra sincronizada (LRC) buscada no LRCLIB.
    SyncedLyrics {
        track_id: String,
        title: String,
        artist: String,
        album: String,
        duration: f64,
    },
    Comments { video_id: String },
}

#[derive(Debug)]
pub enum YtEvent {
    AuthStatus(bool),
    AuthResult(Result<(), String>),
    Search(SearchResults),
    Artist(Result<ArtistView, String>),
    Album(Result<AlbumView, String>),
    Playlist(Result<PlaylistView, String>),
    ArtistRadio(Result<Vec<Track>, String>),
    Suggestions {
        query: String,
        terms: Vec<String>,
    },
    QuickResults {
        query: String,
        tracks: Vec<Track>,
        artists: Vec<ArtistCard>,
        albums: Vec<AlbumCard>,
    },
    ArtistSuggestions {
        query: String,
        artists: Vec<ArtistCard>,
    },
    Home(Vec<Track>),
    Liked(Vec<Track>),
    History(Vec<Track>),
    Rated {
        liked: bool,
        result: Result<(), String>,
    },
    CollectionSaved {
        playlist_id: String,
        saved: bool,
        result: Result<(), String>,
    },
    ArtistFollowed {
        channel_id: String,
        follow: bool,
        result: Result<(), String>,
    },
    /// Duração real da faixa, vinda do player do YouTube assim que o stream começa.
    StreamDuration {
        id: String,
        secs: f64,
    },
    StreamPartial {
        id: String,
        part: PathBuf,
        final_path: PathBuf,
    },
    StreamReady {
        id: String,
        path: PathBuf,
        result: Result<(), String>,
    },
    StreamCancelled {
        id: String,
    },
    CoverReady {
        id: String,
        bytes: Vec<u8>,
    },
    CoverFailed {
        id: String,
    },
    Lyrics {
        id: String,
        body: Option<String>,
        error: Option<String>,
    },
    SyncedLyrics {
        track_id: String,
        body: Option<String>,
        /// Duração da versão a que a letra pertence (s), quando o LRCLIB informa.
        lrc_duration: Option<f64>,
    },
    Comments {
        id: String,
        items: Vec<CommentView>,
        error: Option<String>,
    },
    ArtistImage {
        id: String,
        url: Option<String>,
    },
    Error(String),
}

pub struct YtService {
    tx: tokio_mpsc::UnboundedSender<YtCommand>,
    rx: Receiver<YtEvent>,
}

impl YtService {
    pub fn new() -> Self {
        let (cmd_tx, mut cmd_rx) = tokio_mpsc::unbounded_channel::<YtCommand>();
        let (event_tx, event_rx) = channel::<YtEvent>();
        let events = event_tx.clone();
        let _ = std::thread::Builder::new()
            .name("velqor-youtube".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        let _ = events.send(YtEvent::Error(crate::tr_fmt!(
                            "Falha ao iniciar o serviço do YouTube: {err}", "Failed to start the YouTube service: {err}", "Error al iniciar el servicio de YouTube: {err}"
                        )));
                        return;
                    }
                };
                // `LocalSet`: as consultas rodam em paralelo na mesma thread, sem exigir
                // que o futuro de `handle` seja `Send`.
                let local = tokio::task::LocalSet::new();
                rt.block_on(local.run_until(async move {
                    cleanup_partials();
                    let storage = data_dir().join("rustypipe");
                    let _ = std::fs::create_dir_all(&storage);
                    secure_dir(&storage);
                    let rp = match RustyPipe::builder()
                        .storage_dir(&storage)
                        .lang(yt_lang())
                        .build() {
                        Ok(rp) => rp,
                        Err(err) => {
                            let _ = events.send(YtEvent::Error(crate::tr_fmt!(
                                "Falha ao iniciar o YouTube Music: {err}", "Failed to start YouTube Music: {err}", "Error al iniciar YouTube Music: {err}"
                            )));
                            return;
                        }
                    };
                    let (stream_tx, _) = watch::channel(0u64);
                    let mut stream_seq = 0u64;
                    let latest = std::sync::Arc::new(Latest::default());
                    while let Some(cmd) = cmd_rx.recv().await {
                        match cmd {
                            YtCommand::Stream { video_id, path } => {
                                stream_seq += 1;
                                let _ = stream_tx.send(stream_seq);
                                let mut cancel = stream_tx.subscribe();
                                let events = events.clone();
                                tokio::spawn(async move {
                                    if let Err(err) =
                                        stream_audio(&video_id, &path, &events, &mut cancel).await
                                    {
                                        let _ = events.send(YtEvent::StreamReady {
                                            id: format!("yt-{video_id}"),
                                            path,
                                            result: Err(err),
                                        });
                                    }
                                });
                            }
                            YtCommand::CancelStream => {
                                stream_seq += 1;
                                let _ = stream_tx.send(stream_seq);
                            }
                            other => match dispatch_of(&other) {
                                // Login, curtidas, seguir...: uma por vez, na ordem em que chegaram.
                                Dispatch::Serial => handle(other, &rp, &events).await,
                                // Respostas que só valem enquanto forem as mais recentes.
                                Dispatch::Latest(slot) => {
                                    let gen = latest.begin(slot);
                                    let rp = rp.clone();
                                    let events = events.clone();
                                    let latest = latest.clone();
                                    tokio::task::spawn_local(async move {
                                        // Os eventos ficam retidos até o fim; se outra
                                        // consulta do mesmo tipo começou depois, esta
                                        // resposta velha é descartada.
                                        let (tx, rx) = channel::<YtEvent>();
                                        handle(other, &rp, &tx).await;
                                        if latest.is_current(slot, gen) {
                                            for event in rx.try_iter() {
                                                let _ = events.send(event);
                                            }
                                        }
                                    });
                                }
                                // Respostas identificadas pelo próprio conteúdo (ex.: o texto
                                // da busca): podem rodar soltas.
                                Dispatch::Free => {
                                    let rp = rp.clone();
                                    let events = events.clone();
                                    tokio::task::spawn_local(async move {
                                        handle(other, &rp, &events).await;
                                    });
                                }
                            },
                        }
                    }
                }));
            });
        Self {
            tx: cmd_tx,
            rx: event_rx,
        }
    }

    pub fn send(&self, cmd: YtCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<YtEvent> {
        self.rx.try_recv().ok()
    }
}

/// Como o serviço executa cada comando.
#[derive(Debug, PartialEq, Eq)]
enum Dispatch {
    /// Um de cada vez, na ordem de chegada (autenticação e ações que alteram a conta).
    Serial,
    /// Em paralelo, mas só a resposta da consulta mais recente do mesmo `slot` vale.
    Latest(usize),
    /// Em paralelo, sem controle (a resposta já diz a que pedido se refere).
    Free,
}

fn dispatch_of(cmd: &YtCommand) -> Dispatch {
    match cmd {
        YtCommand::Search(_) => Dispatch::Latest(0),
        YtCommand::Artist(_) => Dispatch::Latest(1),
        YtCommand::Album(_) => Dispatch::Latest(2),
        YtCommand::Playlist(_) => Dispatch::Latest(3),
        YtCommand::ArtistRadio(_) => Dispatch::Latest(4),
        YtCommand::LoadHome => Dispatch::Latest(5),
        YtCommand::LoadLiked => Dispatch::Latest(6),
        YtCommand::LoadHistory => Dispatch::Latest(7),
        YtCommand::Lyrics { .. } => Dispatch::Latest(8),
        YtCommand::Comments { .. } => Dispatch::Latest(9),
        YtCommand::Suggest(_)
        | YtCommand::SuggestArtists(_)
        | YtCommand::SuggestResults(_)
        | YtCommand::ArtistImage(_)
        | YtCommand::Durations(_)
        | YtCommand::Cover { .. }
        | YtCommand::SyncedLyrics { .. } => Dispatch::Free,
        _ => Dispatch::Serial,
    }
}

const LATEST_SLOTS: usize = 10;

/// Contador por tipo de consulta: `begin` dá o número da nova consulta e
/// `is_current` diz se ela ainda é a mais recente do seu tipo.
#[derive(Default)]
struct Latest {
    gens: [std::sync::atomic::AtomicU64; LATEST_SLOTS],
}

impl Latest {
    fn begin(&self, slot: usize) -> u64 {
        self.gens[slot].fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
    }

    fn is_current(&self, slot: usize, gen: u64) -> bool {
        self.gens[slot].load(std::sync::atomic::Ordering::SeqCst) == gen
    }
}

async fn handle(cmd: YtCommand, rp: &RustyPipe, events: &Sender<YtEvent>) {
    match cmd {
        YtCommand::CheckAuth => {
            let ok = rp.user_auth_check_cookie().await.is_ok();
            let _ = events.send(YtEvent::AuthStatus(ok));
        }
        YtCommand::Connect(raw) => {
            let result = async {
                let cookies = normalize_cookies(&raw)?;
                rp.user_auth_set_cookie_txt(&cookies)
                    .await
                    .map_err(|e| crate::tr_fmt!("O YouTube recusou os cookies: {e}", "YouTube rejected the cookies: {e}", "YouTube rechazó las cookies: {e}"))?;
                rp.query()
                    .music_saved_tracks()
                    .await
                    .map_err(|e| crate::tr_fmt!("Cookies aceitos, mas a biblioteca não abriu: {e}", "Cookies accepted, but the library didn't open: {e}", "Cookies aceptadas, pero la biblioteca no se abrió: {e}"))?;
                Ok::<(), String>(())
            }
            .await;
            match &result {
                Ok(()) => {
                    let _ = events.send(YtEvent::AuthStatus(true));
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Error(err.clone()));
                }
            }
            let _ = events.send(YtEvent::AuthResult(result));
        }
        YtCommand::Disconnect => {
            let _ = rp.user_auth_remove_cookie().await;
            let _ = events.send(YtEvent::AuthStatus(false));
        }
        YtCommand::Search(query) => {
            // As cinco consultas são independentes: rodam juntas, então a busca
            // leva o tempo da mais lenta em vez da soma de todas.
            let rq = rp.query();
            let (main, found_artists, found_albums, found_official, found_community) = tokio::join!(
                rq.music_search_main(&query),
                rq.music_search_artists(&query),
                rq.music_search_albums(&query),
                rq.music_search_playlists(&query, false),
                rq.music_search_playlists(&query, true),
            );
            let res = main.map_err(|e| crate::tr_fmt!("Busca no YouTube falhou: {e}", "YouTube search failed: {e}", "La búsqueda en YouTube falló: {e}"));
            match res {
                Ok(result) => {
                    let corrected = result.corrected_query;
                    let mut results = SearchResults::default();
                    let mut tracks = Vec::new();
                    for item in result.items.items {
                        match item {
                            MusicItem::Track(track) => tracks.push(track),
                            MusicItem::Artist(artist) => {
                                results.artists.push(artist_card(&artist));
                            }
                            MusicItem::Album(album) => {
                                results.albums.push(album_card(&album));
                            }
                            MusicItem::Playlist(playlist) => {
                                results.playlists.push(playlist_card(&playlist));
                            }
                            _ => {}
                        }
                    }
                    results.tracks = map_tracks(tracks);
                    results.corrected = corrected;
                    // A busca geral devolve poucos artistas/álbuns/playlists na
                    // primeira página; completa cada categoria com a busca
                    // filtrada correspondente.
                    if let Ok(found) = found_artists {
                        for artist in found.items.items {
                            if !results.artists.iter().any(|a| a.id == artist.id) {
                                results.artists.push(artist_card(&artist));
                            }
                        }
                    }
                    if let Ok(found) = found_albums {
                        for album in found.items.items {
                            if !results.albums.iter().any(|a| a.id == album.id) {
                                results.albums.push(album_card(&album));
                            }
                        }
                    }
                    for found in [found_official, found_community].into_iter().flatten() {
                        for playlist in found.items.items {
                            if !results.playlists.iter().any(|p| p.id == playlist.id) {
                                results.playlists.push(playlist_card(&playlist));
                            }
                        }
                    }
                    let _ = events.send(YtEvent::Search(results));
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Error(err));
                }
            }
        }
        YtCommand::Artist(id) => {
            let result = rp
                .query()
                .music_artist(&id, true)
                .await
                .map_err(|e| crate::tr_fmt!("Perfil do artista indisponível: {e}", "Artist profile unavailable: {e}", "Perfil del artista no disponible: {e}"))
                .map(|artist| artist_view(artist));
            let _ = events.send(YtEvent::Artist(result));
        }
        YtCommand::Durations(ids) => {
            let rp = rp.clone();
            let events = events.clone();
            tokio::spawn(async move {
                // No máximo 4 consultas ao mesmo tempo, para não estrangular a conexão.
                let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
                for id in ids {
                    let Ok(permit) = gate.clone().acquire_owned().await else {
                        break;
                    };
                    let rp = rp.clone();
                    let events = events.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        let secs = rp
                            .query()
                            .music_details(&id)
                            .await
                            .ok()
                            .and_then(|details| details.track.duration)
                            .map(|d| d as f64);
                        if let Some(secs) = secs.filter(|s| *s > 1.0) {
                            let _ = events.send(YtEvent::StreamDuration {
                                id: format!("yt-{id}"),
                                secs,
                            });
                        }
                    });
                }
            });
        }
        YtCommand::ArtistImage(id) => {
            let rp = rp.clone();
            let events = events.clone();
            tokio::spawn(async move {
                let url = rp
                    .query()
                    .music_artist(&id, false)
                    .await
                    .ok()
                    .and_then(|a| best_thumb(&a.header_image));
                let _ = events.send(YtEvent::ArtistImage { id, url });
            });
        }
        YtCommand::Album(id) => {
            let result = rp
                .query()
                .music_album(&id)
                .await
                .map_err(|e| crate::tr_fmt!("Álbum indisponível: {e}", "Album unavailable: {e}", "Álbum no disponible: {e}"))
                .map(|album| album_view(album));
            let _ = events.send(YtEvent::Album(result));
        }
        YtCommand::Playlist(id) => {
            let result = rp
                .query()
                .music_playlist(&id)
                .await
                .map_err(|e| crate::tr_fmt!("Playlist indisponível: {e}", "Playlist unavailable: {e}", "Playlist no disponible: {e}"))
                .map(|playlist| playlist_view(playlist));
            let _ = events.send(YtEvent::Playlist(result));
        }
        YtCommand::ArtistRadio(id) => {
            let result = rp
                .query()
                .music_radio(&id)
                .await
                .map_err(|e| crate::tr_fmt!("Rádio indisponível: {e}", "Radio unavailable: {e}", "Radio no disponible: {e}"))
                .map(|radio| map_tracks(radio.items));
            let _ = events.send(YtEvent::ArtistRadio(result));
        }
        YtCommand::Suggest(query) => {
            if let Ok(suggestion) = rp.query().music_search_suggestion(&query).await {
                let _ = events.send(YtEvent::Suggestions {
                    query,
                    terms: suggestion.terms,
                });
            }
        }
        YtCommand::SuggestResults(query) => {
            if let Ok(result) = rp.query().music_search_main(&query).await {
                let mut tracks = Vec::new();
                let mut artists = Vec::new();
                let mut albums = Vec::new();
                for item in result.items.items {
                    match item {
                        MusicItem::Track(t) if tracks.len() < 4 => tracks.push(t),
                        MusicItem::Artist(a) if artists.len() < 2 => artists.push(artist_card(&a)),
                        MusicItem::Album(al) if albums.len() < 2 => albums.push(album_card(&al)),
                        _ => {}
                    }
                }
                let _ = events.send(YtEvent::QuickResults {
                    query,
                    tracks: map_tracks(tracks),
                    artists,
                    albums,
                });
            }
        }
        YtCommand::SuggestArtists(query) => {
            if let Ok(found) = rp.query().music_search_artists(&query).await {
                let artists = found.items.items.iter().take(3).map(artist_card).collect();
                let _ = events.send(YtEvent::ArtistSuggestions { query, artists });
            }
        }
        YtCommand::LoadHome => {
            let result = async {
                let history = rp
                    .query()
                    .music_history()
                    .await
                    .map_err(|e| crate::tr_fmt!("Histórico do YouTube indisponível: {e}", "YouTube history unavailable: {e}", "Historial de YouTube no disponible: {e}"))?;
                let mut tracks = map_tracks(
                    history
                        .items
                        .into_iter()
                        .map(|item| item.item)
                        .collect::<Vec<_>>(),
                );
                if let Some(seed) = tracks.first().and_then(|t| t.video_id.clone()) {
                    if let Ok(radio) = rp.query().music_radio_track(&seed).await {
                        tracks.extend(map_tracks(radio.items));
                    }
                }
                dedupe(&mut tracks);
                Ok::<_, String>(tracks)
            }
            .await;
            match result {
                Ok(tracks) => {
                    let _ = events.send(YtEvent::Home(tracks));
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Error(err));
                }
            }
        }
        YtCommand::LoadLiked => {
            let result = rp
                .query()
                .music_liked_tracks()
                .await
                .map_err(|e| crate::tr_fmt!("Músicas curtidas indisponíveis: {e}", "Liked songs unavailable: {e}", "Canciones que te gustan no disponibles: {e}"))
                .map(|playlist| map_tracks(playlist.tracks.items));
            match result {
                Ok(tracks) => {
                    let _ = events.send(YtEvent::Liked(tracks));
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Error(err));
                }
            }
        }
        YtCommand::Rate { video_id, liked } => {
            let result = crate::ytwrite::rate(&video_id, liked).await;
            let _ = events.send(YtEvent::Rated { liked, result });
        }
        YtCommand::SaveCollection {
            playlist_id,
            saved,
        } => {
            let result = crate::ytwrite::save_collection(&playlist_id, saved).await;
            let _ = events.send(YtEvent::CollectionSaved {
                playlist_id,
                saved,
                result,
            });
        }
        YtCommand::FollowArtist { channel_id, follow } => {
            let result = crate::ytwrite::follow_artist(&channel_id, follow).await;
            let _ = events.send(YtEvent::ArtistFollowed {
                channel_id,
                follow,
                result,
            });
        }
        YtCommand::LoadHistory => {
            let result = rp
                .query()
                .music_history()
                .await
                .map_err(|e| crate::tr_fmt!("Histórico do YouTube indisponível: {e}", "YouTube history unavailable: {e}", "Historial de YouTube no disponible: {e}"))
                .map(|history| {
                    map_tracks(
                        history
                            .items
                            .into_iter()
                            .map(|item| item.item)
                            .collect::<Vec<_>>(),
                    )
                });
            match result {
                Ok(tracks) => {
                    let _ = events.send(YtEvent::History(tracks));
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Error(err));
                }
            }
        }
        YtCommand::Lyrics { video_id } => {
            let result = async {
                let details = rp
                    .query()
                    .music_details(&video_id)
                    .await
                    .map_err(|e| crate::tr_fmt!("Letra indisponível: {e}", "Lyrics unavailable: {e}", "Letra no disponible: {e}"))?;
                let lyrics_id = details
                    .lyrics_id
                    .ok_or_else(|| tr("Esta faixa não tem letra no YouTube Music").to_string())?;
                rp.query()
                    .music_lyrics(&lyrics_id)
                    .await
                    .map_err(|e| crate::tr_fmt!("Letra indisponível: {e}", "Lyrics unavailable: {e}", "Letra no disponible: {e}"))
                    .map(|lyrics| lyrics.body)
            }
            .await;
            match result {
                Ok(body) => {
                    let _ = events.send(YtEvent::Lyrics {
                        id: video_id,
                        body: Some(body),
                        error: None,
                    });
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Lyrics {
                        id: video_id,
                        body: None,
                        error: Some(err),
                    });
                }
            }
        }
        YtCommand::SyncedLyrics {
            track_id,
            title,
            artist,
            album,
            duration,
        } => {
            let events = events.clone();
            tokio::spawn(async move {
                let found =
                    fetch_synced_lyrics(&track_id, &title, &artist, &album, duration).await;
                let (body, lrc_duration) = match found {
                    Some((b, d)) => (Some(b), d),
                    None => (None, None),
                };
                let _ = events.send(YtEvent::SyncedLyrics {
                    track_id,
                    body,
                    lrc_duration,
                });
            });
        }
        YtCommand::Comments { video_id } => {
            let result = async {
                let details = rp
                    .query()
                    .video_details(&video_id)
                    .await
                    .map_err(|e| crate::tr_fmt!("Comentários indisponíveis: {e}", "Comments unavailable: {e}", "Comentarios no disponibles: {e}"))?;
                let mut items = details.top_comments.items;
                if items.is_empty() {
                    if let Some(ctoken) = details.top_comments.ctoken.clone() {
                        if let Ok(page) = rp
                            .query()
                            .video_comments(&ctoken, details.visitor_data.as_deref())
                            .await
                        {
                            items = page.items;
                        }
                    }
                }
                Ok::<_, String>(map_comments(items))
            }
            .await;
            match result {
                Ok(items) => {
                    let _ = events.send(YtEvent::Comments {
                        id: video_id,
                        items,
                        error: None,
                    });
                }
                Err(err) => {
                    let _ = events.send(YtEvent::Comments {
                        id: video_id,
                        items: Vec::new(),
                        error: Some(err),
                    });
                }
            }
        }
        YtCommand::Stream { .. } | YtCommand::CancelStream => {}
        YtCommand::Cover { id, url } => {
            let events = events.clone();
            tokio::spawn(async move {
                let cache = cover_cache_path(&id);
                if let Ok(bytes) = std::fs::read(&cache) {
                    if !bytes.is_empty() {
                        let _ = events.send(YtEvent::CoverReady { id, bytes });
                        return;
                    }
                }
                // Tenta a versão grande; se o servidor não tiver, usa a original.
                let mut result = download_cover(&hq_cover_url(&url)).await;
                if result.is_err() {
                    result = download_cover(&url).await;
                }
                match result {
                    Ok(bytes) => {
                        if let Some(parent) = cache.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(&cache, &bytes);
                        let _ = events.send(YtEvent::CoverReady { id, bytes });
                    }
                    Err(_) => {
                        let _ = events.send(YtEvent::CoverFailed { id });
                    }
                }
            });
        }
    }
}

fn map_comments(items: Vec<rustypipe::model::Comment>) -> Vec<CommentView> {
    items
        .into_iter()
        .take(10)
        .map(|c| CommentView {
            author: c
                .author
                .as_ref()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| tr("Anônimo").into()),
            text: c.text.to_plaintext().trim().to_string(),
            likes: c.like_count.unwrap_or(0),
            when: c.publish_date_txt.clone(),
        })
        .collect()
}

fn map_tracks(items: Vec<TrackItem>) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if !seen.insert(item.id.clone()) {
            continue;
        }
        out.push(track_from_item(item));
    }
    out
}

fn dedupe(tracks: &mut Vec<Track>) {
    let mut seen = HashSet::new();
    tracks.retain(|t| {
        t.video_id
            .as_ref()
            .map(|id| seen.insert(id.clone()))
            .unwrap_or(true)
    });
}

fn best_thumb(thumbs: &[Thumbnail]) -> Option<String> {
    thumbs
        .iter()
        .max_by_key(|thumb| thumb.width as u64 * thumb.height as u64)
        .map(|thumb| thumb.url.clone())
}

fn artist_names(artists: &[ArtistId]) -> String {
    artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn album_card(item: &AlbumItem) -> AlbumCard {
    let kind = match item.album_type {
        AlbumType::Single => tr("Single"),
        AlbumType::Ep => "EP",
        _ => tr("Álbum"),
    };
    AlbumCard {
        id: item.id.clone(),
        name: item.name.clone(),
        artist: artist_names(&item.artists),
        year: item.year.map(u32::from),
        kind: kind.into(),
        cover_url: best_thumb(&item.cover),
    }
}

fn artist_card(item: &ArtistItem) -> ArtistCard {
    ArtistCard {
        id: item.id.clone(),
        name: item.name.clone(),
        image_url: best_thumb(&item.avatar),
        listeners: item.subscriber_count,
    }
}

fn playlist_card(item: &MusicPlaylistItem) -> PlaylistCard {
    PlaylistCard {
        id: item.id.clone(),
        name: item.name.clone(),
        author: item
            .channel
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_default(),
        cover_url: best_thumb(&item.thumbnail),
        track_count: item.track_count,
    }
}

fn artist_view(artist: rustypipe::model::MusicArtist) -> ArtistView {
    let mut albums = Vec::new();
    let mut singles = Vec::new();
    for album in &artist.albums {
        match album.album_type {
            AlbumType::Single => singles.push(album_card(album)),
            AlbumType::Album | AlbumType::Ep => albums.push(album_card(album)),
            _ => {}
        }
    }
    ArtistView {
        id: artist.id,
        name: artist.name,
        description: artist.description.unwrap_or_default(),
        listeners: artist.subscriber_count,
        image_url: best_thumb(&artist.header_image),
        top_tracks: map_tracks(artist.tracks),
        albums,
        singles,
        related: artist.similar_artists.iter().map(artist_card).collect(),
        playlists: artist.playlists.iter().map(playlist_card).collect(),
        radio_id: artist.radio_id,
    }
}

fn album_view(album: rustypipe::model::MusicAlbum) -> AlbumView {
    let cover = best_thumb(&album.cover);
    let mut tracks = map_tracks(album.tracks);
    // As faixas de um álbum vêm sem miniatura própria na API; a capa do
    // álbum é a mesma para todas e evita a fileira de placeholders.
    for track in &mut tracks {
        if track.cover_url.is_none() {
            track.cover_url = cover.clone();
        }
    }
    AlbumView {
        id: album.id,
        playlist_id: album.playlist_id,
        name: album.name,
        artist: artist_names(&album.artists),
        artist_id: album.artist_id,
        year: album.year.map(u32::from),
        cover_url: cover,
        tracks,
    }
}

fn playlist_view(playlist: rustypipe::model::MusicPlaylist) -> PlaylistView {
    let cover = best_thumb(&playlist.thumbnail);
    let mut tracks = map_tracks(playlist.tracks.items);
    // Mesma coisa das faixas de álbum: sem capa própria, usa a da playlist.
    for track in &mut tracks {
        if track.cover_url.is_none() {
            track.cover_url = cover.clone();
        }
    }
    PlaylistView {
        id: playlist.id,
        name: playlist.name,
        author: playlist
            .channel
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_default(),
        description: playlist
            .description
            .as_ref()
            .map(|d| d.to_plaintext().trim().to_string())
            .unwrap_or_default(),
        cover_url: cover,
        tracks,
    }
}

/// Idioma dos textos que vêm do YouTube Music (segue o idioma do app ao iniciar).
fn yt_lang() -> rustypipe::param::Language {
    match crate::i18n::lang() {
        crate::i18n::Lang::Pt => rustypipe::param::Language::Pt,
        crate::i18n::Lang::En => rustypipe::param::Language::En,
        crate::i18n::Lang::Es => rustypipe::param::Language::Es,
    }
}

/// Durações aprendidas ao tocar (id do vídeo -> segundos). Itens de algumas
/// listas (histórico, rádio) chegam sem duração; assim a lista mostra o tempo
/// certo das faixas que já tocaram, em vez de um palpite.
fn duration_cache() -> &'static std::sync::Mutex<HashMap<String, f64>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, f64>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let loaded = std::fs::read_to_string(data_dir().join("durations.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<HashMap<String, f64>>(&text).ok())
            .unwrap_or_default();
        std::sync::Mutex::new(loaded)
    })
}

pub fn remember_duration(video_id: &str, secs: f64) {
    if secs < 1.0 {
        return;
    }
    let Ok(mut map) = duration_cache().lock() else {
        return;
    };
    if map.get(video_id).map(|d| (d - secs).abs() < 0.5).unwrap_or(false) {
        return;
    }
    map.insert(video_id.to_string(), secs);
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string(&*map) {
        let _ = std::fs::write(dir.join("durations.json"), text);
    }
}

pub fn cached_duration(video_id: &str) -> Option<f64> {
    duration_cache().lock().ok()?.get(video_id).copied()
}

/// Preenche a duração de uma faixa salva (histórico, cache, playlists) quando
/// ela ainda está zerada, usando a duração lembrada do player do YouTube.
pub fn fill_cached_duration(track: &mut crate::model::Track) {
    if track.duration > 0.0 {
        return;
    }
    let video_id = track
        .video_id
        .as_deref()
        .or_else(|| track.id.strip_prefix("yt-"));
    if let Some(d) = video_id.and_then(cached_duration) {
        if d > 1.0 {
            track.duration = d;
        }
    }
}

fn track_from_item(item: TrackItem) -> Track {
    let cover = best_thumb(&item.cover);
    let artist = artist_names(&item.artists);
    let artist_id = item
        .artist_id
        .clone()
        .or_else(|| item.artists.iter().find_map(|a| a.id.clone()));
    let album_id = item.album.as_ref().map(|a| a.id.clone());
    let album = item
        .album
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "YouTube Music".into());
    let path = audio_cache_path(&item.id);
    Track {
        id: format!("yt-{}", item.id),
        path,
        title: item.name,
        artist,
        album,
        // 0 = desconhecida: a interface mostra "–:––" e o tempo real vem do player.
        duration: item
            .duration
            .map(|d| d as f64)
            .or_else(|| cached_duration(&item.id))
            .unwrap_or(0.0),
        format: "AAC".into(),
        sample_rate: 44_100,
        bits: 0,
        year: None,
        source: TrackSource::YouTube,
        video_id: Some(item.id),
        cover_url: cover,
        artist_id,
        album_id,
    }
}

async fn stream_audio(
    video_id: &str,
    path: &Path,
    events: &Sender<YtEvent>,
    cancel: &mut watch::Receiver<u64>,
) -> Result<(), String> {
    let id = format!("yt-{video_id}");
    if path.exists() {
        let _ = events.send(YtEvent::StreamReady {
            id,
            path: path.to_path_buf(),
            result: Ok(()),
        });
        return Ok(());
    }

    let client = reqwest::Client::new();
    let mut sources = None;
    if let Some(value) = cached_visitor() {
        sources = vision_sources(&client, video_id, &value).await.ok();
    }
    if sources.is_none() {
        let fresh = fetch_visitor(&client, video_id).await?;
        sources = Some(vision_sources(&client, video_id, &fresh).await?);
        store_visitor(&fresh);
    }
    let sources = sources.ok_or_else(|| tr("O YouTube não liberou o áudio desta faixa").to_string())?;
    if let Some(secs) = sources.duration {
        let _ = events.send(YtEvent::StreamDuration {
            id: id.clone(),
            secs,
        });
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| crate::tr_fmt!("Não consegui criar o cache de áudio: {e}", "Couldn't create the audio cache: {e}", "No pude crear la caché de audio: {e}"))?;
        secure_dir(parent);
    }

    // Caminho rápido: baixa o MP4/AAC em blocos com Range (o googlevideo
    // estrangula requisições sem range) e toca direto, sem remux do ffmpeg.
    if let Some((url, len)) = sources.direct {
        return stream_direct(&client, &url, len, &id, path, events, cancel).await;
    }

    // Reserva: HLS (só quando o player não oferece URL direta).
    let audio_url = {
        let manifest = sources
            .hls
            .ok_or_else(|| tr("O YouTube não retornou um manifesto de áudio").to_string())?;
        let master = client
            .get(&manifest)
            .send()
            .await
            .map_err(|e| crate::tr_fmt!("Manifesto de áudio indisponível: {e}", "Audio manifest unavailable: {e}", "Manifiesto de audio no disponible: {e}"))?
            .text()
            .await
            .map_err(|e| crate::tr_fmt!("Manifesto de áudio ilegível: {e}", "Audio manifest unreadable: {e}", "Manifiesto de audio ilegible: {e}"))?;
        best_audio_playlist(&master)
            .ok_or_else(|| tr("Nenhuma faixa de áudio no manifesto do YouTube").to_string())?
    };

    let part = path.with_extension("part.aac");
    let failed = path.with_extension("part.failed");
    let _ = std::fs::remove_file(&part);
    let _ = std::fs::remove_file(&failed);

    // ADTS AAC is tolerant to being read while it is still being written, unlike
    // MP3 (whose header points at the final file size). This lets playback start
    // after the first few seconds while ffmpeg keeps the cache filling.
    let mut command = tokio::process::Command::new("ffmpeg");
    command
        .arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(&audio_url)
        .arg("-vn")
        .arg("-c:a")
        .arg("copy")
        .arg("-f")
        .arg("adts")
        .arg(&part)
        .kill_on_drop(true);
    // Se o Velqor for encerrado no meio do download, o ffmpeg não pode ficar
    // órfão baixando a faixa inteira e consumindo a conexão.
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        command.as_std_mut().pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|e| crate::tr_fmt!("ffmpeg não encontrado: {e}", "ffmpeg not found: {e}", "ffmpeg no encontrado: {e}"))?;

    const START_BYTES: u64 = 32 * 1024;
    let mut partial_sent = false;
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| crate::tr_fmt!("Falha ao acompanhar o ffmpeg: {e}", "Failed to follow ffmpeg: {e}", "Error al seguir ffmpeg: {e}"))?
        {
            if !status.success() {
                let _ = std::fs::write(&failed, "falhou");
                let _ = std::fs::remove_file(&part);
                return Err(tr("ffmpeg não conseguiu preparar o áudio").into());
            }
            break;
        }
        let size = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if size >= START_BYTES {
            partial_sent = true;
            let _ = events.send(YtEvent::StreamPartial {
                id: id.clone(),
                part: part.clone(),
                final_path: path.to_path_buf(),
            });
            break;
        }
        tokio::select! {
            changed = cancel.changed() => {
                if changed.is_ok() {
                    cancel_stream(&mut child, &part, &failed, &id, events).await;
                    return Ok(());
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
        }
    }

    if partial_sent {
        let status = tokio::select! {
            status = child.wait() => status
                .map_err(|e| crate::tr_fmt!("Falha ao aguardar o ffmpeg: {e}", "Failed while waiting for ffmpeg: {e}", "Error al esperar a ffmpeg: {e}"))?,
            changed = cancel.changed() => {
                if changed.is_ok() {
                    cancel_stream(&mut child, &part, &failed, &id, events).await;
                    return Ok(());
                }
                return Err(tr("Download do áudio cancelado").into());
            }
        };
        if !status.success() {
            let _ = std::fs::write(&failed, "falhou");
            let _ = std::fs::remove_file(&part);
            return Err(tr("ffmpeg não conseguiu terminar o áudio").into());
        }
    }

    let size = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if size < 16 * 1024 {
        let _ = std::fs::write(&failed, "vazio");
        let _ = std::fs::remove_file(&part);
        return Err(tr("O áudio baixado veio vazio ou incompleto").into());
    }
    std::fs::rename(&part, path).map_err(|e| crate::tr_fmt!("Não consegui finalizar o áudio: {e}", "Couldn't finalize the audio: {e}", "No pude finalizar el audio: {e}"))?;
    let _ = events.send(YtEvent::StreamReady {
        id,
        path: path.to_path_buf(),
        result: Ok(()),
    });
    Ok(())
}

/// Baixa o MP4/AAC direto do YouTube em blocos com `Range` (o CDN limita
/// requisições sem range) e alimenta o ffmpeg por pipe, que remuxa para ADTS
/// em tempo real. O `moov` fica no começo, então o áudio começa em ~100 KB.
async fn stream_direct(
    client: &reqwest::Client,
    url: &str,
    total: Option<u64>,
    id: &str,
    path: &Path,
    events: &Sender<YtEvent>,
    cancel: &mut watch::Receiver<u64>,
) -> Result<(), String> {
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::process::Command;

    let part = path.with_extension("part.aac");
    let failed = path.with_extension("part.failed");
    let _ = std::fs::remove_file(&part);
    let _ = std::fs::remove_file(&failed);

    fn cleanup(part: &Path, failed: &Path) {
        let _ = std::fs::remove_file(part);
        let _ = std::fs::write(failed, "falhou");
    }
    fn cancelled(id: &str, part: &Path, failed: &Path, events: &Sender<YtEvent>) {
        cleanup(part, failed);
        let _ = events.send(YtEvent::StreamCancelled { id: id.to_string() });
    }

    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| crate::tr_fmt!("Não consegui criar o cache de áudio: {e}", "Couldn't create the audio cache: {e}", "No pude crear la caché de audio: {e}"))?;

    let mut command = Command::new("ffmpeg");
    command
        .arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-probesize")
        .arg("1048576")
        .arg("-analyzeduration")
        .arg("0")
        .arg("-i")
        .arg("pipe:0")
        .arg("-vn")
        .arg("-c:a")
        .arg("copy")
        .arg("-flush_packets")
        .arg("1")
        .arg("-f")
        .arg("adts")
        .arg("pipe:1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        command.as_std_mut().pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|e| crate::tr_fmt!("ffmpeg não encontrado: {e}", "ffmpeg not found: {e}", "ffmpeg no encontrado: {e}"))?;
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| tr("ffmpeg sem entrada").to_string())?;
    let mut output = child
        .stdout
        .take()
        .ok_or_else(|| tr("ffmpeg sem saída").to_string())?;

    const START_BYTES: u64 = 8 * 1024;
    let download_cancel = cancel.clone();
    let url = url.to_string();

    let download = async move {
        let mut pos = 0u64;
        while total.map(|t| pos < t).unwrap_or(true) {
            if download_cancel.has_changed().unwrap_or(false) {
                return Err("cancelado".to_string());
            }
            let want = if pos == 0 { 128 * 1024 } else { 1024 * 1024 };
            let end = match total {
                Some(t) => (pos + want).min(t) - 1,
                None => pos + want - 1,
            };
            let mut response = client
                .get(&url)
                .header("Range", format!("bytes={pos}-{end}"))
                .timeout(std::time::Duration::from_secs(30))
                .send()
                .await
                .map_err(|e| crate::tr_fmt!("Falha ao baixar o áudio: {e}", "Failed to download the audio: {e}", "Error al descargar el audio: {e}"))?;
            let status = response.status();
            if !status.is_success() {
                return Err(crate::tr_fmt!("O YouTube recusou o download (HTTP {status})", "YouTube refused the download (HTTP {status})", "YouTube rechazó la descarga (HTTP {status})"));
            }
            let mut received = 0u64;
            loop {
                if download_cancel.has_changed().unwrap_or(false) {
                    return Err("cancelado".to_string());
                }
                let chunk = response
                    .chunk()
                    .await
                    .map_err(|e| crate::tr_fmt!("Download interrompido: {e}", "Download interrupted: {e}", "Descarga interrumpida: {e}"))?;
                let Some(chunk) = chunk else { break };
                input
                    .write_all(&chunk)
                    .await
                    .map_err(|e| crate::tr_fmt!("Não consegui enviar o áudio ao ffmpeg: {e}", "Couldn't send the audio to ffmpeg: {e}", "No pude enviar el audio a ffmpeg: {e}"))?;
                pos += chunk.len() as u64;
                received += chunk.len() as u64;
            }
            if received == 0 {
                break;
            }
        }
        let _ = input.shutdown().await;
        Ok(())
    };

    let output = async {
        let mut buf = vec![0u8; 64 * 1024];
        let mut written = 0u64;
        let mut partial_sent = false;
        loop {
            let n = output
                .read(&mut buf)
                .await
                .map_err(|e| crate::tr_fmt!("Falha ao ler o áudio do ffmpeg: {e}", "Failed to read audio from ffmpeg: {e}", "Error al leer el audio de ffmpeg: {e}"))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])
                .await
                .map_err(|e| crate::tr_fmt!("Não consegui gravar o áudio: {e}", "Couldn't write the audio: {e}", "No pude grabar el audio: {e}"))?;
            written += n as u64;
            if !partial_sent && written >= START_BYTES {
                let _ = file.flush().await;
                let _ = events.send(YtEvent::StreamPartial {
                    id: id.to_string(),
                    part: part.clone(),
                    final_path: path.to_path_buf(),
                });
                partial_sent = true;
            }
        }
        let _ = file.flush().await;
        Ok::<(u64, bool), String>((written, partial_sent))
    };

    let (download, output) = tokio::select! {
        result = async { tokio::join!(download, output) } => result,
        _ = cancel.changed() => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            cancelled(id, &part, &failed, events);
            return Ok(());
        }
    };
    let _ = child.wait().await;

    if let Err(err) = download {
        if err == "cancelado" {
            cancelled(id, &part, &failed, events);
            return Ok(());
        }
        cleanup(&part, &failed);
        return Err(err);
    }
    let (written, partial_sent) = match output {
        Ok(result) => result,
        Err(err) => {
            cleanup(&part, &failed);
            return Err(err);
        }
    };

    if !partial_sent && written > 0 {
        let _ = file.flush().await;
        let _ = events.send(YtEvent::StreamPartial {
            id: id.to_string(),
            part: part.clone(),
            final_path: path.to_path_buf(),
        });
    }
    if written < 16 * 1024 {
        cleanup(&part, &failed);
        return Err(tr("O áudio baixado veio vazio ou incompleto").into());
    }
    file.flush()
        .await
        .map_err(|e| crate::tr_fmt!("Não consegui finalizar o áudio: {e}", "Couldn't finalize the audio: {e}", "No pude finalizar el audio: {e}"))?;
    drop(file);
    std::fs::rename(&part, path).map_err(|e| crate::tr_fmt!("Não consegui finalizar o áudio: {e}", "Couldn't finalize the audio: {e}", "No pude finalizar el audio: {e}"))?;
    let _ = events.send(YtEvent::StreamReady {
        id: id.to_string(),
        path: path.to_path_buf(),
        result: Ok(()),
    });
    Ok(())
}

async fn cancel_stream(
    child: &mut tokio::process::Child,
    part: &Path,
    failed: &Path,
    id: &str,
    events: &Sender<YtEvent>,
) {
    let _ = child.start_kill();
    let _ = child.wait().await;
    let _ = std::fs::write(failed, "cancelado");
    let _ = std::fs::remove_file(part);
    let _ = events.send(YtEvent::StreamCancelled { id: id.to_string() });
}

const WEB_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Remove restos de downloads interrompidos por uma sessão anterior.
fn cleanup_partials() {
    let dir = data_dir().join("audio");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".part.aac") || name.ends_with(".part.failed") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn cached_visitor() -> Option<String> {
    let path = data_dir().join("visitor.txt");
    std::fs::read_to_string(path)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn store_visitor(visitor: &str) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    secure_dir(&dir);
    let _ = std::fs::write(dir.join("visitor.txt"), visitor);
}

async fn fetch_visitor(client: &reqwest::Client, video_id: &str) -> Result<String, String> {
    let html = client
        .get(format!(
            "https://www.youtube.com/watch?v={video_id}&bpctr=9999999999&has_verified=1"
        ))
        .header("User-Agent", WEB_UA)
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| crate::tr_fmt!("Não consegui abrir o YouTube: {e}", "Couldn't open YouTube: {e}", "No pude abrir YouTube: {e}"))?
        .text()
        .await
        .map_err(|e| crate::tr_fmt!("Página do YouTube ilegível: {e}", "YouTube page unreadable: {e}", "Página de YouTube ilegible: {e}"))?;
    extract_visitor(&html).ok_or_else(|| tr("O YouTube não retornou um visitante válido").to_string())
}

fn extract_visitor(html: &str) -> Option<String> {
    for marker in ["\"visitorData\":\"", "\"VISITOR_DATA\":\""] {
        if let Some(start) = html.find(marker) {
            let rest = &html[start + marker.len()..];
            if let Some(end) = rest.find('"') {
                let value = &rest[..end];
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

struct AudioSources {
    direct: Option<(String, Option<u64>)>,
    hls: Option<String>,
    /// Duração real da faixa, em segundos, informada pelo player do YouTube.
    duration: Option<f64>,
}

async fn vision_sources(
    client: &reqwest::Client,
    video_id: &str,
    visitor: &str,
) -> Result<AudioSources, String> {
    let body = serde_json::json!({
        "context": {
            "client": {
                "clientName": "VISIONOS",
                "clientVersion": "1.02",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice17,1",
                "userAgent": WEB_UA,
                "osName": "visionOS",
                "osVersion": "26.5.23O471",
                "visitorData": visitor,
            }
        },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let response = client
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "101")
        .header("X-Youtube-Client-Version", "1.02")
        .header("X-Goog-Visitor-Id", visitor)
        .header("User-Agent", WEB_UA)
        .json(&body)
        .send()
        .await
        .map_err(|e| crate::tr_fmt!("Falha ao consultar o player do YouTube: {e}", "Failed to query the YouTube player: {e}", "Error al consultar el reproductor de YouTube: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| crate::tr_fmt!("Resposta do player ilegível: {e}", "Player response unreadable: {e}", "Respuesta del reproductor ilegible: {e}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| crate::tr_fmt!("Resposta do player inválida: {e}", "Invalid player response: {e}", "Respuesta del reproductor no válida: {e}"))?;
    if !status.is_success() {
        return Err(crate::tr_fmt!("O YouTube recusou o player (HTTP {status})", "YouTube refused the player (HTTP {status})", "YouTube rechazó el reproductor (HTTP {status})"));
    }
    let playability = value["playabilityStatus"]["status"].as_str().unwrap_or("");
    if playability != "OK" {
        let reason = value["playabilityStatus"]["reason"]
            .as_str()
            .unwrap_or(tr("faixa indisponível"));
        return Err(crate::tr_fmt!("O YouTube não liberou esta faixa: {reason}", "YouTube didn't release this track: {reason}", "YouTube no liberó esta pista: {reason}"));
    }
    let streaming = &value["streamingData"];
    let mut direct = None;
    let mut best_bitrate = 0u64;
    if let Some(formats) = streaming["adaptiveFormats"].as_array() {
        for format in formats {
            let mime = format["mimeType"].as_str().unwrap_or("");
            if !mime.starts_with("audio/mp4") {
                continue;
            }
            let Some(url) = format["url"].as_str() else {
                continue;
            };
            let bitrate = format["bitrate"].as_u64().unwrap_or(0);
            // Prefere AAC em qualidade boa sem baixar o vídeo inteiro em 256k.
            let score = if bitrate <= 160_000 {
                bitrate
            } else {
                bitrate / 4
            };
            if score > best_bitrate {
                best_bitrate = score;
                let len = format["contentLength"]
                    .as_str()
                    .and_then(|v| v.parse::<u64>().ok())
                    .or_else(|| format["contentLength"].as_u64());
                direct = Some((url.to_string(), len));
            }
        }
    }
    let hls = streaming["hlsManifestUrl"].as_str().map(|s| s.to_string());
    if direct.is_none() && hls.is_none() {
        return Err(tr("O YouTube não retornou uma fonte de áudio").to_string());
    }
    let duration = value["videoDetails"]["lengthSeconds"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .or_else(|| {
            streaming["adaptiveFormats"].as_array().and_then(|formats| {
                formats.iter().find_map(|f| {
                    f["approxDurationMs"]
                        .as_str()
                        .and_then(|v| v.parse::<f64>().ok())
                        .map(|ms| ms / 1000.0)
                })
            })
        })
        .filter(|d| *d > 1.0);
    Ok(AudioSources { direct, hls, duration })
}

/// Picks the highest-quality audio rendition from an HLS master playlist.
/// Prefers AAC so ffmpeg can remux without re-encoding.
fn best_audio_playlist(master: &str) -> Option<String> {
    let mut best: Option<(String, bool, u64)> = None;
    for line in master.lines() {
        if !line.starts_with("#EXT-X-MEDIA:") || !line.contains("TYPE=AUDIO") {
            continue;
        }
        let Some(rest) = line.split("URI=\"").nth(1) else {
            continue;
        };
        let Some(url) = rest.split('"').next().map(|s| s.to_string()) else {
            continue;
        };
        let size = url
            .split("clen%3D")
            .nth(1)
            .map(|s| {
                s.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let aac = url.contains("itag%3D140") || url.contains("itag%3D139");
        let better = match &best {
            None => true,
            Some((_, best_aac, best_size)) => {
                (aac && !best_aac) || (aac == *best_aac && size > *best_size)
            }
        };
        if better {
            best = Some((url, aac, size));
        }
    }
    best.map(|(url, _, _)| url)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SyncedLyricsCache {
    body: Option<String>,
    lrc_duration: Option<f64>,
    fetched_at: u64,
}

/// "Não encontrada" fica guardado por uma semana; depois tenta de novo (o
/// LRCLIB pode ganhar a letra nesse meio-tempo).
const LYRICS_MISS_TTL: u64 = 7 * 24 * 3600;

fn lyrics_cache_path(track_id: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    track_id.hash(&mut h);
    let safe: String = track_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(32)
        .collect();
    data_dir()
        .join("lyrics")
        .join(format!("{safe}-{:016x}.json", h.finish()))
}

fn save_synced_lyrics_cache(
    track_id: &str,
    body: Option<&str>,
    lrc_duration: Option<f64>,
) {
    let path = lyrics_cache_path(track_id);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let entry = SyncedLyricsCache {
        body: body.map(|s| s.to_string()),
        lrc_duration,
        fetched_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };
    if let Ok(json) = serde_json::to_string(&entry) {
        let _ = std::fs::write(path, json);
    }
}

/// Está no cache e ainda vale? (letra encontrada sempre vale; ausência expira.)
fn cached_synced_lyrics(track_id: &str) -> Option<Option<(String, Option<f64>)>> {
    let text = std::fs::read_to_string(lyrics_cache_path(track_id)).ok()?;
    let entry: SyncedLyricsCache = serde_json::from_str(&text).ok()?;
    match entry.body {
        Some(body) => Some(Some((body, entry.lrc_duration))),
        None => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if now.saturating_sub(entry.fetched_at) < LYRICS_MISS_TTL {
                Some(None)
            } else {
                None
            }
        }
    }
}

/// Busca letra com marcação de tempo no LRCLIB. Primeiro a busca exata (título,
/// artista, álbum e duração) e, se não houver, a busca ampla escolhendo o
/// resultado com a duração mais próxima. Resultados ficam em cache por faixa.
async fn fetch_synced_lyrics(
    track_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration: f64,
) -> Option<(String, Option<f64>)> {
    if let Some(cached) = cached_synced_lyrics(track_id) {
        return cached;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("Velqor (https://github.com/wyvern9565656/velqor)")
        .build()
        .ok()?;
    let artist = artist.split(',').next().unwrap_or("").trim().to_string();
    // "Faixa (feat. X)" / "Faixa - Remastered" atrapalham a busca.
    let clean_title = title
        .split(" (")
        .next()
        .unwrap_or(title)
        .split(" - ")
        .next()
        .unwrap_or(title)
        .trim()
        .to_string();

    let synced_of = |v: &serde_json::Value| -> Option<String> {
        v.get("syncedLyrics")
            .and_then(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
    };

    let exact = client
        .get("https://lrclib.net/api/get")
        .query(&[
            ("track_name", title),
            ("artist_name", artist.as_str()),
            ("album_name", album),
            ("duration", &format!("{}", duration.round() as i64)),
        ])
        .send()
        .await
        .ok();
    if let Some(resp) = exact {
        if resp.status().is_success() {
            if let Ok(text) = resp.text().await {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(found) = synced_of(&v) {
                        let d = v.get("duration").and_then(|d| d.as_f64());
                        save_synced_lyrics_cache(track_id, Some(&found), d);
                        return Some((found, d));
                    }
                }
            }
        }
    }

    let resp = client
        .get("https://lrclib.net/api/search")
        .query(&[
            ("track_name", clean_title.as_str()),
            ("artist_name", artist.as_str()),
        ])
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    let list: serde_json::Value = serde_json::from_str(&text).ok()?;
    let mut best: Option<(f64, String, Option<f64>)> = None;
    // Se nada couber na tolerância (ex.: duração da faixa desconhecida e
    // preenchida com o padrão de 180 s), fica com o primeiro resultado com
    // letra sincronizada, que é o mais relevante na ordem do LRCLIB.
    let mut fallback: Option<(String, Option<f64>)> = None;
    for item in list.as_array()? {
        let Some(found) = synced_of(item) else { continue };
        let d = item.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0);
        let diff = if duration > 0.0 && d > 0.0 { (d - duration).abs() } else { 0.0 };
        let entry = (found, if d > 0.0 { Some(d) } else { None });
        if fallback.is_none() {
            fallback = Some(entry.clone());
        }
        // Prefere versões com duração parecida (single, ao vivo, remaster
        // com duração diferente saem fora de tempo).
        if diff > 3.5 {
            continue;
        }
        if best.as_ref().map(|(b, _, _)| diff < *b).unwrap_or(true) {
            best = Some((diff, entry.0, entry.1));
        }
    }
    let result = best.map(|(_, body, d)| (body, d)).or(fallback);
    save_synced_lyrics_cache(
        track_id,
        result.as_ref().map(|(b, _)| b.as_str()),
        result.as_ref().and_then(|(_, d)| *d),
    );
    result
}

/// Troca o endereço de uma miniatura pelo da versão em alta resolução.
fn hq_cover_url(url: &str) -> String {
    // Google: ".../abc=w120-h120-l90-rj" (só as quadradas).
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        if let Some((base, params)) = url.rsplit_once('=') {
            let mut parts = params.split('-');
            let w = parts.next().and_then(|p| p.strip_prefix('w'));
            let h = parts.next().and_then(|p| p.strip_prefix('h'));
            if w.is_some() && w == h {
                return format!("{base}=w544-h544-l90-rj");
            }
        }
    }
    // Vídeo: ".../vi/ID/hqdefault.jpg?..." -> 1280x720, sem faixas pretas.
    if url.contains("ytimg.com/vi/") {
        if let Some((base, _)) = url.rsplit_once('/') {
            return format!("{base}/hq720.jpg");
        }
    }
    url.to_string()
}

async fn download_cover(url: &str) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| crate::tr_fmt!("Capa indisponível: {e}", "Cover unavailable: {e}", "Portada no disponible: {e}"))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| crate::tr_fmt!("Capa indisponível: {e}", "Cover unavailable: {e}", "Portada no disponible: {e}"))?;
    if !response.status().is_success() {
        return Err(crate::tr_fmt!("Capa indisponível (HTTP {})", "Cover unavailable (HTTP {})", "Portada no disponible (HTTP {})", response.status()));
    }
    response
        .bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| crate::tr_fmt!("Falha ao baixar capa: {e}", "Failed to download cover: {e}", "Error al descargar la portada: {e}"))
}

/// Accepts either a Netscape cookies.txt or a raw `name=value; name=value`
/// cookie header, and rewrites YouTube/Google domains to the format expected by
/// RustyPipe. Values are never printed.
fn normalize_cookies(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(tr("Cole os cookies ou importe do navegador.").into());
    }
    let looks_netscape = trimmed.lines().any(|line| line.split('\t').count() >= 7);
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    let mut count = 0usize;

    if looks_netscape {
        for line in trimmed.lines() {
            let line = line.trim_end();
            if line.is_empty() || (line.starts_with('#') && !line.starts_with("#HttpOnly_")) {
                continue;
            }
            let clean = line.strip_prefix("#HttpOnly_").unwrap_or(line);
            let fields: Vec<&str> = clean.split('\t').collect();
            if fields.len() < 7 {
                continue;
            }
            let domain = fields[0];
            if !(domain.contains("youtube.com") || domain.contains("google.com")) {
                continue;
            }
            let name = fields[5].trim();
            let value = fields[6];
            if name.is_empty() {
                continue;
            }
            out.push_str(&format!(
                ".youtube.com\tTRUE\t/\tTRUE\t0\t{}\t{}\n",
                name, value
            ));
            count += 1;
        }
    } else {
        let header = trimmed
            .strip_prefix("Cookie:")
            .or_else(|| trimmed.strip_prefix("cookie:"))
            .unwrap_or(trimmed);
        for pair in header.split(';') {
            let pair = pair.trim();
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim();
            let value = value.trim();
            if name.is_empty() {
                continue;
            }
            out.push_str(&format!(
                ".youtube.com\tTRUE\t/\tTRUE\t0\t{}\t{}\n",
                name, value
            ));
            count += 1;
        }
    }

    if count == 0 {
        return Err(
            tr("Nenhum cookie do YouTube encontrado. Faça login em music.youtube.com no navegador.")
                .into(),
        );
    }
    Ok(out)
}

/// Tries the browsers available on this machine and returns a raw cookie
/// header. Only names are used for deduplication, values never leave this
/// module except into RustyPipe's local cache.
pub fn import_browser_cookies() -> Result<String, String> {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    for (name, result) in [
        ("Brave", rookie::brave(Some(vec!["youtube.com".into()]))),
        ("Chrome", rookie::chrome(Some(vec!["youtube.com".into()]))),
        (
            "Chromium",
            rookie::chromium(Some(vec!["youtube.com".into()])),
        ),
        ("Firefox", rookie::firefox(Some(vec!["youtube.com".into()]))),
    ] {
        match result {
            Ok(cookies) if !cookies.is_empty() => {
                found.push((name, cookies));
            }
            Ok(_) => errors.push(crate::tr_fmt!("{name}: sem cookies do YouTube", "{name}: no YouTube cookies", "{name}: sin cookies de YouTube")),
            Err(err) => errors.push(format!("{name}: {err}")),
        }
    }
    let Some((_, cookies)) = found.first() else {
        return Err(crate::tr_fmt!(
            "Nenhuma sessão do YouTube encontrada. Abra music.youtube.com no navegador e faça login. ({})", "No YouTube session found. Open music.youtube.com in your browser and sign in. ({})", "No se encontró ninguna sesión de YouTube. Abre music.youtube.com en tu navegador e inicia sesión. ({})",
            errors.join(" · ")
        ));
    };
    let mut seen = HashSet::new();
    let mut header = String::new();
    for cookie in cookies {
        if !seen.insert(cookie.name.clone()) {
            continue;
        }
        if !header.is_empty() {
            header.push_str("; ");
        }
        header.push_str(&cookie.name);
        header.push('=');
        header.push_str(&cookie.value);
    }
    if header.is_empty() {
        Err(tr("Os cookies do YouTube vieram vazios.").into())
    } else {
        Ok(header)
    }
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("velqor")
}

pub fn audio_cache_path(video_id: &str) -> PathBuf {
    let safe: String = video_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    data_dir().join("audio").join(format!("{safe}.aac"))
}

fn cover_cache_path(id: &str) -> PathBuf {
    let safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    data_dir().join("covers").join(format!("{safe}.hq.img"))
}

fn secure_dir(path: &Path) {
    crate::storage::secure_dir(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_consulta_mais_recente_vale() {
        let latest = Latest::default();
        let first = latest.begin(0);
        let second = latest.begin(0);
        assert!(!latest.is_current(0, first), "a resposta velha deve ser descartada");
        assert!(latest.is_current(0, second));
    }

    #[test]
    fn tipos_de_consulta_nao_se_atrapalham() {
        let latest = Latest::default();
        let search = latest.begin(0);
        let artist = latest.begin(1);
        let _newer_artist = latest.begin(1);
        assert!(latest.is_current(0, search), "outra busca de artista não invalida a busca");
        assert!(!latest.is_current(1, artist));
    }

    #[test]
    fn acoes_da_conta_continuam_em_serie() {
        for cmd in [
            YtCommand::CheckAuth,
            YtCommand::Connect(String::new()),
            YtCommand::Disconnect,
            YtCommand::Rate { video_id: "x".into(), liked: true },
            YtCommand::SaveCollection { playlist_id: "p".into(), saved: true },
            YtCommand::FollowArtist { channel_id: "c".into(), follow: true },
        ] {
            assert_eq!(dispatch_of(&cmd), Dispatch::Serial, "{cmd:?}");
        }
    }

    #[test]
    fn consultas_de_leitura_rodam_em_paralelo() {
        assert_eq!(dispatch_of(&YtCommand::Search("a".into())), Dispatch::Latest(0));
        assert_eq!(dispatch_of(&YtCommand::LoadHome), Dispatch::Latest(5));
        assert_eq!(dispatch_of(&YtCommand::Durations(vec![])), Dispatch::Free);
        // Todo slot cabe no contador.
        for cmd in [
            YtCommand::Search(String::new()),
            YtCommand::Artist(String::new()),
            YtCommand::Album(String::new()),
            YtCommand::Playlist(String::new()),
            YtCommand::ArtistRadio(String::new()),
            YtCommand::LoadHome,
            YtCommand::LoadLiked,
            YtCommand::LoadHistory,
            YtCommand::Lyrics { video_id: String::new() },
            YtCommand::Comments { video_id: String::new() },
        ] {
            match dispatch_of(&cmd) {
                Dispatch::Latest(slot) => assert!(slot < LATEST_SLOTS),
                other => panic!("{cmd:?} deveria ser Latest, veio {other:?}"),
            }
        }
    }

    #[test]
    fn cookies_vazios_sao_recusados() {
        assert!(normalize_cookies("   ").is_err());
    }

    #[test]
    fn cabecalho_cookie_vira_netscape() {
        let out = normalize_cookies("Cookie: SID=abc; HSID=def").unwrap();
        assert!(out.starts_with("# Netscape HTTP Cookie File"));
        assert!(out.contains("\tSID\tabc"));
        assert!(out.contains("\tHSID\tdef"));
    }

    #[test]
    fn miniatura_quadrada_do_google_sobe_de_resolucao() {
        assert_eq!(
            hq_cover_url("https://lh3.googleusercontent.com/abc=w120-h120-l90-rj"),
            "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
        );
        assert_eq!(hq_cover_url("https://exemplo.com/a.jpg"), "https://exemplo.com/a.jpg");
    }
}
