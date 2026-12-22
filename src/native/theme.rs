//! Native canvat theme selection for the roxy-arxml shell.
//!
//! All raw colors and framework styles come from `canvat::Theme` /
//! `ThemePalette`; this module only selects the active light/dark preset and
//! exposes the style helpers used by the shell and custom-drawn panels.

use canvat::{
    Color, ControlStyle, DialogStyle, PopupStyle, SplitStyle, Style, TableStyle, Theme,
    ThemePalette, TooltipStyle,
};
use std::cell::Cell;

thread_local! {
    static ACTIVE: Cell<u8> = const { Cell::new(0) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiTheme {
    Dark,
    Light,
}

impl UiTheme {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "深色 Dark",
            Self::Light => "浅色 Light",
        }
    }

    const fn code(self) -> u8 {
        match self {
            Self::Dark => 0,
            Self::Light => 1,
        }
    }

    const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Light,
            _ => Self::Dark,
        }
    }
}

pub type Palette = ThemePalette;

const DARK_THEME: Theme = Theme::dark();
const LIGHT_THEME: Theme = Theme::light();

pub fn theme() -> &'static Theme {
    match active_theme() {
        UiTheme::Dark => &DARK_THEME,
        UiTheme::Light => &LIGHT_THEME,
    }
}

pub fn palette() -> &'static Palette {
    &theme().palette
}

pub fn active_theme() -> UiTheme {
    UiTheme::from_code(ACTIVE.with(Cell::get))
}

pub fn set_theme(theme: UiTheme) {
    ACTIVE.with(|active| active.set(theme.code()));
}

pub fn toggle_theme() -> UiTheme {
    let next = match active_theme() {
        UiTheme::Dark => UiTheme::Light,
        UiTheme::Light => UiTheme::Dark,
    };
    set_theme(next);
    next
}

pub fn st(fg: Color) -> Style {
    Style::new().fg(fg)
}

pub fn control_style() -> ControlStyle {
    theme().control
}

pub fn table_style() -> TableStyle {
    theme().table
}

pub fn popup_style() -> PopupStyle {
    theme().popup
}

pub fn tooltip_style() -> TooltipStyle {
    theme().tooltip
}

pub fn dialog_style() -> DialogStyle {
    theme().dialog
}

pub fn menu_bar_style() -> ControlStyle {
    let p = palette();
    ControlStyle {
        normal: Style::new().fg(p.text).bg(p.header),
        hover: Style::new().fg(p.strong).bg(p.accent_bg).bold(),
        active: Style::new().fg(p.background).bg(p.accent).bold(),
        focused: Style::new()
            .fg(p.background)
            .bg(p.accent)
            .bold()
            .underline(),
        disabled: Style::new().fg(p.dim).bg(p.header).dim(),
    }
}

pub fn split_style() -> SplitStyle {
    let p = palette();
    SplitStyle {
        normal: st(p.border_soft),
        hovered: st(p.accent).bold(),
        dragging: Style::new().fg(p.warning).bold(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_theme_delegates_to_canvat_palette() {
        set_theme(UiTheme::Dark);
        let dark = palette().background;
        assert_eq!(table_style(), theme().table);
        assert_eq!(popup_style(), theme().popup);
        assert_eq!(tooltip_style(), theme().tooltip);
        assert_eq!(dialog_style(), theme().dialog);
        let next = toggle_theme();
        assert_eq!(next, UiTheme::Light);
        assert_ne!(palette().background, dark);
        assert_eq!(table_style(), Theme::light().table);
        set_theme(UiTheme::Dark);
        assert_eq!(active_theme(), UiTheme::Dark);
    }
}
