//! Artwork across the whole content area: a large line drawing of what the page is for, and
//! low waves along the bottom. Home's tool cards carry the same drawing in miniature. It is
//! drawn from shapes rather than shipped as a picture, so it stays sharp at any window size
//! and follows the theme.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke};

use super::motifs::{Motif, motif_shapes};
use super::palette::Palette;

/// Width of the vertical strips the waves are built from.
const COLUMN_STEP: f32 = 6.0;
const BRAND_ORANGE: Color32 = Color32::from_rgb(0xE2, 0x7B, 0x50);
const PAGE_MOTIF_MAX_SIDE: f32 = 340.0;
const PAGE_MOTIF_STROKE: f32 = 1.6;
const CARD_MOTIF_SIDE: f32 = 50.0;
/// Space a card keeps free for its drawing, from its right padding inwards.
pub const CARD_ART_WIDTH: f32 = 62.0;
/// From the card's right edge to the drawing's centre.
const CARD_MOTIF_INSET: f32 = 44.0;
const CARD_MOTIF_STROKE: f32 = 1.3;

struct ArtColors {
    motif: Color32,
    card_motif: Color32,
    back_wave: Color32,
    front_wave: Color32,
}

impl ArtColors {
    fn of(palette: &Palette) -> Self {
        if palette.is_dark {
            Self {
                motif: palette.accent.gamma_multiply(0.2),
                card_motif: palette.accent.gamma_multiply(0.38),
                back_wave: palette.success.gamma_multiply(0.035),
                front_wave: palette.accent.gamma_multiply(0.07),
            }
        } else {
            Self {
                motif: palette.accent.gamma_multiply(0.16),
                card_motif: palette.accent.gamma_multiply(0.3),
                back_wave: palette.accent.gamma_multiply(0.05),
                front_wave: BRAND_ORANGE.gamma_multiply(0.09),
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Wave {
    /// Height of the resting line above the bottom edge.
    rise: f32,
    height: f32,
    /// Full waves across the area.
    cycles: f32,
    phase: f32,
}

/// Paints the artwork for the page showing `motif` over `area`. `page` shifts the waves so
/// each page's differ.
pub fn paint_page_art(
    painter: &egui::Painter,
    area: Rect,
    palette: &Palette,
    motif: Motif,
    page: usize,
) {
    let painter = painter.with_clip_rect(area);
    let colors = ArtColors::of(palette);
    // Anchored to the bottom-right corner, where most pages have space below their cards.
    let side = (area.height() * 0.5).min(PAGE_MOTIF_MAX_SIDE);
    let frame = Rect::from_center_size(
        Pos2::new(area.right() - side * 0.5, area.bottom() - side * 0.55),
        egui::vec2(side, side),
    );
    painter.extend(motif_shapes(
        motif,
        frame,
        Stroke::new(PAGE_MOTIF_STROKE, colors.motif),
    ));
    painter.extend(wave_shapes(area, palette, page));
}

/// The waves along the bottom of `area`. Cards draw them again under their frost.
pub fn wave_shapes(area: Rect, palette: &Palette, page: usize) -> [Shape; 2] {
    let colors = ArtColors::of(palette);
    let variation = page_variation(page);
    [
        wave(
            area,
            Wave {
                rise: 70.0,
                height: 14.0,
                cycles: 1.1,
                phase: variation,
            },
            colors.back_wave,
        ),
        wave(
            area,
            Wave {
                rise: 38.0,
                height: 10.0,
                cycles: 1.7,
                phase: variation * 1.6 + 1.7,
            },
            colors.front_wave,
        ),
    ]
}

/// The tool's drawing in miniature at a card's right edge, stronger while hovered.
pub fn paint_card_art(
    painter: &egui::Painter,
    card: Rect,
    palette: &Palette,
    motif: Motif,
    is_hovered: bool,
) {
    let color = ArtColors::of(palette).card_motif;
    let color = if is_hovered {
        color.gamma_multiply(1.6)
    } else {
        color
    };
    let frame = Rect::from_center_size(
        Pos2::new(card.right() - CARD_MOTIF_INSET, card.center().y),
        egui::vec2(CARD_MOTIF_SIDE, CARD_MOTIF_SIDE),
    );
    painter.extend(motif_shapes(
        motif,
        frame,
        Stroke::new(CARD_MOTIF_STROKE, color),
    ));
}

#[allow(
    clippy::cast_precision_loss,
    reason = "there are fewer than twenty pages"
)]
fn page_variation(page: usize) -> f32 {
    page as f32 * 0.9
}

/// A filled wave from its crest down to the bottom edge.
fn wave(area: Rect, shape: Wave, color: Color32) -> Shape {
    let mut mesh = Mesh::default();
    for (index, x) in column_positions(area).enumerate() {
        let across = (x - area.left()) / area.width();
        let crest = area.bottom() - shape.rise
            + shape.height * (shape.phase + across * TAU * shape.cycles).sin();
        mesh.colored_vertex(Pos2::new(x, crest), color);
        mesh.colored_vertex(Pos2::new(x, area.bottom()), color);
        let Some(previous) = u32::try_from(index).ok().and_then(|i| i.checked_sub(1)) else {
            continue;
        };
        let (a, b, c, d) = (
            previous * 2,
            previous * 2 + 1,
            previous * 2 + 2,
            previous * 2 + 3,
        );
        mesh.add_triangle(a, b, c);
        mesh.add_triangle(b, d, c);
    }
    Shape::mesh(mesh)
}

fn column_positions(area: Rect) -> impl Iterator<Item = f32> {
    let mut x = area.left();
    std::iter::from_fn(move || {
        if x > area.right() {
            return None;
        }
        let current = x;
        x = if x < area.right() {
            (x + COLUMN_STEP).min(area.right())
        } else {
            f32::INFINITY
        };
        Some(current)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_cover_the_whole_width_once() {
        let area = Rect::from_min_max(Pos2::new(10.0, 0.0), Pos2::new(23.0, 5.0));
        let columns: Vec<f32> = column_positions(area).collect();
        assert_eq!(columns, [10.0, 16.0, 22.0, 23.0]);
    }
}
