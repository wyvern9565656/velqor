use crate::audio::is_audio_file;
use crate::model::{Track, TrackSource};
use lofty::prelude::*;
use lofty::probe::Probe;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub fn scan_dirs(dirs: &[PathBuf]) -> Vec<Track> {
    let mut tracks = Vec::new();
    for dir in dirs {
        scan_recursive(dir, &mut tracks);
    }
    tracks
}

/// Caminho, mtime e tamanho dos arquivos de áudio das pastas, sem ler tags.
/// É o que alimenta a indexação incremental: só quem muda de mtime/tamanho
/// precisa ter os metadados relidos.
pub fn audio_files(dirs: &[PathBuf]) -> Vec<(PathBuf, u64, u64)> {
    let mut files = Vec::new();
    let mut stack: Vec<PathBuf> = dirs.to_vec();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
            } else if is_audio_file(&path) {
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                files.push((path, mtime, meta.len()));
            }
        }
    }
    files
}

/// Conta arquivos de áudio sem ler as tags (rápido: usado nos ajustes, onde
/// ler os metadados de milhares de faixas travava a janela).
pub fn count_audio_files(dir: &Path) -> usize {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(_) if is_audio_file(&path) => total += 1,
                _ => {}
            }
        }
    }
    total
}

fn scan_recursive(dir: &Path, tracks: &mut Vec<Track>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        // Não segue links simbólicos (mesma regra de `count_audio_files`):
        // um link para uma pasta acima na árvore criaria ciclo infinito.
        if kind.is_dir() {
            scan_recursive(&path, tracks);
        } else if is_audio_file(&path) {
            tracks.push(read_track(&path));
        }
    }
}

fn format_name(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_uppercase())
        .unwrap_or_else(|| "AUDIO".into())
}

pub fn embedded_cover(path: &Path) -> Option<Vec<u8>> {
    let probe = Probe::open(path).ok()?.read().ok()?;
    let tag = probe.primary_tag().or_else(|| probe.first_tag())?;
    tag.pictures().first().map(|pic| pic.data().to_vec())
}

/// Duração real de um arquivo de áudio, em segundos. Tenta as propriedades do
/// lofty e, se vierem zeradas (comum em AAC/ADTS e MP3 sem cabeçalho VBR), pergunta
/// ao decoder. `None` quando nenhum dos dois sabe.
pub fn probe_duration(path: &Path) -> Option<f64> {
    if let Ok(probe) = Probe::open(path).and_then(|p| p.read()) {
        let d = probe.properties().duration().as_secs_f64();
        if d > 1.0 {
            return Some(d);
        }
    }
    if let Some(d) = adts_duration(path) {
        if d > 1.0 {
            return Some(d);
        }
    }
    let file = std::fs::File::open(path).ok()?;
    let decoder = rodio::Decoder::new(std::io::BufReader::new(file)).ok()?;
    rodio::Source::total_duration(&decoder)
        .map(|d| d.as_secs_f64())
        .filter(|d| *d > 1.0)
}

/// Duração de AAC/ADTS (o formato do cache do YouTube): soma os quadros pelo
/// cabeçalho ADTS, já que esse contêiner não guarda a duração total.
fn adts_duration(path: &Path) -> Option<f64> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    if !matches!(ext.as_deref(), Some("aac" | "adts")) {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    const RATES: [u32; 13] = [
        96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000,
        7350,
    ];
    let mut pos = 0usize;
    let mut frames = 0u64;
    let mut samples = 0u64;
    let mut rate = 0u32;
    while pos + 7 <= data.len() {
        let b = &data[pos..pos + 7];
        if b[0] != 0xFF || (b[1] & 0xF0) != 0xF0 {
            pos += 1;
            continue;
        }
        let idx = ((b[2] >> 2) & 0x0F) as usize;
        if idx >= RATES.len() {
            pos += 1;
            continue;
        }
        let len = (((b[3] & 0x03) as usize) << 11)
            | ((b[4] as usize) << 3)
            | (((b[5] & 0xE0) as usize) >> 5);
        if len < 7 || pos + len > data.len() {
            pos += 1;
            continue;
        }
        let blocks = (b[6] & 0x03) as u64 + 1;
        samples += 1024 * blocks;
        rate = RATES[idx];
        frames += 1;
        pos += len;
    }
    if frames > 16 && rate > 0 {
        Some(samples as f64 / rate as f64)
    } else {
        None
    }
}

/// Metadados de um arquivo (tags via lofty, com fallback para o nome).
pub fn read_track(path: &Path) -> Track {
    let mut title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let mut artist = "Unknown Artist".to_string();
    let mut album = "Unknown Album".to_string();
    let mut duration = 0.0;
    let mut year = None;
    let mut sample_rate = 0;
    let mut bits = 0;

    if let Ok(tagged) = Probe::open(path) {
        if let Ok(probe) = tagged.read() {
            if let Some(tag) = probe.primary_tag().or_else(|| probe.first_tag()) {
                if let Some(t) = tag.title() {
                    title = t.to_string();
                }
                if let Some(a) = tag.artist() {
                    artist = a.to_string();
                }
                if let Some(al) = tag.album() {
                    album = al.to_string();
                }
                year = tag.year();
            }
            let props = probe.properties();
            duration = props.duration().as_secs_f64();
            sample_rate = props.sample_rate().unwrap_or(0);
            bits = props.bit_depth().map(u32::from).unwrap_or(0);
        }
    }

    Track {
        // O id só depende do caminho: curtidas, playlists e histórico não
        // se perdem quando a biblioteca é relida e a ordem muda.
        id: format!("file-{}", path.display()),
        path: path.to_path_buf(),
        title,
        artist,
        album,
        duration: if duration > 1.0 {
            duration
        } else {
            // Última chance antes do palpite de 3 minutos.
            probe_duration(path).unwrap_or(180.0)
        },
        format: format_name(path),
        sample_rate,
        bits,
        year,
        source: TrackSource::Local,
        video_id: None,
        cover_url: None,
        artist_id: None,
        album_id: None,
    }
}
