//! Settings presentation and preference editing.
use super::*;
use crate::{i18n::Language, model::Hotkey, theme::Theme};

impl MultiMonitorBrightness {
    fn appearance_ui(&mut self, ui: &mut egui::Ui) {
        let previous_language = self.settings.language;
        let previous_theme = self.settings.theme;
        let previous_motion = self.settings.reduced_motion;
        let mut splash_changed = false;
        card(ui, |ui| {
            ui.label(RichText::new(tr(ui, "Appearance")).size(17.0).strong());
            ui.add_space(10.0);
            egui::Grid::new("appearance")
                .spacing([24.0, 10.0])
                .show(ui, |ui| {
                    ui.label(tr(ui, "Language"));
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(self.settings.language.name())
                        .show_ui(ui, |ui| {
                            for language in Language::ALL {
                                ui.selectable_value(
                                    &mut self.settings.language,
                                    language,
                                    language.name(),
                                );
                            }
                        });
                    ui.end_row();
                    ui.label(tr(ui, "Theme"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut self.settings.theme,
                            Theme::Light,
                            tr(ui, "Light"),
                        );
                        ui.selectable_value(&mut self.settings.theme, Theme::Dark, tr(ui, "Dark"));
                    });
                    ui.end_row();
                });
            ui.add_space(8.0);
            ui.checkbox(&mut self.settings.reduced_motion, tr(ui, "Reduce motion"))
                .on_hover_text(tr(
                    ui,
                    "Use immediate transitions instead of slider and selection animations.",
                ));
            splash_changed |= ui
                .checkbox(
                    &mut self.settings.splash_on_launch,
                    tr(ui, "Show splash screen on launch"),
                )
                .changed();
            splash_changed |= ui
                .checkbox(
                    &mut self.settings.splash_from_tray,
                    tr(ui, "Show splash screen when opening from tray"),
                )
                .changed();
            ui.add_space(8.0);
            ui.label(
                RichText::new(tr(ui, "Language and theme changes apply immediately."))
                    .size(11.0)
                    .color(palette(ui).muted),
            );
        });
        if previous_language != self.settings.language {
            self.settings.language.install(ui.ctx());
            if let Some(tray) = &self.tray {
                tray.set_language(self.settings.language);
            }
            ui.ctx().send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Title(format!(
                    "Multi-Monitor Brightness — {}",
                    self.settings.language.text("Preferences")
                )),
            );
            ui.ctx().request_repaint();
        }
        if previous_theme != self.settings.theme {
            self.settings.theme.apply(ui.ctx());
        }
        if previous_motion != self.settings.reduced_motion {
            theme::motion(ui.ctx(), self.settings.reduced_motion);
        }
        if previous_language != self.settings.language
            || previous_theme != self.settings.theme
            || previous_motion != self.settings.reduced_motion
            || splash_changed
        {
            self.dirty();
        }
    }

    pub(super) fn settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(ui, "Settings")).size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(i18n::format(
                        ui,
                        "Version {version}",
                        &[("version", crate::VERSION.into())],
                    ))
                    .size(12.0)
                    .color(palette(ui).muted),
                );
            });
        });
        ui.add_space(18.0);
        self.appearance_ui(ui);
        ui.add_space(12.0);
        self.updates_ui(ui);
        ui.add_space(12.0);
        card(ui, |ui| {
            ui.label(RichText::new(tr(ui, "Application")).size(17.0).strong());
            ui.add_space(10.0);
            let mut enabled = self.startup_status.enabled;
            if ui
                .add_enabled(
                    !self.demo,
                    egui::Checkbox::new(&mut enabled, tr(ui, "Start with Windows")),
                )
                .on_hover_text(tr(ui, "Start quietly in the system tray when you sign in"))
                .changed()
            {
                self.set_startup(enabled);
            }
            ui.label(
                RichText::new(tr(ui, "Starts in the tray when you sign in."))
                    .size(11.0)
                    .color(palette(ui).muted),
            );
            if self.startup_status.enabled && !self.startup_status.uses_current_copy {
                ui.label(
                    RichText::new(tr(ui, "Autostart currently uses another copy of the app."))
                        .size(12.0)
                        .color(palette(ui).muted),
                );
                if ui.button(tr(ui, "Use this executable")).clicked() {
                    self.set_startup(true);
                }
            }
            if let Some(error) = &self.startup_error {
                ui.label(
                    RichText::new(i18n::message(ui, error))
                        .size(12.0)
                        .color(palette(ui).warm),
                );
            }
            ui.add_space(6.0);
            if ui
                .checkbox(
                    &mut self.settings.restore_on_start,
                    tr(
                        ui,
                        "Restore each display's brightness on launch / reconnect",
                    ),
                )
                .changed()
            {
                self.dirty();
            }
            ui.add_space(12.0);
            if let Some(path) = &self.config_path {
                ui.label(
                    RichText::new(tr(ui, "Settings are saved automatically"))
                        .size(12.0)
                        .color(palette(ui).muted),
                );
                ui.label(
                    RichText::new(path.display().to_string())
                        .size(11.0)
                        .color(palette(ui).muted),
                );
            } else if self.demo {
                ui.label(
                    RichText::new(tr(ui, "Demo settings are temporary."))
                        .size(12.0)
                        .color(palette(ui).muted),
                );
            }
            if self.save_blocked {
                ui.label(RichText::new(tr(ui, "Saving is paused to preserve your original settings. Fix or move the settings file and restart.")).color(palette(ui).warm).size(12.0));
            }
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            ui.label(
                RichText::new(tr(ui, "Keyboard shortcuts"))
                    .size(17.0)
                    .strong(),
            );
            ui.add_space(10.0);
            ui.checkbox(
                &mut self.hotkey_draft.enabled,
                tr(ui, "Enable global shortcuts"),
            );
            ui.add_space(10.0);
            hotkey_editor(
                ui,
                tr(ui, "Increase brightness"),
                "key_up",
                &mut self.hotkey_draft.up,
            );
            hotkey_editor(
                ui,
                tr(ui, "Decrease brightness"),
                "key_down",
                &mut self.hotkey_draft.down,
            );
            hotkey_editor(
                ui,
                tr(ui, "Open brightness"),
                "key_show",
                &mut self.hotkey_draft.show,
            );
            ui.add_space(13.0);
            ui.horizontal(|ui| {
                ui.label(tr(ui, "Brightness step"));
                if ui
                    .add(
                        egui::DragValue::new(&mut self.settings.step)
                            .range(1..=25)
                            .suffix("%"),
                    )
                    .changed()
                {
                    self.dirty();
                }
            });
            ui.add_space(13.0);
            if ui
                .add_enabled(
                    !self.shortcuts_pending,
                    egui::Button::new(tr(ui, "Apply shortcuts")),
                )
                .clicked()
            {
                match self.hotkey_draft.validate() {
                    Ok(()) => {
                        self.settings.hotkeys = self.hotkey_draft.clone();
                        self.shortcut_error = None;
                        if let Some(service) = &self.hotkeys {
                            service.configure(&self.settings.hotkeys);
                            self.shortcuts_pending = true;
                        }
                        self.dirty();
                    }
                    Err(error) => self.shortcut_error = Some(error),
                }
            }
            ui.add_space(7.0);
            let (text, color) = if self.demo {
                (
                    tr(ui, "Shortcuts are preview-only in demo mode."),
                    palette(ui).muted,
                )
            } else if let Some(error) = self.shortcut_error.as_deref() {
                (error, palette(ui).warm)
            } else if self.shortcuts_pending {
                (tr(ui, "Registering shortcuts…"), palette(ui).muted)
            } else if self.hotkeys.is_none() {
                (
                    tr(ui, "Shortcut service unavailable. Restart the application."),
                    palette(ui).warm,
                )
            } else if self.settings.hotkeys.enabled {
                (
                    tr(
                        ui,
                        "Shortcuts are active, including while the window is hidden.",
                    ),
                    palette(ui).muted,
                )
            } else {
                (tr(ui, "Global shortcuts are disabled."), palette(ui).muted)
            };
            ui.label(
                RichText::new(i18n::message(ui, text))
                    .size(12.0)
                    .color(color),
            );
        });
        ui.add_space(15.0);
        ui.label(
            RichText::new(tr(ui, "GPLv3 License"))
                .color(palette(ui).muted)
                .size(12.0),
        );
    }
}

impl MultiMonitorBrightness {
    fn updates_ui(&mut self, ui: &mut egui::Ui) {
        if crate::update_panel::show(
            ui,
            &mut self.updates,
            &mut self.settings.check_updates_automatically,
            self.settings.reduced_motion,
        ) {
            self.dirty();
        }
    }
}

fn hotkey_editor(ui: &mut egui::Ui, label: &str, id: &str, key: &mut Hotkey) {
    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            ui.add_sized(
                [126.0, 25.0],
                egui::Label::new(RichText::new(label).size(12.0).color(palette(ui).muted)),
            );
            ui.checkbox(&mut key.ctrl, "Ctrl");
            ui.checkbox(&mut key.alt, "Alt");
            ui.checkbox(&mut key.shift, "Shift");
            egui::ComboBox::from_id_salt("key")
                .width(96.0)
                .selected_text(tr(ui, &key.key))
                .show_ui(ui, |ui| {
                    for name in [
                        "Up",
                        "Down",
                        "Left",
                        "Right",
                        "Page Up",
                        "Page Down",
                        "Home",
                        "End",
                    ] {
                        ui.selectable_value(&mut key.key, name.into(), tr(ui, name));
                    }
                    for n in 1..=11 {
                        let name = format!("F{n}");
                        ui.selectable_value(&mut key.key, name.clone(), name);
                    }
                    for c in ('A'..='Z').chain('0'..='9') {
                        let name = c.to_string();
                        ui.selectable_value(&mut key.key, name.clone(), name);
                    }
                });
        });
    });
}
