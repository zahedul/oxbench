use eframe::egui;

/// A tool's top row, such as view tabs on the left and actions on the right. Actions run
/// right to left, so add the rightmost first.
pub fn show_tool_header(
    ui: &mut egui::Ui,
    add_left: impl FnOnce(&mut egui::Ui),
    add_actions: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        add_left(ui);
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            add_actions,
        );
    });
    ui.add_space(14.0);
}
