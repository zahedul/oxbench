//! Markdown: GitHub-style rendering to HTML, a document tree for drawing it, an outline of
//! headings, links, Mermaid ER diagrams and simple statistics.

pub mod document;
pub mod er_diagram;
pub mod links;

use std::collections::HashSet;
use std::fmt::Write as _;
use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// The fence language of a Mermaid diagram, as in ```` ```mermaid ````.
pub const MERMAID_LANGUAGE: &str = "mermaid";

/// Average silent reading speed, used for the "min read" estimate.
const WORDS_PER_MINUTE: usize = 200;

/// The page style of an exported HTML file: readable widths, GitHub-like tables and code,
/// and a dark variant that follows the reader's system setting.
const PAGE_STYLE: &str = "\
:root { color-scheme: light dark; --text: #1f2328; --muted: #59636e; --border: #d1d9e0; \
--code: #f6f8fa; --link: #0969da; }
@media (prefers-color-scheme: dark) { :root { --text: #e6edf3; --muted: #9198a1; \
--border: #3d444d; --code: #151b23; --link: #4493f8; } }
body { max-width: 860px; margin: 0 auto; padding: 32px 24px 64px; color: var(--text); \
font: 16px/1.6 -apple-system, BlinkMacSystemFont, \"Segoe UI\", Helvetica, Arial, sans-serif; }
h1, h2 { padding-bottom: 0.3em; border-bottom: 1px solid var(--border); }
h1, h2, h3, h4, h5, h6 { margin: 1.5em 0 0.6em; line-height: 1.25; }
a { color: var(--link); }
code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; \
font-size: 85%; background: var(--code); border-radius: 6px; }
code { padding: 0.2em 0.4em; }
pre { padding: 16px; overflow: auto; line-height: 1.45; }
pre code { padding: 0; background: none; font-size: 100%; }
blockquote { margin: 0; padding: 0 1em; color: var(--muted); border-left: 4px solid var(--border); }
table { border-collapse: collapse; }
th, td { padding: 6px 13px; border: 1px solid var(--border); }
img { max-width: 100%; }
hr { border: 0; border-top: 1px solid var(--border); }
li.task { list-style: none; }
";

/// One heading of a document, as the outline lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// 1 for `#`, up to 6 for `######`.
    pub level: u8,
    pub title: String,
    /// The heading's `id`: a GitHub-style slug such as `getting-started`, or the
    /// `{#custom-id}` the author wrote.
    pub anchor: String,
}

/// A document whose every heading carries an `{#anchor}`, so a viewer can jump to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnchoredMarkdown {
    pub text: String,
    pub headings: Vec<Heading>,
}

/// Counts shown under the editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkdownStats {
    pub lines: usize,
    pub words: usize,
    pub reading_minutes: usize,
    pub tables: usize,
    /// Fenced `mermaid` blocks.
    pub diagrams: usize,
}

/// The `CommonMark` extensions GitHub supports: tables, task lists, strikethrough and
/// footnotes, plus `{#id}` heading attributes for links within the page.
pub fn markdown_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_HEADING_ATTRIBUTES
}

/// Gives each heading without an `{#id}` a GitHub-style one, so links such as
/// `[Install](#install)` and the outline can both reach it.
pub fn anchor_headings(markdown: &str) -> AnchoredMarkdown {
    let found = find_headings(markdown);
    let mut used: HashSet<String> = found
        .iter()
        .filter_map(|heading| heading.custom_anchor.clone())
        .collect();
    let mut text = String::with_capacity(markdown.len() + found.len() * 16);
    let mut copied_up_to = 0;
    let mut headings = Vec::with_capacity(found.len());
    for heading in found {
        let anchor = heading.custom_anchor.unwrap_or_else(|| {
            let anchor = claim_unique_slug(&heading.title, &mut used);
            let insert_at = find_anchor_position(markdown, &heading.range);
            text.push_str(&markdown[copied_up_to..insert_at]);
            let _ = write!(text, " {{#{anchor}}}");
            copied_up_to = insert_at;
            anchor
        });
        headings.push(Heading {
            level: heading.level,
            title: heading.title,
            anchor,
        });
    }
    text.push_str(&markdown[copied_up_to..]);
    AnchoredMarkdown { text, headings }
}

/// The HTML for `markdown` alone, with an `id` on every heading.
pub fn render_html(markdown: &str) -> String {
    let anchored = anchor_headings(markdown);
    let mut html = String::with_capacity(anchored.text.len() * 3 / 2);
    pulldown_cmark::html::push_html(
        &mut html,
        Parser::new_ext(&anchored.text, markdown_options()),
    );
    html
}

/// A complete HTML file that looks right when opened on its own in a browser.
pub fn render_html_page(title: &str, markdown: &str) -> String {
    let body = render_html(markdown);
    let title = escape_html(title);
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n<style>\n{PAGE_STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n"
    )
}

/// The first top-level heading, which makes a good page or file title.
pub fn find_document_title(markdown: &str) -> Option<String> {
    find_headings(markdown)
        .into_iter()
        .find(|heading| heading.level == 1)
        .map(|heading| heading.title)
        .filter(|title| !title.is_empty())
}

pub fn measure_markdown(markdown: &str) -> MarkdownStats {
    let mut words = 0;
    let mut tables = 0;
    let mut diagrams = 0;
    let mut is_in_code_block = false;
    for event in Parser::new_ext(markdown, markdown_options()) {
        match event {
            Event::Start(Tag::Table(_)) => tables += 1,
            Event::Start(Tag::CodeBlock(kind)) => {
                is_in_code_block = true;
                if document::code_language(&kind) == MERMAID_LANGUAGE {
                    diagrams += 1;
                }
            }
            Event::End(TagEnd::CodeBlock) => is_in_code_block = false,
            // Words a reader sees: text and inline code, not markup, link targets or code blocks.
            Event::Text(text) | Event::Code(text) if !is_in_code_block => {
                words += text
                    .split_whitespace()
                    .filter(|word| word.chars().any(char::is_alphanumeric))
                    .count();
            }
            _ => {}
        }
    }
    MarkdownStats {
        lines: markdown.lines().count(),
        words,
        reading_minutes: words.div_ceil(WORDS_PER_MINUTE),
        tables,
        diagrams,
    }
}

struct FoundHeading {
    level: u8,
    title: String,
    custom_anchor: Option<String>,
    range: Range<usize>,
}

fn find_headings(markdown: &str) -> Vec<FoundHeading> {
    let mut headings = Vec::new();
    let mut current: Option<FoundHeading> = None;
    for (event, range) in Parser::new_ext(markdown, markdown_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, id, .. }) => {
                current = Some(FoundHeading {
                    level: heading_number(level),
                    title: String::new(),
                    custom_anchor: id.map(|id| id.to_string()),
                    range,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(heading) = current.take() {
                    headings.push(FoundHeading {
                        title: heading.title.trim().to_owned(),
                        ..heading
                    });
                }
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some(heading) = current.as_mut() {
                    heading.title.push_str(&text);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(heading) = current.as_mut() {
                    heading.title.push(' ');
                }
            }
            _ => {}
        }
    }
    headings
}

const fn heading_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Where ` {#anchor}` goes: the end of the heading's text line. A setext heading's text sits
/// on the line above its `===` or `---` underline.
fn find_anchor_position(markdown: &str, range: &Range<usize>) -> usize {
    let source = &markdown[range.clone()];
    let line_ends: Vec<usize> = source
        .split_inclusive('\n')
        .scan(0, |end, line| {
            *end += line.len();
            Some(*end - line.len() + line.trim_end().len())
        })
        .collect();
    let lines: Vec<&str> = source.lines().collect();
    let is_setext = lines.len() > 1
        && lines.last().is_some_and(|line| {
            let underline = line.trim();
            !underline.is_empty() && underline.chars().all(|c| c == '=' || c == '-')
        });
    let text_line = if is_setext { lines.len() - 2 } else { 0 };
    range.start + line_ends[text_line]
}

/// GitHub's rule: lowercase, drop punctuation, spaces to hyphens, then `-1`, `-2` for repeats.
fn claim_unique_slug(title: &str, used: &mut HashSet<String>) -> String {
    let mut base: String = title
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect();
    if base.is_empty() {
        "section".clone_into(&mut base);
    }
    let mut slug = base.clone();
    let mut repeat = 1;
    while used.contains(&slug) {
        slug = format!("{base}-{repeat}");
        repeat += 1;
    }
    used.insert(slug.clone());
    slug
}

fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    pulldown_cmark_escape::escape_html(&mut escaped, text).ok();
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchors(markdown: &str) -> Vec<String> {
        anchor_headings(markdown)
            .headings
            .into_iter()
            .map(|heading| heading.anchor)
            .collect()
    }

    #[test]
    fn slugs_follow_github() {
        assert_eq!(
            anchors("# Getting Started!\n## API: `parse()` & more\n## Café 2.0"),
            ["getting-started", "api-parse--more", "café-20"]
        );
    }

    #[test]
    fn repeated_titles_get_numbered_slugs() {
        assert_eq!(
            anchors("## Usage\n## Usage\n## Usage-1\n## Usage"),
            ["usage", "usage-1", "usage-1-1", "usage-2"]
        );
    }

    #[test]
    fn custom_ids_are_kept_and_not_reused() {
        let anchored = anchor_headings("## Install {#setup}\n## Setup\n## Use");
        let found: Vec<_> = anchored
            .headings
            .iter()
            .map(|heading| (heading.title.as_str(), heading.anchor.as_str()))
            .collect();
        assert_eq!(
            found,
            [("Install", "setup"), ("Setup", "setup-1"), ("Use", "use")]
        );
    }

    #[test]
    fn every_heading_style_renders_with_its_anchor() {
        let markdown =
            "# Closed ##\n\nSetext title\nover two lines\n---\n\n> ## Quoted\n\n- ### In a list\n";
        let html = render_html(markdown);
        assert!(html.contains("<h1 id=\"closed\">Closed</h1>"), "{html}");
        assert!(
            html.contains(
                "<h2 id=\"setext-title-over-two-lines\">Setext title\nover two lines</h2>"
            ),
            "{html}"
        );
        assert!(html.contains("<h2 id=\"quoted\">Quoted</h2>"), "{html}");
        assert!(
            html.contains("<h3 id=\"in-a-list\">In a list</h3>"),
            "{html}"
        );
    }

    #[test]
    fn a_hash_inside_a_code_block_is_not_a_heading() {
        let markdown = "```sh\n# install\n```\n# Real";
        assert_eq!(anchors(markdown), ["real"]);
        assert!(
            anchor_headings(markdown)
                .text
                .starts_with("```sh\n# install\n```")
        );
    }

    #[test]
    fn text_without_headings_is_unchanged() {
        let markdown = "Just *text*\n\n- a\n- b\n";
        assert_eq!(anchor_headings(markdown).text, markdown);
    }

    #[test]
    fn renders_github_extensions() {
        let html = render_html(
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n\n~~old~~ new[^1]\n\n[^1]: A note.",
        );
        assert!(html.contains("<table>"), "{html}");
        assert!(
            html.contains("<input disabled=\"\" type=\"checkbox\" checked=\"\"/>"),
            "{html}"
        );
        assert!(html.contains("<del>old</del>"), "{html}");
        assert!(html.contains("class=\"footnote-definition\""), "{html}");
    }

    #[test]
    fn the_page_escapes_its_title_and_contains_the_body() {
        let page = render_html_page("<Notes> & more", "# Hi");
        assert!(page.starts_with("<!DOCTYPE html>"));
        assert!(page.contains("<title>&lt;Notes&gt; &amp; more</title>"));
        assert!(page.contains("<h1 id=\"hi\">Hi</h1>"));
    }

    #[test]
    fn the_title_is_the_first_top_level_heading() {
        assert_eq!(
            find_document_title("## Intro\n# Oxbench `0.1`\n# Later").as_deref(),
            Some("Oxbench 0.1")
        );
        assert_eq!(find_document_title("## Only a subheading"), None);
    }

    #[test]
    fn counts_the_words_a_reader_sees() {
        let stats = measure_markdown(
            "# Title here\n\nSee [the docs](https://example.com/a/b) and `run()`.\n\n```sh\nnot counted\n```\n\n| a |\n|---|\n| b |\n\n```mermaid\nerDiagram\n```\n",
        );
        assert_eq!(
            stats,
            MarkdownStats {
                lines: 15,
                words: 9,
                reading_minutes: 1,
                tables: 1,
                diagrams: 1,
            }
        );
        assert_eq!(measure_markdown("").reading_minutes, 0);
    }
}
