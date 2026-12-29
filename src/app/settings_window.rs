//! Janela de ajustes: estrutura e abas Biblioteca/Áudio.

use crate::i18n::tr;
use crate::model::{AudioEffect, AudioQuality};
use super::*;

impl VelqorApp {

    // ---------------------------------------------------------------------
    // settings
    // ---------------------------------------------------------------------

    pub(super) fn draw_settings(&mut self, ui: &mut Ui, theme: &Theme) {
        let frame = egui::Frame::NONE
            .fill(theme.panel)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(14.0)
            .inner_margin(0.0);
        let mut close = false;
        let mut save = false;
        let mut reset = false;
        let mut scan = false;
        let mut add_folder = false;
        let mut remove_dir: Option<usize> = None;
        let shell_theme = *theme;
        let mut new_tab: Option<Tab> = None;

        let modal_id = ui.scope_id().with("settings-modal");
        let response = egui::Modal::new(modal_id)
            .frame(frame)
            .backdrop_color(theme.overlay)
            .show(ui.ctx(), |ui| {
                let width = 788.0;
                // Altura segue a janela do app (antes era fixa em 700 e estourava).
                let height = (ui.ctx().content_rect().height() - 60.0).clamp(500.0, 620.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                let p = ui.painter().clone();
                let p = &p;

                let sidebar =
                    Rect::from_min_max(rect.min, Pos2::new(rect.left() + 202.0, rect.bottom()));
                p.rect_filled(sidebar, CornerRadius::same(14), shell_theme.panel);
                p.vline(
                    sidebar.right(),
                    sidebar.y_range(),
                    Stroke::new(1.0, shell_theme.border_soft),
                );

                text(
                    p,
                    Pos2::new(rect.left() + 24.0, rect.top() + 24.0),
                    tr("Ajustes"),
                    17.0,
                    Weight::Bold,
                    shell_theme.text,
                );

                let tabs = [
                    (Tab::Appearance, tr("Aparência"), Icon::Gear),
                    (Tab::Library, tr("Biblioteca"), Icon::Folder),
                    (Tab::Equalizer, tr("Equalizador"), Icon::Equalizer),
                    (Tab::Audio, tr("Áudio"), Icon::Volume),
                    (Tab::Visualizer, tr("Visualizador"), Icon::Visualizer),
                    (Tab::Discord, tr("Discord"), Icon::Discord),
                    (Tab::Cache, tr("Cache"), Icon::Offline),
                    (Tab::Shortcuts, tr("Atalhos"), Icon::Keyboard),
                    (Tab::Language, tr("Idioma"), Icon::Globe),
                ];
                let mut ty = rect.top() + 70.0;
                for (tab, label, ic) in tabs {
                    let tab_rect = Rect::from_min_size(
                        Pos2::new(rect.left() + 14.0, ty),
                        Vec2::new(174.0, 38.0),
                    );
                    let active = self.tab == tab;
                    let id = ui.scope_id().with(("settings-tab", label));
                    let resp = ui
                        .interact(tab_rect, id, Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if active {
                        p.rect_filled(tab_rect, CornerRadius::same(8), shell_theme.accent_soft);
                    } else if resp.hovered() {
                        p.rect_filled(
                            tab_rect,
                            CornerRadius::same(8),
                            Color32::from_white_alpha(6),
                        );
                    }
                    icon(
                        p,
                        Pos2::new(tab_rect.left() + 22.0, tab_rect.center().y),
                        15.0,
                        ic,
                        if active {
                            shell_theme.accent
                        } else {
                            shell_theme.text_dim
                        },
                        1.6,
                    );
                    text(
                        p,
                        Pos2::new(tab_rect.left() + 42.0, tab_rect.center().y - 8.0),
                        label,
                        12.0,
                        if active {
                            Weight::Medium
                        } else {
                            Weight::Regular
                        },
                        if active {
                            shell_theme.accent
                        } else {
                            shell_theme.text_dim
                        },
                    );
                    if resp.clicked() {
                        new_tab = Some(tab);
                    }
                    ty += 44.0;
                }

                let content =
                    Rect::from_min_max(Pos2::new(sidebar.right() + 1.0, rect.top()), rect.max);
                let close_rect = Rect::from_center_size(
                    Pos2::new(content.right() - 30.0, content.top() + 32.0),
                    Vec2::splat(30.0),
                );
                if icon_button(
                    ui,
                    close_rect,
                    Icon::Close,
                    14.0,
                    shell_theme.text_dim,
                    false,
                    &shell_theme,
                )
                .clicked()
                {
                    close = true;
                }

                let cx = content.left() + 28.0;
                let cy = content.top() + 26.0;
                let (title, subtitle) = match self.tab {
                    Tab::Appearance => (tr("Aparência"), tr("Cores e identidade visual do player")),
                    Tab::Library => (tr("Biblioteca"), tr("Pastas e fontes da sua música")),
                    Tab::Equalizer => (tr("Equalizador"), tr("Ajuste fino do som e volume")),
                    Tab::Audio => (tr("Áudio"), tr("Saída e volume do player")),
                    Tab::Visualizer => (
                        tr("Visualizador"),
                        tr("Barras, onda e taxa de quadros do player"),
                    ),
                    Tab::Discord => (tr("Discord"), tr("Rich Presence: o que você está ouvindo")),
                    Tab::Cache => (tr("Cache"), tr("Músicas guardadas para ouvir offline")),
                    Tab::Shortcuts => (tr("Atalhos"), tr("Controles rápidos do Velqor")),
                    Tab::Language => (tr("Idioma"), tr("Idioma da interface")),
                };
                text(
                    p,
                    Pos2::new(cx, cy),
                    title,
                    20.0,
                    Weight::Bold,
                    shell_theme.text,
                );
                text(
                    p,
                    Pos2::new(cx, cy + 28.0),
                    subtitle,
                    10.5,
                    Weight::Regular,
                    shell_theme.text_faint,
                );

                let body = Rect::from_min_max(
                    Pos2::new(cx, cy + 58.0),
                    Pos2::new(content.right() - 28.0, content.bottom() - 76.0),
                );

                match self.tab {
                    Tab::Appearance => {
                        // Conteúdo mais alto que a janela: rola dentro do corpo.
                        let mut appearance_reset = false;
                        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("appearance-scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let cw = body.width() - 14.0;
                                    let (content_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(cw, super::appearance::appearance_height(cw)),
                                        Sense::hover(),
                                    );
                                    appearance_reset =
                                        self.draw_appearance(ui, content_rect, &shell_theme);
                                });
                        });
                        if appearance_reset {
                            reset = true;
                        }
                    }
                    Tab::Library => {
                        let (s, a, r) = self.draw_library_tab(ui, body, &shell_theme);
                        scan |= s;
                        add_folder |= a;
                        if let Some(i) = r {
                            remove_dir = Some(i);
                        }
                    }
                    Tab::Equalizer => {
                        if crate::eq::draw_tab(ui, body, &shell_theme, &mut self.draft) {
                            if let Some(a) = &self.audio {
                                // Aplica o efeito especial (bass boost usa curva dedicada).
                                let eq_gains = if self.draft.audio_effect == AudioEffect::BassBoost {
                                    crate::eq::BASS_BOOST_GAINS
                                } else {
                                    self.draft.eq_gains
                                };
                                a.set_eq(
                                    self.draft.eq_enabled,
                                    eq_gains,
                                    self.draft.normalize,
                                );
                                // Aplica o efeito especial (velocidade + reverb).
                                let (speed, reverb) = match self.draft.audio_effect {
                                    AudioEffect::None => (1.0, false),
                                    AudioEffect::BassBoost => (1.0, false),
                                    AudioEffect::Slowed => (0.8, false),
                                    AudioEffect::Reverb => (1.0, true),
                                    AudioEffect::SlowedReverb => (0.8, true),
                                };
                                a.set_speed(speed);
                                let rp = if reverb {
                                    crate::dsp::ReverbParams::preset_heavy()
                                } else {
                                    crate::dsp::ReverbParams::default()
                                };
                                a.set_reverb(rp.enabled, rp.room_size, rp.damp, rp.mix, rp.wet_level);
                            }
                        }
                    }
                    Tab::Audio => self.draw_audio_tab(ui, body, &shell_theme),
                    Tab::Visualizer => self.draw_visualizer_tab(ui, body, &shell_theme),
                    Tab::Discord => self.draw_discord_tab(ui, body, &shell_theme),
                    Tab::Cache => self.draw_cache_tab(ui, body, &shell_theme),
                    Tab::Shortcuts => settings::draw_shortcuts(ui, body, &shell_theme),
                    Tab::Language => self.draw_language_tab(ui, body, &shell_theme),
                }

                // footer
                let footer_y = content.bottom() - 58.0;
                p.hline(
                    content.left()..=content.right(),
                    footer_y,
                    Stroke::new(1.0, shell_theme.border_soft),
                );
                let reset_rect =
                    Rect::from_min_size(Pos2::new(cx, footer_y + 12.0), Vec2::new(180.0, 32.0));
                let reset_resp = ui
                    .interact(
                        reset_rect,
                        ui.scope_id().with("reset-theme"),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if reset_resp.hovered() {
                    p.rect_filled(
                        reset_rect,
                        CornerRadius::same(8),
                        Color32::from_white_alpha(6),
                    );
                }
                icon(
                    p,
                    Pos2::new(reset_rect.left() + 12.0, reset_rect.center().y),
                    13.0,
                    Icon::Reset,
                    shell_theme.text_dim,
                    1.4,
                );
                text(
                    p,
                    Pos2::new(reset_rect.left() + 26.0, reset_rect.center().y - 7.5),
                    tr("Restaurar padrão"),
                    10.5,
                    Weight::Regular,
                    shell_theme.text_dim,
                );
                if reset_resp.clicked() {
                    reset = true;
                }

                let save_rect = Rect::from_min_size(
                    Pos2::new(content.right() - 28.0 - 92.0, footer_y + 12.0),
                    Vec2::new(92.0, 32.0),
                );
                if button(ui, save_rect, tr("Salvar"), ButtonKind::Primary, &shell_theme).clicked() {
                    save = true;
                }
                let cancel_rect = Rect::from_min_size(
                    Pos2::new(save_rect.left() - 10.0 - 92.0, footer_y + 12.0),
                    Vec2::new(92.0, 32.0),
                );
                if button(
                    ui,
                    cancel_rect,
                    tr("Cancelar"),
                    ButtonKind::Outline,
                    &shell_theme,
                )
                .clicked()
                {
                    close = true;
                }
            });

        if response.should_close() {
            close = true;
        }
        if let Some(tab) = new_tab {
            self.tab = tab;
        }
        if reset {
            self.draft.accent = DEFAULT_ACCENT;
            self.draft.background = DEFAULT_BACKGROUND;
            self.draft.glass = false;
            self.draft.glass_opacity = DEFAULT_GLASS_OPACITY;
            self.draft.dynamic_colors = true;
            self.draft.logo_color = None;
            self.accent_hex = hex(DEFAULT_ACCENT);
            self.bg_hex = hex(DEFAULT_BACKGROUND);
            self.set_status(tr("Tema padrão restaurado"));
        }
        if scan {
            self.settings.scan_dirs = self.draft.scan_dirs.clone();
            save_settings(&self.settings);
            self.reload_library();
            self.refresh_counts();
            self.set_status(tr("Biblioteca reescaneada"));
        }
        if add_folder {
            self.add_folder_focus = true;
        }
        if let Some(i) = remove_dir {
            if i < self.draft.scan_dirs.len() {
                self.draft.scan_dirs.remove(i);
                self.refresh_counts();
                self.set_status(tr("Pasta removida"));
            }
        }
        if save {
            self.close_settings(true);
        } else if close {
            self.close_settings(false);
        }
    }

    pub(super) fn draw_library_tab(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        theme: &Theme,
    ) -> (bool, bool, Option<usize>) {
        let mut scan = false;
        let mut add = false;
        let mut remove = None;
        let folder_input_id = ui.scope_id().with("add-folder-input");
        let p = ui.painter().clone();
        let p = &p;
        let w = body.width();

        text(
            p,
            Pos2::new(body.left(), body.top() + 2.0),
            tr("Pastas de música"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );

        let add_w = 138.0;
        let scan_w = 96.0;
        let add_rect = Rect::from_min_size(
            Pos2::new(body.right() - add_w, body.top() - 4.0),
            Vec2::new(add_w, 30.0),
        );
        if button(
            ui,
            add_rect,
            tr("+ Adicionar pasta"),
            ButtonKind::Primary,
            theme,
        )
        .clicked()
        {
            add = true;
        }
        let scan_rect = Rect::from_min_size(
            Pos2::new(add_rect.left() - 8.0 - scan_w, body.top() - 4.0),
            Vec2::new(scan_w, 30.0),
        );
        let scan_resp = ui
            .interact(
                scan_rect,
                ui.scope_id().with("scan-library"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if scan_resp.hovered() {
            p.rect_filled(scan_rect, CornerRadius::same(8), theme.panel_hi);
        }
        p.rect_stroke(
            scan_rect,
            CornerRadius::same(8),
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );
        icon(
            p,
            Pos2::new(scan_rect.left() + 18.0, scan_rect.center().y),
            12.0,
            Icon::Rescan,
            theme.text_dim,
            1.4,
        );
        text(
            p,
            Pos2::new(scan_rect.left() + 32.0, scan_rect.center().y - 6.5),
            tr("Escanear"),
            10.5,
            Weight::Medium,
            theme.text,
        );
        if scan_resp.clicked() {
            scan = true;
        }

        let start_y = body.top() + 28.0;
        let card_h = 50.0;
        let max_cards = 3;
        for i in 0..self.draft.scan_dirs.len().min(max_cards) {
            let dir = self.draft.scan_dirs[i].clone();
            let card = Rect::from_min_size(
                Pos2::new(body.left(), start_y + i as f32 * (card_h + 8.0)),
                Vec2::new(w, card_h),
            );
            p.rect(
                card,
                CornerRadius::same(8),
                theme.panel_hi,
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            icon(
                p,
                Pos2::new(card.left() + 24.0, card.center().y),
                16.0,
                Icon::Folder,
                theme.accent,
                1.5,
            );
            let name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(tr("Pasta"))
                .to_string();
            let display_path = dir.to_string_lossy().replace(
                &*dirs::home_dir().unwrap_or_default().to_string_lossy(),
                "~",
            );
            text(
                p,
                Pos2::new(card.left() + 46.0, card.top() + 11.0),
                fit(p, &name, card.width() - 210.0, 11.5, Weight::Medium),
                11.5,
                Weight::Medium,
                theme.text,
            );
            text(
                p,
                Pos2::new(card.left() + 46.0, card.top() + 28.0),
                fit(p, &display_path, card.width() - 210.0, 9.5, Weight::Regular),
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
            let count = self.folder_counts.get(i).copied().unwrap_or(0);
            text_right(
                p,
                Pos2::new(card.right() - 52.0, card.center().y - 6.0),
                crate::tr_fmt!("{count} faixas", "{count} tracks", "{count} pistas"),
                9.5,
                Weight::Regular,
                theme.text_dim,
            );
            let trash = Rect::from_center_size(
                Pos2::new(card.right() - 24.0, card.center().y),
                Vec2::splat(26.0),
            );
            if icon_button(ui, trash, Icon::Trash, 12.0, theme.text_faint, false, theme).clicked() {
                remove = Some(i);
            }
        }

        let drop_y =
            start_y + (self.draft.scan_dirs.len().min(max_cards)) as f32 * (card_h + 8.0) + 8.0;
        let drop_h = (body.bottom() - drop_y).clamp(56.0, 92.0);
        let drop = Rect::from_min_size(Pos2::new(body.left(), drop_y), Vec2::new(w, drop_h));
        p.rect(
            drop,
            CornerRadius::same(8),
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme.border),
            StrokeKind::Inside,
        );
        icon(
            p,
            Pos2::new(drop.left() + w * 0.5, drop.top() + 24.0),
            16.0,
            Icon::Folder,
            theme.text_faint,
            1.5,
        );
        text_center(
            p,
            Pos2::new(drop.center().x, drop.top() + 44.0),
            tr("Arraste uma pasta aqui ou cole o caminho"),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
        let input = Rect::from_min_size(
            Pos2::new(drop.left() + 16.0, drop.bottom() - 34.0),
            Vec2::new(drop.width() - 32.0, 24.0),
        );
        if !self.add_folder_focus && self.add_folder.is_empty() {
            p.rect(
                input,
                CornerRadius::same(6),
                theme.panel,
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            let edit = egui::TextEdit::singleline(&mut self.add_folder)
                .id(folder_input_id)
                .hint_text("/caminho/para/sua/musica")
                .font(font(10.0, Weight::Regular))
                .text_color(theme.text)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(8, 4))
                .min_size(Vec2::new(0.0, input.height()))
                .align(egui::Align2::LEFT_CENTER);
            let resp = ui.put(input, edit);
            if resp.clicked() {
                self.add_folder_focus = true;
            }
        } else {
            p.rect(
                input,
                CornerRadius::same(6),
                theme.panel,
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            let edit = egui::TextEdit::singleline(&mut self.add_folder)
                .id(folder_input_id)
                .hint_text("/caminho/para/sua/musica")
                .font(font(10.0, Weight::Regular))
                .text_color(theme.text)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(8, 4))
                .min_size(Vec2::new(0.0, input.height()))
                .align(egui::Align2::LEFT_CENTER);
            let resp = ui.put(input, edit);
            if self.add_folder_focus {
                resp.request_focus();
                self.add_folder_focus = false;
            }
            if resp.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !self.add_folder.trim().is_empty()
            {
                self.add_folder_path(&self.add_folder.clone());
                self.refresh_counts();
            }
        }
        if drop.bottom() + 28.0 < body.bottom() {
            text(
                p,
                Pos2::new(body.left(), drop.bottom() + 16.0),
                tr("As pastas são aplicadas ao clicar em Salvar. Você também pode arrastar uma pasta para a janela."),
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
            text(
                p,
                Pos2::new(body.left(), drop.bottom() + 36.0),
                tr("Formatos suportados: MP3, FLAC, WAV, OGG, M4A, AAC e OPUS."),
                9.5,
                Weight::Regular,
                theme.text_faint,
            );
        }
        (scan, add, remove)
    }

    pub(super) fn draw_audio_tab(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        let p = ui.painter().clone();
        let p = &p;
        let w = body.width();
        text(
            p,
            Pos2::new(body.left(), body.top()),
            tr("Saída"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let card = Rect::from_min_size(
            Pos2::new(body.left(), body.top() + 22.0),
            Vec2::new(w, 64.0),
        );
        p.rect(
            card,
            CornerRadius::same(8),
            theme.panel_hi,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        icon(
            p,
            Pos2::new(card.left() + 28.0, card.center().y),
            18.0,
            Icon::Volume,
            theme.accent,
            1.6,
        );
        text(
            p,
            Pos2::new(card.left() + 54.0, card.top() + 15.0),
            tr("Saída padrão do sistema"),
            11.5,
            Weight::Medium,
            theme.text,
        );
        text(
            p,
            Pos2::new(card.left() + 54.0, card.top() + 36.0),
            tr("Velqor usa o dispositivo padrão do seu sistema"),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );

        let vy = body.top() + 116.0;
        text(
            p,
            Pos2::new(body.left(), vy),
            tr("Volume do player"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        text_right(
            p,
            Pos2::new(body.right(), vy),
            format!("{:.0}%", self.volume * 100.0),
            10.5,
            Weight::Medium,
            theme.accent,
        );
        let bar = Rect::from_min_size(Pos2::new(body.left(), vy + 26.0), Vec2::new(w, 4.0));
        p.rect_filled(bar, CornerRadius::same(2), theme.panel_hi);
        let fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * self.volume, 4.0));
        p.rect_filled(fill, CornerRadius::same(2), theme.accent);
        p.circle_filled(
            Pos2::new(bar.left() + bar.width() * self.volume, bar.center().y),
            6.0,
            theme.text,
        );
        let resp = ui.interact(
            bar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("settings-volume"),
            Sense::click_and_drag(),
        );
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let v = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                self.set_volume(v);
            }
        }

        // Qualidade do áudio do YouTube Music (afeta o consumo de banda).
        let qy = vy + 62.0;
        text(
            p,
            Pos2::new(body.left(), qy),
            tr("Qualidade do áudio"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let qualities = [
            (AudioQuality::Low, tr("Baixa")),
            (AudioQuality::Medium, tr("Média")),
            (AudioQuality::High, tr("Alta")),
        ];
        let mut qx = body.left();
        for (quality, label) in qualities {
            let label_w = p
                .layout_no_wrap(label.to_string(), ui::font(9.0, Weight::Regular), theme.text)
                .size()
                .x
                + 22.0;
            let r = Rect::from_min_size(Pos2::new(qx, qy + 16.0), Vec2::new(label_w, 22.0));
            let active = self.settings.audio_quality == quality;
            let hovered = ui
                .interact(
                    r,
                    ui.scope_id().with(("audio-quality", format!("{:?}", quality))),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .hovered();
            p.rect(
                r,
                CornerRadius::same(6),
                if active {
                    alpha(theme.accent, 40)
                } else if hovered {
                    Color32::from_white_alpha(10)
                } else {
                    theme.panel_hi
                },
                Stroke::new(
                    1.0,
                    if active { alpha(theme.accent, 160) } else { theme.border_soft },
                ),
                StrokeKind::Inside,
            );
            ui::text_center(
                p,
                r.center(),
                label,
                9.0,
                Weight::Medium,
                if active { theme.accent } else { theme.text_dim },
            );
            if hovered && ui.input(|i| i.pointer.any_click()) {
                if self.settings.audio_quality != quality {
                    self.settings.audio_quality = quality;
                }
            }
            qx += label_w + 6.0;
        }
        text(
            p,
            Pos2::new(body.left(), qy + 44.0),
            tr("Afeta o consumo de banda do YouTube Music"),
            9.0,
            Weight::Regular,
            theme.text_faint,
        );

        // Velocidade de reprodução.
        let sy = qy + 62.0;
        text(
            p,
            Pos2::new(body.left(), sy),
            tr("Velocidade de reprodução"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        text_right(
            p,
            Pos2::new(body.right(), sy),
            format!("{:.2}x", self.settings.playback_speed),
            10.5,
            Weight::Medium,
            theme.accent,
        );
        let sbar = Rect::from_min_size(Pos2::new(body.left(), sy + 26.0), Vec2::new(w, 4.0));
        p.rect_filled(sbar, CornerRadius::same(2), theme.panel_hi);
        let sfill = Rect::from_min_size(
            sbar.min,
            Vec2::new(
                sbar.width() * ((self.settings.playback_speed - 0.5) / 1.5),
                4.0,
            ),
        );
        p.rect_filled(sfill, CornerRadius::same(2), theme.accent);
        p.circle_filled(
            Pos2::new(
                sbar.left() + sbar.width() * ((self.settings.playback_speed - 0.5) / 1.5),
                sbar.center().y,
            ),
            6.0,
            theme.text,
        );
        let sresp = ui.interact(
            sbar.expand2(Vec2::new(8.0, 12.0)),
            ui.scope_id().with("settings-speed"),
            Sense::click_and_drag(),
        );
        if sresp.clicked() || sresp.dragged() {
            if let Some(pos) = sresp.interact_pointer_pos() {
                let v = 0.5 + ((pos.x - sbar.left()) / sbar.width()).clamp(0.0, 1.0) * 1.5;
                self.set_playback_speed(v);
            }
        }

        // Timer de sono.
        let ty = sy + 62.0;
        text(
            p,
            Pos2::new(body.left(), ty),
            tr("Timer de sono"),
            10.5,
            Weight::Medium,
            theme.text_dim,
        );
        let status = match self.sleep_deadline {
            Some(d) => {
                let remaining = d.saturating_duration_since(std::time::Instant::now());
                crate::tr_fmt!("{} min restantes", "{} min left", "{} min restantes", remaining.as_secs() / 60 + 1)
            }
            None => tr("Desativado").into(),
        };
        text_right(
            p,
            Pos2::new(body.right(), ty),
            status,
            10.5,
            Weight::Medium,
            if self.sleep_deadline.is_some() {
                theme.accent
            } else {
                theme.text_faint
            },
        );
        let btns = [15u32, 30, 45, 60];
        let mut bx = body.left();
        for mins in btns {
            let r = Rect::from_min_size(Pos2::new(bx, ty + 26.0), Vec2::new(62.0, 26.0));
            let hovered = ui
                .interact(r, ui.scope_id().with(("sleep", mins)), Sense::click())
                .hovered();
            p.rect(
                r,
                CornerRadius::same(6),
                if hovered {
                    Color32::from_white_alpha(8)
                } else {
                    theme.panel_hi
                },
                Stroke::new(1.0, theme.border_soft),
                StrokeKind::Inside,
            );
            text(
                p,
                Pos2::new(r.center().x - 14.0, r.center().y - 7.0),
                format!("{mins} min"),
                9.5,
                Weight::Regular,
                theme.text,
            );
            let resp = ui.interact(r, ui.scope_id().with(("sleepc", mins)), Sense::click());
            if resp.clicked() {
                self.sleep_deadline = Some(
                    std::time::Instant::now() + std::time::Duration::from_secs(mins as u64 * 60),
                );
            }
            bx += 68.0;
        }
        // botão cancelar
        let cancel = Rect::from_min_size(Pos2::new(bx, ty + 26.0), Vec2::new(72.0, 26.0));
        let resp = ui.interact(cancel, ui.scope_id().with("sleep-cancel"), Sense::click());
        p.rect(
            cancel,
            CornerRadius::same(6),
            if resp.hovered() {
                Color32::from_white_alpha(8)
            } else {
                theme.panel_hi
            },
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text(
            p,
            Pos2::new(cancel.center().x - 22.0, cancel.center().y - 7.0),
            tr("Cancelar"),
            9.5,
            Weight::Regular,
            theme.text,
        );
        if resp.clicked() {
            self.sleep_deadline = None;
        }

        let note = Rect::from_min_size(Pos2::new(body.left(), ty + 62.0), Vec2::new(w, 54.0));
        p.rect(
            note,
            CornerRadius::same(8),
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme.border_soft),
            StrokeKind::Inside,
        );
        text(
            p,
            Pos2::new(note.left() + 16.0, note.top() + 13.0),
            tr("Dica"),
            9.5,
            Weight::SemiBold,
            theme.accent,
        );
        text(
            p,
            Pos2::new(note.left() + 16.0, note.top() + 30.0),
            tr("Use a roda do mouse sobre o volume para ajustes rápidos."),
            9.5,
            Weight::Regular,
            theme.text_faint,
        );
    }
}
