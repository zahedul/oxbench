//! Artwork across the whole content area: contour lines like a topographic map and low waves
//! along the bottom. Every page places them differently, so each tool has its own backdrop.
//! It is drawn from shapes rather than shipped as a picture, so it stays sharp at any window
//! size and follows the theme.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke};

use super::palette::Palette;

const CONTOUR_COUNT: u16 = 13;
const CONTOUR_SPACING: f32 = 30.0;
const CONTOUR_POINTS: u16 = 200;
/// Width of the vertical strips the waves are built from.
const COLUMN_STEP: f32 = 6.0;
const BRAND_ORANGE: Color32 = Color32::from_rgb(0xE2, 0x7B, 0x50);
/// Where each page centres its contours, as fractions of the content area. Kept to the right,
/// away from where titles and forms start.
const CONTOUR_CENTRES: [(f32, f32); 5] = [
    (0.86, 0.26),
    (0.9, 0.78),
    (0.78, 0.12),
    (0.94, 0.5),
    (0.72, 0.92),
];

struct ArtColors {
    contour: Color32,
    back_wave: Color32,
    front_wave: Color32,
}

impl ArtColors {
    fn of(palette: &Palette) -> Self {
        if palette.is_dark {
            Self {
                contour: palette.accent.gamma_multiply(0.2),
                back_wave: palette.success.gamma_multiply(0.035),
                front_wave: palette.accent.gamma_multiply(0.07),
            }
        } else {
            Self {
                contour: palette.accent.gamma_multiply(0.15),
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

/// Paints the artwork for `page` (0 for home, then one per tool) over `area`.
pub fn paint_page_art(painter: &egui::Painter, area: Rect, palette: &Palette, page: usize) {
    let painter = painter.with_clip_rect(area);
    let colors = ArtColors::of(palette);
    let (across, down) = CONTOUR_CENTRES[page % CONTOUR_CENTRES.len()];
    let center = Pos2::new(
        area.left() + area.width() * across,
        area.top() + area.height() * down,
    );
    let variation = page_variation(page);
    painter.extend(contour_lines(center, variation, colors.contour));
    painter.add(wave(
        area,
        Wave {
            rise: 70.0,
            height: 14.0,
            cycles: 1.1,
            phase: variation,
        },
        colors.back_wave,
    ));
    painter.add(wave(
        area,
        Wave {
            rise: 38.0,
            height: 10.0,
            cycles: 1.7,
            phase: variation * 1.6 + 1.7,
        },
        colors.front_wave,
    ));
}

#[allow(
    clippy::cast_precision_loss,
    reason = "there are fewer than twenty pages"
)]
fn page_variation(page: usize) -> f32 {
    page as f32 * 0.9
}

/// Wobbly rings around `center`, fading as they spread out.
fn contour_lines(center: Pos2, variation: f32, color: Color32) -> Vec<Shape> {
    (0..CONTOUR_COUNT)
        .map(|ring| {
            let ring_f = f32::from(ring);
            let radius = 26.0 + ring_f * CONTOUR_SPACING;
            let fade = 1.0 - ring_f / f32::from(CONTOUR_COUNT) * 0.7;
            let points = (0..=CONTOUR_POINTS)
                .map(|step| {
                    let angle = TAU * f32::from(step) / f32::from(CONTOUR_POINTS);
                    let wobble = 1.0
                        + 0.07 * (3.0 * angle + ring_f * 0.5 + variation).sin()
                        + 0.04 * (5.0 * angle - ring_f * 0.8 - variation).cos();
                    center + egui::vec2(angle.cos() * 1.3, angle.sin()) * radius * wobble
                })
                .collect();
            Shape::line(points, Stroke::new(1.0, color.gamma_multiply(fade)))
        })
        .collect()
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

    #[test]
    fn neighbouring_pages_look_different() {
        assert_ne!(CONTOUR_CENTRES[0], CONTOUR_CENTRES[1]);
        assert!((page_variation(1) - page_variation(0)).abs() > 0.5);
    }
}
