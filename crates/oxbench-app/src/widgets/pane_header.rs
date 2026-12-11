use eframe::egui;

use crate::widgets::section_title::show_section_title;

pub const PANE_HEADER_HEIGHT: f32 = 36.0;

/// A fixed-height title row with actions on the right, so side-by-side panes line up.
pub fn show_pane_header(ui: &mut egui::Ui, title: &str, add_actions: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), PANE_HEADER_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            show_section_title(ui, title);
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                add_actions,
            );
        },
    );
}
