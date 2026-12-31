use crate::i18n::tr;
use crate::app::VelqorApp;
use crate::model::{Track, TrackSource};
use crate::ui::Theme;
use crate::ytmusic::{self, YtCommand};
use eframe::egui::{self, Color32, Pos2};

/// Estado do menu de contexto aberto (clique direito numa faixa).
#[derive(Clone)]
pub(crate) struct CtxMenu {
    pub pos: Pos2,
    pub track: Track,
    /// Índice na fila (`self.tracks`), quando aberto a partir dela.
    pub queue_index: Option<usize>,
    /// Playlist do usuário de onde o menu foi aberto (habilita remover).
    pub playlist_id: Option<String>,
    /// Primeiro frame do menu: o clique que o abriu não pode fechá-lo.
    pub fresh: bool,
}

enum MenuAction {
    PlayNext,
    AddToQueue,
    GoArtist(String),
    GoAlbum(String),
    CopyLink,
    Download,
    AddToPlaylist(String),
    NewPlaylist,
    RemoveFromQueue(usize),
    RemoveFromPlaylist(String),
}

impl VelqorApp {
    /// Abre o menu de contexto para uma faixa. `queue_index` só é passado
    /// quando a faixa está na fila atual (habilita "Remover da fila").
    pub(crate) fn open_track_menu(&mut self, track: Track, pos: Pos2, queue_index: Option<usize>) {
        self.ctx_menu = Some(CtxMenu {
            pos,
            track,
            queue_index,
            playlist_id: None,
            fresh: true,
        });
    }

    /// Menu de contexto aberto a partir de uma playlist do usuário.
    pub(crate) fn open_track_menu_in_playlist(
        &mut self,
        track: Track,
        pos: Pos2,
        playlist_id: String,
    ) {
        self.ctx_menu = Some(CtxMenu {
            pos,
            track,
            queue_index: None,
            playlist_id: Some(playlist_id),
            fresh: true,
        });
    }

    /// Coloca `track` logo depois da faixa que está tocando.
    pub(crate) fn play_next(&mut self, track: Track) {
        if self.tracks.is_empty() {
            self.play_track_now(track);
            return;
        }
        self.tracks.retain(|t| t.id != track.id);
        let at = (self.selected + 1).min(self.tracks.len());
        self.tracks.insert(at, track);
        self.set_status(tr("Toca em seguida"));
    }

    /// Adiciona ao fim da fila, sem duplicar.
    pub(crate) fn add_to_queue(&mut self, track: Track) {
        if self.tracks.iter().any(|t| t.id == track.id) {
            self.set_status(tr("Já está na fila"));
            return;
        }
        if self.tracks.is_empty() {
            self.play_track_now(track);
        } else {
            self.tracks.push(track);
            self.set_status(tr("Adicionada à fila"));
        }
    }

    /// Copia o link da faixa: URL do YouTube Music ou caminho do arquivo.
    fn copy_link(&mut self, ctx: &egui::Context, track: &Track) {
        let link = match &track.video_id {
            Some(video_id) => format!("https://music.youtube.com/watch?v={video_id}"),
            None => track.path.display().to_string(),
        };
        ctx.copy_text(link);
        self.set_status(tr("Link copiado"));
    }

    /// Salva o áudio do YouTube em ~/Música/Velqor (o arquivo é o cache já
    /// baixado pelo player; se ainda não tocou, não há o que salvar).
    fn download_track(&mut self, track: &Track) {
        if track.source != TrackSource::YouTube {
            self.set_status(tr("Só é possível baixar faixas do YouTube"));
            return;
        }
        let mut dir = dirs::audio_dir().or_else(|| dirs::home_dir().map(|h| h.join("Music")));
        let Some(base) = dir.take() else {
            self.set_status(tr("Não encontrei a pasta Música"));
            return;
        };
        let dir = base.join("Velqor");
        let _ = std::fs::create_dir_all(&dir);
        let ext = track
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("m4a");
        let safe = |s: &str| {
            s.chars()
                .map(|c| if c == '/' || c == '\\' || c == ':' { '-' } else { c })
                .collect::<String>()
        };
        let name = format!("{} - {}.{}", safe(&track.artist), safe(&track.title), ext);
        let dest = dir.join(name);
        // Ainda não está no cache: baixa primeiro e copia quando terminar.
        if !track.path.exists() {
            let Some(video_id) = track.video_id.clone() else {
                self.set_status(tr("Esta faixa não tem áudio disponível para baixar"));
                return;
            };
            let cache = ytmusic::audio_cache_path(&video_id);
            self.pending_download = Some((track.clone(), dest));
            self.yt.send(YtCommand::Stream {
                quality: self.settings.audio_quality,
                video_id,
                path: cache,
            });
            self.set_status(tr("Baixando do YouTube…"));
            return;
        }
        // Copiar um arquivo grande na thread da UI travava o app; o resultado
        // volta como mensagem de status no próximo quadro.
        let (tx, rx) = std::sync::mpsc::channel();
        self.copy_rx = Some(rx);
        self.copy_reload = false;
        self.set_status(tr("Copiando faixa…"));
        let source = track.path.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let result = match std::fs::copy(&source, &dest) {
                Ok(_) => Ok(crate::tr_fmt!("Baixado em {}", "Downloaded to {}", "Descargado en {}", dest.display())),
                Err(err) => Err(crate::tr_fmt!("Falha ao baixar: {err}", "Download failed: {err}", "Error al descargar: {err}")),
            };
            crate::log_info!(
                "cópia de '{}' terminou em {} ms (ok: {})",
                source.display(),
                started.elapsed().as_millis(),
                result.is_ok()
            );
            let _ = tx.send(result);
        });
    }

    /// Desenha o menu de contexto, se aberto, e aplica a ação escolhida.
    pub(crate) fn draw_context_menu(&mut self, ctx: &egui::Context, theme: &Theme) {
        let Some(menu) = self.ctx_menu.clone() else {
            return;
        };
        let mut action: Option<MenuAction> = None;
        let mut close = false;
        let fresh = menu.fresh;
        if let Some(m) = self.ctx_menu.as_mut() {
            m.fresh = false;
        }

        let area = egui::Area::new(egui::Id::unique("velqor-ctx-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu.pos)
            .constrain(true)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(ui.style())
                    .fill(Color32::from_rgb(26, 26, 34))
                    .stroke(egui::Stroke::new(1.0, theme.border))
                    .inner_margin(egui::Margin::symmetric(6, 6))
                    .corner_radius(crate::ui::cr(10));
                frame.show(ui, |ui| {
                    ui.set_min_width(196.0);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let title = crate::ui::fit(
                        ui.painter(),
                        &menu.track.title,
                        188.0,
                        10.5,
                        crate::ui::Weight::Medium,
                    );
                    ui.label(
                        egui::RichText::new(title)
                            .size(10.5)
                            .color(theme.text_faint),
                    );
                    ui.add_space(3.0);
                    item(ui, theme, tr("Tocar em seguida"), Some("↳"), &mut action, MenuAction::PlayNext);
                    item(ui, theme, tr("Adicionar à fila"), Some("＋"), &mut action, MenuAction::AddToQueue);
                    ui.add_space(2.0);
                    if let Some(id) = menu.track.artist_id.clone() {
                        item(ui, theme, tr("Ir ao artista"), Some("♪"), &mut action, MenuAction::GoArtist(id));
                    }
                    if let Some(id) = menu.track.album_id.clone() {
                        item(ui, theme, tr("Ir ao álbum"), Some("◎"), &mut action, MenuAction::GoAlbum(id));
                    }
                    if menu.track.video_id.is_some() {
                        item(ui, theme, tr("Compartilhar link"), Some("⧉"), &mut action, MenuAction::CopyLink);
                        item(ui, theme, tr("Baixar faixa"), Some("↓"), &mut action, MenuAction::Download);
                    } else {
                        item(ui, theme, tr("Copiar caminho"), Some("⧉"), &mut action, MenuAction::CopyLink);
                    }
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(tr("Adicionar à playlist"))
                            .size(9.0)
                            .color(theme.text_faint),
                    );
                    for pl in self.user_playlists.clone() {
                        item(
                            ui,
                            theme,
                            &pl.name,
                            Some("≡"),
                            &mut action,
                            MenuAction::AddToPlaylist(pl.id),
                        );
                    }
                    item(ui, theme, tr("Nova playlist…"), Some("＋"), &mut action, MenuAction::NewPlaylist);
                    if let Some(index) = menu.queue_index {
                        ui.add_space(2.0);
                        ui.separator();
                        item(
                            ui,
                            theme,
                            tr("Remover da fila"),
                            Some("✕"),
                            &mut action,
                            MenuAction::RemoveFromQueue(index),
                        );
                    }
                    if let Some(id) = menu.playlist_id.clone() {
                        ui.add_space(2.0);
                        ui.separator();
                        item(
                            ui,
                            theme,
                            tr("Remover da playlist"),
                            Some("✕"),
                            &mut action,
                            MenuAction::RemoveFromPlaylist(id),
                        );
                    }
                });
            });

        let pointer = ctx.pointer_latest_pos();
        let inside = pointer
            .map(|pos| area.response.rect.expand(4.0).contains(pos))
            .unwrap_or(false);
        let pressed_outside = ctx.input(|i| i.pointer.any_pressed()) && !inside;
        if (!fresh && (area.response.clicked_elsewhere() || pressed_outside))
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            close = true;
        }

        if let Some(action) = action {
            close = true;
            let track = menu.track.clone();
            match action {
                MenuAction::PlayNext => self.play_next(track),
                MenuAction::AddToQueue => self.add_to_queue(track),
                MenuAction::GoArtist(id) => self.open_artist(id),
                MenuAction::GoAlbum(id) => self.open_album(id),
                MenuAction::CopyLink => self.copy_link(ctx, &track),
                MenuAction::Download => self.download_track(&track),
                MenuAction::AddToPlaylist(id) => self.add_to_playlist(&id, track),
                MenuAction::NewPlaylist => self.begin_playlist_with(track),
                MenuAction::RemoveFromQueue(index) => self.remove_from_queue(index),
                MenuAction::RemoveFromPlaylist(id) => self.remove_from_playlist(&id, &track),
            }
        }
        if close {
            self.ctx_menu = None;
        }
    }
}

fn item(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    glyph: Option<&str>,
    action: &mut Option<MenuAction>,
    value: MenuAction,
) {
    let text = match glyph {
        Some(g) => format!("{g}   {label}"),
        None => label.to_string(),
    };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(text).size(11.5).color(theme.text))
            .frame(false)
            .min_size(egui::Vec2::new(188.0, 24.0)),
    );
    if resp.hovered() {
        ui.painter().rect_filled(
            resp.rect,
            crate::ui::cr(6),
            Color32::from_white_alpha(10),
        );
    }
    if resp.clicked() {
        *action = Some(value);
    }
}
