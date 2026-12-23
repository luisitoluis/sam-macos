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

//! Central stage view displaying the empty state or the selected game's
//! header card, progress bar, achievements list, and stats editor.

use super::main_view::{GameTab, GameView, UiAction};
use super::theme::{Palette, mix};
use super::widgets::{
    HEADER_CAPSULE_SIZE, achievement_icon, badge, card_frame, completion_ratio, danger_button,
    game_capsule, icon_button, primary_button, progress_bar, secondary_button, segment,
    segment_group, stage_card_frame, status_dot,
};
use crate::backend::app_lister::AppModelType;
use crate::backend::stat_definitions::StatInfo;
use crate::text::{self, Id, Language};
use eframe::egui;

/// Centered placeholder stage shown when no game is selected.
pub fn show_empty(ui: &mut egui::Ui, palette: &Palette, language: Language, app_count: usize) {
    ui.vertical_centered(|ui| {
        let top_pad = ((ui.available_height() - 140.0) * 0.42).max(40.0);
        ui.add_space(top_pad);
        ui.horizontal(|ui| {
            let total_width = ui.available_width();
            ui.add_space(((total_width - 120.0) * 0.5).max(0.0));
            status_dot(ui, palette.primary, 10.0);
            ui.label(
                egui::RichText::new("Sam")
                    .size(32.0)
                    .strong()
                    .color(palette.text),
            );
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(text::t(language, Id::SelectGame))
                .size(14.0)
                .color(palette.muted),
        );
        if app_count > 0 {
            ui.add_space(14.0);
            badge(
                ui,
                &text::shown(language, app_count),
                palette.muted,
                palette.muted_bg,
            );
        }
    });
}

/// Active game stage: hero header card, tab toolbar, and scrollable content list.
pub fn show_game(
    ui: &mut egui::Ui,
    palette: &Palette,
    game: &mut GameView,
    busy: bool,
    language: Language,
) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let unlocked = game
        .achievements
        .iter()
        .filter(|achievement| achievement.is_achieved)
        .count();
    let total = game.achievements.len();
    let ratio = completion_ratio(unlocked, total);

    // Hero stage card.
    stage_card_frame(palette).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            game_capsule(ui, palette, game.image_url.as_deref(), HEADER_CAPSULE_SIZE);

            let right_controls_width = 160.0;
            let info_width = (ui.available_width() - right_controls_width).max(120.0);
            ui.allocate_ui_with_layout(
                egui::vec2(info_width, HEADER_CAPSULE_SIZE.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&game.name)
                                .size(24.0)
                                .strong()
                                .color(palette.text),
                        )
                        .truncate(),
                    );
                    let mut meta = format!(
                        "{} · {}",
                        game.app_id,
                        text::t(language, kind_id(game.kind))
                    );
                    if !game.developer.is_empty() {
                        meta.push_str(" · ");
                        meta.push_str(&game.developer);
                    }
                    ui.label(
                        egui::RichText::new(meta)
                            .size(12.0)
                            .color(palette.muted),
                    );
                    ui.add_space(6.0);
                    if total > 0 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let bar_w = (info_width - 125.0).clamp(80.0, 280.0);
                            ui.allocate_ui(egui::vec2(bar_w, 8.0), |ui| {
                                progress_bar(ui, palette, ratio, 6.0);
                            });
                            ui.label(
                                egui::RichText::new(format!(
                                    "{unlocked}/{total} ({:.0}%)",
                                    ratio * 100.0
                                ))
                                .size(11.5)
                                .monospace()
                                .color(palette.muted),
                            );
                        });
                    }
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, palette, !busy, text::t(language, Id::Launch)).clicked() {
                    actions.push(UiAction::Launch);
                }
                if icon_button(
                    ui,
                    palette,
                    !busy,
                    "↻",
                    text::t(language, Id::Refresh),
                )
                .clicked()
                {
                    actions.push(UiAction::Reload);
                }
            });
        });
    });

    ui.add_space(10.0);

    // Loading state indicator when fetching Steam data.
    if game.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                egui::RichText::new(text::t(language, Id::TalkingToSteam))
                    .size(12.5)
                    .color(palette.muted),
            );
        });
        ui.add_space(4.0);
    }

    // Toolbar row: segmented tab switch on left, contextual bulk actions on right.
    ui.horizontal(|ui| {
        segment_group(ui, palette, |ui| {
            if segment(
                ui,
                palette,
                game.tab == GameTab::Achievements,
                text::t(language, Id::Achievements),
            )
            .clicked()
            {
                game.tab = GameTab::Achievements;
            }
            if segment(
                ui,
                palette,
                game.tab == GameTab::Stats,
                text::t(language, Id::Stats),
            )
            .clicked()
            {
                game.tab = GameTab::Stats;
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if game.tab == GameTab::Achievements {
                if danger_button(
                    ui,
                    palette,
                    !busy && !game.loading,
                    text::t(language, Id::ResetAll),
                )
                .clicked()
                {
                    actions.push(UiAction::AskReset);
                }
                if secondary_button(
                    ui,
                    palette,
                    !busy && !game.loading,
                    text::t(language, Id::UnlockAll),
                )
                .clicked()
                {
                    actions.push(UiAction::AskUnlockAll);
                }
            }
            ui.label(
                egui::RichText::new(text::unlocked(language, unlocked, total))
                    .size(12.0)
                    .color(palette.muted),
            );
        });
    });

    ui.add_space(6.0);

    match game.tab {
        GameTab::Achievements => actions.extend(show_achievements(ui, palette, game, busy, language)),
        GameTab::Stats => actions.extend(show_stats(ui, palette, game, busy, language)),
    }

    actions
}

fn show_achievements(
    ui: &mut egui::Ui,
    palette: &Palette,
    game: &mut GameView,
    busy: bool,
    language: Language,
) -> Vec<UiAction> {
    let mut actions = Vec::new();
    ui.add(
        egui::TextEdit::singleline(&mut game.achievement_query)
            .hint_text(text::t(language, Id::FilterAchievements))
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(10, 6)),
    );
    ui.add_space(6.0);

    let query = game.achievement_query.to_lowercase();
    let visible: Vec<usize> = game
        .achievements
        .iter()
        .enumerate()
        .filter(|(_, achievement)| {
            query.is_empty()
                || achievement.name.to_lowercase().contains(&query)
                || achievement.id.to_lowercase().contains(&query)
                || achievement.description.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("achievements-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for index in visible {
                let achievement = &mut game.achievements[index];
                let protected = achievement.permission != 0;
                let mut achieved = achievement.is_achieved;
                let id = achievement.id.as_str();
                let title = if achievement.name.is_empty() {
                    id
                } else {
                    achievement.name.as_str()
                };
                let icon_url = if achieved || achievement.icon_locked.ends_with('/') {
                    achievement.icon_normal.as_str()
                } else {
                    achievement.icon_locked.as_str()
                };
                let border_override = achieved.then(|| mix(palette.border, palette.ok, 0.35));

                card_frame(palette, border_override).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let checkbox = ui.add_enabled(
                            !busy && !protected,
                            egui::Checkbox::new(&mut achieved, ""),
                        );
                        if checkbox.changed() {
                            actions.push(UiAction::SetAchievement {
                                id: achievement.id.clone(),
                                unlocked: achieved,
                            });
                        }
                        achievement_icon(ui, palette, icon_url);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                status_dot(
                                    ui,
                                    if achieved {
                                        palette.ok
                                    } else {
                                        palette.input_border
                                    },
                                    6.0,
                                );
                                ui.label(
                                    egui::RichText::new(title)
                                        .size(13.0)
                                        .strong()
                                        .color(palette.text),
                                );
                                if protected {
                                    badge(
                                        ui,
                                        text::t(language, Id::Protected),
                                        palette.warn,
                                        mix(palette.panel, palette.warn, 0.14),
                                    );
                                }
                            });
                            if !achievement.description.is_empty() {
                                ui.label(
                                    egui::RichText::new(&achievement.description)
                                        .size(12.0)
                                        .color(palette.muted),
                                );
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(id)
                                        .size(11.0)
                                        .monospace()
                                        .color(palette.muted.gamma_multiply(0.75)),
                                );
                                if let Some(percent) = achievement.global_achieved_percent {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "· {}",
                                            text::of_players(language, percent)
                                        ))
                                        .size(11.0)
                                        .color(palette.muted),
                                    );
                                }
                            });
                        });
                    });
                });
                achievement.is_achieved = achieved;
            }
        });
    actions
}

fn show_stats(
    ui: &mut egui::Ui,
    palette: &Palette,
    game: &mut GameView,
    busy: bool,
    language: Language,
) -> Vec<UiAction> {
    let mut actions = Vec::new();
    ui.add(
        egui::TextEdit::singleline(&mut game.stat_query)
            .hint_text(text::t(language, Id::FilterStats))
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(10, 6)),
    );
    ui.add_space(6.0);

    let query = game.stat_query.to_lowercase();
    let visible: Vec<usize> = game
        .stats
        .iter()
        .enumerate()
        .filter(|(_, stat)| {
            query.is_empty()
                || stat.id().to_lowercase().contains(&query)
                || stat.display_name().to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("stats-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for index in visible {
                let stat_id = game.stats[index].id().to_string();
                let display_name = game.stats[index].display_name();
                let protected = (game.stats[index].permission() & 2) != 0;
                let increment_only = match &game.stats[index] {
                    StatInfo::Integer(stat) => stat.is_increment_only,
                    StatInfo::Float(stat) => stat.is_increment_only,
                };
                let title = if display_name.is_empty() {
                    stat_id.as_str()
                } else {
                    display_name
                };
                let draft = game.stat_drafts.entry(stat_id.clone()).or_default();

                card_frame(palette, None).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let text_width = (ui.available_width() - 220.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(text_width, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(title)
                                            .size(13.0)
                                            .strong()
                                            .color(palette.text),
                                    );
                                    if protected {
                                        badge(
                                            ui,
                                            text::t(language, Id::Protected),
                                            palette.warn,
                                            mix(palette.panel, palette.warn, 0.14),
                                        );
                                    }
                                    if increment_only {
                                        badge(
                                            ui,
                                            text::t(language, Id::IncrementOnly),
                                            palette.primary,
                                            mix(palette.panel, palette.primary, 0.16),
                                        );
                                    }
                                });
                                ui.label(
                                    egui::RichText::new(&stat_id)
                                        .size(11.0)
                                        .monospace()
                                        .color(palette.muted.gamma_multiply(0.75)),
                                );
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_button(
                                ui,
                                palette,
                                !busy && !protected,
                                text::t(language, Id::Save),
                            )
                            .clicked()
                            {
                                actions.push(UiAction::SaveStat(stat_id.clone()));
                            }
                            ui.add_enabled(
                                !protected,
                                egui::TextEdit::singleline(draft)
                                    .desired_width(120.0)
                                    .font(egui::TextStyle::Monospace)
                                    .margin(egui::Margin::symmetric(8, 5)),
                            );
                        });
                    });
                });
            }
        });
    actions
}

fn kind_id(kind: AppModelType) -> Id {
    match kind {
        AppModelType::App => Id::KindApp,
        AppModelType::Mod => Id::KindMod,
        AppModelType::Demo => Id::KindDemo,
        AppModelType::Junk => Id::KindJunk,
    }
}
