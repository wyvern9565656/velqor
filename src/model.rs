use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const THEME_VERSION: u32 = 3;
/// Bright lime green from the reference design.
pub const DEFAULT_ACCENT: [u8; 3] = [133, 255, 133];
pub const DEFAULT_BACKGROUND: [u8; 3] = [11, 11, 20];
pub const DEFAULT_GLASS_OPACITY: f32 = 0.55;

/// Accent presets shown in the appearance panel.
pub const ACCENT_PRESETS: [(&str, [u8; 3]); 6] = [
    ("Verde", [133, 255, 133]),
    ("Menta", [134, 239, 172]),
    ("Sálvia", [139, 232, 200]),
    ("Céu", [124, 200, 248]),
    ("Âmbar", [245, 201, 123]),
    ("Rosa", [240, 166, 200]),
];

pub const BACKGROUND_PRESETS: [(&str, [u8; 3]); 5] = [
    ("Meia-noite", [11, 11, 20]),
    ("Noite", [8, 8, 12]),
    ("Carvão", [14, 14, 18]),
    ("Ardósia", [12, 16, 20]),
    ("Ameixa", [18, 12, 20]),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackSource {
    #[default]
    Local,
    YouTube,
}

/// Comentário exibido no painel da faixa atual.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentView {
    pub author: String,
    pub text: String,
    pub likes: u32,
    pub when: String,
}

/// Playlist criada pelo próprio usuário (local, não depende de login).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserPlaylist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub sample_rate: u32,
    #[serde(default)]
    pub bits: u32,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub source: TrackSource,
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    /// ID do canal do artista no YouTube Music, quando conhecido.
    #[serde(default)]
    pub artist_id: Option<String>,
    /// ID do álbum no YouTube Music, quando conhecido.
    #[serde(default)]
    pub album_id: Option<String>,
}

/// Converte ids antigos de arquivos locais (`file-<caminho>-<n>`, onde `n` era
/// a posição na varredura e mudava a cada releitura) para o id estável
/// `file-<caminho>`.
pub fn canonical_track_id(id: &str) -> String {
    if let Some(rest) = id.strip_prefix("file-") {
        if let Some((head, tail)) = rest.rsplit_once('-') {
            let is_index = !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit());
            let has_ext = head
                .rsplit_once('.')
                .map(|(_, ext)| !ext.is_empty() && ext.len() <= 5 && !ext.contains('/'))
                .unwrap_or(false);
            if is_index && has_ext {
                return format!("file-{head}");
            }
        }
    }
    id.to_string()
}

impl Track {
    pub fn demo() -> Vec<Self> {
        let rows = [
            (
                "Mosaic feat. Reol",
                "Sheeno Mirin, Reol",
                "Mosaic",
                179.0,
                2023,
            ),
            ("Scarlet", "Dazbee", "Scarlet", 212.0, 2021),
            (
                "Everything In Its Right Place",
                "Radiohead",
                "Kid A",
                248.0,
                2000,
            ),
            ("BLOOM", "ZEXSING", "BLOOM", 195.0, 2024),
            ("BALALAIKA", "9Lana", "BALALAIKA", 167.0, 2024),
            ("Aishite Aishite Aishite", "Ado", "Kyōgen", 203.0, 2023),
            ("There and Back", "Protostar", "There and Back", 221.0, 2022),
            (
                "tumult feat. Alle The Shota",
                "Sheeno Mirin, Alle The Shota",
                "tumult",
                188.0,
                2023,
            ),
            (
                "Debriefing feat. Harusaruhi",
                "Sheeno Mirin, Harusaruhi",
                "Debriefing",
                233.0,
                2024,
            ),
        ];
        rows.into_iter()
            .enumerate()
            .map(|(i, (title, artist, album, duration, year))| Track {
                id: format!("demo-{}", i),
                path: PathBuf::from(format!("/demo/{}.flac", i)),
                title: title.to_string(),
                artist: artist.to_string(),
                album: album.to_string(),
                duration,
                format: "FLAC".into(),
                sample_rate: 48_000,
                bits: 24,
                year: Some(year),
                source: TrackSource::Local,
                video_id: None,
                cover_url: None,
                artist_id: None,
                album_id: None,
            })
            .collect()
    }
}

/// Cartão de álbum/EP/single em páginas de artista e resultados de busca.
#[derive(Clone, Debug, Default)]
pub struct AlbumCard {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub year: Option<u32>,
    /// "Álbum", "EP" ou "Single".
    pub kind: String,
    pub cover_url: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ArtistCard {
    pub id: String,
    pub name: String,
    pub image_url: Option<String>,
    pub listeners: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistCard {
    pub id: String,
    pub name: String,
    pub author: String,
    pub cover_url: Option<String>,
    pub track_count: Option<u64>,
}

/// Página completa de um artista do YouTube Music.
#[derive(Clone, Debug, Default)]
pub struct ArtistView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub listeners: Option<u64>,
    pub image_url: Option<String>,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<AlbumCard>,
    pub singles: Vec<AlbumCard>,
    pub related: Vec<ArtistCard>,
    pub playlists: Vec<PlaylistCard>,
    pub radio_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct AlbumView {
    pub id: String,
    /// Playlist de áudio do álbum (`OLAK5uy_…`), usada para salvar na biblioteca.
    pub playlist_id: Option<String>,
    pub name: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub year: Option<u32>,
    pub cover_url: Option<String>,
    pub tracks: Vec<Track>,
}

impl AlbumView {
    pub fn duration(&self) -> f64 {
        self.tracks.iter().map(|t| t.duration).sum()
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistView {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub tracks: Vec<Track>,
}

/// Resultados combinados de uma busca (todos os tipos do YouTube Music).
#[derive(Clone, Debug, Default)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub artists: Vec<ArtistCard>,
    pub albums: Vec<AlbumCard>,
    pub playlists: Vec<PlaylistCard>,
    /// Termo corrigido devolvido pelo YouTube quando a busca tem erro de digitação.
    pub corrected: Option<String>,
}

/// Estilo do visualizador de áudio na barra do player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VisualizerStyle {
    /// Barras de espectro (FFT).
    #[default]
    Bars,
    /// Forma de onda (amostras no tempo).
    Wave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    pub accent: [u8; 3],
    pub background: [u8; 3],
    pub scan_dirs: Vec<PathBuf>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub theme_version: u32,
    #[serde(default)]
    pub glass: bool,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f32,
    #[serde(default)]
    pub wallpaper: Option<PathBuf>,
    #[serde(default)]
    pub recent_searches: Vec<String>,
    /// IDs das faixas curtidas no próprio app (local e YouTube).
    #[serde(default)]
    pub liked: Vec<String>,
    /// Velocidade de reprodução (1.0 = normal).
    #[serde(default = "default_playback_speed")]
    pub playback_speed: f32,
    /// Equalizador ligado.
    #[serde(default)]
    pub eq_enabled: bool,
    /// Ganho por banda (dB) do equalizador de 10 bandas.
    #[serde(default)]
    pub eq_gains: [f32; 10],
    /// Normalização de volume (nivela o pico das faixas).
    #[serde(default)]
    pub normalize: bool,
    /// Fechar a janela minimiza em vez de encerrar, mantendo a música.
    #[serde(default = "default_true")]
    pub minimize_on_close: bool,
    /// Álbuns/playlists salvos na biblioteca do YouTube Music.
    #[serde(default)]
    pub saved_collections: Vec<String>,
    /// Canais de artistas seguidos.
    #[serde(default)]
    pub followed_artists: Vec<String>,
    /// Curtidas locais antigas já enviadas para a conta do YouTube Music.
    #[serde(default)]
    pub liked_migrated: bool,
    /// Cores dinâmicas: painéis, cards e barra do player acompanham as cores da
    /// capa que está tocando. Desligado, usam só a cor de destaque dos Ajustes.
    #[serde(default = "default_true")]
    pub dynamic_colors: bool,
    /// Cor do ícone do Velqor no cabeçalho. `None` segue a cor de destaque.
    #[serde(default)]
    pub logo_color: Option<[u8; 3]>,
    /// Idioma da interface ("pt", "en", "es"). Quem já usava o app antes dos idiomas
    /// continua em português; instalações novas seguem o idioma do sistema.
    #[serde(default = "default_language_pt")]
    pub language: String,
    /// Cache de áudio (desligado por padrão): guarda faixas para ouvir offline.
    #[serde(default)]
    pub cache_enabled: bool,
    /// Limite do cache em MB.
    #[serde(default = "default_cache_limit")]
    pub cache_limit_mb: u64,
    /// Ao atingir o limite, apaga as faixas mais antigas.
    #[serde(default = "default_true")]
    pub cache_evict_old: bool,
    /// Última faixa tocada, guardada inteira para o app reabrir nela mesmo que
    /// ela venha do YouTube Music ou tenha saído da biblioteca.
    #[serde(default)]
    pub last_track: Option<Track>,
    /// Ajuste de sincronia da letra (segundos) por faixa; positivo atrasa a letra.
    #[serde(default)]
    pub lyric_offsets: std::collections::HashMap<String, f64>,
    /// Rich Presence do Discord ligado.
    #[serde(default = "default_true")]
    pub discord_enabled: bool,
    /// Mantém a presença no Discord mesmo com a música pausada (desligado por padrão).
    #[serde(default)]
    pub discord_show_paused: bool,
    /// Mostra o visualizador de áudio na barra do player.
    #[serde(default = "default_true")]
    pub visualizer_enabled: bool,
    /// Limite de quadros por segundo enquanto toca (0 = automático, na taxa do monitor).
    #[serde(default)]
    pub visualizer_fps: u32,
    /// Barras de espectro ou forma de onda.
    #[serde(default)]
    pub visualizer_style: VisualizerStyle,
    /// Suaviza a forma de onda (só no estilo onda). Desligado por padrão: onda "crua".
    #[serde(default)]
    pub visualizer_smooth: bool,

    // ---------------- Personalização extra ----------------

    /// Modo de exibição da interface: vidro, sólido, translúcido ou escuro.
    #[serde(default = "default_display_mode")]
    pub display_mode: DisplayMode,
    /// Cor da tinta do vidro (só usada quando `display_mode` é Vidro).
    #[serde(default = "default_glass_color")]
    pub glass_color: [u8; 3],
    /// Família de fonte da interface.
    #[serde(default = "default_font")]
    pub font: FontFamily,
    /// Qualidade do áudio do YouTube Music (afeta o consumo de banda).
    #[serde(default = "default_audio_quality")]
    pub audio_quality: AudioQuality,
    /// Efeito especial do equalizador/reprodução (nenhum, graves, desacelerado, reverb, ambos).
    #[serde(default)]
    pub audio_effect: AudioEffect,
}

fn default_display_mode() -> DisplayMode {
    DisplayMode::Glass
}

fn default_glass_color() -> [u8; 3] {
    [133, 255, 133]
}

fn default_font() -> FontFamily {
    FontFamily::Outfit
}

fn default_audio_quality() -> AudioQuality {
    AudioQuality::High
}

/// Modo de exibição da janela principal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Painéis com efeito vidro sobre o papel de parede/fundo.
    #[default]
    Glass,
    /// Painéis sólidos, sem vidro.
    Solid,
    /// Vidro mais leve, com cor de vidro visível.
    Translucent,
    /// Tudo escuro, sem efeito de vidro.
    Dark,
}

/// Família de fonte usada na interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontFamily {
    #[default]
    Outfit,
    System,
    Mono,
}

/// Qualidade do áudio streamado do YouTube Music. Afeta o bitrate pedido e,
/// portanto, o consumo de banda.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioQuality {
    Low,
    Medium,
    #[default]
    High,
}

/// Efeito especial aplicado na reprodução (equalizador + velocidade).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioEffect {
    #[default]
    None,
    BassBoost,
    Slowed,
    Reverb,
    SlowedReverb,
}

fn default_cache_limit() -> u64 {
    2048
}

fn default_language_pt() -> String {
    "pt".to_string()
}

fn default_true() -> bool {
    true
}

fn default_playback_speed() -> f32 {
    1.0
}

fn default_volume() -> f32 {
    0.66
}

fn default_glass_opacity() -> f32 {
    DEFAULT_GLASS_OPACITY
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            accent: DEFAULT_ACCENT,
            background: DEFAULT_BACKGROUND,
            scan_dirs: vec![],
            volume: default_volume(),
            theme_version: THEME_VERSION,
            glass: false,
            glass_opacity: DEFAULT_GLASS_OPACITY,
            wallpaper: None,
            recent_searches: Vec::new(),
            liked: Vec::new(),
            playback_speed: default_playback_speed(),
            eq_enabled: false,
            eq_gains: [0.0; 10],
            normalize: false,
            minimize_on_close: true,
            saved_collections: Vec::new(),
            followed_artists: Vec::new(),
            liked_migrated: false,
            dynamic_colors: true,
            logo_color: None,
            language: crate::i18n::Lang::detect().code().to_string(),
            cache_enabled: false,
            cache_limit_mb: default_cache_limit(),
            cache_evict_old: true,
            last_track: None,
            lyric_offsets: std::collections::HashMap::new(),
            discord_enabled: true,
            discord_show_paused: false,
            visualizer_enabled: true,
            visualizer_fps: 0,
            visualizer_style: VisualizerStyle::Bars,
            visualizer_smooth: false,
            display_mode: default_display_mode(),
            glass_color: default_glass_color(),
            font: default_font(),
            audio_quality: default_audio_quality(),
            audio_effect: AudioEffect::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::canonical_track_id;

    #[test]
    fn converts_old_local_ids() {
        assert_eq!(canonical_track_id("file-/m/a.mp3-12"), "file-/m/a.mp3");
        assert_eq!(canonical_track_id("file-/m/a-2.flac-0"), "file-/m/a-2.flac");
    }

    #[test]
    fn keeps_new_and_remote_ids() {
        assert_eq!(canonical_track_id("file-/m/a-2.mp3"), "file-/m/a-2.mp3");
        assert_eq!(canonical_track_id("yt-abc-123"), "yt-abc-123");
        assert_eq!(canonical_track_id("file-/m/track-01"), "file-/m/track-01");
    }
}
