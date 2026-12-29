//! Relatório de inicialização sem abrir a janela: `velqor --bench`.
//!
//! Mede o que roda antes da primeira tela: leitura dos JSON, consulta ao índice,
//! varredura, decodificação dos ícones embutidos, e o RSS do processo. A criação
//! da janela em si depende de display e fica de fora.

use crate::storage::{load_history, load_liked_tracks, load_playlists, load_settings};
use rustfft::num_complex::Complex;
use std::time::{Duration, Instant};

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("VmRSS:"))
                .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .map(|kb| kb as f64 / 1024.0)
        .unwrap_or(0.0)
}

fn timed<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = f();
    println!(
        "{:<30} {:>9.1} ms",
        label,
        start.elapsed().as_secs_f64() * 1000.0
    );
    value
}

fn worst_stamp_cost(tracks: &[crate::model::Track], limit: usize) -> usize {
    let mut newest: Vec<(Duration, &crate::model::Track)> = tracks
        .iter()
        .map(|track| {
            let stamp = std::fs::metadata(&track.path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .unwrap_or_default();
            (stamp, track)
        })
        .collect();
    newest.sort_by(|a, b| b.0.cmp(&a.0));
    newest.len().min(limit)
}

/// Custo por frame do visualizador, sem precisar de dispositivo de áudio.
pub fn spectrum() {
    use std::hint::black_box;

    let mut analyzer = crate::audio::SpectrumAnalyzer::new();
    let samples: Vec<f32> = (0..4096)
        .map(|i| ((i as f32) * 0.013).sin() * 0.4)
        .collect();
    for _ in 0..20 {
        black_box(analyzer.bars(&samples, 44_100, 84));
    }
    let rounds = 2000;
    let start = Instant::now();
    for _ in 0..rounds {
        black_box(analyzer.bars(&samples, 44_100, 84));
    }
    let per_call = start.elapsed().as_secs_f64() * 1e6 / rounds as f64;

    let start = Instant::now();
    for _ in 0..rounds {
        black_box(vec![Complex::new(0.0f32, 0.0); 4096]);
    }
    let per_alloc = start.elapsed().as_secs_f64() * 1e6 / rounds as f64;

    println!("FFT 4096 pts (buffer reaproveitado) ..  {per_call:>7.1} µs/frame");
    println!("alocação+zeragem por frame (removida) {per_alloc:>7.1} µs/frame");
    println!(
        "a 60 fps, alocação antiga ...........  {:.1} MB/s",
        4096.0 * 8.0 * 60.0 / 1e6
    );
}

pub fn run() {
    let total = Instant::now();
    println!("RSS no início ................  {:>8.1} MB", rss_mb());

    let settings = timed("settings.json", load_settings);
    let playlists = timed("playlists.json", load_playlists);
    let history = timed("history.json", load_history);
    let liked = timed("liked.json", load_liked_tracks);
    let index_entries = timed("cache_index.json", crate::cache::load_index);
    let stats = timed("stats.json", crate::stats::StatsStore::load);
    let cached = timed("índice: consulta SQLite", crate::index::cached_tracks);
    let synced = timed("índice: varredura incremental", || {
        crate::index::sync(&settings.scan_dirs)
    });
    let scanned = timed("biblioteca: varredura + tags", || {
        crate::library::scan_dirs(&settings.scan_dirs)
    });
    let _ = timed("início: mtime de cada faixa", || {
        worst_stamp_cost(&scanned, 8)
    });
    timed("ícones embutidos (decode)", || {
        for bytes in [
            include_bytes!("../assets/velqor-mark.png").as_slice(),
            include_bytes!("../assets/velqor-256.png").as_slice(),
        ] {
            let _ = image::load_from_memory(bytes).map(|image| image.to_rgba8());
        }
    });

    println!();
    println!("pastas .......................  {}", settings.scan_dirs.len());
    println!("faixas no índice .............  {}", cached.len());
    println!("faixas na varredura ..........  {}", scanned.len());
    println!("sync devolveu ................  {}", synced.len());
    println!("playlists ....................  {}", playlists.len());
    println!("histórico ....................  {}", history.len());
    println!("curtidas (YT) ................  {}", liked.len());
    println!("entradas no cache ............  {}", index_entries.entries.len());
    println!("eventos nas estatísticas ....  {}", stats.events.len());
    println!("cache de fotos de artista ....  {}", stats.artist_images.len());
    println!();
    println!("RSS final ....................  {:>8.1} MB", rss_mb());
    println!(
        "tempo total ..................  {:>8.1} ms",
        total.elapsed().as_secs_f64() * 1000.0
    );
}
