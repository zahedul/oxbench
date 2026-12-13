//! Phosphor icon glyphs (MIT, bundled in `assets/fonts/Phosphor.ttf`).
//! Codepoints come from Phosphor's regular weight. Draw them with `icon_text` or
//! `fonts::icon_font`; text fonts would show unrelated glyphs at these codepoints.

use eframe::egui::RichText;

use super::fonts::icon_family;

pub fn icon_text(icon: &str) -> RichText {
    RichText::new(icon).family(icon_family())
}

pub const ARROWS_CLOCKWISE: &str = "\u{E094}";
pub const ARROW_SQUARE_OUT: &str = "\u{E5DE}";
pub const CALENDAR_BLANK: &str = "\u{E10A}";
pub const CARET_DOWN: &str = "\u{E136}";
pub const CARET_RIGHT: &str = "\u{E13A}";
pub const CERTIFICATE: &str = "\u{E766}";
pub const CHECK: &str = "\u{E182}";
pub const CHECK_CIRCLE: &str = "\u{E184}";
pub const CIRCLE_HALF: &str = "\u{E18C}";
pub const CLOCK: &str = "\u{E19A}";
pub const CLOUD: &str = "\u{E1AA}";
pub const COPY: &str = "\u{E1CA}";
pub const DATABASE: &str = "\u{E1DE}";
pub const DOWNLOAD_SIMPLE: &str = "\u{E20C}";
pub const ENVELOPE_SIMPLE: &str = "\u{E214}";
pub const ERASER: &str = "\u{E21E}";
pub const EYE: &str = "\u{E220}";
pub const EYE_SLASH: &str = "\u{E224}";
pub const FILE_TEXT: &str = "\u{E23A}";
pub const FOLDER_OPEN: &str = "\u{E256}";
pub const GEAR_SIX: &str = "\u{E272}";
pub const KEY: &str = "\u{E2D6}";
pub const LIGHTNING: &str = "\u{E2DE}";
pub const LINK: &str = "\u{E2E2}";
pub const LOCK: &str = "\u{E2FA}";
pub const LOCK_SIMPLE: &str = "\u{E308}";
pub const MAGNIFYING_GLASS: &str = "\u{E30C}";
pub const MOON: &str = "\u{E330}";
pub const NOTE: &str = "\u{E348}";
pub const PLUS: &str = "\u{E3D4}";
pub const STACK: &str = "\u{E466}";
pub const STAR: &str = "\u{E46A}";
pub const SUN: &str = "\u{E472}";
pub const TERMINAL_WINDOW: &str = "\u{EAE8}";
pub const TEXT_T: &str = "\u{E48A}";
pub const TRASH: &str = "\u{E4A6}";
pub const UPLOAD_SIMPLE: &str = "\u{E4C0}";
pub const USER: &str = "\u{E4C2}";
pub const VAULT: &str = "\u{E76E}";
pub const WARNING: &str = "\u{E4E0}";
pub const WARNING_CIRCLE: &str = "\u{E4E2}";
pub const WIFI_HIGH: &str = "\u{E4EA}";
pub const X: &str = "\u{E4F6}";
