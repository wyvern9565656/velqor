//! Estado de reprodução, separado da interface.
//!
//! Antes, a janela era dona de `now_playing`, `playing` e `position`: cada tela
//! que precisava saber o que tocava mexia nos campos soltos e era fácil achar
//! um caminho que atualizava um e esquecia o outro. Aqui o estado fica junto e
//! as transições passam por métodos, então "trocou a faixa" também zera a
//! posição — não tem como esquecer.

use crate::model::Track;

#[derive(Default)]
pub struct Playback {
    /// Faixa carregada, mesmo quando pausada. `None` só antes de escolher algo.
    pub track: Option<Track>,
    pub playing: bool,
    /// Posição em segundos, avançada pelo relógio da UI.
    pub position: f64,
}

impl Playback {
    /// Faixa escolhida para tocar: assume a nova, volta ao começo e toca.
    pub fn start(&mut self, track: Option<Track>) {
        self.track = track;
        self.position = 0.0;
        self.playing = true;
    }

    /// Troca a faixa mantendo o play/pause (usado ao navegar a fila pausado).
    pub fn switch(&mut self, track: Option<Track>) {
        self.track = track;
        self.position = 0.0;
    }

    /// Pausa/retoma. Sem faixa carregada não há o que alternar.
    pub fn toggle(&mut self) {
        if self.track.is_some() {
            self.playing = !self.playing;
        }
    }

    /// Retoma sem mexer na posição.
    pub fn resume(&mut self) {
        if self.track.is_some() {
            self.playing = true;
        }
    }

    /// Fim da fila: pausa e volta ao início.
    pub fn stop(&mut self) {
        self.playing = false;
        self.position = 0.0;
    }

    /// Mesma faixa recarregada do zero.
    pub fn replay(&mut self) {
        self.position = 0.0;
        self.playing = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faixa(id: &str) -> Track {
        let mut track = Track::demo().remove(0);
        track.id = id.to_string();
        track
    }

    #[test]
    fn start_assume_a_faixa_zera_a_posicao_e_toca() {
        let mut p = Playback::default();
        p.position = 42.0;
        p.start(Some(faixa("a")));
        assert_eq!(p.track.as_ref().unwrap().id, "a");
        assert_eq!(p.position, 0.0);
        assert!(p.playing);
    }

    #[test]
    fn switch_mantem_pausado() {
        let mut p = Playback::default();
        p.start(Some(faixa("a")));
        p.toggle();
        p.switch(Some(faixa("b")));
        assert_eq!(p.track.as_ref().unwrap().id, "b");
        assert_eq!(p.position, 0.0);
        assert!(!p.playing, "navegar a fila pausado não pode começar a tocar");
    }

    #[test]
    fn toggle_sem_faixa_nao_liga_o_player() {
        let mut p = Playback::default();
        p.toggle();
        assert!(!p.playing);
    }

    #[test]
    fn stop_pausa_e_volta_ao_comeco() {
        let mut p = Playback::default();
        p.start(Some(faixa("a")));
        p.position = 30.0;
        p.stop();
        assert!(!p.playing);
        assert_eq!(p.position, 0.0);
    }
}
