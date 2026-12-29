//! Controle de reprodução: carregar, tocar, pausar, avançar, buscar posição.

use crate::i18n::tr;
use crate::model::AudioEffect;
use super::*;

impl VelqorApp {

    pub(crate) fn set_status(&mut self, value: impl Into<String>) {
        self.status = value.into();
    }

    pub(crate) fn current(&self) -> Option<&Track> {
        self.playback.track
            .as_ref()
            .or_else(|| self.tracks.get(self.selected))
    }

    /// Guarda a faixa atual para o app reabrir nela. Só grava quando muda.
    pub(super) fn remember_last_track(&mut self) {
        let current = self.current().cloned();
        let same = match (&current, &self.settings.last_track) {
            (Some(a), Some(b)) => a.id == b.id,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.settings.last_track = current.clone();
        self.draft.last_track = current;
        save_settings(&self.settings);
    }

    pub(super) fn duration(&self) -> f64 {
        match self.current().map(|t| t.duration) {
            Some(d) if d > 0.0 => d.max(1.0),
            // Duração ainda desconhecida (o player do YouTube informa logo ao
            // começar o stream): vão enorme, para a posição nunca "passar do fim".
            Some(_) => 6.0 * 3600.0,
            None => 1.0,
        }
    }

    /// A faixa atual tem duração conhecida (a barra e o tempo restante fazem sentido).
    pub(super) fn duration_known(&self) -> bool {
        self.current().map(|t| t.duration > 0.0).unwrap_or(false)
    }

    pub(super) fn is_real(&self) -> bool {
        self.current()
            .map(|t| t.path.exists() || self.streaming_track.as_deref() == Some(t.id.as_str()))
            .unwrap_or(false)
    }

    /// A reprodução foi pedida, mas o áudio ainda não existe (faixa do YouTube
    /// baixando). Nesse estado a interface mostra um círculo girando e o
    /// relógio não anda, em vez de fingir que a música está tocando.
    pub(crate) fn is_buffering(&self) -> bool {
        if !self.playback.playing {
            return false;
        }
        let Some(t) = self.current() else {
            return false;
        };
        if t.source != TrackSource::YouTube {
            return false;
        }
        let has_audio = t.path.exists() || self.streaming_track.as_deref() == Some(t.id.as_str());
        !has_audio || self.loaded_track.as_deref() != Some(t.id.as_str())
    }

    pub(super) fn cancel_stream_if_local(&mut self) {
        let remote = self
            .current()
            .map(|t| t.source == TrackSource::YouTube && !t.path.exists())
            .unwrap_or(false);
        if !remote {
            self.yt.send(YtCommand::CancelStream);
            self.stream_pending = None;
        }
    }

    pub(crate) fn ensure_loaded(&mut self) {
        let Some(track) = self.current().cloned() else {
            return;
        };
        if self.loaded_track.as_deref() == Some(track.id.as_str()) {
            return;
        }
        if !track.path.exists() {
            if track.source == TrackSource::YouTube {
                // Silencia a faixa anterior: sem isso ela continuava tocando
                // enquanto a nova ainda estava baixando.
                if let Some(audio) = &mut self.audio {
                    audio.unload();
                }
                self.request_stream(&track);
            }
            return;
        }
        self.loaded_track = Some(track.id.clone());
        self.cache_touch(&track);
        // Inicializa o dispositivo de áudio só quando necessário (abertura rápida).
        let audio_init = self.audio.is_none();
        if audio_init {
            if let Some(a) = AudioPlayer::new() {
                a.volume(self.volume);
                a.set_eq(
                    self.settings.eq_enabled,
                    self.settings.eq_gains,
                    self.settings.normalize,
                );
                self.audio = Some(a);
            }
        }
        if let Some(audio) = &mut self.audio {
            if audio.load(&track.path) {
                audio.volume(self.volume);
                // Efeito especial: slowed reduz a velocidade; reverb é ligado/desligado;
                // bass boost aplica uma curva de equalização dedicada.
                let (speed, reverb_on, eq_gains) = match self.settings.audio_effect {
                    AudioEffect::None => (self.settings.playback_speed, false, None),
                    AudioEffect::BassBoost => (
                        self.settings.playback_speed,
                        false,
                        Some(crate::eq::BASS_BOOST_GAINS),
                    ),
                    AudioEffect::Slowed => (0.8, false, None),
                    AudioEffect::Reverb => (self.settings.playback_speed, true, None),
                    AudioEffect::SlowedReverb => (0.8, true, None),
                };
                audio.set_speed(speed);
                let rp = if reverb_on {
                    crate::dsp::ReverbParams::preset_heavy()
                } else {
                    crate::dsp::ReverbParams::default()
                };
                audio.set_reverb(rp.enabled, rp.room_size, rp.damp, rp.mix, rp.wet_level);
                if let Some(gains) = eq_gains {
                    audio.set_eq(true, gains, self.settings.normalize);
                } else {
                    audio.set_eq(
                        self.settings.eq_enabled,
                        self.settings.eq_gains,
                        self.settings.normalize,
                    );
                }
                if self.playback.playing {
                    audio.play();
                } else {
                    audio.pause();
                }
            }
        }
        // Duração real: do decoder; no AAC do YouTube (ADTS) ele não sabe, então
        // lê do arquivo. Só mexe quando difere do que a faixa trazia.
        let decoded = self.audio.as_ref().and_then(|a| a.decoded_duration());
        let remembered = track
            .video_id
            .as_deref()
            .and_then(crate::ytmusic::cached_duration);
        let real = decoded.or(remembered).or_else(|| {
            if track.source == TrackSource::YouTube || (track.duration - 180.0).abs() < 0.5 {
                crate::library::probe_duration(&track.path)
            } else {
                None
            }
        });
        if let Some(d) = real {
            self.set_track_duration(&track.id, d);
        }
    }

    /// Corrige a duração de uma faixa em tudo que a guarda (player, fila e
    /// listas), depois de descobrir o tempo real do áudio.
    pub(crate) fn set_track_duration(&mut self, id: &str, secs: f64) {
        if secs < 1.0 {
            return;
        }
        if let Some(video_id) = id.strip_prefix("yt-") {
            crate::ytmusic::remember_duration(video_id, secs);
        }
        let fix = |t: &mut Track| -> bool {
            if t.id == id && (t.duration - secs).abs() > 1.0 {
                t.duration = secs;
                true
            } else {
                false
            }
        };
        if let Some(t) = self.playback.track.as_mut() {
            fix(t);
        }
        for list in [
            &mut self.tracks,
            &mut self.library_tracks,
            &mut self.home_tracks,
            &mut self.liked_tracks,
            &mut self.remote_history,
            &mut self.search_tracks,
        ] {
            for t in list.iter_mut() {
                fix(t);
            }
        }
        if let LoadState::Ready(view) = &mut self.artist_view {
            for t in view.top_tracks.iter_mut() {
                fix(t);
            }
        }
        if let LoadState::Ready(view) = &mut self.album_view {
            for t in view.tracks.iter_mut() {
                fix(t);
            }
        }
        if let LoadState::Ready(view) = &mut self.playlist_view {
            for t in view.tracks.iter_mut() {
                fix(t);
            }
        }
        let mut history_changed = false;
        for t in &mut self.local_history {
            history_changed |= fix(t);
        }
        if history_changed {
            save_history(&self.local_history);
        }
        self.refresh_history();
        let mut playlist_changed = false;
        for pl in &mut self.user_playlists {
            for t in &mut pl.tracks {
                playlist_changed |= fix(t);
            }
        }
        if playlist_changed {
            save_playlists(&self.user_playlists);
        }
        if let Some(t) = self.settings.last_track.as_mut() {
            if fix(t) {
                save_settings(&self.settings);
            }
        }
        if let Some(t) = self.draft.last_track.as_mut() {
            fix(t);
        }
        self.cache_update_duration(id, secs);
    }

    /// Faixas do YouTube Music costumam chegar sem duração (perfil do artista,
    /// rádio, histórico). Aqui: usa a duração já lembrada e pede as que faltam
    /// ao YouTube Music, só para a lista que está na tela e sem repetir pedidos.
    pub(super) fn request_missing_durations(&mut self) {
        if self.spec_time - self.duration_scan_at < 0.4 {
            return;
        }
        self.duration_scan_at = self.spec_time;
        let mut known: Vec<(String, f64)> = Vec::new();
        let mut ask: Vec<String> = Vec::new();
        for t in self.tracks.iter() {
            if t.duration > 0.0 || t.source != TrackSource::YouTube {
                continue;
            }
            let Some(video_id) = t.video_id.as_ref() else {
                continue;
            };
            if let Some(secs) = crate::ytmusic::cached_duration(video_id) {
                known.push((t.id.clone(), secs));
            } else if ask.len() < 40 && self.duration_asked.insert(video_id.clone()) {
                ask.push(video_id.clone());
            }
        }
        for (id, secs) in known {
            self.set_track_duration(&id, secs);
        }
        if !ask.is_empty() {
            self.yt.send(YtCommand::Durations(ask));
        }
    }

    pub(super) fn toggle_play(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        self.playback.toggle();
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            if self.playback.playing {
                a.play();
            } else {
                a.pause();
            }
        }
        let pending = self
            .current()
            .map(|t| t.source == TrackSource::YouTube && !t.path.exists())
            .unwrap_or(false);
        self.set_status(if pending {
            tr("Carregando do YouTube…")
        } else if self.playback.playing {
            tr("Reproduzindo")
        } else {
            tr("Pausado")
        });
    }

    /// Toca uma faixa de qualquer seção da tela inicial sem sair dela,
    /// alinhando apenas a fila para que os controles continuem coerentes.
    pub(crate) fn play_track_now(&mut self, track: Track) {
        if track.source == TrackSource::Local {
            self.tracks = self.library_tracks.clone();
        } else if !self.tracks.iter().any(|t| t.id == track.id) {
            self.tracks = self.home_tracks.clone();
        }
        if !self.tracks.iter().any(|t| t.id == track.id) {
            self.tracks.insert(0, track.clone());
        }
        let Some(index) = self.tracks.iter().position(|t| t.id == track.id) else {
            return;
        };
        self.selected = index;
        self.playback.start(Some(track));
        self.record_history();
        self.loaded_track = None;
        self.streaming_track = None;
        self.cancel_stream_if_local();
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    pub(crate) fn play_queue(&mut self, list: Vec<Track>, index: usize, page: Page) {
        if list.is_empty() {
            return;
        }
        self.set_page(page);
        self.tracks = list;
        self.select(index.min(self.tracks.len().saturating_sub(1)));
    }

    pub(super) fn select(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        // Mesmo índice não é mesma faixa: ao abrir outra lista, a posição 0 pode
        // ser uma música diferente da que está tocando (o clique era ignorado).
        let same_track = self.playback.track.as_ref().map(|t| t.id.as_str())
            == self.tracks.get(index).map(|t| t.id.as_str());
        if index == self.selected && same_track {
            if !self.playback.playing {
                self.playback.resume();
                self.ensure_loaded();
                if let Some(a) = &self.audio {
                    a.play();
                }
            }
            return;
        }
        self.selected = index;
        self.playback.start(self.tracks.get(index).cloned());
        self.record_history();
        self.loaded_track = None;
        self.streaming_track = None;
        self.cancel_stream_if_local();
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    pub(crate) fn next_random(&mut self) -> u64 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng >> 33
    }

    pub(super) fn step_track(&mut self, delta: i32) {
        if self.tracks.is_empty() {
            return;
        }
        let len = self.tracks.len();
        let next = if delta > 0 {
            if self.shuffle {
                self.rng = self
                    .rng
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let mut n = ((self.rng >> 33) as usize) % len;
                if len > 1 && n == self.selected {
                    n = (n + 1) % len;
                }
                n
            } else {
                (self.selected + 1) % len
            }
        } else {
            (self.selected + len - 1) % len
        };
        self.selected = next;
        self.playback.switch(self.tracks.get(next).cloned());
        self.loaded_track = None;
        self.streaming_track = None;
        self.cancel_stream_if_local();
        if self.playback.playing {
            self.record_history();
            self.ensure_loaded();
            if let Some(a) = &self.audio {
                a.play();
            }
        }
    }

    /// Carrega letra/comentários da faixa atual quando ela muda.
    pub(super) fn sync_dock(&mut self) {
        let id = self.current().map(|t| t.id.clone());
        if id == self.dock_track {
            return;
        }
        self.dock_track = id;
        self.imm_lyric_last = None;
        self.dock_lyric_last = None;
        self.synced_lyrics = false;
        self.lyric_mismatch = None;
        self.lyric_offset = id_for_offset(&self.settings, self.dock_track.as_deref());
        self.lyrics = LoadState::Idle;
        self.comments = LoadState::Idle;
        let Some(track) = self.current().cloned() else {
            self.lyrics = LoadState::Failed(tr("Nada tocando.").into());
            self.comments = LoadState::Failed(tr("Nada tocando.").into());
            return;
        };
        match track.video_id.clone() {
            Some(video_id) => {
                self.lyrics = LoadState::Loading;
                self.comments = LoadState::Loading;
                self.yt.send(YtCommand::Lyrics {
                    video_id: video_id.clone(),
                });
                self.yt.send(YtCommand::Comments { video_id });
            }
            None => {
                self.lyrics = match local_lyrics(&track.path) {
                    Some(body) => LoadState::Ready(body),
                    None => LoadState::Failed(
                        tr("Sem letra para esta faixa. Coloque um arquivo .lrc ao lado do áudio.")
                            .into(),
                    ),
                };
                self.comments = LoadState::Failed(
                    tr("Comentários só estão disponíveis para faixas do YouTube Music.").into(),
                );
            }
        }
        // A letra do YouTube Music não tem tempo. Busca uma sincronizada
        // (LRC) para o destaque da linha e o karaokê, a menos que o .lrc
        // local já seja sincronizado.
        let already_synced = matches!(&self.lyrics, LoadState::Ready(b)
            if crate::lyrics::ParsedLyrics::parse(b).timed);
        if already_synced {
            self.synced_lyrics = true;
        } else {
            self.yt.send(YtCommand::SyncedLyrics {
                track_id: track.id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration: track.duration,
            });
        }
    }

    /// A faixa terminou. A posição serve de referência, mas em áudios do
    /// YouTube a duração dos metadados costuma ser maior que o áudio real: a
    /// posição para antes do fim e a faixa nunca avançaria. Por isso também
    /// olhamos se o sink do rodio esgotou (fim real do áudio).
    pub(super) fn reached_end(&self) -> bool {
        if self.tracks.is_empty() {
            return false;
        }
        if self.playback.position >= self.duration() - 0.04 {
            return true;
        }
        self.is_real()
            && self.loaded_track.is_some()
            && self.playback.position > 0.5
            && self.audio.as_ref().map(|a| a.finished()).unwrap_or(false)
    }

    pub(super) fn on_track_end(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        self.scrubbing = false;
        match self.repeat {
            Repeat::One => {
                self.flush_listening();
                self.restart_current()
            }
            Repeat::Off if self.selected + 1 >= self.tracks.len() => {
                // O sink do rodio fica esgotado depois do fim: descarrega a faixa
                // para que o próximo play carregue o arquivo do zero em vez de
                // pular direto para o final de novo.
                self.playback.stop();
                self.loaded_track = None;
                self.streaming_track = None;
                self.cancel_stream_if_local();
                if let Some(a) = &self.audio {
                    a.pause();
                }
                self.set_status(tr("Fim da fila"));
            }
            _ => self.step_track(1),
        }
    }

    /// Recarrega a faixa atual do zero. O sink esgotado não aceita seek, então
    /// reiniciar exige abrir o arquivo novamente.
    pub(super) fn restart_current(&mut self) {
        self.playback.replay();
        self.loaded_track = None;
        self.streaming_track = None;
        self.ensure_loaded();
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    pub(super) fn seek_to(&mut self, secs: f64) {
        let dur = self.duration();
        self.playback.position = secs.clamp(0.0, dur);
        if self.playback.position >= dur - 0.05 {
            // Deixa o fim ser tratado como fim de faixa (pausa/repetição).
            return;
        }
        if self.is_real() {
            self.ensure_loaded();
            if let Some(a) = &self.audio {
                if !a.seek(self.playback.position) {
                    self.set_status(tr("A busca fica disponível quando o download terminar"));
                }
            }
        }
    }

    pub(super) fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if let Some(a) = &self.audio {
            a.volume(self.volume);
        }
        if self.settings_open {
            self.draft.volume = self.volume;
        } else {
            self.settings.volume = self.volume;
        }
    }

    pub(super) fn set_playback_speed(&mut self, v: f32) {
        let v = v.clamp(0.5, 2.0);
        self.settings.playback_speed = v;
        if self.settings_open {
            self.draft.playback_speed = v;
        }
        if let Some(a) = &self.audio {
            a.set_speed(v);
        }
    }

    pub(super) fn request_stream(&mut self, track: &Track) {
        if self.stream_pending.as_deref() == Some(track.id.as_str()) {
            return;
        }
        let Some(video_id) = track.video_id.clone() else {
            self.set_status(tr("Faixa do YouTube sem ID"));
            return;
        };
        self.stream_pending = Some(track.id.clone());
        self.cache_note_stream(track);
        self.yt.send(YtCommand::Stream {
            video_id,
            path: track.path.clone(),
        });
        self.set_status(tr("Baixando áudio do YouTube…"));
    }
}
