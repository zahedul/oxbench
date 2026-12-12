//! What the user did in the app frame or on the home panel, reported as an `AppAction` so
//! `OxbenchApp` applies every change in one place.

use eframe::egui::{Key, ThemePreference};

use crate::backend::settings::Settings;
use crate::backend::workspace::SidebarSection;
use crate::panels::registry::ToolId;

/// ⌘1 to ⌘9 open the favorites in order.
pub const FAVORITE_KEYS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppAction {
    OpenTool(ToolId),
    ShowHome,
    ToggleFavorite(ToolId),
    ToggleSection(SidebarSection),
    OpenPalette,
    SetTheme(ThemePreference),
    ChangeSettings(Settings),
    CheckForUpdates,
}
