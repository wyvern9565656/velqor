use crate::i18n::tr;
use crate::audio::AudioPlayer;
use crate::context::CtxMenu;
use crate::cover;
use crate::paint;
use crate::playback::Playback;
use crate::discord::Discord;
use crate::library;
use crate::model::{
    AlbumView, AppSettings, ArtistCard, ArtistView, CommentView, DisplayMode, PlaylistView,
    SearchResults, Track, TrackSource, UserPlaylist, ACCENT_PRESETS, BACKGROUND_PRESETS,
    DEFAULT_ACCENT, DEFAULT_BACKGROUND, DEFAULT_GLASS_OPACITY, THEME_VERSION,
};
use crate::index::cached_tracks;
use crate::mpris::{self, Mpris, MprisHost, NowPlaying};
use crate::storage::{
    load_history, load_playlists, load_settings, save_history, save_playlists, save_settings,
};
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
mod appearance;
mod browse;
mod connect;
mod covers;
mod dock;
mod header;
mod home;
mod integrations;
mod language_tab;
mod library_ctl;
mod navigation;
mod panels;
mod player;
mod search_page;
mod settings_window;
mod table;
mod tick;
mod transport;
mod visuals;
mod viz;
mod yt_events;
use helpers::{greeting, local_lyrics, newest_tracks};
use wallpaper::{is_wallpaper_file, Wallpaper};
use widgets::{
    album_cards, fmt_duration, fmt_time, fmt_track_time, human_count, rich_suggestion_row, term_row,
};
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
    /// Relógio monotônico da última medição de escuta (não depende de quadros).
    pub(crate) listen_clock: std::time::Instant,
    pub(crate) counts_rx: Option<Receiver<Vec<usize>>>,
    pub(crate) library_rx: Option<Receiver<Vec<Track>>>,
    /// Sincronização de biblioteca em segundo plano (não trava a abertura).
    pub(crate) library_loading: bool,
    pub(crate) add_folder: String,
    pub(crate) add_folder_focus: bool,
    pub(crate) accent_hex: String,
    pub(crate) bg_hex: String,
    pub(crate) search: String,
    pub(crate) search_focus: bool,
    pub(crate) suggest_terms: Vec<String>,
    pub(crate) suggest_artists: Vec<ArtistCard>,
    pub(crate) suggest_tracks: Vec<Track>,
    pub(crate) suggest_albums: Vec<crate::model::AlbumCard>,
    pub(crate) suggest_sent: Option<String>,
    pub(crate) suggest_changed_at: f64,
    pub(crate) suggest_open: bool,
    pub(crate) scrubbing: bool,
    pub(crate) resume_after_scrub: bool,
    pub(crate) spectrum: Vec<f32>,
    /// Forma de onda suavizada (visualizador em modo onda).
    pub(crate) wave: Vec<f32>,
    /// Onda da pré-visualização dos ajustes (segue o rascunho, não o salvo).
    pub(crate) wave_preview: Vec<f32>,
    pub(crate) spec_time: f64,
    /// Faixas cuja duração já foi pedida ao YouTube Music (evita pedir de novo).
    pub(crate) duration_asked: HashSet<String>,
    pub(crate) duration_scan_at: f64,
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
    /// Quando a busca atual começou; `None` depois que ela responde. Controla o
    /// esqueleto animado (um flag próprio: `yt_loading` é compartilhado e outras
    /// respostas o desligavam no meio da busca).
    pub(crate) search_started: Option<std::time::Instant>,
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
    /// A presença publicada no Discord está no estado "pausado".
    pub(crate) discord_paused: bool,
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
        crate::i18n::set_lang(crate::i18n::Lang::from_code(&settings.language));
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
        // Abertura rápida: lê só o índice SQLite (cache). A varredura completa de
        // tags rola em segundo plano para não travar a janela na primeira vez.
        let mut cached = cached_tracks();
        if cached.is_empty() {
            cached = Track::demo();
        }
        let demos = cached
            .first()
            .map(|t| t.id.starts_with("demo"))
            .unwrap_or(false);

        // O dispositivo de áudio só é aberto quando a primeira faixa for
        // carregada: evita travar a inicialização esperando o driver de áudio.
        let spectrum = vec![0.0; 84];
        let library_tracks = cached.clone();
        let recent_added = newest_tracks(&library_tracks, 8);

        // A varredura completa de tags acontece em `reload_library()` abaixo,
        // já em segundo plano, sem trazer a abertura.
        // Reabre na última faixa tocada. Se ela não estiver mais na biblioteca
        // (ou for do YouTube Music), entra na frente da fila em vez de ser
        // perdida.
        let mut selected = if demos && cached.len() > 2 { 2 } else { 0 };
        if let Some(last) = settings.last_track.clone() {
            match cached.iter().position(|t| t.id == last.id) {
                Some(pos) => selected = pos,
                None => {
                    cached.insert(0, last);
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
            let mut image = image::load_from_memory(bytes)
                .expect("ícone embutido inválido")
                .to_rgba8();
            // A marca do cabeçalho vira branca (só o alfa importa) para poder
            // ser tingida com a cor de destaque na hora de desenhar.
            if name == "velqor-mark" {
                for px in image.pixels_mut() {
                    px.0[0] = 255;
                    px.0[1] = 255;
                    px.0[2] = 255;
                }
            }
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
                track: cached.get(selected).cloned(),
                ..Playback::default()
            },
            tracks: cached,
            selected,
            audio: None,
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
            listen_clock: std::time::Instant::now(),
            counts_rx: None,
            library_rx: None,
            library_loading: true,
            add_folder: String::new(),
            add_folder_focus: false,
            accent_hex: hex(settings.accent),
            bg_hex: hex(settings.background),
            search: String::new(),
            search_focus: false,
            suggest_terms: Vec::new(),
            suggest_artists: Vec::new(),
            suggest_tracks: Vec::new(),
            suggest_albums: Vec::new(),
            suggest_sent: None,
            suggest_changed_at: 0.0,
            suggest_open: false,
            scrubbing: false,
            resume_after_scrub: false,
            spectrum,
            wave: vec![0.0; 256],
            wave_preview: vec![0.0; 256],
            spec_time: 0.0,
            duration_asked: HashSet::new(),
            duration_scan_at: 0.0,
            status: tr("Ajustes salvos").into(),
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
            search_started: None,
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
            discord_paused: false,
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
        // As curtidas guardadas da última sincronização já valem na abertura: sem
        // isso o Início mostrava o estado vazio até a página Curtidas ser aberta.
        app.refresh_liked();
        // Confere em segundo plano o que mudou nas pastas com o app fechado.
        app.reload_library();
        app
    }

    fn theme(&self) -> Theme {
        Theme::new(self.settings.accent, self.settings.background)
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
        } else {
            // A detecção acima atrasa uma chamada: a primeira `logic` depois que a
            // janela some ainda parece "visível" e nenhum `ui` segue. Se o último
            // `tick` agendou o repaint com atraso (FPS limitado), ninguém agendaria o
            // próximo e `tick_hidden` nunca rodaria: o fim da faixa passava batido e a
            // música parava até a janela voltar. Este repaint de reserva mantém a
            // corrente; com a janela visível o `tick` agenda um bem menor e vale ele.
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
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
        // A tela inicial só aparece depois que a animação de abertura termina
        // (inclusive o fade final).
        if let Some(a) = splash_alpha {
            self.paint_splash(p, screen, &theme, a);
            return;
        }
        let glass_strength = self.settings.glass_opacity.clamp(0.0, 1.0);
        let glass_on = self.settings.glass;
        let use_glass_color = matches!(
            self.settings.display_mode,
            DisplayMode::Glass | DisplayMode::Translucent
        );
        let glass_tint = if use_glass_color {
            ui::rgb(self.settings.glass_color)
        } else {
            theme.bg
        };
        // Quando o vidro está ativo com cor personalizada, cria um tema onde
        // painéis, cards e bordas usam a cor do vidro como base (não fica só
        // o fundo colorido enquanto o resto continua preto).
        let glass_theme = if glass_on && use_glass_color {
            Theme::new(self.settings.glass_color, self.settings.glass_color)
        } else {
            theme.clone()
        };
        let render_theme: &Theme = if glass_on && use_glass_color {
            &glass_theme
        } else {
            &theme
        };
        // Sombreia `theme` para que todo o restante da UI (painéis, cards,
        // bordas) use o tema de vidro quando ele está ativo com cor própria.
        let theme = *render_theme;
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
        // Cor de fundo conforme o modo de exibição. Nos modos vidro/translúcido
        // usa a cor do vidro selecionada pelo usuário (não fica só preto).
        let (bg_color, bg_alpha) = match self.settings.display_mode {
            DisplayMode::Glass => {
                let a = if self.wallpaper.is_some() {
                    if glass_on { (150.0 + glass_strength * 55.0) as u8 } else { 188 }
                } else if glass_on {
                    (glass_strength * 130.0) as u8
                } else {
                    255
                };
                (if glass_on { glass_tint } else { theme.bg }, a)
            }
            DisplayMode::Solid => (theme.bg, 255),
            DisplayMode::Translucent => {
                let a = if self.wallpaper.is_some() { 170 } else { (glass_strength * 110.0 + 90.0) as u8 };
                (if glass_on { glass_tint } else { theme.bg }, a)
            }
            DisplayMode::Dark => (Color32::from_rgb(6, 6, 10), 255),
        };
        p.rect_filled(screen, CornerRadius::same(0), alpha(bg_color, bg_alpha));
        p.circle_filled(
            Pos2::new(screen.right() - 100.0, screen.top()),
            380.0,
            alpha(theme.accent, 7),
        );
        // Scrims de vidro só nos modos que usam vidro.
        if glass_on && matches!(self.settings.display_mode, DisplayMode::Glass | DisplayMode::Translucent) {
            let bands = 10;
            for i in 0..bands {
                let t = i as f32 / bands as f32;
                let band = Rect::from_min_max(
                    Pos2::new(screen.left(), screen.top() + t * 66.0),
                    Pos2::new(screen.right(), screen.top() + (i + 1) as f32 * 6.6 + 1.0),
                );
                let a = (45.0 * (1.0 - t) * glass_strength) as u8;
                p.rect_filled(band, CornerRadius::same(0), alpha(glass_tint, a));
            }
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(screen.left(), screen.bottom() - 30.0),
                    screen.right_bottom(),
                ),
                CornerRadius::same(0),
                alpha(glass_tint, (90.0 * glass_strength) as u8),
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
