//! Palette and theme values for the light and dark appearances.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{App, WindowAppearance, px, rgb};
use gpui_component::theme::{Theme, ThemeMode};

static DARK_MODE: AtomicBool = AtomicBool::new(false);

struct Palette {
    bg_chrome: u32,
    bg_editor: u32,
    bg_raised: u32,
    bg_hover: u32,
    bg_active: u32,
    line: u32,
    line_strong: u32,
    fg: u32,
    fg_dim: u32,
    fg_strong: u32,
    accent: u32,
    error: u32,
    warning: u32,
    success: u32,
}

const DARK_PALETTE: Palette = Palette {
    bg_chrome: 0x15_171b,
    bg_editor: 0x1a_1d22,
    bg_raised: 0x1f_232a,
    bg_hover: 0x21_252c,
    bg_active: 0x28_2d36,
    line: 0x26_2a32,
    line_strong: 0x34_3a45,
    fg: 0xb7_bec8,
    fg_dim: 0x81_8a96,
    fg_strong: 0xe0_e5ec,
    accent: 0x6e_a0ec,
    error: 0xff_7b72,
    warning: 0xd2_9922,
    success: 0x3f_b950,
};

const LIGHT_PALETTE: Palette = Palette {
    bg_chrome: 0xf4_f5f7,
    bg_editor: 0xff_ffff,
    bg_raised: 0xf7_f8fa,
    bg_hover: 0xeb_edf1,
    bg_active: 0xe1_e4ea,
    line: 0xe3_e6eb,
    line_strong: 0xc9_ced7,
    fg: 0x4a_5261,
    fg_dim: 0x6b_7280,
    fg_strong: 0x1f_2329,
    accent: 0x3f_72c4,
    error: 0xc6_2828,
    warning: 0x9a_6700,
    success: 0x1b_7f4c,
};

fn palette() -> &'static Palette {
    if DARK_MODE.load(Ordering::Relaxed) {
        &DARK_PALETTE
    } else {
        &LIGHT_PALETTE
    }
}

/// Returns the background color of the window chrome.
pub fn bg_chrome() -> u32 {
    palette().bg_chrome
}

/// Returns the background color of the editor surface.
pub fn bg_editor() -> u32 {
    palette().bg_editor
}

/// Returns the background color of raised surfaces.
pub fn bg_raised() -> u32 {
    palette().bg_raised
}

/// Returns the hover background color.
pub fn bg_hover() -> u32 {
    palette().bg_hover
}

/// Returns the selected or active background color.
pub fn bg_active() -> u32 {
    palette().bg_active
}

/// Returns the border color.
pub fn line() -> u32 {
    palette().line
}

/// Returns the stronger border color.
pub fn line_strong() -> u32 {
    palette().line_strong
}

/// Returns the foreground text color.
pub fn fg() -> u32 {
    palette().fg
}

/// Returns the dimmed foreground text color.
pub fn fg_dim() -> u32 {
    palette().fg_dim
}

/// Returns the emphasized foreground text color.
pub fn fg_strong() -> u32 {
    palette().fg_strong
}

/// Returns the accent color.
pub fn accent() -> u32 {
    palette().accent
}

/// Returns the validation error color.
pub fn error() -> u32 {
    palette().error
}

/// Returns the validation warning color.
pub fn warning() -> u32 {
    palette().warning
}

/// Returns the successful validation color.
pub fn success() -> u32 {
    palette().success
}

/// Returns whether a platform appearance resolves to the dark palette.
pub const fn appearance_is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Installs the selected palette into the component theme.
pub fn apply(cx: &mut App, dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |theme| {
        theme.font_family = "Noto Sans".into();
        theme.font_size = px(13.);
        theme.radius = px(4.);
        theme.colors.background = rgb(palette().bg_editor).into();
        theme.colors.foreground = rgb(palette().fg).into();
        theme.colors.muted = rgb(palette().bg_raised).into();
        theme.colors.muted_foreground = rgb(palette().fg_dim).into();
        theme.colors.border = rgb(palette().line).into();
        theme.colors.input = rgb(palette().bg_editor).into();
        theme.colors.primary = rgb(palette().accent).into();
        theme.colors.primary_foreground = rgb(palette().bg_chrome).into();
        theme.colors.accent = rgb(palette().bg_raised).into();
        theme.colors.caret = rgb(palette().fg_strong).into();
        theme.colors.scrollbar = rgb(palette().bg_editor).into();
        theme.colors.scrollbar_thumb = rgb(palette().line_strong).into();
    });
}
