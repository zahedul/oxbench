use std::collections::HashMap;

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ThemePreference};
use serde::{Deserialize, Serialize};

use crate::backend::desktop::{Desktop, DesktopEvent, DesktopStatus};
use crate::backend::settings::Settings;
use crate::backend::update_check::{UpdateChecker, UpdateStatus};
use crate::backend::workspace::Workspace;
use crate::components::actions::{AppAction, FAVORITE_KEYS};
use crate::components::card::show_card;
use crate::components::command_palette::CommandPalette;
use crate::components::icon_button::show_icon_button;
use crate::components::settings_menu::{SettingsView, show_release_link};
use crate::components::sidebar::{SidebarMode, show_sidebar};
use crate::components::top_bar::{TopBarView, show_top_bar};
use crate::panels::create_tool;
use crate::panels::handoff::take_tool_requests;
use crate::panels::home::show_home;
use crate::panels::registry::{ToolId, step_tool};
use crate::panels::saved_clips::{queue_capture, read_clipboard_text};
use crate::panels::tool::Tool;
use crate::style::backdrop::{paint_canvas, paint_pattern};
use crate::style::glass::Backdrop;
use crate::style::icons;
use crate::style::install_style;
use crate::style::layout::{COMPACT_SIDEBAR_BELOW, COMPACT_SIDEBAR_WIDTH};
use crate::style::motifs::Motif;
use crate::style::page_art::paint_page_art;
use crate::style::palette::Palette;
use crate::style::window::match_window_theme;

/// ⌥⌘↓ and ⌥⌘↑ move through the tools in sidebar order.
const NEXT_TOOL_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::ArrowDown);
const PREVIOUS_TOOL_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::ArrowUp);
const SIDEBAR_WIDTH: f32 = 232.0;
const SIDEBAR_MIN_WIDTH: f32 = 200.0;
const SIDEBAR_PADDING: u8 = 12;
/// Space between the page header and the tool or home screen below it.
const CONTENT_GAP: f32 = 18.0;
const PALETTE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedState {
    workspace: Workspace,
    theme: ThemePreference,
    settings: Settings,
}

pub struct OxbenchApp {
    workspace: Workspace,
    theme: ThemePreference,
    settings: Settings,
    /// Every tool opened so far. They stay alive, so switching back finds the inputs as they were.
    tools: HashMap<ToolId, Box<dyn Tool>>,
    palette: CommandPalette,
    /// `None` in tests, which must not register shortcuts or icons on the machine running them.
    desktop: Option<Desktop>,
    desktop_status: DesktopStatus,
    updates: UpdateChecker,
}

impl OxbenchApp {
    pub fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        let saved: SavedState = creation_context
            .storage
            .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
            .unwrap_or_default();
        install_style(&creation_context.egui_ctx);
        creation_context.egui_ctx.set_theme(saved.theme);
        let mut workspace = saved.workspace;
        workspace.normalize();
        Self {
            workspace,
            theme: saved.theme,
            settings: saved.settings,
            tools: HashMap::new(),
            palette: CommandPalette::default(),
            desktop: None,
            desktop_status: DesktopStatus::default(),
            updates: UpdateChecker::default(),
        }
    }

    /// The real app: adds the global shortcut and menu bar icon, and checks for updates.
    pub fn with_desktop(creation_context: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::new(creation_context);
        let ctx = &creation_context.egui_ctx;
        match_window_theme(ctx, app.theme);
        let mut desktop = Desktop::new(ctx);
        desktop.apply_settings(app.settings);
        app.desktop_status = desktop.status();
        app.desktop = Some(desktop);
        if app.settings.should_check_for_updates {
            app.updates.start(ctx);
        }
        app
    }

    fn collect_desktop_actions(&self, ctx: &egui::Context, actions: &mut Vec<AppAction>) {
        let Some(desktop) = &self.desktop else {
            return;
        };
        for event in desktop.take_events() {
            match event {
                // The window was already raised when the event arrived.
                DesktopEvent::Show => {}
                DesktopEvent::SaveClipboard => {
                    queue_capture(ctx, read_clipboard_text());
                    actions.push(AppAction::OpenTool(ToolId::SavedClips));
                }
                DesktopEvent::OpenTool(id) => actions.push(AppAction::OpenTool(id)),
                DesktopEvent::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
    }

    fn change_settings(&mut self, settings: Settings) {
        self.settings = settings;
        let Some(desktop) = &mut self.desktop else {
            return;
        };
        desktop.apply_settings(settings);
        self.desktop_status = desktop.status();
    }

    /// A newer release is announced at the foot of the sidebar until the app restarts.
    fn show_update_notice(&self, ui: &mut egui::Ui, mode: SidebarMode) {
        let Some(Ok(UpdateStatus::Available { version, page })) = self.updates.outcome() else {
            return;
        };
        if mode == SidebarMode::Compact {
            // No room for the card; the icon opens the release page and names the version.
            egui::Panel::bottom("update_notice")
                .frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(0, 8)))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let caption = format!("Version {version} is ready to download");
                        if show_icon_button(ui, icons::ARROW_SQUARE_OUT, &caption).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(page));
                        }
                    });
                });
            return;
        }
        egui::Panel::bottom("update_notice")
            .frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(0, 8)))
            .show(ui, |ui| {
                show_card(ui, "Update available", |ui| {
                    ui.label(format!("Version {version} is ready to download."));
                    show_release_link(ui, version, page);
                });
            });
    }

    fn collect_shortcut_actions(&self, ctx: &egui::Context, actions: &mut Vec<AppAction>) {
        if self.palette.is_open() {
            return;
        }
        ctx.input_mut(|input| {
            if input.consume_shortcut(&PALETTE_SHORTCUT) {
                actions.push(AppAction::OpenPalette);
            }
            if input.consume_shortcut(&NEXT_TOOL_SHORTCUT) {
                actions.push(AppAction::OpenTool(step_tool(
                    self.workspace.active_tool,
                    1,
                )));
            }
            if input.consume_shortcut(&PREVIOUS_TOOL_SHORTCUT) {
                actions.push(AppAction::OpenTool(step_tool(
                    self.workspace.active_tool,
                    -1,
                )));
            }
            for (key, favorite) in FAVORITE_KEYS.iter().zip(&self.workspace.favorites) {
                if input.consume_key(Modifiers::COMMAND, *key) {
                    actions.push(AppAction::OpenTool(*favorite));
                }
            }
        });
    }

    fn apply_action(&mut self, ctx: &egui::Context, action: AppAction) {
        match action {
            AppAction::OpenTool(id) => self.workspace.open_tool(id),
            AppAction::ShowHome => self.workspace.show_home(),
            AppAction::ToggleFavorite(id) => {
                // Full favorites are visible in the sidebar, so a refused add needs no message.
                self.workspace.toggle_favorite(id);
            }
            AppAction::ToggleSection(section) => self.workspace.toggle_collapsed(section),
            AppAction::OpenPalette => self.palette.open(),
            AppAction::SetTheme(theme) => {
                self.theme = theme;
                ctx.set_theme(theme);
                match_window_theme(ctx, theme);
            }
            AppAction::ChangeSettings(settings) => self.change_settings(settings),
            AppAction::CheckForUpdates => self.updates.start(ctx),
        }
    }

    /// 0 for home, then each tool's place in the registry, so every page gets its own artwork.
    fn page_number(&self) -> usize {
        self.workspace.active_tool.map_or(0, |active| {
            ToolId::ALL
                .iter()
                .position(|id| *id == active)
                .map_or(0, |index| index + 1)
        })
    }

    fn show_content(&mut self, ui: &mut egui::Ui, actions: &mut Vec<AppAction>) {
        let settings_view = SettingsView {
            settings: self.settings,
            desktop: &self.desktop_status,
            updates: &self.updates,
        };
        let header = TopBarView {
            workspace: &self.workspace,
            theme: self.theme,
            settings: &settings_view,
        };
        show_top_bar(ui, &header, actions);
        ui.add_space(CONTENT_GAP);
        let Some(id) = self.workspace.active_tool else {
            show_home(ui, &self.workspace, actions);
            return;
        };
        let tool = self.tools.entry(id).or_insert_with(|| create_tool(id));
        tool.ui(ui);
    }
}

impl eframe::App for OxbenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let palette_shortcut = ctx.format_shortcut(&PALETTE_SHORTCUT);
        let mut actions = Vec::new();
        self.updates.poll();
        self.collect_desktop_actions(&ctx, &mut actions);
        self.collect_shortcut_actions(&ctx, &mut actions);

        let palette = Palette::of_context(&ctx);
        let window = ui.max_rect();
        paint_canvas(ui.painter(), window, &palette);
        let sidebar_mode = if window.width() < COMPACT_SIDEBAR_BELOW {
            SidebarMode::Compact
        } else {
            SidebarMode::Full
        };
        // Each mode is its own panel, so the width the user dragged the full sidebar to
        // survives a trip through the icon-only one.
        let sidebar = match sidebar_mode {
            SidebarMode::Full => egui::Panel::left("sidebar")
                .resizable(true)
                .default_size(SIDEBAR_WIDTH)
                .min_size(SIDEBAR_MIN_WIDTH),
            SidebarMode::Compact => egui::Panel::left("sidebar_compact")
                .resizable(false)
                .exact_size(COMPACT_SIDEBAR_WIDTH),
        };
        sidebar
            .show_separator_line(false)
            .frame(
                egui::Frame::default()
                    .fill(palette.sidebar)
                    .inner_margin(egui::Margin::symmetric(SIDEBAR_PADDING.cast_signed(), 0)),
            )
            .show(ui, |ui| {
                let edge = ui.max_rect().right() + f32::from(SIDEBAR_PADDING);
                ui.painter().vline(
                    edge - 0.5,
                    ui.clip_rect().y_range(),
                    egui::Stroke::new(1.0, palette.sidebar_border),
                );
                self.show_update_notice(ui, sidebar_mode);
                show_sidebar(
                    ui,
                    &self.workspace,
                    &palette_shortcut,
                    sidebar_mode,
                    &mut actions,
                );
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                paint_pattern(ui.painter(), ui.max_rect(), &palette);
                paint_page_art(
                    ui.painter(),
                    ui.max_rect(),
                    &palette,
                    self.workspace.active_tool.map_or(Motif::Home, Motif::Tool),
                    self.page_number(),
                );
                Backdrop {
                    window,
                    content: ui.max_rect(),
                    page: self.page_number(),
                }
                .remember(&ctx);
                egui::Frame::default()
                    .inner_margin(egui::Margin {
                        left: 32,
                        right: 32,
                        top: 20,
                        bottom: 16,
                    })
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        self.show_content(ui, &mut actions);
                    });
            });
        self.palette.show(&ctx, &mut actions);
        for tool in self.tools.values_mut() {
            tool.background(&ctx);
        }
        actions.extend(
            take_tool_requests(&ctx)
                .into_iter()
                .map(AppAction::OpenTool),
        );

        for action in actions {
            self.apply_action(&ctx, action);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = SavedState {
            workspace: self.workspace.clone(),
            theme: self.theme,
            settings: self.settings,
        };
        eframe::set_value(storage, eframe::APP_KEY, &saved);
    }
}

#[cfg(test)]
mod ui_tests;
