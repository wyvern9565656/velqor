//! Tela de conexão com a conta do YouTube Music.

use crate::i18n::tr;
use super::*;

impl VelqorApp {

    pub(super) fn draw_connect(&mut self, ui: &mut Ui, screen: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        p.rect_filled(screen, crate::ui::cr(0), theme.overlay);
        let modal = Rect::from_center_size(screen.center(), Vec2::new(590.0, 416.0));
        p.rect(
            modal,
            crate::ui::cr(14),
            theme.panel,
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );
        p.rect_filled(
            Rect::from_min_size(modal.min, Vec2::new(modal.width(), 74.0)),
            CornerRadius {
                nw: 14,
                ne: 14,
                sw: 0,
                se: 0,
            },
            mix(theme.panel, theme.accent, 0.05),
        );
        icon(
            p,
            Pos2::new(modal.left() + 32.0, modal.top() + 34.0),
            22.0,
            Icon::Youtube,
            theme.accent,
            1.6,
        );
        text(
            p,
            Pos2::new(modal.left() + 54.0, modal.top() + 20.0),
            tr("Conectar YouTube Music"),
            18.0,
            Weight::SemiBold,
            theme.text,
        );
        text(
            p,
            Pos2::new(modal.left() + 54.0, modal.top() + 44.0),
            tr("Login com Google em janela segura; a sessão fica persistente para refresh."),
            10.5,
            Weight::Regular,
            theme.text_faint,
        );
        let close = Rect::from_min_size(
            Pos2::new(modal.right() - 42.0, modal.top() + 16.0),
            Vec2::splat(28.0),
        );
        if icon_button(ui, close, Icon::Close, 13.0, theme.text_dim, false, theme).clicked() {
            self.connect_open = false;
        }

        let body = modal.shrink2(Vec2::new(28.0, 0.0));
        let mut y = modal.top() + 94.0;
        text(
            p,
            Pos2::new(body.left(), y),
            tr("1. Faça login em music.youtube.com no navegador."),
            11.0,
            Weight::Medium,
            theme.text,
        );
        y += 19.0;
        text(
            p,
            Pos2::new(body.left(), y),
            tr("2. Importe a sessão ou cole o cabeçalho Cookie / cookies.txt."),
            11.0,
            Weight::Medium,
            theme.text,
        );
        y += 24.0;

        let google_rect = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(190.0, 34.0));
        let google_label = if self.login_pending {
            tr("Abrindo login…")
        } else {
            tr("Conectar com Google")
        };
        if button(ui, google_rect, google_label, ButtonKind::Primary, theme).clicked()
            && !self.login_pending
        {
            self.start_google_login();
        }
        text(
            p,
            Pos2::new(google_rect.right() + 12.0, google_rect.center().y - 7.0),
            tr("Abre uma janela segura de login do Google"),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        y += 44.0;

        let auto_rect = Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(190.0, 32.0));
        if button(
            ui,
            auto_rect,
            tr("Importar do navegador"),
            ButtonKind::Outline,
            theme,
        )
        .clicked()
            && self.browser_cookie_rx.is_none()
        {
            // Ler os cookies de vários navegadores (SQLite, chaves do keyring)
            // podia levar segundos; acontece fora da thread da interface.
            let (tx, rx) = channel();
            self.browser_cookie_rx = Some(rx);
            self.cookie_auto_msg = Some(tr("Lendo cookies do navegador…").into());
            std::thread::spawn(move || {
                let started = std::time::Instant::now();
                let result = ytmusic::import_browser_cookies();
                crate::log_info!(
                    "importação de cookies do navegador terminou em {} ms (ok: {})",
                    started.elapsed().as_millis(),
                    result.is_ok()
                );
                let _ = tx.send(result);
            });
        }
        text(
            p,
            Pos2::new(auto_rect.right() + 12.0, auto_rect.center().y - 7.0),
            tr("Brave, Chrome, Chromium ou Firefox"),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        y += 44.0;

        let edit_rect =
            Rect::from_min_size(Pos2::new(body.left(), y), Vec2::new(body.width(), 116.0));
        p.rect(
            edit_rect,
            crate::ui::cr(8),
            mix(theme.bg, [0, 0, 0], 0.12),
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        if self.cookie_input.is_empty() {
            text(
                p,
                Pos2::new(edit_rect.left() + 12.0, edit_rect.top() + 10.0),
                tr("Cole aqui: SID=...; HSID=...; SSID=...  ou o arquivo cookies.txt"),
                10.0,
                Weight::Regular,
                theme.text_faint,
            );
        }
        let edit = egui::TextEdit::multiline(&mut self.cookie_input)
            .font(font(10.5, Weight::Regular))
            .text_color(theme.text)
            .desired_width(edit_rect.width() - 20.0)
            .desired_rows(5)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(10, 8));
        ui.put(edit_rect.shrink(1.0), edit);
        y += 126.0;

        if let Some(message) = &self.cookie_auto_msg {
            text(
                p,
                Pos2::new(body.left(), y),
                fit(p, message, body.width(), 10.0, Weight::Regular),
                10.0,
                Weight::Regular,
                theme.accent,
            );
            y += 18.0;
        }
        if let Some(err) = &self.yt_error {
            text(
                p,
                Pos2::new(body.left(), y),
                fit(p, err, body.width(), 10.0, Weight::Regular),
                10.0,
                Weight::Regular,
                Color32::from_rgb(240, 145, 145),
            );
        }

        let footer_y = modal.bottom() - 54.0;
        let cancel = Rect::from_min_size(Pos2::new(body.left(), footer_y), Vec2::new(92.0, 34.0));
        if button(ui, cancel, tr("Cancelar"), ButtonKind::Outline, theme).clicked() {
            self.connect_open = false;
        }
        let connect = Rect::from_min_size(
            Pos2::new(body.right() - 126.0, footer_y),
            Vec2::new(126.0, 34.0),
        );
        if button(ui, connect, tr("Conectar"), ButtonKind::Primary, theme).clicked() {
            if self.cookie_input.trim().is_empty() {
                self.yt_error = Some(tr("Cole os cookies ou importe do navegador.").into());
            } else {
                self.yt_error = None;
                self.yt_loading = true;
                self.yt.send(YtCommand::Connect(self.cookie_input.clone()));
            }
        }
        if self.yt_connected == Some(true) {
            let disconnect = Rect::from_min_size(
                Pos2::new(cancel.right() + 8.0, footer_y),
                Vec2::new(118.0, 34.0),
            );
            if button(ui, disconnect, tr("Desconectar"), ButtonKind::Outline, theme).clicked() {
                self.yt.send(YtCommand::Disconnect);
                self.yt_connected = Some(false);
                self.tracks.clear();
                self.home_tracks.clear();
                super::lifecycle::save_home(&[]);
                self.liked_tracks.clear();
                self.remote_history.clear();
                self.refresh_history();
                self.search_tracks.clear();
                self.set_status(tr("YouTube Music desconectado"));
            }
        }
    }
}
