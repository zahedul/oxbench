//! Drives the Markdown Previewer headlessly with clicks and typing.

use eframe::egui;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{DocumentView, MarkdownPreviewer};
use crate::style::install_style;
use crate::tool::Tool;

fn open_previewer() -> Harness<'static, MarkdownPreviewer> {
    // About the content area of a 1280-point-wide window, beside the sidebar.
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 720.0))
        .with_context_setup(install_style)
        .build_ui_state(
            |ui, previewer: &mut MarkdownPreviewer| previewer.ui(ui),
            MarkdownPreviewer::default(),
        );
    harness.run();
    harness
}

fn open_previewer_with(markdown: &str) -> Harness<'static, MarkdownPreviewer> {
    let mut harness = open_previewer();
    harness.state_mut().replace_input(markdown.to_owned(), None);
    harness.run();
    harness
}

/// The top of a heading as the preview draws it, not its outline entry.
fn preview_heading_top(harness: &Harness<'_, MarkdownPreviewer>, title: &str) -> f32 {
    harness
        .get_by_role_and_label(Role::Label, title)
        .rect()
        .top()
}

#[test]
fn starts_with_a_hint() {
    let mut harness = open_previewer();
    harness.get_by_label("Write Markdown, or open a .md file.");
    harness.get_by_label("Headings appear here.");
    harness.get_by_role_and_label(Role::Tab, "Preview").click();
    harness.run();
    harness.get_by_label("Nothing to preview yet. Write some Markdown first.");
}

#[test]
fn typing_renders_the_preview_and_counts() {
    let mut harness = open_previewer();
    harness.get_by_role(Role::MultilineTextInput).focus();
    harness.run();
    harness
        .get_by_role(Role::MultilineTextInput)
        .type_text("# Hello\n\nSome **bold** words here.");
    harness.run();
    assert!(
        harness
            .state()
            .rendered
            .html
            .contains("<strong>bold</strong>")
    );
    harness.get_by_label("3 lines");
    harness.get_by_label("5 words");
    harness.get_by_label("1 heading");
    harness.get_by_role_and_label(Role::Tab, "Preview").click();
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Hello");
}

#[test]
fn the_sample_opens_in_the_preview_and_fills_the_outline() {
    let mut harness = open_previewer();
    harness.get_by_label("Load sample").click();
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Preview);
    for title in [
        "Release checklist",
        "Before you tag",
        "Commands",
        "Platforms",
        "Notes",
    ] {
        assert!(
            harness.query_all_by_label(title).count() >= 1,
            "{title} is missing"
        );
    }
    harness.get_by_label("5 headings");
}

#[test]
fn clicking_an_outline_heading_scrolls_the_preview_to_it() {
    let filler = "A line of text that pads the page.\n\n".repeat(80);
    let mut harness = open_previewer_with(&format!("# Top\n\n{filler}## Far below\n\n{filler}"));
    assert_eq!(harness.state().view, DocumentView::Markdown);
    harness
        .get_by_role_and_label(Role::Button, "Far below")
        .click();
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Preview);
    let top = preview_heading_top(&harness, "Far below");
    assert!((0.0..400.0).contains(&top), "the heading is at {top}");
}

#[test]
fn the_outline_can_be_hidden() {
    let mut harness = open_previewer();
    harness
        .get_by_role_and_label(Role::Button, "Outline")
        .click();
    harness.run();
    assert!(!harness.state().is_outline_shown);
    assert!(harness.query_by_label("Headings appear here.").is_none());
}

#[test]
fn opening_a_file_shows_its_name_and_text() {
    let directory = std::env::temp_dir().join(format!("oxbench-md-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("notes.md");
    std::fs::write(&path, "# Notes\n\nFrom disk.").unwrap();
    let mut harness = open_previewer();
    harness.state_mut().open_file(&path);
    harness.run();
    harness.get_by_label("notes.md");
    assert_eq!(harness.state().file_stem(), "notes");
    assert!(harness.state().rendered.html.contains("<p>From disk.</p>"));

    harness.state_mut().open_file(&directory.join("missing.md"));
    harness.run();
    harness.get_by_label_contains("Couldn't open missing.md");
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn clear_empties_the_editor_and_forgets_the_file() {
    let mut harness = open_previewer_with("# Something");
    harness.state_mut().file_name = Some("a.md".to_owned());
    harness.get_by_label("Clear").click();
    harness.run();
    assert_eq!(harness.state().input, "");
    assert_eq!(harness.state().file_stem(), "document");
    assert_eq!(harness.state().view, DocumentView::Markdown);
}

#[test]
fn the_shortcut_switches_between_markdown_and_preview() {
    let mut harness = open_previewer_with("# Title");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::E);
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Preview);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::E);
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Markdown);
}

/// Images aren't loaded at all: the app has no network or file image loader, so Oxbench stays
/// offline. Image links must still leave the rest of the page working.
#[test]
fn image_links_leave_the_page_working() {
    let mut harness = open_previewer_with(
        "# Logo\n\n![The logo](https://example.com/logo.png)\n\n![Local](logo.png)",
    );
    harness.run();
    harness.get_by_label("1 heading");
}
