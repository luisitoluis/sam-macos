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

//! Left dock library panel (`GAMES`).

use super::main_view::UiAction;
use super::theme::Palette;
use super::widgets::{
    LIBRARY_CAPSULE_SIZE, clickable_row, game_capsule, icon_button, section_header, status_dot,
};
use crate::backend::app_lister::{AppModel, AppModelType};
use crate::text::{self, Id, Language};
use eframe::egui;

pub struct LibraryPanelProps<'a> {
    pub apps: &'a [AppModel],
    pub search: &'a mut String,
    pub hide_junk: &'a mut bool,
    pub selected_app_id: Option<u32>,
    pub inflight: u32,
    pub loading_apps: bool,
    pub language: Language,
}

pub fn show(ui: &mut egui::Ui, palette: &Palette, props: LibraryPanelProps<'_>) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let language = props.language;

    // Panel header row.
    ui.horizontal(|ui| {
        section_header(ui, palette, text::t(language, Id::Library));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(
                ui,
                palette,
                props.inflight == 0,
                "↻",
                text::t(language, Id::Refresh),
            )
            .clicked()
            {
                actions.push(UiAction::RefreshApps);
            }
        });
    });

    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(props.search)
            .hint_text(text::t(language, Id::SearchGames))
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(8, 5)),
    );
    ui.add_space(4.0);

    let query = props.search.to_lowercase();
    let visible: Vec<usize> = props
        .apps
        .iter()
        .enumerate()
        .filter(|(_, app)| {
            if *props.hide_junk && matches!(app.app_type, AppModelType::Junk) {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            app.app_name.to_lowercase().contains(&query)
                || app.app_id.to_string().contains(&query)
                || app.developer.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();

    ui.horizontal(|ui| {
        ui.checkbox(props.hide_junk, egui::RichText::new(text::t(language, Id::HideJunk)).size(12.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(text::shown(language, visible.len()))
                    .size(11.5)
                    .color(palette.muted),
            );
        });
    });

    ui.add_space(4.0);
    if props.apps.is_empty() && props.inflight > 0 {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                egui::RichText::new(text::t(language, Id::LoadingLibrary))
                    .size(12.5)
                    .color(palette.muted),
            );
        });
    }

    // Opening a game queues behind a library refresh, so the cached list
    // stays clickable while it runs.
    let idle = props.inflight == u32::from(props.loading_apps);

    egui::ScrollArea::vertical()
        .id_salt("library-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for index in visible {
                let app = &props.apps[index];
                let app_id = app.app_id;
                let selected = props.selected_app_id == Some(app_id);
                let response = clickable_row(
                    ui,
                    egui::Id::unique(("library-row", app_id)),
                    palette,
                    selected,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let dot_color = if selected {
                                palette.primary
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            status_dot(ui, dot_color, 6.0);
                            game_capsule(
                                ui,
                                palette,
                                app.image_url.as_deref(),
                                LIBRARY_CAPSULE_SIZE,
                            );
                            let text_color = if selected {
                                palette.text
                            } else {
                                palette.text.gamma_multiply(0.88)
                            };
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&app.app_name)
                                        .size(12.5)
                                        .color(text_color),
                                )
                                .truncate(),
                            );
                        });
                    },
                );
                if idle && response.clicked() {
                    actions.push(UiAction::Open(app_id));
                }
            }
        });

    actions
}
