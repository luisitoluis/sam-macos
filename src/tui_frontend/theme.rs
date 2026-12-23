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

//! TUI theme catalogue and semantic studio palette tokens.

use ratatui::style::{Color, Modifier, Style};

/// Dark studio design tokens shared with the GUI frontend.
pub mod studio {
    use ratatui::style::Color;

    pub const STAGE: Color = Color::Rgb(0x08, 0x09, 0x0B);
    pub const BACKGROUND: Color = Color::Rgb(0x0E, 0x0F, 0x13);
    pub const TITLE_BAR: Color = Color::Rgb(0x11, 0x13, 0x18);
    pub const PANEL: Color = Color::Rgb(0x15, 0x17, 0x1C);
    pub const POPOVER: Color = Color::Rgb(0x18, 0x1B, 0x21);
    pub const MUTED_BG: Color = Color::Rgb(0x1C, 0x1F, 0x26);
    pub const BORDER: Color = Color::Rgb(0x24, 0x27, 0x2F);
    pub const ROW_SELECTED: Color = Color::Rgb(0x2A, 0x25, 0x50);
    pub const FOREGROUND: Color = Color::Rgb(0xE6, 0xE8, 0xEE);
    pub const MUTED_FOREGROUND: Color = Color::Rgb(0x8B, 0x93, 0xA7);
    pub const ACCENT: Color = Color::Rgb(0x7C, 0x6C, 0xFF);
    pub const LIVE: Color = Color::Rgb(0xFF, 0x3B, 0x4E);
    pub const OK: Color = Color::Rgb(0x34, 0xD3, 0x99);
    pub const WARN: Color = Color::Rgb(0xFB, 0xBF, 0x24);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Studio,
    Aura,
    Ayu,
    Carbonfox,
    Catppuccin,
    CatppuccinFrappe,
    CatppuccinMacchiato,
    Cobalt2,
    Cursor,
    Dracula,
    Everforest,
    Flexoki,
    Github,
    Gruvbox,
    Kanagawa,
    LucentOrng,
    Material,
    Matrix,
    Mercury,
    Monokai,
    Nightowl,
    Nord,
    OneDark,
    Opencode,
    Orng,
    OsakaJade,
    Palenight,
    Rosepine,
    Solarized,
    Synthwave84,
    Tokyonight,
    Vercel,
    Vesper,
    Zenburn,
}

impl Theme {
    pub const ALL: [Theme; 34] = [
        Theme::Studio,
        Theme::Aura,
        Theme::Ayu,
        Theme::Carbonfox,
        Theme::Catppuccin,
        Theme::CatppuccinFrappe,
        Theme::CatppuccinMacchiato,
        Theme::Cobalt2,
        Theme::Cursor,
        Theme::Dracula,
        Theme::Everforest,
        Theme::Flexoki,
        Theme::Github,
        Theme::Gruvbox,
        Theme::Kanagawa,
        Theme::LucentOrng,
        Theme::Material,
        Theme::Matrix,
        Theme::Mercury,
        Theme::Monokai,
        Theme::Nightowl,
        Theme::Nord,
        Theme::OneDark,
        Theme::Opencode,
        Theme::Orng,
        Theme::OsakaJade,
        Theme::Palenight,
        Theme::Rosepine,
        Theme::Solarized,
        Theme::Synthwave84,
        Theme::Tokyonight,
        Theme::Vercel,
        Theme::Vesper,
        Theme::Zenburn,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Studio => "studio",
            Theme::Aura => "aura",
            Theme::Ayu => "ayu",
            Theme::Carbonfox => "carbonfox",
            Theme::Catppuccin => "catppuccin",
            Theme::CatppuccinFrappe => "catppuccin-frappe",
            Theme::CatppuccinMacchiato => "catppuccin-macchiato",
            Theme::Cobalt2 => "cobalt2",
            Theme::Cursor => "cursor",
            Theme::Dracula => "dracula",
            Theme::Everforest => "everforest",
            Theme::Flexoki => "flexoki",
            Theme::Github => "github",
            Theme::Gruvbox => "gruvbox",
            Theme::Kanagawa => "kanagawa",
            Theme::LucentOrng => "lucent-orng",
            Theme::Material => "material",
            Theme::Matrix => "matrix",
            Theme::Mercury => "mercury",
            Theme::Monokai => "monokai",
            Theme::Nightowl => "nightowl",
            Theme::Nord => "nord",
            Theme::OneDark => "one-dark",
            Theme::Opencode => "opencode",
            Theme::Orng => "orng",
            Theme::OsakaJade => "osaka-jade",
            Theme::Palenight => "palenight",
            Theme::Rosepine => "rosepine",
            Theme::Solarized => "solarized",
            Theme::Synthwave84 => "synthwave84",
            Theme::Tokyonight => "tokyonight",
            Theme::Vercel => "vercel",
            Theme::Vesper => "vesper",
            Theme::Zenburn => "zenburn",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.name() == name)
    }
}

/// Resolved style palette for rendering every region of the TUI.
#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color,
    pub stage: Color,
    pub title_bar: Color,
    pub panel: Color,
    pub popover: Color,
    pub muted_bg: Color,
    pub text_color: Color,
    pub muted_color: Color,
    pub accent_color: Color,
    pub ok_color: Color,
    pub warn_color: Color,
    pub error_color: Color,
    pub border_color: Color,
    pub fg: Style,
    pub dim: Style,
    pub selected: Style,
    pub tab_active: Style,
    pub tab_inactive: Style,
    pub title_style: Style,
    pub stage_style: Style,
}

impl Theme {
    pub fn palette(self) -> Palette {
        if self == Theme::Studio {
            return build_palette(
                studio::FOREGROUND,
                studio::MUTED_FOREGROUND,
                studio::LIVE,
                studio::OK,
                studio::WARN,
                studio::ACCENT,
                studio::BACKGROUND,
                studio::STAGE,
                studio::TITLE_BAR,
                studio::PANEL,
                studio::POPOVER,
                studio::MUTED_BG,
                studio::ROW_SELECTED,
                studio::BORDER,
            );
        }

        let (text, muted, error, primary, background, border) = match self {
            Theme::Studio => unreachable!(),
            Theme::Aura => c(237, 236, 238, 109, 109, 109, 255, 103, 103, 162, 119, 255, 15, 15, 15, 45, 45, 45),
            Theme::Ayu => c(191, 189, 182, 86, 91, 102, 217, 87, 87, 89, 194, 255, 11, 14, 20, 108, 115, 128),
            Theme::Carbonfox => c(242, 244, 248, 125, 132, 143, 238, 83, 150, 51, 177, 255, 22, 22, 22, 48, 48, 48),
            Theme::Catppuccin => c(205, 214, 244, 147, 153, 178, 243, 139, 168, 137, 180, 250, 30, 30, 46, 49, 50, 68),
            Theme::CatppuccinFrappe => c(198, 208, 245, 148, 156, 184, 231, 130, 132, 141, 164, 226, 48, 52, 70, 65, 69, 89),
            Theme::CatppuccinMacchiato => c(202, 211, 245, 147, 154, 183, 237, 135, 150, 138, 173, 244, 36, 39, 58, 54, 58, 79),
            Theme::Cobalt2 => c(255, 255, 255, 173, 183, 201, 255, 0, 136, 0, 136, 255, 25, 53, 73, 31, 70, 98),
            Theme::Cursor => c(228, 228, 228, 228, 228, 228, 227, 70, 113, 136, 192, 208, 24, 24, 24, 228, 228, 228),
            Theme::Dracula => c(248, 248, 242, 98, 114, 164, 255, 85, 85, 189, 147, 249, 40, 42, 54, 68, 71, 90),
            Theme::Everforest => c(211, 198, 170, 122, 132, 120, 230, 126, 128, 167, 192, 128, 45, 53, 59, 133, 146, 137),
            Theme::Flexoki => c(206, 205, 195, 111, 110, 105, 209, 77, 65, 218, 112, 44, 16, 15, 15, 87, 86, 83),
            Theme::Github => c(201, 209, 217, 139, 148, 158, 248, 81, 73, 88, 166, 255, 13, 17, 23, 48, 54, 61),
            Theme::Gruvbox => c(235, 219, 178, 146, 131, 116, 251, 73, 52, 131, 165, 152, 40, 40, 40, 102, 92, 84),
            Theme::Kanagawa => c(220, 215, 186, 114, 113, 105, 232, 36, 36, 126, 156, 216, 31, 31, 40, 84, 84, 109),
            Theme::LucentOrng => c(238, 238, 238, 128, 128, 128, 224, 108, 117, 236, 91, 43, 42, 26, 21, 236, 91, 43),
            Theme::Material => c(238, 255, 255, 84, 110, 122, 240, 113, 120, 130, 170, 255, 38, 50, 56, 55, 71, 79),
            Theme::Matrix => c(98, 255, 148, 140, 163, 145, 255, 75, 75, 46, 255, 106, 10, 14, 10, 30, 42, 27),
            Theme::Mercury => c(221, 221, 229, 157, 157, 168, 252, 146, 180, 141, 164, 245, 23, 23, 33, 180, 183, 200),
            Theme::Monokai => c(248, 248, 242, 117, 113, 94, 249, 38, 114, 102, 217, 239, 39, 40, 34, 62, 61, 50),
            Theme::Nightowl => c(214, 222, 235, 95, 126, 151, 239, 83, 80, 130, 170, 255, 1, 22, 39, 95, 126, 151),
            Theme::Nord => c(236, 239, 244, 139, 149, 167, 191, 97, 106, 136, 192, 208, 46, 52, 64, 67, 76, 94),
            Theme::OneDark => c(171, 178, 191, 92, 99, 112, 224, 108, 117, 97, 175, 239, 40, 44, 52, 57, 63, 74),
            Theme::Opencode => c(238, 238, 238, 128, 128, 128, 224, 108, 117, 250, 178, 131, 10, 10, 10, 72, 72, 72),
            Theme::Orng => c(238, 238, 238, 128, 128, 128, 224, 108, 117, 236, 91, 43, 10, 10, 10, 236, 91, 43),
            Theme::OsakaJade => c(193, 196, 151, 83, 104, 91, 255, 83, 69, 45, 213, 183, 17, 28, 24, 61, 74, 68),
            Theme::Palenight => c(166, 172, 205, 103, 110, 149, 240, 113, 120, 130, 170, 255, 41, 45, 62, 50, 54, 74),
            Theme::Rosepine => c(224, 222, 244, 110, 106, 134, 235, 111, 146, 156, 207, 216, 25, 23, 36, 64, 61, 82),
            Theme::Solarized => c(131, 148, 150, 88, 110, 117, 220, 50, 47, 38, 139, 210, 0, 43, 54, 7, 54, 66),
            Theme::Synthwave84 => c(255, 255, 255, 132, 139, 189, 254, 68, 80, 54, 249, 246, 38, 35, 53, 73, 84, 149),
            Theme::Tokyonight => c(200, 211, 245, 130, 139, 184, 255, 117, 127, 130, 170, 255, 26, 27, 38, 115, 122, 162),
            Theme::Vercel => c(237, 237, 237, 135, 135, 135, 229, 72, 77, 0, 112, 243, 0, 0, 0, 31, 31, 31),
            Theme::Vesper => c(255, 255, 255, 160, 160, 160, 255, 128, 128, 255, 199, 153, 16, 16, 16, 40, 40, 40),
            Theme::Zenburn => c(220, 220, 204, 159, 159, 159, 204, 147, 147, 140, 208, 211, 63, 63, 63, 95, 95, 95),
        };

        let bg = Color::Rgb(background.0, background.1, background.2);
        let fg = Color::Rgb(text.0, text.1, text.2);
        let pri = Color::Rgb(primary.0, primary.1, primary.2);
        let brd = Color::Rgb(border.0, border.1, border.2);
        build_palette(
            fg,
            Color::Rgb(muted.0, muted.1, muted.2),
            Color::Rgb(error.0, error.1, error.2),
            studio::OK,
            studio::WARN,
            pri,
            bg,
            mix(bg, Color::Rgb(0, 0, 0), 0.3),
            mix(bg, fg, 0.03),
            mix(bg, fg, 0.05),
            mix(bg, fg, 0.07),
            mix(bg, fg, 0.09),
            mix(bg, pri, 0.28),
            mix(bg, brd, 0.7),
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn build_palette(
    text_color: Color,
    muted_color: Color,
    error_color: Color,
    ok_color: Color,
    warn_color: Color,
    accent_color: Color,
    background: Color,
    stage: Color,
    title_bar: Color,
    panel: Color,
    popover: Color,
    muted_bg: Color,
    selected_bg: Color,
    border_color: Color,
) -> Palette {
    Palette {
        background,
        stage,
        title_bar,
        panel,
        popover,
        muted_bg,
        text_color,
        muted_color,
        accent_color,
        ok_color,
        warn_color,
        error_color,
        border_color,
        fg: Style::default().fg(text_color).bg(panel),
        dim: Style::default().fg(muted_color).bg(panel),
        selected: Style::default()
            .fg(text_color)
            .bg(selected_bg)
            .add_modifier(Modifier::BOLD),
        tab_active: Style::default()
            .fg(text_color)
            .bg(selected_bg)
            .add_modifier(Modifier::BOLD),
        tab_inactive: Style::default().fg(muted_color).bg(muted_bg),
        title_style: Style::default().fg(text_color).bg(title_bar),
        stage_style: Style::default().fg(text_color).bg(stage),
    }
}

fn mix(base: Color, tint: Color, amount: f32) -> Color {
    let (Color::Rgb(br, bg, bb), Color::Rgb(tr, tg, tb)) = (base, tint) else {
        return base;
    };
    let lerp = |from: u8, to: u8| (from as f32 + (to as f32 - from as f32) * amount).round() as u8;
    Color::Rgb(lerp(br, tr), lerp(bg, tg), lerp(bb, tb))
}

#[allow(clippy::too_many_arguments)]
fn c(
    tr: u8, tg: u8, tb: u8, mr: u8, mg: u8, mb: u8, er: u8, eg: u8, eb: u8, pr: u8, pg: u8,
    pb: u8, br: u8, bg: u8, bb: u8, xr: u8, xg: u8, xb: u8,
) -> (
    (u8, u8, u8),
    (u8, u8, u8),
    (u8, u8, u8),
    (u8, u8, u8),
    (u8, u8, u8),
    (u8, u8, u8),
) {
    (
        (tr, tg, tb),
        (mr, mg, mb),
        (er, eg, eb),
        (pr, pg, pb),
        (br, bg, bb),
        (xr, xg, xb),
    )
}

#[cfg(test)]
mod tests {
    use super::{Theme, studio};

    #[test]
    fn default_theme_is_studio() {
        assert_eq!(Theme::default(), Theme::Studio);
    }

    #[test]
    fn from_name_resolves_studio() {
        assert_eq!(Theme::from_name("studio"), Some(Theme::Studio));
    }

    #[test]
    fn studio_palette_uses_accent_token() {
        assert_eq!(Theme::Studio.palette().accent_color, studio::ACCENT);
    }
}
