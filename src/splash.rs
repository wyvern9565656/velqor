//! Animação de abertura (logo animado) embutida no binário.
//! Os quadros vêm de `animaçao/velqor-splash-frames` e são decodificados
//! sob demanda: um único fica na memória de vídeo por vez.

use eframe::egui::ColorImage;

pub const FPS: f32 = 30.0;
pub const FADE: f32 = 0.40;

pub const FRAMES: [&[u8]; 72] = [
    include_bytes!("../assets/splash/velqor_splash_000.png"),
    include_bytes!("../assets/splash/velqor_splash_001.png"),
    include_bytes!("../assets/splash/velqor_splash_002.png"),
    include_bytes!("../assets/splash/velqor_splash_003.png"),
    include_bytes!("../assets/splash/velqor_splash_004.png"),
    include_bytes!("../assets/splash/velqor_splash_005.png"),
    include_bytes!("../assets/splash/velqor_splash_006.png"),
    include_bytes!("../assets/splash/velqor_splash_007.png"),
    include_bytes!("../assets/splash/velqor_splash_008.png"),
    include_bytes!("../assets/splash/velqor_splash_009.png"),
    include_bytes!("../assets/splash/velqor_splash_010.png"),
    include_bytes!("../assets/splash/velqor_splash_011.png"),
    include_bytes!("../assets/splash/velqor_splash_012.png"),
    include_bytes!("../assets/splash/velqor_splash_013.png"),
    include_bytes!("../assets/splash/velqor_splash_014.png"),
    include_bytes!("../assets/splash/velqor_splash_015.png"),
    include_bytes!("../assets/splash/velqor_splash_016.png"),
    include_bytes!("../assets/splash/velqor_splash_017.png"),
    include_bytes!("../assets/splash/velqor_splash_018.png"),
    include_bytes!("../assets/splash/velqor_splash_019.png"),
    include_bytes!("../assets/splash/velqor_splash_020.png"),
    include_bytes!("../assets/splash/velqor_splash_021.png"),
    include_bytes!("../assets/splash/velqor_splash_022.png"),
    include_bytes!("../assets/splash/velqor_splash_023.png"),
    include_bytes!("../assets/splash/velqor_splash_024.png"),
    include_bytes!("../assets/splash/velqor_splash_025.png"),
    include_bytes!("../assets/splash/velqor_splash_026.png"),
    include_bytes!("../assets/splash/velqor_splash_027.png"),
    include_bytes!("../assets/splash/velqor_splash_028.png"),
    include_bytes!("../assets/splash/velqor_splash_029.png"),
    include_bytes!("../assets/splash/velqor_splash_030.png"),
    include_bytes!("../assets/splash/velqor_splash_031.png"),
    include_bytes!("../assets/splash/velqor_splash_032.png"),
    include_bytes!("../assets/splash/velqor_splash_033.png"),
    include_bytes!("../assets/splash/velqor_splash_034.png"),
    include_bytes!("../assets/splash/velqor_splash_035.png"),
    include_bytes!("../assets/splash/velqor_splash_036.png"),
    include_bytes!("../assets/splash/velqor_splash_037.png"),
    include_bytes!("../assets/splash/velqor_splash_038.png"),
    include_bytes!("../assets/splash/velqor_splash_039.png"),
    include_bytes!("../assets/splash/velqor_splash_040.png"),
    include_bytes!("../assets/splash/velqor_splash_041.png"),
    include_bytes!("../assets/splash/velqor_splash_042.png"),
    include_bytes!("../assets/splash/velqor_splash_043.png"),
    include_bytes!("../assets/splash/velqor_splash_044.png"),
    include_bytes!("../assets/splash/velqor_splash_045.png"),
    include_bytes!("../assets/splash/velqor_splash_046.png"),
    include_bytes!("../assets/splash/velqor_splash_047.png"),
    include_bytes!("../assets/splash/velqor_splash_048.png"),
    include_bytes!("../assets/splash/velqor_splash_049.png"),
    include_bytes!("../assets/splash/velqor_splash_050.png"),
    include_bytes!("../assets/splash/velqor_splash_051.png"),
    include_bytes!("../assets/splash/velqor_splash_052.png"),
    include_bytes!("../assets/splash/velqor_splash_053.png"),
    include_bytes!("../assets/splash/velqor_splash_054.png"),
    include_bytes!("../assets/splash/velqor_splash_055.png"),
    include_bytes!("../assets/splash/velqor_splash_056.png"),
    include_bytes!("../assets/splash/velqor_splash_057.png"),
    include_bytes!("../assets/splash/velqor_splash_058.png"),
    include_bytes!("../assets/splash/velqor_splash_059.png"),
    include_bytes!("../assets/splash/velqor_splash_060.png"),
    include_bytes!("../assets/splash/velqor_splash_061.png"),
    include_bytes!("../assets/splash/velqor_splash_062.png"),
    include_bytes!("../assets/splash/velqor_splash_063.png"),
    include_bytes!("../assets/splash/velqor_splash_064.png"),
    include_bytes!("../assets/splash/velqor_splash_065.png"),
    include_bytes!("../assets/splash/velqor_splash_066.png"),
    include_bytes!("../assets/splash/velqor_splash_067.png"),
    include_bytes!("../assets/splash/velqor_splash_068.png"),
    include_bytes!("../assets/splash/velqor_splash_069.png"),
    include_bytes!("../assets/splash/velqor_splash_070.png"),
    include_bytes!("../assets/splash/velqor_splash_071.png"),
];

/// Decodifica um quadro (RGBA) sob demanda.
pub fn decode(index: usize) -> Option<ColorImage> {
    let bytes = FRAMES.get(index)?;
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}
