//! Markdown Previewer: write Markdown, see it rendered with an outline of its sections, follow
//! its links, and export it as HTML. Everything is drawn on this device.

mod code_view;
mod er_view;
mod inline_text;
mod preview;
mod scroll_rail;
mod table_view;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::backend::markdown::document::{Block, parse_document, plain_text};
use crate::backend::markdown::links::{LinkTarget, resolve_link};
use crate::backend::markdown::{
    MarkdownStats, find_document_title, measure_markdown, render_html, render_html_page,
};
use eframe::egui;

use crate::backend::save_file::{Readers, SaveOutcome, save_with_dialog};
use crate::components::code_editor::{Syntax, show_numbered_editor};
use crate::components::copy_button::show_copy_button;
use crate::components::icon_button::{primary_button, show_small_button};
use crate::components::panel_card::{BodyPadding, show_panel_card};
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;
use preview::show_preview;
pub use preview::{PreviewState, show_inline_markdown};

const SAMPLE_MARKDOWN: &str = r#"# Release checklist

A short guide to shipping a **new version** of the app. Read [Before you tag](#before-you-tag)
first, and see [Platforms](#platforms) for what each build produces.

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

| Platform | Installer | Signed | Notes |
|---|---|:---:|---|
| macOS | `.dmg` for Apple Silicon and Intel | ~~no~~ soon | Open it from System Settings the first time |
| Windows | `.exe` | no | SmartScreen may warn about an unknown publisher |
| Linux | `.deb` and `.AppImage` | no | Global shortcuts need X11 |

## Data model

```mermaid
erDiagram
    releases ||--o{ installers : "ships"
    installers ||--|| checksums : "listed in"
    releases ||--o{ notes : "described by"
```

1. Drafts stay private until you publish them.
2. Checksums are listed in `SHA256SUMS`.[^sums]

[^sums]: One SHA-256 line per installer.
"#;

const PANE_GAP: f32 = 16.0;
const OUTLINE_WIDTH: f32 = 230.0;
const OUTLINE_ROW_PADDING: i8 = 7;
const FOOTER_HEIGHT: f32 = 30.0;
const MIN_BODY_HEIGHT: f32 = 160.0;
const RIGHT_ACTIONS_WIDTH: f32 = 330.0;
const DEFAULT_FILE_STEM: &str = "document";
const FOOTER_NOTE: &str = "LINKS TO OTHER .MD FILES OPEN IN THE PREVIEWER · ANCHORS SCROLL";
const SAVE_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const OPEN_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
const SWITCH_VIEW_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::E);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DocumentView {
    Split,
    #[default]
    Editor,
    Preview,
}

impl DocumentView {
    const ALL: [DocumentView; 3] = [
        DocumentView::Split,
        DocumentView::Editor,
        DocumentView::Preview,
    ];

    const fn label(self) -> &'static str {
        match self {
            DocumentView::Split => "Split",
            DocumentView::Editor => "Editor",
            DocumentView::Preview => "Preview",
        }
    }

    /// ⌘E goes from the editor to the preview and back.
    const fn switched(self) -> Self {
        match self {
            DocumentView::Editor => DocumentView::Preview,
            DocumentView::Split | DocumentView::Preview => DocumentView::Editor,
        }
    }
}

/// One entry of the outline: a top-level section of the document.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Section {
    title: String,
    anchor: String,
}

/// Everything derived from the text, rebuilt only when it changes.
#[derive(Default)]
struct Rendered {
    blocks: Vec<Block>,
    sections: Vec<Section>,
    html: String,
    stats: MarkdownStats,
}

impl Rendered {
    fn from_markdown(markdown: &str) -> Self {
        let blocks = parse_document(markdown);
        Self {
            sections: list_sections(&blocks),
            blocks,
            html: render_html(markdown),
            stats: measure_markdown(markdown),
        }
    }
}

#[derive(Default)]
pub struct MarkdownPreviewer {
    input: String,
    /// The file last opened or saved: its name is offered again when saving, and its folder is
    /// where links to other Markdown files are looked up.
    file_path: Option<PathBuf>,
    view: DocumentView,
    is_input_changed: bool,
    rendered: Rendered,
    preview: PreviewState,
    current_anchor: Option<String>,
    /// How far through the page the reader is, from 0 to 1, as of the last frame.
    read_fraction: f32,
    notice: Option<(StatusTone, String)>,
}

impl MarkdownPreviewer {
    fn rerender_if_changed(&mut self) {
        if !self.is_input_changed {
            return;
        }
        self.is_input_changed = false;
        self.rendered = Rendered::from_markdown(&self.input);
        self.preview.forget_document();
    }

    fn replace_input(&mut self, text: String, file_path: Option<PathBuf>) {
        self.input = text;
        self.file_path = file_path;
        self.notice = None;
        self.current_anchor = None;
        self.is_input_changed = true;
    }

    fn file_name(&self) -> Option<String> {
        self.file_path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
    }

    /// The opened file's name without its extension, for naming saved and exported files.
    fn file_stem(&self) -> String {
        self.file_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
                || DEFAULT_FILE_STEM.to_owned(),
                |stem| stem.to_string_lossy().into_owned(),
            )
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

    fn open_file(&mut self, path: &Path) -> bool {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                self.replace_input(text, Some(path.to_path_buf()));
                if self.view == DocumentView::Editor {
                    self.view = DocumentView::Preview;
                }
                true
            }
            Err(error) => {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                self.notice = Some((StatusTone::Error, format!("Couldn't open {name}: {error}.")));
                false
            }
        }
    }

    fn follow_link(&mut self, ctx: &egui::Context, link: &str) {
        let base_dir = self.file_path.as_deref().and_then(Path::parent);
        match resolve_link(link, base_dir) {
            LinkTarget::Heading(anchor) => self.preview.scroll_to(anchor),
            LinkTarget::MarkdownFile { path, anchor } => {
                if self.open_file(&path)
                    && let Some(anchor) = anchor
                {
                    self.preview.scroll_to(anchor);
                }
            }
            LinkTarget::External(target) => {
                let has_scheme = target.contains("://") || target.starts_with("mailto:");
                if self.file_path.is_none() && !has_scheme {
                    self.notice = Some((
                        StatusTone::Warning,
                        format!("Open the file from disk to follow \"{target}\"."),
                    ));
                    return;
                }
                ctx.open_url(egui::OpenUrl::new_tab(target));
            }
        }
    }

    fn save_markdown(&mut self) {
        let default_name = self
            .file_name()
            .unwrap_or_else(|| format!("{}.md", self.file_stem()));
        let outcome = save_with_dialog(
            "Save Markdown",
            &default_name,
            Some(("Markdown", &["md", "markdown"])),
            self.input.as_bytes(),
            Readers::Anyone,
        );
        if let Some(SaveOutcome::Saved { file_name }) = &outcome {
            let folder = self.file_path.as_deref().and_then(Path::parent);
            self.file_path = Some(
                folder.map_or_else(|| PathBuf::from(file_name), |folder| folder.join(file_name)),
            );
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

    fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        let has_text = !self.input.trim().is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let options = DocumentView::ALL.map(|view| (view, view.label()));
            show_view_tabs(ui, &mut self.view, &options);
            if let Some(file_name) = self.file_name() {
                show_tone_pill(ui, &file_name, PillTone::Accent);
            }
            if has_text {
                self.show_stats(ui);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui
                    .add_enabled(has_text, primary_button(ui, "Export"))
                    .on_hover_text("Save the page as an HTML file")
                    .clicked()
                {
                    self.export_html();
                }
                show_copy_button(ui, "Copy HTML", &self.rendered.html);
                let open_shortcut = ui.ctx().format_shortcut(&OPEN_SHORTCUT);
                if ui
                    .button("Open…")
                    .on_hover_text(format!("Open a Markdown file ({open_shortcut})"))
                    .clicked()
                {
                    self.pick_and_open_file();
                }
            });
        });
    }

    /// Lines, words, tables and diagrams, left out when the toolbar has no room for them.
    fn show_stats(&self, ui: &mut egui::Ui) {
        let stats = self.rendered.stats;
        let mut facts = vec![
            count_noun(stats.lines, "line"),
            count_noun(stats.words, "word"),
        ];
        if stats.tables > 0 {
            facts.push(count_noun(stats.tables, "table"));
        }
        if stats.diagrams > 0 {
            facts.push(count_noun(stats.diagrams, "diagram"));
        }
        let text = facts.join(" · ").to_uppercase();
        let font = mono_font(12.0, Weight::Medium);
        let width = ui
            .painter()
            .layout_no_wrap(text.clone(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x;
        if ui.available_width() - width < RIGHT_ACTIONS_WIDTH {
            return;
        }
        ui.label(
            egui::RichText::new(text)
                .font(font)
                .color(Palette::of(ui).text_weak),
        );
    }

    fn show_panes(&mut self, ui: &mut egui::Ui, height: f32) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = PANE_GAP;
            match self.view {
                DocumentView::Editor => {
                    self.show_editor_pane(ui, egui::vec2(ui.available_width(), height));
                }
                DocumentView::Preview => {
                    self.show_outline_pane(ui, egui::vec2(OUTLINE_WIDTH, height));
                    self.show_preview_pane(ui, egui::vec2(ui.available_width(), height));
                }
                DocumentView::Split => {
                    let half = ((ui.available_width() - PANE_GAP) / 2.0).floor();
                    self.show_editor_pane(ui, egui::vec2(half, height));
                    self.show_preview_pane(ui, egui::vec2(ui.available_width(), height));
                }
            }
        });
    }

    fn show_outline_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let mut target: Option<String> = None;
        let current = self.current_anchor.clone();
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
                *target = show_outline(ui, &self.rendered.sections, current.as_deref());
            },
        );
        if let Some(anchor) = target {
            self.preview.scroll_to(anchor);
        }
    }

    fn show_editor_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let mut is_changed = false;
        let mut action = None;
        show_panel_card(
            ui,
            "markdown_editor_card",
            size,
            BodyPadding::EdgeToEdge,
            &mut self.input,
            |ui, input| {
                show_section_title(ui, "Markdown");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let has_text = !input.is_empty();
                    if show_small_button(ui, "Save…", "Save the Markdown as a file", has_text)
                        .clicked()
                    {
                        action = Some(EditorAction::Save);
                    }
                    if show_small_button(ui, "Clear", "Clear", has_text).clicked() {
                        action = Some(EditorAction::Clear);
                    }
                    if show_small_button(ui, "Load sample", "Load sample", true).clicked() {
                        action = Some(EditorAction::LoadSample);
                    }
                });
            },
            |ui, input| {
                is_changed = show_numbered_editor(
                    ui,
                    "markdown_input",
                    input,
                    "Write or paste Markdown here",
                    Syntax::Plain,
                )
                .changed();
            },
        );
        if is_changed {
            self.notice = None;
            self.is_input_changed = true;
        }
        match action {
            Some(EditorAction::Save) => self.save_markdown(),
            Some(EditorAction::Clear) => self.replace_input(String::new(), None),
            Some(EditorAction::LoadSample) => {
                self.replace_input(SAMPLE_MARKDOWN.to_owned(), None);
                if self.view == DocumentView::Editor {
                    self.view = DocumentView::Preview;
                }
            }
            None => {}
        }
    }

    fn show_preview_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let progress = self.reading_progress();
        let mut clicked_link = None;
        show_panel_card(
            ui,
            "markdown_preview_card",
            size,
            BodyPadding::EdgeToEdge,
            self,
            |ui, _| {
                show_section_title(ui, "Preview");
                if let Some(progress) = &progress {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(progress)
                                .font(mono_font(12.0, Weight::Medium))
                                .color(Palette::of(ui).text_weak),
                        );
                    });
                }
            },
            |ui, previewer| clicked_link = previewer.show_preview_body(ui),
        );
        if let Some(link) = clicked_link {
            self.follow_link(ui.ctx(), &link);
        }
    }

    fn show_preview_body(&mut self, ui: &mut egui::Ui) -> Option<String> {
        if self.input.trim().is_empty() {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.weak("Nothing to preview yet. Write some Markdown, open a file, or");
                if ui.link("load the sample").clicked() {
                    self.replace_input(SAMPLE_MARKDOWN.to_owned(), None);
                }
            });
            return None;
        }
        let section_anchors: Vec<&str> = self
            .rendered
            .sections
            .iter()
            .map(|section| section.anchor.as_str())
            .collect();
        let output = show_preview(
            ui,
            &self.rendered.blocks,
            &section_anchors,
            &mut self.preview,
        );
        self.read_fraction = output.read_fraction;
        let current_anchor = output
            .current_anchor
            .and_then(|anchor| self.outline_entry_for(&anchor));
        if current_anchor != self.current_anchor {
            self.current_anchor = current_anchor;
            // The header and outline were drawn before the page found its section.
            ui.ctx().request_repaint();
        }
        if let Some(anchor) = output.missing_anchor {
            self.notice = Some((
                StatusTone::Warning,
                format!("There is no heading \"#{anchor}\" in this document."),
            ));
        }
        output.clicked_link
    }

    /// "8% READ · SECTION 1 OF 13" for the preview's header.
    fn reading_progress(&self) -> Option<String> {
        let sections = &self.rendered.sections;
        let anchor = self.current_anchor.as_deref()?;
        let index = sections
            .iter()
            .position(|section| section.anchor == anchor)?;
        let percent = (self.read_fraction * 100.0).round();
        Some(format!(
            "{percent}% READ · SECTION {} OF {}",
            index + 1,
            sections.len()
        ))
    }

    /// The outline lists top-level sections only; a sub-heading belongs to the section above it,
    /// and the title and text before the first section count as the first section.
    fn outline_entry_for(&self, anchor: &str) -> Option<String> {
        let mut current = self
            .rendered
            .sections
            .first()
            .map(|section| section.anchor.clone());
        for block in &self.rendered.blocks {
            let Block::Heading {
                anchor: heading, ..
            } = block
            else {
                continue;
            };
            if self
                .rendered
                .sections
                .iter()
                .any(|section| &section.anchor == heading)
            {
                current = Some(heading.clone());
            }
            if heading == anchor {
                break;
            }
        }
        current
    }

    fn show_footer(&self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            show_tone_pill(ui, "Rendered locally", PillTone::Success);
            if let Some((tone, message)) = &self.notice {
                show_status(ui, *tone, message);
                return;
            }
            ui.label(
                egui::RichText::new(FOOTER_NOTE)
                    .font(mono_font(12.0, Weight::Medium))
                    .color(palette.text_weak),
            );
        });
    }
}

#[derive(Clone, Copy)]
enum EditorAction {
    Save,
    Clear,
    LoadSample,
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
            self.view = self.view.switched();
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

/// The outline's entries. A document whose only top-level heading is its title lists the
/// sections one level below it; otherwise it lists its top-level headings.
fn list_sections(blocks: &[Block]) -> Vec<Section> {
    let headings: Vec<(u8, &str, String)> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading {
                level,
                anchor,
                content,
            } => Some((*level, anchor.as_str(), plain_text(content))),
            _ => None,
        })
        .collect();
    let Some(top_level) = headings.iter().map(|(level, ..)| *level).min() else {
        return Vec::new();
    };
    let title_count = headings
        .iter()
        .filter(|(level, ..)| *level == top_level)
        .count();
    let level_below = headings
        .iter()
        .map(|(level, ..)| *level)
        .filter(|level| *level > top_level)
        .min();
    let section_level = match level_below {
        Some(level) if title_count == 1 => level,
        _ => top_level,
    };
    headings
        .into_iter()
        .filter(|(level, ..)| *level == section_level)
        .map(|(_, anchor, title)| Section {
            title,
            anchor: anchor.to_owned(),
        })
        .collect()
}

/// Lists the sections, marking the one being read. Returns the anchor of the one clicked.
fn show_outline(ui: &mut egui::Ui, sections: &[Section], current: Option<&str>) -> Option<String> {
    if sections.is_empty() {
        ui.weak("Headings appear here.");
        return None;
    }
    let palette = Palette::of(ui);
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .id_salt("markdown_outline")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for section in sections {
                let is_current = current == Some(section.anchor.as_str());
                let (weight, color, fill) = if is_current {
                    (Weight::Semibold, palette.accent_text, palette.accent_soft)
                } else {
                    (Weight::Regular, palette.text, egui::Color32::TRANSPARENT)
                };
                let title = egui::RichText::new(&section.title)
                    .font(text_font(13.5, weight))
                    .color(color);
                let response = egui::Frame::new()
                    .fill(fill)
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(10, OUTLINE_ROW_PADDING))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(title).wrap().sense(egui::Sense::click()))
                    })
                    .inner;
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    clicked = Some(section.anchor.clone());
                }
            }
        });
    clicked
}

fn count_noun(count: usize, noun: &str) -> String {
    let formatted = group_thousands(count);
    if count == 1 {
        format!("{formatted} {noun}")
    } else {
        format!("{formatted} {noun}s")
    }
}

/// `4220` as `4,220`.
fn group_thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}
