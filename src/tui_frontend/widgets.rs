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

//! Reusable ratatui widgets styled to match the dark studio GUI.

use super::theme::Palette;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding};

/// Rounded dock panel block (`#15171C` fill, `#24272F` border, accent on focus).
pub fn panel_block(title: &str, focused: bool, palette: &Palette) -> Block<'static> {
    let label = if title.is_empty() {
        String::new()
    } else {
        format!(" {} ", title.to_uppercase())
    };
    let border_style = if focused {
        Style::default().fg(palette.accent_color).bg(palette.panel)
    } else {
        Style::default().fg(palette.border_color).bg(palette.panel)
    };
    let title_style = if focused {
        Style::default()
            .fg(palette.accent_color)
            .bg(palette.panel)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(palette.muted_color)
            .bg(palette.panel)
            .add_modifier(Modifier::BOLD)
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .title(Line::from(Span::styled(label, title_style)))
        .padding(Padding::horizontal(1))
        .style(palette.fg)
}

/// Elevated rounded card block used inside the central stage.
pub fn card_block(bg: Color, border: Color, padding_h: u16) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border).bg(bg))
        .padding(Padding::horizontal(padding_h))
        .style(Style::default().bg(bg))
}

/// Rounded modal popup block (`#181B21` fill, accent border).
pub fn modal_block(title: &str, palette: &Palette) -> Block<'static> {
    let title_style = Style::default()
        .fg(palette.text_color)
        .bg(palette.popover)
        .add_modifier(Modifier::BOLD);
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.accent_color).bg(palette.popover))
        .title(Line::from(Span::styled(
            format!(" {} ", title.to_uppercase()),
            title_style,
        )))
        .padding(Padding::new(1, 1, 1, 1))
        .style(Style::default().fg(palette.text_color).bg(palette.popover))
}

/// Builds a crisp Unicode progress bar (`━` filled over `─` track).
pub fn progress_spans(done: usize, total: usize, width: usize, palette: &Palette) -> Vec<Span<'static>> {
    if width == 0 {
        return Vec::new();
    }
    let filled = if total == 0 {
        0
    } else {
        done.saturating_mul(width) / total
    }
    .min(width);
    let fill_color = if total > 0 && done >= total {
        palette.ok_color
    } else {
        palette.accent_color
    };
    vec![
        Span::styled("━".repeat(filled), Style::default().fg(fill_color)),
        Span::styled(
            "─".repeat(width - filled),
            Style::default().fg(palette.border_color),
        ),
    ]
}

/// Search / filter input span with cursor indicator.
pub fn query_span(
    placeholder: &str,
    value: &str,
    editing: bool,
    bg: Color,
    palette: &Palette,
) -> Span<'static> {
    let cursor = if editing { "▍" } else { "" };
    if value.is_empty() && !editing {
        Span::styled(
            format!("⌕ {placeholder}"),
            Style::default().fg(palette.muted_color).bg(bg),
        )
    } else {
        Span::styled(
            format!("⌕ {value}{cursor}"),
            Style::default().fg(palette.text_color).bg(bg),
        )
    }
}

pub fn tab_pill(label: &str, active: bool, palette: &Palette) -> Span<'static> {
    let style = if active {
        palette.tab_active
    } else {
        palette.tab_inactive
    };
    Span::styled(format!(" {label} "), style)
}

pub fn badge(label: &str, fg: Color, bg: Color) -> Span<'static> {
    Span::styled(
        format!(" {label} "),
        Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
    )
}

pub fn action_button(label: &str, focused: bool, danger: bool, palette: &Palette) -> Span<'static> {
    let text = format!(" {label} ");
    let style = if focused {
        let bg = if danger {
            palette.error_color
        } else {
            palette.accent_color
        };
        Style::default()
            .fg(Color::Rgb(0xFF, 0xFF, 0xFF))
            .bg(bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(palette.muted_color)
            .bg(palette.muted_bg)
    };
    Span::styled(text, style)
}

pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::progress_spans;
    use crate::tui_frontend::theme::Theme;

    #[test]
    fn progress_spans_handles_zero_total() {
        let palette = Theme::Studio.palette();
        let spans = progress_spans(0, 0, 10, &palette);
        assert_eq!(spans[0].content.chars().count(), 0);
        assert_eq!(spans[1].content.chars().count(), 10);
    }

    #[test]
    fn progress_spans_marks_complete_in_ok_color() {
        let palette = Theme::Studio.palette();
        let spans = progress_spans(5, 5, 10, &palette);
        assert_eq!(spans[0].style.fg, Some(palette.ok_color));
        assert_eq!(spans[0].content.chars().count(), 10);
    }
}
