//! Dark and light palettes for the native workbench.
//!
//! The active theme is a process-wide UI setting toggled from the View menu,
//! command palette or `Ctrl+T`. Drawing code reads the active [`Palette`] so
//! every page, modal and form switches together.

use canvat::Color;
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

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub header_bg: Color,
    pub header_muted: Color,
    pub panel: Color,
    pub panel_alt: Color,
    pub table_bg: Color,
    pub dialog_bg: Color,
    pub input_bg: Color,
    pub select_bg: Color,
    pub row_sel: Color,
    pub btn_bg: Color,
    pub btn_hover: Color,
    pub footer_bg: Color,
    pub status_bg: Color,
    pub border: Color,
    pub text: Color,
    /// Primary strong text/icon color on panel/button/header backgrounds.
    pub bright: Color,
    pub muted: Color,
    pub dim: Color,
    /// Warning/accent text color.
    pub amber: Color,
    /// Highlight background paired with [`Palette::ink`].
    pub amber_bg: Color,
    /// Link/accent text color.
    pub cyan: Color,
    /// Highlight background paired with [`Palette::ink`].
    pub cyan_bg: Color,
    pub green: Color,
    pub red: Color,
    /// Dark text drawn on bright accent/highlight backgrounds.
    pub ink: Color,
    /// White text drawn on solid danger backgrounds.
    pub on_danger: Color,
    pub danger_bg: Color,
    pub danger_hover: Color,
}

const DARK: Palette = Palette {
    bg_top: Color::hex(0x0A0F18),
    bg_bottom: Color::hex(0x121B2B),
    header_bg: Color::hex(0x15324E),
    header_muted: Color::hex(0xB9D6F2),
    panel: Color::hex(0x0D1624),
    panel_alt: Color::hex(0x121E30),
    table_bg: Color::hex(0x0B1524),
    dialog_bg: Color::hex(0x101C2E),
    input_bg: Color::hex(0x09111D),
    select_bg: Color::hex(0x1A3554),
    row_sel: Color::hex(0x1D4468),
    btn_bg: Color::hex(0x173A5C),
    btn_hover: Color::hex(0x23557F),
    footer_bg: Color::hex(0x070C14),
    status_bg: Color::hex(0x05090F),
    border: Color::hex(0x2C4664),
    text: Color::hex(0xE8EEF7),
    bright: Color::hex(0xFFFFFF),
    muted: Color::hex(0x97ADC7),
    dim: Color::hex(0x63778F),
    amber: Color::hex(0xFFC857),
    amber_bg: Color::hex(0xFFC857),
    cyan: Color::hex(0x5AD2FF),
    cyan_bg: Color::hex(0x5AD2FF),
    green: Color::hex(0x4EDD96),
    red: Color::hex(0xFF6B6B),
    ink: Color::hex(0x0A0F18),
    on_danger: Color::hex(0xFFFFFF),
    danger_bg: Color::hex(0x7A2830),
    danger_hover: Color::hex(0xA33A45),
};

const LIGHT: Palette = Palette {
    bg_top: Color::hex(0xF3F7FC),
    bg_bottom: Color::hex(0xDDE8F5),
    header_bg: Color::hex(0xC9DDF2),
    header_muted: Color::hex(0x173E66),
    panel: Color::hex(0xF8FBFF),
    panel_alt: Color::hex(0xE9F1FA),
    table_bg: Color::hex(0xFFFFFF),
    dialog_bg: Color::hex(0xF5F8FD),
    input_bg: Color::hex(0xFFFFFF),
    select_bg: Color::hex(0xD7E7FA),
    row_sel: Color::hex(0xCFE2F8),
    btn_bg: Color::hex(0xDCE8F5),
    btn_hover: Color::hex(0xBBD5EF),
    footer_bg: Color::hex(0xE2ECF7),
    status_bg: Color::hex(0xD8E4F1),
    border: Color::hex(0x9DB4CC),
    text: Color::hex(0x152338),
    bright: Color::hex(0x081526),
    muted: Color::hex(0x445670),
    dim: Color::hex(0x6B7D94),
    amber: Color::hex(0x9A5B00),
    amber_bg: Color::hex(0xFFD166),
    cyan: Color::hex(0x0B5F8A),
    cyan_bg: Color::hex(0x83CDEC),
    green: Color::hex(0x18794E),
    red: Color::hex(0xB4232F),
    ink: Color::hex(0x0A1628),
    on_danger: Color::hex(0xFFFFFF),
    danger_bg: Color::hex(0xA62B38),
    danger_hover: Color::hex(0xC23545),
};

pub fn palette() -> &'static Palette {
    match UiTheme::from_code(ACTIVE.with(Cell::get)) {
        UiTheme::Dark => &DARK,
        UiTheme::Light => &LIGHT,
    }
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
