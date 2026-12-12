//! A card split into a title bar and a body, for editors and results that fill their space.

use eframe::egui::{self, Sense, Stroke, UiBuilder};

use crate::components::card::card_shadow;
use crate::style::palette::Palette;

const RADIUS: u8 = 12;
const HEADER_HEIGHT: f32 = 44.0;
const HEADER_PADDING_LEFT: f32 = 16.0;
const HEADER_PADDING_RIGHT: f32 = 12.0;
const BODY_PADDING: egui::Margin = egui::Margin::symmetric(16, 14);

/// Whether the body gets the card's inner padding. Editors that pad themselves go edge to edge.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BodyPadding {
    Padded,
    EdgeToEdge,
}

/// Draws a card of exactly `size`. The header lays out left to right and is vertically centred.
/// Both parts get `state`, so they can each change it.
pub fn show_panel_card<S: ?Sized>(
    ui: &mut egui::Ui,
    id_salt: &str,
    size: egui::Vec2,
    body_padding: BodyPadding,
    state: &mut S,
    add_header: impl FnOnce(&mut egui::Ui, &mut S),
    add_body: impl FnOnce(&mut egui::Ui, &mut S),
) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.add(card_shadow(&palette).as_shape(rect, f32::from(RADIUS)));
    painter.rect(
        rect,
        RADIUS,
        palette.card,
        Stroke::new(1.0, palette.card_border),
        egui::StrokeKind::Inside,
    );
    let divider_y = rect.top() + HEADER_HEIGHT;
    painter.hline(
        rect.x_range().shrink(1.0),
        divider_y,
        Stroke::new(1.0, palette.card_border),
    );

    let header = egui::Rect::from_min_max(
        egui::pos2(rect.left() + HEADER_PADDING_LEFT, rect.top()),
        egui::pos2(rect.right() - HEADER_PADDING_RIGHT, divider_y),
    );
    let mut header_ui = ui.new_child(
        UiBuilder::new()
            .id_salt((id_salt, "header"))
            .max_rect(header)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    add_header(&mut header_ui, state);

    let mut body = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, divider_y + 1.0),
        egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0),
    );
    if body_padding == BodyPadding::Padded {
        body -= BODY_PADDING;
    }
    let mut body_ui = ui.new_child(
        UiBuilder::new()
            .id_salt((id_salt, "body"))
            .max_rect(body)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    body_ui.set_clip_rect(body.intersect(ui.clip_rect()));
    add_body(&mut body_ui, state);
}
