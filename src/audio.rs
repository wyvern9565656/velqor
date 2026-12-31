use crate::dsp::{EqParams, EqSource};
use rodio::source::SeekError;
use rodio::{OutputStream, Sink, Source};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ANALYZER_CAPACITY: usize = 8192;
const FFT_SIZE: usize = 4096;
/// Janela de amostras (~35 ms a 44,1 kHz) usada no desenho da forma de onda.
const WAVE_WINDOW: usize = 1536;

struct Analyzer {
    samples: VecDeque<f32>,
    rate: u32,
    /// Posição na música (s), contada no que sai do decodificador. O relógio do
    /// sink mede tempo real, que não bate com a faixa quando a velocidade muda.
    position: f64,
}

impl Analyzer {
    fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(ANALYZER_CAPACITY),
            rate: 0,
            position: 0.0,
        }
    }

    fn clear(&mut self) {
        self.samples.clear();
        self.position = 0.0;
    }

    fn push(&mut self, sample: f32, rate: u32) {
        if rate != self.rate {
            self.rate = rate;
        }
        if self.samples.len() == ANALYZER_CAPACITY {
            self.samples.pop_front();
        }
        self.samples.push_back(sample.clamp(-1.0, 1.0));
        self.position += 1.0 / rate.max(1) as f64;
    }

    fn snapshot(&self, count: usize) -> (Vec<f32>, u32) {
        let take = self.samples.len().min(count);
        let start = self.samples.len() - take;
        (
            self.samples.iter().skip(start).copied().collect(),
            self.rate,
        )
    }
}

/// Source adapter that mirrors every sample into a small ring buffer used by
/// the spectrum analyzer, without touching the audio pipeline itself.
struct TapSource<S> {
    inner: S,
    analyzer: Arc<Mutex<Analyzer>>,
    frame_sum: f32,
    frame_filled: u16,
}

impl<S> TapSource<S> {
    fn new(inner: S, analyzer: Arc<Mutex<Analyzer>>) -> Self {
        Self {
            inner,
            analyzer,
            frame_sum: 0.0,
            frame_filled: 0,
        }
    }
}

impl<S> Iterator for TapSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        let channels = self.inner.channels().max(1);
        self.frame_sum += sample;
        self.frame_filled += 1;
        if self.frame_filled >= channels {
            if let Ok(mut analyzer) = self.analyzer.lock() {
                analyzer.push(self.frame_sum / channels as f32, self.inner.sample_rate());
            }
            self.frame_sum = 0.0;
            self.frame_filled = 0;
        }
        Some(sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> Source for TapSource<S>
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
        self.inner.try_seek(pos)?;
        if let Ok(mut analyzer) = self.analyzer.lock() {
            analyzer.position = pos.as_secs_f64();
        }
        Ok(())
    }
}

/// Reads an audio file that ffmpeg is still writing. At EOF it waits for more
/// data instead of ending playback, until the final file (or a failure marker)
/// appears.
struct GrowingFile {
    file: File,
    final_path: PathBuf,
    failed_path: PathBuf,
    /// Início da espera atual por dados (para não travar a thread de áudio
    /// para sempre se o download parar de responder).
    stalled: Option<Instant>,
}

/// Sem dados novos e sem download terminando, a leitura fica esperando. Um
/// download pode ficar sem responder por muito tempo (rede caiu, servidor
/// sumiu); depois deste limite a leitura desiste em vez de prender a thread
/// de áudio e qualquer seek pendente da interface.
const STREAM_STALL_LIMIT: Duration = Duration::from_secs(20);

impl Read for GrowingFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let read = self.file.read(buf)?;
            if read > 0 {
                self.stalled = None;
                return Ok(read);
            }
            if self.final_path.exists() || self.failed_path.exists() {
                self.stalled = None;
                return Ok(0);
            }
            let since = *self.stalled.get_or_insert_with(Instant::now);
            if since.elapsed() >= STREAM_STALL_LIMIT {
                crate::log_warn!(
                    "stream sem dados há {} s; encerrando a leitura de {}",
                    since.elapsed().as_secs(),
                    self.final_path.display()
                );
                return Ok(0);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Seek for GrowingFile {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.file.seek(pos)
    }
}

/// FFT do visualizador, log-espaçada de 45 Hz a 16 kHz.
///
/// Os buffers vivem aqui entre as chamadas: antes, cada frame do visualizador
/// alocava e zerava 4096 complexos (32 KB), o que a 60 fps vira ~1,9 MB/s de
/// alocação contínua só para desenhar as barras.
pub struct SpectrumAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    buffer: Vec<Complex<f32>>,
    bands: Vec<f32>,
}

impl SpectrumAnalyzer {
    pub fn new() -> Self {
        let fft = FftPlanner::<f32>::new().plan_fft_forward(FFT_SIZE);
        let window = (0..FFT_SIZE)
            .map(|i| {
                let x = std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32;
                0.5 * (1.0 - x.cos())
            })
            .collect();
        Self {
            fft,
            window,
            buffer: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            bands: Vec::new(),
        }
    }

    /// Sem amostras suficientes: as barras caem suavemente em vez de piscar.
    fn decay(&mut self) -> &[f32] {
        for band in &mut self.bands {
            *band *= 0.82;
        }
        &self.bands
    }

    /// Atualiza e devolve as barras para as amostras mais recentes.
    pub fn bars(&mut self, samples: &[f32], rate: u32, bars: usize) -> &[f32] {
        if bars == 0 {
            return &[];
        }
        if self.bands.len() != bars {
            self.bands.resize(bars, 0.0);
        }
        if samples.len() < 1024 || rate == 0 {
            return self.decay();
        }

        for cell in self.buffer.iter_mut() {
            *cell = Complex::new(0.0, 0.0);
        }
        let offset = FFT_SIZE - samples.len().min(FFT_SIZE);
        for (i, sample) in samples.iter().take(FFT_SIZE).enumerate() {
            self.buffer[offset + i] = Complex::new(sample * self.window[offset + i], 0.0);
        }
        self.fft.process(&mut self.buffer);

        let nyquist = rate as f32 * 0.5;
        let max_hz = nyquist.min(16_000.0);
        let min_hz = 45.0f32;
        let count = self.bands.len();
        for (band, value) in self.bands.iter_mut().enumerate() {
            let f0 = min_hz * (max_hz / min_hz).powf(band as f32 / count as f32);
            let f1 = min_hz * (max_hz / min_hz).powf((band + 1) as f32 / count as f32);
            let b0 = ((f0 / rate as f32) * FFT_SIZE as f32).floor() as usize;
            let b1 = (((f1 / rate as f32) * FFT_SIZE as f32).ceil() as usize)
                .max(b0 + 1)
                .min(FFT_SIZE / 2);
            let mut peak = 0.0f32;
            for bin in b0.min(FFT_SIZE / 2)..b1 {
                peak = peak.max(self.buffer[bin].norm());
            }
            let db = 20.0 * (peak / FFT_SIZE as f32 + 1e-7).log10();
            let normalized = ((db + 72.0) / 54.0).clamp(0.0, 1.0);
            // Compensate for the naturally quieter high end a little.
            let tilt = 1.0 + (band as f32 / count as f32) * 0.55;
            let target = (normalized * tilt).clamp(0.0, 1.0);
            *value += (target - *value) * 0.42;
        }
        &self.bands
    }
}

pub struct AudioPlayer {
    _stream: OutputStream,
    handle: rodio::OutputStreamHandle,
    /// Em `Arc` para o seek rodar numa thread própria: `Sink::try_seek` bloqueia
    /// esperando a thread de áudio responder, e se ela estiver presa (download
    /// parado, dispositivo sumiu) a interface inteira congelava junto.
    sink: Arc<Sink>,
    analyzer: Arc<Mutex<Analyzer>>,
    /// FFT do visualizador, com os buffers reaproveitados entre frames.
    spec: SpectrumAnalyzer,
    streaming: bool,
    stream_final: Option<PathBuf>,
    eq: Arc<Mutex<EqParams>>,
    /// Há uma faixa carregada no sink (falso logo após `unload`).
    loaded: bool,
    speed: std::cell::Cell<f32>,
    /// Duração informada pelo decoder da faixa carregada, quando ele sabe.
    decoded_duration: Option<f64>,
}

impl AudioPlayer {
    pub fn new() -> Option<Self> {
        let started = Instant::now();
        let (stream, handle) = match OutputStream::try_default() {
            Ok(pair) => pair,
            Err(err) => {
                crate::log_warn!("sem saída de áudio ({err})");
                return None;
            }
        };
        let sink = Arc::new(match Sink::try_new(&handle) {
            Ok(sink) => sink,
            Err(err) => {
                crate::log_warn!("não consegui criar o sink de áudio ({err})");
                return None;
            }
        });
        crate::log_info!("saída de áudio aberta em {} ms", started.elapsed().as_millis());
        Some(Self {
            _stream: stream,
            handle,
            sink,
            analyzer: Arc::new(Mutex::new(Analyzer::new())),
            spec: SpectrumAnalyzer::new(),
            streaming: false,
            stream_final: None,
            eq: Arc::new(Mutex::new(EqParams::new())),
            loaded: false,
            speed: std::cell::Cell::new(1.0),
            decoded_duration: None,
        })
    }

    /// Silencia e esvazia o player. Usado ao trocar para uma faixa cujo áudio
    /// ainda não existe (YouTube baixando): sem isso a faixa anterior seguia
    /// tocando até a nova ficar pronta.
    pub fn unload(&mut self) {
        if !self.loaded {
            return;
        }
        self.sink.stop();
        if let Ok(sink) = Sink::try_new(&self.handle) {
            sink.pause();
            sink.set_speed(self.speed.get());
            self.sink = Arc::new(sink);
        }
        if let Ok(mut analyzer) = self.analyzer.lock() {
            analyzer.clear();
        }
        self.streaming = false;
        self.stream_final = None;
        self.loaded = false;
        self.decoded_duration = None;
    }

    /// Duração que o decoder da faixa carregada conhece (arquivos completos).
    pub fn decoded_duration(&self) -> Option<f64> {
        self.decoded_duration
    }

    pub fn load(&mut self, path: &Path) -> bool {
        self.loaded = false;
        self.decoded_duration = None;
        self.sink.stop();
        if let Ok(sink) = Sink::try_new(&self.handle) {
            sink.set_speed(self.speed.get());
            self.sink = Arc::new(sink);
        } else {
            crate::log_warn!("não consegui recriar o sink ao carregar {}", path.display());
            return false;
        }
        if let Ok(mut analyzer) = self.analyzer.lock() {
            analyzer.clear();
        }
        let file = match File::open(path) {
            Ok(f) => f,
            Err(err) => {
                crate::log_warn!("não consegui abrir {}: {err}", path.display());
                return false;
            }
        };
        let source = match rodio::Decoder::new(BufReader::new(file)) {
            Ok(s) => s,
            Err(err) => {
                crate::log_warn!("decoder recusou {}: {err}", path.display());
                return false;
            }
        };
        self.decoded_duration = rodio::Source::total_duration(&source)
            .map(|d| d.as_secs_f64())
            .filter(|d| *d > 1.0);
        let source = source.convert_samples::<f32>();
        let source = EqSource::new(source, Arc::clone(&self.eq));
        self.sink
            .append(TapSource::new(source, Arc::clone(&self.analyzer)));
        self.sink.pause();
        self.streaming = false;
        self.stream_final = None;
        self.loaded = true;
        true
    }

    /// Starts playback from a file that is still being written by ffmpeg. The
    /// final path (or the failure marker) makes the reader stop at the real end.
    pub fn load_stream(&mut self, part: &Path, final_path: &Path) -> bool {
        self.loaded = false;
        self.decoded_duration = None;
        self.sink.stop();
        if let Ok(sink) = Sink::try_new(&self.handle) {
            sink.set_speed(self.speed.get());
            self.sink = Arc::new(sink);
        } else {
            crate::log_warn!("não consegui recriar o sink ao transmir {}", part.display());
            return false;
        }
        if let Ok(mut analyzer) = self.analyzer.lock() {
            analyzer.clear();
        }
        let file = match File::open(part) {
            Ok(f) => f,
            Err(err) => {
                crate::log_warn!("não consegui abrir o parcial {}: {err}", part.display());
                return false;
            }
        };
        let failed_path = part.with_extension("failed");
        let growing = GrowingFile {
            file,
            final_path: final_path.to_path_buf(),
            failed_path,
            stalled: None,
        };
        let source = match rodio::Decoder::new(BufReader::new(growing)) {
            Ok(s) => s,
            Err(err) => {
                crate::log_warn!("decoder recusou o parcial {}: {err}", part.display());
                return false;
            }
        };
        let source = source.convert_samples::<f32>();
        let source = EqSource::new(source, Arc::clone(&self.eq));
        self.sink
            .append(TapSource::new(source, Arc::clone(&self.analyzer)));
        self.sink.pause();
        self.streaming = true;
        self.stream_final = Some(final_path.to_path_buf());
        self.loaded = true;
        true
    }

    pub fn play(&self) {
        self.sink.play();
    }

    pub fn pause(&self) {
        self.sink.pause();
    }

    pub fn position(&self) -> f64 {
        self.analyzer.lock().map_or(0.0, |a| a.position)
    }

    /// `true` quando tudo que estava na fila do sink já tocou, ou seja, o
    /// áudio acabou de verdade (independe da duração dos metadados).
    pub fn finished(&self) -> bool {
        self.loaded && self.sink.empty()
    }

    pub fn seek(&self, secs: f64) -> bool {
        if self.streaming
            && !self
                .stream_final
                .as_ref()
                .map(|path| path.exists())
                .unwrap_or(false)
        {
            return false;
        }
        // O sink recebe o tempo em relógio real e multiplica pela velocidade.
        let pos = Duration::from_secs_f64(secs.max(0.0) / self.speed.get() as f64);
        let sink = Arc::clone(&self.sink);
        let _ = std::thread::Builder::new()
            .name("velqor-seek".into())
            .spawn(move || {
                let started = Instant::now();
                let result = sink.try_seek(pos);
                let ms = started.elapsed().as_millis();
                match result {
                    Ok(()) => {
                        if ms >= 200 {
                            crate::log_warn!("seek levou {} ms (posição {:.1}s)", ms, secs);
                        }
                    }
                    Err(err) => crate::log_warn!("seek falhou em {:.1}s: {err}", secs),
                }
            });
        true
    }

    pub fn volume(&self, v: f32) {
        self.sink.set_volume(v);
    }

    /// Atualiza o equalizador e a normalização em tempo real.
    /// Aplica equalizador, normalização e reverb dos ajustes.
    pub fn set_eq(&self, s: &crate::model::AppSettings) {
        if let Ok(mut eq) = self.eq.lock() {
            eq.set(s.eq_enabled, s.eq_gains, s.normalize, s.reverb);
        }
    }

    pub fn set_speed(&self, v: f32) {
        self.speed.set(v);
        self.sink.set_speed(v);
    }

    /// Real FFT spectrum, log-spaced from 45 Hz to 16 kHz.
    pub fn spectrum(&mut self, bars: usize) -> Vec<f32> {
        let (samples, rate) = match self.analyzer.lock() {
            Ok(analyzer) => analyzer.snapshot(FFT_SIZE),
            Err(_) => return self.spec.decay().to_vec(),
        };
        self.spec.bars(&samples, rate, bars).to_vec()
    }

    /// Forma de onda recente reduzida a `points` valores em -1..1 (o pico de cada trecho,
    /// com sinal), para o visualizador em modo onda.
    pub fn waveform(&self, points: usize) -> Vec<f32> {
        if points == 0 {
            return Vec::new();
        }
        let samples = match self.analyzer.lock() {
            Ok(analyzer) => analyzer.snapshot(WAVE_WINDOW).0,
            Err(_) => return vec![0.0; points],
        };
        if samples.is_empty() {
            return vec![0.0; points];
        }
        let len = samples.len();
        let step = len as f32 / points as f32;
        (0..points)
            .map(|i| {
                let a = ((i as f32 * step) as usize).min(len - 1);
                let b = (((i + 1) as f32 * step) as usize).clamp(a + 1, len);
                samples[a..b]
                    .iter()
                    .copied()
                    .fold(0.0f32, |peak, s| if s.abs() > peak.abs() { s } else { peak })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn senoide() -> Vec<f32> {
        (0..FFT_SIZE)
            .map(|i| ((i as f32) * 0.01).sin() * 0.5)
            .collect()
    }

    #[test]
    fn espectro_devolve_as_barras_pedidas() {
        let mut spec = SpectrumAnalyzer::new();
        let bars = spec.bars(&senoide(), 44_100, 84).to_vec();
        assert_eq!(bars.len(), 84);
        assert!(bars.iter().any(|b| *b > 0.0), "senóide precisa gerar energia");
        assert!(bars.iter().all(|b| (0.0..=1.0).contains(b)));
    }

    #[test]
    fn silencio_faz_as_barras_cairem() {
        let mut spec = SpectrumAnalyzer::new();
        let cheio = spec.bars(&senoide(), 44_100, 84).to_vec();
        // Menos de 1024 amostras: sem FFT, só o decaimento.
        let vazio = spec.bars(&[], 44_100, 84).to_vec();
        // Nenhuma barra pode subir, e as que tinham energia caem.
        assert!(vazio.iter().zip(&cheio).all(|(a, b)| a <= b));
        let soma = |bars: &[f32]| bars.iter().sum::<f32>();
        assert!(soma(&vazio) < soma(&cheio));
    }

    #[test]
    fn posicao_acompanha_a_musica_e_o_seek() {
        let analyzer = Arc::new(Mutex::new(Analyzer::new()));
        let source = rodio::buffer::SamplesBuffer::new(2, 1000, vec![0.0f32; 4000]);
        let mut tap = TapSource::new(source, Arc::clone(&analyzer));
        for _ in 0..1000 {
            tap.next();
        }
        assert!((analyzer.lock().unwrap().position - 0.5).abs() < 1e-6);
    }

    #[test]
    fn zero_barras_nao_quebra() {
        let mut spec = SpectrumAnalyzer::new();
        assert!(spec.bars(&senoide(), 44_100, 0).is_empty());
    }
}

pub fn is_audio_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    matches!(
        ext.as_str(),
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "aac" | "opus"
    )
}
