use crate::i18n::tr;
use crate::model::Track;
use std::path::Path;

pub(crate) fn greeting() -> &'static str {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::localtime_r(&secs, &mut tm);
    }
    match tm.tm_hour {
        5..=11 => tr("Bom dia"),
        12..=17 => tr("Boa tarde"),
        _ => tr("Boa noite"),
    }
}

pub(crate) fn newest_tracks(tracks: &[Track], limit: usize) -> Vec<Track> {
    let mut list: Vec<(u64, Track)> = tracks
        .iter()
        .map(|t| {
            let stamp = std::fs::metadata(&t.path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (stamp, t.clone())
        })
        .collect();
    list.sort_by(|a, b| b.0.cmp(&a.0));
    list.into_iter().take(limit).map(|(_, t)| t).collect()
}

pub(crate) fn local_lyrics(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    let dir = path.parent()?;
    for ext in ["lrc", "LRC", "txt"] {
        let candidate = dir.join(format!("{stem}.{ext}"));
        let Ok(raw) = std::fs::read_to_string(&candidate) else {
            continue;
        };
        let out = raw.trim().to_string();
        if !out.is_empty() {
            return Some(out);
        }
    }
    None
}
