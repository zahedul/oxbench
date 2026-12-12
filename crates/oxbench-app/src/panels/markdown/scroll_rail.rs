//! The preview's scrollbar: a thin rail, always shown, with a tick where each section starts and
//! an accent thumb that can be dragged. Clicking the rail moves the thumb there.

use eframe::egui::{self, Sense, Stroke};

use crate::style::palette::Palette;

/// Room kept free on the right of the page for the rail.
pub const RAIL_GUTTER: i8 = 26;
const RAIL_INSET_Y: f32 = 12.0;
const THUMB_WIDTH: f32 = 6.0;
const THUMB_WIDTH_ACTIVE: f32 = 8.0;
const MIN_THUMB_HEIGHT: f32 = 32.0;
const TICK_WIDTH: f32 = 8.0;

/// Where the page is scrolled and how big it is, all in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollMetrics {
    pub offset: f32,
    pub view_height: f32,
    pub content_height: f32,
}

impl ScrollMetrics {
    fn max_offset(self) -> f32 {
        (self.content_height - self.view_height).max(0.0)
    }

    pub fn is_scrollable(self) -> bool {
        self.max_offset() > 0.5
    }

    /// How far through the page the reader is, from 0 to 1.
    pub fn read_fraction(self) -> f32 {
        if !self.is_scrollable() {
            return 1.0;
        }
        (self.offset / self.max_offset()).clamp(0.0, 1.0)
    }
}

/// The thumb's top and height on a rail `rail_height` tall.
pub fn thumb_span(metrics: ScrollMetrics, rail_height: f32) -> (f32, f32) {
    let visible_share = (metrics.view_height / metrics.content_height).min(1.0);
    let height =
        (rail_height * visible_share).clamp(MIN_THUMB_HEIGHT.min(rail_height), rail_height);
    let top = (rail_height - height) * metrics.read_fraction();
    (top, height)
}

/// Draws the rail in the gutter on the right of `view_rect`. `section_tops` are where sections
/// start, measured from the top of the page. Returns the offset to scroll to, if the user moved
/// the thumb.
pub fn show_scroll_rail(
    ui: &mut egui::Ui,
    view_rect: egui::Rect,
    metrics: ScrollMetrics,
    section_tops: &[f32],
) -> Option<f32> {
    if !metrics.is_scrollable() {
        return None;
    }
    let gutter = egui::Rect::from_min_max(
        egui::pos2(view_rect.right() - f32::from(RAIL_GUTTER), view_rect.top()),
        view_rect.right_bottom(),
    );
    let rail = egui::Rect::from_x_y_ranges(
        gutter.x_range(),
        (gutter.top() + RAIL_INSET_Y)..=(gutter.bottom() - RAIL_INSET_Y),
    );
    let response = ui
        .interact(
            gutter,
            ui.scope_id().with("markdown_scroll_rail"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::Default);
    let (thumb_top, thumb_height) = thumb_span(metrics, rail.height());
    paint_rail(
        ui,
        rail,
        metrics,
        section_tops,
        (thumb_top, thumb_height),
        response.hovered() || response.dragged(),
    );

    let travel = rail.height() - thumb_height;
    if travel <= 0.0 {
        return None;
    }
    let points_per_rail_point = metrics.max_offset() / travel;
    if response.dragged() {
        let moved = response.drag_delta().y * points_per_rail_point;
        if moved != 0.0 {
            return Some((metrics.offset + moved).clamp(0.0, metrics.max_offset()));
        }
    }
    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let thumb_top_wanted = pointer.y - rail.top() - thumb_height / 2.0;
        return Some((thumb_top_wanted * points_per_rail_point).clamp(0.0, metrics.max_offset()));
    }
    None
}

fn paint_rail(
    ui: &egui::Ui,
    rail: egui::Rect,
    metrics: ScrollMetrics,
    section_tops: &[f32],
    (thumb_top, thumb_height): (f32, f32),
    is_active: bool,
) {
    let palette = Palette::of(ui);
    let painter = ui.painter();
    let center_x = rail.center().x;
    painter.vline(center_x, rail.y_range(), Stroke::new(1.0, palette.divider));
    for top in section_tops {
        let y = rail.top() + rail.height() * (top / metrics.content_height).clamp(0.0, 1.0);
        painter.hline(
            (center_x - TICK_WIDTH / 2.0)..=(center_x + TICK_WIDTH / 2.0),
            y,
            Stroke::new(1.0, palette.border_strong),
        );
    }
    let width = if is_active {
        THUMB_WIDTH_ACTIVE
    } else {
        THUMB_WIDTH
    };
    let thumb = egui::Rect::from_center_size(
        egui::pos2(center_x, rail.top() + thumb_top + thumb_height / 2.0),
        egui::vec2(width, thumb_height),
    );
    painter.rect_filled(thumb, width / 2.0, palette.accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(offset: f32) -> ScrollMetrics {
        ScrollMetrics {
            offset,
            view_height: 500.0,
            content_height: 2000.0,
        }
    }

    #[test]
    fn the_thumb_shows_the_visible_share_of_the_page() {
        assert_eq!(thumb_span(metrics(0.0), 400.0), (0.0, 100.0));
        assert_eq!(thumb_span(metrics(1500.0), 400.0), (300.0, 100.0));
        assert_eq!(thumb_span(metrics(750.0), 400.0), (150.0, 100.0));
    }

    #[test]
    fn a_long_page_keeps_a_thumb_big_enough_to_grab() {
        let long = ScrollMetrics {
            offset: 0.0,
            view_height: 500.0,
            content_height: 500_000.0,
        };
        assert_eq!(thumb_span(long, 400.0).1, MIN_THUMB_HEIGHT);
    }

    #[test]
    fn reading_progress_runs_from_zero_to_one() {
        assert!(metrics(0.0).read_fraction().abs() < f32::EPSILON);
        assert!((metrics(1500.0).read_fraction() - 1.0).abs() < f32::EPSILON);
        let short = ScrollMetrics {
            offset: 0.0,
            view_height: 500.0,
            content_height: 300.0,
        };
        assert!(!short.is_scrollable());
        assert!((short.read_fraction() - 1.0).abs() < f32::EPSILON);
    }
}
