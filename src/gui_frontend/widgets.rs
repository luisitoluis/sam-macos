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

//! Reusable UI widgets styled with the dark studio aesthetic.

use super::theme::{Palette, mix};
use eframe::egui;

/// Steam small capsules and logos are close to 8:3.
pub const LIBRARY_CAPSULE_SIZE: egui::Vec2 = egui::vec2(48.0, 18.0);
pub const HEADER_CAPSULE_SIZE: egui::Vec2 = egui::vec2(176.0, 66.0);
pub const ACHIEVEMENT_ICON_SIZE: f32 = 44.0;

pub const RADIUS_SM: u8 = 6;
pub const RADIUS_LG: u8 = 10;

/// Computes a clamped completion ratio in `0.0..=1.0`.
pub fn completion_ratio(done: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    }
}

/// Uppercase section header for dock panels (`GAMES`, `APPEARANCE`, etc.).
pub fn section_header(ui: &mut egui::Ui, palette: &Palette, label: &str) {
    ui.label(
        egui::RichText::new(label.to_uppercase())
            .size(11.0)
            .strong()
            .color(palette.muted),
    );
}

/// Small solid status indicator dot (8px default).
pub fn status_dot(ui: &mut egui::Ui, color: egui::Color32, diameter: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(diameter, diameter), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(rect.center(), diameter * 0.5, color);
    }
}

/// Compact pill badge (e.g. `PROTECTED`, `INCREMENT`, `VERTICAL`).
pub fn badge(ui: &mut egui::Ui, label: &str, text_color: egui::Color32, bg: egui::Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(10.5)
                    .strong()
                    .color(text_color),
            );
        });
}

/// Horizontal progress bar with accent fill.
pub fn progress_bar(ui: &mut egui::Ui, palette: &Palette, ratio: f32, height: f32) {
    let clamped = ratio.clamp(0.0, 1.0);
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let radius = (height * 0.5).round() as u8;
    ui.painter().rect_filled(rect, radius, palette.muted_bg);
    if clamped > 0.0 {
        let fill_rect = egui::Rect::from_min_size(
            rect.min,
            egui::vec2((rect.width() * clamped).max(height), rect.height()),
        );
        let fill_color = if clamped >= 1.0 {
            palette.ok
        } else {
            palette.primary
        };
        ui.painter().rect_filled(fill_rect, radius, fill_color);
    }
}

/// Solid primary action button.
pub fn primary_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let fill = if enabled {
        palette.primary
    } else {
        mix(palette.muted_bg, palette.primary, 0.25)
    };
    let text = if enabled {
        egui::Color32::WHITE
    } else {
        palette.muted
    };
    let button = egui::Button::new(egui::RichText::new(label).color(text).size(13.0).strong())
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_SM)
        .min_size(egui::vec2(92.0, 32.0));
    let response = ui.add_enabled(enabled, button);
    if enabled && response.hovered() {
        let painter = ui.painter();
        let hover_fill = if response.is_pointer_button_down_on() {
            palette.primary_active
        } else {
            palette.primary_hover
        };
        painter.rect_filled(response.rect, RADIUS_SM, hover_fill);
        let galley = egui::WidgetText::from(
            egui::RichText::new(label).color(text).size(13.0).strong(),
        )
        .into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
        let pos = egui::pos2(
            response.rect.center().x - galley.size().x * 0.5,
            response.rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(pos, galley, text);
    }
    response
}

/// Subtle secondary outline button for dock and toolbar controls.
pub fn secondary_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    enabled: bool,
    label: &str,
) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(
            egui::RichText::new(label)
                .color(if enabled { palette.text } else { palette.muted })
                .size(12.5),
        )
        .fill(palette.row_hover)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(RADIUS_SM)
        .min_size(egui::vec2(0.0, 30.0)),
    )
}

/// Subtle destructive button (red outline / tint) for Reset All.
pub fn danger_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let fg = if enabled { palette.error } else { palette.muted };
    let bg = if enabled {
        mix(palette.panel, palette.error, 0.12)
    } else {
        palette.muted_bg
    };
    let stroke = if enabled {
        egui::Stroke::new(1.0, mix(palette.border, palette.error, 0.45))
    } else {
        egui::Stroke::new(1.0, palette.border)
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(label).color(fg).size(12.5))
            .fill(bg)
            .stroke(stroke)
            .corner_radius(RADIUS_SM)
            .min_size(egui::vec2(0.0, 30.0)),
    )
}

/// Flat icon-only button used in title bar and panel headers.
pub fn icon_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    enabled: bool,
    glyph: &str,
    tooltip: &str,
) -> egui::Response {
    let size = egui::Vec2::splat(26.0);
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(
            egui::RichText::new(glyph)
                .size(14.0)
                .color(if enabled { palette.muted } else { mix(palette.muted, palette.background, 0.5) }),
        )
        .frame(false)
        .min_size(size)
        .corner_radius(RADIUS_SM),
    );
    if enabled && response.hovered() {
        ui.painter()
            .rect_filled(response.rect, RADIUS_SM, palette.row_hover);
        let galley = egui::WidgetText::from(
            egui::RichText::new(glyph).size(14.0).color(palette.text),
        )
        .into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
        let pos = egui::pos2(
            response.rect.center().x - galley.size().x * 0.5,
            response.rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, palette.text);
    }
    response.on_hover_text(tooltip)
}

/// Segmented pill button for tab switchers.
pub fn segment(
    ui: &mut egui::Ui,
    palette: &Palette,
    selected: bool,
    label: &str,
) -> egui::Response {
    let (fill, stroke, text_color) = if selected {
        (
            palette.row_selected,
            egui::Stroke::new(1.0, mix(palette.border, palette.primary, 0.55)),
            palette.text,
        )
    } else {
        (
            egui::Color32::TRANSPARENT,
            egui::Stroke::NONE,
            palette.muted,
        )
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(text_color).size(12.5).strong())
            .fill(fill)
            .stroke(stroke)
            .corner_radius(RADIUS_SM)
            .min_size(egui::vec2(0.0, 26.0)),
    )
}

/// Container frame for segmented pill switches.
pub fn segment_group(ui: &mut egui::Ui, palette: &Palette, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(palette.muted_bg)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(RADIUS_SM + 1)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                body(ui);
            });
        });
}

/// Selectable list row with hover and active tint.
pub fn clickable_row(
    ui: &mut egui::Ui,
    id: egui::Id,
    palette: &Palette,
    selected: bool,
    body: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let width = ui.available_width().max(0.0);
    let inner_width = (width - 16.0).max(0.0);
    let frame_id = ui.make_persistent_id(id.with("bg"));
    let prev_hovered = ui.ctx().data(|d| d.get_temp::<bool>(frame_id).unwrap_or(false));
    let fill = if selected {
        palette.row_selected
    } else if prev_hovered {
        palette.row_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    let inner = egui::Frame::new()
        .fill(fill)
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_min_width(inner_width);
            body(ui);
        });
    let response = ui.interact(inner.response.rect, id, egui::Sense::click());
    ui.ctx()
        .data_mut(|d| d.insert_temp(frame_id, response.hovered()));
    response
}

/// Elevated studio card frame (`#15171C` with `#24272F` 1px border).
pub fn card_frame(palette: &Palette, highlight_border: Option<egui::Color32>) -> egui::Frame {
    let stroke_color = highlight_border.unwrap_or(palette.border);
    egui::Frame::new()
        .fill(palette.panel)
        .stroke(egui::Stroke::new(1.0, stroke_color))
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(12, 10))
}

/// Larger stage hero card frame (`10px` radius).
pub fn stage_card_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.panel)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(RADIUS_LG)
        .inner_margin(egui::Margin::symmetric(16, 14))
}

/// Loads the image only while its rect is visible on screen.
pub fn game_capsule(
    ui: &mut egui::Ui,
    palette: &Palette,
    url: Option<&str>,
    size: egui::Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let corner = (size.y * 0.16).round().clamp(3.0, 6.0) as u8;
    ui.painter().rect_filled(rect, corner, palette.muted_bg);
    if let Some(url) = url.filter(|url| url.starts_with("http")) {
        egui::Image::new(url)
            .corner_radius(corner)
            .fit_to_exact_size(size)
            .show_loading_spinner(false)
            .paint_at(ui, rect);
    }
}

pub fn achievement_icon(ui: &mut egui::Ui, palette: &Palette, url: &str) {
    let size = egui::vec2(ACHIEVEMENT_ICON_SIZE, ACHIEVEMENT_ICON_SIZE);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter().rect_filled(rect, RADIUS_SM, palette.muted_bg);
    if url.starts_with("http") && !url.ends_with('/') {
        egui::Image::new(url)
            .fit_to_exact_size(size)
            .corner_radius(RADIUS_SM)
            .show_loading_spinner(false)
            .paint_at(ui, rect);
    }
}

pub fn picker_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    popup_id: egui::Id,
    width: f32,
    height: f32,
    label: &str,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let turn = ui
        .ctx()
        .animate_bool_with_time(popup_id.with("chevron"), open, 0.16);
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() || open {
            palette.row_hover
        } else {
            palette.muted_bg
        };
        let stroke_color = if open {
            palette.primary
        } else {
            palette.input_border
        };
        ui.painter().rect(
            rect,
            RADIUS_SM,
            fill,
            egui::Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );
        let galley = egui::WidgetText::from(label).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (width - 36.0).max(0.0),
            egui::TextStyle::Button,
        );
        let text_pos = egui::pos2(
            rect.left() + 10.0,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, palette.text);
        paint_chevron(
            ui.painter(),
            egui::pos2(rect.right() - 14.0, rect.center().y),
            palette.muted,
            turn,
        );
    }
    response
}

fn paint_chevron(painter: &egui::Painter, center: egui::Pos2, color: egui::Color32, open: f32) {
    let rot = egui::emath::Rot2::from_angle(open * std::f32::consts::PI);
    let arm = 4.0;
    let points = [
        egui::vec2(-arm, -arm * 0.35),
        egui::vec2(0.0, arm * 0.45),
        egui::vec2(arm, -arm * 0.35),
    ]
    .map(|point| center + rot * point);
    let stroke = egui::Stroke::new(1.5, color);
    painter.line_segment([points[0], points[1]], stroke);
    painter.line_segment([points[1], points[2]], stroke);
}

#[cfg(test)]
mod tests {
    use super::completion_ratio;

    #[test]
    fn completion_ratio_handles_zero_total() {
        assert_eq!(completion_ratio(0, 0), 0.0);
    }

    #[test]
    fn completion_ratio_clamps_overflow() {
        assert_eq!(completion_ratio(12, 10), 1.0);
    }

    #[test]
    fn completion_ratio_computes_fraction() {
        assert!((completion_ratio(3, 12) - 0.25).abs() < f32::EPSILON);
    }
}
