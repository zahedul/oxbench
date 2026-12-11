//! The app frame around the tools. Each part reports what the user did as a `ShellAction`,
//! and `OxbenchApp` applies them in one place.

pub mod command_palette;
pub mod header;
pub mod home;
pub mod settings_menu;
pub mod sidebar;
pub mod theme;

use eframe::egui::{Key, ThemePreference};

use crate::registry::ToolId;
use crate::settings::Settings;
use crate::workspace::{HomeLayout, SidebarSection};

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
pub enum ShellAction {
    OpenTool(ToolId),
    ShowHome,
    ToggleFavorite(ToolId),
    ToggleSection(SidebarSection),
    OpenPalette,
    SetTheme(ThemePreference),
    SetHomeLayout(HomeLayout),
    ChangeSettings(Settings),
    CheckForUpdates,
}
