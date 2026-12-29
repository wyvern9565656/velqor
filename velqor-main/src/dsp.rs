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
    pub reverb: f32,
    pub version: u64,
}

impl EqParams {
    pub fn new() -> Self {
        Self {
            enabled: false,
            gains: [0.0; BAND_COUNT],
            normalize: false,
            reverb: 0.0,
            version: 1,
        }
    }

    pub fn set(&mut self, enabled: bool, gains: [f32; BAND_COUNT], normalize: bool, reverb: f32) {
        if self.enabled == enabled
            && self.gains == gains
            && self.normalize == normalize
            && self.reverb == reverb
        {
            return;
        }
        self.reverb = reverb.clamp(0.0, 1.0);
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

/// Filtro pente com amortecimento (parte do reverb estilo Freeverb).
struct Comb {
    buf: Vec<f32>,
    pos: usize,
    store: f32,
}

/// Filtro passa-tudo que espalha os ecos do pente.
struct AllPass {
    buf: Vec<f32>,
    pos: usize,
}

/// Reverb de um canal: quatro pentes em paralelo e dois passa-tudo em série.
struct Reverb {
    combs: [Comb; 4],
    passes: [AllPass; 2],
}

impl Reverb {
    fn new(rate: u32, channel: usize) -> Self {
        // Comprimentos clássicos do Freeverb (44,1 kHz); o canal direito é um
        // pouco mais longo para abrir o estéreo.
        let len = |base: usize| ((base + channel * 23) as u64 * rate as u64 / 44_100).max(1) as usize;
        let comb = |n| Comb { buf: vec![0.0; len(n)], pos: 0, store: 0.0 };
        let pass = |n| AllPass { buf: vec![0.0; len(n)], pos: 0 };
        Self {
            combs: [comb(1116), comb(1277), comb(1422), comb(1557)],
            passes: [pass(556), pass(341)],
        }
    }

    fn process(&mut self, x: f32, amount: f32) -> f32 {
        let feedback = 0.74 + 0.14 * amount;
        let mut wet = 0.0;
        for comb in &mut self.combs {
            let out = comb.buf[comb.pos];
            comb.store = out * 0.7 + comb.store * 0.3;
            comb.buf[comb.pos] = x + comb.store * feedback;
            comb.pos = (comb.pos + 1) % comb.buf.len();
            wet += out;
        }
        for pass in &mut self.passes {
            let held = pass.buf[pass.pos];
            pass.buf[pass.pos] = wet + held * 0.5;
            pass.pos = (pass.pos + 1) % pass.buf.len();
            wet = held - wet;
        }
        let mix = amount * 0.5;
        (x * (1.0 - mix * 0.35) + wet * 0.22 * mix).clamp(-1.0, 1.0)
    }
}

/// Aplica o EQ, o reverb e a normalização de volume amostra a amostra.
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
    /// Criado só quando o reverb é ligado.
    reverbs: Vec<Reverb>,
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
            reverbs: Vec::new(),
        }
    }

    fn rebuild(&mut self, gains: [f32; BAND_COUNT], rate: u32) {
        let channels = self.inner.channels().max(1) as usize;
        if self.filters.len() != channels || self.rate != rate {
            self.filters = vec![[Biquad::identity(); BAND_COUNT]; channels];
            self.gain = vec![1.0; channels];
            self.env = vec![0.0; channels];
            self.reverbs.clear();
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

        let (enabled, gains, normalize, reverb, version) = match self.params.lock() {
            Ok(p) => (p.enabled, p.gains, p.normalize, p.reverb, p.version),
            Err(_) => (false, [0.0; BAND_COUNT], false, 0.0, self.version),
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

        if reverb > 0.001 {
            if self.reverbs.len() != channels {
                self.reverbs = (0..channels).map(|c| Reverb::new(rate, c)).collect();
            }
            sample = self.reverbs[channel].process(sample, reverb);
        } else if !self.reverbs.is_empty() {
            self.reverbs.clear();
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
            self.reverbs.clear();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverb_deixa_cauda_sem_estourar() {
        let mut reverb = Reverb::new(44_100, 0);
        let mut tail = 0.0f32;
        for i in 0..44_100 {
            let x = if i < 100 { 0.9 } else { 0.0 };
            let y = reverb.process(x, 1.0);
            assert!(y.abs() <= 1.0);
            if i > 4_000 {
                tail += y.abs();
            }
        }
        assert!(tail > 0.1);
    }
}
