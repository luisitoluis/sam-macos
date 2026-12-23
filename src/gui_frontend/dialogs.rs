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

//! Confirmation modals and inline error banners.

use super::main_view::{ConfirmAction, UiAction};
use super::theme::{Palette, channel_gap, mix};
use super::widgets::{RADIUS_LG, RADIUS_SM, danger_button, primary_button, secondary_button};
use crate::text::{self, Id, Language};
use eframe::egui;

/// Renders an inline error banner with the active danger tint.
pub fn problem_banner(ui: &mut egui::Ui, palette: &Palette, message: &str) {
    let message = message.strip_prefix("SAM: ").unwrap_or(message).trim();
    let fill = mix(palette.panel, palette.error, 0.12);
    let accent = if channel_gap(palette.error, fill) > 120 {
        palette.error
    } else {
        palette.text
    };
    let width = ui.available_width().max(0.0);
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, mix(palette.border, accent, 0.6)))
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width((width - 28.0).max(0.0));
            ui.horizontal(|ui| {
                super::widgets::status_dot(ui, accent, 8.0);
                ui.label(egui::RichText::new(message).size(13.0).color(palette.text));
            });
        });
}

/// Modal confirmation dialog for destructive or bulk achievement operations.
pub fn confirm_window(
    ctx: &egui::Context,
    palette: &Palette,
    language: Language,
    confirm: &mut Option<ConfirmAction>,
) -> Option<UiAction> {
    let current = (*confirm)?;
    let mut action = None;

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

    egui::Window::new(text::t(language, Id::Confirm))
        .id(egui::Id::unique("confirm-window"))
        .frame(frame)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.label(
                egui::RichText::new(match current {
                    ConfirmAction::UnlockAll => text::t(language, Id::UnlockPrompt),
                    ConfirmAction::Reset => text::t(language, Id::ResetPrompt),
                })
                .size(13.5)
                .color(palette.text),
            );
            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let confirmed = match current {
                    ConfirmAction::UnlockAll => {
                        primary_button(ui, palette, true, text::t(language, Id::Continue)).clicked()
                    }
                    ConfirmAction::Reset => {
                        danger_button(ui, palette, true, text::t(language, Id::Continue)).clicked()
                    }
                };
                if confirmed {
                    *confirm = None;
                    action = Some(match current {
                        ConfirmAction::UnlockAll => UiAction::UnlockAll,
                        ConfirmAction::Reset => UiAction::Reset,
                    });
                }
                if secondary_button(ui, palette, true, text::t(language, Id::Cancel)).clicked() {
                    *confirm = None;
                }
            });
        });

    action
}
