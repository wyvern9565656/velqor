//! Equalizador real: 10 filtros biquad peaking em cascata por canal.
//!
//! O `EqSource` fica entre o decodificador e o analisador de espectro, então o
//! visualizador reflete o que sai de verdade pelo alto-falante.

use rodio::source::SeekError;
use rodio::Source;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const BAND_COUNT: usize = 10;
pub const BAND_LABELS: [&str; BAND_COUNT] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
const BAND_FREQS: [f32; BAND_COUNT] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
const Q: f32 = 1.15;

/// Parâmetros compartilhados com o fio de áudio. `version` sobe a cada
/// alteração para o filtro recalcular coeficientes sem consultar o mutex a
/// cada amostra além do necessário.
pub struct EqParams {
    pub enabled: bool,
    pub gains: [f32; BAND_COUNT],
    pub normalize: bool,
    pub version: u64,
}

impl EqParams {
    pub fn new() -> Self {
        Self {
            enabled: false,
            gains: [0.0; BAND_COUNT],
            normalize: false,
            version: 1,
        }
    }

    pub fn set(&mut self, enabled: bool, gains: [f32; BAND_COUNT], normalize: bool) {
        if self.enabled == enabled && self.gains == gains && self.normalize == normalize {
            return;
        }
        self.enabled = enabled;
        self.gains = gains;
        self.normalize = normalize;
        self.version = self.version.wrapping_add(1);
    }
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Peaking EQ no estilo RBJ.
    fn peaking(freq: f32, gain_db: f32, rate: f32) -> Self {
        let freq = freq.clamp(10.0, rate * 0.49);
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = std::f32::consts::TAU * freq / rate;
        let alpha = w0.sin() / (2.0 * Q);
        let cos = w0.cos();
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Aplica o EQ e a normalização de volume amostra a amostra.
pub struct EqSource<S> {
    inner: S,
    params: Arc<Mutex<EqParams>>,
    filters: Vec<[Biquad; BAND_COUNT]>,
    rate: u32,
    channels: u16,
    cursor: usize,
    version: u64,
    gain: Vec<f32>,
    env: Vec<f32>,
}

impl<S> EqSource<S>
where
    S: Source<Item = f32>,
{
    pub fn new(inner: S, params: Arc<Mutex<EqParams>>) -> Self {
        let channels = inner.channels().max(1) as usize;
        Self {
            inner,
            params,
            filters: vec![[Biquad::identity(); BAND_COUNT]; channels],
            rate: 0,
            channels: channels as u16,
            cursor: 0,
            version: 0,
            gain: vec![1.0; channels],
            env: vec![0.0; channels],
        }
    }

    fn rebuild(&mut self, gains: [f32; BAND_COUNT], rate: u32) {
        let channels = self.inner.channels().max(1) as usize;
        if self.filters.len() != channels || self.rate != rate {
            self.filters = vec![[Biquad::identity(); BAND_COUNT]; channels];
            self.gain = vec![1.0; channels];
            self.env = vec![0.0; channels];
            self.channels = channels as u16;
            self.rate = rate;
        }
        for filters in &mut self.filters {
            for (band, filter) in filters.iter_mut().enumerate() {
                let mut fresh = Biquad::peaking(BAND_FREQS[band], gains[band], rate as f32);
                // Mantém o estado do filtro para evitar estalos ao mexer na curva.
                fresh.z1 = filter.z1;
                fresh.z2 = filter.z2;
                *filter = fresh;
            }
        }
    }
}

impl<S> Iterator for EqSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let mut sample = self.inner.next()?;
        let rate = self.inner.sample_rate().max(1);
        let channels = self.inner.channels().max(1) as usize;

        let (enabled, gains, normalize, version) = match self.params.lock() {
            Ok(params) => (params.enabled, params.gains, params.normalize, params.version),
            Err(_) => (false, [0.0; BAND_COUNT], false, self.version),
        };

        if version != self.version || self.filters.len() != channels {
            self.version = version;
            self.rebuild(gains, rate);
        }

        let channel = self.cursor.min(channels - 1);
        if enabled {
            for filter in &mut self.filters[channel] {
                sample = filter.process(sample);
            }
        }

        if normalize {
            // AGC lento: aproxima o nível de cada canal de ~-11 dBFS sem
            // bombear em passagens dinâmicas.
            let level = sample.abs();
            let env = &mut self.env[channel];
            *env = level.max(*env * 0.99985);
            let target = (0.28 / env.max(0.0015)).clamp(0.6, 2.0);
            let g = &mut self.gain[channel];
            *g += (target - *g) * 0.0004;
            sample = (sample * *g).clamp(-1.0, 1.0);
        }

        self.cursor = (self.cursor + 1) % channels;
        Some(sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> Source for EqSource<S>
where
    S: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let result = self.inner.try_seek(pos);
        if result.is_ok() {
            for filters in &mut self.filters {
                for filter in filters {
                    filter.z1 = 0.0;
                    filter.z2 = 0.0;
                }
            }
            for env in &mut self.env {
                *env = 0.0;
            }
        }
        result
    }
}

// ---------------------------------------------------------------------
// Reverb simples: linhas de atraso (comb filters) por canal com feedback
// e mistura seco/úmido. Usado pelo efeito "reverb" e "slowed + reverb".
// ---------------------------------------------------------------------

/// Parâmetros do reverb. `mix` é a proporção do sinal úmido (0..1).
#[derive(Clone, Copy, Debug)]
pub struct ReverbParams {
    pub enabled: bool,
    /// Tamanho da "sala": maior = atraso mais longo (ms).
    pub room_size: f32,
    /// Amortecimento das reflexões (0..1, mais alto = mais curto).
    pub damp: f32,
    /// Proporção do sinal com reverb misturado ao original (0..1).
    pub mix: f32,
    /// Ganho do sinal úmido.
    pub wet_level: f32,
    /// Sobe a cada mudança, para o filtro recalcular coeficientes.
    pub version: u64,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self {
            enabled: false,
            room_size: 120.0,
            damp: 0.5,
            mix: 0.0,
            wet_level: 0.6,
            version: 1,
        }
    }
}

impl ReverbParams {
    pub fn preset_light() -> Self {
        Self {
            enabled: true,
            room_size: 120.0,
            damp: 0.5,
            mix: 0.35,
            wet_level: 0.6,
            version: 1,
        }
    }
    pub fn preset_heavy() -> Self {
        Self {
            enabled: true,
            room_size: 260.0,
            damp: 0.35,
            mix: 0.55,
            wet_level: 0.8,
            version: 1,
        }
    }
}

/// Fonte que envolve outra fonte e adiciona reverberação simples.
/// Cada canal tem seu próprio buffer de atraso com feedback.
pub struct ReverbSource<S> {
    inner: S,
    params: Arc<Mutex<ReverbParams>>,
    buffers: Vec<Vec<f32>>,
    write_pos: usize,
    version: u64,
    rate: u32,
    channels: usize,
}

impl<S: Source<Item = f32>> ReverbSource<S> {
    pub fn new(inner: S, params: Arc<Mutex<ReverbParams>>) -> Self {
        let channels = inner.channels().max(1) as usize;
        Self {
            inner,
            params,
            buffers: vec![vec![0.0; 0]; channels],
            write_pos: 0,
            version: 0,
            rate: 0,
            channels,
        }
    }

    fn ensure_buffers(&mut self, rate: u32) {
        if self.rate == rate && self.buffers.iter().all(|b| !b.is_empty()) {
            return;
        }
        self.rate = rate;
        // Atraso de até ~300 ms, baseado no room_size dos parâmetros.
        let max_delay_ms = 300.0;
        let delay_samples = (rate as f32 * max_delay_ms / 1000.0) as usize;
        self.buffers = vec![vec![0.0; delay_samples.max(1)]; self.channels];
        self.write_pos = 0;
    }
}

impl<S> Iterator for ReverbSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.inner.next()?;
        let rate = self.inner.sample_rate().max(1);
        let channels = self.inner.channels().max(1) as usize;

        let (enabled, room_size, damp, mix, wet_level, version) =
            match self.params.lock() {
                Ok(p) => (
                    p.enabled,
                    p.room_size,
                    p.damp,
                    p.mix,
                    p.wet_level,
                    p.version,
                ),
                Err(_) => (false, 120.0, 0.5, 0.0, 0.6, self.version),
            };

        if version != self.version || self.rate != rate {
            self.version = version;
            self.ensure_buffers(rate);
        }

        if !enabled || self.buffers.is_empty() {
            return Some(sample);
        }

        let channel = self.write_pos % channels;
        let delay_ms = room_size.clamp(40.0, 300.0);
        let delay_samples = ((rate as f32 * delay_ms / 1000.0) as usize).max(1);
        let buf_len = self.buffers[channel].len();
        let read_pos = (self.write_pos + buf_len - delay_samples.min(buf_len)) % buf_len;

        let delayed = self.buffers[channel][read_pos];
        // Feedback amortecido.
        let feedback = delayed * (1.0 - damp) * 0.6;
        self.buffers[channel][self.write_pos % buf_len] = sample + feedback;

        let wet = delayed * wet_level;
        let out = sample * (1.0 - mix) + wet * mix;

        self.write_pos = self.write_pos.wrapping_add(1);
        Some(out.clamp(-1.0, 1.0))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> Source for ReverbSource<S>
where
    S: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let result = self.inner.try_seek(pos);
        if result.is_ok() {
            for buf in &mut self.buffers {
                buf.fill(0.0);
            }
            self.write_pos = 0;
        }
        result
    }
}
