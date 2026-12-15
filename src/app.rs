use crate::audio::AudioPlayer;
use crate::context::CtxMenu;
use crate::cover;
use crate::paint;
use crate::playback::Playback;
use crate::discord::Discord;
use crate::library;
use crate::model::{
    AlbumCard, AlbumView, AppSettings, ArtistCard, ArtistView, CommentView, PlaylistView,
    SearchResults, Track, TrackSource, UserPlaylist, ACCENT_PRESETS, BACKGROUND_PRESETS, DEFAULT_ACCENT,
    DEFAULT_BACKGROUND, DEFAULT_GLASS_OPACITY, THEME_VERSION,
};
use crate::mpris::{self, Mpris, MprisHost, NowPlaying};
use crate::storage::{load_history, load_playlists, load_settings, save_history, save_settings};
use crate::watch::LibraryWatcher;
use crate::ui::{
    self, alpha, button, fit, font, hex, icon, icon_button, lighten, mix, parse_hex,
    pill, text, text_center, text_right, ButtonKind, Icon, Theme, Weight,
};
use crate::ytmusic::{self, YtCommand, YtEvent, YtService};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

mod helpers;
mod immersive;
mod settings;
mod types;
mod wallpaper;
mod mpris_impl;
mod widgets;
use helpers::{greeting, local_lyrics, newest_tracks};
use wallpaper::{is_wallpaper_file, Wallpaper};
use widgets::{album_cards, fmt_duration, fmt_time, human_count, suggestion_row};
pub(crate) use widgets::{paint_track_list, TrackListHit};
pub(crate) use types::{
    CoverArt, CoverBitmap, Dock, LoadState, Page, Repeat, SearchTab, Shell, Splash, Tab,
};
pub(crate) const DOCK_W: f32 = types::DOCK_W;

pub(crate) const SIDEBAR_W: f32 = 206.0;
pub(crate) const SIDEBAR_X: f32 = 14.0;
pub(crate) const CONTENT_X: f32 = SIDEBAR_X + SIDEBAR_W + 18.0;
pub(crate) const RIGHT_PAD: f32 = 22.0;

pub struct VelqorApp {
    pub(crate) tracks: Vec<Track>,
    /// O que toca, se está tocando e em que segundo: estado próprio, não da UI.
    pub(crate) playback: Playback,
    pub(crate) selected: usize,
    pub(crate) audio: Option<AudioPlayer>,
    pub(crate) loaded_track: Option<String>,
    pub(crate) volume: f32,
    pub(crate) shuffle: bool,
    pub(crate) repeat: Repeat,
    pub(crate) settings: AppSettings,
    /// Observa as pastas da biblioteca para atualizar a lista sozinho.
    pub(crate) library_watcher: Option<LibraryWatcher>,
    /// Download do YouTube em andamento (faixa e destino final).
    pub(crate) pending_download: Option<(Track, PathBuf)>,
    pub(crate) settings_open: bool,
    pub(crate) tab: Tab,
    pub(crate) draft: AppSettings,
    pub(crate) folder_counts: Vec<usize>,
    /// Contagem de arquivos por pasta (e releitura da biblioteca) rodam em
    /// segundo plano: ler as tags de milhares de arquivos na thread da UI
    /// travava o player ao abrir os ajustes.
    pub(crate) cache_index: crate::cache::CacheIndex,
    pub(crate) cache_usage: u64,
    pub(crate) cache_pending: HashMap<String, Track>,
    pub(crate) cache_temp: Option<PathBuf>,
    pub(crate) cache_limit_text: String,
    pub(crate) cache_limit_gb: bool,
    pub(crate) stats: crate::stats::StatsStore,
    pub(crate) stats_kind: u8,
    pub(crate) stats_period: u8,
    pub(crate) stats_requested: HashSet<String>,
    pub(crate) listen_track: Option<Track>,
    pub(crate) listen_secs: f64,
    pub(crate) counts_rx: Option<Receiver<Vec<usize>>>,
    pub(crate) library_rx: Option<Receiver<Vec<Track>>>,
    pub(crate) add_folder: String,
    pub(crate) add_folder_focus: bool,
    pub(crate) accent_hex: String,
    pub(crate) bg_hex: String,
    pub(crate) search: String,
    pub(crate) search_focus: bool,
    pub(crate) suggest_terms: Vec<String>,
    pub(crate) suggest_artists: Vec<ArtistCard>,
    pub(crate) suggest_sent: Option<String>,
    pub(crate) suggest_changed_at: f64,
    pub(crate) suggest_open: bool,
    pub(crate) scrubbing: bool,
    pub(crate) resume_after_scrub: bool,
    pub(crate) spectrum: Vec<f32>,
    pub(crate) spec_time: f64,
    pub(crate) status: String,
    pub(crate) rng: u64,
    pub(crate) library_tracks: Vec<Track>,
    pub(crate) recent_added: Vec<Track>,
    pub(crate) page: Page,
    /// Página para onde o botão "Voltar" leva nas páginas de detalhe.
    pub(crate) back_page: Page,
    pub(crate) home_tracks: Vec<Track>,
    pub(crate) liked_tracks: Vec<Track>,
    pub(crate) remote_liked: Vec<Track>,
    pub(crate) dock: Dock,
    pub(crate) dock_track: Option<String>,
    /// Tela cheia de letras aberta?
    pub(crate) immersive: bool,
    /// Estilo karaokê (preenchimento palavra a palavra) na tela cheia.
    pub(crate) karaoke: bool,
    pub(crate) imm_lyric_last: Option<usize>,
    /// Disco da capa no modo letra: para fora ou recolhido, e o giro atual.
    pub(crate) disc_out: bool,
    pub(crate) disc_angle: f32,
    pub(crate) dock_lyric_last: Option<usize>,
    /// A letra atual já é a sincronizada (com tempo).
    pub(crate) synced_lyrics: bool,
    /// Ajuste de sincronia da faixa atual, em segundos (positivo atrasa a letra).
    pub(crate) lyric_offset: f64,
    /// Diferença (s) entre a duração da faixa e a da versão da letra.
    pub(crate) lyric_mismatch: Option<f64>,
    /// Artista que está sendo procurado pelo nome para abrir o perfil.
    pub(crate) pending_artist: Option<String>,
    pub(crate) lyrics: LoadState<String>,
    pub(crate) comments: LoadState<Vec<CommentView>>,
    pub(crate) local_history: Vec<Track>,
    pub(crate) remote_history: Vec<Track>,
    pub(crate) history_tracks: Vec<Track>,
    pub(crate) search_tracks: Vec<Track>,
    pub(crate) search_results: SearchResults,
    pub(crate) search_tab: SearchTab,
    pub(crate) artist_view: LoadState<ArtistView>,
    pub(crate) album_view: LoadState<AlbumView>,
    pub(crate) playlist_view: LoadState<PlaylistView>,
    pub(crate) yt: YtService,
    pub(crate) yt_connected: Option<bool>,
    pub(crate) yt_loading: bool,
    pub(crate) yt_error: Option<String>,
    pub(crate) connect_open: bool,
    pub(crate) cookie_input: String,
    pub(crate) cookie_auto_msg: Option<String>,
    pub(crate) login_pending: bool,
    pub(crate) login_tx: Sender<Result<String, String>>,
    pub(crate) login_rx: Receiver<Result<String, String>>,
    pub(crate) covers: HashMap<String, CoverArt>,
    /// Segunda cor de cada capa, usada como destaque no modo letra.
    pub(crate) cover_accents: HashMap<String, Color32>,
    pub(crate) cover_pending: HashSet<String>,
    pub(crate) cover_missing: HashSet<String>,
    pub(crate) cover_retries: HashMap<String, u8>,
    /// Instante a partir do qual uma capa que falhou pode ser pedida de novo.
    pub(crate) cover_retry_at: HashMap<String, f64>,
    pub(crate) cover_tx: Sender<(String, CoverBitmap)>,
    pub(crate) cover_rx: Receiver<(String, CoverBitmap)>,
    pub(crate) cover_backlog: std::collections::VecDeque<(String, CoverBitmap)>,
    pub(crate) stream_pending: Option<String>,
    pub(crate) streaming_track: Option<String>,
    pub(crate) wallpaper: Option<Wallpaper>,
    pub(crate) wallpaper_started: f64,
    pub(crate) wallpaper_input: String,
    pub(crate) mpris: Mpris,
    pub(crate) mpris_track: Option<String>,
    pub(crate) mpris_playing: bool,
    pub(crate) mpris_volume: f32,
    pub(crate) mpris_shuffle: bool,
    pub(crate) mpris_repeat: Repeat,
    pub(crate) mpris_synced_at: std::time::Instant,
    pub(crate) discord: Discord,
    pub(crate) discord_track: Option<String>,
    pub(crate) discord_playing: bool,
    pub(crate) discord_pos: f64,
    pub(crate) discord_at: std::time::Instant,
    pub(crate) logo_mark: egui::TextureHandle,
    pub(crate) shell: Shell,
    pub(crate) splash: Option<Splash>,
    /// Prazo do timer de sono (instante em que a reprodução deve parar).
    pub(crate) sleep_deadline: Option<std::time::Instant>,
    // Playlists do usuário e menu de contexto.
    pub(crate) user_playlists: Vec<UserPlaylist>,
    pub(crate) user_playlist_id: Option<String>,
    pub(crate) playlist_creating: bool,
    pub(crate) playlist_name: String,
    /// Nome em edição na página de uma playlist (id, texto).
    pub(crate) playlist_edit: Option<(String, String)>,
    /// Playlist aguardando confirmação para ser apagada.
    pub(crate) playlist_confirm_delete: Option<String>,
    pub(crate) playlist_dialog_focused: bool,
    pub(crate) pending_playlist_track: Option<Track>,
    pub(crate) ctx_menu: Option<CtxMenu>,
    /// Arrasto de reordenação da fila.
    pub(crate) queue_drag: Option<usize>,
    pub(crate) queue_drop: Option<usize>,
    /// Estado do seletor de cor nativo (acento).
    /// Quadros em que a UI foi desenhada e valor visto no `logic` anterior.
    /// Quando não muda, a janela está oculta e o eframe só chama `logic`.
    pub(crate) ui_frames: u64,
    pub(crate) logic_saw_ui: u64,
}

impl VelqorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::install_fonts(&cc.egui_ctx);
        let first_run = !crate::storage::config_dir().join("settings.json").exists();
        let mut settings = load_settings();
        let mut scan_dirs = settings.scan_dirs.clone();
        if first_run && scan_dirs.is_empty() {
            if let Some(home) =
                dirs::audio_dir().or_else(|| dirs::home_dir().map(|h| h.join("Music")))
            {
                if home.exists() {
                    scan_dirs.push(home);
                }
            }
        }
        settings.scan_dirs = scan_dirs.clone();
        settings.theme_version = THEME_VERSION;
        save_settings(&settings);

        let library_watcher = LibraryWatcher::new(&scan_dirs);
        let mut tracks = crate::index::open_library(&scan_dirs);
        if tracks.is_empty() {
            tracks = Track::demo();
        }
        let demos = tracks
            .first()
            .map(|t| t.id.starts_with("demo"))
            .unwrap_or(false);

        let audio = AudioPlayer::new();
        if let Some(a) = &audio {
            a.volume(settings.volume);
            a.set_eq(settings.eq_enabled, settings.eq_gains, settings.normalize);
        }
        let spectrum = vec![0.0; 84];
        let library_tracks = tracks.clone();
        let recent_added = newest_tracks(&library_tracks, 8);
        // Reabre na última faixa tocada. Se ela não estiver mais na biblioteca
        // (ou for do YouTube Music), entra na frente da fila em vez de ser
        // perdida.
        let mut selected = if demos && tracks.len() > 2 { 2 } else { 0 };
        if let Some(last) = settings.last_track.clone() {
            match tracks.iter().position(|t| t.id == last.id) {
                Some(pos) => selected = pos,
                None => {
                    tracks.insert(0, last);
                    selected = 0;
                }
            }
        }
        let (cover_tx, cover_rx) = channel();
        let (login_tx, login_rx) = channel();
        let yt = YtService::new();
        yt.send(YtCommand::CheckAuth);
        let wallpaper = settings
            .wallpaper
            .as_deref()
            .and_then(|path| Wallpaper::load(&cc.egui_ctx, path));
        let wallpaper_input = settings
            .wallpaper
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let local_history = load_history();
        let load_logo = |name: &str, bytes: &[u8]| {
            let image = image::load_from_memory(bytes)
                .expect("ícone embutido inválido")
                .to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
            cc.egui_ctx
                .load_texture(name, pixels, egui::TextureOptions::LINEAR)
        };
        let logo_mark = load_logo("velqor-mark", include_bytes!("../assets/velqor-mark.png"));
        let splash = Some(Splash::new());

        let mut app = Self {
            library_tracks,
            recent_added,
            playback: Playback {
                track: tracks.get(selected).cloned(),
                ..Playback::default()
            },
            tracks,
            selected,
            audio,
            loaded_track: None,
            volume: settings.volume,
            shuffle: false,
            repeat: Repeat::Off,
            settings_open: false,
            tab: Tab::Appearance,
            draft: settings.clone(),
            folder_counts: Vec::new(),
            cache_index: crate::cache::load_index(),
            cache_usage: 0,
            cache_pending: HashMap::new(),
            cache_temp: None,
            cache_limit_text: String::new(),
            cache_limit_gb: true,
            stats: crate::stats::StatsStore::load(),
            stats_kind: 0,
            stats_period: 0,
            stats_requested: HashSet::new(),
            listen_track: None,
            listen_secs: 0.0,
            counts_rx: None,
            library_rx: None,
            add_folder: String::new(),
            add_folder_focus: false,
            accent_hex: hex(settings.accent),
            bg_hex: hex(settings.background),
            search: String::new(),
            search_focus: false,
            suggest_terms: Vec::new(),
            suggest_artists: Vec::new(),
            suggest_sent: None,
            suggest_changed_at: 0.0,
            suggest_open: false,
            scrubbing: false,
            resume_after_scrub: false,
            spectrum,
            spec_time: 0.0,
            status: "Ajustes salvos".into(),
            rng: 0x9e37_79b9_7f4a_7c15,
            page: Page::Home,
            back_page: Page::Home,
            home_tracks: Vec::new(),
            liked_tracks: Vec::new(),
            remote_liked: crate::storage::load_liked_tracks(),
            dock: Dock::Queue,
            dock_track: None,
            immersive: false,
            karaoke: true,
            imm_lyric_last: None,
            disc_out: true,
            disc_angle: 0.0,
            dock_lyric_last: None,
            synced_lyrics: false,
            lyric_offset: 0.0,
            lyric_mismatch: None,
            pending_artist: None,
            lyrics: LoadState::Idle,
            comments: LoadState::Idle,
            local_history: local_history.clone(),
            remote_history: Vec::new(),
            history_tracks: local_history,
            search_tracks: Vec::new(),
            search_results: SearchResults::default(),
            search_tab: SearchTab::All,
            artist_view: LoadState::Idle,
            album_view: LoadState::Idle,
            playlist_view: LoadState::Idle,
            yt,
            yt_connected: None,
            yt_loading: false,
            yt_error: None,
            connect_open: false,
            cookie_input: String::new(),
            cookie_auto_msg: None,
            login_pending: false,
            login_tx,
            login_rx,
            covers: HashMap::new(),
            cover_accents: HashMap::new(),
            cover_pending: HashSet::new(),
            cover_missing: HashSet::new(),
            cover_retries: HashMap::new(),
            cover_retry_at: HashMap::new(),
            cover_tx,
            cover_rx,
            cover_backlog: std::collections::VecDeque::new(),
            stream_pending: None,
            streaming_track: None,
            wallpaper,
            wallpaper_started: 0.0,
            wallpaper_input,
            mpris: Mpris::start(),
            mpris_track: None,
            mpris_playing: false,
            mpris_volume: settings.volume,
            mpris_shuffle: false,
            mpris_repeat: Repeat::Off,
            mpris_synced_at: std::time::Instant::now(),
            discord: Discord::start(),
            discord_track: None,
            discord_playing: false,
            discord_pos: 0.0,
            discord_at: std::time::Instant::now(),
            ui_frames: 0,
            logic_saw_ui: 0,
            logo_mark,
            shell: Shell::default(),
            splash,
            sleep_deadline: None,
            user_playlists: load_playlists(),
            user_playlist_id: None,
            playlist_creating: false,
            playlist_name: String::new(),
            playlist_edit: None,
            playlist_confirm_delete: None,
            playlist_dialog_focused: false,
            pending_playlist_track: None,
            ctx_menu: None,
            queue_drag: None,
            queue_drop: None,
            settings,
            library_watcher,
            pending_download: None,
        };
        app.cache_startup();
        // Confere em segundo plano o que mudou nas pastas com o app fechado.
        app.reload_library();
        app
    }

    fn theme(&self) -> Theme {
        Theme::new(self.settings.accent, self.settings.background)
    }

    /// Avança a animação de abertura. Devolve `Some(alpha)` enquanto ela estiver
    /// em cena (1.0 = totalmente visível) e `None` quando terminou.
    fn step_splash(&mut self, ctx: &egui::Context) -> Option<f32> {
        let (total, fade_done, alpha) = {
            let Some(splash) = self.splash.as_mut() else {
                return None;
            };
            let now = ctx.input(|i| i.time);
            let total = splash.frame_count() as f32 / crate::splash::FPS;
            let started = *splash.started.get_or_insert(now);
            let skip = ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { pressed: true, .. }
                            | egui::Event::PointerButton { pressed: true, .. }
                    )
                })
            });
            if skip {
                splash.started = Some(now - total as f64);
            }
            let elapsed = (now - splash.started.unwrap_or(started)) as f32;
            let idx = (elapsed * crate::splash::FPS) as usize;
            let idx = idx.min(splash.frame_count().saturating_sub(1));
            if idx != splash.index || splash.texture.is_none() {
                if let Some(image) = crate::splash::decode(idx) {
                    match &mut splash.texture {
                        Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                        None => {
                            splash.texture = Some(ctx.load_texture(
                                "velqor-splash",
                                image,
                                egui::TextureOptions::LINEAR,
                            ))
                        }
                    }
                    splash.index = idx;
                }
            }
            let fade = ((elapsed - total) / crate::splash::FADE).clamp(0.0, 1.0);
            let alpha = 1.0 - fade;
            (total, fade >= 1.0, alpha)
        };
        if fade_done {
            self.splash = None;
            return None;
        }
        ctx.request_repaint();
        let _ = total;
        Some(alpha)
    }

    /// Pinta o quadro da animação de abertura com alpha (1 = visível).
    fn paint_splash(&self, p: &egui::Painter, screen: Rect, theme: &Theme, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let Some(splash) = &self.splash else {
            return;
        };
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        p.rect_filled(screen, CornerRadius::same(0), ui::alpha(theme.bg, a));
        let green = Color32::from_rgb(0x85, 0xFF, 0x85);
        let side = (screen.width().min(screen.height()) * 0.44).clamp(170.0, 320.0);
        let center = screen.center();
        p.circle_filled(center, side * 0.95, ui::alpha(green, (14.0 * alpha) as u8));
        p.circle_filled(center, side * 0.68, ui::alpha(green, (20.0 * alpha) as u8));
        if let Some(tex) = &splash.texture {
            p.image(
                tex.id(),
                Rect::from_center_size(center, Vec2::splat(side)),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_white_alpha(a),
            );
        }
    }

    /// Monta a paleta dos painéis: a capa entra pelo matiz, mas com peso
    /// proporcional à saturação dela (capa cinza não apaga o destaque) e o
    /// resultado é preso numa faixa de saturação/brilho para não ficar
    /// lamacento.
    fn build_shell(&self, theme: &Theme) -> Shell {
        // Cores dinâmicas desligadas: painéis e cards ficam só com o destaque.
        let cover = if self.settings.dynamic_colors {
            self.current_cover().map(|(_, c)| c).unwrap_or(theme.accent)
        } else {
            theme.accent
        };
        let (_, sat, _) = ui::rgb_to_hsv(cover);
        let weight = 0.25 + 0.45 * sat.clamp(0.0, 1.0);
        let base = mix(theme.accent, cover, weight);
        Shell {
            cover,
            colorful: mix(cover, theme.accent, 0.50),
            tint: ui::tuned(base, (0.32, 0.56), (0.34, 0.50)),
        }
    }

    /// Fundo dos painéis do app (sidebar, conteúdo, fila e player): todos usam
    /// a mesma tinta, em degradê vertical para dar profundidade à superfície.
    /// No modo vidro a tinta fica sobre um véu escuro (o papel de parede
    /// aparece, mas o texto continua legível) e o véu acompanha a opacidade.
    fn paint_shell(&self, p: &egui::Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
        let shell = self.shell;
        let r = radius.nw.max(radius.ne).max(radius.sw).max(radius.se);
        let (stroke_alpha, highlight) = if self.settings.glass {
            let k = self.settings.glass_opacity.clamp(0.0, 1.0);
            p.rect_filled(rect, radius, alpha(theme.bg, (140.0 + k * 100.0) as u8));
            ui::gradient_round(
                p,
                rect,
                r,
                alpha(shell.tint, (104.0 + k * 40.0) as u8),
                alpha(shell.tint, (26.0 + k * 26.0) as u8),
            );
            (58, 26)
        } else {
            ui::gradient_round(
                p,
                rect,
                r,
                mix(theme.panel, shell.tint, 0.34),
                mix(theme.bg, shell.tint, 0.12),
            );
            (46, 16)
        };
        p.hline(
            rect.x_range().shrink(r as f32),
            rect.top() + 1.0,
            Stroke::new(1.0, alpha(shell.tint, highlight)),
        );
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, alpha(shell.tint, stroke_alpha)),
            StrokeKind::Inside,
        );
    }

    fn apply_wallpaper(&mut self, ctx: &egui::Context, raw: &str) {
        let raw = raw.trim();
        if raw.is_empty() {
            self.clear_wallpaper();
            return;
        }
        let mut path = PathBuf::from(raw);
        if let Some(rest) = raw.strip_prefix("~/") {
            if let Some(home) = dirs::home_dir() {
                path = home.join(rest);
            }
        }
        if !path.is_file() {
            self.set_status("Arquivo de papel de parede não encontrado");
            return;
        }
        match Wallpaper::load(ctx, &path) {
            Some(wallpaper) => {
                self.wallpaper = Some(wallpaper);
                self.wallpaper_started = ctx.input(|i| i.time);
                self.wallpaper_input = path.to_string_lossy().into_owned();
                self.settings.wallpaper = Some(path.clone());
                self.draft.wallpaper = Some(path);
                save_settings(&self.settings);
                self.set_status("Papel de parede aplicado");
            }
            None => self.set_status("Não consegui abrir essa imagem"),
        }
    }

    fn clear_wallpaper(&mut self) {
        self.wallpaper = None;
        self.wallpaper_input.clear();
        self.settings.wallpaper = None;
        self.draft.wallpaper = None;
        save_settings(&self.settings);
        self.set_status("Papel de parede removido");
    }

    pub(crate) fn set_status(&mut self, value: impl Into<String>) {
        self.status = value.into();
    }

    pub(crate) fn current(&self) -> Option<&Track> {
        self.playback.track
            .as_ref()
            .or_else(|| self.tracks.get(self.selected))
    }

    /// Guarda a faixa atual para o app reabrir nela. Só grava quando muda.
    fn remember_last_track(&mut self) {
        let current = self.current().cloned();
        let same = match (&current, &self.settings.last_track) {
            (Some(a), Some(b)) => a.id == b.id,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.settings.last_track = current.clone();
        self.draft.last_track = current;
        save_settings(&self.settings);
    }

    fn duration(&self) -> f64 {
        self.current().map(|t| t.duration).unwrap_or(1.0).max(1.0)
    }

    fn is_real(&self) -> bool {
        self.current()
            .map(|t| t.path.exists() || self.streaming_track.as_deref() == Some(t.id.as_str()))
            .unwrap_or(false)
    }

    /// A reprodução foi pedida, mas o áudio ainda não existe (faixa do YouTube
    /// baixando). Nesse estado a interface mostra um círculo girando e o
    /// relógio não anda, em vez de fingir que a música está tocando.
    pub(crate) fn is_buffering(&self) -> bool {
        if !self.playback.playing {
            return false;
        }
        let Some(t) = self.current() else {
            return false;
        };
        if t.source != TrackSource::YouTube {
            return false;
        }
        let has_audio = t.path.exists() || self.streaming_track.as_deref() == Some(t.id.as_str());
        !has_audio || self.loaded_track.as_deref() != Some(t.id.as_str())
    }

    fn cancel_stream_if_local(&mut self) {
        let remote = self
            .current()
            .map(|t| t.source == TrackSource::YouTube && !t.path.exists())
            .unwrap_or(false);
        if !remote {
            self.yt.send(YtCommand::CancelStream);
            self.stream_pending = None;
        }
    }

    fn open_settings(&mut self) {
        self.draft = self.settings.clone();
        self.accent_hex = hex(self.draft.accent);
        self.bg_hex = hex(self.draft.background);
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

    fn close_settings(&mut self, save: bool) {
        if save {
            let changed_dirs = self.draft.scan_dirs != self.settings.scan_dirs;
            self.draft.volume = self.volume;
            self.draft.theme_version = THEME_VERSION;
            self.settings = self.draft.clone();
            if let Some(a) = &self.audio {
                a.set_eq(
                    self.settings.eq_enabled,
                    self.settings.eq_gains,
                    self.settings.normalize,
                );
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
                self.library_watcher = LibraryWatcher::new(&self.settings.scan_dirs);
                self.reload_library();
            }
            self.set_status("Ajustes salvos");
        } else {
            if let Some(a) = &self.audio {
                a.volume(self.settings.volume);
                a.set_eq(
                    self.settings.eq_enabled,
                    self.settings.eq_gains,
                    self.settings.normalize,
                );
            }
            self.volume = self.settings.volume;
            self.set_status("Alterações descartadas");
        }
        self.settings_open = false;
        self.add_folder_focus = false;
    }

    fn refresh_counts(&mut self) {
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

    fn poll_library(&mut self) {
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

    fn add_folder_path(&mut self, raw: &str) {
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
            self.set_status("Pasta não encontrada");
            return;
        }
        if self.draft.scan_dirs.iter().any(|d| d == &path) {
            self.set_status("Essa pasta já está na biblioteca");
            return;
        }
        self.draft.scan_dirs.push(path);
        self.refresh_counts();
        self.add_folder.clear();
        self.add_folder_focus = false;
        self.set_status("Pasta adicionada");
    }

    /// Relê as pastas em segundo plano; o resultado entra em `apply_library`.
    fn reload_library(&mut self) {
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
    fn apply_library(&mut self, mut tracks: Vec<Track>) {
        if tracks.is_empty() {
            tracks = Track::demo();
        }
        self.recent_added = newest_tracks(&tracks, 8);
        self.library_tracks = tracks;
        if self.page == Page::Local {
            let current_id = self.current().map(|t| t.id.clone());
            self.tracks = self.library_tracks.clone();
            let found = current_id.and_then(|id| self.tracks.iter().position(|t| t.id == id));
            match found {
                Some(pos) => self.selected = pos,
                None if self.selected >= self.tracks.len() => self.selected = 0,
                None => {}
            }
        }
    }

    pub(crate) fn ensure_loaded(&mut self) {
        let Some(track) = self.current().cloned() else {
            return;
        };
        if self.loaded_track.as_deref() == Some(track.id.as_str()) {
            return;
        }
        if !track.path.exists() {
            if track.source == TrackSource::YouTube {
                self.request_stream(&track);
            }
            return;
        }
        self.loaded_track = Some(track.id.clone());
        self.cache_touch(&track);
        if let Some(audio) = &mut self.audio {
            if audio.load(&track.path) {
                audio.volume(self.volume);
                audio.set_speed(self.settings.playback_speed);
                if self.playback.playing {
                    audio.play();
                } else {
                    audio.pause();
                }
            }
        }
    }

    fn toggle_play(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        self.playback.toggle();
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            if self.playback.playing {
                a.play();
            } else {
                a.pause();
            }
        }
        let pending = self
            .current()
            .map(|t| t.source == TrackSource::YouTube && !t.path.exists())
            .unwrap_or(false);
        self.set_status(if pending {
            "Carregando do YouTube…"
        } else if self.playback.playing {
            "Reproduzindo"
        } else {
            "Pausado"
        });
    }

    /// Toca uma faixa de qualquer seção da tela inicial sem sair dela,
    /// alinhando apenas a fila para que os controles continuem coerentes.
    pub(crate) fn play_track_now(&mut self, track: Track) {
        if track.source == TrackSource::Local {
            self.tracks = self.library_tracks.clone();
        } else if !self.tracks.iter().any(|t| t.id == track.id) {
            self.tracks = self.home_tracks.clone();
        }
        if !self.tracks.iter().any(|t| t.id == track.id) {
            self.tracks.insert(0, track.clone());
        }
        let Some(index) = self.tracks.iter().position(|t| t.id == track.id) else {
            return;
        };
        self.selected = index;
        self.playback.start(Some(track));
        self.record_history();
        self.loaded_track = None;
        self.streaming_track = None;
        self.cancel_stream_if_local();
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    pub(crate) fn play_queue(&mut self, list: Vec<Track>, index: usize, page: Page) {
        if list.is_empty() {
            return;
        }
        self.set_page(page);
        self.tracks = list;
        self.select(index.min(self.tracks.len().saturating_sub(1)));
    }

    fn library_stats(&self) -> String {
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
        format!(
            "{} faixas · {} álbuns · {} artistas",
            self.library_tracks.len(),
            albums.len(),
            artists.len()
        )
    }

    fn select(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        // Mesmo índice não é mesma faixa: ao abrir outra lista, a posição 0 pode
        // ser uma música diferente da que está tocando (o clique era ignorado).
        let same_track = self.playback.track.as_ref().map(|t| t.id.as_str())
            == self.tracks.get(index).map(|t| t.id.as_str());
        if index == self.selected && same_track {
            if !self.playback.playing {
                self.playback.resume();
                self.ensure_loaded();
                if let Some(a) = &self.audio {
                    a.play();
                }
            }
            return;
        }
        self.selected = index;
        self.playback.start(self.tracks.get(index).cloned());
        self.record_history();
        self.loaded_track = None;
        self.streaming_track = None;
        self.cancel_stream_if_local();
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    pub(crate) fn next_random(&mut self) -> u64 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng >> 33
    }

    fn step_track(&mut self, delta: i32) {
        if self.tracks.is_empty() {
            return;
        }
        let len = self.tracks.len();
        let next = if delta > 0 {
            if self.shuffle {
                self.rng = self
                    .rng
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let mut n = ((self.rng >> 33) as usize) % len;
                if len > 1 && n == self.selected {
                    n = (n + 1) % len;
                }
                n
            } else {
                (self.selected + 1) % len
            }
        } else {
            (self.selected + len - 1) % len
        };
        self.selected = next;
        self.playback.switch(self.tracks.get(next).cloned());
        self.loaded_track = None;
        self.streaming_track = None;
        self.cancel_stream_if_local();
        if self.playback.playing {
            self.record_history();
            self.ensure_loaded();
            if let Some(a) = &self.audio {
                a.play();
            }
        }
    }

    /// Grava a faixa atual no histórico local (usado pelo Histórico do app).
    fn record_history(&mut self) {
        let Some(track) = self.current().cloned() else {
            return;
        };
        self.local_history.retain(|t| t.id != track.id);
        self.local_history.insert(0, track);
        self.local_history.truncate(100);
        save_history(&self.local_history);
        self.refresh_history();
    }

    fn refresh_history(&mut self) {
        let mut merged = self.local_history.clone();
        for track in &self.remote_history {
            if !merged.iter().any(|t| t.id == track.id) {
                merged.push(track.clone());
            }
        }
        self.history_tracks = merged;
    }

    fn is_liked(&self, id: &str) -> bool {
        self.settings.liked.iter().any(|liked| liked == id)
            || self.remote_liked.iter().any(|track| track.id == id)
    }

    /// Curtidas do app (locais e do YouTube) + as curtidas da conta, sem
    /// duplicar. É o que a página Curtidas mostra.
    fn refresh_liked(&mut self) {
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

    fn toggle_like(&mut self) {
        let Some(track) = self.current().cloned() else {
            self.set_status("Nada tocando para curtir");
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
                "Curtindo no YouTube Music…"
            } else {
                "Removendo a curtida no YouTube Music…"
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
                "Adicionada às músicas curtidas"
            } else {
                "Removida das músicas curtidas"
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

    /// Carrega letra/comentários da faixa atual quando ela muda.
    fn sync_dock(&mut self) {
        let id = self.current().map(|t| t.id.clone());
        if id == self.dock_track {
            return;
        }
        self.dock_track = id;
        self.imm_lyric_last = None;
        self.dock_lyric_last = None;
        self.synced_lyrics = false;
        self.lyric_mismatch = None;
        self.lyric_offset = id_for_offset(&self.settings, self.dock_track.as_deref());
        self.lyrics = LoadState::Idle;
        self.comments = LoadState::Idle;
        let Some(track) = self.current().cloned() else {
            self.lyrics = LoadState::Failed("Nada tocando.".into());
            self.comments = LoadState::Failed("Nada tocando.".into());
            return;
        };
        match track.video_id.clone() {
            Some(video_id) => {
                self.lyrics = LoadState::Loading;
                self.comments = LoadState::Loading;
                self.yt.send(YtCommand::Lyrics {
                    video_id: video_id.clone(),
                });
                self.yt.send(YtCommand::Comments { video_id });
            }
            None => {
                self.lyrics = match local_lyrics(&track.path) {
                    Some(body) => LoadState::Ready(body),
                    None => LoadState::Failed(
                        "Sem letra para esta faixa. Coloque um arquivo .lrc ao lado do áudio."
                            .into(),
                    ),
                };
                self.comments = LoadState::Failed(
                    "Comentários só estão disponíveis para faixas do YouTube Music.".into(),
                );
            }
        }
        // A letra do YouTube Music não tem tempo. Busca uma sincronizada
        // (LRC) para o destaque da linha e o karaokê, a menos que o .lrc
        // local já seja sincronizado.
        let already_synced = matches!(&self.lyrics, LoadState::Ready(b)
            if crate::lyrics::ParsedLyrics::parse(b).timed);
        if already_synced {
            self.synced_lyrics = true;
        } else {
            self.yt.send(YtCommand::SyncedLyrics {
                track_id: track.id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration: track.duration,
            });
        }
    }

    /// A faixa terminou. A posição serve de referência, mas em áudios do
    /// YouTube a duração dos metadados costuma ser maior que o áudio real: a
    /// posição para antes do fim e a faixa nunca avançaria. Por isso também
    /// olhamos se o sink do rodio esgotou (fim real do áudio).
    fn reached_end(&self) -> bool {
        if self.tracks.is_empty() {
            return false;
        }
        if self.playback.position >= self.duration() - 0.04 {
            return true;
        }
        self.is_real()
            && self.loaded_track.is_some()
            && self.playback.position > 0.5
            && self.audio.as_ref().map(|a| a.finished()).unwrap_or(false)
    }

    fn on_track_end(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        self.scrubbing = false;
        match self.repeat {
            Repeat::One => {
                self.flush_listening();
                self.restart_current()
            }
            Repeat::Off if self.selected + 1 >= self.tracks.len() => {
                // O sink do rodio fica esgotado depois do fim: descarrega a faixa
                // para que o próximo play carregue o arquivo do zero em vez de
                // pular direto para o final de novo.
                self.playback.stop();
                self.loaded_track = None;
                self.streaming_track = None;
                self.cancel_stream_if_local();
                if let Some(a) = &self.audio {
                    a.pause();
                }
                self.set_status("Fim da fila");
            }
            _ => self.step_track(1),
        }
    }

    /// Recarrega a faixa atual do zero. O sink esgotado não aceita seek, então
    /// reiniciar exige abrir o arquivo novamente.
    fn restart_current(&mut self) {
        self.playback.replay();
        self.loaded_track = None;
        self.streaming_track = None;
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    fn seek_to(&mut self, secs: f64) {
        let dur = self.duration();
        self.playback.position = secs.clamp(0.0, dur);
        if self.playback.position >= dur - 0.05 {
            // Deixa o fim ser tratado como fim de faixa (pausa/repetição).
            return;
        }
        if self.is_real() {
            self.ensure_loaded();
            if let Some(a) = &self.audio {
                if !a.seek(self.playback.position) {
                    self.set_status("A busca fica disponível quando o download terminar");
                }
            }
        }
    }

    fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if let Some(a) = &self.audio {
            a.volume(self.volume);
        }
        if self.settings_open {
            self.draft.volume = self.volume;
        } else {
            self.settings.volume = self.volume;
        }
    }

    fn set_playback_speed(&mut self, v: f32) {
        let v = v.clamp(0.5, 2.0);
        self.settings.playback_speed = v;
        if self.settings_open {
            self.draft.playback_speed = v;
        }
        if let Some(a) = &self.audio {
            a.set_speed(v);
        }
    }

    fn request_stream(&mut self, track: &Track) {
        if self.stream_pending.as_deref() == Some(track.id.as_str()) {
            return;
        }
        let Some(video_id) = track.video_id.clone() else {
            self.set_status("Faixa do YouTube sem ID");
            return;
        };
        self.stream_pending = Some(track.id.clone());
        self.cache_note_stream(track);
        self.yt.send(YtCommand::Stream {
            video_id,
            path: track.path.clone(),
        });
        self.set_status("Baixando áudio do YouTube…");
    }

    fn start_google_login(&mut self) {
        if self.login_pending {
            self.set_status("Login do Google já está aberto");
            return;
        }
        let helper = std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name("velqor-login"));
        let Some(helper) = helper else {
            self.yt_error = Some("Não foi possível localizar o login do Google.".into());
            return;
        };
        if !helper.exists() {
            self.yt_error = Some(format!(
                "Componente de login não encontrado: {}",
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
        self.cookie_auto_msg = Some("Abrindo janela de login do Google…".into());
        self.yt_error = None;
        self.set_status("Abrindo login do Google…");
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let mut child = std::process::Command::new(&helper)
                    .arg("--output")
                    .arg(&output_clone)
                    .arg("--data-dir")
                    .arg(&data_dir)
                    .spawn()
                    .map_err(|e| format!("Não foi possível abrir o login do Google: {e}"))?;
                let status = child
                    .wait()
                    .map_err(|e| format!("Falha ao aguardar o login do Google: {e}"))?;
                if !status.success() && !output_clone.exists() {
                    return Err("Login do Google cancelado ou falhou.".into());
                }
                let cookies = std::fs::read_to_string(&output_clone)
                    .map_err(|_| "Nenhum cookie foi capturado do login do Google.".to_string())?;
                if cookies.trim().is_empty() {
                    return Err("Nenhum cookie foi capturado do login do Google.".into());
                }
                Ok(cookies)
            })();
            let _ = tx.send(result);
        });
    }

    fn set_remote_tracks(&mut self, page: Page, tracks: Vec<Track>) {
        match page {
            Page::Home => self.home_tracks = tracks.clone(),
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

    fn load_page(&mut self, page: Page) {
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
    fn remember_back_page(&mut self) {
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
            self.set_status("Esta faixa não tem artista");
            return;
        }
        self.pending_artist = Some(name.clone());
        self.yt_loading = true;
        self.yt.send(YtCommand::Search(name));
        self.set_status("Procurando o artista…");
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

    fn open_playlist(&mut self, id: String) {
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

    fn poll_yt(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        while let Some(event) = self.yt.try_recv() {
            events.push(event);
        }
        for event in events {
            match event {
                YtEvent::AuthStatus(ok) => {
                    self.yt_connected = Some(ok);
                    if ok && self.page != Page::Local {
                        self.load_page(self.page);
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
                            self.set_status("Curtidas antigas enviadas para o YouTube Music");
                        }
                    }
                }
                YtEvent::AuthResult(Ok(())) => {
                    self.yt_connected = Some(true);
                    self.connect_open = false;
                    self.cookie_input.clear();
                    self.cookie_auto_msg = None;
                    self.yt_error = None;
                    self.set_status("YouTube Music conectado");
                    if self.page != Page::Local {
                        self.load_page(self.page);
                    }
                }
                YtEvent::AuthResult(Err(err)) => {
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
                        None => self.set_status("Artista não encontrado no YouTube Music"),
                    }
                }
                YtEvent::Search(results) => {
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
                            self.yt_error = Some(err.clone());
                            self.playlist_view = LoadState::Failed(err);
                        }
                    }
                }
                YtEvent::ArtistRadio(result) => match result {
                    Ok(tracks) if !tracks.is_empty() => {
                        self.play_queue(tracks, 0, self.page);
                        self.set_status("Rádio do artista iniciada");
                    }
                    Ok(_) => {
                        self.set_status("O YouTube não retornou faixas para esta rádio");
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
                YtEvent::ArtistSuggestions { query, artists } => {
                    if self.search.trim() == query.trim() {
                        self.suggest_artists = artists;
                    }
                }
                YtEvent::Home(tracks) => self.set_remote_tracks(Page::Home, tracks),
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
                            "Curtida salva na sua conta"
                        } else {
                            "Curtida removida da sua conta"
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
                        "Salvo na sua biblioteca"
                    } else {
                        "Removido da sua biblioteca"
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
                        "Seguindo artista na sua conta"
                    } else {
                        "Deixou de seguir o artista"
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
                            (None, None) => LoadState::Failed("Letra indisponível".into()),
                        };
                    }
                }
                YtEvent::SyncedLyrics { track_id, body, lrc_duration } => {
                    let is_current = self.current().map(|t| t.id.as_str()) == Some(track_id.as_str());
                    if let (true, Some(body)) = (is_current, body) {
                        if crate::lyrics::ParsedLyrics::parse(&body).timed {
                            self.lyrics = LoadState::Ready(body);
                            self.synced_lyrics = true;
                            let own = self.duration();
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
                                LoadState::Failed("Nenhum comentário nesta faixa".into())
                            }
                            None => LoadState::Ready(items),
                        };
                    }
                }
                YtEvent::History(tracks) => self.set_remote_tracks(Page::History, tracks),
                YtEvent::StreamPartial {
                    id,
                    part,
                    final_path,
                } => {
                    if self.stream_pending.as_deref() == Some(id.as_str()) {
                        self.stream_pending = None;
                    }
                    if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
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
                            self.set_status("Reproduzindo do YouTube");
                        } else {
                            self.streaming_track = None;
                            self.loaded_track = None;
                            let err = "Não consegui iniciar o áudio do YouTube".to_string();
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
                                "O áudio baixou, mas o arquivo não foi encontrado.".to_string();
                            self.yt_error = Some(err.clone());
                            self.set_status(err);
                        }
                        Ok(()) => {
                            self.cache_on_ready(&id, &path);
                            // Download pedido pelo menu de contexto.
                            if let Some((track, dest)) = self.pending_download.clone() {
                                if track.id == id {
                                    self.pending_download = None;
                                    let saved = std::fs::copy(&path, &dest).is_ok();
                                    self.set_status(if saved {
                                        format!("Baixado em {}", dest.display())
                                    } else {
                                        "Falha ao salvar o download".into()
                                    });
                                    if saved {
                                        self.reload_library();
                                    }
                                }
                            }
                            if self.streaming_track.as_deref() == Some(id.as_str()) {
                                self.streaming_track = None;
                                if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
                                    self.set_status("Reproduzindo do YouTube");
                                }
                            } else if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
                                self.loaded_track = None;
                                self.ensure_loaded();
                                if self.playback.playing {
                                    if let Some(audio) = &self.audio {
                                        audio.play();
                                    }
                                }
                                self.set_status("Reproduzindo do YouTube");
                            }
                        }
                        Err(err) => {
                            if self
                                .pending_download
                                .as_ref()
                                .map(|(track, _)| track.id == id)
                                .unwrap_or(false)
                            {
                                self.pending_download = None;
                                self.set_status(format!("Falha no download: {err}"));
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
                    let tx = self.cover_tx.clone();
                    std::thread::spawn(move || {
                        mpris::cache_art(&id, &bytes);
                        let bitmap = cover::process_cover(&bytes, !id.starts_with("art-"));
                        let _ = tx.send((id, bitmap));
                    });
                }
                YtEvent::CoverFailed { id, .. } => {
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
                        Some("Login do Google concluído. Clique em Conectar.".into());
                    self.yt_error = None;
                    self.yt_loading = true;
                    self.yt.send(YtCommand::Connect(self.cookie_input.clone()));
                    self.set_status("Login do Google concluído");
                }
                Err(err) => {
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

    /// Baixa uma imagem qualquer (capa de álbum, foto de artista) usando o
    /// mesmo cache de capas das faixas.
    pub(crate) fn ensure_image(&mut self, id: &str, url: Option<&str>) {
        if self.covers.contains_key(id)
            || self.cover_pending.contains(id)
            || self.cover_missing.contains(id)
        {
            return;
        }
        if self
            .cover_retry_at
            .get(id)
            .is_some_and(|at| self.spec_time < *at)
        {
            return;
        }
        self.cover_pending.insert(id.to_string());
        if let Some(url) = url {
            *self.cover_retries.entry(id.to_string()).or_insert(0) += 1;
            self.yt.send(YtCommand::Cover {
                id: id.to_string(),
                url: url.to_string(),
            });
        } else {
            self.cover_pending.remove(id);
            self.cover_missing.insert(id.to_string());
        }
    }

    pub(crate) fn ensure_cover(&mut self, track: &Track) {
        if self.covers.contains_key(&track.id) || self.cover_pending.contains(&track.id) {
            return;
        }
        if self
            .cover_retry_at
            .get(&track.id)
            .is_some_and(|at| self.spec_time < *at)
        {
            return;
        }
        // A mesma faixa chega sem capa pela busca e com a capa do álbum
        // pela página do álbum: a marca de "sem capa" não pode ser definitiva
        // quando agora existe uma URL para tentar.
        let has_url = track.source == TrackSource::YouTube && track.cover_url.is_some();
        if self.cover_missing.contains(&track.id) && !has_url {
            return;
        }
        self.cover_missing.remove(&track.id);
        self.cover_pending.insert(track.id.clone());
        match track.source {
            TrackSource::YouTube => {
                if let Some(url) = track.cover_url.clone() {
                    *self.cover_retries.entry(track.id.clone()).or_insert(0) += 1;
                    self.yt.send(YtCommand::Cover {
                        id: track.id.clone(),
                        url,
                    });
                } else {
                    self.cover_pending.remove(&track.id);
                    self.cover_missing.insert(track.id.clone());
                }
            }
            TrackSource::Local => {
                let path = track.path.clone();
                let id = track.id.clone();
                let tx = self.cover_tx.clone();
                std::thread::spawn(move || {
                    let bytes = library::embedded_cover(&path);
                    if let Some(bytes) = &bytes {
                        mpris::cache_art(&id, bytes);
                    }
                    let bitmap = bytes.and_then(|b| cover::process_cover(&b, true));
                    let _ = tx.send((id, bitmap));
                });
            }
        }
    }

    fn install_cover(
        &mut self,
        ctx: &egui::Context,
        id: String,
        bitmap: (egui::ColorImage, Color32, Option<Color32>),
    ) {
        self.cover_pending.remove(&id);
        self.cover_retries.remove(&id);
        let (pixels, color, accent) = bitmap;
        if let Some(accent) = accent {
            self.cover_accents.insert(id.clone(), accent);
        }
        let texture = ctx.load_texture(format!("cover-{id}"),
            pixels,
            // Mipmaps: sem eles a capa grande fica serrilhada nas miniaturas.
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
        );
        self.cover_missing.remove(&id);
        if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
            // Reenvia os metadados para incluir a capa recém-baixada.
            self.mpris_track = None;
        }
        self.covers.insert(id, CoverArt { texture, color });
    }

    fn current_cover(&self) -> Option<(egui::TextureHandle, Color32)> {
        self.current()
            .and_then(|track| self.covers.get(&track.id))
            .map(|cover| (cover.texture.clone(), cover.color))
    }

    fn sync_mpris(&mut self) {
        while let Some(action) = self.mpris.poll() {
            self.apply_mpris(action);
        }
        let current = self.current().cloned();
        let current_id = current.as_ref().map(|t| t.id.clone());
        if current_id != self.mpris_track {
            self.mpris_track = current_id;
            if let Some(track) = &current {
                let art = mpris::art_uri(&track.id).or_else(|| track.cover_url.clone());
                self.mpris.set_metadata(NowPlaying {
                    id: track.id.clone(),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    duration: track.duration,
                    art_url: art,
                });
                self.mpris_playing = self.playback.playing;
                self.mpris.set_status(self.playback.playing);
            } else {
                self.mpris_playing = false;
                self.mpris.set_stopped();
            }
        }
        if current.is_some() && self.playback.playing != self.mpris_playing {
            self.mpris_playing = self.playback.playing;
            self.mpris.set_status(self.playback.playing);
        }
        if (self.volume - self.mpris_volume).abs() > 0.001 {
            self.mpris_volume = self.volume;
            self.mpris.set_volume(self.volume);
        }
        if self.shuffle != self.mpris_shuffle {
            self.mpris_shuffle = self.shuffle;
            self.mpris.set_shuffle(self.shuffle);
        }
        if self.repeat != self.mpris_repeat {
            self.mpris_repeat = self.repeat;
            self.mpris.set_repeat(loop_status(self.repeat));
        }
        if self.mpris_synced_at.elapsed().as_millis() >= 250 {
            self.mpris_synced_at = std::time::Instant::now();
            if current.is_some() {
                self.mpris.set_position(self.playback.position);
            }
        }
    }

    /// Mantém o Rich Presence do Discord alinhado com a faixa atual.
    /// Só publica enquanto está tocando; pausar remove a presença.
    fn sync_discord(&mut self) {
        let Some(track) = self.current().cloned() else {
            self.clear_discord();
            return;
        };
        if !self.playback.playing {
            self.clear_discord();
            return;
        }
        let same = self.discord_playing && self.discord_track.as_deref() == Some(track.id.as_str());
        let expected = self.discord_pos + self.discord_at.elapsed().as_secs_f64();
        let jumped = same && (self.playback.position - expected).abs() > 2.0;
        if same && !jumped {
            return;
        }
        self.discord.set(&track, self.playback.position);
        self.discord_track = Some(track.id.clone());
        self.discord_playing = true;
        self.discord_pos = self.playback.position;
        self.discord_at = std::time::Instant::now();
    }

    fn clear_discord(&mut self) {
        if self.discord_playing {
            self.discord.clear();
            self.discord_playing = false;
            self.discord_track = None;
        }
    }

    /// Versão de `tick` para quando a janela está oculta (outra área de trabalho,
    /// dashboard por cima, minimizada). O eframe não roda `ui` nesses casos, mas
    /// continua chamando `logic`; aqui mantemos a reprodução andando, o fim de
    /// faixa sendo detectado e o MPRIS (botões da barra/Hyprland) respondendo.
    fn tick_hidden(&mut self, ctx: &egui::Context) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
        self.poll_yt(ctx);
        self.poll_library();

        if self.playback.playing && !self.tracks.is_empty() {
            if self.is_real() && self.audio.is_some() {
                self.ensure_loaded();
                if let Some(a) = &self.audio {
                    self.playback.position = a.position();
                }
            } else if !self.is_buffering() {
                self.playback.position += dt;
            }
            if self.reached_end() {
                self.on_track_end();
            }
        }
        self.track_listening(dt);
        self.remember_last_track();
        self.sync_discord();
        self.sync_mpris();

        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn tick(&mut self, ctx: &egui::Context) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
        self.spec_time += dt;
        self.poll_yt(ctx);
        self.poll_library();
        self.sync_dock();
        // Pastas da biblioteca mudaram: relê a lista sozinho.
        if self
            .library_watcher
            .as_mut()
            .map(|w| w.poll())
            .unwrap_or(false)
        {
            self.reload_library();
            self.set_status("Biblioteca atualizada");
        }

        if self.playback.playing && !self.tracks.is_empty() {
            if self.is_real() && self.audio.is_some() {
                self.ensure_loaded();
                if let Some(a) = &self.audio {
                    self.playback.position = a.position();
                }
            } else if !self.is_buffering() {
                self.playback.position += dt;
            }
            if self.reached_end() {
                self.on_track_end();
            }
        }
        self.track_listening(dt);
        self.remember_last_track();
        // Timer de sono: para a reprodução quando o prazo vence.
        if let Some(deadline) = self.sleep_deadline {
            if std::time::Instant::now() >= deadline {
                self.sleep_deadline = None;
                if self.playback.playing {
                    self.toggle_play();
                }
                self.status = "Timer de sono: reprodução pausada".into();
            }
        }
        self.sync_discord();

        let live = if self.playback.playing {
            self.audio
                .as_mut()
                .map(|a| a.spectrum(self.spectrum.len()))
                .unwrap_or_else(|| vec![0.0; self.spectrum.len()])
        } else {
            vec![0.0; self.spectrum.len()]
        };
        for (index, band) in self.spectrum.iter_mut().enumerate() {
            let target = live.get(index).copied().unwrap_or(0.0);
            *band += (target - *band) * if self.playback.playing { 0.45 } else { 0.16 };
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.settings_open {
                self.close_settings(false);
            } else if self.connect_open {
                self.connect_open = false;
            }
        }

        if !self.settings_open && !self.connect_open && ctx.input(|i| i.key_pressed(egui::Key::F3))
        {
            self.open_settings();
        }
        let typing = ctx.egui_wants_keyboard_input();
        if !self.settings_open && !typing {
            if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                self.toggle_play();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.step_track(1);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.step_track(-1);
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
                self.search_focus = true;
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            let mut dirs: Vec<PathBuf> = Vec::new();
            let mut wallpaper: Option<PathBuf> = None;
            for path in dropped {
                if path.is_dir() {
                    dirs.push(path);
                } else if is_wallpaper_file(&path) {
                    wallpaper = Some(path);
                }
            }
            if let Some(path) = wallpaper {
                let raw = path.to_string_lossy().into_owned();
                self.apply_wallpaper(ctx, &raw);
            }
            if !dirs.is_empty() {
                let target = if self.settings_open {
                    &mut self.draft.scan_dirs
                } else {
                    &mut self.settings.scan_dirs
                };
                dirs.retain(|d| !target.contains(d));
                target.extend(dirs);
                if self.settings_open {
                    self.refresh_counts();
                } else {
                    save_settings(&self.settings);
                    self.reload_library();
                }
                self.set_status("Pasta adicionada");
            }
        }

        if let Some(wallpaper) = &self.wallpaper {
            if wallpaper.frames.len() > 1 {
                let elapsed = (ctx.input(|i| i.time) - self.wallpaper_started) as f32;
                let (_, remaining) = wallpaper.frame_at(elapsed);
                ctx.request_repaint_after(Duration::from_secs_f32(remaining.max(0.016)));
            }
        }

        self.sync_mpris();

        if self.playback.playing || self.yt_loading || self.stream_pending.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    fn filtered(&self) -> Vec<usize> {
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

    // ---------------------------------------------------------------------
    // main screen
    // ---------------------------------------------------------------------

    fn draw_header(&mut self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let left = screen.left() + RIGHT_PAD;
        let top = screen.top() + 14.0;

        let logo_rect =
            Rect::from_center_size(Pos2::new(left + 8.0, top + 19.0), Vec2::splat(38.0));
        p.image(
            self.logo_mark.id(),
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        text(
            p,
            Pos2::new(left + 33.0, top + 5.0),
            "Velqor",
            18.0,
            Weight::SemiBold,
            theme.text,
        );
        text(
            p,
            Pos2::new(left + 33.0, top + 27.0),
            "SEU PLAYER",
            7.5,
            Weight::SemiBold,
            theme.text_faint,
        );

        let gear = Rect::from_min_size(
            Pos2::new(screen.right() - RIGHT_PAD - 36.0, top + 4.0),
            Vec2::splat(34.0),
        );
        // A contagem da biblioteca aparece uma única vez, no cartão do Início,
        // rotulada como "Biblioteca local" — nada de números duplicados aqui.

        p.rect(
            gear,
            CornerRadius::same(8),
            theme.panel,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if icon_button(ui, gear, Icon::Gear, 16.0, theme.text_dim, false, theme).clicked() {
            self.open_settings();
        }
        p.hline(
            (screen.left() + RIGHT_PAD)..=(screen.right() - RIGHT_PAD),
            screen.top() + 62.0,
            Stroke::new(1.0, alpha(theme.border_soft, 130)),
        );

        let search_w = (screen.width() * 0.36).clamp(260.0, 470.0);
        let search = Rect::from_min_size(
            Pos2::new(left + 142.0, top + 3.0),
            Vec2::new(search_w, 34.0),
        );
        ui.painter().rect(
            search,
            CornerRadius::same(10),
            mix(theme.panel, [255, 255, 255], 0.012),
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let key_w = 44.0;
        let key = Rect::from_min_size(
            Pos2::new(search.right() + 8.0, search.center().y - 10.0),
            Vec2::new(key_w, 20.0),
        );
        p.rect(
            key,
            CornerRadius::same(6),
            theme.panel,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text_center(
            p,
            key.center(),
            "Ctrl F",
            8.0,
            Weight::Medium,
            theme.text_faint,
        );
        icon(
            ui.painter(),
            Pos2::new(search.left() + 15.0, search.center().y),
            14.0,
            Icon::Search,
            theme.text_faint,
            1.5,
        );
        let edit_rect = Rect::from_min_max(
            Pos2::new(search.left() + 28.0, search.top()),
            Pos2::new(search.right() - 10.0, search.bottom()),
        );
        // O TextEdit não centraliza sozinho dentro de um retângulo alto:
        // damos a ele exatamente a altura de uma linha, centrada no campo.
        let row_h = ui
            .painter()
            .layout_no_wrap("Ag".to_string(), font(12.0, Weight::Regular), theme.text)
            .size()
            .y;
        let text_rect = Rect::from_center_size(
            Pos2::new(edit_rect.center().x, search.center().y),
            Vec2::new(edit_rect.width(), row_h + 2.0),
        );
        if self.search.is_empty() {
            let hint = if self.page == Page::Local {
                "Buscar local · Enter busca no YouTube Music"
            } else {
                "Buscar músicas, artistas, álbuns, playlists"
            };
            text(
                ui.painter(),
                Pos2::new(edit_rect.left() + 2.0, edit_rect.center().y - 7.0),
                hint,
                12.0,
                Weight::Regular,
                theme.text_faint,
            );
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(font(12.0, Weight::Regular))
            .text_color(theme.text)
            .desired_width(text_rect.width())
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO);
        let resp = ui.put(text_rect, edit);
        if self.search_focus {
            resp.request_focus();
            self.search_focus = false;
        }
        if resp.changed() {
            self.suggest_changed_at = self.spec_time;
            self.suggest_open = true;
        } else if resp.gained_focus() {
            self.suggest_open = true;
        }

        let query = self.search.trim().to_string();
        let lower = query.to_lowercase();
        if self.suggest_open
            && query.chars().count() >= 2
            && self.suggest_sent.as_deref() != Some(query.as_str())
            && self.spec_time - self.suggest_changed_at >= 0.25
        {
            self.suggest_sent = Some(query.clone());
            self.suggest_artists.clear();
            self.yt.send(YtCommand::Suggest(query.clone()));
            self.yt.send(YtCommand::SuggestArtists(query.clone()));
        }

        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if enter && (resp.has_focus() || resp.lost_focus()) && !query.is_empty() {
            self.submit_search(query.clone());
        } else if escape {
            self.suggest_open = false;
        }

        let recents: Vec<String> = self
            .settings
            .recent_searches
            .iter()
            .filter(|r| lower.is_empty() || r.to_lowercase().contains(&lower))
            .take(4)
            .cloned()
            .collect();
        let terms: Vec<String> = self
            .suggest_terms
            .iter()
            .filter(|term| !recents.iter().any(|r| r.eq_ignore_ascii_case(term)))
            .take(6)
            .cloned()
            .collect();

        let suggested: Vec<(String, String)> = self
            .suggest_artists
            .iter()
            .map(|a| (a.id.clone(), a.name.clone()))
            .collect();
        let suggested_images: Vec<(String, Option<String>)> = self
            .suggest_artists
            .iter()
            .map(|a| (format!("ar-{}", a.id), a.image_url.clone()))
            .collect();
        for (id, url) in suggested_images {
            self.ensure_image(&id, url.as_deref());
        }

        let mut picked: Option<String> = None;
        let mut picked_artist: Option<String> = None;
        let mut dropdown_rect: Option<Rect> = None;
        let show = self.suggest_open
            && (!recents.is_empty() || !terms.is_empty() || !suggested.is_empty());
        if show {
            let area = egui::Area::new(egui::Id::unique("search-suggestions"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(search.left(), search.bottom() + 6.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE
                        .fill(theme.panel)
                        .stroke(Stroke::new(1.0, theme.border_soft))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(7))
                        .show(ui, |ui| {
                            ui.set_width(search.width() - 14.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            if !recents.is_empty() {
                                ui.label(
                                    egui::RichText::new("BUSCAS RECENTES")
                                        .size(8.0)
                                        .color(theme.text_faint),
                                );
                                for term in &recents {
                                    if suggestion_row(ui, term, theme) {
                                        picked = Some(term.clone());
                                    }
                                }
                            }
                            if !terms.is_empty() {
                                if !recents.is_empty() {
                                    ui.add_space(4.0);
                                }
                                ui.label(
                                    egui::RichText::new("YOUTUBE MUSIC")
                                        .size(8.0)
                                        .color(theme.text_faint),
                                );
                                for term in &terms {
                                    if suggestion_row(ui, term, theme) {
                                        picked = Some(term.clone());
                                    }
                                }
                            }
                            if !suggested.is_empty() {
                                if !recents.is_empty() || !terms.is_empty() {
                                    ui.add_space(4.0);
                                }
                                ui.label(
                                    egui::RichText::new("ARTISTAS")
                                        .size(8.0)
                                        .color(theme.text_faint),
                                );
                                for (id, name) in &suggested {
                                    if suggestion_row(ui, &format!("♪  {name}"), theme) {
                                        picked_artist = Some(id.clone());
                                    }
                                }
                            }
                        });
                });
            dropdown_rect = Some(area.response.rect);
        }
        if let Some(term) = picked {
            self.submit_search(term);
        } else if let Some(id) = picked_artist {
            self.suggest_open = false;
            self.suggest_terms.clear();
            self.suggest_artists.clear();
            self.open_artist(id);
        } else if self.suggest_open {
            // Fecha ao clicar fora do campo e do dropdown (o foco do TextEdit
            // some no próprio clique, então não dá para usar lost_focus aqui).
            let outside = ui.input(|i| {
                i.pointer
                    .any_click()
                    .then(|| i.pointer.interact_pos())
                    .flatten()
            });
            if let Some(pos) = outside {
                let inside_field = search.expand(4.0).contains(pos);
                let inside_list = dropdown_rect.is_some_and(|r| r.contains(pos));
                if !inside_field && !inside_list && !enter {
                    self.suggest_open = false;
                }
            }
        }
    }

    fn submit_search(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.search = query.clone();
        self.settings.recent_searches.retain(|r| r != &query);
        self.settings.recent_searches.insert(0, query.clone());
        self.settings.recent_searches.truncate(8);
        save_settings(&self.settings);
        self.suggest_open = false;
        self.suggest_terms.clear();
        self.suggest_artists.clear();
        self.suggest_sent = Some(query.clone());
        self.page = Page::Search;
        self.search_tracks.clear();
        self.tracks.clear();
        self.yt_error = None;
        self.yt_loading = true;
        self.yt.send(YtCommand::Search(query));
    }

    fn draw_sidebar(&mut self, ui: &mut Ui, screen: Rect, bottom: f32, theme: &Theme) {
        let x = screen.left() + SIDEBAR_X;
        let y = screen.top() + 74.0;
        let w = SIDEBAR_W;
        let panel = Rect::from_min_max(Pos2::new(x, y), Pos2::new(x + w, bottom));
        let p = ui.painter().clone();
        let p = &p;
        self.paint_shell(p, panel, CornerRadius::same(16), theme);
        p.circle_filled(
            Pos2::new(panel.left() + 22.0, panel.top() + 28.0),
            90.0,
            alpha(theme.accent, 7),
        );

        let mut open_library = false;
        let mut rescan = false;
        let mut connect = false;

        let inset = 10.0;
        let row_w = w - inset * 2.0;
        let connected = self.yt_connected == Some(true);

        // 1. Navegação.
        let mut nav_cursor = y + 14.0;
        let mut target_page: Option<Page> = None;
        let nav_items = [
            (Page::Home, Icon::Home, "Início"),
            (Page::Liked, Icon::Heart, "Curtidas"),
            (Page::Playlists, Icon::Playlist, "Playlists"),
            (Page::History, Icon::History, "Histórico"),
            (Page::Local, Icon::Library, "Biblioteca"),
            (Page::Offline, Icon::Offline, "Offline"),
            (Page::Stats, Icon::Pie, "Estatísticas"),
        ];
        for (page, ic, label) in nav_items {
            let rect =
                Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 32.0));
            let resp = ui
                .interact(
                    rect,
                    ui.scope_id().with(("sidebar-nav", label)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = self.page == page;
            if active {
                p.rect(
                    rect,
                    CornerRadius::same(9),
                    alpha(theme.accent, 34),
                    Stroke::new(1.0, alpha(theme.accent, 80)),
                    StrokeKind::Inside,
                );
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(rect.left() + 1.0, rect.center().y - 9.0),
                        Vec2::new(2.5, 18.0),
                    ),
                    CornerRadius::same(2),
                    theme.accent,
                );
            } else if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(9), Color32::from_black_alpha(70));
            }
            icon(
                p,
                Pos2::new(rect.left() + 20.0, rect.center().y),
                15.0,
                ic,
                if active { theme.accent } else { theme.text_dim },
                1.4,
            );
            text(
                p,
                Pos2::new(rect.left() + 38.0, rect.center().y - 7.0),
                label,
                12.0,
                if active {
                    Weight::SemiBold
                } else {
                    Weight::Regular
                },
                if active { theme.text } else { theme.text_dim },
            );
            if resp.clicked() {
                target_page = Some(page);
            }
            nav_cursor += 34.0;
        }
        nav_cursor += 6.0;
        p.hline(
            (x + inset + 4.0)..=(x + w - inset - 4.0),
            nav_cursor,
            Stroke::new(1.0, alpha(theme.border_soft, 170)),
        );
        nav_cursor += 16.0;

        // 2. Fontes.
        text(
            p,
            Pos2::new(x + inset + 4.0, nav_cursor),
            "FONTES",
            8.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        let rescan_btn = Rect::from_center_size(
            Pos2::new(x + w - inset - 10.0, nav_cursor + 4.0),
            Vec2::splat(22.0),
        );
        if icon_button(
            ui,
            rescan_btn,
            Icon::Rescan,
            12.0,
            theme.text_faint,
            false,
            theme,
        )
        .on_hover_text("Reescanear biblioteca")
        .clicked()
        {
            rescan = true;
        }
        nav_cursor += 22.0;

        let local_row =
            Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 29.0));
        let local_resp = ui
            .interact(
                local_row,
                ui.scope_id().with("sidebar-local"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if local_resp.hovered() || self.page == Page::Local {
            p.rect_filled(
                local_row,
                CornerRadius::same(8),
                if local_resp.hovered() {
                    alpha(theme.accent, 26)
                } else {
                    Color32::from_black_alpha(60)
                },
            );
        }
        p.circle_filled(
            Pos2::new(local_row.left() + 12.0, local_row.center().y),
            3.0,
            alpha(theme.accent, 220),
        );
        text(
            p,
            Pos2::new(local_row.left() + 24.0, local_row.center().y - 7.0),
            "Local",
            11.5,
            Weight::Medium,
            theme.text,
        );
        text_right(
            p,
            Pos2::new(local_row.right() - 4.0, local_row.center().y - 6.0),
            format!("{} faixas", self.library_tracks.len()),
            9.0,
            Weight::Regular,
            theme.text_faint,
        );
        if local_resp.clicked() {
            target_page = Some(Page::Local);
        }
        nav_cursor += 31.0;

        let yt_row = Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 29.0));
        let yt_resp = ui
            .interact(yt_row, ui.scope_id().with("sidebar-yt"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if yt_resp.hovered() {
            p.rect_filled(yt_row, CornerRadius::same(8), alpha(theme.accent, 26));
        }
        p.circle_filled(
            Pos2::new(yt_row.left() + 12.0, yt_row.center().y),
            3.0,
            if connected {
                alpha(theme.accent, 220)
            } else {
                theme.text_faint
            },
        );
        text(
            p,
            Pos2::new(yt_row.left() + 24.0, yt_row.center().y - 7.0),
            "YouTube Music",
            11.5,
            Weight::Medium,
            theme.text,
        );
        text_right(
            p,
            Pos2::new(yt_row.right() - 4.0, yt_row.center().y - 6.0),
            if connected { "Conectada" } else { "Conectar" },
            9.0,
            Weight::Medium,
            if connected {
                theme.accent
            } else {
                theme.text_faint
            },
        );
        if yt_resp.clicked() {
            if connected {
                // Conectada: leva ao conteúdo do YouTube Music em vez de reabrir o login.
                target_page = Some(Page::Home);
            } else {
                connect = true;
            }
        }
        nav_cursor += 32.0;

        // 3. Adicionar pasta.
        nav_cursor += 8.0;
        let add_folder =
            Rect::from_min_size(Pos2::new(x + inset, nav_cursor), Vec2::new(row_w, 32.0));
        let add_resp = ui
            .interact(
                add_folder,
                ui.scope_id().with("sidebar-add-folder"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect(
            add_folder,
            CornerRadius::same(9),
            if add_resp.hovered() {
                Color32::from_black_alpha(80)
            } else {
                Color32::from_black_alpha(40)
            },
            Stroke::new(1.0, alpha(theme.border_soft, 200)),
            StrokeKind::Inside,
        );
        let plus = Pos2::new(add_folder.left() + 18.0, add_folder.center().y);
        p.line_segment(
            [plus + Vec2::new(-5.0, 0.0), plus + Vec2::new(5.0, 0.0)],
            Stroke::new(1.5, theme.text_dim),
        );
        p.line_segment(
            [plus + Vec2::new(0.0, -5.0), plus + Vec2::new(0.0, 5.0)],
            Stroke::new(1.5, theme.text_dim),
        );
        text(
            p,
            Pos2::new(add_folder.left() + 32.0, add_folder.center().y - 7.0),
            "Adicionar pasta",
            11.0,
            Weight::Regular,
            theme.text_dim,
        );
        if add_resp.clicked() {
            open_library = true;
        }

        if let Some(page) = target_page {
            self.set_page(page);
        }
        if open_library {
            self.tab = Tab::Library;
            self.open_settings();
        }
        if rescan {
            self.reload_library();
            self.refresh_counts();
            self.set_status("Biblioteca reescaneada");
        }
        if connect {
            self.connect_open = true;
            self.yt_error = None;
            self.cookie_auto_msg = None;
        }
    }

    fn draw_page_intro(&mut self, ui: &mut Ui, screen: Rect, top: f32, height: f32, theme: &Theme) {
        let left = screen.left() + CONTENT_X;
        let right = screen.right() - RIGHT_PAD;
        let p = ui.painter().clone();
        let p = &p;

        let title = match self.page {
            Page::Local => "Sua biblioteca".to_string(),
            Page::Home => greeting().to_string(),
            Page::Liked => "Músicas curtidas".to_string(),
            Page::History => "Ouvidas recentemente".to_string(),
            Page::Search => "Busca".to_string(),
            Page::Artist => self
                .artist_view
                .ready()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Artista".into()),
            Page::Album => self
                .album_view
                .ready()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Álbum".into()),
            Page::Playlist => self
                .playlist_view
                .ready()
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Playlist".into()),
            Page::Playlists => "Suas playlists".to_string(),
            Page::Offline => "Offline".to_string(),
            Page::Stats => "Estatísticas".to_string(),
            Page::UserPlaylist => self
                .user_playlist_id
                .as_ref()
                .and_then(|id| self.user_playlists.iter().find(|p| &p.id == id))
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Playlist".into()),
        };
        let count = if self.page == Page::Local {
            self.library_tracks.len()
        } else {
            self.tracks.len()
        };
        let subtitle = match self.page {
            Page::Local => {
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
                format!(
                    "{} faixas · {} álbuns · {} artistas",
                    count,
                    albums.len(),
                    artists.len()
                )
            }
            Page::Home => "Sua coleção local e o YouTube Music".to_string(),
            Page::Offline => {
                if self.settings.cache_enabled {
                    format!(
                        "{count} faixas guardadas · {} em uso",
                        crate::cache::format_bytes(self.cache_usage)
                    )
                } else {
                    "O cache está desligado. Ative em Ajustes › Cache para ouvir offline.".to_string()
                }
            }
            Page::Stats => "O que você mais ouve, em números e fotos.".to_string(),
            Page::Liked => format!("{count} faixas que você curtiu."),
            Page::History => "Continue de onde parou.".to_string(),
            Page::Search => {
                if self.search.trim().is_empty() {
                    "Pesquise no YouTube Music e pressione Enter.".to_string()
                } else {
                    format!("Resultados para \"{}\"", self.search.trim())
                }
            }
            Page::Artist => self
                .artist_view
                .ready()
                .map(|a| {
                    if a.description.is_empty() {
                        "Artista do YouTube Music".to_string()
                    } else {
                        fit(
                            p,
                            a.description.lines().next().unwrap_or_default(),
                            (right - left - 40.0).max(200.0),
                            11.5,
                            Weight::Regular,
                        )
                    }
                })
                .unwrap_or_else(|| "Carregando perfil…".into()),
            Page::Album => self
                .album_view
                .ready()
                .map(|a| {
                    let mut parts = vec!["Álbum".to_string(), a.artist.clone()];
                    if let Some(year) = a.year {
                        parts.push(year.to_string());
                    }
                    parts.push(format!("{} faixas", a.tracks.len()));
                    parts.join(" · ")
                })
                .unwrap_or_else(|| "Carregando álbum…".into()),
            Page::Playlist => self
                .playlist_view
                .ready()
                .map(|p| {
                    let mut parts = vec!["Playlist".to_string()];
                    if !p.author.is_empty() {
                        parts.push(p.author.clone());
                    }
                    parts.push(format!("{} faixas", p.tracks.len()));
                    parts.join(" · ")
                })
                .unwrap_or_else(|| "Carregando playlist…".into()),
            Page::Playlists => "Crie, organize e toque suas próprias playlists.".to_string(),
            Page::UserPlaylist => {
                let n = self
                    .user_playlist_id
                    .as_ref()
                    .and_then(|id| self.user_playlists.iter().find(|p| &p.id == id))
                    .map(|p| p.tracks.len())
                    .unwrap_or(0);
                format!("{n} faixas")
            }
        };

        if matches!(self.page, Page::Artist | Page::Album | Page::Playlist | Page::UserPlaylist) {
            let back =
                Rect::from_min_size(Pos2::new(right - 92.0, top + 2.0), Vec2::new(88.0, 26.0));
            if button(ui, back, "← Voltar", ButtonKind::Outline, theme).clicked() {
                let target = self.back_page;
                self.set_page(target);
                return;
            }
        }

        p.circle_filled(
            Pos2::new(left + 18.0, top + 34.0),
            58.0,
            alpha(theme.accent, 8),
        );
        p.rect_filled(
            Rect::from_min_size(Pos2::new(left, top + 9.0), Vec2::new(3.0, 27.0)),
            CornerRadius::same(2),
            theme.accent,
        );
        text(
            p,
            Pos2::new(left + 14.0, top + 4.0),
            title,
            25.0,
            Weight::SemiBold,
            theme.text,
        );
        let stacked = screen.width() < 820.0;
        if self.page == Page::Home && !stacked {
            // Única contagem da tela, com a origem explícita.
            text_right(
                p,
                Pos2::new(right, top + 1.0),
                "BIBLIOTECA LOCAL",
                8.0,
                Weight::SemiBold,
                theme.text_faint,
            );
            text_right(
                p,
                Pos2::new(right, top + 15.0),
                &self.library_stats(),
                11.0,
                Weight::Medium,
                theme.text_dim,
            );
        }
        let subtitle_w = if stacked {
            right - left - 30.0
        } else {
            (right - left - 300.0).max(260.0)
        };
        text(
            p,
            Pos2::new(left + 15.0, top + 36.0),
            fit(p, &subtitle, subtitle_w, 11.5, Weight::Regular),
            11.5,
            Weight::Regular,
            theme.text_faint,
        );

        p.hline(
            left..=right,
            top + height - 2.0,
            Stroke::new(1.0, alpha(theme.border_soft, 120)),
        );
    }

    fn draw_now_playing(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        main_top: f32,
        main_h: f32,
        theme: &Theme,
    ) {
        if screen.width() < 1050.0 {
            return;
        }
        let left = screen.left() + CONTENT_X;
        let content_w = (screen.right() - RIGHT_PAD - left).max(320.0);
        let col_w = (content_w * 0.29).clamp(200.0, 248.0);
        let card = Rect::from_min_max(
            Pos2::new(left - 10.0, main_top - 6.0),
            Pos2::new(left + col_w + 10.0, main_top + main_h),
        );

        // Tudo é recortado ao cartão: em janelas baixas o texto não escorre
        // para baixo do player.
        let painter = ui.painter().clone().with_clip_rect(card.expand(2.0));
        let p = &painter;
        let cover = self.current_cover();
        let cover_color = self.shell.cover;
        let card_fill = mix(theme.panel, self.shell.tint, 0.22);
        // O cartão nunca fica invisível: mesmo com opacidade zero há um véu.
        let card_fill = if self.settings.glass {
            alpha(
                card_fill,
                (70.0 + self.settings.glass_opacity.clamp(0.0, 1.0) * 150.0) as u8,
            )
        } else {
            card_fill
        };
        // Sombra suave: o cartão fica claramente à frente do fundo.
        p.rect_filled(
            card.translate(Vec2::new(0.0, 3.0)).expand(1.0),
            CornerRadius::same(17),
            Color32::from_black_alpha(40),
        );
        p.rect(
            card,
            CornerRadius::same(16),
            card_fill,
            Stroke::new(1.0, alpha(cover_color, 38)),
            StrokeKind::Inside,
        );

        let size = (col_w - 20.0).min((main_h - 196.0).max(84.0)).min(col_w);
        let art = Rect::from_min_size(
            Pos2::new(card.center().x - size * 0.5, card.top() + 10.0),
            Vec2::splat(size),
        );
        let base = mix(theme.bg, [255, 255, 255], 0.055);
        p.rect(
            art,
            CornerRadius::same(12),
            base,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if let Some((texture, color)) = &cover {
            p.circle_filled(art.center(), art.width() * 0.47, alpha(*color, 22));
            p.image(
                texture.id(),
                art.shrink(1.0),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect_stroke(
                art,
                CornerRadius::same(12),
                Stroke::new(1.0, alpha(*color, 110)),
                StrokeKind::Inside,
            );
        } else {
            // Fallback: a quiet vinyl when the track has no embedded art.
            p.circle_filled(art.center(), art.width() * 0.46, alpha(theme.accent, 10));
            let center = art.center();
            let radius = art.width().min(art.height()) * 0.34;
            p.circle_filled(center, radius, mix(base, [0, 0, 0], 0.35));
            for i in 0..6 {
                let r = radius * (0.26 + i as f32 * 0.13);
                p.circle_stroke(
                    center,
                    r,
                    Stroke::new(1.0, alpha(theme.accent, 48 + i as u8 * 14)),
                );
            }
            p.circle_filled(center, radius * 0.11, theme.accent);
            p.circle_filled(center, radius * 0.045, mix(base, [0, 0, 0], 0.3));
            for i in 0..14 {
                let a = -2.5 + i as f32 * 0.045;
                let r = radius * 0.82;
                p.circle_filled(
                    center + Vec2::new(r * a.cos(), r * a.sin()),
                    1.2,
                    alpha(Color32::WHITE, 26),
                );
            }
        }

        let art_play = Rect::from_center_size(
            art.right_bottom() + Vec2::new(-22.0, -22.0),
            Vec2::splat(40.0),
        );
        let art_play_resp = ui
            .interact(art_play, ui.scope_id().with("cover-play"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.circle_filled(
            art_play.center() + Vec2::new(0.0, 2.0),
            20.0,
            Color32::from_black_alpha(70),
        );
        p.circle_filled(
            art_play.center(),
            19.0,
            if art_play_resp.hovered() {
                lighten(theme.accent, 0.10)
            } else {
                theme.accent
            },
        );
        let buffering = self.is_buffering();
        if buffering {
            ui::spinner(p, art_play.center(), 8.0, theme.on_accent, self.spec_time, 2.0);
        } else {
            icon(
                p,
                art_play.center() + Vec2::new(if self.playback.playing { 0.0 } else { 1.0 }, 0.0),
                14.0,
                if self.playback.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                theme.on_accent,
                1.8,
            );
        }
        if art_play_resp.clicked() {
            self.toggle_play();
        }

        let mx = card.left() + 14.0;
        let mw = card.width() - 28.0;
        let mut y = art.bottom() + 16.0;
        let eq = Rect::from_min_size(Pos2::new(mx, y + 1.0), Vec2::new(12.0, 11.0));
        if buffering {
            ui::spinner(p, eq.center(), 5.0, theme.accent, self.spec_time, 1.6);
        } else if self.playback.playing {
            ui::equalizer(p, eq, theme.accent, self.spec_time);
        } else {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(mx, y + 5.0), Vec2::new(12.0, 2.0)),
                CornerRadius::same(1),
                theme.accent,
            );
        }
        text(
            p,
            Pos2::new(mx + 18.0, y - 1.0),
            if buffering { "CARREGANDO…" } else { "TOCANDO AGORA" },
            8.8,
            Weight::SemiBold,
            theme.accent,
        );
        y += 20.0;

        let mut open_artist_track: Option<Track> = None;
        let mut open_album_track: Option<Track> = None;
        if let Some(track) = self.current() {
            let title_font = font(20.0, Weight::SemiBold);
            let galley = p.layout(track.title.clone(), title_font, theme.text, mw);
            let title_rect = Rect::from_min_size(
                Pos2::new(mx, y),
                Vec2::new(galley.size().x.min(mw).max(24.0), galley.size().y.min(52.0)),
            );
            let title_resp = ui
                .interact(title_rect, ui.scope_id().with("now-playing-title"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let title_color = if title_resp.hovered() { theme.accent } else { theme.text };
            let title_galley = p.layout(
                track.title.clone(),
                font(20.0, Weight::SemiBold),
                title_color,
                mw,
            );
            p.galley(Pos2::new(mx, y), title_galley, title_color);
            if title_resp.clicked() {
                open_album_track = Some(track.clone());
            }
            y += galley.size().y.min(52.0) + 7.0;
            let artist_label = fit(p, &track.artist, mw, 12.5, Weight::Regular);
            let label_w = p
                .layout_no_wrap(
                    artist_label.clone(),
                    font(12.5, Weight::Regular),
                    theme.text_dim,
                )
                .size()
                .x;
            let artist_rect = Rect::from_min_size(
                Pos2::new(mx, y - 3.0),
                Vec2::new(label_w.max(24.0).min(mw), 20.0),
            );
            let artist_resp = ui.interact(
                artist_rect,
                ui.scope_id().with("now-playing-artist"),
                Sense::click(),
            );
            let can_open = !track.artist.trim().is_empty();
            if can_open && artist_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            text(
                p,
                Pos2::new(mx, y),
                artist_label,
                12.5,
                Weight::Regular,
                if can_open && artist_resp.hovered() {
                    theme.accent
                } else {
                    theme.text_dim
                },
            );
            if can_open && artist_resp.clicked() {
                open_artist_track = Some(track.clone());
            }
            y += 21.0;
            let meta = match track.year {
                Some(year) => format!("{} · {}", track.album, year),
                None => track.album.clone(),
            };
            text(
                p,
                Pos2::new(mx, y),
                fit(p, &meta, mw, 10.5, Weight::Regular),
                10.5,
                Weight::Regular,
                theme.text_faint,
            );
            y += 25.0;
            let pill_y = y;
            let mut x = mx;
            let room_for_pills = pill_y + 20.0 <= card.bottom() - 6.0;
            if room_for_pills && !track.format.is_empty() {
                x += pill(p, Pos2::new(x, pill_y), &track.format, theme) + 6.0;
            }
            if room_for_pills && track.bits > 0 {
                x += pill(
                    p,
                    Pos2::new(x, pill_y),
                    &format!("{} bits", track.bits),
                    theme,
                ) + 6.0;
            }
            if room_for_pills && track.sample_rate > 0 {
                x += pill(
                    p,
                    Pos2::new(x, pill_y),
                    &format!("{} kHz", track.sample_rate / 1000),
                    theme,
                ) + 6.0;
            }
            if room_for_pills
                && track.source == TrackSource::YouTube
                && x + 54.0 < card.right() - 14.0
            {
                let _ = pill(p, Pos2::new(x, pill_y), "YouTube", theme);
            }
        } else {
            text(
                p,
                Pos2::new(mx, y),
                "Nada tocando",
                18.0,
                Weight::SemiBold,
                theme.text,
            );
        }
        if let Some(t) = open_artist_track {
            self.open_artist_of(&t);
        } else if let Some(t) = open_album_track {
            self.open_album_of(&t);
        }
    }

    /// Painel inicial: acesso rápido, tocadas recentemente, mixes e novidades
    /// da biblioteca local.
    fn draw_home(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        top: f32,
        height: f32,
        theme: &Theme,
        right_inset: f32,
    ) {
        enum Action {
            Page(Page),
            Play(Track),
            Queue(Vec<Track>, usize, Page),
            Shuffle(Vec<Track>, Page),
            OpenArtist(Track),
            Search(String),
        }
        struct Quick {
            title: String,
            sub: String,
            color: Color32,
            cover: Option<String>,
            fallback: Icon,
            action: Action,
        }

        let left = screen.left() + CONTENT_X;
        let right = screen.right() - RIGHT_PAD - right_inset;
        let width = (right - left).max(320.0);

        // Só as capas que cabem na largura: nada de vazar para fora do cartão.
        let card_w = 118.0;
        // Mostra várias capas; as que não cabem ficam para a rolagem
        // horizontal (arrastar com o mouse).
        let recent: Vec<Track> = self
            .history_tracks
            .iter()
            .take(40)
            .cloned()
            .collect();
        let newest: Vec<Track> = self.recent_added.iter().take(5).cloned().collect();
        let mut warm = recent.clone();
        warm.extend(newest.iter().cloned());
        for track in &warm {
            self.ensure_cover(track);
        }

        let dynamic_colors = self.settings.dynamic_colors;
        let cover_color = |id: &Option<String>| -> Color32 {
            if !dynamic_colors {
                return theme.accent;
            }
            id.as_ref()
                .and_then(|id| self.covers.get(id))
                .map(|c| c.color)
                .unwrap_or(theme.accent)
        };

        let mut quicks: Vec<Quick> = Vec::new();
        let album_seed = self
            .local_history
            .iter()
            .find(|t| t.source == TrackSource::Local && !t.album.is_empty())
            .cloned()
            .or_else(|| {
                self.library_tracks
                    .iter()
                    .find(|t| !t.album.is_empty())
                    .cloned()
            });
        let mut album_tracks: Vec<Track> = Vec::new();
        let album_cover = album_seed.as_ref().map(|t| t.id.clone());
        let (album_title, album_sub) = if let Some(seed) = &album_seed {
            album_tracks = self
                .library_tracks
                .iter()
                .filter(|t| t.album == seed.album && t.artist == seed.artist)
                .cloned()
                .collect();
            (seed.album.clone(), seed.artist.clone())
        } else {
            ("Álbum local".to_string(), "Nenhum álbum ainda".to_string())
        };
        quicks.push(Quick {
            title: album_title,
            sub: album_sub,
            color: cover_color(&album_cover),
            cover: album_cover,
            fallback: Icon::Music,
            action: if album_tracks.is_empty() {
                Action::Page(Page::Local)
            } else {
                Action::Queue(album_tracks, 0, Page::Local)
            },
        });

        let yt_cover = self.home_tracks.first().map(|t| t.id.clone());
        quicks.push(Quick {
            title: "Seu mix do YouTube".into(),
            sub: if self.home_tracks.is_empty() {
                "Conecte sua conta".into()
            } else {
                "Para você".into()
            },
            color: cover_color(&yt_cover),
            cover: yt_cover,
            fallback: Icon::Youtube,
            action: if self.home_tracks.is_empty() {
                Action::Page(Page::Home)
            } else {
                Action::Queue(self.home_tracks.clone(), 0, Page::Home)
            },
        });

        let continue_with = self.playback.track.clone();
        let continue_cover = continue_with.as_ref().map(|t| t.id.clone());
        quicks.push(Quick {
            title: continue_with
                .as_ref()
                .map(|t| t.title.clone())
                .unwrap_or_else(|| "Continuar ouvindo".into()),
            sub: continue_with
                .as_ref()
                .map(|t| t.artist.clone())
                .unwrap_or_else(|| "Histórico".into()),
            color: cover_color(&continue_cover),
            cover: continue_cover,
            fallback: Icon::Play,
            action: continue_with
                .map(Action::Play)
                .unwrap_or(Action::Page(Page::History)),
        });

        let shuffle_cover = self.library_tracks.last().map(|t| t.id.clone());
        quicks.push(Quick {
            title: "Biblioteca no aleatório".into(),
            sub: if self.library_tracks.is_empty() {
                "Nenhuma faixa local".into()
            } else {
                format!("{} faixas", self.library_tracks.len())
            },
            color: cover_color(&shuffle_cover),
            cover: shuffle_cover,
            fallback: Icon::Shuffle,
            action: Action::Shuffle(self.library_tracks.clone(), Page::Local),
        });
        let rediscover_cover = self.liked_tracks.last().map(|t| t.id.clone());
        quicks.push(Quick {
            title: "Redescobrir curtidas".into(),
            sub: if self.liked_tracks.is_empty() {
                "Curta faixas para ver aqui".into()
            } else {
                "Suas curtidas, embaralhadas".into()
            },
            color: cover_color(&rediscover_cover),
            cover: rediscover_cover,
            fallback: Icon::Heart,
            action: Action::Shuffle(self.liked_tracks.clone(), Page::Liked),
        });
        let fav_track = self
            .history_tracks
            .iter()
            .find(|t| !t.artist.is_empty())
            .cloned();
        let fav_cover = fav_track.as_ref().map(|t| t.id.clone());
        quicks.push(Quick {
            title: fav_track
                .as_ref()
                .map(|t| format!("Mais de {}", t.artist.split(',').next().unwrap_or("").trim()))
                .unwrap_or_else(|| "Artista em destaque".into()),
            sub: "Abrir perfil".into(),
            color: cover_color(&fav_cover),
            cover: fav_cover,
            fallback: Icon::Music,
            action: fav_track
                .map(Action::OpenArtist)
                .unwrap_or(Action::Page(Page::History)),
        });

        let artist = self
            .local_history
            .iter()
            .find(|t| t.source == TrackSource::Local && !t.artist.is_empty())
            .or_else(|| self.library_tracks.iter().find(|t| !t.artist.is_empty()))
            .map(|t| t.artist.clone())
            .unwrap_or_else(|| "Velqor".into());
        let mixes = [
            ("Supermix".to_string(), "para você".to_string()),
            ("Mix de descobertas".to_string(), "novas faixas".to_string()),
            (
                format!("Rádio {artist}"),
                "baseada no seu gosto".to_string(),
            ),
        ];

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height));
        let mut action: Option<Action> = None;
        let mut clicked_quick: Option<usize> = None;
        let mut clicked_recent: Option<usize> = None;
        let mut clicked_recent_artist: Option<usize> = None;
        let mut clicked_mix: Option<usize> = None;
        let mut clicked_newest: Option<usize> = None;

        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("home-dash")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let p = &p;
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

                    // 1. Grade de acesso rápido (3 x 2).
                    let cols = if width >= 660.0 {
                        3
                    } else if width >= 430.0 {
                        2
                    } else {
                        1
                    };
                    let gap = 10.0;
                    let cell_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
                    let cell_h = 62.0;
                    let rows = quicks.len().div_ceil(cols);
                    let grid_h = rows as f32 * cell_h + rows.saturating_sub(1) as f32 * gap;
                    let (grid, _) =
                        ui.allocate_exact_size(Vec2::new(width, grid_h), Sense::hover());
                    let mut responses = Vec::with_capacity(quicks.len());
                    for i in 0..quicks.len() {
                        let col = i % cols;
                        let row = i / cols;
                        let rect = Rect::from_min_size(
                            Pos2::new(
                                grid.left() + col as f32 * (cell_w + gap),
                                grid.top() + row as f32 * (cell_h + gap),
                            ),
                            Vec2::new(cell_w, cell_h),
                        );
                        let resp = ui
                            .interact(rect, ui.scope_id().with(("home-quick", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        responses.push(resp);
                    }

                    for (i, item) in quicks.iter().enumerate() {
                        let col = i % cols;
                        let row = i / cols;
                        let rect = Rect::from_min_size(
                            Pos2::new(
                                grid.left() + col as f32 * (cell_w + gap),
                                grid.top() + row as f32 * (cell_h + gap),
                            ),
                            Vec2::new(cell_w, cell_h),
                        );
                        let hovered = responses[i].hovered();
                        let fill = if hovered {
                            mix(theme.panel_hi, item.color, 0.16)
                        } else {
                            Color32::from_black_alpha(112)
                        };
                        p.rect(
                            rect,
                            CornerRadius::same(10),
                            fill,
                            Stroke::new(
                                1.0,
                                if hovered {
                                    alpha(item.color, 80)
                                } else {
                                    alpha(theme.border_soft, 90)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        let thumb = Rect::from_min_size(
                            rect.left_top() + Vec2::splat(8.0),
                            Vec2::splat(cell_h - 16.0),
                        );
                        p.rect(
                            thumb,
                            CornerRadius::same(8),
                            mix(theme.panel, item.color, 0.30),
                            Stroke::NONE,
                            StrokeKind::Inside,
                        );
                        match item.cover.as_ref().and_then(|id| self.covers.get(id)) {
                            Some(cover) => {
                                p.image(cover.texture.id(), thumb, uv, Color32::WHITE);
                            }
                            None => icon(
                                p,
                                thumb.center(),
                                16.0,
                                item.fallback,
                                alpha(Color32::WHITE, 210),
                                1.4,
                            ),
                        }
                        let text_x = thumb.right() + 10.0;
                        let text_w = (rect.right() - text_x - 24.0).max(40.0);
                        text(
                            p,
                            Pos2::new(text_x, rect.top() + 13.0),
                            fit(p, &item.title, text_w, 12.0, Weight::SemiBold),
                            12.0,
                            Weight::SemiBold,
                            theme.text,
                        );
                        text(
                            p,
                            Pos2::new(text_x, rect.top() + 32.0),
                            fit(p, &item.sub, text_w, 9.8, Weight::Regular),
                            9.8,
                            Weight::Regular,
                            theme.text_faint,
                        );
                        if hovered {
                            p.circle_filled(
                                Pos2::new(rect.right() - 18.0, rect.center().y),
                                11.0,
                                alpha(item.color, 70),
                            );
                            icon(
                                p,
                                Pos2::new(rect.right() - 17.0, rect.center().y),
                                10.0,
                                Icon::Play,
                                theme.on_accent,
                                1.6,
                            );
                        }
                        if responses[i].clicked() {
                            clicked_quick = Some(i);
                        }
                    }

                    // 2. Tocadas recentemente.
                    ui.add_space(14.0);
                    let (hdr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
                    text(
                        p,
                        Pos2::new(hdr.left(), hdr.top() + 1.0),
                        "TOCADAS RECENTEMENTE",
                        9.5,
                        Weight::SemiBold,
                        theme.text_dim,
                    );
                    if !recent.is_empty() {
                        let more = Rect::from_min_size(
                            Pos2::new(hdr.right() - 64.0, hdr.top() - 4.0),
                            Vec2::new(64.0, 24.0),
                        );
                        let resp = ui
                            .interact(more, ui.scope_id().with("home-history"), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        text_right(
                            p,
                            Pos2::new(hdr.right(), hdr.top() + 1.0),
                            "Ver tudo",
                            10.0,
                            Weight::Medium,
                            if resp.hovered() {
                                theme.text
                            } else {
                                theme.text_faint
                            },
                        );
                        if resp.clicked() {
                            action = Some(Action::Page(Page::History));
                        }
                    }

                    let card_h = 174.0;
                    if recent.is_empty() {
                        let (empty, _) =
                            ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
                        text(
                            p,
                            Pos2::new(empty.left(), empty.top() + 6.0),
                            "Toque algo para começar seu histórico.",
                            11.5,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    } else {
                        let (strip, _) =
                            ui.allocate_exact_size(Vec2::new(width, card_h), Sense::hover());
                        ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("home-recent")
                                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                                .auto_shrink([false, false])
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    // Pincel do próprio scroll: recorta as capas que
                                    // saem da faixa (o de fora não é recortado).
                                    let p = ui.painter().clone();
                                    let p = &p;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        for (i, track) in recent.iter().enumerate() {
                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_h),
                                                Sense::click(),
                                            );
                                            let resp = resp
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            let art = Rect::from_min_size(
                                                rect.left_top(),
                                                Vec2::splat(card_w),
                                            );
                                            p.rect(
                                                art,
                                                CornerRadius::same(10),
                                                mix(theme.panel_hi, theme.accent, 0.16),
                                                Stroke::NONE,
                                                StrokeKind::Inside,
                                            );
                                            match self.covers.get(&track.id) {
                                                Some(cover) => {
                                                    p.image(
                                                        cover.texture.id(),
                                                        art,
                                                        uv,
                                                        Color32::WHITE,
                                                    );
                                                }
                                                None => {
                                                    icon(
                                                        p,
                                                        art.center(),
                                                        30.0,
                                                        Icon::Music,
                                                        theme.text_dim,
                                                        1.4,
                                                    );
                                                }
                                            }
                                            if resp.hovered() {
                                                p.rect_filled(
                                                    art,
                                                    CornerRadius::same(10),
                                                    Color32::from_black_alpha(60),
                                                );
                                                p.circle_filled(
                                                    art.right_bottom() + Vec2::new(-24.0, -24.0),
                                                    19.0,
                                                    theme.accent,
                                                );
                                                icon(
                                                    p,
                                                    art.right_bottom() + Vec2::new(-24.0, -24.0),
                                                    14.0,
                                                    Icon::Play,
                                                    theme.on_accent,
                                                    1.8,
                                                );
                                            }
                                            // Selo de origem no canto da capa.
                                            let badge = Rect::from_min_size(
                                                art.left_top() + Vec2::splat(7.0),
                                                Vec2::splat(22.0),
                                            );
                                            match track.source {
                                                TrackSource::Local => {
                                                    p.rect_filled(
                                                        badge,
                                                        CornerRadius::same(6),
                                                        Color32::from_black_alpha(160),
                                                    );
                                                    icon(
                                                        p,
                                                        badge.center(),
                                                        11.0,
                                                        Icon::Folder,
                                                        alpha(Color32::WHITE, 230),
                                                        1.3,
                                                    );
                                                }
                                                TrackSource::YouTube => {
                                                    let yt = Rect::from_min_size(
                                                        art.left_top() + Vec2::splat(7.0),
                                                        Vec2::new(26.0, 18.0),
                                                    );
                                                    p.rect_filled(
                                                        yt,
                                                        CornerRadius::same(5),
                                                        Color32::from_rgb(238, 62, 62),
                                                    );
                                                    text_center(
                                                        p,
                                                        yt.center(),
                                                        "YT",
                                                        8.5,
                                                        Weight::Bold,
                                                        Color32::WHITE,
                                                    );
                                                }
                                            }
                                            text(
                                                p,
                                                Pos2::new(rect.left(), rect.top() + card_w + 6.0),
                                                fit(
                                                    p,
                                                    &track.title,
                                                    card_w - 2.0,
                                                    12.0,
                                                    Weight::Medium,
                                                ),
                                                12.0,
                                                Weight::Medium,
                                                if resp.hovered() {
                                                    theme.text
                                                } else {
                                                    theme.text
                                                },
                                            );
                                            text(
                                                p,
                                                Pos2::new(rect.left(), rect.top() + card_w + 21.0),
                                                fit(
                                                    p,
                                                    &track.artist,
                                                    card_w - 2.0,
                                                    10.5,
                                                    Weight::Regular,
                                                ),
                                                10.5,
                                                Weight::Regular,
                                                theme.text_faint,
                                            );
                                            let artist_w = p
                                                .layout_no_wrap(
                                                    fit(
                                                        p,
                                                        &track.artist,
                                                        card_w - 2.0,
                                                        10.5,
                                                        Weight::Regular,
                                                    ),
                                                    font(10.5, Weight::Regular),
                                                    theme.text_faint,
                                                )
                                                .size()
                                                .x;
                                            let artist_hit = ui
                                                .interact(
                                                    Rect::from_min_size(
                                                        Pos2::new(rect.left(), rect.top() + card_w + 19.0),
                                                        Vec2::new(artist_w.max(16.0), 16.0),
                                                    ),
                                                    ui.scope_id().with(("home-recent-artist", i)),
                                                    Sense::click(),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            if artist_hit.hovered() {
                                                text(
                                                    p,
                                                    Pos2::new(rect.left(), rect.top() + card_w + 21.0),
                                                    fit(
                                                        p,
                                                        &track.artist,
                                                        card_w - 2.0,
                                                        10.5,
                                                        Weight::Regular,
                                                    ),
                                                    10.5,
                                                    Weight::Regular,
                                                    theme.accent,
                                                );
                                            }
                                            if artist_hit.clicked() {
                                                clicked_recent_artist = Some(i);
                                            } else if resp.clicked() {
                                                clicked_recent = Some(i);
                                            }
                                        }
                                    });
                                });
                        });
                    }

                    // 3. Feito para você / mixes do YouTube Music.
                    ui.add_space(22.0);
                    let (mhdr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
                    text(
                        p,
                        Pos2::new(mhdr.left(), mhdr.top() + 1.0),
                        "FEITO PARA VOCÊ",
                        9.5,
                        Weight::SemiBold,
                        theme.text_dim,
                    );
                    let mix_gap = 12.0;
                    let mix_w = (width - mix_gap * 2.0) / 3.0;
                    let mix_h = (mix_w * 0.74).clamp(128.0, 196.0);
                    let (mrow, _) = ui.allocate_exact_size(Vec2::new(width, mix_h), Sense::hover());
                    for (i, (name, tag)) in mixes.iter().enumerate() {
                        let rect = Rect::from_min_size(
                            Pos2::new(mrow.left() + i as f32 * (mix_w + mix_gap), mrow.top()),
                            Vec2::new(mix_w, mix_h),
                        );
                        let resp = ui
                            .interact(rect, ui.scope_id().with(("home-mix", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        // Cartões na mesma família de cor do painel: matiz do
                        // destaque com um desvio pequeno por cartão, em vez de
                        // um tom aleatório que briga com o resto da tela.
                        let (hue, _, _) = ui::rgb_to_hsv(self.shell.tint);
                        let turn = [0.0, 0.07, -0.07][i % 3];
                        let c1 = ui::rgb(ui::hsv_to_rgb(
                            hue + turn,
                            0.52,
                            if resp.hovered() { 0.66 } else { 0.54 },
                        ));
                        let c2 = mix(c1, theme.bg, 0.58);
                        ui::gradient(p, rect, c1, c2);
                        p.rect(
                            rect,
                            CornerRadius::same(10),
                            Color32::TRANSPARENT,
                            Stroke::new(
                                1.0,
                                alpha(Color32::WHITE, if resp.hovered() { 34 } else { 14 }),
                            ),
                            StrokeKind::Inside,
                        );
                        let shade = Rect::from_min_max(
                            Pos2::new(rect.left(), rect.bottom() - mix_h * 0.62),
                            rect.right_bottom(),
                        );
                        let clipped = p.with_clip_rect(rect.intersect(p.clip_rect()));
                        ui::gradient(
                            &clipped,
                            shade,
                            Color32::TRANSPARENT,
                            Color32::from_black_alpha(150),
                        );
                        text(
                            p,
                            Pos2::new(rect.left() + 10.0, rect.top() + 8.0),
                            "YT MUSIC",
                            8.0,
                            Weight::SemiBold,
                            alpha(Color32::WHITE, 200),
                        );
                        let galley = p.layout(
                            name.clone(),
                            font(17.0, Weight::SemiBold),
                            Color32::WHITE,
                            mix_w - 20.0,
                        );
                        p.galley(
                            Pos2::new(rect.left() + 12.0, rect.bottom() - galley.size().y - 27.0),
                            galley,
                            Color32::WHITE,
                        );
                        text(
                            p,
                            Pos2::new(rect.left() + 12.0, rect.bottom() - 19.0),
                            fit(p, tag, mix_w - 24.0, 9.0, Weight::Regular),
                            9.0,
                            Weight::Regular,
                            alpha(Color32::WHITE, 190),
                        );
                        if resp.clicked() {
                            clicked_mix = Some(i);
                        }
                    }

                    // 4. Novidades da biblioteca local.
                    ui.add_space(22.0);
                    let (lhdr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
                    text(
                        p,
                        Pos2::new(lhdr.left(), lhdr.top() + 1.0),
                        "ADICIONADOS RECENTEMENTE",
                        9.5,
                        Weight::SemiBold,
                        theme.text_dim,
                    );
                    let more = Rect::from_min_size(
                        Pos2::new(lhdr.right() - 84.0, lhdr.top() - 4.0),
                        Vec2::new(84.0, 24.0),
                    );
                    let resp = ui
                        .interact(more, ui.scope_id().with("home-local"), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    text_right(
                        p,
                        Pos2::new(lhdr.right(), lhdr.top() + 1.0),
                        "Ver biblioteca",
                        10.0,
                        Weight::Medium,
                        if resp.hovered() {
                            theme.text
                        } else {
                            theme.text_faint
                        },
                    );
                    if resp.clicked() {
                        action = Some(Action::Page(Page::Local));
                    }

                    if newest.is_empty() {
                        let (empty, _) =
                            ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
                        text(
                            p,
                            Pos2::new(empty.left(), empty.top() + 4.0),
                            "Nenhum arquivo local encontrado.",
                            11.0,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    } else {
                        for (i, track) in newest.iter().enumerate() {
                            let (row, resp) =
                                ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let bg = Rect::from_min_max(
                                Pos2::new(row.left(), row.top() + 1.0),
                                Pos2::new(row.right(), row.bottom() - 1.0),
                            );
                            p.rect_filled(
                                bg,
                                CornerRadius::same(8),
                                if resp.hovered() {
                                    Color32::from_white_alpha(14)
                                } else {
                                    Color32::from_black_alpha(70)
                                },
                            );
                            let art = Rect::from_center_size(
                                Pos2::new(row.left() + 17.0, row.center().y),
                                Vec2::splat(30.0),
                            );
                            p.rect_filled(
                                art,
                                CornerRadius::same(7),
                                mix(theme.panel, theme.accent, 0.10),
                            );
                            match self.covers.get(&track.id) {
                                Some(cover) => {
                                    p.image(cover.texture.id(), art, uv, Color32::WHITE);
                                }
                                None => {
                                    icon(p, art.center(), 13.0, Icon::Music, theme.text_faint, 1.3)
                                }
                            }
                            let right_block = 128.0;
                            let text_w = (width - 46.0 - right_block).max(80.0);
                            text(
                                p,
                                Pos2::new(row.left() + 40.0, row.center().y - 9.0),
                                fit(p, &track.title, text_w, 11.5, Weight::Medium),
                                11.5,
                                Weight::Medium,
                                theme.text,
                            );
                            text(
                                p,
                                Pos2::new(row.left() + 40.0, row.center().y + 5.0),
                                fit(
                                    p,
                                    &format!("{} · {}", track.artist, track.album),
                                    text_w,
                                    9.5,
                                    Weight::Regular,
                                ),
                                9.5,
                                Weight::Regular,
                                theme.text_dim,
                            );
                            text_right(
                                p,
                                Pos2::new(row.right() - 8.0, row.center().y - 6.0),
                                fmt_time(track.duration),
                                10.0,
                                Weight::Regular,
                                theme.text_dim,
                            );
                            if !track.format.is_empty() {
                                let gw =
                                    p.layout_no_wrap(
                                        track.format.clone(),
                                        font(9.5, Weight::Medium),
                                        theme.text_dim,
                                    )
                                    .size()
                                    .x + 16.0;
                                pill(
                                    p,
                                    Pos2::new(row.right() - 58.0 - gw, row.center().y - 10.5),
                                    &track.format,
                                    theme,
                                );
                            }
                            if resp.clicked() {
                                clicked_newest = Some(i);
                            }
                        }
                    }
                    ui.add_space(6.0);
                });
        });

        if let Some(i) = clicked_quick {
            action = Some(quicks.remove(i).action);
        }
        if let Some(i) = clicked_recent {
            action = recent.get(i).cloned().map(Action::Play);
        }
        if let Some(i) = clicked_recent_artist {
            action = recent.get(i).cloned().map(Action::OpenArtist);
        }
        if let Some(i) = clicked_newest {
            action = newest.get(i).cloned().map(Action::Play);
        }
        if let Some(i) = clicked_mix {
            action = match i {
                0 if !self.home_tracks.is_empty() => {
                    self.shuffle = true;
                    self.rng = self
                        .rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let index = ((self.rng >> 33) as usize) % self.home_tracks.len();
                    Some(Action::Queue(self.home_tracks.clone(), index, Page::Home))
                }
                0 => Some(Action::Search("supermix".into())),
                1 => Some(Action::Search("novidades música".into())),
                _ => Some(Action::Search(format!("{artist} rádio"))),
            };
        }

        match action {
            Some(Action::Page(page)) => self.set_page(page),
            Some(Action::Play(track)) => self.play_track_now(track),
            Some(Action::Queue(list, index, page)) => {
                if list.is_empty() {
                    self.set_status("Nada para tocar aqui ainda");
                } else {
                    self.play_queue(list, index, page);
                }
            }
            Some(Action::Shuffle(list, page)) => {
                if list.is_empty() {
                    self.set_status("Nada para tocar aqui ainda");
                } else {
                    self.shuffle = true;
                    self.rng = self
                        .rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let index = ((self.rng >> 33) as usize) % list.len();
                    self.play_queue(list, index, page);
                }
            }
            Some(Action::OpenArtist(track)) => self.open_artist_of(&track),
            Some(Action::Search(query)) => self.submit_search(query),
            None => {}
        }
    }

    /// Página de busca: categorias, resultados locais e do YouTube Music.
    fn draw_search(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        let query = self.search.trim().to_string();
        let lower = query.to_lowercase();

        let local: Vec<Track> = if lower.is_empty() {
            Vec::new()
        } else {
            self.library_tracks
                .iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&lower)
                        || t.artist.to_lowercase().contains(&lower)
                        || t.album.to_lowercase().contains(&lower)
                })
                .take(6)
                .cloned()
                .collect()
        };

        let results = self.search_results.clone();
        for artist in results.artists.iter().take(10) {
            self.ensure_image(&format!("ar-{}", artist.id), artist.image_url.as_deref());
        }
        for album in results.albums.iter().take(10) {
            self.ensure_image(&format!("ab-{}", album.id), album.cover_url.as_deref());
        }
        for playlist in results.playlists.iter().take(10) {
            self.ensure_image(
                &format!("pl-{}", playlist.id),
                playlist.cover_url.as_deref(),
            );
        }

        let tab = self.search_tab;
        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let recent = self.settings.recent_searches.clone();
        let now_id = self.current().map(|t| t.id.clone());
        let loading = self.yt_loading;
        let error = self.yt_error.clone();

        let mut clicked_tab: Option<SearchTab> = None;
        let mut open_artist: Option<String> = None;
        let mut open_album: Option<String> = None;
        let mut open_playlist: Option<String> = None;
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut run_search: Option<String> = None;

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("search-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    if query.is_empty() {
                        ui.add_space(10.0);
                        for line in [
                            "Pesquise músicas, artistas, álbuns e playlists.",
                            "Os resultados da sua biblioteca aparecem junto com os do YouTube Music.",
                        ] {
                            let (row, _) = ui.allocate_exact_size(
                                Vec2::new(width, 22.0),
                                Sense::hover(),
                            );
                            text(
                                ui.painter(),
                                Pos2::new(row.left(), row.top()),
                                line,
                                12.0,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }
                        if !recent.is_empty() {
                            ui.add_space(14.0);
                            let (head, _) = ui.allocate_exact_size(
                                Vec2::new(width, 26.0),
                                Sense::hover(),
                            );
                            text(
                                ui.painter(),
                                Pos2::new(head.left(), head.top() + 4.0),
                                "BUSCAS RECENTES",
                                9.0,
                                Weight::SemiBold,
                                theme.text_faint,
                            );
                            let (row, _) = ui.allocate_exact_size(
                                Vec2::new(width, 36.0),
                                Sense::hover(),
                            );
                            let p = ui.painter().clone();
                            let mut x = row.left();
                            for (i, term) in recent.iter().enumerate().take(6) {
                                let galley = p.layout_no_wrap(
                                    term.clone(),
                                    font(11.0, Weight::Medium),
                                    theme.text_dim,
                                );
                                let w = galley.size().x + 24.0;
                                if x + w > row.right() {
                                    break;
                                }
                                let rect = Rect::from_min_size(
                                    Pos2::new(x, row.top() + 4.0),
                                    Vec2::new(w, 27.0),
                                );
                                let resp = ui
                                    .interact(
                                        rect,
                                        ui.scope_id().with(("recent-search", i)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                p.rect(
                                    rect,
                                    CornerRadius::same(8),
                                    if resp.hovered() {
                                        theme.panel_hi
                                    } else {
                                        theme.panel
                                    },
                                    Stroke::new(1.0, theme.border_soft),
                                    StrokeKind::Inside,
                                );
                                p.galley(
                                    rect.center() - galley.size() * 0.5,
                                    galley,
                                    theme.text_dim,
                                );
                                if resp.clicked() {
                                    run_search = Some(term.clone());
                                }
                                x += w + 8.0;
                            }
                        }
                        return;
                    }

                    // Categorias.
                    let (tabs_row, _) =
                        ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
                    let p = ui.painter().clone();
                    let mut x = tabs_row.left();
                    for (i, (value, label)) in [
                        (SearchTab::All, "Tudo"),
                        (SearchTab::Tracks, "Músicas"),
                        (SearchTab::Artists, "Artistas"),
                        (SearchTab::Albums, "Álbuns"),
                        (SearchTab::Playlists, "Playlists"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let galley = p.layout_no_wrap(
                            label.to_string(),
                            font(11.5, Weight::Medium),
                            theme.text_dim,
                        );
                        let w = galley.size().x + 26.0;
                        let rect = Rect::from_min_size(
                            Pos2::new(x, tabs_row.top() + 4.0),
                            Vec2::new(w, 28.0),
                        );
                        let resp = ui
                            .interact(rect, ui.scope_id().with(("search-tab", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let active = tab == value;
                        p.rect(
                            rect,
                            CornerRadius::same(8),
                            if active {
                                alpha(theme.accent, 26)
                            } else if resp.hovered() {
                                theme.panel_hi
                            } else {
                                theme.panel
                            },
                            Stroke::new(
                                1.0,
                                if active {
                                    alpha(theme.accent, 90)
                                } else {
                                    theme.border_soft
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        p.galley(
                            rect.center() - galley.size() * 0.5,
                            galley,
                            if active { theme.accent } else { theme.text_dim },
                        );
                        if resp.clicked() {
                            clicked_tab = Some(value);
                        }
                        x += w + 8.0;
                    }

                    if let Some(corrected) = &results.corrected {
                        if !corrected.eq_ignore_ascii_case(&query) {
                            let (row, _) =
                                ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
                            text(
                                ui.painter(),
                                Pos2::new(row.left(), row.top() + 4.0),
                                format!("Mostrando resultados para \"{corrected}\""),
                                11.0,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }
                    }

                    if loading {
                        ui.add_space(10.0);
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
                        text(
                            ui.painter(),
                            Pos2::new(row.left(), row.top()),
                            "Buscando no YouTube Music…",
                            11.5,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    } else if let Some(err) = &error {
                        if results.tracks.is_empty() && results.artists.is_empty() {
                            ui.add_space(10.0);
                            let (row, _) =
                                ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
                            text(
                                ui.painter(),
                                Pos2::new(row.left(), row.top()),
                                fit(ui.painter(), err, width, 11.5, Weight::Regular),
                                11.5,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }
                    }

                    let show_all = tab == SearchTab::All;

                    if show_all && !local.is_empty() {
                        paint::paint_section_title(ui, width, "NA SUA BIBLIOTECA", theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &local,
                            covers,
                        &mut cover_reqs,
                            theme,
                            "search-local",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((local.clone(), i, Page::Search));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((local.clone(), ci, cpos));
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Artists) && !results.artists.is_empty() {
                        paint::paint_section_title(ui, width, "ARTISTAS", theme);
                        let cards: Vec<(String, String, String)> = results
                            .artists
                            .iter()
                            .take(12)
                            .map(|a| {
                                (
                                    format!("ar-{}", a.id),
                                    a.name.clone(),
                                    a.listeners
                                        .map(|n| format!("{} ouvintes", human_count(n)))
                                        .unwrap_or_else(|| "Artista".into()),
                                )
                            })
                            .collect();
                        if let Some(i) = paint::paint_media_cards(
                            ui,
                            width,
                            &cards,
                            covers,
                            theme,
                            "search-artists",
                        ) {
                            open_artist = Some(results.artists[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Albums) && !results.albums.is_empty() {
                        paint::paint_section_title(ui, width, "ÁLBUNS E SINGLES", theme);
                        let cards: Vec<(String, String, String)> = results
                            .albums
                            .iter()
                            .take(12)
                            .map(|a| {
                                let sub = match a.year {
                                    Some(year) => {
                                        format!("{} · {} · {}", a.kind, a.artist, year)
                                    }
                                    None => format!("{} · {}", a.kind, a.artist),
                                };
                                (format!("ab-{}", a.id), a.name.clone(), sub)
                            })
                            .collect();
                        if let Some(i) = paint::paint_media_cards(
                            ui,
                            width,
                            &cards,
                            covers,
                            theme,
                            "search-albums",
                        ) {
                            open_album = Some(results.albums[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Playlists) && !results.playlists.is_empty() {
                        paint::paint_section_title(ui, width, "PLAYLISTS", theme);
                        let cards: Vec<(String, String, String)> = results
                            .playlists
                            .iter()
                            .take(12)
                            .map(|p| {
                                let sub = match p.track_count {
                                    Some(count) => format!("{} · {} faixas", p.author, count),
                                    None => p.author.clone(),
                                };
                                (format!("pl-{}", p.id), p.name.clone(), sub)
                            })
                            .collect();
                        if let Some(i) = paint::paint_media_cards(
                            ui,
                            width,
                            &cards,
                            covers,
                            theme,
                            "search-playlists",
                        ) {
                            open_playlist = Some(results.playlists[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if (show_all || tab == SearchTab::Tracks) && !results.tracks.is_empty() {
                        let title = if show_all {
                            "YOUTUBE MUSIC"
                        } else {
                            "MÚSICAS"
                        };
                        paint::paint_section_title(ui, width, title, theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &results.tracks,
                            covers,
                        &mut cover_reqs,
                            theme,
                            "search-tracks",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((results.tracks.clone(), i, Page::Search));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((results.tracks.clone(), ci, cpos));
                        }
                    }

                    if results.tracks.is_empty()
                        && results.artists.is_empty()
                        && results.albums.is_empty()
                        && results.playlists.is_empty()
                        && !loading
                    {
                        ui.add_space(20.0);
                        let (row, _) =
                            ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
                        text_center(
                            ui.painter(),
                            row.center(),
                            "Nada encontrado. Tente outro termo.",
                            12.0,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    }
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if let Some(tab) = clicked_tab {
            self.search_tab = tab;
        }
        if let Some(query) = run_search {
            self.submit_search(query);
        }
        if let Some(id) = open_artist {
            self.open_artist(id);
        }
        if let Some(id) = open_album {
            self.open_album(id);
        }
        if let Some(id) = open_playlist {
            self.open_playlist(id);
        }
        if let Some((list, i, pos)) = ctx_req {
            if let Some(track) = list.get(i) {
                self.open_track_menu(track.clone(), pos, None);
            }
        }
        if let Some((list, index, page)) = play {
            self.play_queue(list, index, page);
        }
    }

    fn draw_artist(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let view = match &self.artist_view {
            LoadState::Ready(view) => view.clone(),
            LoadState::Failed(err) => {
                paint::paint_page_message(ui, screen, top, err, theme);
                return;
            }
            _ => {
                paint::paint_page_message(ui, screen, top, "Carregando perfil do artista…", theme);
                return;
            }
        };

        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        self.ensure_image(&format!("ar-{}", view.id), view.image_url.as_deref());
        for album in view.albums.iter().take(10) {
            self.ensure_image(&format!("ab-{}", album.id), album.cover_url.as_deref());
        }
        for album in view.singles.iter().take(10) {
            self.ensure_image(&format!("ab-{}", album.id), album.cover_url.as_deref());
        }
        for playlist in view.playlists.iter().take(10) {
            self.ensure_image(
                &format!("pl-{}", playlist.id),
                playlist.cover_url.as_deref(),
            );
        }
        for artist in view.related.iter().take(10) {
            self.ensure_image(&format!("ar-{}", artist.id), artist.image_url.as_deref());
        }
        let local: Vec<Track> = {
            let key = view
                .name
                .split(',')
                .next()
                .unwrap_or(&view.name)
                .trim()
                .to_lowercase();
            self.library_tracks
                .iter()
                .filter(|t| t.artist.to_lowercase().contains(&key))
                .cloned()
                .collect()
        };

        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        let mut open_artist: Option<String> = None;
        let mut open_album: Option<String> = None;
        let mut open_playlist: Option<String> = None;
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut radio = false;
        let mut toggle_follow = false;
        let following = self.settings.followed_artists.iter().any(|id| *id == view.id);

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("artist-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let header_h = if width < 640.0 { 200.0 } else { 168.0 };
                    let (header, _) =
                        ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                    let art_size = if width < 640.0 { 96.0 } else { 148.0 };
                    let art = Rect::from_min_size(
                        Pos2::new(header.left() + 2.0, header.top() + 4.0),
                        Vec2::splat(art_size),
                    );
                    paint::paint_cover(
                        &p,
                        art,
                        covers.get(&format!("ar-{}", view.id)),
                        theme,
                        Icon::Music,
                    );
                    let info_x = art.right() + 18.0;
                    let info_w = (header.right() - info_x - 4.0).max(120.0);
                    let mut y = header.top() + 6.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.name, info_w, 24.0, Weight::SemiBold),
                        24.0,
                        Weight::SemiBold,
                        theme.text,
                    );
                    y += 32.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        "ARTISTA",
                        8.5,
                        Weight::SemiBold,
                        theme.accent,
                    );
                    if let Some(listeners) = view.listeners {
                        text(
                            &p,
                            Pos2::new(info_x + 58.0, y),
                            format!("{} ouvintes mensais", human_count(listeners)),
                            10.5,
                            Weight::Regular,
                            theme.text_faint,
                        );
                    }
                    y += 16.0;
                    if !view.description.is_empty() {
                        let summary: String = view.description.chars().take(260).collect();
                        let galley =
                            p.layout(summary, font(11.5, Weight::Regular), theme.text_dim, info_w);
                        let h = galley.size().y.min(52.0);
                        p.with_clip_rect(Rect::from_min_size(
                            Pos2::new(info_x, y),
                            Vec2::new(info_w, h),
                        ))
                        .galley(
                            Pos2::new(info_x, y),
                            galley,
                            theme.text_dim,
                        );
                        y += h + 8.0;
                    }
                    if view.radio_id.is_some() && y + 30.0 < header.bottom() {
                        let btn = Rect::from_min_size(Pos2::new(info_x, y), Vec2::new(148.0, 30.0));
                        if button(ui, btn, "Rádio do artista", ButtonKind::Primary, theme).clicked()
                        {
                            radio = true;
                        }
                        if !view.top_tracks.is_empty() {
                            let btn = Rect::from_min_size(
                                Pos2::new(btn.right() + 8.0, y),
                                Vec2::new(112.0, 30.0),
                            );
                            if button(ui, btn, "Tocar tudo", ButtonKind::Outline, theme).clicked() {
                                play = Some((view.top_tracks.clone(), 0, Page::Artist));
                            }
                        }
                    }
                    // Seguir o artista: a escrita vai para a conta, o botão muda na hora.
                    if y + 30.0 < header.bottom() {
                        let x = if view.radio_id.is_some() {
                            info_x + 276.0
                        } else {
                            info_x
                        };
                        if x + 124.0 <= header.right() {
                            let btn = Rect::from_min_size(
                                Pos2::new(x, y),
                                Vec2::new(124.0, 30.0),
                            );
                            let label = if following {
                                "Seguindo ✓"
                            } else {
                                "Seguir artista"
                            };
                            if button(ui, btn, label, ButtonKind::Outline, theme).clicked() {
                                toggle_follow = true;
                            }
                        }
                    }
                    ui.add_space(8.0);

                    if !view.top_tracks.is_empty() {
                        paint::paint_section_title(ui, width, "MÚSICAS POPULARES", theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &view.top_tracks,
                            covers,
                            &mut cover_reqs,
                            theme,
                            "artist-top",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((view.top_tracks.clone(), i, Page::Artist));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((view.top_tracks.clone(), ci, cpos));
                        }
                        ui.add_space(8.0);
                    }

                    if !view.albums.is_empty() {
                        paint::paint_section_title(ui, width, "ÁLBUNS E EPs", theme);
                        let cards = album_cards(&view.albums);
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-albums")
                        {
                            open_album = Some(view.albums[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !view.singles.is_empty() {
                        paint::paint_section_title(ui, width, "SINGLES", theme);
                        let cards = album_cards(&view.singles);
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-singles")
                        {
                            open_album = Some(view.singles[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !view.playlists.is_empty() {
                        paint::paint_section_title(ui, width, "PLAYLISTS COM O ARTISTA", theme);
                        let cards: Vec<(String, String, String)> = view
                            .playlists
                            .iter()
                            .take(12)
                            .map(|p| {
                                let sub = match p.track_count {
                                    Some(count) => format!("{} · {} faixas", p.author, count),
                                    None => p.author.clone(),
                                };
                                (format!("pl-{}", p.id), p.name.clone(), sub)
                            })
                            .collect();
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-lists")
                        {
                            open_playlist = Some(view.playlists[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !view.related.is_empty() {
                        paint::paint_section_title(ui, width, "ARTISTAS RELACIONADOS", theme);
                        let cards: Vec<(String, String, String)> = view
                            .related
                            .iter()
                            .take(12)
                            .map(|a| {
                                (
                                    format!("ar-{}", a.id),
                                    a.name.clone(),
                                    a.listeners
                                        .map(|n| format!("{} ouvintes", human_count(n)))
                                        .unwrap_or_else(|| "Artista".into()),
                                )
                            })
                            .collect();
                        if let Some(i) =
                            paint::paint_media_cards(ui, width, &cards, covers, theme, "artist-related")
                        {
                            open_artist = Some(view.related[i].id.clone());
                        }
                        ui.add_space(8.0);
                    }

                    if !local.is_empty() {
                        paint::paint_section_title(ui, width, "NA SUA BIBLIOTECA", theme);
                        let hit = paint_track_list(
                            ui,
                            width,
                            &local,
                            covers,
                            &mut cover_reqs,
                            theme,
                            "artist-local",
                            now_id.as_deref(),
                        );
                        if let Some(i) = hit.clicked {
                            play = Some((local.clone(), i, Page::Artist));
                        }
                        if let Some((ci, cpos)) = hit.ctx {
                            ctx_req = Some((local.clone(), ci, cpos));
                        }
                    }
                    ui.add_space(14.0);
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if toggle_follow {
            let channel_id = view.id.clone();
            let follow = !following;
            if follow {
                self.settings.followed_artists.push(channel_id.clone());
            } else {
                self.settings.followed_artists.retain(|id| *id != channel_id);
            }
            crate::storage::save_settings(&self.settings);
            self.yt.send(YtCommand::FollowArtist {
                channel_id,
                follow,
            });
            self.set_status(if follow {
                "Seguindo artista na sua conta…"
            } else {
                "Deixando de seguir o artista…"
            });
        }
        if radio {
            if let Some(id) = view.radio_id.clone() {
                self.yt_loading = true;
                self.yt.send(YtCommand::ArtistRadio(id));
            }
        }
        if let Some(id) = open_artist {
            self.open_artist(id);
        }
        if let Some(id) = open_album {
            self.open_album(id);
        }
        if let Some(id) = open_playlist {
            self.open_playlist(id);
        }
        if let Some((list, i, pos)) = ctx_req {
            if let Some(track) = list.get(i) {
                self.open_track_menu(track.clone(), pos, None);
            }
        }
        if let Some((list, index, page)) = play {
            self.play_queue(list, index, page);
        }
    }

    fn draw_album(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let view = match &self.album_view {
            LoadState::Ready(view) => view.clone(),
            LoadState::Failed(err) => {
                paint::paint_page_message(ui, screen, top, err, theme);
                return;
            }
            _ => {
                paint::paint_page_message(ui, screen, top, "Carregando álbum…", theme);
                return;
            }
        };

        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        let cache_id = format!("ab-{}", view.id);
        self.ensure_image(&cache_id, view.cover_url.as_deref());
        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        let mut open_artist: Option<String> = None;
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut play_all = false;
        let mut toggle_save = false;
        let album_saved = view
            .playlist_id
            .as_ref()
            .map(|id| self.settings.saved_collections.iter().any(|s| s == id))
            .unwrap_or(false);

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("album-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let header_h = if width < 640.0 { 200.0 } else { 168.0 };
                    let (header, _) =
                        ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                    let art_size = if width < 640.0 { 96.0 } else { 148.0 };
                    let art = Rect::from_min_size(
                        Pos2::new(header.left() + 2.0, header.top() + 4.0),
                        Vec2::splat(art_size),
                    );
                    paint::paint_cover(&p, art, covers.get(&cache_id), theme, Icon::Music);
                    let info_x = art.right() + 18.0;
                    let info_w = (header.right() - info_x - 4.0).max(120.0);
                    let mut y = header.top() + 6.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.name, info_w, 24.0, Weight::SemiBold),
                        24.0,
                        Weight::SemiBold,
                        theme.text,
                    );
                    y += 32.0;
                    let artist_rect = Rect::from_min_size(
                        Pos2::new(info_x, y - 2.0),
                        Vec2::new(info_w.min(320.0), 20.0),
                    );
                    let artist_resp = ui
                        .interact(
                            artist_rect,
                            ui.scope_id().with("album-artist"),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.artist, info_w, 13.0, Weight::Medium),
                        13.0,
                        Weight::Medium,
                        if artist_resp.hovered() {
                            theme.accent
                        } else {
                            theme.text_dim
                        },
                    );
                    if artist_resp.clicked() {
                        if let Some(id) = view.artist_id.clone() {
                            open_artist = Some(id);
                        }
                    }
                    y += 22.0;
                    let meta = match view.year {
                        Some(year) => format!(
                            "{} · {} faixas · {}",
                            year,
                            view.tracks.len(),
                            fmt_duration(view.duration())
                        ),
                        None => format!(
                            "{} faixas · {}",
                            view.tracks.len(),
                            fmt_duration(view.duration())
                        ),
                    };
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &meta, info_w, 10.5, Weight::Regular),
                        10.5,
                        Weight::Regular,
                        theme.text_faint,
                    );
                    y += 24.0;
                    if !view.tracks.is_empty() {
                        let btn = Rect::from_min_size(Pos2::new(info_x, y), Vec2::new(128.0, 30.0));
                        if button(ui, btn, "Tocar álbum", ButtonKind::Primary, theme).clicked() {
                            play_all = true;
                        }
                        if view.playlist_id.is_some() {
                            let btn = Rect::from_min_size(
                                Pos2::new(info_x + 136.0, y),
                                Vec2::new(112.0, 30.0),
                            );
                            let label = if album_saved { "Salvo ✓" } else { "Salvar" };
                            if button(ui, btn, label, ButtonKind::Outline, theme).clicked() {
                                toggle_save = true;
                            }
                        }
                    }
                    ui.add_space(8.0);
                    paint::paint_section_title(ui, width, "FAIXAS", theme);
                    let hit = paint_track_list(
                        ui,
                        width,
                        &view.tracks,
                        covers,
                        &mut cover_reqs,
                        theme,
                        "album-tracks",
                        now_id.as_deref(),
                    );
                    if let Some(i) = hit.clicked {
                        play = Some((view.tracks.clone(), i, Page::Album));
                    }
                    if let Some((ci, cpos)) = hit.ctx {
                        ctx_req = Some((view.tracks.clone(), ci, cpos));
                    }
                    ui.add_space(14.0);
                });
        });

        if let Some(id) = open_artist {
            self.open_artist(id);
        }
        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if toggle_save {
            if let Some(id) = view.playlist_id.clone() {
                let saved = self.settings.saved_collections.iter().any(|s| *s == id);
                if saved {
                    self.settings.saved_collections.retain(|s| *s != id);
                } else {
                    self.settings.saved_collections.push(id.clone());
                }
                crate::storage::save_settings(&self.settings);
                self.yt.send(YtCommand::SaveCollection {
                    playlist_id: id,
                    saved: !saved,
                });
                self.set_status(if saved {
                    "Álbum removido da biblioteca"
                } else {
                    "Álbum salvo na biblioteca"
                });
            }
        }
        if play_all {
            self.play_queue(view.tracks.clone(), 0, Page::Album);
        }
        if let Some((list, i, pos)) = ctx_req {
            if let Some(track) = list.get(i) {
                self.open_track_menu(track.clone(), pos, None);
            }
        }
        if let Some((list, index, page)) = play {
            self.play_queue(list, index, page);
        }
    }

    fn draw_playlist(&mut self, ui: &mut Ui, screen: Rect, top: f32, main_h: f32, theme: &Theme) {
        let view = match &self.playlist_view {
            LoadState::Ready(view) => view.clone(),
            LoadState::Failed(err) => {
                paint::paint_page_message(ui, screen, top, err, theme);
                return;
            }
            _ => {
                paint::paint_page_message(ui, screen, top, "Carregando playlist…", theme);
                return;
            }
        };

        let left = screen.left() + CONTENT_X;
        let width = (screen.right() - RIGHT_PAD - left).max(320.0);
        let cache_id = format!("pl-{}", view.id);
        self.ensure_image(&cache_id, view.cover_url.as_deref());
        let covers = &self.covers;
        let mut cover_reqs: Vec<Track> = Vec::new();
        let now_id = self.current().map(|t| t.id.clone());
        let mut play: Option<(Vec<Track>, usize, Page)> = None;
        let mut ctx_req: Option<(Vec<Track>, usize, Pos2)> = None;
        let mut play_all = false;
        let mut toggle_save = false;
        let playlist_saved = self.settings.saved_collections.iter().any(|s| *s == view.id);

        let area = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, main_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("playlist-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let p = ui.painter().clone();
                    let header_h = if width < 640.0 { 210.0 } else { 172.0 };
                    let (header, _) =
                        ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                    let art_size = if width < 640.0 { 96.0 } else { 148.0 };
                    let art = Rect::from_min_size(
                        Pos2::new(header.left() + 2.0, header.top() + 4.0),
                        Vec2::splat(art_size),
                    );
                    paint::paint_cover(&p, art, covers.get(&cache_id), theme, Icon::Music);
                    let info_x = art.right() + 18.0;
                    let info_w = (header.right() - info_x - 4.0).max(120.0);
                    let mut y = header.top() + 6.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(&p, &view.name, info_w, 23.0, Weight::SemiBold),
                        23.0,
                        Weight::SemiBold,
                        theme.text,
                    );
                    y += 32.0;
                    text(
                        &p,
                        Pos2::new(info_x, y),
                        fit(
                            &p,
                            &format!("Playlist · {} · {} faixas", view.author, view.tracks.len()),
                            info_w,
                            10.5,
                            Weight::Regular,
                        ),
                        10.5,
                        Weight::Regular,
                        theme.text_faint,
                    );
                    y += 20.0;
                    if !view.description.is_empty() {
                        let summary: String = view.description.chars().take(200).collect();
                        let galley =
                            p.layout(summary, font(11.0, Weight::Regular), theme.text_dim, info_w);
                        let h = galley.size().y.min(40.0);
                        p.with_clip_rect(Rect::from_min_size(
                            Pos2::new(info_x, y),
                            Vec2::new(info_w, h),
                        ))
                        .galley(
                            Pos2::new(info_x, y),
                            galley,
                            theme.text_dim,
                        );
                        y += h + 6.0;
                    }
                    if !view.tracks.is_empty() && y + 30.0 < header.bottom() {
                        let btn = Rect::from_min_size(Pos2::new(info_x, y), Vec2::new(136.0, 30.0));
                        if button(ui, btn, "Tocar playlist", ButtonKind::Primary, theme).clicked() {
                            play_all = true;
                        }
                        let btn = Rect::from_min_size(
                            Pos2::new(info_x + 144.0, y),
                            Vec2::new(112.0, 30.0),
                        );
                        let label = if playlist_saved { "Salvo ✓" } else { "Salvar" };
                        if button(ui, btn, label, ButtonKind::Outline, theme).clicked() {
                            toggle_save = true;
                        }
                    }
                    ui.add_space(8.0);
                    paint::paint_section_title(ui, width, "FAIXAS", theme);
                    let hit = paint_track_list(
                        ui,
                        width,
                        &view.tracks,
                        covers,
                        &mut cover_reqs,
                        theme,
                        "playlist-tracks",
                        now_id.as_deref(),
                    );
                    if let Some(i) = hit.clicked {
                        play = Some((view.tracks.clone(), i, Page::Playlist));
                    }
                    if let Some((ci, cpos)) = hit.ctx {
                        ctx_req = Some((view.tracks.clone(), ci, cpos));
                    }
                    ui.add_space(14.0);
                });
        });

        for track in cover_reqs {
            self.ensure_cover(&track);
        }
        if toggle_save {
            let saved = self.settings.saved_collections.iter().any(|s| *s == view.id);
            if saved {
                self.settings.saved_collections.retain(|s| *s != view.id);
            } else {
                self.settings.saved_collections.push(view.id.clone());
            }
            crate::storage::save_settings(&self.settings);
            self.yt.send(YtCommand::SaveCollection {
                playlist_id: view.id.clone(),
                saved: !saved,
            });
            self.set_status(if saved {
                "Playlist removida da biblioteca"
            } else {
                "Playlist salva na biblioteca"
            });
        }
        if play_all {
            self.play_queue(view.tracks.clone(), 0, Page::Playlist);
        }
        if let Some((list, i, pos)) = ctx_req {
            if let Some(track) = list.get(i) {
                self.open_track_menu(track.clone(), pos, None);
            }
        }
        if let Some((list, index, page)) = play {
            self.play_queue(list, index, page);
        }
    }

    fn draw_table(&mut self, ui: &mut Ui, screen: Rect, main_top: f32, main_h: f32, theme: &Theme) {
        let left = screen.left() + CONTENT_X;
        let content_w = (screen.right() - RIGHT_PAD - left).max(320.0);
        let col_w = (content_w * 0.29).clamp(200.0, 248.0);
        let table_x = if screen.width() < 1050.0 {
            left
        } else {
            left + col_w + 44.0
        };
        let table_w = screen.right() - RIGHT_PAD - table_x;
        let header_h = 36.0;
        let row_h = 38.0;
        // Espaço extra à direita para o coração e o "⋯" de cada linha.
        let time_w = 54.0 + 56.0;
        let num_w = 26.0;
        let art_w = 36.0;
        let show_album = table_w >= 500.0;
        let album_w = if show_album {
            (table_w * 0.25).clamp(100.0, 240.0)
        } else {
            0.0
        };
        let artist_w = (table_w * 0.22).clamp(90.0, 210.0);
        let title_w = (table_w - num_w - art_w - time_w - album_w - artist_w - 46.0).max(120.0);

        let x_num = table_x;
        let x_art = x_num + num_w;
        let x_title = x_art + art_w;
        let x_artist = x_title + title_w + 14.0;
        let x_album = x_artist + artist_w + 12.0;
        let x_time = table_x + table_w;

        let p = ui.painter().clone();
        let p = &p;
        text(
            p,
            Pos2::new(x_num, main_top + 8.0),
            "#",
            10.5,
            Weight::Medium,
            theme.text_faint,
        );
        text(
            p,
            Pos2::new(x_title, main_top + 10.0),
            "TÍTULO",
            9.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        text(
            p,
            Pos2::new(x_artist, main_top + 10.0),
            "ARTISTA",
            9.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        if show_album {
            text(
                p,
                Pos2::new(x_album, main_top + 10.0),
                "ÁLBUM",
                9.0,
                Weight::SemiBold,
                theme.text_faint,
            );
        }
        text_right(
            p,
            Pos2::new(x_time, main_top + 10.0),
            "TEMPO",
            9.0,
            Weight::SemiBold,
            theme.text_faint,
        );
        p.hline(
            table_x..=table_x + table_w,
            main_top + 32.0,
            Stroke::new(1.0, theme.border_soft),
        );

        let rows_top = main_top + header_h;
        let rows_avail = (main_top + main_h - rows_top).max(row_h);
        let rows_h = (rows_avail / row_h).floor() * row_h;
        let rows_rect = Rect::from_min_max(
            Pos2::new(table_x, rows_top),
            Pos2::new(table_x + table_w, rows_top + rows_h),
        );
        let filtered = self.filtered();
        let seeds: Vec<Track> = filtered
            .iter()
            .take(18)
            .map(|&idx| self.tracks[idx].clone())
            .collect();
        for track in seeds {
            self.ensure_cover(&track);
        }
        if filtered.is_empty() {
            let message = if self.page != Page::Local && self.yt_loading {
                "Carregando do YouTube Music…"
            } else if self.page != Page::Local {
                self.yt_error
                    .as_deref()
                    .unwrap_or("Nenhuma faixa encontrada")
            } else {
                "Nenhuma faixa encontrada"
            };
            text_center(
                ui.painter(),
                rows_rect.center(),
                message,
                12.0,
                Weight::Regular,
                theme.text_faint,
            );
            return;
        }

        let mut clicked: Option<usize> = None;
        let mut ctx_req: Option<(usize, Pos2)> = None;
        let mut like_req: Option<usize> = None;
        let mut clicked_artist: Option<String> = None;
        let mut clicked_album: Option<String> = None;
        let mut cover_requests: Vec<usize> = Vec::new();
        let current_id = self.current().map(|t| t.id.clone());
        let time = self.spec_time;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("track-rows")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(table_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, &idx) in filtered.iter().enumerate() {
                        let (row, resp) =
                            ui.allocate_exact_size(Vec2::new(table_w, row_h), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let track = &self.tracks[idx];
                        if row.intersects(ui.clip_rect())
                            && !self.covers.contains_key(&track.id)
                            && !self.cover_missing.contains(&track.id)
                        {
                            cover_requests.push(idx);
                        }
                        let is_sel = current_id.as_deref() == Some(track.id.as_str());
                        let painter = ui.painter();
                        let cy = row.center().y;
                        if is_sel {
                            painter.rect_filled(
                                row,
                                CornerRadius::same(9),
                                alpha(theme.accent, 20),
                            );
                            painter.rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(row.left(), cy - 12.0),
                                    Pos2::new(row.left() + 3.0, cy + 12.0),
                                ),
                                CornerRadius::same(2),
                                theme.accent,
                            );
                        } else if resp.hovered() {
                            painter.rect_filled(
                                row,
                                CornerRadius::same(9),
                                Color32::from_white_alpha(7),
                            );
                        }
                        if is_sel {
                            let eq = Rect::from_center_size(
                                Pos2::new(row.left() + 16.0, cy),
                                Vec2::new(9.0, 13.0),
                            );
                            ui::equalizer(painter, eq, theme.accent, time + n as f64);
                        } else {
                            text(
                                painter,
                                Pos2::new(row.left() + 7.0, cy - 7.0),
                                format!("{:02}", n + 1),
                                10.0,
                                Weight::Regular,
                                theme.text_faint,
                            );
                        }

                        let art = Rect::from_center_size(
                            Pos2::new(row.left() + num_w + art_w * 0.5 - 2.0, cy),
                            Vec2::splat(28.0),
                        );
                        if let Some(cover) = self.covers.get(&track.id) {
                            painter.image(
                                cover.texture.id(),
                                art,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            painter.rect_filled(
                                art,
                                CornerRadius::same(6),
                                mix(theme.panel_hi, theme.accent, 0.10),
                            );
                            icon(
                                painter,
                                art.center(),
                                12.0,
                                Icon::Music,
                                theme.text_faint,
                                1.3,
                            );
                        }
                        if resp.hovered() {
                            painter.rect_filled(
                                art,
                                CornerRadius::same(6),
                                Color32::from_black_alpha(120),
                            );
                            icon(
                                painter,
                                art.center() + Vec2::new(1.0, 0.0),
                                12.0,
                                Icon::Play,
                                Color32::WHITE,
                                1.5,
                            );
                        }

                        text(
                            painter,
                            Pos2::new(row.left() + (x_title - table_x), cy - 8.0),
                            fit(
                                painter,
                                &track.title,
                                title_w - 6.0,
                                if is_sel { 12.5 } else { 12.0 },
                                if is_sel {
                                    Weight::Medium
                                } else {
                                    Weight::Regular
                                },
                            ),
                            if is_sel { 12.5 } else { 12.0 },
                            if is_sel {
                                Weight::Medium
                            } else {
                                Weight::Regular
                            },
                            theme.text,
                        );
                        text(
                            painter,
                            Pos2::new(row.left() + (x_artist - table_x), cy - 7.5),
                            fit(
                                painter,
                                &track.artist,
                                artist_w - 10.0,
                                11.5,
                                Weight::Regular,
                            ),
                            11.5,
                            Weight::Regular,
                            if is_sel {
                                theme.text_dim
                            } else {
                                theme.text_faint
                            },
                        );
                        if show_album {
                            let album_rect = Rect::from_min_size(
                                Pos2::new(row.left() + (x_album - table_x), row.top() + 4.0),
                                Vec2::new(album_w, row_h - 8.0),
                            );
                            let album_resp = ui.interact(
                                album_rect,
                                ui.scope_id().with(("row-album", idx)),
                                Sense::click(),
                            );
                            let clickable = track.album_id.is_some();
                            if clickable {
                                ui.ctx().set_cursor_icon(if album_resp.hovered() {
                                    egui::CursorIcon::PointingHand
                                } else {
                                    egui::CursorIcon::Default
                                });
                            }
                            text(
                                painter,
                                Pos2::new(row.left() + (x_album - table_x), cy - 7.5),
                                fit(painter, &track.album, album_w - 10.0, 11.0, Weight::Regular),
                                11.0,
                                Weight::Regular,
                                if clickable && album_resp.hovered() {
                                    theme.accent
                                } else {
                                    theme.text_faint
                                },
                            );
                            if clickable && album_resp.clicked() {
                                clicked_album = track.album_id.clone();
                            }
                        }
                        if track.artist_id.is_some() {
                            let artist_rect = Rect::from_min_size(
                                Pos2::new(row.left() + (x_artist - table_x), row.top() + 4.0),
                                Vec2::new(artist_w, row_h - 8.0),
                            );
                            let artist_resp = ui.interact(
                                artist_rect,
                                ui.scope_id().with(("row-artist", idx)),
                                Sense::click(),
                            );
                            ui.ctx().set_cursor_icon(if artist_resp.hovered() {
                                egui::CursorIcon::PointingHand
                            } else {
                                egui::CursorIcon::Default
                            });
                            if artist_resp.hovered() {
                                text(
                                    painter,
                                    Pos2::new(row.left() + (x_artist - table_x), cy - 7.5),
                                    fit(
                                        painter,
                                        &track.artist,
                                        artist_w - 10.0,
                                        11.5,
                                        Weight::Medium,
                                    ),
                                    11.5,
                                    Weight::Medium,
                                    theme.accent,
                                );
                            }
                            if artist_resp.clicked() {
                                clicked_artist = track.artist_id.clone();
                            }
                        }
                        text_right(
                            painter,
                            Pos2::new(row.right() - 2.0, cy - 7.0),
                            fmt_time(track.duration),
                            10.5,
                            Weight::Regular,
                            theme.text_faint,
                        );

                        // Coração (curtir/descurtir) e "⋯" (compartilhar link e
                        // adicionar à playlist). Criados depois da linha, então
                        // recebem o clique antes dela.
                        let liked_row = self.is_liked(&track.id);
                        let heart_rect = Rect::from_center_size(
                            Pos2::new(row.right() - 78.0, cy),
                            Vec2::splat(26.0),
                        );
                        let heart_resp = ui
                            .interact(heart_rect, ui.scope_id().with(("row-like", idx)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if liked_row {
                                "Remover das curtidas"
                            } else {
                                "Curtir"
                            });
                        if heart_resp.hovered() {
                            painter.rect_filled(
                                heart_rect,
                                CornerRadius::same(7),
                                Color32::from_white_alpha(14),
                            );
                        }
                        icon(
                            painter,
                            heart_rect.center(),
                            20.0,
                            if liked_row { Icon::HeartFilled } else { Icon::Heart },
                            if liked_row {
                                theme.accent
                            } else if heart_resp.hovered() {
                                theme.text
                            } else {
                                theme.text_faint
                            },
                            1.5,
                        );
                        if heart_resp.clicked() {
                            like_req = Some(idx);
                        }

                        let more_rect = Rect::from_center_size(
                            Pos2::new(row.right() - 52.0, cy),
                            Vec2::splat(26.0),
                        );
                        let more_resp = ui
                            .interact(more_rect, ui.scope_id().with(("row-more", idx)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Mais opções");
                        if more_resp.hovered() {
                            painter.rect_filled(
                                more_rect,
                                CornerRadius::same(7),
                                Color32::from_white_alpha(14),
                            );
                        }
                        icon(
                            painter,
                            more_rect.center(),
                            16.0,
                            Icon::More,
                            if more_resp.hovered() { theme.text } else { theme.text_faint },
                            1.5,
                        );
                        if more_resp.clicked() {
                            // O menu abre embaixo do botão, virado para a esquerda.
                            ctx_req = Some((idx, Pos2::new(more_rect.right() - 208.0, more_rect.bottom() + 4.0)));
                        }

                        if resp.clicked() {
                            clicked = Some(idx);
                        }
                        if resp.secondary_clicked() {
                            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                                ctx_req = Some((idx, pos));
                            }
                        }
                    }
                });
        });

        if let Some((idx, pos)) = ctx_req {
            if let Some(track) = self.tracks.get(idx).cloned() {
                self.open_track_menu(track, pos, None);
            }
        }
        if let Some(idx) = like_req {
            if let Some(track) = self.tracks.get(idx).cloned() {
                self.toggle_like_track(track);
            }
        }

        // Limita quantas capas entram na fila por frame para rolagem rápida
        // não disparar dezenas de leituras de arquivo de uma vez.
        for idx in cover_requests.into_iter().take(4) {
            if let Some(track) = self.tracks.get(idx).cloned() {
                self.ensure_cover(&track);
            }
        }

        if let Some(id) = clicked_artist {
            self.open_artist(id);
        } else if let Some(id) = clicked_album {
            self.open_album(id);
        } else if let Some(idx) = clicked {
            self.select(idx);
        }
    }

    /// Painel lateral do Início: fila, letra e comentários da faixa atual.
    fn draw_dock(&mut self, ui: &mut Ui, rect: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        self.paint_shell(p, rect, CornerRadius::same(14), theme);

        // Abas.
        let tabs = [
            (Dock::Queue, "Fila"),
            (Dock::Lyrics, "Letra"),
            (Dock::Comments, "Comentários"),
        ];
        let mut tab_x = rect.left() + 16.0;
        let mut underline: Option<(f32, f32)> = None;
        for (dock, label) in tabs {
            let w = p
                .layout_no_wrap(label.to_string(), font(10.5, Weight::Medium), theme.text)
                .size()
                .x;
            let tab = Rect::from_min_size(Pos2::new(tab_x, rect.top() + 14.0), Vec2::new(w, 15.0));
            let resp = ui
                .interact(
                    tab.expand2(Vec2::new(7.0, 6.0)),
                    ui.scope_id().with(("dock-tab", label)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = self.dock == dock;
            text(
                p,
                tab.left_top(),
                label,
                10.5,
                if active {
                    Weight::SemiBold
                } else {
                    Weight::Medium
                },
                if active { theme.text } else { theme.text_faint },
            );
            if active {
                underline = Some((tab.left(), tab.right()));
            }
            if resp.clicked() {
                self.dock = dock;
            }
            tab_x += w + 24.0;
        }
        if let Some((x0, x1)) = underline {
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x0, rect.top() + 32.0),
                    Pos2::new(x1, rect.top() + 34.0),
                ),
                CornerRadius::same(1),
                theme.accent,
            );
        }
        p.hline(
            (rect.left() + 16.0)..=(rect.right() - 16.0),
            rect.top() + 34.0,
            Stroke::new(1.0, alpha(theme.border_soft, 160)),
        );

        let inner = Rect::from_min_max(
            Pos2::new(rect.left() + 16.0, rect.top() + 46.0),
            Pos2::new(rect.right() - 16.0, rect.bottom() - 12.0),
        );
        let width = inner.width().max(80.0);

        match self.dock {
            Dock::Queue => {
                if self.tracks.is_empty() && self.history_tracks.is_empty() {
                    text(
                        p,
                        inner.left_top(),
                        "A fila está vazia. Abra um álbum ou toque algo.",
                        11.5,
                        Weight::Regular,
                        theme.text_faint,
                    );
                    return;
                }
                // Fila real (reordenável) ou, sem fila, o histórico recente.
                let from_tracks = !self.tracks.is_empty();
                let queue: Vec<Track> = if from_tracks {
                    self.tracks.clone()
                } else {
                    self.history_tracks.iter().take(60).cloned().collect()
                };
                let total = queue.len();
                let mut play: Option<usize> = None;
                let mut remove: Option<usize> = None;
                let mut ctx_req: Option<(usize, Pos2)> = None;
                let mut drag_from = self.queue_drag;
                let mut drag_to = self.queue_drop;
                let mut drop_move: Option<(usize, usize)> = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("dock-queue")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(width);
                            // Pinta com o recorte do scroll: nada vaza para
                            // fora do painel nem por cima do player.
                            let p = ui.painter().clone();
                            let p = &p;
                            ui.spacing_mut().item_spacing.y = 4.0;
                            let (cap, _) =
                                ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
                            text(
                                p,
                                cap.left_top(),
                                if from_tracks {
                                    format!("{total} na fila · arraste para reordenar")
                                } else {
                                    format!("{total} tocadas recentemente")
                                },
                                9.0,
                                Weight::SemiBold,
                                theme.text_faint,
                            );
                            for (i, track) in queue.iter().enumerate() {
                                let (row, resp) = ui.allocate_exact_size(
                                    Vec2::new(width, 44.0),
                                    Sense::click_and_drag(),
                                );
                                if row.intersects(ui.clip_rect()) {
                                    self.ensure_cover(track);
                                }
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                let playing = self
                                    .playback
                                    .track
                                    .as_ref()
                                    .map(|now| now.id == track.id)
                                    .unwrap_or(false);
                                if from_tracks && drag_from.is_some() && drag_from != Some(i) {
                                    if ui.rect_contains_pointer(row) {
                                        drag_to = Some(i);
                                    }
                                }
                                let bg = Rect::from_min_max(
                                    Pos2::new(row.left(), row.top() + 1.0),
                                    Pos2::new(row.right(), row.bottom() - 1.0),
                                );
                                let dragged = from_tracks && drag_from == Some(i);
                                p.rect_filled(
                                    bg,
                                    CornerRadius::same(8),
                                    if dragged {
                                        alpha(theme.accent, 34)
                                    } else if playing {
                                        alpha(theme.accent, 26)
                                    } else if resp.hovered() {
                                        Color32::from_white_alpha(12)
                                    } else {
                                        Color32::from_black_alpha(50)
                                    },
                                );
                                if from_tracks
                                    && drag_from.is_some()
                                    && drag_from != Some(i)
                                    && drag_to == Some(i)
                                {
                                    p.hline(
                                        row.left()..=row.right(),
                                        row.top(),
                                        Stroke::new(2.0, theme.accent),
                                    );
                                }
                                let art = Rect::from_center_size(
                                    Pos2::new(row.left() + 18.0, row.center().y),
                                    Vec2::splat(30.0),
                                );
                                match self.covers.get(&track.id) {
                                    Some(cover) => {
                                        p.image(
                                            cover.texture.id(),
                                            art,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    }
                                    None => {
                                        p.rect_filled(
                                            art,
                                            CornerRadius::same(6),
                                            mix(theme.panel, theme.accent, 0.12),
                                        );
                                        icon(
                                            p,
                                            art.center(),
                                            12.0,
                                            Icon::Music,
                                            alpha(theme.text_dim, 210),
                                            1.2,
                                        );
                                    }
                                }
                                let text_x = row.left() + 40.0;
                                let has_remove = from_tracks && (resp.hovered() || playing);
                                let text_w =
                                    (width - if has_remove { 74.0 } else { 76.0 }).max(60.0);
                                text(
                                    p,
                                    Pos2::new(text_x, row.center().y - 13.0),
                                    fit(p, &track.title, text_w, 11.0, Weight::Medium),
                                    11.0,
                                    Weight::Medium,
                                    if playing { theme.accent } else { theme.text },
                                );
                                text(
                                    p,
                                    Pos2::new(text_x, row.center().y + 2.0),
                                    fit(p, &track.artist, text_w, 9.5, Weight::Regular),
                                    9.5,
                                    Weight::Regular,
                                    theme.text_faint,
                                );
                                let mut time_right = row.right() - 6.0;
                                if has_remove {
                                    let del = Rect::from_center_size(
                                        Pos2::new(row.right() - 14.0, row.center().y),
                                        Vec2::splat(22.0),
                                    );
                                    let del_resp = ui.interact(
                                        del,
                                        ui.scope_id().with(("queue-del", i)),
                                        Sense::click(),
                                    );
                                    if del_resp.hovered() {
                                        p.rect_filled(
                                            del,
                                            CornerRadius::same(6),
                                            Color32::from_white_alpha(18),
                                        );
                                    }
                                    icon(
                                        p,
                                        del.center(),
                                        10.0,
                                        Icon::Close,
                                        theme.text_dim,
                                        1.3,
                                    );
                                    if del_resp.clicked() {
                                        remove = Some(i);
                                    }
                                    time_right = row.right() - 30.0;
                                }
                                text_right(
                                    p,
                                    Pos2::new(time_right, row.center().y - 5.0),
                                    fmt_time(track.duration),
                                    9.0,
                                    Weight::Regular,
                                    theme.text_faint,
                                );
                                if from_tracks && resp.drag_started() {
                                    drag_from = Some(i);
                                    drag_to = Some(i);
                                }
                                if resp.clicked() {
                                    play = Some(i);
                                }
                                if resp.secondary_clicked() {
                                    if let Some(pos) = ui.input(|inp| inp.pointer.interact_pos()) {
                                        ctx_req = Some((i, pos));
                                    }
                                }
                            }
                            if from_tracks && drag_from.is_some() {
                                if ui.input(|inp| inp.pointer.any_released()) {
                                    if let (Some(from), Some(to)) = (drag_from, drag_to) {
                                        if from != to {
                                            drop_move = Some((from, to));
                                        }
                                    }
                                    drag_from = None;
                                    drag_to = None;
                                }
                            }
                        });
                });
                self.queue_drag = drag_from;
                self.queue_drop = drag_to;
                if let Some((from, to)) = drop_move {
                    self.move_queue_item(from, to);
                }
                if let Some(i) = remove {
                    self.remove_from_queue(i);
                }
                if let Some((i, pos)) = ctx_req {
                    if from_tracks {
                        if let Some(track) = self.tracks.get(i).cloned() {
                            self.open_track_menu(track, pos, Some(i));
                        }
                    }
                }
                if let Some(i) = play {
                    if from_tracks {
                        self.select(i);
                    } else if let Some(track) = queue.get(i).cloned() {
                        self.play_track_now(track);
                    }
                }
            }
            Dock::Lyrics => {
                let title = self.current().map(|t| t.title.clone()).unwrap_or_default();
                let mut dock_seek: Option<f64> = None;
                let mut dock_last = self.dock_lyric_last;
                let mut open_full = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("dock-lyrics")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(width);
                            // Pinta com o recorte do scroll: nada vaza para
                            // fora do painel nem por cima do player.
                            let p = ui.painter().clone();
                            let p = &p;
                            match &self.lyrics {
                                LoadState::Idle | LoadState::Loading => {
                                    let (row, _) = ui.allocate_exact_size(
                                        Vec2::new(width, 18.0),
                                        Sense::hover(),
                                    );
                                    text(
                                        p,
                                        row.left_top(),
                                        "Buscando letra…",
                                        11.0,
                                        Weight::Regular,
                                        theme.text_faint,
                                    );
                                }
                                LoadState::Failed(msg) => {
                                    let galley = p.layout(
                                        msg.clone(),
                                        font(11.0, Weight::Regular),
                                        theme.text_faint,
                                        width,
                                    );
                                    let h = galley.size().y.max(16.0);
                                    let (row, _) =
                                        ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                                    p.galley(row.left_top(), galley, theme.text_faint);
                                }
                                LoadState::Ready(body) => {
                                    let (head, _) = ui.allocate_exact_size(
                                        Vec2::new(width, 20.0),
                                        Sense::hover(),
                                    );
                                    text(
                                        p,
                                        head.left_top(),
                                        fit(p, &title, width - 70.0, 12.0, Weight::SemiBold),
                                        12.0,
                                        Weight::SemiBold,
                                        theme.text,
                                    );
                                    let full = Rect::from_min_size(
                                        Pos2::new(head.right() - 62.0, head.top() - 2.0),
                                        Vec2::new(62.0, 18.0),
                                    );
                                    let full_resp = ui
                                        .interact(
                                            full,
                                            ui.scope_id().with("dock-lyrics-full"),
                                            Sense::click(),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    text_right(
                                        p,
                                        Pos2::new(head.right(), head.top() + 1.0),
                                        "Expandir",
                                        10.0,
                                        Weight::Medium,
                                        if full_resp.hovered() { theme.accent } else { theme.text_faint },
                                    );
                                    if full_resp.clicked() {
                                        open_full = true;
                                    }
                                    let parsed = crate::lyrics::ParsedLyrics::parse(body);
                                    if parsed.timed {
                                        let current = parsed.current_index(self.playback.position - self.lyric_offset);
                                        for (i, line) in parsed.lines.iter().enumerate() {
                                            let active = current == Some(i);
                                            let color =
                                                if active { theme.accent } else { theme.text_dim };
                                            let size = if active { 11.5 } else { 11.0 };
                                            let galley = p.layout(
                                                line.text.clone(),
                                                font(size, Weight::Regular),
                                                color,
                                                width,
                                            );
                                            let h = galley.size().y.max(14.0);
                                            let (row, resp) = ui.allocate_exact_size(
                                                Vec2::new(width, h + 6.0),
                                                Sense::click(),
                                            );
                                            let resp = resp
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            p.galley(
                                                row.left_top(),
                                                galley,
                                                if resp.hovered() { theme.text } else { color },
                                            );
                                            if active && dock_last != current {
                                                ui.scroll_to_rect(row, Some(egui::Align::Center));
                                                dock_last = current;
                                            }
                                            if resp.clicked() {
                                                dock_seek = Some(line.time);
                                            }
                                        }
                                    } else {
                                        let galley = p.layout(
                                            parsed.plain.clone(),
                                            font(11.0, Weight::Regular),
                                            theme.text_dim,
                                            width,
                                        );
                                        let h = galley.size().y;
                                        let (row, _) = ui.allocate_exact_size(
                                            Vec2::new(width, h),
                                            Sense::hover(),
                                        );
                                        p.galley(row.left_top(), galley, theme.text_dim);
                                    }
                                }
                            }
                        });
                });
                self.dock_lyric_last = dock_last;
                if let Some(t) = dock_seek {
                    self.seek_to(t);
                }
                if open_full {
                    self.immersive = true;
                    self.imm_lyric_last = None;
                }
            }
            Dock::Comments => {
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("dock-comments")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(width);
                            // Pinta com o recorte do scroll: nada vaza para
                            // fora do painel nem por cima do player.
                            let p = ui.painter().clone();
                            let p = &p;
                            match &self.comments {
                                LoadState::Idle | LoadState::Loading => {
                                    let (row, _) = ui.allocate_exact_size(
                                        Vec2::new(width, 18.0),
                                        Sense::hover(),
                                    );
                                    text(
                                        p,
                                        row.left_top(),
                                        "Carregando comentários…",
                                        11.0,
                                        Weight::Regular,
                                        theme.text_faint,
                                    );
                                }
                                LoadState::Failed(msg) => {
                                    let galley = p.layout(
                                        msg.clone(),
                                        font(11.0, Weight::Regular),
                                        theme.text_faint,
                                        width,
                                    );
                                    let h = galley.size().y.max(16.0);
                                    let (row, _) =
                                        ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                                    p.galley(row.left_top(), galley, theme.text_faint);
                                }
                                LoadState::Ready(list) => {
                                    for comment in list {
                                        let galley = p.layout(
                                            comment.text.clone(),
                                            font(10.5, Weight::Regular),
                                            theme.text_dim,
                                            width,
                                        );
                                        let block_h = 30.0 + galley.size().y;
                                        let (row, _) = ui.allocate_exact_size(
                                            Vec2::new(width, block_h),
                                            Sense::hover(),
                                        );
                                        text(
                                            p,
                                            row.left_top(),
                                            fit(
                                                p,
                                                &comment.author,
                                                width - 80.0,
                                                10.5,
                                                Weight::SemiBold,
                                            ),
                                            10.5,
                                            Weight::SemiBold,
                                            theme.accent,
                                        );
                                        text_right(
                                            p,
                                            Pos2::new(row.right(), row.top()),
                                            &comment.when,
                                            8.5,
                                            Weight::Regular,
                                            theme.text_faint,
                                        );
                                        p.galley(
                                            Pos2::new(row.left(), row.top() + 15.0),
                                            galley,
                                            theme.text_dim,
                                        );
                                        if comment.likes > 0 {
                                            text_right(
                                                p,
                                                Pos2::new(row.right(), row.bottom() - 12.0),
                                                format!("{} curtidas", comment.likes),
                                                8.5,
                                                Weight::Medium,
                                                theme.text_faint,
                                            );
                                        }
                                    }
                                }
                            }
                        });
                });
            }
        }
    }

    fn draw_transport(&mut self, ui: &mut Ui, screen: Rect, rect: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let card = rect;
        let cover = self.current_cover();
        let cover_color = self.shell.cover;
        let colorful = self.shell.colorful;
        let buffering = self.is_buffering();
        self.paint_shell(p, card, CornerRadius::same(18), theme);
        let art = Rect::from_min_size(
            Pos2::new(rect.left() + 16.0, rect.top() + 16.0),
            Vec2::splat(84.0),
        );
        let info_x = art.right() + 14.0;
        // Largura fixa (só depende da janela): antes ela seguia o tamanho do
        // título, então a cada faixa nova o grupo mudava de largura e os
        // botões de controle andavam de lugar.
        let info_w = ((rect.width() * 0.24).clamp(176.0, 300.0))
            .min(((rect.center().x - 150.0) - info_x - 12.0).max(150.0));
        let group = Rect::from_min_max(
            Pos2::new(art.left() - 9.0, art.top() - 8.0),
            Pos2::new(info_x + info_w + 10.0, art.bottom() + 9.0),
        );
        // Audio-reactive bars across the player card (the visualizer).
        let bars = 96usize;
        let slot = card.width() / bars as f32;
        let bar_w = (slot * 0.46).clamp(1.5, 5.0);
        let max_h = (card.height() - 22.0).max(18.0);
        for i in 0..bars {
            let energy = self.spectrum[i % self.spectrum.len()].clamp(0.0, 1.0);
            let h = (2.0 + energy * max_h).min(max_h);
            let x = card.left() + i as f32 * slot + (slot - bar_w) * 0.5;
            // As barras passam por baixo do cartão da música e aparecem
            // atravessando o fundo translúcido dele. Ali ficam mais discretas
            // para não brigar com o texto.
            let behind_group = x + bar_w > group.left() - 4.0 && x < group.right() + 4.0;
            let a = ((46.0 + energy * 110.0) * if behind_group { 0.5 } else { 1.0 }) as u8;
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x, card.bottom() - 6.0 - h),
                    Pos2::new(x + bar_w, card.bottom() - 6.0),
                ),
                CornerRadius::same(2),
                alpha(colorful, a),
            );
        }
        // Capa e texto dividem a mesma superfície: lidos como uma coisa só.
        // Fundo praticamente opaco e uma sombra suave para o cartão ficar na
        // frente do visualizador e não "afundado" atrás dele.
        // Com o vidro ligado o cartão segue a opacidade configurada e a sombra
        // acompanha, para não sobrar uma mancha escura atrás do grupo.
        let group_alpha: u8 = if self.settings.glass {
            (self.settings.glass_opacity.clamp(0.0, 1.0) * 140.0) as u8
        } else {
            // Sem vidro o cartão fica quase sólido, mas ainda deixa o
            // visualizador transparecer atrás dele.
            200
        };
        p.rect_filled(
            group.translate(Vec2::new(0.0, 3.0)).expand(1.0),
            CornerRadius::same(14),
            Color32::from_black_alpha(group_alpha / 5),
        );
        p.rect(
            group,
            CornerRadius::same(13),
            alpha(mix(theme.panel, cover_color, 0.10), group_alpha),
            Stroke::new(1.0, alpha(cover_color, 60)),
            StrokeKind::Inside,
        );
        p.rect_filled(
            art,
            CornerRadius::same(11),
            mix(theme.panel_hi, cover_color, 0.12),
        );
        if let Some((texture, _)) = &cover {
            p.image(
                texture.id(),
                art,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect_stroke(
                art,
                CornerRadius::same(11),
                Stroke::new(1.0, alpha(cover_color, 100)),
                StrokeKind::Inside,
            );
        } else {
            p.circle_filled(art.center(), 30.0, alpha(theme.accent, 10));
            icon(p, art.center(), 26.0, Icon::Music, theme.accent, 1.5);
        }

        let mut say_like = false;
        let mut open_artist_track: Option<Track> = None;
        let mut open_album_track: Option<Track> = None;
        if let Some(t) = self.current() {
            text(
                p,
                Pos2::new(info_x, art.top() + 1.0),
                if buffering { "CARREGANDO…" } else { "TOCANDO AGORA" },
                8.3,
                Weight::SemiBold,
                theme.accent,
            );
            let title_s = fit(p, &t.title, info_w - 30.0, 16.0, Weight::SemiBold);
            let title_w = p
                .layout_no_wrap(title_s.clone(), font(16.0, Weight::SemiBold), theme.text)
                .size()
                .x;
            let liked = self.is_liked(&t.id);
            let heart = Rect::from_center_size(
                Pos2::new(info_x + title_w + 20.0, art.top() + 25.0),
                Vec2::splat(24.0),
            );
            if icon_button(
                ui,
                heart,
                if liked { Icon::HeartFilled } else { Icon::Heart },
                22.0,
                if liked { theme.accent } else { theme.text_dim },
                liked,
                theme,
            )
            .on_hover_text(if liked {
                "Remover das curtidas"
            } else {
                "Curtir"
            })
            .clicked()
            {
                say_like = true;
            }
            let title_hit = ui
                .interact(
                    Rect::from_min_size(
                        Pos2::new(info_x, art.top() + 13.0),
                        Vec2::new(title_w.max(20.0), 22.0),
                    ),
                    ui.scope_id().with("transport-title"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            text(
                p,
                Pos2::new(info_x, art.top() + 15.0),
                title_s,
                16.0,
                Weight::SemiBold,
                if title_hit.hovered() { theme.accent } else { theme.text },
            );
            if title_hit.clicked() {
                open_album_track = Some(t.clone());
            }
            let artist_s = fit(p, &t.artist, info_w, 11.0, Weight::Regular);
            let artist_w = p
                .layout_no_wrap(artist_s.clone(), font(11.0, Weight::Regular), theme.text_dim)
                .size()
                .x;
            let artist_hit = ui
                .interact(
                    Rect::from_min_size(
                        Pos2::new(info_x, art.top() + 38.0),
                        Vec2::new(artist_w.max(20.0), 16.0),
                    ),
                    ui.scope_id().with("transport-artist"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            text(
                p,
                Pos2::new(info_x, art.top() + 40.0),
                artist_s,
                11.0,
                Weight::Regular,
                if artist_hit.hovered() { theme.accent } else { theme.text_dim },
            );
            if artist_hit.clicked() {
                open_artist_track = Some(t.clone());
            }
            let mut detail = String::new();
            if !t.format.is_empty() {
                detail.push_str(&t.format);
            }
            if t.source == TrackSource::YouTube {
                if !detail.is_empty() {
                    detail.push_str(" · ");
                }
                detail.push_str("YouTube Music");
            }
            if !detail.is_empty() {
                text(
                    p,
                    Pos2::new(info_x, art.top() + 58.0),
                    fit(p, &detail, info_w, 9.0, Weight::Regular),
                    9.0,
                    Weight::Regular,
                    theme.text_dim,
                );
            }
        }
        if say_like {
            self.toggle_like();
        }
        if let Some(t) = open_artist_track {
            self.open_artist_of(&t);
        } else if let Some(t) = open_album_track {
            self.open_album_of(&t);
        }

        let vol_w = 124.0;
        let vol = Rect::from_min_size(
            Pos2::new(rect.right() - 22.0 - vol_w, rect.top() + 34.0),
            Vec2::new(vol_w, 20.0),
        );
        let vol_bar = Rect::from_min_size(
            Pos2::new(vol.left() + 24.0, vol.center().y - 1.5),
            Vec2::new(vol_w - 54.0, 3.0),
        );
        icon(
            p,
            Pos2::new(vol.left() + 8.0, vol.center().y),
            15.0,
            Icon::Volume,
            theme.text,
            1.5,
        );
        p.rect_filled(vol_bar, CornerRadius::same(2), alpha(theme.text, 58));
        let vw = vol_bar.width() * self.volume;
        p.rect_filled(
            Rect::from_min_size(vol_bar.min, Vec2::new(vw, 3.0)),
            CornerRadius::same(2),
            theme.accent,
        );
        p.circle_filled(
            Pos2::new(vol_bar.left() + vw, vol_bar.center().y),
            3.6,
            theme.text,
        );
        text_right(
            p,
            Pos2::new(vol.right(), vol.center().y - 6.0),
            format!("{:.0}", self.volume * 100.0),
            9.5,
            Weight::Regular,
            theme.text,
        );
        let vol_hit = ui.interact(
            vol_bar.expand2(Vec2::new(6.0, 10.0)),
            ui.scope_id().with("volume-slider"),
            Sense::click_and_drag(),
        );
        if vol_hit.clicked() || vol_hit.dragged() {
            if let Some(pos) = vol_hit.interact_pointer_pos() {
                let v = ((pos.x - vol_bar.left()) / vol_bar.width()).clamp(0.0, 1.0);
                self.set_volume(v);
            }
        }
        if vol_hit.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                self.set_volume(self.volume + scroll.signum() * 0.03);
                save_settings(&self.settings);
            }
        }
        if vol_hit.drag_stopped() || vol_hit.clicked() {
            save_settings(&self.settings);
        }

        // Abre a tela cheia de letras / karaokê.
        let lyr = Rect::from_min_size(
            Pos2::new(vol.left(), rect.top() + 8.0),
            Vec2::new(vol_w, 22.0),
        );
        let lyr_resp = ui
            .interact(lyr, ui.scope_id().with("immersive-open"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect(
            lyr,
            CornerRadius::same(11),
            alpha(theme.accent, if lyr_resp.hovered() { 56 } else { 26 }),
            Stroke::new(1.0, alpha(theme.accent, 96)),
            StrokeKind::Inside,
        );
        text_center(p, lyr.center(), "Modo letra", 10.0, Weight::SemiBold, theme.accent);
        if lyr_resp.clicked() {
            self.immersive = true;
            self.imm_lyric_last = None;
        }

        let center_from = info_x + info_w + 24.0;
        let center_to = vol.left() - 24.0;
        let cx = (center_from + center_to) * 0.5;
        let cy = rect.top() + 40.0;

        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx - 108.0, cy), Vec2::splat(30.0)),
            Icon::Shuffle,
            16.0,
            theme.text,
            self.shuffle,
            theme,
        )
        .clicked()
        {
            self.shuffle = !self.shuffle;
            self.set_status(if self.shuffle {
                "Modo aleatório ativado"
            } else {
                "Modo aleatório desativado"
            });
        }
        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx - 54.0, cy), Vec2::splat(32.0)),
            Icon::Prev,
            18.0,
            theme.text,
            false,
            theme,
        )
        .clicked()
        {
            self.step_track(-1);
        }

        let play_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(46.0));
        let play_resp = ui
            .interact(play_rect, ui.scope_id().with("play-button"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let play_fill = if play_resp.hovered() {
            lighten(theme.accent, 0.12)
        } else {
            theme.accent
        };
        ui.painter()
            .circle_filled(play_rect.center(), 23.0, play_fill);
        if buffering {
            ui::spinner(
                ui.painter(),
                play_rect.center(),
                11.0,
                theme.on_accent,
                self.spec_time,
                2.4,
            );
        } else {
            icon(
                ui.painter(),
                play_rect.center() + Vec2::new(if self.playback.playing { 0.0 } else { 1.5 }, 0.0),
                19.0,
                if self.playback.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                theme.on_accent,
                2.0,
            );
        }
        if play_resp.clicked() {
            self.toggle_play();
        }

        if icon_button(
            ui,
            Rect::from_center_size(Pos2::new(cx + 54.0, cy), Vec2::splat(32.0)),
            Icon::Next,
            18.0,
            theme.text,
            false,
            theme,
        )
        .clicked()
        {
            self.step_track(1);
        }
        let repeat_selected = self.repeat != Repeat::Off;
        let repeat_rect = Rect::from_center_size(Pos2::new(cx + 108.0, cy), Vec2::splat(30.0));
        if icon_button(
            ui,
            repeat_rect,
            Icon::Repeat,
            16.0,
            theme.text,
            repeat_selected,
            theme,
        )
        .clicked()
        {
            self.repeat = match self.repeat {
                Repeat::Off => Repeat::All,
                Repeat::All => Repeat::One,
                Repeat::One => Repeat::Off,
            };
            self.set_status(match self.repeat {
                Repeat::Off => "Repetição desativada",
                Repeat::All => "Repetir fila",
                Repeat::One => "Repetir faixa",
            });
        }
        if self.repeat == Repeat::One {
            let badge = repeat_rect.center() + Vec2::new(8.0, -7.0);
            p.circle_filled(badge, 5.0, theme.accent);
            text_center(p, badge, "1", 7.0, Weight::Bold, theme.on_accent);
        }

        let bar_w = (center_to - center_from - 20.0).min(420.0).max(140.0);
        let bar = Rect::from_min_size(
            Pos2::new(cx - bar_w * 0.5, rect.top() + 79.0),
            Vec2::new(bar_w, 3.0),
        );
        p.rect_filled(bar, CornerRadius::same(2), alpha(theme.text, 58));
        let progress = (self.playback.position / self.duration()).clamp(0.0, 1.0) as f32;
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, 3.0)),
            CornerRadius::same(2),
            theme.accent,
        );
        p.circle_filled(
            Pos2::new(bar.left() + bar.width() * progress, bar.center().y),
            4.2,
            theme.text,
        );
        text(
            p,
            Pos2::new(bar.left(), bar.bottom() + 6.0),
            if buffering {
                "Carregando…".to_string()
            } else {
                fmt_time(self.playback.position)
            },
            9.5,
            Weight::Regular,
            if buffering { theme.accent } else { theme.text },
        );
        text_right(
            p,
            Pos2::new(bar.right(), bar.bottom() + 6.0),
            format!("-{}", fmt_time((self.duration() - self.playback.position).max(0.0))),
            9.5,
            Weight::Regular,
            theme.text_dim,
        );
        let seek = ui.interact(
            bar.expand2(Vec2::new(8.0, 10.0)),
            ui.scope_id().with("seek-bar"),
            Sense::click_and_drag(),
        );
        let seeking = seek.clicked() || seek.dragged();
        if seeking && !self.scrubbing {
            // Pausa durante o arrasto para o áudio não ficar tocando no ponto
            // antigo enquanto a barra anda; retoma ao soltar.
            self.scrubbing = true;
            self.resume_after_scrub = self.playback.playing;
            self.playback.playing = false;
            if let Some(a) = &self.audio {
                a.pause();
            }
        }
        if self.scrubbing {
            if let Some(pos) = seek.interact_pointer_pos() {
                let frac = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0) as f64;
                self.playback.position = frac * self.duration();
            }
            if !seek.is_pointer_button_down_on() {
                self.scrubbing = false;
                if self.playback.position >= self.duration() - 0.05 {
                    self.on_track_end();
                } else {
                    self.seek_to(self.playback.position);
                    if self.resume_after_scrub {
                        self.playback.playing = true;
                        self.ensure_loaded();
                        if let Some(a) = &self.audio {
                            a.play();
                        }
                    } else {
                        self.set_status("Pausado");
                    }
                }
                self.resume_after_scrub = false;
            }
        }
        let _ = screen;
    }

    fn draw_connect(&mut self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        p.rect_filled(screen, CornerRadius::same(0), theme.overlay);
        let modal = Rect::from_center_size(screen.center(), Vec2::new(590.0, 416.0));
        p.rect(
            modal,
            CornerRadius::same(14),
            theme.panel,
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );
        p.rect_filled(
            Rect::from_min_size(modal.min, Vec2::new(modal.width(), 74.0)),
            CornerRadius {
                nw: 14,
                ne: 14,
                sw: 0,
                se: 0,
            },
            mix(theme.panel, theme.accent, 0.05),
        );
        icon(
            p,
            Pos2::new(modal.left() + 32.0, modal.top() + 34.0),
            22.0,
            Icon::Youtube,
            theme.accent,
            1.6,
        );
        text(
            p,
            Pos2::new(modal.left() + 54.0, modal.top() + 20.0),
            "Conectar YouTube Music",
            18.0,
            Weight::SemiBold,
            theme.text,
        );
        text(
            p,
            Pos2::new(modal.left() + 54.0, modal.top() + 44.0),
            "Login com Google em janela segura; a sessão fica persistente para refresh.",
            10.5,
            Weight::Regular,
            theme.text_faint,
        );
        let close = Rect::from_min_size(
            Pos2::new(modal.right() - 42.0, modal.top() + 16.0),
            Vec2::splat(28.0),
        );
        if icon_button(ui, close, Icon::Close, 13.0, theme.text_dim, false, theme).clicked() {
            self.connect_open = false;
        }

        let body = modal.shrink2(Vec2::new(28.0, 0.0));
        let mut y = modal.top() + 94.0;
        text(
            p,
            Pos2::new(body.left(), y),
            "1. Faça login em music.youtube.com no navegador.",
            11.0,
            Weight::Medium,
            theme.text,
        );
        y += 19.0;
        text(
            p,
            Pos2::new(body.left(), y),
            "2. Importe a sessão ou cole o cabeçalho Cookie / cookies.txt.",
            11.0,
            Weight::Medium,
            theme.text,
        );
        y += 24.0;

        let google_rect = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(190.0, 34.0));
        let google_label = if self.login_pending {
            "Abrindo login…"
        } else {
            "Conectar com Google"
        };
        if button(ui, google_rect, google_label, ButtonKind::Primary, theme).clicked()
            && !self.login_pending
        {
            self.start_google_login();
        }
        text(
            p,
            Pos2::new(google_rect.right() + 12.0, google_rect.center().y - 7.0),
            "Abre uma janela segura de login do Google",
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        y += 44.0;

        let auto_rect = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(190.0, 32.0));
        if button(
            ui,
            auto_rect,
            "Importar do navegador",
            ButtonKind::Outline,
            theme,
        )
        .clicked()
        {
            match ytmusic::import_browser_cookies() {
                Ok(cookies) => {
                    self.cookie_input = cookies;
                    self.cookie_auto_msg = Some("Sessão encontrada. Clique em Conectar.".into());
                    self.yt_error = None;
                }
                Err(err) => {
                    self.cookie_auto_msg = None;
                    self.yt_error = Some(err);
                }
            }
        }
        text(
            p,
            Pos2::new(auto_rect.right() + 12.0, auto_rect.center().y - 7.0),
            "Brave, Chrome, Chromium ou Firefox",
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        y += 44.0;

        let edit_rect =
            Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 116.0));
        p.rect(
            edit_rect,
            CornerRadius::same(8),
            mix(theme.bg, [0, 0, 0], 0.12),
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if self.cookie_input.is_empty() {
            text(
                p,
                Pos2::new(edit_rect.left() + 12.0, edit_rect.top() + 10.0),
                "Cole aqui: SID=...; HSID=...; SSID=...  ou o arquivo cookies.txt",
                10.0,
                Weight::Regular,
                theme.text_faint,
            );
        }
        let edit = egui::TextEdit::multiline(&mut self.cookie_input)
            .font(font(10.5, Weight::Regular))
            .text_color(theme.text)
            .desired_width(edit_rect.width() - 20.0)
            .desired_rows(5)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(10, 8));
        ui.put(edit_rect.shrink(1.0), edit);
        y += 126.0;

        if let Some(message) = &self.cookie_auto_msg {
            text(
                p,
                Pos2::new(body.left(), y),
                fit(p, message, body.width(), 10.0, Weight::Regular),
                10.0,
                Weight::Regular,
                theme.accent,
            );
            y += 18.0;
        }
        if let Some(err) = &self.yt_error {
            text(
                p,
                Pos2::new(body.left(), y),
                fit(p, err, body.width(), 10.0, Weight::Regular),
                10.0,
                Weight::Regular,
                Color32::from_rgb(240, 145, 145),
            );
        }

        let footer_y = modal.bottom() - 54.0;
        let cancel = Rect::from_min_size(Pos2::new(body.left(), footer_y), Vec2::new(92.0, 34.0));
        if button(ui, cancel, "Cancelar", ButtonKind::Outline, theme).clicked() {
            self.connect_open = false;
        }
        let connect = Rect::from_min_size(
            Pos2::new(body.right() - 126.0, footer_y),
            Vec2::new(126.0, 34.0),
        );
        if button(ui, connect, "Conectar", ButtonKind::Primary, theme).clicked() {
            if self.cookie_input.trim().is_empty() {
                self.yt_error = Some("Cole os cookies ou importe do navegador.".into());
            } else {
                self.yt_error = None;
                self.yt_loading = true;
                self.yt.send(YtCommand::Connect(self.cookie_input.clone()));
            }
        }
        if self.yt_connected == Some(true) {
            let disconnect = Rect::from_min_size(
                Pos2::new(cancel.right() + 8.0, footer_y),
                Vec2::new(118.0, 34.0),
            );
            if button(ui, disconnect, "Desconectar", ButtonKind::Outline, theme).clicked() {
                self.yt.send(YtCommand::Disconnect);
                self.yt_connected = Some(false);
                self.tracks.clear();
                self.home_tracks.clear();
                self.liked_tracks.clear();
                self.remote_history.clear();
                self.refresh_history();
                self.search_tracks.clear();
                self.set_status("YouTube Music desconectado");
            }
        }
    }

    fn draw_footer(&self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let y = screen.bottom() - 27.0;
        let hint = "Espaço tocar/pausar  ·  F3 ajustes  ·  Ctrl F buscar";
        let galley = p.layout_no_wrap(hint.to_string(), font(9.5, Weight::Regular), theme.text_dim);
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(screen.left() + 16.0, y - 6.0),
                galley.size() + Vec2::new(12.0, 12.0),
            ),
            CornerRadius::same(7),
            Color32::from_black_alpha(140),
        );
        text(
            p,
            Pos2::new(screen.left() + 22.0, y),
            hint,
            9.5,
            Weight::Regular,
            theme.text_dim,
        );
        text_right(
            p,
            Pos2::new(screen.right() - 22.0, y),
            &self.status,
            9.5,
            Weight::Medium,
            theme.accent,
        );
    }

    // ---------------------------------------------------------------------
    // settings
    // ---------------------------------------------------------------------

    fn draw_settings(&mut self, ui: &mut Ui, theme: &Theme) {
        let frame = egui::Frame::NONE
            .fill(theme.panel)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(14.0)
            .inner_margin(0.0);
        let mut close = false;
        let mut save = false;
        let mut reset = false;
        let mut scan = false;
        let mut add_folder = false;
        let mut remove_dir: Option<usize> = None;
        let shell_theme = *theme;
        let mut new_tab: Option<Tab> = None;

        let modal_id = ui.scope_id().with("settings-modal");
        let response = egui::Modal::new(modal_id)
            .frame(frame)
            .backdrop_color(theme.overlay)
            .show(ui.ctx(), |ui| {
                let width = 788.0;
                let height = 566.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                let p = ui.painter().clone();
                let p = &p;

                let sidebar =
                    Rect::from_min_max(rect.min, Pos2::new(rect.left() + 202.0, rect.bottom()));
                p.rect_filled(sidebar, CornerRadius::same(14), shell_theme.panel);
                p.vline(
                    sidebar.right(),
                    sidebar.y_range(),
                    Stroke::new(1.0, shell_theme.border_soft),
                );

                text(
                    p,
                    Pos2::new(rect.left() + 24.0, rect.top() + 24.0),
                    "Ajustes",
                    17.0,
                    Weight::Bold,
                    shell_theme.text,
                );

                let tabs = [
                    (Tab::Appearance, "Aparência", Icon::Gear),
                    (Tab::Library, "Biblioteca", Icon::Folder),
                    (Tab::Equalizer, "Equalizador", Icon::Equalizer),
                    (Tab::Audio, "Áudio", Icon::Volume),
                    (Tab::Cache, "Cache", Icon::Offline),
                    (Tab::Shortcuts, "Atalhos", Icon::Keyboard),
                ];
                let mut ty = rect.top() + 70.0;
                for (tab, label, ic) in tabs {
                    let tab_rect = Rect::from_min_size(
                        Pos2::new(rect.left() + 14.0, ty),
                        Vec2::new(174.0, 38.0),
                    );
                    let active = self.tab == tab;
                    let id = ui.scope_id().with(("settings-tab", label));
                    let resp = ui
                        .interact(tab_rect, id, Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if active {
                        p.rect_filled(tab_rect, CornerRadius::same(8), shell_theme.accent_soft);
                    } else if resp.hovered() {
                        p.rect_filled(
                            tab_rect,
                            CornerRadius::same(8),
                            Color32::from_white_alpha(6),
                        );
                    }
                    icon(
                        p,
                        Pos2::new(tab_rect.left() + 22.0, tab_rect.center().y),
                        15.0,
                        ic,
                        if active {
                            shell_theme.accent
                        } else {
                            shell_theme.text_dim
                        },
                        1.6,
                    );
                    text(
                        p,
                        Pos2::new(tab_rect.left() + 42.0, tab_rect.center().y - 8.0),
                        label,
                        12.0,
                        if active {
                            Weight::Medium
                        } else {
                            Weight::Regular
                        },
                        if active {
                            shell_theme.accent
                        } else {
                            shell_theme.text_dim
                        },
                    );
                    if resp.clicked() {
                        new_tab = Some(tab);
                    }
                    ty += 44.0;
                }

                let content =
                    Rect::from_min_max(Pos2::new(sidebar.right() + 1.0, rect.top()), rect.max);
                let close_rect = Rect::from_center_size(
                    Pos2::new(content.right() - 30.0, content.top() + 32.0),
                    Vec2::splat(30.0),
                );
                if icon_button(
                    ui,
                    close_rect,
                    Icon::Close,
                    14.0,
                    shell_theme.text_dim,
                    false,
                    &shell_theme,
                )
                .clicked()
                {
                    close = true;
                }

                let cx = content.left() + 28.0;
                let cy = content.top() + 26.0;
                let (title, subtitle) = match self.tab {
                    Tab::Appearance => ("Aparência", "Cores e identidade visual do player"),
                    Tab::Library => ("Biblioteca", "Pastas e fontes da sua música"),
                    Tab::Equalizer => ("Equalizador", "Ajuste fino do som e volume"),
                    Tab::Audio => ("Áudio", "Saída e volume do player"),
                    Tab::Cache => ("Cache", "Músicas guardadas para ouvir offline"),
                    Tab::Shortcuts => ("Atalhos", "Controles rápidos do Velqor"),
                };
                text(
                    p,
                    Pos2::new(cx, cy),
                    title,
                    20.0,
                    Weight::Bold,
                    shell_theme.text,
                );
                text(
                    p,
                    Pos2::new(cx, cy + 28.0),
                    subtitle,
                    10.5,
                    Weight::Regular,
                    shell_theme.text_faint,
                );

                let body = Rect::from_min_max(
                    Pos2::new(cx, cy + 58.0),
                    Pos2::new(content.right() - 28.0, content.bottom() - 76.0),
                );

                match self.tab {
                    Tab::Appearance => {
                        if self.draw_appearance(ui, body, &shell_theme) {
                            reset = true;
                        }
                    }
                    Tab::Library => {
                        let (s, a, r) = self.draw_library_tab(ui, body, &shell_theme);
                        scan |= s;
                        add_folder |= a;
                        if let Some(i) = r {
                            remove_dir = Some(i);
                        }
                    }
                    Tab::Equalizer => {
                        if crate::eq::draw_tab(ui, body, &shell_theme, &mut self.draft) {
                            if let Some(a) = &self.audio {
                                a.set_eq(
                                    self.draft.eq_enabled,
                                    self.draft.eq_gains,
                                    self.draft.normalize,
                                );
                            }
                        }
                    }
                    Tab::Audio => self.draw_audio_tab(ui, body, &shell_theme),
                    Tab::Cache => self.draw_cache_tab(ui, body, &shell_theme),
                    Tab::Shortcuts => settings::draw_shortcuts(ui, body, &shell_theme),
                }

                // footer
                let footer_y = content.bottom() - 58.0;
                p.hline(
                    content.left()..=content.right(),
                    footer_y,
                    Stroke::new(1.0, shell_theme.border_soft),
                );
                let reset_rect =
                    Rect::from_min_size(Pos2::new(cx, footer_y + 12.0), Vec2::new(180.0, 32.0));
                let reset_resp = ui
                    .interact(
                        reset_rect,
                        ui.scope_id().with("reset-theme"),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if reset_resp.hovered() {
                    p.rect_filled(
                        reset_rect,
                        CornerRadius::same(8),
                        Color32::from_white_alpha(6),
                    );
                }
                icon(
                    p,
                    Pos2::new(reset_rect.left() + 12.0, reset_rect.center().y),
                    13.0,
                    Icon::Reset,
                    shell_theme.text_dim,
                    1.4,
                );
                text(
                    p,
                    Pos2::new(reset_rect.left() + 26.0, reset_rect.center().y - 7.5),
                    "Restaurar padrão",
                    10.5,
                    Weight::Regular,
                    shell_theme.text_dim,
                );
                if reset_resp.clicked() {
                    reset = true;
                }

                let save_rect = Rect::from_min_size(
                    Pos2::new(content.right() - 28.0 - 92.0, footer_y + 12.0),
                    Vec2::new(92.0, 32.0),
                );
                if button(ui, save_rect, "Salvar", ButtonKind::Primary, &shell_theme).clicked() {
                    save = true;
                }
                let cancel_rect = Rect::from_min_size(
                    Pos2::new(save_rect.left() - 10.0 - 92.0, footer_y + 12.0),
                    Vec2::new(92.0, 32.0),
                );
                if button(
                    ui,
                    cancel_rect,
                    "Cancelar",
                    ButtonKind::Outline,
                    &shell_theme,
                )
                .clicked()
                {
                    close = true;
                }
            });

        if response.should_close() {
            close = true;
        }
        if let Some(tab) = new_tab {
            self.tab = tab;
        }
        if reset {
            self.draft.accent = DEFAULT_ACCENT;
            self.draft.background = DEFAULT_BACKGROUND;
            self.draft.glass = false;
            self.draft.glass_opacity = DEFAULT_GLASS_OPACITY;
            self.draft.dynamic_colors = true;
            self.accent_hex = hex(DEFAULT_ACCENT);
            self.bg_hex = hex(DEFAULT_BACKGROUND);
            self.set_status("Tema padrão restaurado");
        }
        if scan {
            self.settings.scan_dirs = self.draft.scan_dirs.clone();
            save_settings(&self.settings);
            self.reload_library();
            self.refresh_counts();
            self.set_status("Biblioteca reescaneada");
        }
        if add_folder {
            self.add_folder_focus = true;
        }
        if let Some(i) = remove_dir {
            if i < self.draft.scan_dirs.len() {
                self.draft.scan_dirs.remove(i);
                self.refresh_counts();
                self.set_status("Pasta removida");
            }
        }
        if save {
            self.close_settings(true);
        } else if close {
            self.close_settings(false);
        }
    }

    fn draw_appearance(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) -> bool {
        let reset = false;
        let p = ui.painter().clone();
        let p = &p;
        let x = body.left();
        let w = body.width();

        text(
            p,
            Pos2::new(x, body.top()),
            "Cor de destaque",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );

        // Seletor S/V (o retângulo) + barra de matiz.
        let sv = Rect::from_min_size(Pos2::new(x, body.top() + 22.0), Vec2::new(176.0, 82.0));
        let hue_bar = Rect::from_min_size(Pos2::new(x, sv.bottom() + 7.0), Vec2::new(176.0, 9.0));
        let (mut h, mut s_v, mut v_v) = ui::rgb_to_hsv(ui::rgb(self.draft.accent));
        let pure = ui::rgb(ui::hsv_to_rgb(h, 1.0, 1.0));
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(sv.left_top(), Color32::WHITE);
        mesh.colored_vertex(sv.right_top(), pure);
        mesh.colored_vertex(sv.right_bottom(), Color32::BLACK);
        mesh.colored_vertex(sv.left_bottom(), Color32::BLACK);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        p.rect_stroke(sv, CornerRadius::same(6), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        p.circle_filled(
            Pos2::new(sv.left() + s_v * sv.width(), sv.top() + (1.0 - v_v) * sv.height()),
            7.0,
            ui::rgb(self.draft.accent),
        );
        p.circle_stroke(
            Pos2::new(sv.left() + s_v * sv.width(), sv.top() + (1.0 - v_v) * sv.height()),
            10.0,
            Stroke::new(1.5, Color32::WHITE),
        );
        // barra de matiz
        let stops = 24;
        for i in 0..stops {
            let t0 = i as f32 / stops as f32;
            let t1 = (i + 1) as f32 / stops as f32;
            let c0 = ui::rgb(ui::hsv_to_rgb(t0, 1.0, 1.0));
            let c1 = ui::rgb(ui::hsv_to_rgb(t1, 1.0, 1.0));
            let a = Rect::from_min_max(
                Pos2::new(hue_bar.left() + t0 * hue_bar.width(), hue_bar.top()),
                Pos2::new(hue_bar.left() + t1 * hue_bar.width(), hue_bar.bottom()),
            );
            ui::gradient(p, a, c0, c1);
        }
        p.rect_stroke(hue_bar, CornerRadius::same(4), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        p.circle_filled(
            Pos2::new(hue_bar.left() + h * hue_bar.width(), hue_bar.center().y),
            6.0,
            Color32::WHITE,
        );
        p.circle_stroke(
            Pos2::new(hue_bar.left() + h * hue_bar.width(), hue_bar.center().y),
            6.0,
            Stroke::new(1.0, Color32::BLACK),
        );
        let sv_hit = ui.interact(sv, ui.scope_id().with("sv-picker"), Sense::click_and_drag());
        if sv_hit.clicked() || sv_hit.dragged() {
            if let Some(pos) = sv_hit.interact_pointer_pos() {
                s_v = ((pos.x - sv.left()) / sv.width()).clamp(0.0, 1.0);
                v_v = (1.0 - (pos.y - sv.top()) / sv.height()).clamp(0.0, 1.0);
                self.draft.accent = ui::hsv_to_rgb(h, s_v, v_v);
                self.accent_hex = hex(self.draft.accent);
            }
        }
        let hue_hit = ui.interact(
            hue_bar.expand2(Vec2::new(0.0, 8.0)),
            ui.scope_id().with("hue-picker"),
            Sense::click_and_drag(),
        );
        if hue_hit.clicked() || hue_hit.dragged() {
            if let Some(pos) = hue_hit.interact_pointer_pos() {
                h = ((pos.x - hue_bar.left()) / hue_bar.width()).clamp(0.0, 0.9999);
                self.draft.accent = ui::hsv_to_rgb(h, s_v, v_v);
                self.accent_hex = hex(self.draft.accent);
            }
        }

        let sw_x = x + 214.0;
        let sw_y = body.top() + 30.0;
        for (i, (_, color)) in ACCENT_PRESETS.iter().enumerate() {
            let c = Pos2::new(sw_x + i as f32 * 35.0 + 12.0, sw_y);
            let selected = self.draft.accent == *color;
            if selected {
                p.circle_stroke(c, 14.0, Stroke::new(1.5, theme.text));
            }
            p.circle_filled(c, 11.5, ui::rgb(*color));
            let id = ui.scope_id().with(("accent-swatch", i));
            let resp = ui
                .interact(
                    Rect::from_center_size(c, Vec2::splat(26.0)),
                    id,
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.accent = *color;
                self.accent_hex = hex(*color);
            }
        }

        let hex_rect = Rect::from_min_size(
            Pos2::new(sw_x, sw_y + 28.0),
            Vec2::new(w - (sw_x - x) - 44.0, 30.0),
        );
        p.rect(
            hex_rect,
            CornerRadius::same(7),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let hex_edit = egui::TextEdit::singleline(&mut self.accent_hex)
            .font(font(11.0, Weight::Regular))
            .text_color(theme.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(10, 7))
            // Preenche a caixa para o texto ficar centralizado nela.
            .min_size(Vec2::new(0.0, hex_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(hex_rect.width() - 10.0);
        let hex_resp = ui.put(hex_rect, hex_edit);
        if hex_resp.changed() {
            if let Some(c) = parse_hex(&self.accent_hex) {
                self.draft.accent = c;
            }
        }
        // Modo vidro e opacidade (o mesmo controle usado pelo player).
        let accent = ui::rgb(self.draft.accent);
        let glass_on = self.draft.glass;
        let gy = hex_rect.bottom() + 14.0;
        let switch = Rect::from_min_size(Pos2::new(sw_x, gy + 4.0), Vec2::new(38.0, 20.0));
        p.rect_filled(
            switch,
            CornerRadius::same(10),
            if glass_on { accent } else { theme.panel_hi },
        );
        let knob_x = if glass_on {
            switch.right() - 10.0
        } else {
            switch.left() + 10.0
        };
        p.circle_filled(
            Pos2::new(knob_x, switch.center().y),
            7.0,
            if glass_on {
                Color32::WHITE
            } else {
                theme.text_faint
            },
        );
        text(
            p,
            Pos2::new(switch.right() + 10.0, switch.center().y - 7.5),
            "Modo vidro",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let toggle_hit = ui
            .interact(
                Rect::from_min_size(Pos2::new(sw_x, gy), Vec2::new(160.0, 28.0)),
                ui.scope_id().with("glass-toggle"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if toggle_hit.clicked() {
            self.draft.glass = !glass_on;
        }

        // Cores dinâmicas: painéis, cards e player seguem a capa que toca.
        // Fica na mesma linha do Modo vidro, à direita.
        let dyn_on = self.draft.dynamic_colors;
        let dyn_switch =
            Rect::from_min_size(Pos2::new(sw_x + 178.0, gy + 4.0), Vec2::new(38.0, 20.0));
        p.rect_filled(
            dyn_switch,
            CornerRadius::same(10),
            if dyn_on { accent } else { theme.panel_hi },
        );
        p.circle_filled(
            Pos2::new(
                if dyn_on { dyn_switch.right() - 10.0 } else { dyn_switch.left() + 10.0 },
                dyn_switch.center().y,
            ),
            7.0,
            if dyn_on { Color32::WHITE } else { theme.text_faint },
        );
        text(
            p,
            Pos2::new(dyn_switch.right() + 10.0, dyn_switch.center().y - 7.5),
            "Cores da capa",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let dyn_hit = ui
            .interact(
                Rect::from_min_size(Pos2::new(sw_x + 172.0, gy), Vec2::new(140.0, 28.0)),
                ui.scope_id().with("dynamic-colors-toggle"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(
                "Ligado: painéis, cards e o player mudam de cor conforme a capa da música.\nDesligado: usam só a cor de destaque.",
            );
        if dyn_hit.clicked() {
            self.draft.dynamic_colors = !dyn_on;
        }

        let oy = gy + 38.0;
        let opacity = self.draft.glass_opacity.clamp(0.0, 1.0);
        let track_w = (w - (sw_x - x)).clamp(120.0, 240.0);
        text(
            p,
            Pos2::new(sw_x, oy),
            "Opacidade",
            10.5,
            Weight::Medium,
            if glass_on {
                theme.text_dim
            } else {
                theme.text_faint
            },
        );
        text_right(
            p,
            Pos2::new(sw_x + track_w, oy),
            format!("{:.0}%", opacity * 100.0),
            10.5,
            Weight::Medium,
            if glass_on { accent } else { theme.text_faint },
        );
        let bar = Rect::from_min_size(Pos2::new(sw_x, oy + 22.0), Vec2::new(track_w, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), theme.panel_hi);
        p.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * opacity, 4.0)),
            CornerRadius::same(2),
            if glass_on { accent } else { theme.text_faint },
        );
        p.circle_filled(
            Pos2::new(bar.left() + bar.width() * opacity, bar.center().y),
            6.0,
            theme.text,
        );
        let opacity_hit = ui.interact(
            bar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("glass-opacity"),
            Sense::click_and_drag(),
        );
        if opacity_hit.clicked() || opacity_hit.dragged() {
            if let Some(pos) = opacity_hit.interact_pointer_pos() {
                let v = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                self.draft.glass_opacity = v;
            }
        }

        // background colour
        let by = body.top() + 176.0;
        text(
            p,
            Pos2::new(x, by),
            "Cor de fundo",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        for (i, (_, color)) in BACKGROUND_PRESETS.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(x + i as f32 * 40.0, by + 20.0),
                Vec2::new(32.0, 28.0),
            );
            p.rect(
                rect,
                CornerRadius::same(6),
                ui::rgb(*color),
                Stroke::new(
                    if self.draft.background == *color {
                        1.5
                    } else {
                        1.0
                    },
                    if self.draft.background == *color {
                        accent
                    } else {
                        theme.border
                    },
                ),
                StrokeKind::Inside,
            );
            let id = ui.scope_id().with(("bg-swatch", i));
            let resp = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.draft.background = *color;
                self.bg_hex = hex(*color);
            }
        }
        let bg_hex_rect =
            Rect::from_min_size(Pos2::new(x + w - 142.0, by + 20.0), Vec2::new(142.0, 28.0));
        p.rect(
            bg_hex_rect,
            CornerRadius::same(6),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let bg_edit = egui::TextEdit::singleline(&mut self.bg_hex)
            .font(font(10.5, Weight::Regular))
            .text_color(theme.text_dim)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(9, 6))
            .min_size(Vec2::new(0.0, bg_hex_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(112.0);
        let bg_resp = ui.put(
            Rect::from_min_max(
                bg_hex_rect.min,
                Pos2::new(bg_hex_rect.right() - 8.0, bg_hex_rect.bottom()),
            ),
            bg_edit,
        );
        if bg_resp.changed() {
            if let Some(c) = parse_hex(&self.bg_hex) {
                self.draft.background = c;
            }
        }

        // preview
        let py = by + 68.0;
        text(
            p,
            Pos2::new(x, py),
            "Pré-visualização",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let preview = Rect::from_min_size(Pos2::new(x, py + 20.0), Vec2::new(w, 64.0));
        p.rect(
            preview,
            CornerRadius::same(8),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let accent = ui::rgb(self.draft.accent);
        p.circle_filled(
            Pos2::new(preview.left() + 30.0, preview.center().y),
            15.0,
            alpha(accent, 28),
        );
        icon(
            p,
            Pos2::new(preview.left() + 30.0, preview.center().y),
            17.0,
            Icon::Music,
            accent,
            1.4,
        );
        let (ptitle, partist) = self
            .current()
            .map(|t| (t.title.clone(), t.artist.clone()))
            .unwrap_or_else(|| ("Nada tocando".into(), "Velqor".into()));
        text(
            p,
            Pos2::new(preview.left() + 54.0, preview.top() + 15.0),
            fit(p, &ptitle, preview.width() - 150.0, 11.5, Weight::Medium),
            11.5,
            Weight::Medium,
            theme.text,
        );
        text(
            p,
            Pos2::new(preview.left() + 54.0, preview.top() + 34.0),
            fit(p, &partist, preview.width() - 150.0, 9.5, Weight::Regular),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(preview.left() + 54.0, preview.bottom() - 12.0),
                Vec2::new(preview.width() - 130.0, 3.0),
            ),
            CornerRadius::same(2),
            theme.panel,
        );
        let prog = (self.playback.position / self.duration()) as f32;
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(preview.left() + 54.0, preview.bottom() - 12.0),
                Vec2::new((preview.width() - 130.0) * prog, 3.0),
            ),
            CornerRadius::same(2),
            accent,
        );
        p.circle_filled(
            Pos2::new(preview.right() - 30.0, preview.center().y),
            15.0,
            accent,
        );
        icon(
            p,
            Pos2::new(preview.right() - 30.0, preview.center().y),
            13.0,
            if self.playback.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            theme.on_accent,
            1.8,
        );

        // wallpaper
        let wy = py + 92.0;
        text(
            p,
            Pos2::new(x, wy),
            "Papel de parede",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let input_w = (w - 180.0).max(120.0);
        let input_rect = Rect::from_min_size(Pos2::new(x, wy + 20.0), Vec2::new(input_w, 28.0));
        p.rect(
            input_rect,
            CornerRadius::same(6),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        let wallpaper_edit = egui::TextEdit::singleline(&mut self.wallpaper_input)
            .hint_text("Caminho da imagem ou GIF")
            .font(font(10.0, Weight::Regular))
            .text_color(theme.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(9, 6))
            .min_size(Vec2::new(0.0, input_rect.height()))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(input_w - 16.0);
        let wallpaper_resp = ui.put(
            Rect::from_min_max(
                input_rect.min,
                Pos2::new(input_rect.right() - 6.0, input_rect.bottom()),
            ),
            wallpaper_edit,
        );
        let apply_rect = Rect::from_min_size(
            Pos2::new(input_rect.right() + 6.0, wy + 20.0),
            Vec2::new(78.0, 28.0),
        );
        let mut apply =
            wallpaper_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if button(ui, apply_rect, "Aplicar", ButtonKind::Primary, theme).clicked() {
            apply = true;
        }
        let remove_rect = Rect::from_min_size(
            Pos2::new(apply_rect.right() + 6.0, wy + 20.0),
            Vec2::new(78.0, 28.0),
        );
        if self.wallpaper.is_some()
            && button(ui, remove_rect, "Remover", ButtonKind::Outline, theme).clicked()
        {
            self.clear_wallpaper();
        }
        if apply {
            let raw = self.wallpaper_input.clone();
            self.apply_wallpaper(ui.ctx(), &raw);
        }
        text(
            p,
            Pos2::new(x, wy + 54.0),
            "PNG, JPG, WebP ou GIF. Também dá para arrastar o arquivo para a janela.",
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        reset
    }

    fn draw_library_tab(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        theme: &Theme,
    ) -> (bool, bool, Option<usize>) {
        let mut scan = false;
        let mut add = false;
        let mut remove = None;
        let folder_input_id = ui.scope_id().with("add-folder-input");
        let p = ui.painter().clone();
        let p = &p;
        let w = body.width();

        text(
            p,
            Pos2::new(body.left(), body.top() + 2.0),
            "Pastas de música",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );

        let add_w = 138.0;
        let scan_w = 96.0;
        let add_rect = Rect::from_min_size(
            Pos2::new(body.right() - add_w, body.top() - 4.0),
            Vec2::new(add_w, 30.0),
        );
        if button(
            ui,
            add_rect,
            "+ Adicionar pasta",
            ButtonKind::Primary,
            theme,
        )
        .clicked()
        {
            add = true;
        }
        let scan_rect = Rect::from_min_size(
            Pos2::new(add_rect.left() - 8.0 - scan_w, body.top() - 4.0),
            Vec2::new(scan_w, 30.0),
        );
        let scan_resp = ui
            .interact(
                scan_rect,
                ui.scope_id().with("scan-library"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if scan_resp.hovered() {
            p.rect_filled(scan_rect, CornerRadius::same(8), theme.panel_hi);
        }
        p.rect_stroke(
            scan_rect,
            CornerRadius::same(8),
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );
        icon(
            p,
            Pos2::new(scan_rect.left() + 18.0, scan_rect.center().y),
            12.0,
            Icon::Rescan,
            theme.text_dim,
            1.4,
        );
        text(
            p,
            Pos2::new(scan_rect.left() + 32.0, scan_rect.center().y - 6.5),
            "Escanear",
            10.5,
            Weight::Medium,
            theme.text,
        );
        if scan_resp.clicked() {
            scan = true;
        }

        let start_y = body.top() + 28.0;
        let card_h = 50.0;
        let max_cards = 3;
        for i in 0..self.draft.scan_dirs.len().min(max_cards) {
            let dir = self.draft.scan_dirs[i].clone();
            let card = Rect::from_min_size(
                Pos2::new(body.left(), start_y + i as f32 * (card_h + 8.0)),
                Vec2::new(w, card_h),
            );
            p.rect(
                card,
                CornerRadius::same(8),
                theme.panel_hi,
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            icon(
                p,
                Pos2::new(card.left() + 24.0, card.center().y),
                16.0,
                Icon::Folder,
                theme.accent,
                1.5,
            );
            let name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Pasta")
                .to_string();
            let display_path = dir.to_string_lossy().replace(
                &*dirs::home_dir().unwrap_or_default().to_string_lossy(),
                "~",
            );
            text(
                p,
                Pos2::new(card.left() + 46.0, card.top() + 11.0),
                fit(p, &name, card.width() - 210.0, 11.5, Weight::Medium),
                11.5,
                Weight::Medium,
                theme.text,
            );
            text(
                p,
                Pos2::new(card.left() + 46.0, card.top() + 28.0),
                fit(p, &display_path, card.width() - 210.0, 9.5, Weight::Regular),
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
            let count = self.folder_counts.get(i).copied().unwrap_or(0);
            text_right(
                p,
                Pos2::new(card.right() - 52.0, card.center().y - 6.0),
                format!("{count} faixas"),
                9.5,
                Weight::Regular,
                theme.text_dim,
            );
            let trash = Rect::from_center_size(
                Pos2::new(card.right() - 24.0, card.center().y),
                Vec2::splat(26.0),
            );
            if icon_button(ui, trash, Icon::Trash, 12.0, theme.text_faint, false, theme).clicked() {
                remove = Some(i);
            }
        }

        let drop_y =
            start_y + (self.draft.scan_dirs.len().min(max_cards)) as f32 * (card_h + 8.0) + 8.0;
        let drop_h = (body.bottom() - drop_y).clamp(56.0, 92.0);
        let drop = Rect::from_min_size(Pos2::new(body.left(), drop_y), Vec2::new(w, drop_h));
        p.rect(
            drop,
            CornerRadius::same(8),
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );
        icon(
            p,
            Pos2::new(drop.left() + w * 0.5, drop.top() + 24.0),
            16.0,
            Icon::Folder,
            theme.text_faint,
            1.5,
        );
        text_center(
            p,
            Pos2::new(drop.center().x, drop.top() + 44.0),
            "Arraste uma pasta aqui ou cole o caminho",
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        let input = Rect::from_min_size(
            Pos2::new(drop.left() + 16.0, drop.bottom() - 34.0),
            Vec2::new(drop.width() - 32.0, 24.0),
        );
        if !self.add_folder_focus && self.add_folder.is_empty() {
            p.rect(
                input,
                CornerRadius::same(6),
                theme.panel,
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            let edit = egui::TextEdit::singleline(&mut self.add_folder)
                .id(folder_input_id)
                .hint_text("/caminho/para/sua/musica")
                .font(font(10.0, Weight::Regular))
                .text_color(theme.text)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(8, 4))
                .min_size(Vec2::new(0.0, input.height()))
                .align(egui::Align2::LEFT_CENTER);
            let resp = ui.put(input, edit);
            if resp.clicked() {
                self.add_folder_focus = true;
            }
        } else {
            p.rect(
                input,
                CornerRadius::same(6),
                theme.panel,
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            let edit = egui::TextEdit::singleline(&mut self.add_folder)
                .id(folder_input_id)
                .hint_text("/caminho/para/sua/musica")
                .font(font(10.0, Weight::Regular))
                .text_color(theme.text)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(8, 4))
                .min_size(Vec2::new(0.0, input.height()))
                .align(egui::Align2::LEFT_CENTER);
            let resp = ui.put(input, edit);
            if self.add_folder_focus {
                resp.request_focus();
                self.add_folder_focus = false;
            }
            if resp.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !self.add_folder.trim().is_empty()
            {
                self.add_folder_path(&self.add_folder.clone());
                self.refresh_counts();
            }
        }
        if drop.bottom() + 28.0 < body.bottom() {
            text(
                p,
                Pos2::new(body.left(), drop.bottom() + 16.0),
                "As pastas são aplicadas ao clicar em Salvar. Você também pode arrastar uma pasta para a janela.",
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
            text(
                p,
                Pos2::new(body.left(), drop.bottom() + 36.0),
                "Formatos suportados: MP3, FLAC, WAV, OGG, M4A, AAC e OPUS.",
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
        }
        (scan, add, remove)
    }

    fn draw_audio_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let w = body.width();
        text(
            p,
            Pos2::new(body.left(), body.top()),
            "Saída",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let card = Rect::from_min_size(
            Pos2::new(body.left(), body.top() + 22.0),
            Vec2::new(w, 64.0),
        );
        p.rect(
            card,
            CornerRadius::same(8),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        icon(
            p,
            Pos2::new(card.left() + 28.0, card.center().y),
            18.0,
            Icon::Volume,
            theme.accent,
            1.6,
        );
        text(
            p,
            Pos2::new(card.left() + 54.0, card.top() + 15.0),
            "Saída padrão do sistema",
            11.5,
            Weight::Medium,
            theme.text,
        );
        text(
            p,
            Pos2::new(card.left() + 54.0, card.top() + 36.0),
            "Velqor usa o dispositivo padrão do seu sistema",
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        let vy = body.top() + 116.0;
        text(
            p,
            Pos2::new(body.left(), vy),
            "Volume do player",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        text_right(
            p,
            Pos2::new(body.right(), vy),
            format!("{:.0}%", self.volume * 100.0),
            10.5,
            Weight::Medium,
            theme.accent,
        );
        let bar = Rect::from_min_size(Pos2::new(body.left(), vy + 26.0), Vec2::new(w, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), theme.panel_hi);
        let fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * self.volume, 4.0));
        p.rect_filled(fill, CornerRadius::same(2), theme.accent);
        p.circle_filled(
            Pos2::new(bar.left() + bar.width() * self.volume, bar.center().y),
            6.0,
            theme.text,
        );
        let resp = ui.interact(
            bar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("settings-volume"),
            Sense::click_and_drag(),
        );
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let v = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                self.set_volume(v);
            }
        }

        // Velocidade de reprodução.
        let sy = vy + 62.0;
        text(
            p,
            Pos2::new(body.left(), sy),
            "Velocidade de reprodução",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        text_right(
            p,
            Pos2::new(body.right(), sy),
            format!("{:.2}x", self.settings.playback_speed),
            10.5,
            Weight::Medium,
            theme.accent,
        );
        let sbar = Rect::from_min_size(Pos2::new(body.left(), sy + 26.0), Vec2::new(w, 4.0));
        p.rect_filled(sbar, CornerRadius::same(2), theme.panel_hi);
        let sfill = Rect::from_min_size(
            sbar.min,
            Vec2::new(
                sbar.width() * ((self.settings.playback_speed - 0.5) / 1.5),
                4.0,
            ),
        );
        p.rect_filled(sfill, CornerRadius::same(2), theme.accent);
        p.circle_filled(
            Pos2::new(
                sbar.left() + sbar.width() * ((self.settings.playback_speed - 0.5) / 1.5),
                sbar.center().y,
            ),
            6.0,
            theme.text,
        );
        let sresp = ui.interact(
            sbar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("settings-speed"),
            Sense::click_and_drag(),
        );
        if sresp.clicked() || sresp.dragged() {
            if let Some(pos) = sresp.interact_pointer_pos() {
                let v = 0.5 + ((pos.x - sbar.left()) / sbar.width()).clamp(0.0, 1.0) * 1.5;
                self.set_playback_speed(v);
            }
        }

        // Timer de sono.
        let ty = sy + 62.0;
        text(
            p,
            Pos2::new(body.left(), ty),
            "Timer de sono",
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let status = match self.sleep_deadline {
            Some(d) => {
                let remaining = d.saturating_duration_since(std::time::Instant::now());
                format!("{} min restantes", remaining.as_secs() / 60 + 1)
            }
            None => "Desativado".into(),
        };
        text_right(
            p,
            Pos2::new(body.right(), ty),
            status,
            10.5,
            Weight::Medium,
            if self.sleep_deadline.is_some() {
                theme.accent
            } else {
                theme.text_faint
            },
        );
        let btns = [15u32, 30, 45, 60];
        let mut bx = body.left();
        for mins in btns {
            let r = Rect::from_min_size(Pos2::new(bx, ty + 26.0), Vec2::new(62.0, 26.0));
            let hovered = ui
                .interact(r, ui.scope_id().with(("sleep", mins)), Sense::click())
                .hovered();
            p.rect(
                r,
                CornerRadius::same(6),
                if hovered {
                    Color32::from_white_alpha(8)
                } else {
                    theme.panel_hi
                },
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            text(
                p,
                Pos2::new(r.center().x - 14.0, r.center().y - 7.0),
                format!("{mins} min"),
                9.5,
                Weight::Regular,
                theme.text,
            );
            let resp = ui.interact(r, ui.scope_id().with(("sleepc", mins)), Sense::click());
            if resp.clicked() {
                self.sleep_deadline = Some(
                    std::time::Instant::now() + std::time::Duration::from_secs(mins as u64 * 60),
                );
            }
            bx += 68.0;
        }
        // botão cancelar
        let cancel = Rect::from_min_size(Pos2::new(bx, ty + 26.0), Vec2::new(72.0, 26.0));
        let resp = ui.interact(cancel, ui.scope_id().with("sleep-cancel"), Sense::click());
        p.rect(
            cancel,
            CornerRadius::same(6),
            if resp.hovered() {
                Color32::from_white_alpha(8)
            } else {
                theme.panel_hi
            },
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text(
            p,
            Pos2::new(cancel.center().x - 22.0, cancel.center().y - 7.0),
            "Cancelar",
            9.5,
            Weight::Regular,
            theme.text,
        );
        if resp.clicked() {
            self.sleep_deadline = None;
        }

        let note = Rect::from_min_size(Pos2::new(body.left(), ty + 62.0), Vec2::new(w, 54.0));
        p.rect(
            note,
            CornerRadius::same(8),
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text(
            p,
            Pos2::new(note.left() + 16.0, note.top() + 13.0),
            "Dica",
            9.5,
            Weight::SemiBold,
            theme.accent,
        );
        text(
            p,
            Pos2::new(note.left() + 16.0, note.top() + 30.0),
            "Use a roda do mouse sobre o volume para ajustes rápidos.",
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
    }
}

fn id_for_offset(settings: &AppSettings, id: Option<&str>) -> f64 {
    id.and_then(|id| settings.lyric_offsets.get(id).copied()).unwrap_or(0.0)
}

fn loop_status(repeat: Repeat) -> mpris_server::LoopStatus {
    match repeat {
        Repeat::Off => mpris_server::LoopStatus::None,
        Repeat::All => mpris_server::LoopStatus::Playlist,
        Repeat::One => mpris_server::LoopStatus::Track,
    }
}

impl eframe::App for VelqorApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Chamado antes de cada `ui` e também quando a janela está oculta. Só
        // agimos no caso oculto: com a janela visível, `ui` já chama `tick`.
        // O eframe chama `logic` antes de cada `ui` e também sozinho quando a
        // janela está oculta. Se nenhum `ui` rodou desde a chamada anterior,
        // estamos no caso oculto e precisamos tocar a reprodução aqui.
        let hidden = self.ui_frames == self.logic_saw_ui;
        self.logic_saw_ui = self.ui_frames;
        if hidden {
            self.tick_hidden(ctx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Fechar minimiza: a música continua e a janela volta pela barra.
        if self.settings.minimize_on_close
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        self.ui_frames = self.ui_frames.wrapping_add(1);
        let theme = self.theme();
        ui::scroll_style(&ctx, &theme);
        self.tick(&ctx);
        self.shell = self.build_shell(&theme);

        let splash_alpha = self.step_splash(&ctx);

        let screen = ui.max_rect();
        let p = ui.painter().clone();
        let p = &p;
        if let Some(a) = splash_alpha {
            if a >= 1.0 {
                self.paint_splash(p, screen, &theme, a);
                return;
            }
        }
        let glass_strength = self.settings.glass_opacity.clamp(0.0, 1.0);
        if let Some(wallpaper) = &self.wallpaper {
            let elapsed = (ctx.input(|i| i.time) - self.wallpaper_started) as f32;
            let (index, _) = wallpaper.frame_at(elapsed);
            let texture = &wallpaper.frames[index];
            let screen_aspect = screen.width() / screen.height().max(1.0);
            let uv = if wallpaper.aspect >= screen_aspect {
                let visible = (screen_aspect / wallpaper.aspect).clamp(0.0, 1.0);
                let pad = (1.0 - visible) * 0.5;
                Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
            } else {
                let visible = (wallpaper.aspect / screen_aspect).clamp(0.0, 1.0);
                let pad = (1.0 - visible) * 0.5;
                Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
            };
            p.image(texture.id(), screen, uv, Color32::WHITE);
        }
        let bg_alpha = if self.wallpaper.is_some() {
            if self.settings.glass {
                (150.0 + glass_strength * 55.0) as u8
            } else {
                188
            }
        } else if self.settings.glass {
            (glass_strength * 130.0) as u8
        } else {
            255
        };
        p.rect_filled(screen, CornerRadius::same(0), alpha(theme.bg, bg_alpha));
        p.circle_filled(
            Pos2::new(screen.right() - 100.0, screen.top()),
            380.0,
            alpha(theme.accent, 7),
        );
        if self.settings.glass {
            // Soft scrims keep text readable without blurring the wallpaper.
            let bands = 10;
            for i in 0..bands {
                let t = i as f32 / bands as f32;
                let band = Rect::from_min_max(
                    Pos2::new(screen.left(), screen.top() + t * 66.0),
                    Pos2::new(screen.right(), screen.top() + (i + 1) as f32 * 6.6 + 1.0),
                );
                let a = (45.0 * (1.0 - t) * glass_strength) as u8;
                p.rect_filled(band, CornerRadius::same(0), alpha(theme.bg, a));
            }
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(screen.left(), screen.bottom() - 30.0),
                    screen.right_bottom(),
                ),
                CornerRadius::same(0),
                alpha(theme.bg, (90.0 * glass_strength) as u8),
            );
        }

        self.draw_header(ui, screen, &theme);

        let pad = 20.0;
        let header_bottom = screen.top() + 66.0;
        let footer_h = 26.0;
        let transport_h = 116.0;
        let transport_top = screen.bottom() - footer_h - 10.0 - transport_h;
        let transport = Rect::from_min_size(
            Pos2::new(screen.left() + pad, transport_top),
            Vec2::new(screen.width() - pad * 2.0, transport_h),
        );
        let intro_top = header_bottom + 8.0;
        let intro_h = if screen.width() < 820.0 { 110.0 } else { 76.0 };
        let content_top = intro_top + intro_h + 6.0;
        let main_h = (transport_top - 18.0 - content_top).max(240.0);

        // Cartão de conteúdo: mesma tinta da área geral (sidebar e fila).
        let content_card = Rect::from_min_max(
            Pos2::new(screen.left() + CONTENT_X - 12.0, intro_top - 6.0),
            Pos2::new(screen.right() - RIGHT_PAD + 12.0, transport_top - 15.0),
        );
        self.paint_shell(p, content_card, CornerRadius::same(16), &theme);

        self.draw_sidebar(ui, screen, transport_top - 14.0, &theme);
        self.draw_page_intro(ui, screen, intro_top, intro_h, &theme);
        match self.page {
            Page::Home => {
                self.draw_home(ui, screen, content_top, main_h, &theme, DOCK_W + 14.0);
                let dock = Rect::from_min_max(
                    Pos2::new(screen.right() - RIGHT_PAD - DOCK_W, content_top - 6.0),
                    Pos2::new(screen.right() - RIGHT_PAD, content_top + main_h),
                );
                self.draw_dock(ui, dock, &theme);
            }
            Page::Search => self.draw_search(ui, screen, content_top, main_h, &theme),
            Page::Artist => self.draw_artist(ui, screen, content_top, main_h, &theme),
            Page::Album => self.draw_album(ui, screen, content_top, main_h, &theme),
            Page::Playlist => self.draw_playlist(ui, screen, content_top, main_h, &theme),
            Page::Playlists => self.draw_playlists_page(ui, screen, content_top, main_h, &theme),
            Page::UserPlaylist => {
                self.draw_user_playlist_page(ui, screen, content_top, main_h, &theme)
            }
            Page::Stats => self.draw_stats_page(ui, screen, content_top, main_h, &theme),
            Page::Local | Page::Liked | Page::History | Page::Offline => {
                self.draw_now_playing(ui, screen, content_top, main_h, &theme);
                self.draw_table(ui, screen, content_top, main_h, &theme);
            }
        }
        self.draw_transport(ui, screen, transport, &theme);
        self.draw_footer(ui, screen, &theme);

        if self.settings_open {
            self.draw_settings(ui, &theme);
        }
        if self.connect_open {
            self.draw_connect(ui, screen, &theme);
        }
        if let Some(a) = splash_alpha {
            if a < 1.0 {
                self.paint_splash(p, screen, &theme, a);
            }
        }
        if self.immersive {
            self.draw_immersive(ui, screen, &theme);
        }
        self.draw_context_menu(&ctx, &theme);
        self.draw_playlist_dialog(&ctx, &theme);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_listening();
        save_settings(&self.settings);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = ui::rgb(self.settings.background);
        let [r, g, b, _] = c.to_normalized_gamma_f32();
        if self.settings.glass {
            [r, g, b, 0.0]
        } else {
            [r, g, b, 1.0]
        }
    }
}
