#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Embeds a file from the repository's `assets/` folder, named relative to that folder, such as
/// `asset_bytes!("icons/32x32.png")`. The path starts from this crate's own folder, so it stays
/// right wherever the calling file sits. Declared before the modules so they can all use it.
macro_rules! asset_bytes {
    ($path:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/", $path))
    };
}

mod app;
mod backend;
mod components;
mod panels;
mod style;
#[cfg(test)]
mod test_support;

use app::OxbenchApp;

pub const APP_NAME: &str = "Oxbench";
const WINDOW_ICON_PNG: &[u8] = asset_bytes!("icons/256x256.png");

fn main() -> eframe::Result {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([720.0, 480.0]);
    viewport = style::window::style_viewport(viewport);
    match eframe::icon_data::from_png_bytes(WINDOW_ICON_PNG) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        // The window still works without its icon, so this is reported rather than fatal.
        Err(error) => eprintln!("{APP_NAME}: the window icon couldn't be loaded: {error}"),
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|creation_context| Ok(Box::new(OxbenchApp::with_desktop(creation_context)))),
    )
}
