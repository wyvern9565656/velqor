use eframe::egui::{self, Color32};

/// Lado máximo da capa na memória (o tamanho padrão grande do YouTube Music).
const MAX_SIDE: u32 = 544;

pub fn process_cover(bytes: &[u8], square: bool) -> Option<(egui::ColorImage, Color32, Option<Color32>)> {
    let image = image::load_from_memory(bytes).ok()?;
    let mut image = if square { trim_dark_frame(image) } else { image };
    // Miniaturas de vídeo são 16:9: recorta o centro em vez de deformar.
    if square && image.width() != image.height() {
        let side = image.width().min(image.height());
        let (x, y) = ((image.width() - side) / 2, (image.height() - side) / 2);
        image = image.crop_imm(x, y, side, side);
    }
    // Só reduz; ampliar imagem pequena apenas borra e gasta memória.
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::CatmullRom);
    }
    let mut image = image.to_rgba8();
    round_cover_corners(&mut image);
    let (color, accent) = palette(&image);
    let size = [image.width() as usize, image.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Some((pixels, color, accent))
}

pub fn round_cover_corners(image: &mut image::RgbaImage) {
    let w = image.width() as f32;
    let h = image.height() as f32;
    let radius = (w.min(h) * 0.032).max(6.0);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let dx = if px < radius {
            radius - px
        } else if px > w - radius {
            px - (w - radius)
        } else {
            0.0
        };
        let dy = if py < radius {
            radius - py
        } else if py > h - radius {
            py - (h - radius)
        } else {
            0.0
        };
        if dx > 0.0 && dy > 0.0 {
            let distance = (dx * dx + dy * dy).sqrt();
            if distance > radius {
                pixel[3] = 0;
            } else if distance > radius - 1.0 {
                let alpha = ((radius - distance).clamp(0.0, 1.0) * 255.0) as u8;
                pixel[3] = pixel[3].min(alpha);
            }
        }
    }
}

/// Cor predominante e segunda cor da capa. Agrupa por matiz em vez de fazer a
/// média de tudo (vermelho + ciano virava um rosa acinzentado).
/// A segunda é `None` em capa sem cor.
pub fn palette(image: &image::RgbaImage) -> (Color32, Option<Color32>) {
    const BINS: usize = 24;
    // [peso, r, g, b] por faixa de matiz.
    let mut bins = [[0.0f32; 4]; BINS];
    let mut all = [0.0f32; 4];
    let step = (image.width().max(image.height()) / 96).max(1);
    for y in (0..image.height()).step_by(step as usize) {
        for x in (0..image.width()).step_by(step as usize) {
            let p = image.get_pixel(x, y);
            if p[3] < 128 {
                continue;
            }
            let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
            for (acc, v) in all.iter_mut().zip([1.0, r, g, b]) {
                *acc += v;
            }
            let max = r.max(g).max(b);
            let delta = max - r.min(g).min(b);
            if max < 50.0 || delta / max < 0.25 {
                continue;
            }
            let hue = if max == r {
                ((g - b) / delta).rem_euclid(6.0)
            } else if max == g {
                (b - r) / delta + 2.0
            } else {
                (r - g) / delta + 4.0
            };
            let w = (delta / max) * (max / 255.0);
            let bin = &mut bins[(hue / 6.0 * BINS as f32) as usize % BINS];
            for (acc, v) in bin.iter_mut().zip([w, r * w, g * w, b * w]) {
                *acc += v;
            }
        }
    }
    // Junta cada faixa com as vizinhas.
    let group = |i: usize| {
        let mut g = [0.0f32; 4];
        for j in [i + BINS - 1, i, i + 1] {
            for (acc, v) in g.iter_mut().zip(bins[j % BINS]) {
                *acc += v;
            }
        }
        g
    };
    let color = |g: [f32; 4]| {
        let n = g[0].max(0.001);
        let c = |v: f32| (v / n).round() as u8;
        Color32::from_rgb(c(g[1]), c(g[2]), c(g[3]))
    };
    let total: f32 = bins.iter().map(|b| b[0]).sum();
    if total < all[0] * 0.03 {
        return (color(all), None);
    }
    let best = |skip: Option<usize>| {
        (0..BINS)
            .filter(|&i| {
                skip.is_none_or(|s| {
                    let d = i.abs_diff(s);
                    d.min(BINS - d) >= 4
                })
            })
            .max_by(|&a, &b| group(a)[0].total_cmp(&group(b)[0]))
            .unwrap_or(0)
    };
    let first = best(None);
    let second = best(Some(first));
    let main = color(group(first));
    let other = group(second);
    // Capa de uma cor só: o destaque usa a própria cor principal.
    let accent = if other[0] > total * 0.08 { color(other) } else { main };
    (main, Some(accent))
}

/// Margem escura de um lado, em pixels. `None` se passar de 15% (aí é a arte).
fn dark_margin(len: u32, other: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Option<u32> {
    let limit = len * 15 / 100;
    (0..=limit).find(|&i| {
        let dark = (0..other)
            .filter(|&j| pixel(i, j)[..3].iter().all(|&c| c < 32))
            .count();
        (dark as u32) * 100 < other * 98
    })
}

/// Tira a moldura preta que algumas capas trazem. Corta por igual dos dois
/// lados, para não descentralizar arte que só é escura de um lado.
pub fn trim_dark_frame(image: image::DynamicImage) -> image::DynamicImage {
    let rgba = image.to_rgba8();
    let (w, h) = rgba.dimensions();
    let pair = |a: Option<u32>, b: Option<u32>| a.zip(b).map_or(0, |(a, b)| a.min(b));
    let x = pair(
        dark_margin(w, h, |i, j| rgba.get_pixel(i, j).0),
        dark_margin(w, h, |i, j| rgba.get_pixel(w - 1 - i, j).0),
    );
    let y = pair(
        dark_margin(h, w, |i, j| rgba.get_pixel(j, i).0),
        dark_margin(h, w, |i, j| rgba.get_pixel(j, h - 1 - i).0),
    );
    if x == 0 && y == 0 {
        return image;
    }
    image.crop_imm(x, y, w - 2 * x, h - 2 * y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moldura_e_cores() {
        let img = image::RgbaImage::from_fn(200, 200, |x, y| {
            let inside = (14..186).contains(&x) && (14..186).contains(&y);
            image::Rgba(match inside {
                false => [10, 8, 9, 255],
                true if x < 130 => [240, 20, 80, 255],
                true => [30, 230, 200, 255],
            })
        });
        let (main, accent) = palette(&img);
        assert_eq!(main, Color32::from_rgb(240, 20, 80));
        assert_eq!(accent, Some(Color32::from_rgb(30, 230, 200)));
        let cut = trim_dark_frame(image::DynamicImage::ImageRgba8(img));
        assert_eq!((cut.width(), cut.height()), (172, 172));
    }
}
