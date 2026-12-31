//! Capas e imagens: pedido, decodificação e instalação de texturas.

use super::*;

/// Inicia a única thread que decodifica capas. Reaproveitar uma thread evita
/// criar uma arena nova do alocador a cada capa (várias ficavam retidas).
pub(super) fn start_cover_worker(
    result_tx: std::sync::mpsc::SyncSender<(String, CoverBitmap)>,
) -> Sender<CoverJob> {
    let (job_tx, job_rx) = channel::<CoverJob>();
    let spawned = std::thread::Builder::new()
        .name("velqor-covers".into())
        .spawn(move || {
            crate::logger::heartbeat();
            while let Ok(job) = job_rx.recv() {
                let (id, bitmap) = match job {
                    CoverJob::Local { id, path } => {
                        let bytes = library::embedded_cover(&path);
                        if let Some(bytes) = &bytes {
                            mpris::cache_art(&id, bytes);
                        }
                        let bitmap = bytes.and_then(|b| cover::process_cover(&b, true));
                        (id, bitmap)
                    }
                    CoverJob::Bytes { id, bytes } => {
                        mpris::cache_art(&id, &bytes);
                        let bitmap = cover::process_cover(&bytes, !id.starts_with("art-"));
                        (id, bitmap)
                    }
                };
                if result_tx.send((id, bitmap)).is_err() {
                    break;
                }
            }
        });
    if let Err(err) = spawned {
        crate::log_error!("não consegui iniciar a thread de capas: {err}");
    }
    job_tx
}

impl VelqorApp {

    /// Baixa uma imagem qualquer (capa de álbum, foto de artista) usando o
    /// mesmo cache de capas das faixas.
    pub(crate) fn ensure_image(&mut self, id: &str, url: Option<&str>) {
        if self.covers.contains_key(id)
            || self.cover_pending.contains(id)
            || self.cover_missing.contains(id)
        {
            return;
        }
        if self
            .cover_retry_at
            .get(id)
            .is_some_and(|at| self.spec_time < *at)
        {
            return;
        }
        self.cover_pending.insert(id.to_string());
        if let Some(url) = url {
            *self.cover_retries.entry(id.to_string()).or_insert(0) += 1;
            self.yt.send(YtCommand::Cover {
                id: id.to_string(),
                url: url.to_string(),
            });
        } else {
            self.cover_pending.remove(id);
            self.cover_missing.insert(id.to_string());
        }
    }

    pub(crate) fn ensure_cover(&mut self, track: &Track) {
        if self.covers.contains_key(&track.id) || self.cover_pending.contains(&track.id) {
            return;
        }
        if self
            .cover_retry_at
            .get(&track.id)
            .is_some_and(|at| self.spec_time < *at)
        {
            return;
        }
        // A mesma faixa chega sem capa pela busca e com a capa do álbum
        // pela página do álbum: a marca de "sem capa" não pode ser definitiva
        // quando agora existe uma URL para tentar.
        let has_url = track.source == TrackSource::YouTube && track.cover_url.is_some();
        if self.cover_missing.contains(&track.id) && !has_url {
            return;
        }
        self.cover_missing.remove(&track.id);
        self.cover_pending.insert(track.id.clone());
        match track.source {
            TrackSource::YouTube => {
                if let Some(url) = track.cover_url.clone() {
                    *self.cover_retries.entry(track.id.clone()).or_insert(0) += 1;
                    self.yt.send(YtCommand::Cover {
                        id: track.id.clone(),
                        url,
                    });
                } else {
                    self.cover_pending.remove(&track.id);
                    self.cover_missing.insert(track.id.clone());
                }
            }
            TrackSource::Local => {
                let _ = self.cover_jobs.send(CoverJob::Local {
                    id: track.id.clone(),
                    path: track.path.clone(),
                });
            }
        }
    }

    pub(super) fn install_cover(
        &mut self,
        ctx: &egui::Context,
        id: String,
        bitmap: (egui::ColorImage, Color32, Option<Color32>),
    ) {
        self.cover_pending.remove(&id);
        self.cover_retries.remove(&id);
        let (pixels, color, accent) = bitmap;
        if let Some(accent) = accent {
            self.cover_accents.insert(id.clone(), accent);
        }
        let texture = ctx.load_texture(format!("cover-{id}"),
            pixels,
            // Mipmaps: sem eles a capa grande fica serrilhada nas miniaturas.
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
        );
        self.cover_missing.remove(&id);
        if self.current().map(|t| t.id.as_str()) == Some(id.as_str()) {
            // Reenvia os metadados para incluir a capa recém-baixada.
            self.mpris_track = None;
        }
        let existed = self.covers.insert(id.clone(), CoverArt { texture, color }).is_some();
        if !existed {
            self.cover_order.push_back(id);
        }
        self.evict_covers(ctx);
    }

    /// Limita as capas em memória: cada textura com mipmaps ocupa ~1,5 MB de
    /// vídeo e ficava para sempre no mapa. Mantém as mais recentes e preserva
    /// a capa da faixa atual; quem for descartado é baixado de novo se voltar
    /// a aparecer.
    pub(super) fn evict_covers(&mut self, ctx: &egui::Context) {
        // Cada textura 544×544 com mipmaps ocupa ~1,5 MB de vídeo; 64 cobre
        // com folga as telas visíveis sem segurar centenas de MB em VRAM.
        const MAX_COVERS: usize = 64;
        let keep = self.current().map(|t| t.id.clone());
        let mut guard = 0usize;
        while self.covers.len() > MAX_COVERS && guard <= self.cover_order.len() {
            guard += 1;
            let Some(old) = self.cover_order.pop_front() else {
                break;
            };
            if Some(&old) == keep.as_ref() {
                self.cover_order.push_back(old);
                continue;
            }
            if let Some(cover) = self.covers.remove(&old) {
                // Libera a textura da GPU; só remover do HashMap não devolve a
                // memória de vídeo.
                let mgr = ctx.tex_manager();
                (*mgr).write().free(cover.texture.id());
                self.cover_accents.remove(&old);
            }
        }
    }

    pub(super) fn current_cover(&self) -> Option<(egui::TextureHandle, Color32)> {
        self.current()
            .and_then(|track| self.covers.get(&track.id))
            .map(|cover| (cover.texture.clone(), cover.color))
    }
}
