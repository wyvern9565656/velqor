//! Integrações com o sistema: MPRIS e Discord Rich Presence.

use super::*;

impl VelqorApp {

    pub(super) fn sync_mpris(&mut self) {
        while let Some(action) = self.mpris.poll() {
            self.apply_mpris(action);
        }
        let current = self.current().cloned();
        let current_id = current.as_ref().map(|t| t.id.clone());
        if current_id != self.mpris_track {
            self.mpris_track = current_id;
            if let Some(track) = &current {
                let art = mpris::art_uri(&track.id).or_else(|| track.cover_url.clone());
                self.mpris.set_metadata(NowPlaying {
                    id: track.id.clone(),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    duration: track.duration,
                    art_url: art,
                });
                self.mpris_playing = self.playback.playing;
                self.mpris.set_status(self.playback.playing);
            } else {
                self.mpris_playing = false;
                self.mpris.set_stopped();
            }
        }
        if current.is_some() && self.playback.playing != self.mpris_playing {
            self.mpris_playing = self.playback.playing;
            self.mpris.set_status(self.playback.playing);
        }
        if (self.volume - self.mpris_volume).abs() > 0.001 {
            self.mpris_volume = self.volume;
            self.mpris.set_volume(self.volume);
        }
        if self.shuffle != self.mpris_shuffle {
            self.mpris_shuffle = self.shuffle;
            self.mpris.set_shuffle(self.shuffle);
        }
        if self.repeat != self.mpris_repeat {
            self.mpris_repeat = self.repeat;
            self.mpris.set_repeat(loop_status(self.repeat));
        }
        if self.mpris_synced_at.elapsed().as_millis() >= 250 {
            self.mpris_synced_at = std::time::Instant::now();
            if current.is_some() {
                self.mpris.set_position(self.playback.position);
            }
        }
    }

    /// Mantém o Rich Presence do Discord alinhado com a faixa atual.
    /// Respeita os ajustes: desligado não publica nada; pausar remove a presença,
    /// a menos que "mostrar mesmo pausado" esteja ligado.
    pub(super) fn sync_discord(&mut self) {
        if !self.settings.discord_enabled {
            self.clear_discord();
            return;
        }
        let Some(track) = self.current().cloned() else {
            self.clear_discord();
            return;
        };
        if !self.playback.playing {
            if !self.settings.discord_show_paused {
                self.clear_discord();
                return;
            }
            let same = self.discord_playing
                && self.discord_paused
                && self.discord_track.as_deref() == Some(track.id.as_str());
            if same {
                return;
            }
            self.discord.set_paused(&track);
            self.discord_track = Some(track.id.clone());
            self.discord_playing = true;
            self.discord_paused = true;
            return;
        }
        let same = self.discord_playing
            && !self.discord_paused
            && self.discord_track.as_deref() == Some(track.id.as_str());
        let expected = self.discord_pos + self.discord_at.elapsed().as_secs_f64();
        let jumped = same && (self.playback.position - expected).abs() > 2.0;
        if same && !jumped {
            return;
        }
        self.discord.set(&track, self.playback.position);
        self.discord_track = Some(track.id.clone());
        self.discord_playing = true;
        self.discord_paused = false;
        self.discord_pos = self.playback.position;
        self.discord_at = std::time::Instant::now();
    }

    pub(super) fn clear_discord(&mut self) {
        if self.discord_playing {
            self.discord.clear();
            self.discord_playing = false;
            self.discord_paused = false;
            self.discord_track = None;
        }
    }
}
