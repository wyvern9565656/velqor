use eframe::egui;
use image::{AnimationDecoder, ImageDecoder};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Orçamento de memória para quadros de GIF na VRAM (~180 MB).
const GIF_BUDGET: usize = 180 * 1024 * 1024;
/// Dimensão máxima (largura ou altura) para quadros de GIF.
const GIF_MAX_DIM: u32 = 960;

pub(crate) struct Wallpaper {
    pub(crate) frames: Vec<egui::TextureHandle>,
    pub(crate) delays: Vec<f32>,
    pub(crate) total: f32,
    pub(crate) aspect: f32,
}

impl Wallpaper {
    pub(crate) fn load(ctx: &egui::Context, path: &Path) -> Option<Self> {
        Self::load_with(ctx, path, 1920, GIF_BUDGET)
    }

    /// Como `load`, com limites próprios (os widgets usam menos memória).
    pub(crate) fn load_with(
        ctx: &egui::Context,
        path: &Path,
        max_dim: u32,
        budget: usize,
    ) -> Option<Self> {
        let mut head = [0u8; 16];
        let read = File::open(path).ok()?.read(&mut head).ok()?;
        let format = image::guess_format(&head[..read]).ok()?;
        if format == image::ImageFormat::Gif {
            return Self::load_gif(ctx, path, max_dim.min(GIF_MAX_DIM), budget);
        }
        let bytes = std::fs::read(path).ok()?;
        let mut frames = Vec::new();
        let mut delays = Vec::new();
        let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
        if image.width() == 0 || image.height() == 0 { return None; }
        let aspect = image.width() as f32 / image.height() as f32;
        let image = shrink(image, max_dim);
        frames.push(texture_from_image(ctx, "wallpaper-0".into(), &image));
        delays.push(0.0);
        let total = delays.iter().sum::<f32>().max(0.0);
        Some(Self { frames, delays, total, aspect })
    }

    /// Decodifica o GIF quadro a quadro (sem `collect_frames`, que segurava todos
    /// os quadros crus de uma vez) e limita os quadros por orçamento de memória
    /// em vez de quantidade fixa, preservando a fluência da animação.
    fn load_gif(
        ctx: &egui::Context,
        path: &Path,
        max_dim: u32,
        budget: usize,
    ) -> Option<Self> {
        let total_frames = count_gif_frames(path)?;
        if total_frames == 0 {
            return None;
        }
        let file = File::open(path).ok()?;
        let decoder = image::codecs::gif::GifDecoder::new(BufReader::new(file)).ok()?;
        let (w, h) = decoder.dimensions();
        let scale = (max_dim as f32 / w.max(h).max(1) as f32).min(1.0);
        let frame_bytes = ((w as f32 * scale) as usize).max(1)
            * ((h as f32 * scale) as usize).max(1) * 4;
        let max_frames = (budget / frame_bytes).clamp(1, 600);
        let stride = total_frames.div_ceil(max_frames).max(1);
        let mut frames = Vec::new();
        let mut delays: Vec<f32> = Vec::new();
        let mut aspect = 16.0 / 9.0;
        let mut pending = 0.0f32;
        let mut index = 0usize;
        for frame in decoder.into_frames() {
            let Ok(frame) = frame else { break; };
            let (num, den) = frame.delay().numer_denom_ms();
            let secs = if den == 0 { 0.1 } else { num as f32 / den as f32 / 1000.0 };
            pending += secs.clamp(0.02, 10.0);
            let (w, h) = (frame.buffer().width(), frame.buffer().height());
            if w == 0 || h == 0 {
                index += 1;
                continue;
            }
            if index == 0 {
                aspect = w as f32 / h as f32;
            }
            if index % stride == 0 && frames.len() < max_frames {
                let image = shrink(frame.into_buffer(), max_dim);
                let texture = texture_from_image(ctx, format!("wallpaper-{}", frames.len()), &image);
                frames.push(texture);
                delays.push(pending.clamp(0.02, 30.0));
                pending = 0.0;
            }
            index += 1;
        }
        if frames.is_empty() {
            return None;
        }
        // Quadros pulados no fim do ciclo continuam valendo no último quadro.
        if pending > 0.0 {
            if let Some(last) = delays.last_mut() {
                *last = (*last + pending).clamp(0.02, 30.0);
            }
        }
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

/// Conta quadros de um GIF pulando os blocos sem decodificar os pixels. Serve
/// para escolher o passo de amostragem sem precisar decodificar o arquivo duas
/// vezes.
fn count_gif_frames(path: &Path) -> Option<usize> {
    let mut file = BufReader::new(File::open(path).ok()?);
    let mut header = [0u8; 13];
    file.read_exact(&mut header).ok()?;
    if &header[0..3] != b"GIF" {
        return None;
    }
    let packed = header[10];
    if packed & 0x80 != 0 {
        let table = 3usize << ((packed & 0x07) + 1);
        file.seek(SeekFrom::Current(table as i64)).ok()?;
    }
    let skip_blocks = |file: &mut BufReader<File>| -> Option<()> {
        loop {
            let mut len = [0u8; 1];
            file.read_exact(&mut len).ok()?;
            if len[0] == 0 {
                return Some(());
            }
            file.seek(SeekFrom::Current(len[0] as i64)).ok()?;
        }
    };
    let mut count = 0usize;
    loop {
        let mut kind = [0u8; 1];
        if file.read_exact(&mut kind).is_err() {
            break;
        }
        match kind[0] {
            0x3B => break,
            0x21 => {
                let mut label = [0u8; 1];
                file.read_exact(&mut label).ok()?;
                skip_blocks(&mut file)?;
            }
            0x2C => {
                let mut desc = [0u8; 9];
                file.read_exact(&mut desc).ok()?;
                count += 1;
                let local = desc[8];
                if local & 0x80 != 0 {
                    let table = 3usize << ((local & 0x07) + 1);
                    file.seek(SeekFrom::Current(table as i64)).ok()?;
                }
                let mut lzw = [0u8; 1];
                file.read_exact(&mut lzw).ok()?;
                skip_blocks(&mut file)?;
            }
            _ => break,
        }
    }
    Some(count)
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
