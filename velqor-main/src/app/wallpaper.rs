use eframe::egui;
use image::AnimationDecoder;
use std::path::Path;

pub(crate) struct Wallpaper {
    pub(crate) frames: Vec<egui::TextureHandle>,
    pub(crate) delays: Vec<f32>,
    pub(crate) total: f32,
    pub(crate) aspect: f32,
}

impl Wallpaper {
    pub(crate) fn load(ctx: &egui::Context, path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let format = image::guess_format(&bytes).ok()?;
        let mut frames = Vec::new();
        let mut delays = Vec::new();
        let mut aspect = 16.0 / 9.0;
        if format == image::ImageFormat::Gif {
            let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes)).ok()?;
            let decoded = decoder.into_frames().collect_frames().ok()?;
            for (i, frame) in decoded.iter().take(240).enumerate() {
                let image = frame.buffer();
                let (w, h) = (image.width(), image.height());
                if w == 0 || h == 0 { continue; }
                if i == 0 { aspect = w as f32 / h as f32; }
                let image = shrink(image.clone(), 1280);
                let texture = texture_from_image(ctx, format!("wallpaper-{i}"), &image);
                frames.push(texture);
                let (num, den) = frame.delay().numer_denom_ms();
                let secs = if den == 0 { 0.1 } else { num as f32 / den as f32 / 1000.0 };
                delays.push(secs.clamp(0.02, 10.0));
            }
        } else {
            let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
            if image.width() == 0 || image.height() == 0 { return None; }
            aspect = image.width() as f32 / image.height() as f32;
            let image = shrink(image, 1920);
            frames.push(texture_from_image(ctx, "wallpaper-0".into(), &image));
            delays.push(0.0);
        }
        if frames.is_empty() { return None; }
        let total = delays.iter().sum::<f32>().max(0.0);
        Some(Self { frames, delays, total, aspect })
    }

    pub(crate) fn frame_at(&self, elapsed: f32) -> (usize, f32) {
        if self.frames.len() <= 1 || self.total <= 0.0 { return (0, 0.0); }
        let mut t = elapsed.rem_euclid(self.total);
        for (i, delay) in self.delays.iter().enumerate() {
            if t < *delay { return (i, *delay - t); }
            t -= *delay;
        }
        (0, self.delays.first().copied().unwrap_or(0.1))
    }
}

fn shrink(image: image::RgbaImage, max_dim: u32) -> image::RgbaImage {
    if image.width() <= max_dim && image.height() <= max_dim { return image; }
    let scale = max_dim as f32 / image.width().max(image.height()) as f32;
    let w = ((image.width() as f32 * scale) as u32).max(1);
    let h = ((image.height() as f32 * scale) as u32).max(1);
    image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle)
}

fn texture_from_image(ctx: &egui::Context, name: String, image: &image::RgbaImage) -> egui::TextureHandle {
    let size = [image.width() as usize, image.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR)
}

pub(crate) fn is_wallpaper_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("png") | Some("jpg") | Some("jpeg") | Some("webp") | Some("gif")
    )
}
