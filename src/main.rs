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
mod tray;
mod ui;
mod watch;
mod ytmusic;
mod ytwrite;

use app::VelqorApp;
use eframe::egui;
use std::cell::RefCell;
use std::rc::Rc;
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
    // Já aberto (talvez na bandeja): só pede para aparecer.
    let Some(tray) = tray::start() else {
        return Ok(());
    };
    let tray = Rc::new(tray);
    // O estado do app (player, fila, conta) sobrevive à janela.
    let slot: Rc<RefCell<Option<VelqorApp>>> = Rc::default();

    loop {
        let creator_slot = slot.clone();
        let creator_tray = tray.clone();
        eframe::run_native(
            "Velqor",
            window_options(),
            Box::new(move |cc| {
                let mut app = creator_slot.borrow_mut().take().unwrap_or_else(|| {
                    VelqorApp::new(&cc.egui_ctx, creator_tray.clone())
                });
                app.attach(&cc.egui_ctx);
                Ok(Box::new(Window {
                    app: Some(app),
                    slot: creator_slot.clone(),
                }))
            }),
        )?;
        let Some(mut app) = slot.borrow_mut().take() else {
            return Ok(());
        };
        // Sem janela: toca, atende MPRIS/bandeja e não desenha nada.
        if !app.detach() || !app.run_in_tray() {
            return Ok(());
        }
        *slot.borrow_mut() = Some(app);
    }
}

fn window_options() -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([980.0, 640.0])
        .with_transparent(true)
        .with_app_id("velqor")
        .with_title("Velqor");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    }
}

/// A janela só empresta o app; ao fechar, devolve para o `main`.
struct Window {
    app: Option<VelqorApp>,
    slot: Rc<RefCell<Option<VelqorApp>>>,
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(app) = &mut self.app {
            app.logic(ctx, frame);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some(app) = &mut self.app {
            app.ui(ui, frame);
        }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let Some(app) = &mut self.app {
            app.on_exit(gl);
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.app
            .as_ref()
            .map_or([0.0; 4], |app| app.clear_color(visuals))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        *self.slot.borrow_mut() = self.app.take();
    }
}
