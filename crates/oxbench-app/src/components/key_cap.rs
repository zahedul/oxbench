//! A keyboard key drawn as a small cap, such as ⌘K or esc.

use eframe::egui;

use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const HEIGHT: f32 = 22.0;
const PADDING_X: f32 = 7.0;
const MIN_WIDTH: f32 = 22.0;

pub fn show_key_cap(ui: &mut egui::Ui, keys: &str) -> egui::Response {
    let palette = Palette::of(ui);
    let galley = ui.painter().layout_no_wrap(
        keys.to_owned(),
        mono_font(12.0, Weight::Medium),
        egui::Color32::PLACEHOLDER,
    );
    let width = (galley.size().x + PADDING_X * 2.0).max(MIN_WIDTH);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, keys));
    let painter = ui.painter();
    painter.rect(
        rect,
        6,
        palette.card,
        egui::Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, palette.text);
    response
}
