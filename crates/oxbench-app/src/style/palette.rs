use eframe::egui::{self, Color32};

use crate::registry::Category;

/// Colour tokens. Widgets read these instead of hard-coding colours, so both themes stay consistent.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The window itself: behind the sidebar and around the floating content panel.
    pub canvas: Color32,
    /// The floating content panel behind tools.
    pub background: Color32,
    /// Cards and grouped areas inside the content panel.
    pub panel: Color32,
    /// Inputs, cards, buttons.
    pub surface: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub text_weak: Color32,
    pub accent: Color32,
    /// Accent tint for selected rows and highlights.
    pub accent_soft: Color32,
    /// Soft, see-through row tints that sit lightly on the sidebar.
    pub sidebar_hover: Color32,
    pub sidebar_selected: Color32,
    /// The small rounded squares behind sidebar and home-screen icons.
    pub tile: Color32,
    pub tile_border: Color32,
    /// Soft shadow under raised surfaces.
    pub shadow: Color32,
    pub success: Color32,
    pub error: Color32,
    pub warning: Color32,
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

pub const DARK: Palette = Palette {
    canvas: Color32::from_rgb(0x12, 0x14, 0x18),
    background: Color32::from_rgb(0x1A, 0x1D, 0x23),
    panel: Color32::from_rgb(0x21, 0x25, 0x2C),
    surface: Color32::from_rgb(0x27, 0x2B, 0x33),
    surface_hover: Color32::from_rgb(0x2F, 0x34, 0x3E),
    border: Color32::from_rgb(0x2B, 0x30, 0x39),
    border_strong: Color32::from_rgb(0x3B, 0x41, 0x4E),
    text: Color32::from_rgb(0xD5, 0xD9, 0xE0),
    text_strong: Color32::from_rgb(0xF2, 0xF4, 0xF7),
    text_weak: Color32::from_rgb(0x86, 0x8E, 0x9C),
    accent: Color32::from_rgb(0x8B, 0x93, 0xFF),
    accent_soft: Color32::from_rgb(0x2C, 0x2F, 0x52),
    sidebar_hover: Color32::from_rgba_premultiplied(12, 12, 12, 12),
    sidebar_selected: Color32::from_rgb(0x24, 0x28, 0x30),
    tile: Color32::from_rgb(0x26, 0x2A, 0x32),
    tile_border: Color32::from_rgb(0x33, 0x38, 0x42),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 90),
    success: Color32::from_rgb(0x5C, 0xD1, 0x8C),
    error: Color32::from_rgb(0xF2, 0x7A, 0x7A),
    warning: Color32::from_rgb(0xF2, 0xC0, 0x5C),
    syntax_string: Color32::from_rgb(0x9C, 0xD6, 0x8A),
    syntax_number: Color32::from_rgb(0x7C, 0xB7, 0xFF),
    syntax_bool: Color32::from_rgb(0xF0, 0xA3, 0x6E),
    syntax_null: Color32::from_rgb(0x8A, 0x91, 0x9E),
    diff_added: Color32::from_rgb(0x19, 0x2B, 0x23),
    diff_added_strong: Color32::from_rgb(0x23, 0x55, 0x3B),
    diff_removed: Color32::from_rgb(0x30, 0x1D, 0x21),
    diff_removed_strong: Color32::from_rgb(0x66, 0x2B, 0x31),
};

pub const LIGHT: Palette = Palette {
    canvas: Color32::from_rgb(0xE9, 0xED, 0xF1),
    background: Color32::from_rgb(0xFC, 0xFC, 0xFD),
    panel: Color32::from_rgb(0xF4, 0xF6, 0xF8),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_hover: Color32::from_rgb(0xEE, 0xF1, 0xF4),
    border: Color32::from_rgb(0xE3, 0xE7, 0xEC),
    border_strong: Color32::from_rgb(0xCB, 0xD1, 0xD9),
    text: Color32::from_rgb(0x2B, 0x30, 0x3A),
    text_strong: Color32::from_rgb(0x11, 0x14, 0x1A),
    text_weak: Color32::from_rgb(0x6B, 0x72, 0x80),
    accent: Color32::from_rgb(0x4F, 0x5B, 0xD5),
    accent_soft: Color32::from_rgb(0xE6, 0xE8, 0xFB),
    sidebar_hover: Color32::from_rgba_premultiplied(110, 110, 110, 110),
    sidebar_selected: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    tile: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    tile_border: Color32::from_rgb(0xDF, 0xE4, 0xEA),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 22),
    success: Color32::from_rgb(0x1F, 0x8F, 0x52),
    error: Color32::from_rgb(0xD0, 0x3B, 0x3B),
    warning: Color32::from_rgb(0xB7, 0x79, 0x0F),
    syntax_string: Color32::from_rgb(0x2E, 0x7D, 0x32),
    syntax_number: Color32::from_rgb(0x1F, 0x5F, 0xBF),
    syntax_bool: Color32::from_rgb(0xB4, 0x55, 0x0B),
    syntax_null: Color32::from_rgb(0x7A, 0x80, 0x8C),
    diff_added: Color32::from_rgb(0xE9, 0xF7, 0xEE),
    diff_added_strong: Color32::from_rgb(0xB5, 0xE4, 0xC4),
    diff_removed: Color32::from_rgb(0xFD, 0xEC, 0xEC),
    diff_removed_strong: Color32::from_rgb(0xF6, 0xBF, 0xBF),
};

/// One colour per tool category, for icons. Mid-tone, so they read on light and dark tiles.
pub const fn category_tint(category: Category) -> Color32 {
    match category {
        Category::Data => Color32::from_rgb(0x3B, 0x82, 0xF6),
        Category::Time => Color32::from_rgb(0xF0, 0x8C, 0x1A),
        Category::Security => Color32::from_rgb(0x22, 0xA5, 0x5B),
        Category::Generators => Color32::from_rgb(0xDB, 0x4C, 0x94),
        Category::Text => Color32::from_rgb(0x8B, 0x5C, 0xF6),
        Category::Network => Color32::from_rgb(0x0E, 0xA5, 0xB7),
    }
}

impl Palette {
    pub const fn for_dark_mode(is_dark: bool) -> Palette {
        if is_dark { DARK } else { LIGHT }
    }

    pub fn of(ui: &egui::Ui) -> Palette {
        Palette::for_dark_mode(ui.visuals().dark_mode)
    }
}

impl Palette {
    pub fn of_context(ctx: &egui::Context) -> Palette {
        Palette::for_dark_mode(ctx.theme() == egui::Theme::Dark)
    }
}
