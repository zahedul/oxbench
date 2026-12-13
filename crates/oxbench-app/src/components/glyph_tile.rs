//! The small marks that stand for each tool on a rounded tile: monospace letters such as `{ }` or
//! `JWT`, or a single icon.

use eframe::egui::{self, Align2, Rect, Shadow, Stroke};

use crate::style::fonts::{Weight, icon_font, mono_font};
use crate::style::palette::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSize {
    /// Sidebar rows.
    Small,
    /// Home list rows.
    Medium,
    /// Home cards and tool headers.
    Large,
}

impl TileSize {
    pub const fn side(self) -> f32 {
        match self {
            TileSize::Small => 22.0,
            TileSize::Medium => 32.0,
            TileSize::Large => 44.0,
        }
    }

    const fn radius(self) -> f32 {
        match self {
            TileSize::Small => 6.0,
            TileSize::Medium => 9.0,
            TileSize::Large => 11.0,
        }
    }

    const fn font_size(self) -> f32 {
        match self {
            TileSize::Small => 9.5,
            TileSize::Medium => 11.5,
            TileSize::Large => 13.0,
        }
    }
}

/// How a tile is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileTone {
    /// Grey, for sidebar rows that are not selected.
    Quiet,
    /// Solid accent, for the selected sidebar row.
    Solid,
    /// Accent tint, for cards and headers.
    Tinted,
}

pub fn paint_glyph_tile(
    painter: &egui::Painter,
    rect: Rect,
    glyph: &str,
    size: TileSize,
    tone: TileTone,
    palette: &Palette,
) {
    let radius = size.radius();
    let (fill, text) = match tone {
        TileTone::Quiet => (palette.tile, palette.tile_text),
        TileTone::Solid => (palette.accent, palette.on_accent),
        TileTone::Tinted => (palette.accent_soft, palette.accent_text),
    };
    if tone == TileTone::Tinted && palette.is_dark && size == TileSize::Large {
        let glow = Shadow {
            offset: [0, 0],
            blur: 20,
            spread: 0,
            color: palette.accent.gamma_multiply(0.22),
        };
        painter.add(glow.as_shape(rect, radius));
    }
    painter.rect_filled(rect, radius, fill);
    if tone == TileTone::Tinted && palette.is_dark {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, palette.accent_border),
            egui::StrokeKind::Inside,
        );
    }
    let font = if is_icon_glyph(glyph) {
        icon_font(size.font_size() * ICON_SCALE)
    } else {
        mono_font(size.font_size(), Weight::Semibold)
    };
    painter.text(rect.center(), Align2::CENTER_CENTER, glyph, font, text);
}

/// Icons are drawn larger than letters so they fill the tile about as much.
const ICON_SCALE: f32 = 1.5;

/// A single Phosphor glyph, which sits in Unicode's private use area, rather than letters.
fn is_icon_glyph(glyph: &str) -> bool {
    let mut characters = glyph.chars();
    matches!(
        (characters.next(), characters.next()),
        (Some('\u{E000}'..='\u{F8FF}'), None)
    )
}

/// Allocates a tile in the layout and paints it.
pub fn show_glyph_tile(ui: &mut egui::Ui, glyph: &str, size: TileSize, tone: TileTone) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(size.side(), size.side()), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_glyph_tile(ui.painter(), rect, glyph, size, tone, &Palette::of(ui));
    }
}
