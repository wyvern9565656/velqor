//! Registro em arquivo com rotação, captura de pânicos e vigia de travamentos.
//!
//! O log fica em `~/.config/velqor/velqor.log` (rotação simples para
//! `velqor.log.1` ao passar de 2 MB). O nível padrão é `info`; use
//! `VELQOR_LOG=debug` (ou `warn`/`error`) para mudar.
//!
//! O vigia observa o batimento da thread da interface (`heartbeat()`): se ela
//! ficar mais de 1 s sem avançar, grava um aviso com a duração do travamento e
//! outro quando ela volta. É o que permite descobrir, depois de um freeze,
//! quanto tempo a UI ficou presa e em que ponto do código (os trechos lentos
//! registram avisos próprios via `slow()`).

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const STALL_WARN_MS: u64 = 1_000;
const WATCHDOG_TICK: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
        }
    }
}

struct State {
    file: Option<File>,
    path: Option<PathBuf>,
    level: Level,
    size: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static START: OnceLock<Instant> = OnceLock::new();
static HEARTBEAT_MS: AtomicU64 = AtomicU64::new(0);
static WATCHDOG: OnceLock<()> = OnceLock::new();

fn log_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("velqor")
        .join("velqor.log")
}

fn rotated_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".1");
    path.with_file_name(name)
}

fn level_from_env() -> Level {
    match std::env::var("VELQOR_LOG")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "debug" => Level::Debug,
        "warn" | "warning" => Level::Warn,
        "error" => Level::Error,
        _ => Level::Info,
    }
}

fn timestamp() -> String {
    let now = SystemTime::now();
    let since = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = since.as_secs() as libc::time_t;
    let millis = since.subsec_millis();
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if ok {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec,
            millis
        )
    } else {
        format!("{secs}.{millis:03}")
    }
}

fn write_line(level: Level, line: &str) {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(state) = guard.as_mut() else {
        if level <= Level::Warn {
            eprintln!("velqor: {line}");
        }
        return;
    };
    if level > state.level {
        return;
    }
    if let Some(file) = state.file.as_mut() {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
        state.size += line.len() as u64;
        if state.size >= MAX_LOG_BYTES {
            // Fecha, gira para `.1` e reabre um arquivo novo.
            state.file = None;
            if let Some(path) = state.path.clone() {
                let _ = fs::rename(&path, rotated_path(&path));
                if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
                    state.file = Some(file);
                    state.size = 0;
                }
            }
        }
    } else if level <= Level::Warn {
        eprintln!("velqor: {line}");
    }
}

pub fn log(level: Level, args: std::fmt::Arguments) {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("?");
    let line = format!(
        "{} [{:<5}] [{}] {}\n",
        timestamp(),
        level.label(),
        name,
        args
    );
    write_line(level, &line);
}

/// Inicia o arquivo de log, instala o gancho de pânicos e o vigia da UI.
pub fn init() {
    let _ = START.set(Instant::now());
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() >= MAX_LOG_BYTES {
            let _ = fs::rename(&path, rotated_path(&path));
        }
    }
    let file = OpenOptions::new().create(true).append(true).open(&path).ok();
    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let level = level_from_env();
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(State {
        file,
        path: Some(path.clone()),
        level,
        size,
    });
    install_panic_hook();
    spawn_watchdog();
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "pânico sem mensagem".to_string()
        };
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "?".to_string());
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("?");
        let line = format!(
            "{} [{:<5}] [{}] PANIC {message} ({location})\n{}\n",
            timestamp(),
            "ERROR",
            name,
            std::backtrace::Backtrace::force_capture()
        );
        // Sem filtro de nível: pânico sempre vai para o arquivo.
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = guard.as_mut() {
            if let Some(file) = state.file.as_mut() {
                let _ = file.write_all(line.as_bytes());
                let _ = file.flush();
                state.size += line.len() as u64;
            }
        }
        drop(guard);
        previous(info);
    }));
}

/// Marca que a thread da interface está viva. Chamado a cada quadro e também
/// nos laços sem janela/oculta.
pub fn heartbeat() {
    if let Some(start) = START.get() {
        HEARTBEAT_MS.store(start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
}

fn spawn_watchdog() {
    if WATCHDOG.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("velqor-watchdog".into())
        .spawn(|| {
            let mut last_warned = 0u64;
            let mut stalled_beat: Option<u64> = None;
            loop {
                std::thread::sleep(WATCHDOG_TICK);
                let Some(start) = START.get() else {
                    continue;
                };
                let now = start.elapsed().as_millis() as u64;
                let beat = HEARTBEAT_MS.load(Ordering::Relaxed);
                if let Some(since) = stalled_beat {
                    if beat != since {
                        let total = now.saturating_sub(since);
                        write_line(
                            Level::Info,
                            &format!(
                                "{} [{:<5}] [watchdog] UI voltou a responder após ~{} ms\n",
                                timestamp(),
                                "INFO",
                                total
                            ),
                        );
                        stalled_beat = None;
                        last_warned = 0;
                        continue;
                    }
                }
                let stall = now.saturating_sub(beat);
                if stall >= STALL_WARN_MS {
                    if stalled_beat.is_none() {
                        stalled_beat = Some(beat);
                    }
                    if last_warned == 0 || stall >= last_warned.saturating_mul(2) {
                        write_line(
                            Level::Warn,
                            &format!(
                                "{} [{:<5}] [watchdog] UI thread travada há {} ms (sem quadro novo)\n",
                                timestamp(),
                                "WARN",
                                stall
                            ),
                        );
                        last_warned = stall;
                    }
                }
            }
        });
}

/// Cronômetro que registra um aviso quando o trecho passa do limite (ms).
pub struct Slow {
    label: &'static str,
    start: Instant,
    threshold_ms: u64,
}

pub fn slow(label: &'static str, threshold_ms: u64) -> Slow {
    Slow {
        label,
        start: Instant::now(),
        threshold_ms,
    }
}

impl Drop for Slow {
    fn drop(&mut self) {
        let ms = self.start.elapsed().as_millis() as u64;
        if ms >= self.threshold_ms {
            log(
                Level::Warn,
                format_args!("lento: {} levou {} ms", self.label, ms),
            );
        }
    }
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::logger::log($crate::logger::Level::Error, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::logger::log($crate::logger::Level::Warn, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logger::log($crate::logger::Level::Info, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::logger::log($crate::logger::Level::Debug, format_args!($($arg)*))
    };
}
