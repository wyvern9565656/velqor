//! Observa as pastas da biblioteca e avisa quando arquivos aparecem, somem ou
//! mudam, para o app atualizar a lista sem o usuário pedir.

use notify::{RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const DEBOUNCE: Duration = Duration::from_millis(1200);

pub struct LibraryWatcher {
    _watcher: notify::RecommendedWatcher,
    rx: Receiver<()>,
    last: Instant,
    /// Chegou evento que ainda não virou varredura (esperando o debounce).
    pending: bool,
}

impl LibraryWatcher {
    pub fn new(dirs: &[PathBuf]) -> Option<Self> {
        let (tx, rx) = channel();
        let mut watcher = notify::recommended_watcher(
            move |res: notify::Result<notify::Event>| {
                let Ok(event) = res else {
                    return;
                };
                if event.kind.is_create() || event.kind.is_modify() || event.kind.is_remove() {
                    let _ = tx.send(());
                }
            },
        )
        .ok()?;
        for dir in dirs {
            if dir.is_dir() {
                let _ = watcher.watch(dir, RecursiveMode::Recursive);
            }
        }
        Some(Self {
            _watcher: watcher,
            rx,
            last: Instant::now(),
            pending: false,
        })
    }

    /// `true` quando houve mudança e já passou o intervalo de debounce.
    /// O evento fica pendente até o debounce terminar: um único arquivo
    /// copiado, sem eventos seguintes, ainda provoca a varredura.
    pub fn poll(&mut self) -> bool {
        if self.rx.try_recv().is_ok() {
            self.pending = true;
            // Descarta a rajada: o primeiro evento já marcou a atualização.
            while self.rx.try_recv().is_ok() {}
        }
        if !self.pending || self.last.elapsed() < DEBOUNCE {
            return false;
        }
        self.pending = false;
        self.last = Instant::now();
        true
    }
}

