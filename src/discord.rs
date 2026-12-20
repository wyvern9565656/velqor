//! Rich Presence no Discord via IPC local (socket do cliente desktop).
//!
//! A capa vai como URL externa em `large_image` (o Discord baixa e faz proxy),
//! o ícone do Velqor como asset pequeno e o tempo como `timestamps` de início
//! e fim, o que faz o cartão mostrar "há X" e a duração da faixa.
//!
//! Tudo roda numa thread própria: se o Discord não estiver aberto, as
//! tentativas de conexão falham em silêncio e são repetidas a cada poucos
//! segundos, sem travar a UI.

use crate::i18n::tr;
use crate::model::Track;
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CLIENT_ID: &str = "1576290074943823892";
/// Chave do asset "Velqor" cadastrado em Rich Presence > Art Assets.
const APP_ASSET: &str = "velqor";
const RETRY: Duration = Duration::from_secs(4);
/// Reenvio periódico: recupera a presença se o Discord for reiniciado.
const KEEPALIVE: Duration = Duration::from_secs(30);
/// O Discord aceita ~5 SET_ACTIVITY por 20 s e descarta o excedente; um
/// intervalo fixo acima disso evita perder atualizações ao pular faixas.
const SEND_GAP: Duration = Duration::from_millis(4200);
const TICK: Duration = Duration::from_millis(500);

pub struct Discord {
    tx: Sender<Command>,
}

enum Command {
    Set(Now),
    Clear,
}

struct Now {
    title: String,
    artist: String,
    album: String,
    start: i64,
    end: i64,
    cover: Option<String>,
    link: Option<String>,
    /// Música pausada: sem contagem de tempo, só a faixa e o aviso "Pausado".
    paused: bool,
}

impl Discord {
    pub fn start() -> Self {
        let (tx, rx) = channel::<Command>();
        let _ = std::thread::Builder::new()
            .name("velqor-discord".into())
            .spawn(move || run(rx));
        Self { tx }
    }

    /// Publica a faixa atual. Chamadas repetidas são baratas; o app só
    /// reenvia quando a faixa, o estado ou a posição mudam de verdade.
    pub fn set(&self, track: &Track, position: f64) {
        self.publish(track, position, false);
    }

    /// Publica a faixa atual como pausada (sem barra de progresso).
    pub fn set_paused(&self, track: &Track) {
        self.publish(track, 0.0, true);
    }

    fn publish(&self, track: &Track, position: f64, paused: bool) {
        let cover = track
            .cover_url
            .as_deref()
            .map(str::trim)
            .filter(|url| url.starts_with("http") && url.len() <= 300)
            .map(str::to_owned);
        let link = track
            .video_id
            .as_deref()
            .map(|id| format!("https://music.youtube.com/watch?v={id}"));
        let duration = track.duration.max(1.0).round() as i64;
        let position = position.clamp(0.0, duration as f64).round() as i64;
        let start = unix_now() - position;
        let _ = self.tx.send(Command::Set(Now {
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            start,
            end: start + duration,
            cover,
            link,
            paused,
        }));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(Command::Clear);
    }
}

fn run(rx: Receiver<Command>) {
    let mut client = DiscordIpcClient::new(CLIENT_ID);
    let mut connected = false;
    let mut desired: Option<Now> = None;
    let mut dirty = false;
    let mut retry_at = Instant::now();
    let mut send_at = Instant::now();
    let mut sent_at: Option<Instant> = None;

    loop {
        match rx.recv_timeout(TICK) {
            Ok(Command::Set(now)) => {
                desired = Some(now);
                dirty = true;
            }
            Ok(Command::Clear) => {
                desired = None;
                dirty = false;
                if connected {
                    let _ = client.clear_activity();
                }
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        let Some(now) = &desired else {
            continue;
        };
        let now_instant = Instant::now();
        if !connected {
            if now_instant < retry_at {
                continue;
            }
            if client.connect().is_err() {
                let _ = client.close();
                retry_at = now_instant + RETRY;
                continue;
            }
            connected = true;
            dirty = true;
        }
        let stale = sent_at.map_or(true, |at| at.elapsed() >= KEEPALIVE);
        if (!dirty && !stale) || now_instant < send_at {
            continue;
        }
        if client.set_activity(activity(now)).is_err() {
            let _ = client.close();
            connected = false;
            retry_at = now_instant + RETRY;
        } else {
            dirty = false;
            sent_at = Some(now_instant);
            send_at = now_instant + SEND_GAP;
        }
    }
}

fn activity(now: &Now) -> activity::Activity<'_> {
    let mut assets = activity::Assets::new()
        .small_image(APP_ASSET)
        .small_text(if now.paused {
            tr("Velqor · Pausado").to_string()
        } else {
            "Velqor".to_string()
        })
        .large_text(if now.album.trim().is_empty() {
            tr("Ouvindo no Velqor").to_string()
        } else {
            clip(&now.album, 128)
        });
    if let Some(cover) = &now.cover {
        assets = assets.large_image(cover.as_str());
    }
    if let Some(link) = &now.link {
        assets = assets.large_url(link.as_str());
    }

    let mut act = activity::Activity::new()
        .activity_type(activity::ActivityType::Listening)
        .details(clip(&now.title, 128))
        .state(clip(&now.artist, 128))
        .assets(assets);
    if !now.paused {
        act = act.timestamps(activity::Timestamps::new().start(now.start).end(now.end));
    }
    if let Some(link) = &now.link {
        act = act.details_url(link.as_str());
    }
    act
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn clip(value: &str, max: usize) -> String {
    let value = value.trim();
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
