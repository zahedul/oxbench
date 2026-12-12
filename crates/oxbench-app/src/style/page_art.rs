//! Artwork across the whole content area: contour lines like a topographic map and low waves
//! along the bottom. Every page places them differently, so each tool has its own backdrop.
//! Home's tool cards carry a small piece of the same contours.
//! It is drawn from shapes rather than shipped as a picture, so it stays sharp at any window
//! size and follows the theme.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke};

use super::palette::Palette;

const CONTOUR_COUNT: u16 = 13;
const CONTOUR_SPACING: f32 = 30.0;
const CONTOUR_POINTS: u16 = 200;
const CARD_CONTOUR_COUNT: u16 = 8;
const CARD_CONTOUR_SPACING: f32 = 15.0;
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

/// Contour rings peeking in from a card's right edge, cut to its rounded corners. `card` picks
/// where they sit, so neighbouring cards differ.
pub fn paint_card_art(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    palette: &Palette,
    card: usize,
    is_hovered: bool,
) {
    let strength = if is_hovered { 2.8 } else { 2.0 };
    let color = ArtColors::of(palette).contour.gamma_multiply(strength);
    let variation = page_variation(card + 3);
    let (_, down) = CONTOUR_CENTRES[card % CONTOUR_CENTRES.len()];
    let center = Pos2::new(rect.right() - 8.0, rect.top() + rect.height() * down);
    let rings = Rings {
        count: CARD_CONTOUR_COUNT,
        first_radius: 10.0,
        spacing: CARD_CONTOUR_SPACING,
    };
    let lines = ring_points(center, rings, variation).map(|(points, fade)| {
        runs_inside_rounded(rect.shrink(1.0), radius, points)
            .into_iter()
            .map(move |run| Shape::line(run, Stroke::new(1.0, color.gamma_multiply(fade))))
    });
    painter.extend(lines.flatten());
}

#[derive(Clone, Copy)]
struct Rings {
    count: u16,
    first_radius: f32,
    spacing: f32,
}

/// Wobbly rings around `center`, fading as they spread out.
fn contour_lines(center: Pos2, variation: f32, color: Color32) -> Vec<Shape> {
    let rings = Rings {
        count: CONTOUR_COUNT,
        first_radius: 26.0,
        spacing: CONTOUR_SPACING,
    };
    ring_points(center, rings, variation)
        .map(|(points, fade)| Shape::line(points, Stroke::new(1.0, color.gamma_multiply(fade))))
        .collect()
}

/// Each ring's outline and how strongly to draw it.
fn ring_points(
    center: Pos2,
    rings: Rings,
    variation: f32,
) -> impl Iterator<Item = (Vec<Pos2>, f32)> {
    (0..rings.count).map(move |ring| {
        let ring_f = f32::from(ring);
        let radius = rings.first_radius + ring_f * rings.spacing;
        let fade = 1.0 - ring_f / f32::from(rings.count) * 0.7;
        let points = (0..=CONTOUR_POINTS)
            .map(|step| {
                let angle = TAU * f32::from(step) / f32::from(CONTOUR_POINTS);
                let wobble = 1.0
                    + 0.07 * (3.0 * angle + ring_f * 0.5 + variation).sin()
                    + 0.04 * (5.0 * angle - ring_f * 0.8 - variation).cos();
                center + egui::vec2(angle.cos() * 1.3, angle.sin()) * radius * wobble
            })
            .collect();
        (points, fade)
    })
}

/// Splits a line into the stretches inside a rectangle with rounded corners.
fn runs_inside_rounded(rect: Rect, radius: f32, points: Vec<Pos2>) -> Vec<Vec<Pos2>> {
    let mut runs = Vec::new();
    let mut current = Vec::new();
    for point in points {
        if is_inside_rounded(rect, radius, point) {
            current.push(point);
        } else if !current.is_empty() {
            runs.push(std::mem::take(&mut current));
        }
    }
    runs.push(current);
    runs.retain(|run| run.len() > 1);
    runs
}

fn is_inside_rounded(rect: Rect, radius: f32, point: Pos2) -> bool {
    if !rect.contains(point) {
        return false;
    }
    let corner_x = (rect.left() + radius - point.x).max(point.x - (rect.right() - radius));
    let corner_y = (rect.top() + radius - point.y).max(point.y - (rect.bottom() - radius));
    if corner_x <= 0.0 || corner_y <= 0.0 {
        return true;
    }
    egui::vec2(corner_x, corner_y).length() <= radius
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
    fn lines_are_cut_at_rounded_corners() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(100.0, 50.0));
        assert!(is_inside_rounded(rect, 10.0, Pos2::new(50.0, 1.0)));
        assert!(!is_inside_rounded(rect, 10.0, Pos2::new(1.0, 1.0)));
        let points = [20.0, 30.0, 150.0, 40.0, 60.0].map(|x| Pos2::new(x, 25.0));
        assert_eq!(runs_inside_rounded(rect, 10.0, points.to_vec()).len(), 2);
    }

    #[test]
    fn neighbouring_pages_look_different() {
        assert_ne!(CONTOUR_CENTRES[0], CONTOUR_CENTRES[1]);
        assert!((page_variation(1) - page_variation(0)).abs() > 0.5);
    }
}
