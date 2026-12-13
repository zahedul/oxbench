use eframe::egui::{self, Color32};

/// Colour tokens. Widgets read these instead of hard-coding colours, so both themes stay
/// consistent. The light theme is warm paper with a green accent; the dark theme is near-black
/// with an orange accent and a mint "offline" signal.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    /// The window behind everything, under its dots or grid.
    pub canvas: Color32,
    /// The pattern drawn over the canvas: dots in light, grid lines in dark.
    pub canvas_pattern: Color32,
    /// Soft glows painted onto the canvas corners.
    pub glow_primary: Color32,
    pub glow_secondary: Color32,
    pub glow_tertiary: Color32,
    pub sidebar: Color32,
    pub sidebar_border: Color32,
    /// Cards and tool tiles that float on the canvas.
    pub card: Color32,
    pub card_border: Color32,
    pub card_shadow: Color32,
    /// Cards and tool tiles in the light theme's frosted-glass look (see `style::glass`).
    pub card_glass: Color32,
    /// Opaque fill for menus and the command palette.
    pub background: Color32,
    /// Inputs.
    pub surface: Color32,
    pub surface_hover: Color32,
    /// Buttons.
    pub button: Color32,
    pub button_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    /// Lines between rows of values.
    pub divider: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub text_weak: Color32,
    /// Group labels, version numbers and other small print.
    pub text_faint: Color32,
    pub nav_text: Color32,
    pub tile: Color32,
    pub tile_text: Color32,
    pub accent: Color32,
    /// Text and icons in the accent colour, a shade that reads well on `accent_soft`.
    pub accent_text: Color32,
    /// Accent tint for selected rows, tiles and highlights.
    pub accent_soft: Color32,
    pub accent_border: Color32,
    /// Text on a solid accent fill.
    pub on_accent: Color32,
    /// Hover tint for sidebar rows and segmented controls.
    pub hover_tint: Color32,
    /// The track behind a segmented control.
    pub track: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub success_text: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub error_soft: Color32,
    pub syntax_key: Color32,
    pub syntax_punctuation: Color32,
    pub syntax_string: Color32,
    pub syntax_number: Color32,
    pub syntax_bool: Color32,
    pub syntax_null: Color32,
    /// Row tints for compared text, with a stronger shade for the exact words that changed.
    pub diff_added: Color32,
    pub diff_added_strong: Color32,
    pub diff_removed: Color32,
    pub diff_removed_strong: Color32,
}

/// `Color32` stores premultiplied alpha; this takes the plain colour and its opacity.
const fn translucent(r: u8, g: u8, b: u8, alpha: u8) -> Color32 {
    const fn premultiply(channel: u8, alpha: u8) -> u8 {
        // Fits in a u8: the product is at most 255 * 255, divided by 255.
        #[allow(clippy::cast_possible_truncation, reason = "the result is at most 255")]
        let value = ((channel as u16 * alpha as u16 + 127) / 255) as u8;
        value
    }
    Color32::from_rgba_premultiplied(
        premultiply(r, alpha),
        premultiply(g, alpha),
        premultiply(b, alpha),
        alpha,
    )
}

/// Opacity in thousandths, so `opacity(580)` reads like the design's CSS `0.58`.
const fn opacity(fraction_of_1000: u32) -> u8 {
    #[allow(clippy::cast_possible_truncation, reason = "at most 255")]
    let value = ((fraction_of_1000 * 255 + 500) / 1000) as u8;
    value
}

const fn white(fraction_of_1000: u32) -> Color32 {
    translucent(255, 255, 255, opacity(fraction_of_1000))
}

pub const LIGHT: Palette = Palette {
    is_dark: false,
    canvas: Color32::from_rgb(0xF4, 0xF2, 0xEC),
    canvas_pattern: translucent(10, 94, 77, opacity(130)),
    glow_primary: Color32::from_rgb(0xE9, 0xE2, 0xD2),
    glow_secondary: Color32::from_rgb(0xCF, 0xE7, 0xDF),
    glow_tertiary: Color32::from_rgb(0xF1, 0xDF, 0xD0),
    sidebar: white(580),
    sidebar_border: translucent(20, 20, 31, opacity(80)),
    card: white(800),
    card_border: translucent(23, 32, 29, opacity(80)),
    card_shadow: translucent(23, 32, 29, opacity(50)),
    card_glass: white(420),
    background: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface: Color32::from_rgb(0xFB, 0xFC, 0xFB),
    surface_hover: Color32::from_rgb(0xEE, 0xF1, 0xEF),
    button: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    button_hover: Color32::from_rgb(0xF2, 0xF5, 0xF3),
    border: Color32::from_rgb(0xDA, 0xDF, 0xDD),
    border_strong: Color32::from_rgb(0xC3, 0xCB, 0xC8),
    divider: Color32::from_rgb(0xE6, 0xEA, 0xE8),
    text: Color32::from_rgb(0x17, 0x20, 0x1D),
    text_strong: Color32::from_rgb(0x14, 0x14, 0x1F),
    text_weak: Color32::from_rgb(0x4A, 0x57, 0x53),
    text_faint: Color32::from_rgb(0x62, 0x62, 0x7A),
    nav_text: Color32::from_rgb(0x2E, 0x2E, 0x40),
    tile: Color32::from_rgb(0xEC, 0xEC, 0xF3),
    tile_text: Color32::from_rgb(0x3A, 0x3A, 0x4D),
    accent: Color32::from_rgb(0x0E, 0x7C, 0x66),
    accent_text: Color32::from_rgb(0x0A, 0x5E, 0x4D),
    accent_soft: Color32::from_rgb(0xE1, 0xF0, 0xEB),
    accent_border: translucent(10, 94, 77, opacity(350)),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    hover_tint: translucent(23, 32, 29, opacity(50)),
    track: translucent(23, 32, 29, opacity(70)),
    success: Color32::from_rgb(0x12, 0x87, 0x5A),
    success_soft: Color32::from_rgb(0xE3, 0xF6, 0xEE),
    success_text: Color32::from_rgb(0x0B, 0x6B, 0x45),
    error: Color32::from_rgb(0xC8, 0x3A, 0x32),
    warning: Color32::from_rgb(0xA8, 0x6A, 0x0C),
    error_soft: Color32::from_rgb(0xFB, 0xE9, 0xE7),
    syntax_key: Color32::from_rgb(0x1D, 0x4E, 0xD8),
    syntax_punctuation: Color32::from_rgb(0x5C, 0x5C, 0x70),
    syntax_string: Color32::from_rgb(0x0B, 0x6B, 0x45),
    syntax_number: Color32::from_rgb(0x7B, 0x3F, 0xC4),
    syntax_bool: Color32::from_rgb(0xB4, 0x54, 0x0A),
    syntax_null: Color32::from_rgb(0x62, 0x62, 0x7A),
    diff_added: Color32::from_rgb(0xDD, 0xF2, 0xE6),
    diff_added_strong: Color32::from_rgb(0xAF, 0xDF, 0xC2),
    diff_removed: Color32::from_rgb(0xFB, 0xE6, 0xDD),
    diff_removed_strong: Color32::from_rgb(0xF3, 0xBF, 0xAA),
};

pub const DARK: Palette = Palette {
    is_dark: true,
    canvas: Color32::from_rgb(0x09, 0x0A, 0x0D),
    canvas_pattern: white(30),
    glow_primary: translucent(255, 106, 61, opacity(200)),
    glow_secondary: translucent(92, 255, 200, opacity(80)),
    glow_tertiary: Color32::TRANSPARENT,
    sidebar: translucent(10, 12, 15, opacity(720)),
    sidebar_border: white(80),
    card: white(45),
    card_border: white(90),
    card_shadow: translucent(0, 0, 0, opacity(300)),
    card_glass: white(45),
    background: Color32::from_rgb(0x12, 0x15, 0x1A),
    surface: translucent(0, 0, 0, opacity(350)),
    surface_hover: white(80),
    button: white(50),
    button_hover: white(90),
    border: white(130),
    border_strong: white(200),
    divider: white(70),
    text: Color32::from_rgb(0xE8, 0xEC, 0xEF),
    text_strong: Color32::from_rgb(0xF7, 0xF9, 0xFA),
    text_weak: Color32::from_rgb(0x9A, 0xA4, 0xAB),
    text_faint: Color32::from_rgb(0x8A, 0x94, 0x9B),
    nav_text: Color32::from_rgb(0xC9, 0xD1, 0xD6),
    tile: white(70),
    tile_text: Color32::from_rgb(0xC9, 0xD1, 0xD6),
    accent: Color32::from_rgb(0xFF, 0x6A, 0x3D),
    accent_text: Color32::from_rgb(0xFF, 0x8A, 0x63),
    accent_soft: translucent(255, 106, 61, opacity(140)),
    accent_border: translucent(255, 106, 61, opacity(400)),
    on_accent: Color32::from_rgb(0x0B, 0x0D, 0x10),
    hover_tint: white(50),
    track: white(60),
    success: Color32::from_rgb(0x5C, 0xFF, 0xC8),
    success_soft: translucent(92, 255, 200, opacity(120)),
    success_text: Color32::from_rgb(0x5C, 0xFF, 0xC8),
    error: Color32::from_rgb(0xFF, 0x7A, 0x7A),
    warning: Color32::from_rgb(0xF2, 0xC0, 0x5C),
    error_soft: translucent(255, 122, 122, opacity(120)),
    syntax_key: Color32::from_rgb(0x7C, 0xC4, 0xFF),
    syntax_punctuation: Color32::from_rgb(0x9A, 0xA4, 0xAB),
    syntax_string: Color32::from_rgb(0x5C, 0xFF, 0xC8),
    syntax_number: Color32::from_rgb(0xC3, 0xA6, 0xFF),
    syntax_bool: Color32::from_rgb(0xFF, 0xB8, 0x6B),
    syntax_null: Color32::from_rgb(0x8A, 0x94, 0x9B),
    diff_added: translucent(92, 255, 200, opacity(130)),
    diff_added_strong: translucent(92, 255, 200, opacity(300)),
    diff_removed: translucent(255, 90, 90, opacity(160)),
    diff_removed_strong: translucent(255, 90, 90, opacity(360)),
};

impl Palette {
    pub const fn for_dark_mode(is_dark: bool) -> Palette {
        if is_dark { DARK } else { LIGHT }
    }

    pub fn of(ui: &egui::Ui) -> Palette {
        Palette::for_dark_mode(ui.visuals().dark_mode)
    }

    pub fn of_context(ctx: &egui::Context) -> Palette {
        Palette::for_dark_mode(ctx.theme() == egui::Theme::Dark)
    }
}
