//! What the vault holds: entries of nine types, each a list of labelled fields, any of which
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
    Certificate,
    Wifi,
    SecureNote,
}

impl EntryKind {
    /// In the order the Types column lists them.
    pub const ALL: [EntryKind; 9] = [
        EntryKind::Login,
        EntryKind::ApiKey,
        EntryKind::SshKey,
        EntryKind::Database,
        EntryKind::Cloud,
        EntryKind::EnvFile,
        EntryKind::Certificate,
        EntryKind::Wifi,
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
            EntryKind::Certificate => "Certificates",
            EntryKind::Wifi => "Wi-Fi",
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
            EntryKind::Certificate => "Certificate",
            EntryKind::Wifi => "Wi-Fi",
            EntryKind::SecureNote => "Secure note",
        }
    }

    /// Whether new entries of this kind get a rotation reminder: the ones holding a password or
    /// key that should be changed now and then.
    pub const fn is_rotated(self) -> bool {
        matches!(
            self,
            EntryKind::Login
                | EntryKind::ApiKey
                | EntryKind::SshKey
                | EntryKind::Database
                | EntryKind::Cloud
        )
    }

    /// The fields a new entry of this kind starts with: label and whether it is secret.
    pub const fn template(self) -> &'static [(&'static str, bool)] {
        match self {
            EntryKind::Login => &[("Website", false), ("Username", false), ("Password", true)],
            EntryKind::ApiKey => &[
                ("Service", false),
                ("Key type", false),
                ("Key", true),
                ("Base URL", false),
                ("Expires", false),
                ("Scopes", false),
            ],
            EntryKind::SshKey => &[
                ("Host", false),
                ("Port", false),
                ("User", false),
                ("Private key", true),
                ("Key type", false),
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
                ("IAM user", false),
                ("Password", true),
            ],
            EntryKind::EnvFile => &[("Variables", true)],
            EntryKind::Certificate => &[
                ("Common name", false),
                ("Issuer", false),
                ("Expires", false),
                ("Certificate", false),
                ("Private key", true),
                ("Passphrase", true),
            ],
            EntryKind::Wifi => &[
                ("Network name", false),
                ("Security", false),
                ("Password", true),
                ("Hidden network", false),
                ("Band", false),
            ],
            EntryKind::SecureNote => &[("Note", true)],
        }
    }
}

/// What a custom field holds, which decides how it is typed in and shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    #[default]
    Text,
    Secret,
    Url,
    Email,
    Date,
    Note,
}

impl FieldKind {
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::Secret,
        Self::Url,
        Self::Email,
        Self::Date,
        Self::Note,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Secret => "Secret",
            Self::Url => "URL",
            Self::Email => "Email",
            Self::Date => "Date",
            Self::Note => "Note",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub is_secret: bool,
    /// Fields saved before custom fields had types read as Text, or as Secret when hidden.
    #[serde(default)]
    #[zeroize(skip)]
    pub kind: FieldKind,
}

impl Field {
    pub fn new(label: &str, is_secret: bool) -> Self {
        Self {
            label: label.to_owned(),
            value: String::new(),
            is_secret,
            kind: if is_secret {
                FieldKind::Secret
            } else {
                FieldKind::Text
            },
        }
    }

    /// An empty, unnamed custom field of `kind`.
    pub fn custom(kind: FieldKind) -> Self {
        Self {
            label: String::new(),
            value: String::new(),
            is_secret: kind == FieldKind::Secret,
            kind,
        }
    }

    /// The field's type, counting a hidden field from before types existed as Secret.
    pub fn kind(&self) -> FieldKind {
        if self.is_secret {
            FieldKind::Secret
        } else {
            self.kind
        }
    }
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
    /// Days between reminders to change the secret; `None` for never.
    #[serde(default = "default_rotation_days")]
    pub rotation_days: Option<u32>,
    /// Starred items are listed first and have their own filter.
    #[serde(default)]
    pub is_favorite: bool,
}

pub const DEFAULT_ROTATION_DAYS: u32 = 90;

/// Entries saved before reminders could be chosen had a fixed 90-day one.
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde's default must return the field's type"
)]
const fn default_rotation_days() -> Option<u32> {
    Some(DEFAULT_ROTATION_DAYS)
}

/// The environments an entry can belong to, kept as tags so the tag filter covers them.
pub const ENVIRONMENTS: [&str; 3] = ["dev", "staging", "prod"];

impl Entry {
    pub fn new(id: String, kind: EntryKind, name: String, now: i64) -> Self {
        Self {
            id,
            kind,
            name,
            fields: kind
                .template()
                .iter()
                .map(|(label, is_secret)| Field::new(label, *is_secret))
                .collect(),
            tags: Vec::new(),
            notes: String::new(),
            created_at: now,
            updated_at: now,
            last_used_at: now,
            rotation_days: kind.is_rotated().then_some(DEFAULT_ROTATION_DAYS),
            is_favorite: false,
        }
    }

    /// `dev`, `staging` or `prod`, when one of those is among the tags.
    pub fn environment(&self) -> Option<&str> {
        self.tags
            .iter()
            .map(String::as_str)
            .find(|tag| ENVIRONMENTS.contains(tag))
    }

    /// `postgres://app_rw:••••@db-prod.internal:5432/orders` for a database with a host. With
    /// `is_masked` false the real password is used, for copying.
    pub fn connection_string(&self, is_masked: bool) -> Option<String> {
        if self.kind != EntryKind::Database {
            return None;
        }
        let host = self.field("Host")?;
        let engine = self.field("Engine").map_or_else(
            || "postgres".to_owned(),
            |engine| engine_scheme(engine).to_owned(),
        );
        let user = self.field("Username").unwrap_or_default();
        let password = self.field("Password").unwrap_or_default();
        let port = self
            .field("Port")
            .map_or_else(String::new, |port| format!(":{port}"));
        let database = self
            .field("Database")
            .map_or_else(String::new, |name| format!("/{name}"));
        let secret = if is_masked {
            "••••••••"
        } else {
            password
        };
        let credentials = match (user.is_empty(), password.is_empty()) {
            (true, _) => String::new(),
            (false, true) => format!("{user}@"),
            (false, false) => format!("{user}:{secret}@"),
        };
        Some(format!("{engine}://{credentials}{host}{port}{database}"))
    }

    /// `ssh deploy@bastion.example.com -p 2222` for an SSH key with a host. Port 22 is SSH's
    /// own, so it is left out.
    pub fn ssh_command(&self) -> Option<String> {
        if self.kind != EntryKind::SshKey {
            return None;
        }
        let host = self.field("Host")?;
        let target = match self.field("User") {
            Some(user) => format!("{user}@{host}"),
            None => host.to_owned(),
        };
        match self.field("Port") {
            Some(port) if port != "22" => Some(format!("ssh {target} -p {port}")),
            _ => Some(format!("ssh {target}")),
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
            EntryKind::Certificate => self.field("Common name").map(str::to_owned),
            EntryKind::Wifi => self.field("Network name").map(str::to_owned),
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

/// The URL scheme for an engine as picked in the form, such as `mysql` for "MySQL".
fn engine_scheme(engine: &str) -> &str {
    match engine.to_lowercase().as_str() {
        "postgres" | "postgresql" => "postgres",
        "mysql" => "mysql",
        "mariadb" => "mariadb",
        "sql server" | "sqlserver" | "mssql" => "sqlserver",
        "mongodb" => "mongodb",
        "redis" => "redis",
        _ => engine,
    }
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
    /// Lock after `auto_lock_minutes` idle, and as soon as the window loses focus.
    pub should_auto_lock: bool,
    /// Vaults made before the time could be chosen locked after 5 minutes.
    #[serde(default = "default_auto_lock_minutes")]
    pub auto_lock_minutes: u32,
}

/// The idle times the settings offer, in minutes.
pub const AUTO_LOCK_CHOICES: [u32; 5] = [1, 5, 15, 30, 60];

const fn default_auto_lock_minutes() -> u32 {
    5
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            should_auto_lock: true,
            auto_lock_minutes: default_auto_lock_minutes(),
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

    pub fn favorite_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.is_favorite)
            .count()
    }

    /// Entries of `kind` (or all) with `tag` (or any) matching `query`: favorites first, then
    /// the most recently used.
    pub fn list(&self, kind: Option<EntryKind>, tag: Option<&str>, query: &str) -> Vec<&Entry> {
        let mut listed: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| kind.is_none_or(|kind| entry.kind == kind))
            .filter(|entry| tag.is_none_or(|tag| entry.tags.iter().any(|own| own == tag)))
            .filter(|entry| entry.matches(query))
            .collect();
        listed.sort_by(|a, b| {
            b.is_favorite
                .cmp(&a.is_favorite)
                .then(b.last_used_at.cmp(&a.last_used_at))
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
        key.fields
            .iter_mut()
            .find(|field| field.label == "Key")
            .unwrap()
            .value = "sk_live_abcdefgh12344f2a".to_owned();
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

    #[test]
    fn ssh_commands_leave_out_the_default_port() {
        let mut key = Entry::new("k".to_owned(), EntryKind::SshKey, "Bastion".to_owned(), 0);
        assert_eq!(key.ssh_command(), None, "no host, no command");
        let set = |key: &mut Entry, label: &str, value: &str| {
            let field = key.fields.iter_mut().find(|field| field.label == label);
            value.clone_into(&mut field.unwrap().value);
        };
        set(&mut key, "Host", "bastion.example.com");
        assert_eq!(
            key.ssh_command().as_deref(),
            Some("ssh bastion.example.com")
        );
        set(&mut key, "User", "deploy");
        set(&mut key, "Port", "22");
        assert_eq!(
            key.ssh_command().as_deref(),
            Some("ssh deploy@bastion.example.com")
        );
        set(&mut key, "Port", "2222");
        assert_eq!(
            key.ssh_command().as_deref(),
            Some("ssh deploy@bastion.example.com -p 2222")
        );
        assert_eq!(database().ssh_command(), None);
    }

    #[test]
    fn favorites_are_listed_first_and_older_items_are_not_favorites() {
        let mut older = database();
        older.last_used_at = 10;
        let mut starred = Entry::new("s".to_owned(), EntryKind::Login, "Starred".to_owned(), 0);
        starred.is_favorite = true;
        let contents = VaultContents {
            entries: vec![older.clone(), starred],
            ..VaultContents::default()
        };
        let names: Vec<&str> = contents
            .list(None, None, "")
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, ["Starred", older.name.as_str()]);
        assert_eq!(contents.favorite_count(), 1);

        let mut json = serde_json::to_value(&older).unwrap();
        json.as_object_mut().unwrap().remove("is_favorite");
        let read: Entry = serde_json::from_value(json).unwrap();
        assert!(!read.is_favorite);
    }

    #[test]
    fn vaults_saved_before_the_auto_lock_time_keep_five_minutes() {
        let older: VaultSettings = serde_json::from_str(r#"{"should_auto_lock":true}"#).unwrap();
        assert_eq!(older.auto_lock_minutes, 5);
        let chosen = VaultSettings {
            auto_lock_minutes: 15,
            ..VaultSettings::default()
        };
        let json = serde_json::to_string(&chosen).unwrap();
        assert_eq!(
            serde_json::from_str::<VaultSettings>(&json).unwrap(),
            chosen
        );
    }

    #[test]
    fn connection_strings_mask_the_password_unless_copied() {
        let mut entry = Entry::new("db".to_owned(), EntryKind::Database, "Prod".to_owned(), 0);
        let password = crate::test_support::plain_password();
        for (label, value) in [
            ("Engine", "MySQL"),
            ("Host", "db.internal"),
            ("Port", "3306"),
            ("Database", "shop"),
            ("Username", "app"),
            ("Password", password.as_str()),
        ] {
            if let Some(field) = entry.fields.iter_mut().find(|field| field.label == label) {
                value.clone_into(&mut field.value);
            }
        }
        assert_eq!(
            entry.connection_string(true).as_deref(),
            Some("mysql://app:••••••••@db.internal:3306/shop")
        );
        assert_eq!(
            entry.connection_string(false),
            Some(format!("mysql://app:{password}@db.internal:3306/shop"))
        );
    }

    #[test]
    fn older_entries_keep_a_ninety_day_reminder_and_new_kinds_get_one_when_rotated() {
        let saved = r#"{"id":"a","kind":"Login","name":"Old","fields":[],"tags":["prod"],"notes":"",
            "created_at":0,"updated_at":0,"last_used_at":0}"#;
        let entry: Entry = serde_json::from_str(saved).unwrap();
        assert_eq!(entry.rotation_days, Some(DEFAULT_ROTATION_DAYS));
        assert_eq!(entry.environment(), Some("prod"));
        let note = Entry::new("n".to_owned(), EntryKind::SecureNote, "N".to_owned(), 0);
        assert_eq!(note.rotation_days, None);
        let wifi = Entry::new("w".to_owned(), EntryKind::Wifi, "Home".to_owned(), 0);
        assert!(
            wifi.fields
                .iter()
                .any(|field| field.label == "Password" && field.is_secret)
        );
    }
}
