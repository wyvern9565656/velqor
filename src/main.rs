mod app;
mod audio;
mod bench;
mod cache;
mod stats;
mod discord;
mod dsp;
mod eq;
mod i18n;
mod i18n_table;
mod index;
mod library;
mod lyrics;
mod paint;
mod context;
mod cover;
mod model;
mod playback;
mod playlists;
mod mpris;
mod splash;
mod storage;
mod ui;
mod watch;
mod ytmusic;
mod ytwrite;

use app::VelqorApp;
use eframe::egui;
use std::sync::Arc;

fn window_icon() -> Option<Arc<egui::IconData>> {
    let image = image::load_from_memory(include_bytes!("../assets/velqor-256.png"))
        .ok()?
        .to_rgba8();
    Some(Arc::new(egui::IconData {
        rgba: image.as_raw().clone(),
        width: image.width(),
        height: image.height(),
    }))
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--bench") {
        bench::run();
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--bench-spectrum") {
        bench::spectrum();
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([980.0, 640.0])
        .with_transparent(true)
        .with_title("Velqor");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Velqor",
        options,
        Box::new(|cc| Ok(Box::new(VelqorApp::new(cc)))),
    )
}
