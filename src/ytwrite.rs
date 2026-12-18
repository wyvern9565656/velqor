//! Escritas na conta do YouTube Music: curtir faixa, salvar álbum/playlist na
//! biblioteca e seguir artista.
//!
//! O `rustypipe` só lê a conta, então as escritas vão direto na API interna do
//! YouTube Music (`/youtubei/v1/...`), autenticadas com o mesmo cookie que ele
//! já guardou em `rustypipe_cache.json`: o `SAPISIDHASH` é montado a partir do
//! `SAPISID` do cofre, exatamente como a própria página do YT Music faz.

use crate::i18n::tr;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

const ORIGIN: &str = "https://music.youtube.com";
const REFERER: &str = "https://music.youtube.com/";
const CLIENT_ID: &str = "67";
const CLIENT_VERSION: &str = "1.20260213.01.00";
/// Seguir artista não é um endpoint do YT Music: é a inscrição no canal, que
/// mora no YouTube comum (identidade WEB).
const WEB_ORIGIN: &str = "https://www.youtube.com";
const WEB_REFERER: &str = "https://www.youtube.com/";
const WEB_CLIENT_ID: &str = "1";
const WEB_CLIENT_VERSION: &str = "2.20260213.01.00";
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";

struct Session {
    cookie: String,
    sapisid: String,
    authuser: String,
}

/// Lê o cofre de cookies que o `rustypipe` mantém. É lido a cada chamada porque
/// o YouTube gira o cookie e o cofre é reescrito junto.
fn session() -> Result<Session, String> {
    let path = crate::ytmusic::data_dir()
        .join("rustypipe")
        .join("rustypipe_cache.json");
    let text = std::fs::read_to_string(&path).map_err(|_| {
        tr("Conecte sua conta do YouTube Music primeiro (Ajustes ▸ Conta).").to_string()
    })?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|_| tr("Não consegui ler a sessão do YouTube Music.").to_string())?;
    let auth = value
        .get("auth_cookie")
        .filter(|v| !v.is_null())
        .ok_or_else(|| tr("Conecte sua conta do YouTube Music primeiro.").to_string())?;
    let cookie = auth
        .get("cookie")
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .ok_or_else(|| tr("Sessão do YouTube Music sem cookie. Reconecte a conta.").to_string())?
        .to_string();
    let sapisid = cookie_value(&cookie, &["SAPISID", "__Secure-3PAPISID"])
        .ok_or_else(|| tr("Cookie do YouTube sem SAPISID. Reconecte a conta.").to_string())?;
    let authuser = auth
        .get("session_index")
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .unwrap_or("0")
        .to_string();
    Ok(Session {
        cookie,
        sapisid,
        authuser,
    })
}

fn cookie_value(cookie: &str, names: &[&str]) -> Option<String> {
    for name in names {
        for pair in cookie.split(';') {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            if key.trim() == *name && !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// `SAPISIDHASH <epoch>_<sha1("<epoch> <SAPISID> <origin>")>`, o que o YouTube
/// exige em toda escrita autenticada.
fn authorization(sapisid: &str, origin: &str) -> String {
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut hasher = Sha1::new();
    hasher.update(format!("{epoch} {sapisid} {origin}").as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(40);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    format!("SAPISIDHASH {epoch}_{hex}")
}

fn context(client_name: &str, client_version: &str) -> Value {
    json!({
        "client": {
            "clientName": client_name,
            "clientVersion": client_version,
            "gl": "BR",
            "hl": "pt-BR",
        },
        "user": { "lockedSafetyMode": false },
        "request": { "useSsl": true },
    })
}

async fn post(path: &str, body: Value) -> Result<Value, String> {
    post_at(ORIGIN, REFERER, CLIENT_ID, CLIENT_VERSION, path, body).await
}

async fn post_at(
    origin: &str,
    referer: &str,
    client_id: &str,
    client_version: &str,
    path: &str,
    body: Value,
) -> Result<Value, String> {
    let session = session()?;
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| crate::tr_fmt!("Falha ao preparar a conexão: {e}", "Failed to prepare the connection: {e}", "Error al preparar la conexión: {e}"))?;
    let url = format!("{origin}/youtubei/v1/{path}?prettyPrint=false");
    let response = client
        .post(url)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .header("x-youtube-client-name", client_id)
        .header("x-youtube-client-version", client_version)
        .header("x-origin", origin)
        .header("referer", referer)
        .header("cookie", &session.cookie)
        .header("authorization", authorization(&session.sapisid, origin))
        .header("x-goog-api-format-version", "1")
        .header("x-goog-authuser", &session.authuser)
        .json(&body)
        .send()
        .await
        .map_err(|e| crate::tr_fmt!("Falha de rede: {e}", "Network error: {e}", "Error de red: {e}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(tr("O YouTube recusou a sessão. Reconecte sua conta nos Ajustes.").into());
    }
    if !status.is_success() {
        return Err(crate::tr_fmt!("O YouTube recusou a ação ({status}).", "YouTube refused the action ({status}).", "YouTube rechazó la acción ({status})."));
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Curte (`liked = true`) ou descurte uma faixa na conta.
pub async fn rate(video_id: &str, liked: bool) -> Result<(), String> {
    let path = if liked { "like/like" } else { "like/removelike" };
    let body = json!({
        "context": context("WEB_REMIX", CLIENT_VERSION),
        "target": { "videoId": video_id },
    });
    post(path, body).await.map(|_| ())
}

/// Salva (`saved = true`) um álbum ou playlist na biblioteca da conta. Para
/// álbum o id tem que ser o da playlist de áudio (`OLAK5uy_…`), não o `MPREb_…`.
pub async fn save_collection(playlist_id: &str, saved: bool) -> Result<(), String> {
    let path = if saved { "like/like" } else { "like/removelike" };
    let id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    let body = json!({
        "context": context("WEB_REMIX", CLIENT_VERSION),
        "target": { "playlistId": id },
    });
    post(path, body).await.map(|_| ())
}

/// Segue (`follow = true`) ou deixa de seguir um artista.
pub async fn follow_artist(channel_id: &str, follow: bool) -> Result<(), String> {
    let path = if follow {
        "subscription/subscribe"
    } else {
        "subscription/unsubscribe"
    };
    let body = json!({
        "context": context("WEB", WEB_CLIENT_VERSION),
        "channelIds": [channel_id],
    });
    post_at(
        WEB_ORIGIN,
        WEB_REFERER,
        WEB_CLIENT_ID,
        WEB_CLIENT_VERSION,
        path,
        body,
    )
    .await
    .map(|_| ())
}
