//! Where a link in a Markdown document leads.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    /// A heading in the same document, by its anchor.
    Heading(String),
    /// Another Markdown file, and a heading in it when the link names one.
    MarkdownFile {
        path: PathBuf,
        anchor: Option<String>,
    },
    /// Anything a browser or the system opens: a web page, an email address, another file.
    External(String),
}

const MARKDOWN_EXTENSIONS: [&str; 3] = ["md", "markdown", "mdown"];

/// Resolves `link` as written in a document that lives in `base_dir`, when it came from a file.
/// A relative file link needs `base_dir`; without one it is returned as `External`.
pub fn resolve_link(link: &str, base_dir: Option<&Path>) -> LinkTarget {
    if let Some(anchor) = link.strip_prefix('#') {
        return LinkTarget::Heading(decode_percent(anchor));
    }
    if has_scheme(link) {
        return LinkTarget::External(link.to_owned());
    }
    let (file, anchor) = match link.split_once('#') {
        Some((file, anchor)) => (file, Some(decode_percent(anchor))),
        None => (link, None),
    };
    let file = decode_percent(file);
    let is_markdown = Path::new(&file)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            MARKDOWN_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        });
    match base_dir {
        Some(base_dir) if is_markdown => LinkTarget::MarkdownFile {
            path: base_dir.join(file),
            anchor: anchor.filter(|anchor| !anchor.is_empty()),
        },
        Some(base_dir) => LinkTarget::External(base_dir.join(file).display().to_string()),
        None => LinkTarget::External(link.to_owned()),
    }
}

/// `https:`, `mailto:` and the like, but not a Windows drive such as `C:`.
fn has_scheme(link: &str) -> bool {
    link.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Turns `%20` back into a space, so `My%20Notes.md` finds `My Notes.md`.
fn decode_percent(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_and_urls() {
        assert_eq!(
            resolve_link("#1-principles", None),
            LinkTarget::Heading("1-principles".to_owned())
        );
        for url in ["https://example.com/a#b", "mailto:hr@example.com"] {
            assert_eq!(
                resolve_link(url, None),
                LinkTarget::External(url.to_owned())
            );
        }
    }

    #[test]
    fn markdown_files_open_beside_the_current_one() {
        let base = Path::new("/docs/design");
        assert_eq!(
            resolve_link("hr.md", Some(base)),
            LinkTarget::MarkdownFile {
                path: base.join("hr.md"),
                anchor: None
            }
        );
        assert_eq!(
            resolve_link("../My%20Notes.MD#5-holidays", Some(base)),
            LinkTarget::MarkdownFile {
                path: base.join("../My Notes.MD"),
                anchor: Some("5-holidays".to_owned())
            }
        );
    }

    #[test]
    fn other_files_and_pasted_text_open_elsewhere() {
        assert_eq!(
            resolve_link("diagram.png", Some(Path::new("/docs"))),
            LinkTarget::External(Path::new("/docs").join("diagram.png").display().to_string())
        );
        assert_eq!(
            resolve_link("hr.md", None),
            LinkTarget::External("hr.md".to_owned())
        );
        assert_eq!(
            resolve_link("C:notes.md", Some(Path::new("/docs"))),
            LinkTarget::MarkdownFile {
                path: Path::new("/docs").join("C:notes.md"),
                anchor: None
            }
        );
    }
}
