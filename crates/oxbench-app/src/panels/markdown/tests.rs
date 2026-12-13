//! Drives the Markdown Previewer headlessly with clicks and typing.

use std::path::{Path, PathBuf};

use eframe::egui;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{DocumentView, MarkdownPreviewer, Section, group_thousands, list_sections};
use crate::backend::markdown::document::parse_document;
use crate::panels::tool::Tool;
use crate::style::install_style;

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

fn open_preview_of(markdown: &str) -> Harness<'static, MarkdownPreviewer> {
    let mut harness = open_previewer();
    harness.state_mut().replace_input(markdown.to_owned(), None);
    harness.state_mut().view = DocumentView::Preview;
    harness.run();
    harness
}

/// The top of text the preview draws, not its outline entry.
fn preview_text_top(harness: &Harness<'_, MarkdownPreviewer>, text: &str) -> f32 {
    harness
        .get_all_by_role_and_label(Role::Label, text)
        .last()
        .unwrap()
        .rect()
        .top()
}

fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oxbench-md-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn starts_in_the_editor_with_a_hint() {
    let mut harness = open_previewer();
    assert_eq!(harness.state().view, DocumentView::Editor);
    harness.get_by_role(Role::MultilineTextInput);
    harness.get_by_label("LINKS TO OTHER .MD FILES OPEN IN THE PREVIEWER · ANCHORS SCROLL");
    harness.get_by_role_and_label(Role::Tab, "Preview").click();
    harness.run();
    harness.get_by_label_contains("Nothing to preview yet.");
    harness.get_by_label("Headings appear here.");
}

#[test]
fn typing_updates_the_stats_and_the_split_preview() {
    let mut harness = open_previewer();
    harness.get_by_role_and_label(Role::Tab, "Split").click();
    harness.run();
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
    harness.get_by_label("3 LINES · 5 WORDS");
    harness.get_by_role_and_label(Role::Label, "Hello");
    harness.get_by_role_and_label(Role::Label, "Some bold words here.");
}

#[test]
fn the_sample_opens_in_the_preview_with_its_sections() {
    let mut harness = open_previewer();
    harness.get_by_label("Load sample").click();
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Preview);
    for title in ["Before you tag", "Commands", "Platforms", "Data model"] {
        assert!(
            harness.query_all_by_label(title).count() >= 2,
            "{title} should be in the outline and the page"
        );
    }
    harness.get_by_label_contains("1 TABLE · 1 DIAGRAM");
    harness.get_by_label("MERMAID · ERDIAGRAM");
    harness.get_by_label_contains("SECTION 1 OF");
}

#[test]
fn clicking_a_section_scrolls_to_it_and_marks_it() {
    let filler = "A line of text that pads the page.\n\n".repeat(60);
    let mut harness = open_preview_of(&format!(
        "# Title\n\n## First\n\n{filler}## Far below\n\n{filler}"
    ));
    assert!(preview_text_top(&harness, "Far below") > 720.0);
    harness.get_by_label_contains("SECTION 1 OF");
    harness
        .get_all_by_label("Far below")
        .next()
        .unwrap()
        .click();
    harness.run();
    let top = preview_text_top(&harness, "Far below");
    assert!((0.0..400.0).contains(&top), "the heading is at {top}");
    harness.get_by_label_contains("SECTION 2 OF");
}

#[test]
fn anchor_links_scroll_within_the_page() {
    let filler = "Padding paragraph.\n\n".repeat(80);
    let mut harness = open_preview_of(&format!(
        "# Doc\n\n[Jump to the end](#the-end)\n\n{filler}## The end\n\n{filler}"
    ));
    harness.get_by_label("Jump to the end").click();
    harness.run();
    let top = preview_text_top(&harness, "The end");
    assert!((0.0..400.0).contains(&top), "the heading is at {top}");
}

#[test]
fn links_to_other_markdown_files_open_them() {
    let folder = temp_folder("links");
    std::fs::write(
        folder.join("index.md"),
        "# Index\n\n[See the other page](other.md)",
    )
    .unwrap();
    std::fs::write(folder.join("other.md"), "# Other page\n\nArrived.").unwrap();
    let mut harness = open_previewer();
    harness.state_mut().open_file(&folder.join("index.md"));
    harness.run();
    harness.get_by_label("index.md");
    harness.get_by_label("See the other page").click();
    harness.run();
    harness.get_by_label("other.md");
    harness.get_by_role_and_label(Role::Label, "Arrived.");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_missing_file_or_heading_is_reported() {
    let folder = temp_folder("missing");
    let mut harness = open_previewer();
    harness.state_mut().open_file(&folder.join("missing.md"));
    harness.run();
    harness.get_by_label_contains("Couldn't open missing.md");

    let mut harness = open_preview_of("# Doc\n\n[Nowhere](#nowhere)");
    harness.get_by_label("Nowhere").click();
    harness.run();
    harness.get_by_label("There is no heading \"#nowhere\" in this document.");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn opening_a_file_shows_its_name_and_preview() {
    let folder = temp_folder("open");
    let path = folder.join("notes.md");
    std::fs::write(&path, "# Notes\n\nFrom disk.").unwrap();
    let mut harness = open_previewer();
    harness.state_mut().open_file(&path);
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Preview);
    harness.get_by_label("notes.md");
    assert_eq!(harness.state().file_stem(), "notes");
    harness.get_by_role_and_label(Role::Label, "From disk.");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn clear_empties_the_editor_and_forgets_the_file() {
    let mut harness = open_previewer();
    harness.state_mut().replace_input(
        "# Something".to_owned(),
        Some(Path::new("/tmp/a.md").to_path_buf()),
    );
    harness.run();
    harness.get_by_label("Clear").click();
    harness.run();
    assert_eq!(harness.state().input, "");
    assert_eq!(harness.state().file_stem(), "document");
}

#[test]
fn the_shortcut_switches_between_editor_and_preview() {
    let mut harness = open_previewer();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::E);
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Preview);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::E);
    harness.run();
    assert_eq!(harness.state().view, DocumentView::Editor);
}

#[test]
fn tables_lists_and_images_draw_without_loading_anything() {
    let harness = open_preview_of(
        "# Doc\n\n| A | B |\n|---|---|\n| one | two |\n\n- [x] done\n- item\n\n![The logo](https://example.com/logo.png)",
    );
    harness.get_by_role_and_label(Role::Label, "two");
    harness.get_by_role_and_label(Role::Label, "done");
    harness.get_by_role_and_label(Role::Label, "The logo");
}

#[test]
fn the_outline_lists_sections_below_a_single_title() {
    let titles = |markdown: &str| -> Vec<String> {
        list_sections(&parse_document(markdown))
            .into_iter()
            .map(|Section { title, .. }| title)
            .collect()
    };
    assert_eq!(
        titles("# Title\n## One\n### Detail\n## Two"),
        ["One", "Two"]
    );
    assert_eq!(titles("# One\n## Detail\n# Two"), ["One", "Two"]);
    assert_eq!(titles("## Only\n## Level twos"), ["Only", "Level twos"]);
}

#[test]
fn large_counts_are_grouped() {
    assert_eq!(group_thousands(4220), "4,220");
    assert_eq!(group_thousands(999), "999");
    assert_eq!(group_thousands(1_234_567), "1,234,567");
}
