use eframe::egui;

/// One tool's UI. Each open tab owns its tool, so inputs survive tab switches.
pub trait Tool {
    fn ui(&mut self, ui: &mut egui::Ui);

    /// Runs every frame for each open tool, shown or not, for work that can't wait until the
    /// tool is shown again.
    fn background(&mut self, _ctx: &egui::Context) {}
}
