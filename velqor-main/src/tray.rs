//! Ícone na bandeja (StatusNotifierItem) e instância única.
//!
//! Com o app na bandeja não existe janela nem contexto gráfico: só o player.
//! Abrir o Velqor de novo (menu, lançador ou terminal) acorda esta instância.

use crate::i18n::tr;
use ksni::blocking::TrayMethods;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    Show,
    PlayPause,
    Next,
    Previous,
    Quit,
}

struct VelqorTray {
    tx: Sender<TrayCommand>,
    online: Arc<AtomicBool>,
    icon: ksni::Icon,
}

impl ksni::Tray for VelqorTray {
    fn id(&self) -> String {
        "velqor".into()
    }

    fn title(&self) -> String {
        "Velqor".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::Show);
    }

    fn watcher_online(&self) {
        self.online.store(true, Ordering::Relaxed);
    }

    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
        self.online.store(false, Ordering::Relaxed);
        true
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let item = |label: &str, cmd: TrayCommand| -> ksni::MenuItem<Self> {
            StandardItem {
                label: label.to_string(),
                activate: Box::new(move |t: &mut Self| {
                    let _ = t.tx.send(cmd);
                }),
                ..Default::default()
            }
            .into()
        };
        vec![
            item(tr("Abrir o Velqor"), TrayCommand::Show),
            ksni::MenuItem::Separator,
            item(tr("Tocar / pausar"), TrayCommand::PlayPause),
            item(tr("Próxima faixa"), TrayCommand::Next),
            item(tr("Faixa anterior"), TrayCommand::Previous),
            ksni::MenuItem::Separator,
            item(tr("Sair"), TrayCommand::Quit),
        ]
    }
}

fn icon() -> ksni::Icon {
    let image = image::load_from_memory(include_bytes!("../assets/velqor-256.png"))
        .expect("ícone embutido inválido")
        .resize(48, 48, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let (width, height) = (image.width() as i32, image.height() as i32);
    // A bandeja espera ARGB.
    let data = image
        .pixels()
        .flat_map(|p| [p.0[3], p.0[0], p.0[1], p.0[2]])
        .collect();
    ksni::Icon { width, height, data }
}

/// Canal de comandos vindos da bandeja e de outras instâncias.
pub struct Tray {
    pub rx: Receiver<TrayCommand>,
    online: Arc<AtomicBool>,
    _handle: Option<ksni::blocking::Handle<VelqorTray>>,
    socket: PathBuf,
}

impl Tray {
    /// Há um lugar na barra mostrando o ícone agora.
    pub fn available(&self) -> bool {
        self._handle.is_some() && self.online.load(Ordering::Relaxed)
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir).join("velqor.sock"),
        // SAFETY: getuid não falha.
        None => std::env::temp_dir().join(format!("velqor-{}.sock", unsafe { libc::getuid() })),
    }
}

/// `None` quando já existe um Velqor aberto (ele recebe o pedido de aparecer).
pub fn start() -> Option<Tray> {
    let socket = socket_path();
    if let Ok(mut other) = UnixStream::connect(&socket) {
        let _ = other.write_all(b"show");
        return None;
    }
    let _ = std::fs::remove_file(&socket);
    let (tx, rx) = channel();
    if let Ok(listener) = UnixListener::bind(&socket) {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = [0u8; 4];
                if stream.read_exact(&mut buf).is_ok() && &buf == b"show" {
                    let _ = tx.send(TrayCommand::Show);
                }
            }
        });
    }
    let online = Arc::new(AtomicBool::new(true));
    let handle = VelqorTray {
        tx,
        online: online.clone(),
        icon: icon(),
    }
    .spawn()
    .map_err(|err| eprintln!("velqor: sem bandeja ({err}); fechar vai minimizar"))
    .ok();
    Some(Tray {
        rx,
        online,
        _handle: handle,
        socket,
    })
}
