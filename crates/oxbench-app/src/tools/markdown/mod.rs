//! Markdown Previewer: an editor on the left, the rendered page on the right, an optional
//! outline of headings, and HTML export.

#[cfg(test)]
mod tests;

use std::path::Path;

use eframe::egui;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use oxbench_core::markdown::{
    AnchoredMarkdown, Heading, MarkdownStats, anchor_headings, find_document_title,
    measure_markdown, render_html, render_html_page,
};

use crate::save_file::{Readers, SaveOutcome, save_with_dialog};
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;
use crate::tool::Tool;
use crate::widgets::code_editor::{Syntax, show_numbered_editor};
use crate::widgets::copy_button::show_copy_text_button;
use crate::widgets::icon_button::show_small_button;
use crate::widgets::panel_card::{BodyPadding, show_panel_card};
use crate::widgets::section_title::show_section_title;
use crate::widgets::status::{StatusTone, show_status};
use crate::widgets::view_tabs::show_small_tabs;

const SAMPLE_MARKDOWN: &str = r"# Release checklist

A short guide to shipping a **new version**. See [Before you tag](#before-you-tag) first.

## Before you tag

- [x] Update the version in `Cargo.toml`
- [x] Run the tests
- [ ] Write the release notes

> Tags start the release workflow, so push one only when the branch is ready.

## Commands

```sh
cargo test --all
git tag v0.2.0 && git push origin v0.2.0
```

## Platforms

| Platform | Installer | Signed |
|---|---|:---:|
| macOS | `.dmg` | ~~no~~ soon |
| Windows | `.exe` | no |
| Linux | `.deb`, `.AppImage` | no |

### Notes

1. Drafts stay private until you publish them.
2. Checksums are listed in `SHA256SUMS`.[^sums]

[^sums]: One SHA-256 line per installer.
";

const PANE_GAP: f32 = 16.0;
const OUTLINE_WIDTH: f32 = 220.0;
const OUTLINE_INDENT: f32 = 12.0;
const FOOTER_HEIGHT: f32 = 20.0;
const MIN_BODY_HEIGHT: f32 = 160.0;
const PREVIEW_MARGIN: f32 = 20.0;
/// How far body text moves from the normal text colour towards the weak one in the preview.
const BODY_TEXT_SOFTENING: f32 = 0.55;
const DEFAULT_FILE_STEM: &str = "document";
const SAVE_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const OPEN_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
const SWITCH_VIEW_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::E);

/// Everything derived from the text, rebuilt only when it changes.
#[derive(Default)]
struct Rendered {
    anchored: AnchoredMarkdown,
    html: String,
    stats: MarkdownStats,
}

impl Rendered {
    fn from_markdown(markdown: &str) -> Self {
        Self {
            anchored: anchor_headings(markdown),
            html: render_html(markdown),
            stats: measure_markdown(markdown),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DocumentView {
    #[default]
    Markdown,
    Preview,
}

impl DocumentView {
    const ALL: [DocumentView; 2] = [DocumentView::Markdown, DocumentView::Preview];

    const fn label(self) -> &'static str {
        match self {
            DocumentView::Markdown => "Markdown",
            DocumentView::Preview => "Preview",
        }
    }

    const fn other(self) -> Self {
        match self {
            DocumentView::Markdown => DocumentView::Preview,
            DocumentView::Preview => DocumentView::Markdown,
        }
    }
}

pub struct MarkdownPreviewer {
    input: String,
    /// The file last opened or saved, offered again as the name to save under.
    file_name: Option<String>,
    view: DocumentView,
    is_outline_shown: bool,
    is_input_changed: bool,
    rendered: Rendered,
    preview_cache: CommonMarkCache,
    notice: Option<(StatusTone, String)>,
}

impl Default for MarkdownPreviewer {
    fn default() -> Self {
        Self {
            input: String::new(),
            file_name: None,
            view: DocumentView::default(),
            is_outline_shown: true,
            is_input_changed: false,
            rendered: Rendered::default(),
            preview_cache: CommonMarkCache::default(),
            notice: None,
        }
    }
}

impl MarkdownPreviewer {
    fn rerender_if_changed(&mut self) {
        if !self.is_input_changed {
            return;
        }
        self.is_input_changed = false;
        self.rendered = Rendered::from_markdown(&self.input);
    }

    fn replace_input(&mut self, text: String, file_name: Option<String>) {
        self.input = text;
        self.file_name = file_name;
        self.notice = None;
        self.is_input_changed = true;
    }

    fn pick_and_open_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open Markdown")
            .add_filter("Markdown", &["md", "markdown", "mdown", "txt"])
            .pick_file()
        else {
            return;
        };
        self.open_file(&path);
    }

    fn open_file(&mut self, path: &Path) {
        let file_name = describe_file_name(path);
        match std::fs::read_to_string(path) {
            Ok(text) => {
                self.replace_input(text, Some(file_name));
                self.view = DocumentView::Preview;
            }
            Err(error) => {
                self.notice = Some((
                    StatusTone::Error,
                    format!("Couldn't open {file_name}: {error}."),
                ));
            }
        }
    }

    fn save_markdown(&mut self) {
        let default_name = self
            .file_name
            .clone()
            .unwrap_or_else(|| format!("{}.md", self.file_stem()));
        let outcome = save_with_dialog(
            "Save Markdown",
            &default_name,
            Some(("Markdown", &["md", "markdown"])),
            self.input.as_bytes(),
            Readers::Anyone,
        );
        if let Some(SaveOutcome::Saved { file_name }) = &outcome {
            self.file_name = Some(file_name.clone());
        }
        self.show_outcome(outcome);
    }

    fn export_html(&mut self) {
        let title = find_document_title(&self.input).unwrap_or_else(|| self.file_stem());
        let page = render_html_page(&title, &self.input);
        let outcome = save_with_dialog(
            "Export HTML",
            &format!("{}.html", self.file_stem()),
            Some(("HTML page", &["html", "htm"])),
            page.as_bytes(),
            Readers::Anyone,
        );
        self.show_outcome(outcome);
    }

    fn show_outcome(&mut self, outcome: Option<SaveOutcome>) {
        self.notice = outcome.map(|outcome| {
            let tone = match outcome {
                SaveOutcome::Saved { .. } => StatusTone::Success,
                SaveOutcome::Failed { .. } => StatusTone::Error,
            };
            (tone, outcome.describe())
        });
    }

    /// The opened file's name without its extension, for naming saved and exported files.
    fn file_stem(&self) -> String {
        self.file_name
            .as_deref()
            .and_then(|name| Path::new(name).file_stem())
            .map_or_else(
                || DEFAULT_FILE_STEM.to_owned(),
                |stem| stem.to_string_lossy().into_owned(),
            )
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        let has_text = !self.input.is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui.button("Open file…").clicked() {
                self.pick_and_open_file();
            }
            if ui
                .add_enabled(has_text, egui::Button::new("Save…"))
                .on_hover_text("Save the Markdown as a file")
                .clicked()
            {
                self.save_markdown();
            }
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            if ui
                .add(egui::Button::new("Outline").selected(self.is_outline_shown))
                .on_hover_text("List the headings beside the document")
                .clicked()
            {
                self.is_outline_shown = !self.is_outline_shown;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear").clicked() {
                    self.replace_input(String::new(), None);
                    self.view = DocumentView::Markdown;
                }
                if ui.button("Load sample").clicked() {
                    self.replace_input(SAMPLE_MARKDOWN.to_owned(), None);
                    self.view = DocumentView::Preview;
                }
            });
        });
    }

    fn show_panes(&mut self, ui: &mut egui::Ui, height: f32) {
        let outline_space = if self.is_outline_shown {
            OUTLINE_WIDTH + PANE_GAP
        } else {
            0.0
        };
        let document_width = (ui.available_width() - outline_space).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = PANE_GAP;
            if self.is_outline_shown {
                self.show_outline_pane(ui, egui::vec2(OUTLINE_WIDTH, height));
            }
            self.show_document_pane(ui, egui::vec2(document_width, height));
        });
    }

    fn show_outline_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let mut target: Option<String> = None;
        show_panel_card(
            ui,
            "markdown_outline_card",
            size,
            BodyPadding::Padded,
            &mut target,
            |ui, _| {
                show_section_title(ui, "Outline");
            },
            |ui, target| {
                *target = show_outline(ui, &self.rendered.anchored.headings);
            },
        );
        if let Some(anchor) = target {
            self.view = DocumentView::Preview;
            self.preview_cache
                .scroll_to_heading(&preview_id(), Some(anchor));
        }
    }

    /// One card that shows either the Markdown or the rendered page, so each gets the full width.
    fn show_document_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let mut should_export = false;
        let mut is_changed = false;
        show_panel_card(
            ui,
            "markdown_document_card",
            size,
            BodyPadding::EdgeToEdge,
            self,
            |ui, previewer| {
                let options = DocumentView::ALL.map(|view| (view, view.label()));
                show_small_tabs(ui, &mut previewer.view, &options);
                if let Some(file_name) = &previewer.file_name {
                    ui.add_space(10.0);
                    show_meta(ui, file_name);
                }
                let has_text = !previewer.input.trim().is_empty();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    should_export =
                        show_small_button(ui, "Export HTML…", "Export HTML", has_text).clicked();
                    show_copy_text_button(ui, "Copy HTML", &previewer.rendered.html);
                });
            },
            |ui, previewer| match previewer.view {
                DocumentView::Markdown => {
                    is_changed = show_numbered_editor(
                        ui,
                        "markdown_input",
                        &mut previewer.input,
                        "Write or paste Markdown here",
                        Syntax::Plain,
                    )
                    .changed();
                }
                DocumentView::Preview => previewer.show_preview(ui),
            },
        );
        if is_changed {
            self.notice = None;
            self.is_input_changed = true;
        }
        if should_export {
            self.export_html();
        }
    }

    fn show_preview(&mut self, ui: &mut egui::Ui) {
        if self.input.trim().is_empty() {
            ui.add_space(PREVIEW_MARGIN);
            ui.horizontal(|ui| {
                ui.add_space(PREVIEW_MARGIN);
                ui.weak("Nothing to preview yet. Write some Markdown first.");
            });
            return;
        }
        // egui draws **bold** in its "strong" colour rather than a heavier font, and the theme
        // makes that colour the accent, which reads as a link. Bold gets full contrast instead,
        // over body text a step softer, so it still stands out.
        let palette = Palette::of(ui);
        let visuals = ui.visuals_mut();
        visuals.widgets.active.fg_stroke.color = palette.text_strong;
        visuals.widgets.noninteractive.fg_stroke.color = palette
            .text
            .lerp_to_gamma(palette.text_weak, BODY_TEXT_SOFTENING);
        egui::ScrollArea::vertical()
            .id_salt("markdown_preview_scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                let page_width = ui.available_width() - 2.0 * PREVIEW_MARGIN;
                ui.add_space(PREVIEW_MARGIN);
                ui.horizontal_top(|ui| {
                    ui.add_space(PREVIEW_MARGIN);
                    ui.vertical(|ui| {
                        ui.set_width(page_width);
                        CommonMarkViewer::new()
                            .enable_scroll_to_heading(true)
                            .show_alt_text_on_hover(true)
                            .show_with_id(
                                preview_id(),
                                ui,
                                &mut self.preview_cache,
                                &self.rendered.anchored.text,
                            );
                    });
                });
                ui.add_space(PREVIEW_MARGIN);
            });
    }

    fn show_footer(&self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let save = ui.ctx().format_shortcut(&SAVE_SHORTCUT);
            let open = ui.ctx().format_shortcut(&OPEN_SHORTCUT);
            let switch = ui.ctx().format_shortcut(&SWITCH_VIEW_SHORTCUT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{switch} to switch view · {open} to open · {save} to save"
                    ))
                    .font(text_font(12.5, Weight::Regular))
                    .color(palette.text_weak),
                );
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.show_footer_facts(ui, &palette);
                });
            });
        });
    }

    fn show_footer_facts(&self, ui: &mut egui::Ui, palette: &Palette) {
        if let Some((tone, message)) = &self.notice {
            show_status(ui, *tone, message);
            return;
        }
        if self.input.is_empty() {
            show_status(
                ui,
                StatusTone::Neutral,
                "Write Markdown, or open a .md file.",
            );
            return;
        }
        let stats = self.rendered.stats;
        let facts = [
            count_noun(stats.lines, "line"),
            count_noun(stats.words, "word"),
            count_noun(self.rendered.anchored.headings.len(), "heading"),
            format!("{} min read", stats.reading_minutes.max(1)),
        ];
        for fact in facts {
            ui.label(
                egui::RichText::new(fact)
                    .font(mono_font(12.5, Weight::Regular))
                    .color(palette.text_weak),
            );
        }
    }
}

impl Tool for MarkdownPreviewer {
    fn ui(&mut self, ui: &mut egui::Ui) {
        // Taken before the editor runs, so the keys don't also type into it.
        if ui.input_mut(|input| input.consume_shortcut(&OPEN_SHORTCUT)) {
            self.pick_and_open_file();
        }
        if ui.input_mut(|input| input.consume_shortcut(&SAVE_SHORTCUT)) && !self.input.is_empty() {
            self.save_markdown();
        }
        if ui.input_mut(|input| input.consume_shortcut(&SWITCH_VIEW_SHORTCUT)) {
            self.view = self.view.other();
        }
        self.rerender_if_changed();
        self.show_toolbar(ui);
        ui.add_space(16.0);
        // Panes get what is left after reserving the footer, so it is never pushed off-screen.
        let body_height = (ui.available_height() - FOOTER_HEIGHT - 14.0).max(MIN_BODY_HEIGHT);
        self.show_panes(ui, body_height);
        ui.add_space(14.0);
        self.show_footer(ui);
    }
}

fn preview_id() -> egui::Id {
    egui::Id::unique("markdown_preview")
}

/// Lists the headings, indented by level. Returns the anchor of the one clicked.
fn show_outline(ui: &mut egui::Ui, headings: &[Heading]) -> Option<String> {
    if headings.is_empty() {
        ui.weak("Headings appear here.");
        return None;
    }
    let palette = Palette::of(ui);
    let top_level = headings
        .iter()
        .map(|heading| heading.level)
        .min()
        .unwrap_or(1);
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .id_salt("markdown_outline")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for heading in headings {
                let depth = heading.level.saturating_sub(top_level);
                let weight = if depth == 0 {
                    Weight::Semibold
                } else {
                    Weight::Regular
                };
                let color = if depth == 0 {
                    palette.text_strong
                } else {
                    palette.text_weak
                };
                ui.horizontal(|ui| {
                    ui.add_space(OUTLINE_INDENT * f32::from(depth));
                    let title = egui::RichText::new(&heading.title)
                        .font(text_font(13.0, weight))
                        .color(color);
                    let response = ui
                        .add(egui::Button::new(title).frame(false).truncate())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if response.clicked() {
                        clicked = Some(heading.anchor.clone());
                    }
                });
            }
        });
    clicked
}

fn show_meta(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(mono_font(12.0, Weight::Regular))
            .color(Palette::of(ui).text_faint),
    );
}

fn describe_file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn count_noun(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
