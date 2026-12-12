//! The artwork behind the home screen's banner: a soft wash, contour lines like a topographic
//! map, and low waves along the bottom. It is drawn from shapes rather than shipped as a
//! picture, so it stays sharp at any window size and follows the theme.

use std::f32::consts::TAU;

use eframe::egui::{Color32, Mesh, Pos2, Rect, Shape, Stroke, StrokeKind};

use super::palette::Palette;

pub const BANNER_RADIUS: f32 = 22.0;
/// Width of the vertical strips the wash and waves are built from.
const COLUMN_STEP: f32 = 4.0;
const CONTOUR_COUNT: u16 = 10;
const CONTOUR_POINTS: u16 = 180;
const BRAND_ORANGE: Color32 = Color32::from_rgb(0xE2, 0x7B, 0x50);

struct ArtColors {
    wash_start: Color32,
    wash_end: Color32,
    contour: Color32,
    back_wave: Color32,
    front_wave: Color32,
    border: Color32,
}

impl ArtColors {
    fn of(palette: &Palette) -> Self {
        if palette.is_dark {
            Self {
                wash_start: Color32::from_rgb(0x11, 0x12, 0x14),
                wash_end: Color32::from_rgb(0x2B, 0x17, 0x10),
                contour: palette.accent.gamma_multiply(0.24),
                back_wave: palette.success.gamma_multiply(0.05),
                front_wave: palette.accent.gamma_multiply(0.12),
                border: palette.card_border,
            }
        } else {
            Self {
                wash_start: Color32::from_rgb(0xEC, 0xF4, 0xEF),
                wash_end: Color32::from_rgb(0xF9, 0xE9, 0xDD),
                contour: palette.accent.gamma_multiply(0.17),
                back_wave: palette.accent.gamma_multiply(0.07),
                front_wave: BRAND_ORANGE.gamma_multiply(0.13),
                border: palette.card_border,
            }
        }
    }
}

/// Everything painted behind the banner at `rect`, as one shape.
pub fn hero_art(rect: Rect, palette: &Palette) -> Shape {
    let colors = ArtColors::of(palette);
    let mut shapes = vec![paint_wash(rect, &colors)];
    shapes.extend(contour_lines(rect, colors.contour));
    shapes.push(wave(
        rect,
        Wave {
            level: 0.8,
            height: 9.0,
            cycles: 1.2,
            phase: 0.0,
        },
        colors.back_wave,
    ));
    shapes.push(wave(
        rect,
        Wave {
            level: 0.9,
            height: 6.0,
            cycles: 1.8,
            phase: 1.7,
        },
        colors.front_wave,
    ));
    shapes.push(Shape::rect_stroke(
        rect,
        BANNER_RADIUS,
        Stroke::new(1.0, colors.border),
        StrokeKind::Inside,
    ));
    Shape::Vec(shapes)
}

/// A diagonal fade from a cool tint on the left to a warm one on the right.
fn paint_wash(rect: Rect, colors: &ArtColors) -> Shape {
    let columns = column_positions(rect).map(|x| {
        let (top, bottom) = column_span(rect, x);
        let across = (x - rect.left()) / rect.width();
        (
            (
                Pos2::new(x, top),
                mix(colors.wash_start, colors.wash_end, across * 0.8),
            ),
            (
                Pos2::new(x, bottom),
                mix(colors.wash_start, colors.wash_end, across * 0.8 + 0.2),
            ),
        )
    });
    Shape::mesh(strip_mesh(columns))
}

#[derive(Clone, Copy)]
struct Wave {
    /// Resting height as a fraction of the banner, from the top.
    level: f32,
    height: f32,
    /// Full waves across the banner.
    cycles: f32,
    phase: f32,
}

/// A filled wave from its crest down to the banner's bottom edge.
fn wave(rect: Rect, shape: Wave, color: Color32) -> Shape {
    let columns = column_positions(rect).map(|x| {
        let (top, bottom) = column_span(rect, x);
        let across = (x - rect.left()) / rect.width();
        let crest = rect.top()
            + rect.height() * shape.level
            + shape.height * (shape.phase + across * TAU * shape.cycles).sin();
        let crest = crest.clamp(top, bottom);
        ((Pos2::new(x, crest), color), (Pos2::new(x, bottom), color))
    });
    Shape::mesh(strip_mesh(columns))
}

/// Wobbly rings around a point near the right edge, fading as they spread out.
fn contour_lines(rect: Rect, color: Color32) -> Vec<Shape> {
    let center = Pos2::new(
        rect.right() - rect.width() * 0.15,
        rect.center().y + rect.height() * 0.08,
    );
    let mut shapes = Vec::new();
    for ring in 0..CONTOUR_COUNT {
        let ring_f = f32::from(ring);
        let radius = 30.0 + ring_f * 24.0;
        let fade = 1.0 - ring_f / f32::from(CONTOUR_COUNT) * 0.65;
        let stroke = Stroke::new(1.0, color.gamma_multiply(fade));
        let points = (0..=CONTOUR_POINTS).map(|step| {
            let angle = TAU * f32::from(step) / f32::from(CONTOUR_POINTS);
            let wobble = 1.0
                + 0.07 * (3.0 * angle + ring_f * 0.5).sin()
                + 0.04 * (5.0 * angle - ring_f * 0.8).cos();
            center + eframe::egui::vec2(angle.cos() * 1.3, angle.sin()) * radius * wobble
        });
        shapes.extend(
            runs_inside(rect, points)
                .into_iter()
                .map(|run| Shape::line(run, stroke)),
        );
    }
    shapes
}

/// Splits a line into the stretches that fall inside the rounded banner.
fn runs_inside(rect: Rect, points: impl Iterator<Item = Pos2>) -> Vec<Vec<Pos2>> {
    let inner = rect.shrink(1.0);
    let mut runs = Vec::new();
    let mut current = Vec::new();
    for point in points {
        let is_inside = inner.x_range().contains(point.x) && {
            let (top, bottom) = column_span(inner, point.x);
            (top..=bottom).contains(&point.y)
        };
        if is_inside {
            current.push(point);
        } else if !current.is_empty() {
            runs.push(std::mem::take(&mut current));
        }
    }
    runs.push(current);
    runs.retain(|run| run.len() > 1);
    runs
}

/// The top and bottom of the rounded banner at `x`, which pull in at the corners.
fn column_span(rect: Rect, x: f32) -> (f32, f32) {
    let corner_distance = (rect.left() + BANNER_RADIUS - x)
        .max(x - (rect.right() - BANNER_RADIUS))
        .clamp(0.0, BANNER_RADIUS);
    let inset = BANNER_RADIUS - (BANNER_RADIUS.powi(2) - corner_distance.powi(2)).sqrt();
    (rect.top() + inset, rect.bottom() - inset)
}

fn column_positions(rect: Rect) -> impl Iterator<Item = f32> {
    let mut x = rect.left();
    std::iter::from_fn(move || {
        if x > rect.right() {
            return None;
        }
        let current = x;
        x = if x < rect.right() {
            (x + COLUMN_STEP).min(rect.right())
        } else {
            f32::INFINITY
        };
        Some(current)
    })
}

type Vertex = (Pos2, Color32);

/// Joins each column's top and bottom vertex to the next column's with two triangles.
fn strip_mesh(columns: impl Iterator<Item = (Vertex, Vertex)>) -> Mesh {
    let mut mesh = Mesh::default();
    for (index, ((top, top_color), (bottom, bottom_color))) in columns.enumerate() {
        mesh.colored_vertex(top, top_color);
        mesh.colored_vertex(bottom, bottom_color);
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
    mesh
}

/// A straight blend of two colours; `amount` 0 gives `from`, 1 gives `to`.
fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);
    let [r, g, b, a] = std::array::from_fn(|channel| {
        let start = f32::from(from.to_array()[channel]);
        let end = f32::from(to.to_array()[channel]);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the blend of two bytes stays within 0..=255"
        )]
        let blended = (start + (end - start) * amount).round() as u8;
        blended
    });
    Color32::from_rgba_premultiplied(r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_cover_the_whole_width_once() {
        let rect = Rect::from_min_max(Pos2::new(10.0, 0.0), Pos2::new(21.0, 5.0));
        let columns: Vec<f32> = column_positions(rect).collect();
        assert_eq!(columns, [10.0, 14.0, 18.0, 21.0]);
    }

    #[test]
    fn corners_pull_the_span_in() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(200.0, 100.0));
        assert_eq!(column_span(rect, 100.0), (0.0, 100.0));
        assert_eq!(
            column_span(rect, 0.0),
            (BANNER_RADIUS, 100.0 - BANNER_RADIUS)
        );
    }

    #[test]
    fn lines_are_cut_where_they_leave_the_banner() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(200.0, 100.0));
        let points = [50.0, 60.0, 300.0, 70.0, 80.0].map(|x| Pos2::new(x, 50.0));
        let runs = runs_inside(rect, points.into_iter());
        assert_eq!(runs.len(), 2);
    }
}
