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

//! Native macOS GUI frontend:
//! - `main_view`: window shell, title bar, status bar, action routing
//! - `library_panel`: left `GAMES` dock
//! - `game_view`: central stage, hero header card, achievements & stats
//! - `dialogs`: confirmation modals & inline error banners
//! - `settings`: settings window & JSON persistence
//! - `widgets`: reusable studio UI primitives
//! - `worker`: background Steam IPC thread
//! - `update`: upstream update checker
//! - `theme`: Studio palette tokens & theme catalogue

mod dialogs;
mod game_view;
mod image_loader;
mod library_panel;
mod main_view;
mod request;
mod settings;
mod theme;
mod update;
mod widgets;
mod worker;

use crate::gui_frontend::image_loader::CachedHttpLoader;
use crate::gui_frontend::main_view::SamApp;
use crate::gui_frontend::request::Request;
use crate::gui_frontend::theme::{GuiTheme, Palette, channel_gap, mix};
use crate::gui_frontend::widgets::{RADIUS_LG, RADIUS_SM};
use crate::utils::bidir_child::BidirChild;
use eframe::egui;
use std::sync::RwLock;

pub(crate) static DEFAULT_PROCESS: RwLock<Option<BidirChild>> = RwLock::new(None);

pub fn main_ui(orchestrator: BidirChild) -> u8 {
    {
        let mut guard = DEFAULT_PROCESS.write().unwrap();
        *guard = Some(orchestrator);
    }

    let exit_code = run(crate::utils::arguments::auto_open_app_id());
    if exit_code != 0 {
        let _ = request::Shutdown.request();
    }
    exit_code
}

fn run(auto_open: Option<u32>) -> u8 {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon_256.png"))
        .expect("assets/icon_256.png is not a valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 780.0])
            .with_min_inner_size([900.0, 560.0])
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_icon(icon),
        ..Default::default()
    };

    match eframe::run_native(
        "Sam",
        options,
        Box::new(move |cc| {
            let mut app = SamApp::new(auto_open);
            app.restore();
            install_look(&cc.egui_ctx, app.theme);
            install_onest(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            cc.egui_ctx
                .add_bytes_loader(std::sync::Arc::new(CachedHttpLoader::new()));
            Ok(Box::new(app))
        }),
    ) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Failed to open the macOS window: {err}");
            1
        }
    }
}

/// Onest variable subsets, Latin first. Later faces cover glyphs the earlier
/// ones do not. Default egui faces stay after these as a fallback.
///
/// Onest has no Chinese, Japanese, or Korean. Those come from macOS system
/// faces appended after the subsets.
const ONEST_FACES: &[(&str, &[u8])] = &[
    (
        "Onest Latin",
        include_bytes!("../../assets/fonts/onest-latin-wght-normal.ttf"),
    ),
    (
        "Onest Latin Ext",
        include_bytes!("../../assets/fonts/onest-latin-ext-wght-normal.ttf"),
    ),
    (
        "Onest Cyrillic",
        include_bytes!("../../assets/fonts/onest-cyrillic-wght-normal.ttf"),
    ),
    (
        "Onest Cyrillic Ext",
        include_bytes!("../../assets/fonts/onest-cyrillic-ext-wght-normal.ttf"),
    ),
    (
        "Onest Vietnamese",
        include_bytes!("../../assets/fonts/onest-vietnamese-wght-normal.ttf"),
    ),
    (
        "Onest Symbols",
        include_bytes!("../../assets/fonts/onest-symbols-wght-normal.ttf"),
    ),
    (
        "Onest Math",
        include_bytes!("../../assets/fonts/onest-math-wght-normal.ttf"),
    ),
];

/// Simplified Chinese and Japanese, then Korean. Face 0 is the regular weight.
const CJK_SYSTEM_FACES: &[(&str, &str, u32)] = &[
    (
        "Hiragino Sans GB",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        0,
    ),
    (
        "Apple SD Gothic Neo",
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        0,
    ),
];

fn install_onest(ctx: &egui::Context) {
    ctx.set_fonts(gui_font_definitions());
}

pub(crate) fn install_look(ctx: &egui::Context, theme: GuiTheme) {
    let palette = theme.palette();
    for egui_theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(egui_theme, |style| {
            tune_spacing(style);
            tune_visuals(&mut style.visuals, &palette);
        });
    }
}

fn tune_spacing(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size = egui::vec2(36.0, 28.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.icon_width = 16.0;
    style.spacing.icon_width_inner = 9.0;
    style.spacing.icon_spacing = 8.0;
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.5));
}

fn tune_visuals(visuals: &mut egui::Visuals, palette: &Palette) {
    let canvas = palette.background;
    let ink = palette.text;
    let muted = if channel_gap(palette.muted, ink) < 48 {
        mix(ink, canvas, 0.42)
    } else {
        palette.muted
    };
    let dark = {
        let [r, g, b, _] = canvas.to_array();
        u16::from(r) + u16::from(g) + u16::from(b) < 380
    };
    let radius = egui::CornerRadius::same(RADIUS_SM);
    let hair = egui::Stroke::new(1.0, palette.border);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = radius;
        widget.expansion = 0.0;
    }

    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, ink);
    visuals.widgets.noninteractive.bg_stroke = hair;
    visuals.widgets.noninteractive.bg_fill = palette.panel;
    visuals.widgets.noninteractive.weak_bg_fill = canvas;

    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, ink);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, palette.input_border);
    visuals.widgets.inactive.bg_fill = palette.muted_bg;
    visuals.widgets.inactive.weak_bg_fill = palette.row_hover;

    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, ink);
    visuals.widgets.hovered.bg_stroke = hair;
    visuals.widgets.hovered.bg_fill = palette.row_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.row_hover;

    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, palette.primary);
    visuals.widgets.active.bg_fill = palette.primary;
    visuals.widgets.active.weak_bg_fill = palette.row_selected;
    visuals.widgets.open = visuals.widgets.hovered;

    visuals.selection.bg_fill = palette.row_selected;
    visuals.selection.stroke = egui::Stroke::new(1.0, palette.primary);
    visuals.hyperlink_color = palette.primary;
    visuals.dark_mode = dark;
    visuals.faint_bg_color = palette.muted_bg;
    visuals.extreme_bg_color = palette.stage;
    visuals.text_edit_bg_color = Some(palette.muted_bg);
    visuals.warn_fg_color = palette.warn;
    visuals.error_fg_color = palette.error;
    visuals.override_text_color = Some(ink);
    visuals.weak_text_color = Some(muted);
    visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_LG);
    visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.window_fill = palette.popover;
    visuals.window_stroke = hair;
    visuals.window_shadow = egui::Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 110 } else { 24 }),
    };
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 8],
        blur: 20,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 95 } else { 20 }),
    };
    visuals.panel_fill = palette.panel;
    visuals.window_highlight_topmost = false;
    visuals.indent_has_left_vline = false;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
}

fn gui_font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let mut names = Vec::new();
    for (name, bytes) in ONEST_FACES {
        fonts.font_data.insert(
            (*name).to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(bytes)),
        );
        names.push((*name).to_owned());
    }
    for (name, path, index) in CJK_SYSTEM_FACES {
        let Ok(bytes) = std::fs::read(path) else {
            eprintln!("{name} was not found; some languages may not render");
            continue;
        };
        let mut data = egui::FontData::from_owned(bytes);
        data.index = *index;
        fonts
            .font_data
            .insert((*name).to_owned(), std::sync::Arc::new(data));
        names.push((*name).to_owned());
    }
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let list = fonts.families.entry(family).or_default();
        for (offset, name) in names.iter().enumerate() {
            list.insert(offset, name.clone());
        }
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::gui_font_definitions;
    use eframe::egui;

    #[test]
    fn cjk_fallbacks_cover_language_names() {
        let definitions = gui_font_definitions();
        let family = definitions
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        let mut fonts = egui::text::Fonts::new(egui::epaint::TextOptions::default(), definitions);
        let mut fonts = fonts.with_pixels_per_point(1.0);
        let font_id = egui::FontId::proportional(16.0);
        let missing = fonts.layout_no_wrap("◻".to_owned(), font_id.clone(), egui::Color32::WHITE);
        let missing_uv = missing.rows[0].row.glyphs[0].uv_rect;
        for sample in ["简体中文", "日本語", "한국어"] {
            let galley =
                fonts.layout_no_wrap(sample.to_owned(), font_id.clone(), egui::Color32::WHITE);
            for glyph in galley.rows.iter().flat_map(|row| row.row.glyphs.iter()) {
                assert!(
                    glyph.uv_rect.size.x > 0.0 && glyph.uv_rect.size.y > 0.0,
                    "{sample} has an empty glyph; family {family:?}"
                );
                assert_ne!(
                    glyph.uv_rect, missing_uv,
                    "{} in {sample} used the missing-glyph box; family {family:?}",
                    glyph.chr
                );
            }
        }
    }
}
