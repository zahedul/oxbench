//! The native window around the app. On macOS the content runs under a transparent title bar,
//! with the traffic-light buttons over the sidebar, as in Finder and Notes. Other platforms
//! keep their usual title bar.

use eframe::egui::{self, ThemePreference};

/// Room at the top of the sidebar for the traffic-light buttons, which sit over the content.
#[cfg(target_os = "macos")]
pub const TITLEBAR_INSET: f32 = 30.0;
#[cfg(not(target_os = "macos"))]
pub const TITLEBAR_INSET: f32 = 0.0;

#[cfg(target_os = "macos")]
pub fn style_viewport(viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
    viewport
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
}

#[cfg(not(target_os = "macos"))]
pub fn style_viewport(viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
    viewport
}

/// The traffic-light buttons follow the window's appearance, not egui's, so the two are kept in step.
pub fn match_window_theme(ctx: &egui::Context, theme: ThemePreference) {
    let system_theme = match theme {
        ThemePreference::Dark => egui::SystemTheme::Dark,
        ThemePreference::Light => egui::SystemTheme::Light,
        ThemePreference::System => egui::SystemTheme::SystemDefault,
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(system_theme));
}

/// Lets an empty strip of the window move it, and zoom it on a double click, as a title bar
/// would. Call before drawing the strip's own widgets, so they stay clickable on top of it.
pub fn make_window_draggable(ui: &egui::Ui, rect: egui::Rect, id_salt: &str) {
    let response = ui.interact(
        rect,
        ui.scope_id().with(id_salt),
        egui::Sense::click_and_drag(),
    );
    if response.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        let is_maximized = ui
            .ctx()
            .input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }
}
