use eframe::egui::{Color32, TextureHandle};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Appearance,
    Personalize,
    Library,
    Equalizer,
    Audio,
    Visualizer,
    Discord,
    Cache,
    Shortcuts,
    Language,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repeat {
    Off,
    All,
    One,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Local,
    Home,
    Liked,
    History,
    Search,
    Artist,
    Album,
    Playlist,
    Playlists,
    UserPlaylist,
    Offline,
    Stats,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchTab {
    All,
    Tracks,
    Artists,
    Albums,
    Playlists,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dock {
    Queue,
    Lyrics,
    Comments,
}

#[derive(Clone)]
pub(crate) enum LoadState<T> {
    Idle,
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> LoadState<T> {
    pub(crate) fn ready(&self) -> Option<&T> {
        match self {
            LoadState::Ready(value) => Some(value),
            _ => None,
        }
    }
}

pub(crate) const DOCK_W: f32 = 300.0;

pub(crate) struct CoverArt {
    pub(crate) texture: TextureHandle,
    pub(crate) color: Color32,
}

#[derive(Clone, Copy)]
pub(crate) struct Shell {
    pub(crate) cover: Color32,
    pub(crate) colorful: Color32,
    pub(crate) tint: Color32,
}

impl Default for Shell {
    fn default() -> Self {
        let accent = crate::ui::rgb(crate::model::DEFAULT_ACCENT);
        Self {
            cover: accent,
            colorful: accent,
            tint: accent,
        }
    }
}

pub(crate) struct Splash {
    pub(crate) index: usize,
    pub(crate) texture: Option<TextureHandle>,
    pub(crate) started: Option<f64>,
}

impl Splash {
    pub(crate) fn new() -> Self {
        Self {
            index: 0,
            texture: None,
            started: None,
        }
    }

    pub(crate) fn frame_count(&self) -> usize {
        crate::splash::FRAMES.len()
    }
}

pub(crate) type CoverBitmap = Option<(eframe::egui::ColorImage, Color32, Option<Color32>)>;
