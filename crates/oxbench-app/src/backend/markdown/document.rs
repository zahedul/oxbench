//! A Markdown document as a tree of blocks and styled runs of text, ready to draw.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Parser, Tag, TagEnd};

use super::{anchor_headings, markdown_options};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        /// The heading's `id`, which `#anchor` links and the outline jump to.
        anchor: String,
        content: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    List {
        /// The first number of an ordered list; `None` for bullets.
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Quote(Vec<Block>),
    Code {
        /// The fence's language, such as `sql`, in lowercase; empty when none was given.
        language: String,
        text: String,
    },
    Table(Table),
    Rule,
    /// Raw HTML, shown as written.
    Html(String),
    Footnote {
        label: String,
        blocks: Vec<Block>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListItem {
    /// `Some` for a task list item: whether it is ticked.
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub alignments: Vec<ColumnAlignment>,
    pub header: Vec<Vec<Inline>>,
    pub rows: Vec<Vec<Vec<Inline>>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnAlignment {
    #[default]
    Left,
    Center,
    Right,
}

/// A run of text drawn in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inline {
    pub text: String,
    pub style: InlineStyle,
    /// Where the run leads when clicked: a URL, a file or a `#heading`.
    pub link: Option<String>,
}

/// Each flag is independent: a run can be bold, italic and struck through at once.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_strikethrough: bool,
    pub is_code: bool,
    /// Stands in for an image, which is never loaded.
    pub is_image: bool,
}

/// Parses `markdown` with GitHub's extensions. Every heading gets an anchor, as
/// [`anchor_headings`] gives them.
pub fn parse_document(markdown: &str) -> Vec<Block> {
    let anchored = anchor_headings(markdown);
    let mut builder = DocumentBuilder::default();
    for event in Parser::new_ext(&anchored.text, markdown_options()) {
        builder.handle(event);
    }
    builder.finish()
}

/// The language of a code block in lowercase, from the first word of its fence info.
pub fn code_language(kind: &CodeBlockKind<'_>) -> String {
    match kind {
        CodeBlockKind::Fenced(info) => info
            .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
            .next()
            .unwrap_or_default()
            .to_lowercase(),
        CodeBlockKind::Indented => String::new(),
    }
}

/// The text of `inlines` without styles, as a reader would copy it.
pub fn plain_text(inlines: &[Inline]) -> String {
    inlines.iter().map(|inline| inline.text.as_str()).collect()
}

enum Container {
    Root(Vec<Block>),
    Quote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Item(ListItem),
    Footnote {
        label: String,
        blocks: Vec<Block>,
    },
    Table {
        table: Table,
        row: Vec<Vec<Inline>>,
    },
}

struct CodeInProgress {
    language: String,
    text: String,
}

struct HeadingInProgress {
    level: u8,
    anchor: String,
}

struct DocumentBuilder {
    containers: Vec<Container>,
    inlines: Vec<Inline>,
    bold_depth: usize,
    italic_depth: usize,
    strikethrough_depth: usize,
    links: Vec<String>,
    image_depth: usize,
    code: Option<CodeInProgress>,
    heading: Option<HeadingInProgress>,
}

impl Default for DocumentBuilder {
    fn default() -> Self {
        Self {
            containers: vec![Container::Root(Vec::new())],
            inlines: Vec::new(),
            bold_depth: 0,
            italic_depth: 0,
            strikethrough_depth: 0,
            links: Vec::new(),
            image_depth: 0,
            code: None,
            heading: None,
        }
    }
}

impl DocumentBuilder {
    fn handle(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.add_text(&text),
            Event::Code(text) => self.push_run(&text, |style| style.is_code = true),
            Event::InlineMath(text) | Event::DisplayMath(text) => {
                self.push_run(&text, |style| style.is_code = true);
            }
            Event::Html(html) => self.add_html_block(&html),
            Event::InlineHtml(html) => self.push_run(&html, |_| {}),
            Event::FootnoteReference(label) => {
                self.push_run(&format!("[{label}]"), |_| {});
            }
            Event::SoftBreak => self.add_text(" "),
            Event::HardBreak => self.add_text("\n"),
            Event::Rule => self.push_block(Block::Rule),
            Event::TaskListMarker(is_checked) => {
                if let Some(Container::Item(item)) = self.containers.last_mut() {
                    item.checked = Some(is_checked);
                }
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        if is_block_tag(&tag) {
            // A tight list item holds its text without a paragraph around it.
            self.flush_loose_text();
        }
        match tag {
            Tag::Heading { level, id, .. } => {
                self.heading = Some(HeadingInProgress {
                    level: super::heading_number(level),
                    anchor: id.map_or_else(String::new, |id| id.to_string()),
                });
            }
            Tag::BlockQuote(_) => self.containers.push(Container::Quote(Vec::new())),
            Tag::CodeBlock(kind) => {
                self.code = Some(CodeInProgress {
                    language: code_language(&kind),
                    text: String::new(),
                });
            }
            Tag::List(start) => self.containers.push(Container::List {
                start,
                items: Vec::new(),
            }),
            Tag::Item => self.containers.push(Container::Item(ListItem::default())),
            Tag::FootnoteDefinition(label) => self.containers.push(Container::Footnote {
                label: label.to_string(),
                blocks: Vec::new(),
            }),
            Tag::Table(alignments) => self.containers.push(Container::Table {
                table: Table {
                    alignments: alignments.into_iter().map(convert_alignment).collect(),
                    ..Table::default()
                },
                row: Vec::new(),
            }),
            Tag::Emphasis => self.italic_depth += 1,
            Tag::Strong => self.bold_depth += 1,
            Tag::Strikethrough => self.strikethrough_depth += 1,
            Tag::Link { dest_url, .. } => self.links.push(dest_url.to_string()),
            Tag::Image { .. } => self.image_depth += 1,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                let content = self.take_inlines();
                if !content.is_empty() {
                    self.push_block(Block::Paragraph(content));
                }
            }
            TagEnd::Heading(_) => {
                let content = self.take_inlines();
                if let Some(heading) = self.heading.take() {
                    self.push_block(Block::Heading {
                        level: heading.level,
                        anchor: heading.anchor,
                        content,
                    });
                }
            }
            TagEnd::BlockQuote(_) => {
                self.flush_loose_text();
                if let Some(Container::Quote(blocks)) = self.containers.pop() {
                    self.push_block(Block::Quote(blocks));
                }
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    self.push_block(Block::Code {
                        language: code.language,
                        text: code.text,
                    });
                }
            }
            TagEnd::List(_) => {
                if let Some(Container::List { start, items }) = self.containers.pop() {
                    self.push_block(Block::List { start, items });
                }
            }
            TagEnd::Item => {
                self.flush_loose_text();
                if let Some(Container::Item(item)) = self.containers.pop()
                    && let Some(Container::List { items, .. }) = self.containers.last_mut()
                {
                    items.push(item);
                }
            }
            TagEnd::FootnoteDefinition => {
                self.flush_loose_text();
                if let Some(Container::Footnote { label, blocks }) = self.containers.pop() {
                    self.push_block(Block::Footnote { label, blocks });
                }
            }
            TagEnd::TableCell => {
                let cell = self.take_inlines();
                if let Some(Container::Table { row, .. }) = self.containers.last_mut() {
                    row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(Container::Table { table, row }) = self.containers.last_mut() {
                    table.header = std::mem::take(row);
                }
            }
            TagEnd::TableRow => {
                if let Some(Container::Table { table, row }) = self.containers.last_mut() {
                    table.rows.push(std::mem::take(row));
                }
            }
            TagEnd::Table => {
                if let Some(Container::Table { table, .. }) = self.containers.pop() {
                    self.push_block(Block::Table(table));
                }
            }
            TagEnd::Emphasis => self.italic_depth = self.italic_depth.saturating_sub(1),
            TagEnd::Strong => self.bold_depth = self.bold_depth.saturating_sub(1),
            TagEnd::Strikethrough => {
                self.strikethrough_depth = self.strikethrough_depth.saturating_sub(1);
            }
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => self.image_depth = self.image_depth.saturating_sub(1),
            _ => {}
        }
    }

    fn add_text(&mut self, text: &str) {
        if let Some(code) = self.code.as_mut() {
            code.text.push_str(text);
            return;
        }
        let is_image = self.image_depth > 0;
        self.push_run(text, |style| style.is_image = is_image);
    }

    fn add_html_block(&mut self, html: &str) {
        if let Some(Container::Root(blocks) | Container::Quote(blocks)) = self.containers.last_mut()
            && let Some(Block::Html(previous)) = blocks.last_mut()
        {
            previous.push_str(html);
            return;
        }
        self.push_block(Block::Html(html.to_owned()));
    }

    /// Adds `text` in the current style, after `adjust` changes that style, merging it into the
    /// previous run when they look the same.
    fn push_run(&mut self, text: &str, adjust: impl FnOnce(&mut InlineStyle)) {
        let mut style = InlineStyle {
            is_bold: self.bold_depth > 0,
            is_italic: self.italic_depth > 0,
            is_strikethrough: self.strikethrough_depth > 0,
            ..InlineStyle::default()
        };
        adjust(&mut style);
        let link = self.links.last().cloned();
        if let Some(previous) = self.inlines.last_mut()
            && previous.style == style
            && previous.link == link
        {
            previous.text.push_str(text);
            return;
        }
        self.inlines.push(Inline {
            text: text.to_owned(),
            style,
            link,
        });
    }

    fn take_inlines(&mut self) -> Vec<Inline> {
        let mut inlines = std::mem::take(&mut self.inlines);
        if let Some(last) = inlines.last_mut() {
            last.text.truncate(last.text.trim_end().len());
        }
        inlines.retain(|inline| !inline.text.is_empty());
        inlines
    }

    fn flush_loose_text(&mut self) {
        if self.inlines.is_empty() || self.heading.is_some() {
            return;
        }
        let content = self.take_inlines();
        if !content.is_empty() {
            self.push_block(Block::Paragraph(content));
        }
    }

    fn push_block(&mut self, block: Block) {
        match self.containers.last_mut() {
            Some(
                Container::Root(blocks)
                | Container::Quote(blocks)
                | Container::Item(ListItem { blocks, .. })
                | Container::Footnote { blocks, .. },
            ) => blocks.push(block),
            Some(Container::List { .. } | Container::Table { .. }) | None => {}
        }
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush_loose_text();
        match self.containers.into_iter().next() {
            Some(Container::Root(blocks)) => blocks,
            _ => Vec::new(),
        }
    }
}

fn is_block_tag(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Paragraph
            | Tag::Heading { .. }
            | Tag::BlockQuote(_)
            | Tag::CodeBlock(_)
            | Tag::List(_)
            | Tag::Item
            | Tag::FootnoteDefinition(_)
            | Tag::Table(_)
            | Tag::HtmlBlock
    )
}

const fn convert_alignment(alignment: Alignment) -> ColumnAlignment {
    match alignment {
        Alignment::None | Alignment::Left => ColumnAlignment::Left,
        Alignment::Center => ColumnAlignment::Center,
        Alignment::Right => ColumnAlignment::Right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Inline {
        Inline {
            text: text.to_owned(),
            ..Inline::default()
        }
    }

    #[test]
    fn headings_carry_their_anchor_and_styled_runs() {
        let blocks = parse_document("## 1. **Bold** start\n\nPlain *and italic* `code`.");
        assert_eq!(
            blocks[0],
            Block::Heading {
                level: 2,
                anchor: "1-bold-start".to_owned(),
                content: vec![
                    run("1. "),
                    Inline {
                        text: "Bold".to_owned(),
                        style: InlineStyle {
                            is_bold: true,
                            ..InlineStyle::default()
                        },
                        link: None
                    },
                    run(" start"),
                ],
            }
        );
        let Block::Paragraph(runs) = &blocks[1] else {
            panic!("expected a paragraph, got {:?}", blocks[1]);
        };
        let styles: Vec<_> = runs
            .iter()
            .map(|inline| {
                (
                    inline.text.as_str(),
                    inline.style.is_italic,
                    inline.style.is_code,
                )
            })
            .collect();
        assert_eq!(
            styles,
            [
                ("Plain ", false, false),
                ("and italic", true, false),
                (" ", false, false),
                ("code", false, true),
                (".", false, false),
            ]
        );
    }

    #[test]
    fn links_keep_their_target() {
        let blocks = parse_document("See [the **docs**](other.md#setup) now");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("expected a paragraph");
        };
        let linked: Vec<_> = runs
            .iter()
            .filter_map(|inline| {
                inline
                    .link
                    .as_deref()
                    .map(|link| (inline.text.as_str(), link))
            })
            .collect();
        assert_eq!(
            linked,
            [("the ", "other.md#setup"), ("docs", "other.md#setup")]
        );
        assert_eq!(plain_text(runs), "See the docs now");
    }

    #[test]
    fn tight_and_task_lists_hold_paragraphs() {
        let blocks = parse_document("3. three\n4. four\n\n- [x] done\n- [ ] todo\n  - nested");
        let Block::List { start, items } = &blocks[0] else {
            panic!("expected a list");
        };
        assert_eq!(*start, Some(3));
        assert_eq!(items[1].blocks, vec![Block::Paragraph(vec![run("four")])]);
        let Block::List { start, items } = &blocks[1] else {
            panic!("expected a second list");
        };
        assert_eq!(*start, None);
        assert_eq!(items[0].checked, Some(true));
        assert_eq!(items[1].checked, Some(false));
        assert!(
            matches!(items[1].blocks[1], Block::List { .. }),
            "{:?}",
            items[1]
        );
    }

    #[test]
    fn tables_keep_header_rows_and_alignment() {
        let blocks = parse_document("| a | b |\n|:--|:-:|\n| **1** | 2 |\n| 3 | 4 |");
        let Block::Table(table) = &blocks[0] else {
            panic!("expected a table");
        };
        assert_eq!(
            table.alignments,
            [ColumnAlignment::Left, ColumnAlignment::Center]
        );
        assert_eq!(table.header.len(), 2);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(plain_text(&table.rows[1][1]), "4");
        assert!(table.rows[0][0][0].style.is_bold);
    }

    #[test]
    fn code_blocks_keep_language_and_text() {
        let blocks = parse_document("```SQL title\nSELECT 1;\n```\n\n    indented\n");
        assert_eq!(
            blocks,
            [
                Block::Code {
                    language: "sql".to_owned(),
                    text: "SELECT 1;\n".to_owned()
                },
                Block::Code {
                    language: String::new(),
                    text: "indented\n".to_owned()
                },
            ]
        );
    }

    #[test]
    fn quotes_rules_images_and_footnotes() {
        let blocks =
            parse_document("> quoted\n\n---\n\n![A logo](logo.png)\n\nNote[^n]\n\n[^n]: Detail.");
        assert_eq!(
            blocks[0],
            Block::Quote(vec![Block::Paragraph(vec![run("quoted")])])
        );
        assert_eq!(blocks[1], Block::Rule);
        let Block::Paragraph(image) = &blocks[2] else {
            panic!("expected the image's paragraph");
        };
        assert!(image[0].style.is_image);
        assert_eq!(image[0].text, "A logo");
        assert!(matches!(&blocks[4], Block::Footnote { label, .. } if label == "n"));
    }
}
