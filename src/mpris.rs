//! Exposição do Velqor via MPRIS (org.mpris.MediaPlayer2), o protocolo que
//! layers de barra, playerctl e widgets do Hyprland usam para ler a música
//! atual e controlar a reprodução.

use mpris_server::{LoopStatus, Metadata, PlaybackStatus, Player, Time, TrackId};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// Ações pedidas por um cliente MPRIS (playerctl, widget da barra, etc.).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    Seek(i64),
    SetPosition(i64),
    Volume(f64),
    Shuffle(bool),
    Repeat(LoopStatus),
    Quit,
}

pub struct NowPlaying {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub art_url: Option<String>,
}

enum Update {
    Metadata(NowPlaying),
    Status(PlaybackStatus),
    Position(i64),
    Seeked(i64),
    Volume(f64),
    Shuffle(bool),
    Repeat(LoopStatus),
}

pub struct Mpris {
    updates: tokio::sync::mpsc::UnboundedSender<Update>,
    actions: Receiver<Action>,
}

impl Mpris {
    pub fn start() -> Self {
        let (updates, mut update_rx) = tokio::sync::mpsc::unbounded_channel::<Update>();
        let (action_tx, actions) = channel::<Action>();
        let _ = std::thread::Builder::new()
            .name("velqor-mpris".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        crate::log_warn!("MPRIS sem runtime: {err}");
                        return;
                    }
                };
                rt.block_on(async move {
                    let local = tokio::task::LocalSet::new();
                    local
                        .run_until(async move {
                            let player = match Player::builder("velqor")
                                .identity("Velqor")
                                .desktop_entry("velqor")
                                .can_play(true)
                                .can_pause(true)
                                .can_go_next(true)
                                .can_go_previous(true)
                                .can_seek(true)
                                .can_control(true)
                                .build()
                                .await
                            {
                                Ok(player) => player,
                                Err(err) => {
                                    crate::log_warn!("MPRIS indisponível: {err}");
                                    return;
                                }
                            };

                            let tx = action_tx.clone();
                            player.connect_play(move |_| {
                                let _ = tx.send(Action::Play);
                            });
                            let tx = action_tx.clone();
                            player.connect_pause(move |_| {
                                let _ = tx.send(Action::Pause);
                            });
                            let tx = action_tx.clone();
                            player.connect_play_pause(move |_| {
                                let _ = tx.send(Action::Toggle);
                            });
                            let tx = action_tx.clone();
                            player.connect_stop(move |_| {
                                let _ = tx.send(Action::Stop);
                            });
                            let tx = action_tx.clone();
                            player.connect_next(move |_| {
                                let _ = tx.send(Action::Next);
                            });
                            let tx = action_tx.clone();
                            player.connect_previous(move |_| {
                                let _ = tx.send(Action::Previous);
                            });
                            let tx = action_tx.clone();
                            player.connect_seek(move |_, offset| {
                                let _ = tx.send(Action::Seek(offset.as_micros()));
                            });
                            let tx = action_tx.clone();
                            player.connect_set_position(move |_, _track, position| {
                                let _ = tx.send(Action::SetPosition(position.as_micros()));
                            });
                            let tx = action_tx.clone();
                            player.connect_set_volume(move |_, volume| {
                                let _ = tx.send(Action::Volume(volume));
                            });
                            let tx = action_tx.clone();
                            player.connect_set_shuffle(move |_, shuffle| {
                                let _ = tx.send(Action::Shuffle(shuffle));
                            });
                            let tx = action_tx.clone();
                            player.connect_set_loop_status(move |_, status| {
                                let _ = tx.send(Action::Repeat(status));
                            });
                            let tx = action_tx.clone();
                            player.connect_quit(move |_| {
                                let _ = tx.send(Action::Quit);
                            });

                            tokio::task::spawn_local(player.run());

                            while let Some(update) = update_rx.recv().await {
                                match update {
                                    Update::Metadata(now) => {
                                        let Some(track_id) = track_id(&now.id) else {
                                            continue;
                                        };
                                        let mut builder = Metadata::builder()
                                            .trackid(track_id)
                                            .title(now.title)
                                            .album(now.album)
                                            .length(Time::from_micros(
                                                (now.duration.max(0.0) * 1_000_000.0) as i64,
                                            ));
                                        if !now.artist.is_empty() {
                                            builder = builder.artist([now.artist]);
                                        }
                                        if let Some(art) = now.art_url {
                                            builder = builder.art_url(art);
                                        }
                                        let _ = player.set_metadata(builder.build()).await;
                                    }
                                    Update::Status(status) => {
                                        let _ = player.set_playback_status(status).await;
                                    }
                                    Update::Position(micros) => {
                                        player.set_position(Time::from_micros(micros));
                                    }
                                    Update::Seeked(micros) => {
                                        let _ = player.seeked(Time::from_micros(micros)).await;
                                    }
                                    Update::Volume(volume) => {
                                        let _ = player.set_volume(volume).await;
                                    }
                                    Update::Shuffle(shuffle) => {
                                        let _ = player.set_shuffle(shuffle).await;
                                    }
                                    Update::Repeat(status) => {
                                        let _ = player.set_loop_status(status).await;
                                    }
                                }
                            }
                        })
                        .await;
                });
            });
        Self { updates, actions }
    }

    pub fn set_metadata(&self, now: NowPlaying) {
        let _ = self.updates.send(Update::Metadata(now));
    }

    pub fn set_status(&self, playing: bool) {
        let status = if playing {
            PlaybackStatus::Playing
        } else {
            PlaybackStatus::Paused
        };
        let _ = self.updates.send(Update::Status(status));
    }

    pub fn set_stopped(&self) {
        let _ = self.updates.send(Update::Status(PlaybackStatus::Stopped));
    }

    pub fn set_position(&self, secs: f64) {
        let _ = self
            .updates
            .send(Update::Position((secs * 1_000_000.0) as i64));
    }

    pub fn seeked(&self, secs: f64) {
        let _ = self
            .updates
            .send(Update::Seeked((secs * 1_000_000.0) as i64));
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.updates.send(Update::Volume(volume as f64));
    }

    pub fn set_shuffle(&self, shuffle: bool) {
        let _ = self.updates.send(Update::Shuffle(shuffle));
    }

    pub fn set_repeat(&self, status: LoopStatus) {
        let _ = self.updates.send(Update::Repeat(status));
    }

    pub fn poll(&self) -> Option<Action> {
        self.actions.try_recv().ok()
    }
}

fn track_id(id: &str) -> Option<TrackId> {
    // Object paths D-Bus só aceitam [A-Za-z0-9_] em cada elemento.
    let safe: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    TrackId::try_from(format!("/org/velqor/track/t_{safe}")).ok()
}

fn safe_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn art_path(id: &str) -> PathBuf {
    crate::ytmusic::data_dir()
        .join("art")
        .join(format!("{}.img", safe_id(id)))
}

/// Guarda a capa em disco para o MPRIS poder apontar para um arquivo local.
pub fn cache_art(id: &str, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let path = art_path(id);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, bytes);
}

pub fn art_uri(id: &str) -> Option<String> {
    let path = art_path(id);
    if path.exists() {
        Some(file_uri(&path))
    } else {
        None
    }
}

fn file_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Executa uma ação MPRIS no app.
pub trait MprisHost {
    fn mpris_play(&mut self);
    fn mpris_pause(&mut self);
    fn mpris_toggle(&mut self);
    fn mpris_stop(&mut self);
    fn mpris_next(&mut self);
    fn mpris_previous(&mut self);
    fn mpris_seek(&mut self, offset_micros: i64);
    fn mpris_set_position(&mut self, micros: i64);
    fn mpris_set_volume(&mut self, volume: f64);
    fn mpris_set_shuffle(&mut self, shuffle: bool);
    fn mpris_set_repeat(&mut self, status: LoopStatus);
    fn mpris_quit(&mut self);

    fn apply_mpris(&mut self, action: Action) {
        match action {
            Action::Play => self.mpris_play(),
            Action::Pause => self.mpris_pause(),
            Action::Toggle => self.mpris_toggle(),
            Action::Stop => self.mpris_stop(),
            Action::Next => self.mpris_next(),
            Action::Previous => self.mpris_previous(),
            Action::Seek(offset) => self.mpris_seek(offset),
            Action::SetPosition(micros) => self.mpris_set_position(micros),
            Action::Volume(volume) => self.mpris_set_volume(volume),
            Action::Shuffle(shuffle) => self.mpris_set_shuffle(shuffle),
            Action::Repeat(status) => self.mpris_set_repeat(status),
            Action::Quit => self.mpris_quit(),
        }
    }
}
