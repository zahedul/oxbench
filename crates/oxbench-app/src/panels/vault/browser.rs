//! The open vault, as designed: a toolbar with search, Lock now and New item over three columns:
//! types and tags, the items sorted by last used, and the selected item.

use std::collections::HashSet;

use eframe::egui;

use super::Session;
use super::detail::{DetailAction, show_detail};
use super::editor::{Draft, EditorAction, show_editor};
use crate::backend::vault::entries::{Entry, EntryKind};
use crate::components::chip::show_chip;
use crate::components::glyph_tile::{TileSize, TileTone, paint_glyph_tile};
use crate::components::icon_button::{icon_label_button, primary_button};
use crate::components::panel_card::{BodyPadding, show_panel_card};
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::search_field::show_search_field;
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::panels::markdown::PreviewState;
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const TYPES_WIDTH: f32 = 200.0;
const ITEMS_WIDTH: f32 = 330.0;
const PANE_GAP: f32 = 14.0;
const ITEM_ROW_HEIGHT: f32 = 58.0;
const SEARCH_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);

/// How the open vault is being browsed. Forgotten when it locks.
#[derive(Default)]
pub struct Browser {
    kind: Option<EntryKind>,
    tag: Option<String>,
    pub(super) query: String,
    selected: Option<String>,
    pub(super) draft: Option<Draft>,
    /// Secret fields shown in plain text, by entry id and field index.
    pub(super) revealed: HashSet<(String, usize)>,
    /// The selected item's notes, rendered as Markdown.
    notes_view: PreviewState,
}

/// What the browser did this frame, for the tool to save and report.
#[derive(Default)]
pub struct BrowserOutcome {
    pub is_changed: bool,
    pub message: Option<String>,
    pub wants_lock: bool,
}

pub fn show_browser(
    ui: &mut egui::Ui,
    session: &mut Session,
    notice: Option<&(StatusTone, String)>,
) -> BrowserOutcome {
    let mut outcome = BrowserOutcome::default();
    if session.browser.draft.is_some() {
        if let Some((tone, message)) = notice {
            show_status(ui, *tone, message);
            ui.add_space(10.0);
        }
        show_editor_page(ui, session, &mut outcome);
        return outcome;
    }
    show_toolbar(ui, session, &mut outcome);
    if let Some((tone, message)) = notice {
        ui.add_space(8.0);
        show_status(ui, *tone, message);
    }
    ui.add_space(14.0);
    let height = ui.available_height().max(200.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = PANE_GAP;
        show_types_pane(ui, session, egui::vec2(TYPES_WIDTH, height));
        show_items_pane(ui, session, egui::vec2(ITEMS_WIDTH, height));
        show_detail_card(
            ui,
            session,
            egui::vec2(ui.available_width(), height),
            &mut outcome,
        );
    });
    outcome
}

fn show_toolbar(ui: &mut egui::Ui, session: &mut Session, outcome: &mut BrowserOutcome) {
    let browser = &mut session.browser;
    let count = session.contents.entries.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let actions_width = 250.0;
        ui.allocate_ui(
            egui::vec2(ui.available_width() - actions_width, 34.0),
            |ui| {
                let hint = format!("Search {count} items");
                let search = show_search_field(ui, &mut browser.query, &hint, 14.0);
                if ui.input_mut(|input| input.consume_shortcut(&SEARCH_SHORTCUT)) {
                    search.request_focus();
                }
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(primary_button(ui, "+ New item"))
                .on_hover_text("Add a login, key or secret")
                .clicked()
            {
                let kind = browser.kind.unwrap_or(EntryKind::Login);
                browser.draft = Some(Draft::new_entry(kind));
            }
            let lock_shortcut = ui.ctx().format_shortcut(&super::LOCK_SHORTCUT);
            if ui
                .add(icon_label_button(icons::LOCK, "Lock now"))
                .on_hover_text(format!("Lock the vault ({lock_shortcut})"))
                .clicked()
            {
                outcome.wants_lock = true;
            }
        });
    });
}

fn show_types_pane(ui: &mut egui::Ui, session: &mut Session, size: egui::Vec2) {
    let contents = &session.contents;
    let browser = &mut session.browser;
    show_panel_card(
        ui,
        "vault_types",
        size,
        BodyPadding::Padded,
        browser,
        |ui, _| {
            show_section_title(ui, "Types");
        },
        |ui, browser| {
            egui::ScrollArea::vertical()
                .id_salt("vault_types_scroll")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if show_type_row(
                        ui,
                        "All items",
                        contents.entries.len(),
                        browser.kind.is_none(),
                    ) {
                        browser.kind = None;
                    }
                    for kind in EntryKind::ALL {
                        let is_selected = browser.kind == Some(kind);
                        if show_type_row(ui, kind.plural(), contents.count_of(kind), is_selected) {
                            browser.kind = Some(kind);
                        }
                    }
                    let tags = contents.tags();
                    if tags.is_empty() {
                        return;
                    }
                    ui.add_space(18.0);
                    show_caps_label(ui, "Tags");
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for tag in tags {
                            let is_selected = browser.tag.as_deref() == Some(tag.as_str());
                            if show_chip(ui, &tag, is_selected).clicked() {
                                browser.tag = if is_selected { None } else { Some(tag) };
                            }
                        }
                    });
                });
        },
    );
}

fn show_type_row(ui: &mut egui::Ui, label: &str, count: usize, is_selected: bool) -> bool {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, label));
    let (fill, weight, color) = if is_selected {
        (palette.accent_soft, Weight::Semibold, palette.accent_text)
    } else if response.hovered() {
        (palette.hover_tint, Weight::Regular, palette.text)
    } else {
        (egui::Color32::TRANSPARENT, Weight::Regular, palette.text)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8, fill);
    painter.text(
        rect.left_center() + egui::vec2(10.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        text_font(13.5, weight),
        color,
    );
    painter.text(
        rect.right_center() - egui::vec2(10.0, 0.0),
        egui::Align2::RIGHT_CENTER,
        count.to_string(),
        mono_font(12.0, Weight::Medium),
        palette.text_weak,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn show_items_pane(ui: &mut egui::Ui, session: &mut Session, size: egui::Vec2) {
    let contents = &session.contents;
    let browser = &mut session.browser;
    let listed: Vec<&Entry> = contents.list(browser.kind, browser.tag.as_deref(), &browser.query);
    let is_selection_listed = browser
        .selected
        .as_ref()
        .is_some_and(|id| listed.iter().any(|entry| &entry.id == id));
    if !is_selection_listed {
        browser.selected = listed.first().map(|entry| entry.id.clone());
    }
    show_panel_card(
        ui,
        "vault_items",
        size,
        BodyPadding::EdgeToEdge,
        browser,
        |ui, _| {
            show_section_title(ui, "Items");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("Sorted by last used")
                        .font(text_font(12.0, Weight::Regular))
                        .color(Palette::of(ui).text_weak),
                );
            });
        },
        |ui, browser| {
            if listed.is_empty() {
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let hint = if contents.entries.is_empty() {
                        "No items yet. Add one with + New item."
                    } else {
                        "Nothing matches."
                    };
                    ui.weak(hint);
                });
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt("vault_items_scroll")
                .auto_shrink(false)
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            for entry in &listed {
                                let is_selected =
                                    browser.selected.as_deref() == Some(entry.id.as_str());
                                if show_item_row(ui, entry, is_selected) {
                                    browser.selected = Some(entry.id.clone());
                                    browser.draft = None;
                                }
                            }
                        });
                });
        },
    );
}

fn show_item_row(ui: &mut egui::Ui, entry: &Entry, is_selected: bool) -> bool {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ITEM_ROW_HEIGHT),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, &entry.name)
    });
    let (fill, border) = if is_selected {
        (palette.accent_soft, palette.accent)
    } else if response.hovered() {
        (palette.hover_tint, egui::Color32::TRANSPARENT)
    } else {
        (egui::Color32::TRANSPARENT, egui::Color32::TRANSPARENT)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        10,
        fill,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let tile = egui::Rect::from_center_size(
        rect.left_center() + egui::vec2(10.0 + TileSize::Medium.side() / 2.0, 0.0),
        egui::vec2(TileSize::Medium.side(), TileSize::Medium.side()),
    );
    paint_glyph_tile(
        painter,
        tile,
        kind_glyph(entry.kind),
        TileSize::Medium,
        TileTone::Quiet,
        &palette,
    );
    let text_left = tile.right() + 12.0;
    let pill = entry
        .environment()
        .or_else(|| entry.tags.first().map(String::as_str));
    let tag_width = pill.map_or(0.0, |_| 70.0);
    let text_width = (rect.right() - 10.0 - tag_width - text_left).max(40.0);
    let name = one_line(
        painter,
        entry.name.clone(),
        text_font(13.5, Weight::Semibold),
        palette.text_strong,
        text_width,
    );
    let summary = one_line(
        painter,
        entry.summary(),
        mono_font(11.5, Weight::Regular),
        palette.text_weak,
        text_width,
    );
    painter.galley(
        egui::pos2(text_left, rect.center().y - 17.0),
        name,
        palette.text_strong,
    );
    painter.galley(
        egui::pos2(text_left, rect.center().y + 2.0),
        summary,
        palette.text_weak,
    );
    if let Some(tag) = pill {
        let mut tag_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_max(
                    egui::pos2(rect.right() - 10.0 - tag_width, rect.top()),
                    egui::pos2(rect.right() - 10.0, rect.bottom()),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        show_tone_pill(&mut tag_ui, tag, tag_tone(tag));
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// One line of text, cut short with an ellipsis when it doesn't fit `width`.
fn one_line(
    painter: &egui::Painter,
    text: String,
    font: egui::FontId,
    color: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, font, color, width);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

fn show_editor_page(ui: &mut egui::Ui, session: &mut Session, outcome: &mut BrowserOutcome) {
    let Some(draft) = session.browser.draft.as_mut() else {
        return;
    };
    match show_editor(ui, draft) {
        Some(EditorAction::Save(entry)) => {
            let id = entry.id.clone();
            let name = entry.name.clone();
            match session.contents.find_mut(&id) {
                Some(saved) => *saved = entry,
                None => session.contents.entries.push(entry),
            }
            session.browser.selected = Some(id);
            session.browser.draft = None;
            outcome.is_changed = true;
            outcome.message = Some(format!("Saved \"{name}\"."));
        }
        Some(EditorAction::Delete(id)) => {
            let name = session
                .contents
                .entries
                .iter()
                .find(|entry| entry.id == id)
                .map_or_else(String::new, |entry| entry.name.clone());
            session.contents.entries.retain(|entry| entry.id != id);
            session.browser.draft = None;
            session.browser.selected = None;
            outcome.is_changed = true;
            outcome.message = Some(format!("Deleted \"{name}\"."));
        }
        Some(EditorAction::Copied(what)) => {
            outcome.message = Some(format!(
                "Copied {what}. It is cleared from the clipboard after 30 seconds."
            ));
        }
        Some(EditorAction::Cancel) => session.browser.draft = None,
        None => {}
    }
}

fn show_detail_card(
    ui: &mut egui::Ui,
    session: &mut Session,
    size: egui::Vec2,
    outcome: &mut BrowserOutcome,
) {
    let selected = session.browser.selected.clone();
    let entry = selected
        .as_deref()
        .and_then(|id| session.contents.entries.iter().find(|entry| entry.id == id));
    let Some(entry) = entry else {
        show_panel_card(
            ui,
            "vault_detail_empty",
            size,
            BodyPadding::Padded,
            &mut (),
            |ui, ()| {
                show_section_title(ui, "Details");
            },
            |ui, ()| {
                ui.weak("Select an item to see its details.");
            },
        );
        return;
    };
    let mut action = None;
    let contents = &session.contents;
    let browser = &mut session.browser;
    show_panel_card(
        ui,
        "vault_detail",
        size,
        BodyPadding::Padded,
        browser,
        |ui, _| {
            show_section_title(ui, &entry.name);
        },
        |ui, browser| {
            action = show_detail(
                ui,
                entry,
                contents,
                &mut browser.revealed,
                &mut browser.notes_view,
            );
        },
    );
    let entry_id = entry.id.clone();
    match action {
        Some(DetailAction::Edit) => {
            session.browser.draft = Some(Draft::editing(entry));
        }
        Some(DetailAction::Copied(label)) => {
            if let Some(entry) = session.contents.find_mut(&entry_id) {
                entry.last_used_at = chrono::Utc::now().timestamp();
            }
            outcome.is_changed = true;
            outcome.message = Some(format!(
                "Copied {label}. It is cleared from the clipboard after 30 seconds."
            ));
        }
        None => {}
    }
}

fn show_caps_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(mono_font(11.0, Weight::Medium))
            .color(Palette::of(ui).text_weak),
    );
}

/// The icon that stands for a kind of entry, in tiles and the type list.
pub const fn kind_glyph(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Login => icons::USER,
        EntryKind::ApiKey => icons::KEY,
        EntryKind::SshKey => icons::TERMINAL_WINDOW,
        EntryKind::Database => icons::DATABASE,
        EntryKind::Cloud => icons::CLOUD,
        EntryKind::EnvFile => icons::FILE_TEXT,
        EntryKind::Certificate => icons::CERTIFICATE,
        EntryKind::Wifi => icons::WIFI_HIGH,
        EntryKind::SecureNote => icons::NOTE,
    }
}

fn tag_tone(tag: &str) -> PillTone {
    match tag {
        "prod" | "production" => PillTone::Error,
        "staging" => PillTone::Warning,
        _ => PillTone::Neutral,
    }
}
