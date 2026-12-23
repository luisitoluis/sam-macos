// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Paul <abonnementspaul (at) gmail.com>
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

//! Settings window and persistent GUI configuration storage.

use super::theme::{GuiTheme, Palette};
use super::update::UpdateCheck;
use super::widgets::{RADIUS_LG, picker_button, secondary_button, section_header};
use crate::text::{self, Id, Language};
use eframe::egui;
use std::path::PathBuf;

#[derive(serde::Serialize, serde::Deserialize)]
struct GuiSettings {
    theme: String,
    language: String,
}

fn gui_settings_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let dir = PathBuf::from(home).join("Library/Application Support/Sam");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("gui-settings.json"))
}

pub fn load_settings() -> (Option<GuiTheme>, Option<Language>) {
    let Some(path) = gui_settings_path() else {
        return (None, None);
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (None, None);
    };
    let Ok(saved) = serde_json::from_str::<GuiSettings>(&raw) else {
        return (None, None);
    };
    (
        GuiTheme::from_name(&saved.theme),
        Language::from_code(&saved.language),
    )
}

pub fn store_settings(theme: GuiTheme, language: Language) {
    let Some(path) = gui_settings_path() else {
        return;
    };
    let saved = GuiSettings {
        theme: theme.name().to_owned(),
        language: language.code().to_owned(),
    };
    if let Ok(raw) = serde_json::to_string(&saved) {
        let _ = std::fs::write(path, raw);
    }
}

pub struct SettingsState<'a> {
    pub open: &'a mut bool,
    pub theme: &'a mut GuiTheme,
    pub theme_query: &'a mut String,
    pub language: &'a mut Language,
    pub update_check: UpdateCheck,
}

/// Shows the settings modal and returns `true` when the user requests an update check.
pub fn show(ctx: &egui::Context, palette: &Palette, state: SettingsState<'_>) -> bool {
    let mut check_updates = false;
    let mut open = *state.open;
    let language = *state.language;
    let update_status = state.update_check.label(language);

    let frame = egui::Frame::new()
        .fill(palette.popover)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(RADIUS_LG)
        .inner_margin(egui::Margin::same(18))
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: egui::Color32::from_black_alpha(110),
        });

    egui::Window::new(text::t(language, Id::Settings))
        .id(egui::Id::unique("settings-window"))
        .open(&mut open)
        .frame(frame)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(300.0);
            let picker_width = ui.available_width().max(220.0);
            let picker_height = 30.0;

            section_header(ui, palette, text::t(language, Id::Appearance));
            ui.add_space(4.0);
            let theme_popup = egui::Id::unique("settings-themes");
            let theme_button = picker_button(
                ui,
                palette,
                theme_popup,
                picker_width,
                picker_height,
                state.theme.name(),
            );
            egui::Popup::menu(&theme_button)
                .id(theme_popup)
                .align(egui::RectAlign::BOTTOM_START)
                .align_alternatives(&[])
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .width(picker_width)
                .show(|ui| {
                    ui.set_max_width(picker_width);
                    ui.add(
                        egui::TextEdit::singleline(state.theme_query)
                            .hint_text(text::t(language, Id::Search))
                            .desired_width(picker_width),
                    );
                    let query = state.theme_query.to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("appearance-themes")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            ui.set_max_width(picker_width);
                            for option in GuiTheme::ALL {
                                if !query.is_empty() && !option.name().contains(&query) {
                                    continue;
                                }
                                if ui
                                    .selectable_label(option == *state.theme, option.name())
                                    .clicked()
                                {
                                    *state.theme = option;
                                    egui::Popup::close_id(ui.ctx(), theme_popup);
                                }
                            }
                        });
                });

            ui.add_space(14.0);
            section_header(ui, palette, text::t(language, Id::Language));
            ui.add_space(4.0);
            let language_popup = egui::Id::unique("settings-language");
            let language_button = picker_button(
                ui,
                palette,
                language_popup,
                picker_width,
                picker_height,
                language.native_name(),
            );
            egui::Popup::menu(&language_button)
                .id(language_popup)
                .align(egui::RectAlign::BOTTOM_START)
                .align_alternatives(&[])
                .width(picker_width)
                .show(|ui| {
                    ui.set_max_width(picker_width);
                    egui::ScrollArea::vertical()
                        .id_salt("settings-languages")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            ui.set_max_width(picker_width);
                            for option in Language::ALL {
                                if ui
                                    .selectable_value(
                                        state.language,
                                        option,
                                        option.native_name(),
                                    )
                                    .clicked()
                                {
                                    egui::Popup::close_id(ui.ctx(), language_popup);
                                }
                            }
                        });
                });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, palette, true, text::t(language, Id::CheckUpdates)).clicked()
                {
                    check_updates = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(update_status)
                            .size(12.0)
                            .color(palette.muted),
                    );
                });
            });
        });

    *state.open = open;
    check_updates
}
