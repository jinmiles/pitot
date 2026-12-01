//! The window's look, from the overlay's design language (`docs/design-language.md`): surfaces and text without a
//! hue, amber for what is on or chosen, Segoe UI, 4 px corners, and spacing on a 4 px grid. [`apply`] gives the
//! component library's theme these colors once; the layout below uses the same values.

use gpui::{App, Hsla, Pixels, Rgba, px, rgb};
use gpui_component::{Theme, ThemeMode};

pub const FONT: &str = "Segoe UI";
/// For text laid out in columns, such as a parse error with carets under its column. Installed with every Windows.
pub const MONO_FONT: &str = "Consolas";
/// Windows' icon font, which has the glyphs of its own title bar buttons. Installed with Windows 10 and 11.
pub const ICON_FONT: &str = "Segoe MDL2 Assets";
/// `ChromeMinimize` and `ChromeClose` of [`ICON_FONT`].
pub const GLYPH_MINIMIZE: &str = "\u{E921}";
pub const GLYPH_CLOSE: &str = "\u{E8BB}";

/// Window size in the UI framework's pixels (scaled with the display).
pub const WINDOW_WIDTH: f32 = 420.0;
pub const WINDOW_HEIGHT: f32 = 920.0;

/// The window's background: the overlay's panel color.
const SURFACE: u32 = 0x14_1414;
/// A section's card on the background.
const CARD: u32 = 0x1C_1C1C;
/// A row under the pointer.
const HOVER: u32 = 0x24_2424;
const PRESSED: u32 = 0x2C_2C2C;
/// Dividers between rows and borders.
const LINE: u32 = 0x2A_2A2A;
const TEXT: u32 = 0xF2_F2F2;
/// Labels, details, and secondary values.
const DIM: u32 = 0xA3_A3A3;
/// A switch's track when off, and the scrollbar.
const TRACK: u32 = 0x3A_3A3A;
/// The ring of a radio button that is not chosen.
const RING: u32 = 0x6B_6B6B;
const KNOB: u32 = 0xFF_FFFF;
/// Pitot's color: the overlay marks the player with it; here it marks what is on or chosen.
const AMBER: u32 = 0xFF_AA33;
const AMBER_HOVER: u32 = 0xFF_B954;
const AMBER_ACTIVE: u32 = 0xE8_9A2E;
/// The close button under the pointer and pressed: the red of Windows 11's own title bar, which people look for
/// there, rather than the palette's red for a loss.
const CLOSE_HOVER: u32 = 0xC4_2B1C;
const CLOSE_PRESSED: u32 = 0xA3_2418;
const GAIN: u32 = 0x5C_C98F;
const LOSS: u32 = 0xEE_6B60;

fn hsla(color: u32) -> Hsla {
    rgb(color).into()
}

/// Sets the component library's theme to the window's look: the dark theme with Pitot's colors, font, and corners.
pub fn apply(cx: &mut App) {
    // Loads the dark theme; the colors are set over it in a second update, as `Theme::update` asks.
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = FONT.into();
        theme.font_size = px(14.0);
        theme.radius = px(4.0);
        theme.radius_lg = px(4.0);
        theme.shadow = false;
        let c = &mut theme.colors;
        c.background = hsla(SURFACE);
        c.foreground = hsla(TEXT);
        c.muted = hsla(CARD);
        c.muted_foreground = hsla(DIM);
        c.border = hsla(LINE);
        c.input = hsla(RING);
        c.ring = hsla(AMBER);
        c.primary = hsla(AMBER);
        c.primary_hover = hsla(AMBER_HOVER);
        c.primary_active = hsla(AMBER_ACTIVE);
        c.primary_foreground = hsla(SURFACE);
        c.secondary = hsla(CARD);
        c.secondary_hover = hsla(HOVER);
        c.secondary_active = hsla(PRESSED);
        c.secondary_foreground = hsla(TEXT);
        // Buttons take colors of their own, not the ones above.
        c.button = hsla(CARD);
        c.button_hover = hsla(HOVER);
        c.button_active = hsla(PRESSED);
        c.button_foreground = hsla(TEXT);
        c.button_primary = hsla(AMBER);
        c.button_primary_hover = hsla(AMBER_HOVER);
        c.button_primary_active = hsla(AMBER_ACTIVE);
        c.button_primary_foreground = hsla(SURFACE);
        c.accent = hsla(HOVER);
        c.accent_foreground = hsla(TEXT);
        c.switch = hsla(TRACK);
        c.switch_thumb = hsla(KNOB);
        c.slider_bar = hsla(AMBER);
        c.slider_thumb = hsla(KNOB);
        c.success = hsla(GAIN);
        c.danger = hsla(LOSS);
        c.scrollbar = hsla(SURFACE);
        c.scrollbar_thumb = hsla(TRACK);
        c.scrollbar_thumb_hover = hsla(DIM);
        c.popover = hsla(CARD);
        c.popover_foreground = hsla(TEXT);
    });
}

pub fn background() -> Rgba {
    rgb(SURFACE)
}

pub fn card() -> Rgba {
    rgb(CARD)
}

pub fn hover() -> Rgba {
    rgb(HOVER)
}

pub fn pressed() -> Rgba {
    rgb(PRESSED)
}

pub fn line() -> Rgba {
    rgb(LINE)
}

pub fn text() -> Rgba {
    rgb(TEXT)
}

pub fn text_dim() -> Rgba {
    rgb(DIM)
}

pub fn close_hover() -> Rgba {
    rgb(CLOSE_HOVER)
}

pub fn close_pressed() -> Rgba {
    rgb(CLOSE_PRESSED)
}

pub fn running() -> Rgba {
    rgb(GAIN)
}

pub fn stopped() -> Rgba {
    rgb(LOSS)
}

/// The chosen row of a set of choices: a band of the accent, as the overlay marks the player's row.
pub fn chosen() -> Hsla {
    hsla(AMBER).opacity(0.14)
}

pub fn title_size() -> Pixels {
    px(18.0)
}

pub fn text_size() -> Pixels {
    px(14.0)
}

pub fn small_size() -> Pixels {
    px(12.0)
}

/// The title bar's first line, with the title and the minimize and close buttons: as tall as Windows 11's own
/// title bar.
pub fn title_bar_height() -> Pixels {
    px(32.0)
}

/// Space from the window's edges to the content.
pub fn gutter() -> Pixels {
    px(16.0)
}

/// Space inside a row, around its text and control.
pub fn row_padding() -> Pixels {
    px(12.0)
}

pub fn radius() -> Pixels {
    px(4.0)
}
