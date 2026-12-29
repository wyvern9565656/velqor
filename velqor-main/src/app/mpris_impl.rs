use crate::app::VelqorApp;
use crate::mpris::MprisHost;

impl MprisHost for VelqorApp {
    fn mpris_play(&mut self) {
        if !self.playback.playing { self.toggle_play(); }
    }

    fn mpris_pause(&mut self) {
        if self.playback.playing { self.toggle_play(); }
    }

    fn mpris_toggle(&mut self) {
        self.toggle_play();
    }

    fn mpris_stop(&mut self) {
        if self.playback.playing { self.toggle_play(); }
        self.seek_to(0.0);
        self.mpris.set_stopped();
    }

    fn mpris_next(&mut self) {
        self.step_track(1);
    }

    fn mpris_previous(&mut self) {
        self.step_track(-1);
    }

    fn mpris_seek(&mut self, offset_micros: i64) {
        let target = self.playback.position + offset_micros as f64 / 1_000_000.0;
        self.seek_to(target);
        self.mpris.seeked(self.playback.position);
    }

    fn mpris_set_position(&mut self, micros: i64) {
        self.seek_to(micros as f64 / 1_000_000.0);
        self.mpris.seeked(self.playback.position);
    }

    fn mpris_set_volume(&mut self, volume: f64) {
        self.set_volume(volume as f32);
    }

    fn mpris_set_shuffle(&mut self, shuffle: bool) {
        self.shuffle = shuffle;
    }

    fn mpris_set_repeat(&mut self, status: mpris_server::LoopStatus) {
        self.repeat = match status {
            mpris_server::LoopStatus::None => crate::app::Repeat::Off,
            mpris_server::LoopStatus::Track => crate::app::Repeat::One,
            mpris_server::LoopStatus::Playlist => crate::app::Repeat::All,
        };
    }

    fn mpris_quit(&mut self) {
        // CanQuit é falso: o app não é encerrado por clientes MPRIS.
    }
}
