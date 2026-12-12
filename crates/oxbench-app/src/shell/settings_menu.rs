//! The gear button in the page header and its menu of desktop and update preferences.

use eframe::egui::{self, PopupCloseBehavior, RectAlign};

use super::ShellAction;
use crate::APP_NAME;
use crate::desktop::{DesktopStatus, IS_MENU_BAR_SUPPORTED, save_shortcut_label, shortcut_label};
use crate::settings::Settings;
use crate::style::fonts::{Weight, mono_font, semibold_family};
use crate::style::icons;
use crate::style::palette::Palette;
use crate::update_check::{CURRENT_VERSION, UpdateChecker, UpdateStatus};
use crate::widgets::chip::show_bare_switch;
use crate::widgets::icon_button::{icon_label_button, show_framed_icon_button};
use crate::widgets::status::{StatusTone, show_status};

const MENU_WIDTH: f32 = 340.0;
const MENU_PADDING: i8 = 16;
const SECTION_GAP: f32 = 14.0;
const ROW_GAP: f32 = 12.0;
const KEY_CAP_HEIGHT: f32 = 22.0;

#[cfg(target_os = "macos")]
const MENU_BAR_LABEL: &str = "Show in the menu bar";
#[cfg(not(target_os = "macos"))]
const MENU_BAR_LABEL: &str = "Show in the system tray";

/// Everything the menu reads; changes come back as `ShellAction`s.
pub struct SettingsView<'a> {
    pub settings: Settings,
    pub desktop: &'a DesktopStatus,
    pub updates: &'a UpdateChecker,
}

pub fn show_settings_button(
    ui: &mut egui::Ui,
    view: &SettingsView<'_>,
    actions: &mut Vec<ShellAction>,
) {
    let response = show_framed_icon_button(ui, icons::GEAR_SIX, "Settings", false);
    egui::Popup::menu(&response)
        .align(RectAlign::BOTTOM_END)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(MENU_WIDTH)
        .frame(menu_frame(&response.ctx))
        .show(|ui| {
            ui.set_width(MENU_WIDTH - f32::from(MENU_PADDING) * 2.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            let mut settings = view.settings;
            show_desktop_section(ui, view, &mut settings);
            ui.add_space(SECTION_GAP);
            show_updates_section(ui, &mut settings);
            if settings != view.settings {
                actions.push(ShellAction::ChangeSettings(settings));
            }
            ui.add_space(SECTION_GAP);
            show_divider(ui);
            ui.add_space(10.0);
            show_version_row(ui, view.updates, actions);
            show_update_outcome(ui, view.updates);
        });
}

fn menu_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(MENU_PADDING))
}

/// A small uppercase label over each group of settings.
fn show_group_label(ui: &mut egui::Ui, text: &str) {
    let palette = Palette::of(ui);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(11.0)
            .extra_letter_spacing(0.6)
            .family(semibold_family())
            .color(palette.text_faint),
    );
    ui.add_space(6.0);
}

/// A titled setting: title and description on the left, its switch on the right.
fn show_switch_row(ui: &mut egui::Ui, is_on: &mut bool, title: &str, description: &str) {
    let palette = Palette::of(ui);
    ui.horizontal_top(|ui| {
        let switch_width = 36.0;
        let text_width = ui.available_width() - switch_width - 12.0;
        ui.allocate_ui_with_layout(
            egui::vec2(text_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    egui::RichText::new(title)
                        .size(13.5)
                        .family(semibold_family())
                        .color(palette.text_strong),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(description)
                            .size(12.0)
                            .color(palette.text_weak),
                    )
                    .wrap(),
                );
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.add_space(0.0);
            show_bare_switch(ui, is_on, title);
        });
    });
}

/// A shortcut and what it does, with the keys drawn as a cap; faded while shortcuts are off.
fn show_shortcut_line(ui: &mut egui::Ui, action: &str, keys: &str, is_enabled: bool) {
    let palette = Palette::of(ui);
    let opacity = if is_enabled { 1.0 } else { 0.45 };
    ui.horizontal(|ui| {
        ui.set_opacity(opacity);
        ui.label(egui::RichText::new(action).size(12.5).color(palette.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            show_key_cap(ui, keys);
        });
    });
}

/// The shortcuts the switch above controls, in an inset panel so they read as its details.
fn show_shortcut_list(ui: &mut egui::Ui, is_enabled: bool) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            show_shortcut_line(
                ui,
                &format!("Show {APP_NAME}"),
                &shortcut_label(ui.ctx()),
                is_enabled,
            );
            show_shortcut_line(
                ui,
                "Save clipboard to Saved Clips",
                &save_shortcut_label(ui.ctx()),
                is_enabled,
            );
        });
}

fn show_key_cap(ui: &mut egui::Ui, keys: &str) {
    let palette = Palette::of(ui);
    let galley = ui.painter().layout_no_wrap(
        keys.to_owned(),
        mono_font(12.0, Weight::Medium),
        egui::Color32::PLACEHOLDER,
    );
    let size = egui::vec2(galley.size().x + 14.0, KEY_CAP_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, keys));
    let painter = ui.painter();
    painter.rect(
        rect,
        6,
        palette.card,
        egui::Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, palette.text);
}

fn show_divider(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0, palette.divider);
}

fn show_desktop_section(ui: &mut egui::Ui, view: &SettingsView<'_>, settings: &mut Settings) {
    show_group_label(ui, "Desktop");
    show_switch_row(
        ui,
        &mut settings.is_global_shortcut_enabled,
        "Global shortcuts",
        "Work from any app, even while Oxbench is in the background.",
    );
    ui.add_space(8.0);
    show_shortcut_list(ui, settings.is_global_shortcut_enabled);
    if let Some(problem) = &view.desktop.shortcut_problem {
        show_status(ui, StatusTone::Warning, problem);
    }
    if !IS_MENU_BAR_SUPPORTED {
        return;
    }
    ui.add_space(ROW_GAP);
    show_switch_row(
        ui,
        &mut settings.should_show_menu_bar_icon,
        MENU_BAR_LABEL,
        "Open any tool from the icon.",
    );
    if let Some(problem) = &view.desktop.menu_bar_problem {
        show_status(ui, StatusTone::Warning, problem);
    }
}

fn show_updates_section(ui: &mut egui::Ui, settings: &mut Settings) {
    show_group_label(ui, "Updates");
    show_switch_row(
        ui,
        &mut settings.should_check_for_updates,
        "Check for updates at launch",
        "Asks GitHub for the latest release. Nothing downloads on its own.",
    );
}

fn show_version_row(ui: &mut egui::Ui, updates: &UpdateChecker, actions: &mut Vec<ShellAction>) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{APP_NAME} {CURRENT_VERSION}"))
                .size(12.5)
                .color(palette.text_weak),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let is_checking = updates.is_running();
            let button = icon_label_button(icons::ARROWS_CLOCKWISE, "Check now");
            if ui.add_enabled(!is_checking, button).clicked() {
                actions.push(ShellAction::CheckForUpdates);
            }
            if is_checking {
                ui.spinner();
            }
        });
    });
}

fn show_update_outcome(ui: &mut egui::Ui, updates: &UpdateChecker) {
    match updates.outcome() {
        None => {}
        Some(Ok(UpdateStatus::UpToDate)) => {
            show_status(
                ui,
                StatusTone::Success,
                &format!("{APP_NAME} is up to date."),
            );
        }
        Some(Ok(UpdateStatus::NoReleases)) => {
            show_status(
                ui,
                StatusTone::Neutral,
                "No releases have been published yet.",
            );
        }
        Some(Ok(UpdateStatus::Available { version, page })) => {
            show_status(
                ui,
                StatusTone::Success,
                &format!("Version {version} is available."),
            );
            show_release_link(ui, version, page);
        }
        Some(Err(message)) => show_status(ui, StatusTone::Warning, &message),
    }
}

/// Opens the release page; the download itself happens in the browser.
pub fn show_release_link(ui: &mut egui::Ui, version: &str, page: &str) {
    let button = icon_label_button(icons::ARROW_SQUARE_OUT, &format!("Get {version}"));
    if ui.add(button).on_hover_text(page).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(page));
    }
}
