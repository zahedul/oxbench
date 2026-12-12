//! The start screen: the logo and what Oxbench is, favorites, then every tool under its
//! category, as a grid of cards or a list.

use eframe::egui::{self, Align2, Rect, Role, Sense, Shadow, Stroke, WidgetInfo};

use super::ShellAction;
use crate::APP_NAME;
use crate::registry::{Category, ToolId, ToolMeta};
use crate::style::fonts::{Weight, grotesk_family, icon_font, mono_font, text_family, text_font};
use crate::style::icons;
use crate::style::paint::paint_dashed_rect;
use crate::style::palette::Palette;
use crate::update_check::CURRENT_VERSION;
use crate::widgets::card::CARD_RADIUS;
use crate::widgets::glyph_tile::{TileSize, TileTone, paint_glyph_tile};
use crate::widgets::logo::show_logo;
use crate::widgets::pill::{Badge, show_badge};
use crate::widgets::section_title::{paint_marker, show_page_section_title};
use crate::workspace::{HomeLayout, Workspace};

const HERO_LOGO_SIZE: f32 = 104.0;
const SECTION_GAP: f32 = 20.0;
/// Space above each category after the first.
const GROUP_GAP: f32 = 18.0;
const CARD_HEIGHT: f32 = 80.0;
const CARD_MIN_WIDTH: f32 = 250.0;
const MAX_COLUMNS: f32 = 3.0;
const CARD_GAP: f32 = 12.0;
const CARD_PADDING_LEFT: f32 = 14.0;
const CARD_PADDING_RIGHT: f32 = 16.0;
const CARD_TEXT_GAP: f32 = 14.0;
const LIST_ROW_HEIGHT: f32 = 56.0;
const LIST_GAP: f32 = 8.0;
const TRAILING_WIDTH: f32 = 22.0;

pub fn show_home(ui: &mut egui::Ui, workspace: &Workspace, actions: &mut Vec<ShellAction>) {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            show_hero(ui);
            let favorites: Vec<ToolMeta> = workspace.favorites.iter().map(|id| id.meta()).collect();
            if !favorites.is_empty() {
                ui.add_space(SECTION_GAP);
                show_section_heading(ui, "Favorites", None, workspace.home_layout, actions);
                ui.add_space(12.0);
                // Each section gets its own id scope: a favorite also appears under all tools.
                ui.push_id("favorites", |ui| {
                    show_tools(
                        ui,
                        &favorites,
                        workspace.home_layout,
                        ToolSlots::FAVORITES,
                        actions,
                    );
                });
            }
            ui.add_space(SECTION_GAP);
            let title = if Palette::of(ui).is_dark {
                "All modules"
            } else {
                "All Tools"
            };
            let count = ToolId::ALL.len();
            show_section_heading(ui, title, Some(count), workspace.home_layout, actions);
            ui.add_space(12.0);
            ui.push_id("all_tools", |ui| {
                show_grouped_tools(ui, workspace.home_layout, favorites.is_empty(), actions);
            });
            ui.add_space(16.0);
        });
}

fn show_hero(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let tool_count = ToolId::ALL.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = if palette.is_dark { 26.0 } else { 24.0 };
        show_logo(ui, HERO_LOGO_SIZE, true);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if palette.is_dark {
                ui.label(
                    egui::RichText::new(format!("OFFLINE DEVELOPER TOOLKIT \u{b7} V{CURRENT_VERSION}"))
                        .font(mono_font(11.5, Weight::Semibold))
                        .extra_letter_spacing(11.5 * 0.22)
                        .color(palette.accent_text),
                );
            }
            ui.label(hero_title(&palette));
            let tagline = if palette.is_dark {
                format!("{tool_count} tools on one bench. Nothing leaves your machine.")
            } else {
                format!("Your offline developer toolkit. {tool_count} tools, and nothing leaves your machine.")
            };
            ui.label(egui::RichText::new(tagline).size(16.0).color(palette.text_weak));
            ui.add_space(2.0);
            show_badges(ui, &palette, tool_count);
        });
    });
}

fn hero_title(palette: &Palette) -> egui::RichText {
    let title = egui::RichText::new(APP_NAME).color(palette.text_strong);
    if palette.is_dark {
        title
            .family(grotesk_family(Weight::Bold))
            .size(52.0)
            .extra_letter_spacing(-52.0 * 0.03)
    } else {
        title
            .family(text_family(Weight::ExtraBold))
            .size(48.0)
            .extra_letter_spacing(-48.0 * 0.03)
    }
}

fn show_badges(ui: &mut egui::Ui, palette: &Palette, tool_count: usize) {
    let count_text = if palette.is_dark {
        format!("{tool_count} modules")
    } else {
        format!("{tool_count} tools")
    };
    let badges = if palette.is_dark {
        [
            Badge {
                text: "Offline",
                icon: None,
                has_dot: true,
            },
            Badge {
                text: "Local only",
                icon: None,
                has_dot: true,
            },
            Badge {
                text: &count_text,
                icon: None,
                has_dot: false,
            },
        ]
    } else {
        [
            Badge {
                text: "Offline",
                icon: Some(icons::LIGHTNING),
                has_dot: false,
            },
            Badge {
                text: "Privacy friendly",
                icon: Some(icons::LOCK),
                has_dot: false,
            },
            Badge {
                text: &count_text,
                icon: Some(icons::STACK),
                has_dot: false,
            },
        ]
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for badge in &badges {
            show_badge(ui, badge);
        }
    });
}

/// The title of a group of tools, with the grid and list switch on the right.
fn show_section_heading(
    ui: &mut egui::Ui,
    title: &str,
    count: Option<usize>,
    layout: HomeLayout,
    actions: &mut Vec<ShellAction>,
) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if palette.is_dark {
        show_dark_heading(&mut row, &palette, title, count);
    } else {
        show_page_section_title(&mut row, title);
    }
    if count.is_none() {
        return;
    }
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if let Some(chosen) = show_layout_switch(ui, layout) {
            actions.push(ShellAction::SetHomeLayout(chosen));
        }
    });
}

fn show_dark_heading(ui: &mut egui::Ui, palette: &Palette, title: &str, count: Option<usize>) {
    ui.spacing_mut().item_spacing.x = 10.0;
    paint_marker(ui, palette);
    let mut job = egui::text::LayoutJob::default();
    let format = |color| egui::TextFormat {
        font_id: mono_font(12.0, Weight::Semibold),
        color,
        extra_letter_spacing: 12.0 * 0.16,
        ..Default::default()
    };
    job.append(&title.to_uppercase(), 0.0, format(palette.text));
    if let Some(count) = count {
        job.append(&count.to_string(), 10.0, format(palette.text_faint));
    }
    ui.label(job);
}

/// Returns the layout picked, if one was clicked.
fn show_layout_switch(ui: &mut egui::Ui, current: HomeLayout) -> Option<HomeLayout> {
    let palette = Palette::of(ui);
    let options = [
        (HomeLayout::List, icons::LIST, "List view"),
        (HomeLayout::Grid, icons::SQUARES_FOUR, "Grid view"),
    ];
    let button_size = egui::vec2(34.0, 26.0);
    let track_size = egui::vec2(button_size.x * 2.0 + 2.0 + 6.0, button_size.y + 6.0);
    let (track, _) = ui.allocate_exact_size(track_size, Sense::hover());
    let (fill, border) = if palette.is_dark {
        (palette.button, palette.border)
    } else {
        (egui::Color32::from_white_alpha(179), palette.card_border)
    };
    ui.painter().rect(
        track,
        10,
        fill,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let mut chosen = None;
    // Drawn left to right: grid first, then list, as in the design.
    let mut left = track.left() + 3.0;
    for (layout, icon, label) in options.iter().rev() {
        let rect = Rect::from_min_size(egui::pos2(left, track.top() + 3.0), button_size);
        left += button_size.x + 2.0;
        let is_selected = current == *layout;
        let response = ui.interact(rect, ui.scope_id().with(*label), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_selected, *label));
        let painter = ui.painter();
        if is_selected {
            painter.rect_filled(rect, 7, palette.accent_soft);
        } else if response.hovered() {
            painter.rect_filled(rect, 7, palette.hover_tint);
        }
        let color = if is_selected {
            palette.accent_text
        } else {
            palette.text_weak
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            *icon,
            icon_font(15.0),
            color,
        );
        if response.on_hover_text(*label).clicked() {
            chosen = Some(*layout);
        }
    }
    chosen
}

/// Where a run of tools sits on the page: the number of its first card, and whether the
/// favorites hint takes the slot after its last one.
#[derive(Clone, Copy)]
struct ToolSlots {
    first_number: usize,
    has_pin_hint: bool,
}

impl ToolSlots {
    const FAVORITES: ToolSlots = ToolSlots {
        first_number: 1,
        has_pin_hint: false,
    };
}

/// Every tool under its category, in sidebar order, numbered straight through.
fn show_grouped_tools(
    ui: &mut egui::Ui,
    layout: HomeLayout,
    should_hint_favorites: bool,
    actions: &mut Vec<ShellAction>,
) {
    let groups: Vec<(Category, Vec<ToolMeta>)> = Category::ALL
        .into_iter()
        .map(|category| {
            let tools = ToolId::ALL
                .into_iter()
                .map(ToolId::meta)
                .filter(|tool| tool.category == category)
                .collect();
            (category, tools)
        })
        .filter(|(_, tools): &(Category, Vec<ToolMeta>)| !tools.is_empty())
        .collect();
    let mut first_number = 1;
    for (index, (category, tools)) in groups.iter().enumerate() {
        if index > 0 {
            ui.add_space(GROUP_GAP);
        }
        show_group_label(ui, category.label(), tools.len());
        ui.add_space(10.0);
        let slots = ToolSlots {
            first_number,
            has_pin_hint: should_hint_favorites && index + 1 == groups.len(),
        };
        ui.push_id(category.label(), |ui| {
            show_tools(ui, tools, layout, slots, actions);
        });
        first_number += tools.len();
    }
}

/// A small uppercase category name with its tool count.
fn show_group_label(ui: &mut egui::Ui, title: &str, count: usize) {
    let palette = Palette::of(ui);
    let mut job = egui::text::LayoutJob::default();
    let format = |color| egui::TextFormat {
        font_id: text_font(11.5, Weight::Semibold),
        color,
        extra_letter_spacing: 0.7,
        ..Default::default()
    };
    job.append(&title.to_uppercase(), 0.0, format(palette.text_weak));
    job.append(&count.to_string(), 8.0, format(palette.text_faint));
    ui.label(job);
}

fn show_tools(
    ui: &mut egui::Ui,
    tools: &[ToolMeta],
    layout: HomeLayout,
    slots: ToolSlots,
    actions: &mut Vec<ShellAction>,
) {
    match layout {
        HomeLayout::Grid => show_tool_grid(ui, tools, slots, actions),
        HomeLayout::List => show_tool_list(ui, tools, slots.first_number, actions),
    }
}

fn show_tool_grid(
    ui: &mut egui::Ui,
    tools: &[ToolMeta],
    slots: ToolSlots,
    actions: &mut Vec<ShellAction>,
) {
    let available = ui.available_width();
    let columns = ((available + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP))
        .floor()
        .clamp(1.0, MAX_COLUMNS);
    let card_width = ((available - CARD_GAP * (columns - 1.0)) / columns).floor();
    let slot_count = tools.len() + usize::from(slots.has_pin_hint);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "1 to 3 columns"
    )]
    let column_count = columns as usize;
    for row_start in (0..slot_count).step_by(column_count) {
        let (row_rect, _) =
            ui.allocate_exact_size(egui::vec2(available, CARD_HEIGHT), Sense::hover());
        let mut left = row_rect.left();
        for column in 0..column_count {
            let slot = row_start + column;
            let rect = Rect::from_min_size(
                egui::pos2(left, row_rect.top()),
                egui::vec2(card_width, CARD_HEIGHT),
            );
            if let Some(tool) = tools.get(slot) {
                if show_tool_card(ui, rect, *tool, slots.first_number + slot).clicked() {
                    actions.push(ShellAction::OpenTool(tool.id));
                }
            } else if slot < slot_count {
                paint_pin_hint(ui, rect);
            }
            left += card_width + CARD_GAP;
        }
        ui.add_space(CARD_GAP);
    }
}

fn show_tool_list(
    ui: &mut egui::Ui,
    tools: &[ToolMeta],
    first_number: usize,
    actions: &mut Vec<ShellAction>,
) {
    for (index, tool) in tools.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), LIST_ROW_HEIGHT),
            Sense::hover(),
        );
        if show_tool_row(ui, rect, *tool, first_number + index).clicked() {
            actions.push(ShellAction::OpenTool(tool.id));
        }
        ui.add_space(LIST_GAP);
    }
}

fn show_tool_card(ui: &mut egui::Ui, rect: Rect, tool: ToolMeta, number: usize) -> egui::Response {
    let response = interact_with_tool(ui, rect, tool);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let palette = Palette::of(ui);
    paint_tool_surface(ui.painter(), rect, &palette, response.hovered());
    let tile_side = TileSize::Large.side();
    let tile = Rect::from_min_size(
        egui::pos2(
            rect.left() + CARD_PADDING_LEFT,
            rect.center().y - tile_side / 2.0,
        ),
        egui::vec2(tile_side, tile_side),
    );
    paint_glyph_tile(
        ui.painter(),
        tile,
        tool.glyph,
        TileSize::Large,
        TileTone::Tinted,
        &palette,
    );
    let text_left = tile.right() + CARD_TEXT_GAP;
    let text_width = rect.right() - CARD_PADDING_RIGHT - TRAILING_WIDTH - text_left;
    paint_tool_text(
        ui,
        egui::pos2(text_left, rect.center().y),
        text_width,
        tool,
        2,
        &palette,
    );
    paint_trailing(ui.painter(), rect, number, &palette, response.hovered());
    response
}

fn show_tool_row(ui: &mut egui::Ui, rect: Rect, tool: ToolMeta, number: usize) -> egui::Response {
    let response = interact_with_tool(ui, rect, tool);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let palette = Palette::of(ui);
    paint_tool_surface(ui.painter(), rect, &palette, response.hovered());
    let tile_side = TileSize::Medium.side();
    let tile = Rect::from_min_size(
        egui::pos2(
            rect.left() + CARD_PADDING_LEFT,
            rect.center().y - tile_side / 2.0,
        ),
        egui::vec2(tile_side, tile_side),
    );
    paint_glyph_tile(
        ui.painter(),
        tile,
        tool.glyph,
        TileSize::Medium,
        TileTone::Tinted,
        &palette,
    );
    let text_left = tile.right() + CARD_TEXT_GAP;
    let text_width = rect.right() - CARD_PADDING_RIGHT - TRAILING_WIDTH - text_left;
    paint_tool_text(
        ui,
        egui::pos2(text_left, rect.center().y),
        text_width,
        tool,
        1,
        &palette,
    );
    paint_trailing(ui.painter(), rect, number, &palette, response.hovered());
    response
}

fn interact_with_tool(ui: &mut egui::Ui, rect: Rect, tool: ToolMeta) -> egui::Response {
    let response = ui.interact(
        rect,
        ui.scope_id().with(("tool_card", tool.id)),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tool.name));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tool.summary)
}

fn paint_tool_surface(painter: &egui::Painter, rect: Rect, palette: &Palette, is_hovered: bool) {
    let (shadow, border) = if palette.is_dark {
        (
            Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: palette.card_shadow,
            },
            if is_hovered {
                palette.accent_border
            } else {
                palette.card_border
            },
        )
    } else {
        (
            Shadow {
                offset: [0, 6],
                blur: 16,
                spread: 0,
                color: palette.card_shadow,
            },
            if is_hovered {
                palette.accent_border
            } else {
                egui::Color32::from_white_alpha(230)
            },
        )
    };
    painter.add(shadow.as_shape(rect, CARD_RADIUS));
    let fill = if palette.is_dark {
        palette.card
    } else {
        egui::Color32::from_white_alpha(199)
    };
    painter.rect(
        rect,
        CARD_RADIUS,
        fill,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
}

/// The name and summary, centred on `left_center`. The summary wraps to at most `max_rows`.
fn paint_tool_text(
    ui: &egui::Ui,
    left_center: egui::Pos2,
    width: f32,
    tool: ToolMeta,
    max_rows: usize,
    palette: &Palette,
) {
    let painter = ui.painter();
    let name_font = if palette.is_dark {
        egui::FontId::new(15.0, grotesk_family(Weight::Semibold))
    } else {
        text_font(15.0, Weight::Bold)
    };
    let name = painter.layout_no_wrap(tool.name.to_owned(), name_font, palette.text_strong);
    let mut job = egui::text::LayoutJob::single_section(
        tool.summary.to_owned(),
        egui::TextFormat {
            font_id: text_font(12.5, Weight::Regular),
            color: palette.text_weak,
            line_height: Some(17.0),
            ..Default::default()
        },
    );
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = max_rows;
    let summary = painter.layout_job(job);
    let gap = 2.0;
    let block_height = name.size().y + gap + summary.size().y;
    let top = left_center.y - block_height / 2.0;
    let clip = Rect::from_min_size(
        egui::pos2(left_center.x, top),
        egui::vec2(width, block_height),
    );
    let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
    let summary_top = top + name.size().y + gap;
    painter.galley(egui::pos2(left_center.x, top), name, palette.text_strong);
    painter.galley(
        egui::pos2(left_center.x, summary_top),
        summary,
        palette.text_weak,
    );
}

/// Light: a chevron while hovered. Dark: the tool's number, as on a module rack.
fn paint_trailing(
    painter: &egui::Painter,
    rect: Rect,
    number: usize,
    palette: &Palette,
    is_hovered: bool,
) {
    if palette.is_dark {
        painter.text(
            egui::pos2(rect.right() - CARD_PADDING_RIGHT, rect.top() + 14.0),
            Align2::RIGHT_TOP,
            format!("{number:02}"),
            mono_font(11.0, Weight::Medium),
            palette.text_faint,
        );
        return;
    }
    if !is_hovered {
        return;
    }
    painter.text(
        egui::pos2(rect.right() - CARD_PADDING_RIGHT, rect.center().y),
        Align2::RIGHT_CENTER,
        icons::CARET_RIGHT,
        icon_font(16.0),
        palette.accent_text,
    );
}

/// A dashed slot that explains favorites, shown until the first one is pinned.
fn paint_pin_hint(ui: &egui::Ui, rect: Rect) {
    let palette = Palette::of(ui);
    let painter = ui.painter();
    paint_dashed_rect(
        painter,
        rect.shrink(0.75),
        CARD_RADIUS.into(),
        Stroke::new(1.5, palette.accent_border),
    );
    let icon_center = egui::pos2(rect.left() + 16.0 + 9.0, rect.center().y);
    painter.text(
        icon_center,
        Align2::CENTER_CENTER,
        icons::PLUS,
        icon_font(18.0),
        palette.accent_text,
    );
    painter.text(
        egui::pos2(icon_center.x + 9.0 + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Pin favorites here for one-click access",
        text_font(13.5, Weight::Semibold),
        palette.accent_text,
    );
}
