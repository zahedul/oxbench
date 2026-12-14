//! The open vault, as designed: a toolbar with search, Lock now and New item over three columns:
//! types and tags, the items sorted by last used, and the selected item.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use eframe::egui;

use super::Session;
use super::detail::{DetailAction, show_detail};
use super::editor::{Draft, EditorAction, show_editor};
use super::settings::Section;
use crate::backend::vault::entries::{Entry, EntryKind, VaultContents};
use crate::components::chip::show_chip;
use crate::components::glyph_tile::{TileSize, TileTone, paint_glyph_tile};
use crate::components::icon_button::{icon_label_button, primary_button, show_framed_icon_button};
use crate::components::panel_card::{BodyPadding, show_panel_card};
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::search_field::show_search_field;
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::panels::handoff::ClipForVault;
use crate::panels::markdown::PreviewState;
use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::layout::{VAULT_SINGLE_PANE_BELOW, VAULT_TYPES_PANE_FROM};
use crate::style::paint_edge_fades;
use crate::style::palette::Palette;

const TYPES_WIDTH: f32 = 200.0;
const ITEMS_WIDTH: f32 = 330.0;
const PANE_GAP: f32 = 14.0;
const ITEM_ROW_HEIGHT: f32 = 58.0;
const TOAST_DURATION: Duration = Duration::from_secs(8);
const SEARCH_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);

/// How the open vault is being browsed. Forgotten when it locks.
#[derive(Default)]
pub struct Browser {
    kind: Option<EntryKind>,
    tag: Option<String>,
    /// Only starred items are listed; the type filter is cleared while this is on.
    is_favorites_only: bool,
    pub(super) query: String,
    selected: Option<String>,
    pub(super) draft: Option<Draft>,
    /// Secret fields shown in plain text, by entry id and field index.
    pub(super) revealed: HashSet<(String, usize)>,
    /// The selected item's notes, rendered as Markdown.
    notes_view: PreviewState,
    /// Items added since the vault was opened, marked "New" in the list.
    added: HashSet<String>,
    saved_toast: Option<SavedToast>,
    /// The Saved Clips clip the open draft came from, deleted there once the draft is saved.
    moving_clip: Option<String>,
    /// In a narrow window, whether the selected item's details replace the list.
    is_detail_open: bool,
}

/// "Saved to vault · GitHub", with Undo, for a few seconds after a save.
struct SavedToast {
    id: String,
    name: String,
    /// The item as it was before the save; `None` when the save added it.
    previous: Option<Entry>,
    shown_at: Instant,
}

/// What the browser did this frame, for the tool to save and report.
impl Browser {
    /// A new secure note holding the clip, with the clip's label as its title.
    pub(super) fn open_clip_draft(&mut self, clip: ClipForVault) {
        let mut draft = Draft::new_entry(EntryKind::SecureNote);
        draft.entry.name = clip.label;
        if let Some(note) = draft
            .entry
            .fields
            .iter_mut()
            .find(|field| field.label == "Note")
        {
            note.value = clip.text;
        }
        self.draft = Some(draft);
        self.moving_clip = Some(clip.clip_id);
    }
}

#[derive(Default)]
pub struct BrowserOutcome {
    pub is_changed: bool,
    pub message: Option<String>,
    pub wants_lock: bool,
    pub open_settings: Option<Section>,
    /// A clip now saved in the vault, to delete from Saved Clips once the vault file is written.
    pub moved_clip: Option<String>,
}

pub fn show_browser(
    ui: &mut egui::Ui,
    session: &mut Session,
    notice: Option<&(StatusTone, String)>,
) -> BrowserOutcome {
    let mut outcome = BrowserOutcome::default();
    let page_rect = ui.max_rect();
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
    let width = ui.available_width();
    if width < VAULT_SINGLE_PANE_BELOW {
        show_single_pane(ui, session, egui::vec2(width, height), &mut outcome);
    } else {
        let has_types_pane = width >= VAULT_TYPES_PANE_FROM;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = PANE_GAP;
            if has_types_pane {
                show_types_pane(ui, session, egui::vec2(TYPES_WIDTH, height));
            }
            let filter = if has_types_pane {
                Filter::InTypesPane
            } else {
                Filter::Dropdown
            };
            show_items_pane(ui, session, egui::vec2(ITEMS_WIDTH, height), filter);
            show_detail_card(
                ui,
                session,
                egui::vec2(ui.available_width(), height),
                &mut outcome,
            );
        });
    }
    show_saved_toast(ui, session, page_rect, &mut outcome);
    outcome
}

/// Where the type and tag filter is shown: in its own pane, or as a dropdown over the list
/// when there is no room for the pane.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    InTypesPane,
    Dropdown,
}

/// The list, or the selected item's details with a way back, for a narrow window.
fn show_single_pane(
    ui: &mut egui::Ui,
    session: &mut Session,
    size: egui::Vec2,
    outcome: &mut BrowserOutcome,
) {
    if !(session.browser.is_detail_open && session.browser.selected.is_some()) {
        show_items_pane(ui, session, size, Filter::Dropdown);
        return;
    }
    let back = egui::Button::new(
        egui::RichText::new("‹  All items")
            .font(text_font(13.0, Weight::Medium))
            .color(Palette::of(ui).accent_text),
    )
    .frame(false);
    if ui.add(back).clicked() {
        session.browser.is_detail_open = false;
    }
    ui.add_space(6.0);
    let height = ui.available_height().max(200.0);
    show_detail_card(ui, session, egui::vec2(size.x, height), outcome);
}

/// The type and tag filter as one dropdown, for when the types pane is hidden.
fn show_filter_dropdown(ui: &mut egui::Ui, contents: &VaultContents, browser: &mut Browser) {
    let selected_text = match (&browser.tag, browser.kind) {
        (Some(tag), _) => format!("#{tag}"),
        (None, Some(kind)) => kind.plural().to_owned(),
        (None, None) if browser.is_favorites_only => "Favorites".to_owned(),
        (None, None) => "All items".to_owned(),
    };
    egui::ComboBox::from_id_salt("vault_filter")
        .selected_text(selected_text)
        .height(420.0)
        .show_ui(ui, |ui| {
            let is_everything =
                browser.kind.is_none() && browser.tag.is_none() && !browser.is_favorites_only;
            let all = format!("All items  {}", contents.entries.len());
            if ui.selectable_label(is_everything, all).clicked() {
                browser.kind = None;
                browser.tag = None;
                browser.is_favorites_only = false;
            }
            let favorites = contents.favorite_count();
            if favorites > 0 || browser.is_favorites_only {
                let is_selected = browser.tag.is_none() && browser.is_favorites_only;
                let caption = format!("Favorites  {favorites}");
                if ui.selectable_label(is_selected, caption).clicked() {
                    browser.kind = None;
                    browser.tag = None;
                    browser.is_favorites_only = true;
                }
            }
            for kind in EntryKind::ALL {
                let is_selected = browser.tag.is_none() && browser.kind == Some(kind);
                let caption = format!("{}  {}", kind.plural(), contents.count_of(kind));
                if ui.selectable_label(is_selected, caption).clicked() {
                    browser.kind = Some(kind);
                    browser.tag = None;
                    browser.is_favorites_only = false;
                }
            }
            let tags = contents.tags();
            if !tags.is_empty() {
                ui.separator();
            }
            for tag in tags {
                let is_selected = browser.tag.as_deref() == Some(tag.as_str());
                if ui
                    .selectable_label(is_selected, format!("#{tag}"))
                    .clicked()
                {
                    browser.kind = None;
                    browser.tag = Some(tag);
                    browser.is_favorites_only = false;
                }
            }
        })
        .response
        .on_hover_text("Filter by type or tag");
}

fn show_saved_toast(
    ui: &mut egui::Ui,
    session: &mut Session,
    page_rect: egui::Rect,
    outcome: &mut BrowserOutcome,
) {
    let Some(toast) = &session.browser.saved_toast else {
        return;
    };
    let shown_for = toast.shown_at.elapsed();
    if shown_for >= TOAST_DURATION {
        session.browser.saved_toast = None;
        return;
    }
    ui.ctx()
        .request_repaint_after(TOAST_DURATION.saturating_sub(shown_for));
    let palette = Palette::of(ui);
    let (fill, text_color) = (palette.text_strong, palette.surface);
    let mut is_undone = false;
    let mut is_dismissed = false;
    egui::Area::new(egui::Id::unique("vault_saved_toast"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(page_rect.center().x, page_rect.bottom() - 18.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(fill)
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(16, 10))
                .shadow(egui::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(40),
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.label(
                            icons::icon_text(icons::CHECK_CIRCLE)
                                .size(15.0)
                                .color(palette.success.lerp_to_gamma(text_color, 0.3)),
                        );
                        ui.label(
                            egui::RichText::new(format!("Saved to vault · {}", toast.name))
                                .font(text_font(13.5, Weight::Semibold))
                                .color(text_color),
                        );
                        let undo = egui::Button::new(
                            egui::RichText::new("Undo")
                                .font(text_font(13.5, Weight::Bold))
                                .color(text_color),
                        )
                        .frame(false);
                        is_undone = ui.add(undo).on_hover_text("Undo this save").clicked();
                        let close = egui::Button::new(
                            egui::RichText::new(icons::X)
                                .font(icon_font(13.0))
                                .color(text_color),
                        )
                        .frame(false);
                        is_dismissed = ui.add(close).on_hover_text("Dismiss").clicked();
                    });
                });
        });
    if is_dismissed {
        session.browser.saved_toast = None;
    }
    if is_undone {
        undo_save(session, outcome);
    }
}

/// Puts the item back as it was before the last save, or removes it if the save added it.
fn undo_save(session: &mut Session, outcome: &mut BrowserOutcome) {
    let Some(toast) = session.browser.saved_toast.take() else {
        return;
    };
    if let Some(previous) = toast.previous {
        if let Some(entry) = session.contents.find_mut(&toast.id) {
            *entry = previous;
        }
    } else {
        session
            .contents
            .entries
            .retain(|entry| entry.id != toast.id);
        session.browser.added.remove(&toast.id);
        if session.browser.selected.as_deref() == Some(toast.id.as_str()) {
            session.browser.selected = None;
        }
    }
    outcome.is_changed = true;
    outcome.message = Some(format!("Undid the save of \"{}\".", toast.name));
}

fn show_toolbar(ui: &mut egui::Ui, session: &mut Session, outcome: &mut BrowserOutcome) {
    let browser = &mut session.browser;
    let count = session.contents.entries.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let actions_width = 300.0;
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
            show_settings_menu(ui, outcome);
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

/// The gear and its menu: the vault settings, and Lock now.
fn show_settings_menu(ui: &mut egui::Ui, outcome: &mut BrowserOutcome) {
    let gear = show_framed_icon_button(ui, icons::GEAR_SIX, "Vault settings", false);
    egui::Popup::menu(&gear)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(6.0)
        .show(|ui| {
            ui.set_width(310.0);
            if show_menu_row(
                ui,
                icons::KEY,
                "Change master password",
                "Re-encrypts all items on this device",
            ) {
                outcome.open_settings = Some(Section::MasterPassword);
            }
            if show_menu_row(
                ui,
                icons::CLOCK,
                "Auto-lock",
                "5 minutes · and when the window loses focus",
            ) {
                outcome.open_settings = Some(Section::AutoLock);
            }
            if show_menu_row(
                ui,
                icons::VAULT,
                "Recovery key",
                "Create a new one (asks for your password)",
            ) {
                outcome.open_settings = Some(Section::RecoveryKey);
            }
            ui.separator();
            if show_menu_row(
                ui,
                icons::FILE_TEXT,
                "Export encrypted backup",
                "Saves a file only your password can open",
            ) {
                outcome.open_settings = Some(Section::Backup);
            }
            ui.separator();
            if show_menu_row(ui, icons::LOCK, "Lock now", "") {
                outcome.wants_lock = true;
            }
        });
}

fn show_menu_row(ui: &mut egui::Ui, icon: &str, title: &str, detail: &str) -> bool {
    let palette = Palette::of(ui);
    let height = if detail.is_empty() { 36.0 } else { 46.0 };
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, title));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 8, palette.accent_soft);
    }
    let icon_center = egui::pos2(rect.left() + 18.0, rect.top() + 18.0);
    painter.text(
        icon_center,
        egui::Align2::CENTER_CENTER,
        icon,
        icon_font(15.0),
        palette.text,
    );
    let text_left = rect.left() + 38.0;
    painter.text(
        egui::pos2(text_left, icon_center.y),
        egui::Align2::LEFT_CENTER,
        title,
        text_font(13.5, Weight::Semibold),
        palette.text_strong,
    );
    if !detail.is_empty() {
        painter.text(
            egui::pos2(text_left, icon_center.y + 17.0),
            egui::Align2::LEFT_CENTER,
            detail,
            text_font(12.0, Weight::Regular),
            palette.text_weak,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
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
                    let is_everything = browser.kind.is_none() && !browser.is_favorites_only;
                    if show_type_row(ui, "All items", contents.entries.len(), is_everything) {
                        browser.kind = None;
                        browser.is_favorites_only = false;
                    }
                    let favorites = contents.favorite_count();
                    if (favorites > 0 || browser.is_favorites_only)
                        && show_type_row(ui, "Favorites", favorites, browser.is_favorites_only)
                    {
                        browser.kind = None;
                        browser.is_favorites_only = true;
                    }
                    for kind in EntryKind::ALL {
                        let is_selected = browser.kind == Some(kind) && !browser.is_favorites_only;
                        if show_type_row(ui, kind.plural(), contents.count_of(kind), is_selected) {
                            browser.kind = Some(kind);
                            browser.is_favorites_only = false;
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

fn show_items_pane(ui: &mut egui::Ui, session: &mut Session, size: egui::Vec2, filter: Filter) {
    let contents = &session.contents;
    let browser = &mut session.browser;
    let listed: Vec<&Entry> = contents
        .list(browser.kind, browser.tag.as_deref(), &browser.query)
        .into_iter()
        .filter(|entry| !browser.is_favorites_only || entry.is_favorite)
        .collect();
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
        |ui, browser| {
            show_section_title(ui, "Items");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if filter == Filter::Dropdown {
                    show_filter_dropdown(ui, contents, browser);
                } else {
                    ui.label(
                        egui::RichText::new("Sorted by last used")
                            .font(text_font(12.0, Weight::Regular))
                            .color(Palette::of(ui).text_weak),
                    );
                }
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
            let output = egui::ScrollArea::vertical()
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
                                let is_new = browser.added.contains(&entry.id);
                                if show_item_row(ui, entry, is_selected, is_new) {
                                    browser.selected = Some(entry.id.clone());
                                    browser.draft = None;
                                    browser.is_detail_open = true;
                                }
                            }
                        });
                });
            paint_edge_fades(ui, &output, Palette::of(ui).card);
        },
    );
}

fn show_item_row(ui: &mut egui::Ui, entry: &Entry, is_selected: bool, is_new: bool) -> bool {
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
        TileTone::Tinted,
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
    if entry.is_favorite {
        let name_end = egui::pos2(
            text_left + name.size().x + 6.0,
            rect.center().y - 17.0 + name.size().y / 2.0,
        );
        painter.text(
            name_end,
            egui::Align2::LEFT_CENTER,
            icons::STAR,
            icon_font(12.0),
            palette.accent,
        );
    }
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
    if is_new {
        paint_new_badge(painter, rect, &palette);
    } else if let Some(tag) = pill {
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

/// The solid "New" pill on an item added since the vault was opened.
fn paint_new_badge(painter: &egui::Painter, row: egui::Rect, palette: &Palette) {
    let text = painter.layout_no_wrap(
        "New".to_owned(),
        text_font(11.5, Weight::Bold),
        palette.on_accent,
    );
    let size = text.size() + egui::vec2(16.0, 6.0);
    let badge = egui::Rect::from_min_size(
        egui::pos2(row.right() - 12.0 - size.x, row.center().y - size.y / 2.0),
        size,
    );
    painter.rect_filled(badge, size.y / 2.0, palette.accent);
    painter.galley(badge.center() - text.size() / 2.0, text, palette.on_accent);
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
            if let Some(clip_id) = session.browser.moving_clip.take() {
                // No Undo: the clip is gone from Saved Clips, so undoing would lose it.
                outcome.moved_clip = Some(clip_id);
                outcome.message = Some(format!("Moved \"{name}\" from Saved Clips."));
                session.contents.entries.push(entry);
                session.browser.added.insert(id.clone());
                session.browser.selected = Some(id);
                session.browser.draft = None;
                outcome.is_changed = true;
                return;
            }
            let previous = if let Some(saved) = session.contents.find_mut(&id) {
                Some(std::mem::replace(saved, entry))
            } else {
                session.contents.entries.push(entry);
                session.browser.added.insert(id.clone());
                None
            };
            session.browser.saved_toast = Some(SavedToast {
                id: id.clone(),
                name,
                previous,
                shown_at: Instant::now(),
            });
            session.browser.selected = Some(id);
            session.browser.draft = None;
            outcome.is_changed = true;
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
        Some(EditorAction::Cancel) => {
            session.browser.draft = None;
            session.browser.moving_clip = None;
        }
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
        Some(DetailAction::ToggleFavorite) => {
            if let Some(entry) = session.contents.find_mut(&entry_id) {
                entry.is_favorite = !entry.is_favorite;
                let verb = if entry.is_favorite {
                    "Added to"
                } else {
                    "Removed from"
                };
                outcome.message = Some(format!("{verb} favorites: \"{}\".", entry.name));
            }
            outcome.is_changed = true;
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
