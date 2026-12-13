//! Reads saved clipboard text: what kind of thing it is, whether it looks secret, and a
//! short label to file it under.

/// Labels longer than this are cut with an ellipsis.
const MAX_LABEL_CHARS: usize = 40;
/// A single word this long, mixing letters and digits, is most likely a key or token.
const MIN_TOKEN_CHARS: usize = 20;
/// Words that mark a line as holding a credential, such as `DB_PASSWORD=…`.
const SECRET_WORDS: [&str; 9] = [
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "api-key",
    "private key",
    "bearer ",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Url,
    Secret,
    Text,
}

impl ClipKind {
    pub const fn label(self) -> &'static str {
        match self {
            ClipKind::Url => "URL",
            ClipKind::Secret => "Secret",
            ClipKind::Text => "Text",
        }
    }
}

/// A secret wins over a URL, so a link with a password in it is treated as one.
pub fn classify_clip(text: &str) -> ClipKind {
    if looks_secret(text) {
        return ClipKind::Secret;
    }
    if url_host(text.trim()).is_some() {
        return ClipKind::Url;
    }
    ClipKind::Text
}

/// Passwords, keys and tokens: worth hiding until asked for.
pub fn looks_secret(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lowercase = trimmed.to_lowercase();
    if trimmed.contains("-----BEGIN") || SECRET_WORDS.iter().any(|word| lowercase.contains(word)) {
        return true;
    }
    if has_url_credentials(trimmed) || is_jwt(trimmed) {
        return true;
    }
    is_token_like(trimmed)
}

/// A name for the clip: the host of a link, the kind of secret, or the first line.
pub fn suggest_label(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.contains("-----BEGIN") && trimmed.contains("PRIVATE KEY") {
        return "Private key".to_owned();
    }
    if is_jwt(trimmed) {
        return "JWT".to_owned();
    }
    if let Some(host) = url_host(trimmed) {
        return host.to_owned();
    }
    if is_token_like(trimmed) {
        return format!("Token · {} chars", trimmed.chars().count());
    }
    let first_line = trimmed.lines().next().unwrap_or_default();
    shorten(first_line, MAX_LABEL_CHARS)
}

/// Every query word must appear in the label, or in the text of a clip that isn't secret.
/// A secret's text is never searched, so a match can't hint at what it holds.
pub fn matches_query(label: &str, text: &str, is_secret: bool, query: &str) -> bool {
    let label = label.to_lowercase();
    let text = if is_secret {
        String::new()
    } else {
        text.to_lowercase()
    };
    query
        .split_whitespace()
        .map(str::to_lowercase)
        .all(|term| label.contains(&term) || text.contains(&term))
}

/// The host of an `http`, `https` or other `scheme://` link on one line, without any login.
fn url_host(text: &str) -> Option<&str> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let (scheme, rest) = text.split_once("://")?;
    let is_scheme = !scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    if !is_scheme {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_and_port = authority.rsplit('@').next().unwrap_or_default();
    let host = host_and_port.split(':').next().unwrap_or_default();
    (!host.is_empty()).then_some(host)
}

/// `scheme://user:password@host`, as in database connection strings.
fn has_url_credentials(text: &str) -> bool {
    let Some((_, rest)) = text.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority
        .split_once('@')
        .is_some_and(|(login, _)| login.contains(':'))
}

/// Three dot-separated `Base64URL` parts, the first starting with `eyJ` (`{"`).
fn is_jwt(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts.iter().all(|part| {
            part.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// One long word of letters and digits (with the usual token punctuation), mixing both.
fn is_token_like(text: &str) -> bool {
    let is_one_word = !text.contains(char::is_whitespace);
    let has_letter = text.chars().any(|c| c.is_ascii_alphabetic());
    let has_digit = text.chars().any(|c| c.is_ascii_digit());
    let is_token_alphabet = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_+/=.".contains(c));
    is_one_word
        && has_letter
        && has_digit
        && is_token_alphabet
        && text.chars().count() >= MIN_TOKEN_CHARS
        && url_host(text).is_none()
}

fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max_chars - 1).collect();
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_secrets() {
        let password = crate::test_support::plain_password();
        assert!(looks_secret(&format!("DB_PASSWORD={password}")));
        assert!(looks_secret("Authorization: Bearer abc"));
        assert!(looks_secret("-----BEGIN OPENSSH PRIVATE KEY-----\nabc"));
        assert!(looks_secret(&format!(
            "postgres://app:{password}@db.internal:5432/app"
        )));
        assert!(looks_secret("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln"));
        assert!(looks_secret("acct_51HxQ2k3J9aBcDeFgHiJkLmNo"));
        assert!(looks_secret("tok_1234567890abcdefghijklmnopqrstuv"));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        assert!(!looks_secret(""));
        assert!(!looks_secret(
            "https://github.com/rust-lang/rust/pull/12345"
        ));
        assert!(!looks_secret("Meeting moved to 3pm on Thursday"));
        assert!(!looks_secret("0190a5d2-ac96 774b"));
        assert!(!looks_secret("supercalifragilisticexpialidocious"));
    }

    #[test]
    fn classifies_links_and_secrets() {
        assert_eq!(classify_clip("https://example.com/a?b=c"), ClipKind::Url);
        assert_eq!(
            classify_clip("https://admin:pw@example.com"),
            ClipKind::Secret
        );
        assert_eq!(classify_clip("hello there"), ClipKind::Text);
    }

    #[test]
    fn suggests_labels() {
        assert_eq!(
            suggest_label("  https://staging.example.com:8443/login  "),
            "staging.example.com"
        );
        assert_eq!(
            suggest_label("postgres://app:pw@db.internal/app"),
            "db.internal"
        );
        assert_eq!(
            suggest_label("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln"),
            "JWT"
        );
        assert_eq!(
            suggest_label("-----BEGIN PRIVATE KEY-----\nMC4C\n-----END PRIVATE KEY-----"),
            "Private key"
        );
        assert_eq!(
            suggest_label("tok_1234567890abcdefghijklmnopqrstuv"),
            "Token · 36 chars"
        );
        assert_eq!(suggest_label("first line\nsecond"), "first line");
        let long = "word ".repeat(20);
        let label = suggest_label(&long);
        assert_eq!(label.chars().count(), MAX_LABEL_CHARS);
        assert!(label.ends_with('…'));
    }

    #[test]
    fn searches_labels_and_open_text_only() {
        assert!(matches_query(
            "Staging DB",
            "postgres://x",
            false,
            "stag db"
        ));
        assert!(matches_query("Note", "call Alice", false, "alice"));
        assert!(!matches_query("Note", "hunter2", true, "hunter"));
        assert!(matches_query("Anything", "", false, "   "));
    }
}
