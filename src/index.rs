//! Índice SQLite dos metadados da biblioteca local.
//!
//! Sem ele, cada abertura do app relia as tags de todo arquivo de áudio. Com
//! ele, abrir é uma consulta ao banco e a varredura só lê tags de arquivos
//! novos ou modificados (comparando mtime e tamanho), marcando como removidos
//! os que sumiram sem apagar a linha.

use crate::library;
use crate::model::{Track, TrackSource};
use crate::storage::config_dir;
use rusqlite::{params, Connection, Row};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn db_path() -> PathBuf {
    config_dir().join("library.db")
}

fn open() -> Option<Connection> {
    open_at(&db_path())
}

fn open_at(path: &Path) -> Option<Connection> {
    let conn = Connection::open(path).ok()?;
    // WAL: leitura não espera a escrita e uma queda não corrompe o índice.
    let _ = conn.pragma_update(None, "journal_mode", "WAL");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS tracks (
            path         TEXT PRIMARY KEY,
            id           TEXT NOT NULL,
            title        TEXT NOT NULL,
            artist       TEXT NOT NULL,
            album        TEXT NOT NULL,
            duration     REAL NOT NULL,
            format       TEXT NOT NULL DEFAULT '',
            sample_rate  INTEGER NOT NULL DEFAULT 0,
            bits         INTEGER NOT NULL DEFAULT 0,
            year         INTEGER,
            mtime        INTEGER NOT NULL,
            size         INTEGER NOT NULL,
            deleted      INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS tracks_live ON tracks(deleted);",
    )
    .ok()?;
    Some(conn)
}

fn row_to_track(r: &Row) -> rusqlite::Result<Track> {
    Ok(Track {
        id: r.get(0)?,
        path: PathBuf::from(r.get::<_, String>(1)?),
        title: r.get(2)?,
        artist: r.get(3)?,
        album: r.get(4)?,
        duration: r.get(5)?,
        format: r.get(6)?,
        sample_rate: r.get::<_, i64>(7)? as u32,
        bits: r.get::<_, i64>(8)? as u32,
        year: r.get::<_, Option<i64>>(9)?.map(|y| y as u32),
        source: TrackSource::Local,
        video_id: None,
        cover_url: None,
        artist_id: None,
        album_id: None,
    })
}

fn live_tracks(conn: &Connection) -> Vec<Track> {
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, path, title, artist, album, duration, format, sample_rate,
                bits, year
           FROM tracks
          WHERE deleted = 0
          ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, title COLLATE NOCASE",
    ) else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([], row_to_track) else {
        return Vec::new();
    };
    rows.flatten().collect()
}

/// O que já está no índice, sem tocar no disco.
pub fn cached_tracks() -> Vec<Track> {
    let Some(conn) = open() else {
        return Vec::new();
    };
    live_tracks(&conn)
}

/// Biblioteca para a UI na abertura: vem do índice. Só na primeira execução
/// (índice vazio) faz a varredura completa, uma vez.
pub fn open_library(dirs: &[PathBuf]) -> Vec<Track> {
    let cached = cached_tracks();
    if cached.is_empty() && !dirs.is_empty() {
        return sync(dirs);
    }
    cached
}

/// Atualiza o índice e devolve as faixas válidas. Arquivos com mtime e tamanho
/// iguais aos guardados não têm as tags relidas.
pub fn sync(dirs: &[PathBuf]) -> Vec<Track> {
    sync_at(dirs, &db_path())
}

fn sync_at(dirs: &[PathBuf], db: &Path) -> Vec<Track> {
    let Some(mut conn) = open_at(db) else {
        // Sem banco (disco cheio, permissão): cai na varredura direta.
        return library::scan_dirs(dirs);
    };

    let mut known: HashMap<String, (u64, u64)> = HashMap::new();
    // Linhas guardadas com exatamente 180 s são o palpite antigo de "duração
    // desconhecida": relê o arquivo para pegar o tempo real.
    let mut guessed: HashSet<String> = HashSet::new();
    if let Ok(mut stmt) = conn.prepare("SELECT path, mtime, size, duration FROM tracks") {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? as u64,
                r.get::<_, i64>(2)? as u64,
                r.get::<_, f64>(3)?,
            ))
        }) {
            for row in rows.flatten() {
                if (row.3 - 180.0).abs() < f64::EPSILON {
                    guessed.insert(row.0.clone());
                }
                known.insert(row.0, (row.1, row.2));
            }
        }
    }

    let files = library::audio_files(dirs);
    let found: HashSet<String> = files
        .iter()
        .map(|(p, _, _)| p.to_string_lossy().into_owned())
        .collect();

    if let Ok(tx) = conn.transaction() {
        for (path, mtime, size) in &files {
            let key = path.to_string_lossy().into_owned();
            if known.get(&key) == Some(&(*mtime, *size)) && !guessed.contains(&key) {
                // Já indexado; só volta a valer se havia sido marcado removido.
                let _ = tx.execute(
                    "UPDATE tracks SET deleted = 0 WHERE path = ?1 AND deleted = 1",
                    params![key],
                );
                continue;
            }
            let track = library::read_track(path);
            let _ = tx.execute(
                "INSERT INTO tracks
                    (path, id, title, artist, album, duration, format, sample_rate,
                     bits, year, mtime, size, deleted)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)
                 ON CONFLICT(path) DO UPDATE SET
                    id = excluded.id,
                    title = excluded.title,
                    artist = excluded.artist,
                    album = excluded.album,
                    duration = excluded.duration,
                    format = excluded.format,
                    sample_rate = excluded.sample_rate,
                    bits = excluded.bits,
                    year = excluded.year,
                    mtime = excluded.mtime,
                    size = excluded.size,
                    deleted = 0",
                params![
                    key,
                    track.id,
                    track.title,
                    track.artist,
                    track.album,
                    track.duration,
                    track.format,
                    track.sample_rate as i64,
                    track.bits as i64,
                    track.year.map(|y| y as i64),
                    *mtime as i64,
                    *size as i64
                ],
            );
        }
        // O que estava indexado e não apareceu na varredura saiu das pastas.
        for key in known.keys() {
            if !found.contains(key) {
                let _ = tx.execute(
                    "UPDATE tracks SET deleted = 1 WHERE path = ?1",
                    params![key],
                );
            }
        }
        let _ = tx.commit();
    }

    live_tracks(&conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("velqor-index-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("criar pasta temporária");
        dir
    }

    #[test]
    fn indexa_e_acompanha_arquivos_removidos() {
        let dir = temp_dir("sync");
        let music = dir.join("music");
        fs::create_dir_all(&music).unwrap();
        fs::write(music.join("a.mp3"), b"a").unwrap();
        fs::write(music.join("b.mp3"), b"b").unwrap();
        let db = dir.join("library.db");
        let dirs = vec![music.clone()];

        let tracks = sync_at(&dirs, &db);
        assert_eq!(tracks.len(), 2, "primeira varredura indexa as duas faixas");
        assert!(tracks.iter().all(|t| t.id.starts_with("file-")));

        // Arquivo que sumiu sai da lista sem apagar a linha do índice.
        fs::remove_file(music.join("a.mp3")).unwrap();
        let tracks = sync_at(&dirs, &db);
        assert_eq!(tracks.len(), 1);
        assert!(tracks[0].path.ends_with("b.mp3"));

        // Voltando, reaparece com os metadados guardados.
        fs::write(music.join("a.mp3"), b"a").unwrap();
        let tracks = sync_at(&dirs, &db);
        assert_eq!(tracks.len(), 2);
    }

    #[test]
    fn mudanca_de_tamanho_invalida_o_cache() {
        let dir = temp_dir("tamanho");
        let music = dir.join("music");
        fs::create_dir_all(&music).unwrap();
        let file = music.join("faixa.mp3");
        fs::write(&file, b"x").unwrap();
        let db = dir.join("library.db");
        let dirs = vec![music.clone()];
        assert_eq!(sync_at(&dirs, &db).len(), 1);

        // Mesmo nome e, provavelmente, mesmo segundo de mtime: o tamanho muda.
        fs::write(&file, vec![0u8; 4096]).unwrap();
        let tracks = sync_at(&dirs, &db);
        assert_eq!(tracks.len(), 1);
        assert!(tracks[0].title.contains("faixa"));
    }
}
