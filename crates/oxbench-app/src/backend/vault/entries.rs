//! What the vault holds: entries of seven types, each a list of labelled fields, any of which
//! can be secret. Stored as JSON inside the encrypted file.

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntryKind {
    Login,
    ApiKey,
    SshKey,
    Database,
    Cloud,
    EnvFile,
    SecureNote,
}

impl EntryKind {
    /// In the order the Types column lists them.
    pub const ALL: [EntryKind; 7] = [
        EntryKind::Login,
        EntryKind::ApiKey,
        EntryKind::SshKey,
        EntryKind::Database,
        EntryKind::Cloud,
        EntryKind::EnvFile,
        EntryKind::SecureNote,
    ];

    /// The Types column's name for all entries of this kind.
    pub const fn plural(self) -> &'static str {
        match self {
            EntryKind::Login => "Logins",
            EntryKind::ApiKey => "API keys",
            EntryKind::SshKey => "SSH keys",
            EntryKind::Database => "Databases",
            EntryKind::Cloud => "Cloud",
            EntryKind::EnvFile => "Env files",
            EntryKind::SecureNote => "Secure notes",
        }
    }

    pub const fn singular(self) -> &'static str {
        match self {
            EntryKind::Login => "Login",
            EntryKind::ApiKey => "API key",
            EntryKind::SshKey => "SSH key",
            EntryKind::Database => "Database",
            EntryKind::Cloud => "Cloud account",
            EntryKind::EnvFile => "Env file",
            EntryKind::SecureNote => "Secure note",
        }
    }

    /// The fields a new entry of this kind starts with: label and whether it is secret.
    pub const fn template(self) -> &'static [(&'static str, bool)] {
        match self {
            EntryKind::Login => &[("Website", false), ("Username", false), ("Password", true)],
            EntryKind::ApiKey => &[("Service", false), ("Key", true), ("Expires", false)],
            EntryKind::SshKey => &[
                ("Host", false),
                ("Port", false),
                ("User", false),
                ("Private key", true),
                ("Passphrase", true),
                ("Public key", false),
            ],
            EntryKind::Database => &[
                ("Engine", false),
                ("Host", false),
                ("Port", false),
                ("Database", false),
                ("Username", false),
                ("Password", true),
            ],
            EntryKind::Cloud => &[
                ("Provider", false),
                ("Account", false),
                ("Access key ID", false),
                ("Secret access key", true),
                ("Region", false),
                ("Console URL", false),
            ],
            EntryKind::EnvFile => &[("Variables", true)],
            EntryKind::SecureNote => &[("Note", true)],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub is_secret: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub kind: EntryKind,
    pub name: String,
    pub fields: Vec<Field>,
    pub tags: Vec<String>,
    pub notes: String,
    /// Unix seconds.
    pub created_at: i64,
    pub updated_at: i64,
    pub last_used_at: i64,
}

impl Entry {
    pub fn new(id: String, kind: EntryKind, name: String, now: i64) -> Self {
        Self {
            id,
            kind,
            name,
            fields: kind
                .template()
                .iter()
                .map(|(label, is_secret)| Field {
                    label: (*label).to_owned(),
                    value: String::new(),
                    is_secret: *is_secret,
                })
                .collect(),
            tags: Vec::new(),
            notes: String::new(),
            created_at: now,
            updated_at: now,
            last_used_at: now,
        }
    }

    pub fn field(&self, label: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|field| field.label.eq_ignore_ascii_case(label) && !field.value.is_empty())
            .map(|field| field.value.as_str())
    }

    /// A line under the name with no secret in it, such as `app_rw @ db-prod.internal`.
    pub fn summary(&self) -> String {
        let user_at_host = |user: Option<&str>, host: Option<&str>| match (user, host) {
            (Some(user), Some(host)) => Some(format!("{user} @ {host}")),
            (None, Some(only)) | (Some(only), None) => Some(only.to_owned()),
            (None, None) => None,
        };
        let summary = match self.kind {
            EntryKind::Login => user_at_host(self.field("Username"), self.field("Website")),
            EntryKind::Database => user_at_host(self.field("Username"), self.field("Host")),
            EntryKind::SshKey => user_at_host(self.field("User"), self.field("Host")),
            EntryKind::ApiKey => self.field("Key").map(mask_secret),
            EntryKind::Cloud => user_at_host(self.field("Account"), self.field("Provider")),
            EntryKind::EnvFile => self
                .field("Variables")
                .map(|text| count_variables(text).to_string() + " variables"),
            EntryKind::SecureNote => None,
        };
        summary.unwrap_or_else(|| self.kind.singular().to_owned())
    }

    /// Whether `query` matches the name, tags or a field that isn't secret. Secret values are
    /// never searched, so typing part of a password reveals nothing.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let contains = |text: &str| text.to_lowercase().contains(&query);
        contains(&self.name)
            || contains(self.kind.singular())
            || self.tags.iter().any(|tag| contains(tag))
            || self
                .fields
                .iter()
                .any(|field| !field.is_secret && contains(&field.value))
    }
}

/// `sk_live_abcdef1234567890` as `sk_live_••••7890`: the start that says what it is, the end
/// that tells keys apart.
pub fn mask_secret(secret: &str) -> String {
    let characters: Vec<char> = secret.chars().collect();
    if characters.len() <= 8 {
        return "••••••••".to_owned();
    }
    let prefix_length = secret
        .rfind('_')
        .map_or(0, |at| secret[..=at].chars().count())
        .min(characters.len() / 2);
    let start: String = characters[..prefix_length].iter().collect();
    let end: String = characters[characters.len() - 4..].iter().collect();
    format!("{start}••••{end}")
}

fn count_variables(text: &str) -> usize {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && line.contains('='))
        .count()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultContents {
    pub entries: Vec<Entry>,
    /// Kept inside the encrypted file, so nobody can switch auto-lock off without the password.
    #[serde(default)]
    pub settings: VaultSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultSettings {
    /// Lock after a few idle minutes, and as soon as the window loses focus.
    pub should_auto_lock: bool,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            should_auto_lock: true,
        }
    }
}

impl VaultContents {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes)
            .map_err(|error| format!("The vault's contents couldn't be read: {error}."))
    }

    pub fn to_json(&self) -> Result<zeroize::Zeroizing<Vec<u8>>, String> {
        serde_json::to_vec(self)
            .map(zeroize::Zeroizing::new)
            .map_err(|error| format!("The vault couldn't be prepared for saving: {error}."))
    }

    pub fn count_of(&self, kind: EntryKind) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.kind == kind)
            .count()
    }

    /// Every tag in use, alphabetically.
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self
            .entries
            .iter()
            .flat_map(|entry| entry.tags.iter().cloned())
            .collect();
        tags.sort();
        tags.dedup();
        tags
    }

    /// Entries of `kind` (or all) with `tag` (or any) matching `query`, most recently used first.
    pub fn list(&self, kind: Option<EntryKind>, tag: Option<&str>, query: &str) -> Vec<&Entry> {
        let mut listed: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| kind.is_none_or(|kind| entry.kind == kind))
            .filter(|entry| tag.is_none_or(|tag| entry.tags.iter().any(|own| own == tag)))
            .filter(|entry| entry.matches(query))
            .collect();
        listed.sort_by(|a, b| {
            b.last_used_at
                .cmp(&a.last_used_at)
                .then(a.name.cmp(&b.name))
        });
        listed
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    /// How many other entries use the same secret value as `field`, for the health card.
    pub fn reuse_count(&self, entry_id: &str, value: &str) -> usize {
        if value.is_empty() {
            return 0;
        }
        self.entries
            .iter()
            .filter(|entry| entry.id != entry_id)
            .filter(|entry| {
                entry
                    .fields
                    .iter()
                    .any(|field| field.is_secret && field.value == value)
            })
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> Entry {
        let mut entry = Entry::new(
            "1".to_owned(),
            EntryKind::Database,
            "Postgres, production".to_owned(),
            100,
        );
        for (label, value) in [
            ("Host", "db-prod.internal"),
            ("Username", "app_rw"),
            ("Password", "hunter2hunter2"),
        ] {
            entry
                .fields
                .iter_mut()
                .find(|field| field.label == label)
                .unwrap()
                .value = value.to_owned();
        }
        entry.tags.push("prod".to_owned());
        entry
    }

    #[test]
    fn summaries_never_show_a_secret() {
        assert_eq!(database().summary(), "app_rw @ db-prod.internal");
        let mut key = Entry::new("2".to_owned(), EntryKind::ApiKey, "Payments".to_owned(), 0);
        key.fields[1].value = "sk_live_abcdefgh12344f2a".to_owned();
        assert_eq!(key.summary(), "sk_live_••••4f2a");
        assert_eq!(mask_secret("short"), "••••••••");
    }

    #[test]
    fn search_skips_secret_values() {
        let entry = database();
        assert!(entry.matches("postgres"));
        assert!(entry.matches("PROD"));
        assert!(entry.matches("db-prod"));
        assert!(!entry.matches("hunter2"));
    }

    #[test]
    fn lists_filter_by_type_and_tag_and_put_recent_first() {
        let mut older = database();
        older.id = "old".to_owned();
        older.name = "Staging DB".to_owned();
        older.tags = vec!["staging".to_owned()];
        older.last_used_at = 10;
        let note = Entry::new(
            "n".to_owned(),
            EntryKind::SecureNote,
            "Codes".to_owned(),
            50,
        );
        let contents = VaultContents {
            entries: vec![older, database(), note],
            ..VaultContents::default()
        };
        let names = |list: Vec<&Entry>| {
            list.into_iter()
                .map(|entry| entry.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(contents.list(None, None, "")),
            ["Postgres, production", "Codes", "Staging DB"]
        );
        assert_eq!(
            names(contents.list(Some(EntryKind::Database), Some("staging"), "")),
            ["Staging DB"]
        );
        assert_eq!(contents.count_of(EntryKind::Database), 2);
        assert_eq!(contents.tags(), ["prod", "staging"]);
        assert_eq!(contents.reuse_count("1", "hunter2hunter2"), 1);
    }

    #[test]
    fn contents_round_trip_as_json() {
        let contents = VaultContents {
            entries: vec![database()],
            ..VaultContents::default()
        };
        let json = contents.to_json().unwrap();
        assert_eq!(VaultContents::from_json(&json).unwrap(), contents);
    }
}
