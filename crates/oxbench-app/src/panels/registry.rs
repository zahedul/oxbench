//! The single list of tools. The sidebar, tabs, home screen and command palette all read from it.
//!
//! To add a tool: add a `ToolId` variant, list it in `ToolId::ALL`, describe it in `ToolId::meta`,
//! and create its UI in `tools::create_tool`. The compiler flags every match that needs the new arm.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolId {
    JsonViewer,
    EpochConverter,
    JwtDecoder,
    HashGenerator,
    IdGenerator,
    RandomString,
    PasswordGenerator,
    Bcrypt,
    TextCompare,
    MarkdownPreviewer,
    CidrCalculator,
    QrGenerator,
    LoremIpsum,
    KeyPair,
    SavedClips,
    Vault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    /// Earlier versions split these tools into four groups; their saved names still load.
    #[serde(alias = "Time", alias = "Text", alias = "Network")]
    Data,
    Security,
    Generators,
}

#[derive(Clone, Copy, Debug)]
pub struct ToolMeta {
    pub id: ToolId,
    pub name: &'static str,
    /// A short monospace mark, such as `{ }` or `JWT`, shown on the tool's tile.
    pub glyph: &'static str,
    pub category: Category,
    pub summary: &'static str,
    /// Extra lowercase search terms, so "sha" finds the Hash Generator.
    pub keywords: &'static [&'static str],
}

impl Category {
    pub const ALL: [Category; 3] = [Category::Data, Category::Security, Category::Generators];

    pub const fn label(self) -> &'static str {
        match self {
            Category::Data => "Data & network",
            Category::Security => "Security",
            Category::Generators => "Generators",
        }
    }
}

impl ToolId {
    /// In the order the home screen lists them.
    pub const ALL: [ToolId; 16] = [
        ToolId::JsonViewer,
        ToolId::EpochConverter,
        ToolId::JwtDecoder,
        ToolId::HashGenerator,
        ToolId::PasswordGenerator,
        ToolId::Bcrypt,
        ToolId::KeyPair,
        ToolId::Vault,
        ToolId::SavedClips,
        ToolId::IdGenerator,
        ToolId::RandomString,
        ToolId::QrGenerator,
        ToolId::LoremIpsum,
        ToolId::TextCompare,
        ToolId::MarkdownPreviewer,
        ToolId::CidrCalculator,
    ];

    #[allow(
        clippy::too_many_lines,
        reason = "one data entry per tool; the exhaustive match makes the compiler flag a missing tool"
    )]
    pub const fn meta(self) -> ToolMeta {
        let (name, category, summary, keywords): (_, _, _, &'static [&'static str]) = match self {
            ToolId::JsonViewer => (
                "JSON Viewer",
                Category::Data,
                "Format, validate, query and explore JSON and API responses",
                &[
                    "json", "format", "pretty", "minify", "validate", "schema", "jsonpath", "tree",
                    "api", "response", "graphql",
                ],
            ),
            ToolId::EpochConverter => (
                "Epoch Converter",
                Category::Data,
                "Convert Unix timestamps to dates and back",
                &[
                    "epoch",
                    "unix",
                    "timestamp",
                    "time",
                    "date",
                    "utc",
                    "timezone",
                    "milliseconds",
                ],
            ),
            ToolId::JwtDecoder => (
                "JWT Decoder",
                Category::Security,
                "Decode and verify JSON Web Tokens",
                &["jwt", "token", "bearer", "jws", "claims", "verify"],
            ),
            ToolId::HashGenerator => (
                "Hash Generator",
                Category::Security,
                "MD5, SHA-1, SHA-2, SHA-3, BLAKE3 and HMAC",
                &[
                    "hash", "md5", "sha", "sha1", "sha256", "sha512", "sha3", "blake3", "hmac",
                    "checksum", "digest",
                ],
            ),
            ToolId::IdGenerator => (
                "UUID / ULID",
                Category::Generators,
                "Generate and inspect UUIDs and ULIDs",
                &["uuid", "guid", "ulid", "v4", "v7", "id"],
            ),
            ToolId::RandomString => (
                "Random String",
                Category::Generators,
                "Nano IDs, hex and Base64URL tokens, custom alphabets",
                &["random", "nanoid", "token", "string", "hex", "secret"],
            ),
            ToolId::PasswordGenerator => (
                "Password Generator",
                Category::Security,
                "Passwords and passphrases with a strength check",
                &["password", "passphrase", "secure", "strength"],
            ),
            ToolId::Bcrypt => (
                "Bcrypt",
                Category::Security,
                "Hash and verify passwords with bcrypt",
                &["bcrypt", "hash", "password", "verify"],
            ),
            ToolId::TextCompare => (
                "Text Compare",
                Category::Data,
                "Compare two texts side by side or as a unified diff",
                &[
                    "diff",
                    "compare",
                    "difference",
                    "text",
                    "patch",
                    "unified",
                    "changes",
                ],
            ),
            ToolId::MarkdownPreviewer => (
                "Markdown Previewer",
                Category::Data,
                "Write Markdown and see it rendered live, entirely on this device.",
                &[
                    "markdown",
                    "md",
                    "preview",
                    "readme",
                    "render",
                    "html",
                    "gfm",
                    "commonmark",
                    "docs",
                ],
            ),
            ToolId::CidrCalculator => (
                "IP / CIDR Calculator",
                Category::Data,
                "Subnets, masks, host ranges, split and merge",
                &[
                    "ip",
                    "ipv4",
                    "ipv6",
                    "cidr",
                    "subnet",
                    "netmask",
                    "network",
                    "mask",
                    "range",
                    "aggregate",
                    "supernet",
                    "wildcard",
                    "broadcast",
                ],
            ),
            ToolId::QrGenerator => (
                "QR Generator",
                Category::Generators,
                "Make QR codes and save them as PNG or SVG",
                &["qr", "qrcode", "barcode"],
            ),
            ToolId::LoremIpsum => (
                "Lorem Ipsum",
                Category::Generators,
                "Placeholder text and fake data",
                &["lorem", "ipsum", "placeholder", "dummy", "fake", "text"],
            ),
            ToolId::SavedClips => (
                "Saved Clips",
                Category::Security,
                "Keep passwords, tokens and links someone sent you",
                &[
                    "clipboard",
                    "clip",
                    "paste",
                    "save",
                    "credential",
                    "password",
                    "secret",
                    "token",
                    "link",
                    "url",
                    "snippet",
                    "keychain",
                ],
            ),
            ToolId::Vault => (
                "Vault",
                Category::Security,
                "Keep logins, API keys, SSH keys and secrets encrypted on this device.",
                &[
                    "vault",
                    "password",
                    "credential",
                    "login",
                    "secret",
                    "api",
                    "key",
                    "ssh",
                    "database",
                    "env",
                    "cloud",
                    "encrypted",
                ],
            ),
            ToolId::KeyPair => (
                "Key Pair Generator",
                Category::Security,
                "RSA, ECDSA and Ed25519 keys as PEM and OpenSSH",
                &[
                    "rsa",
                    "ecdsa",
                    "ed25519",
                    "ssh",
                    "pem",
                    "key",
                    "keypair",
                    "public key",
                    "private key",
                ],
            ),
        };
        ToolMeta {
            id: self,
            name,
            glyph: self.glyph(),
            category,
            summary,
            keywords,
        }
    }
}

impl ToolId {
    const fn glyph(self) -> &'static str {
        match self {
            ToolId::JsonViewer => "{ }",
            ToolId::EpochConverter => "T0",
            ToolId::JwtDecoder => "JWT",
            ToolId::HashGenerator => "#",
            ToolId::PasswordGenerator => "\u{2022}\u{2022}",
            ToolId::Bcrypt => "$2",
            ToolId::KeyPair => "RSA",
            ToolId::Vault => crate::style::icons::VAULT,
            ToolId::SavedClips => "Cp",
            ToolId::IdGenerator => "ID",
            ToolId::RandomString => "x7",
            ToolId::QrGenerator => "QR",
            ToolId::LoremIpsum => "\u{b6}",
            ToolId::TextCompare => "\u{b1}",
            ToolId::MarkdownPreviewer => "MD",
            ToolId::CidrCalculator => "/24",
        }
    }
}

/// Every tool in the order the sidebar lists them: by category, then registry order.
pub fn tools_in_sidebar_order() -> impl Iterator<Item = ToolId> {
    Category::ALL
        .into_iter()
        .flat_map(list_tools_in)
        .map(|tool| tool.id)
}

/// The tool `step` places after `current` in sidebar order, wrapping at either end. From the
/// home screen, a forward step gives the first tool and a backward one the last.
pub fn step_tool(current: Option<ToolId>, step: isize) -> ToolId {
    let order: Vec<ToolId> = tools_in_sidebar_order().collect();
    let count = order.len().cast_signed();
    let position = current
        .and_then(|id| order.iter().position(|tool| *tool == id))
        .map_or(if step > 0 { -1 } else { 0 }, usize::cast_signed);
    let index = (position + step).rem_euclid(count).cast_unsigned();
    order[index]
}

pub fn list_tools_in(category: Category) -> impl Iterator<Item = ToolMeta> {
    ToolId::ALL
        .into_iter()
        .map(ToolId::meta)
        .filter(move |tool| tool.category == category)
}

/// Every query word must match the tool. Name matches rank above keyword matches;
/// ties keep registry order.
pub fn search_tools(query: &str) -> Vec<ToolMeta> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut scored: Vec<(u32, ToolMeta)> = ToolId::ALL
        .into_iter()
        .map(ToolId::meta)
        .filter_map(|tool| score_tool(&tool, &terms).map(|score| (score, tool)))
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, tool)| tool).collect()
}

fn score_tool(tool: &ToolMeta, terms: &[String]) -> Option<u32> {
    let name = tool.name.to_lowercase();
    terms
        .iter()
        .map(|term| score_term(&name, tool.keywords, term))
        .sum()
}

fn score_term(name: &str, keywords: &[&str], term: &str) -> Option<u32> {
    if name.starts_with(term) {
        return Some(3);
    }
    if name.split_whitespace().any(|word| word.starts_with(term)) {
        return Some(2);
    }
    if name.contains(term) || keywords.iter().any(|keyword| keyword.contains(term)) {
        return Some(1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn lists_every_tool_once() {
        let unique: HashSet<ToolId> = ToolId::ALL.into_iter().collect();
        assert_eq!(unique.len(), ToolId::ALL.len());
    }

    #[test]
    fn every_tool_belongs_to_a_listed_category() {
        let listed: usize = Category::ALL
            .into_iter()
            .map(|c| list_tools_in(c).count())
            .sum();
        assert_eq!(listed, ToolId::ALL.len());
    }

    #[test]
    fn keywords_are_lowercase() {
        for tool in ToolId::ALL.map(ToolId::meta) {
            for keyword in tool.keywords {
                assert_eq!(*keyword, keyword.to_lowercase(), "{}", tool.name);
            }
        }
    }

    #[test]
    fn empty_query_returns_all_tools_in_order() {
        let ids: Vec<ToolId> = search_tools("  ").iter().map(|t| t.id).collect();
        assert_eq!(ids, ToolId::ALL);
    }

    #[test]
    fn name_match_ranks_above_keyword_match() {
        let results = search_tools("hash");
        assert_eq!(results[0].id, ToolId::HashGenerator);
        assert!(results.iter().any(|t| t.id == ToolId::Bcrypt));
    }

    #[test]
    fn finds_tools_by_keyword_and_ignores_case() {
        assert_eq!(search_tools("SHA256")[0].id, ToolId::HashGenerator);
        assert_eq!(search_tools("subnet")[0].id, ToolId::CidrCalculator);
        assert_eq!(search_tools("jwt")[0].id, ToolId::JwtDecoder);
    }

    #[test]
    fn stepping_moves_through_the_sidebar_order_and_wraps() {
        let order: Vec<ToolId> = tools_in_sidebar_order().collect();
        assert_eq!(step_tool(None, 1), order[0]);
        assert_eq!(step_tool(None, -1), order[order.len() - 1]);
        assert_eq!(step_tool(Some(order[0]), 1), order[1]);
        assert_eq!(step_tool(Some(order[0]), -1), order[order.len() - 1]);
        assert_eq!(step_tool(Some(order[order.len() - 1]), 1), order[0]);
    }

    #[test]
    fn old_category_names_still_load() {
        for old_name in ["\"Time\"", "\"Text\"", "\"Network\""] {
            let category: Category = serde_json::from_str(old_name).unwrap();
            assert_eq!(category, Category::Data);
        }
    }

    #[test]
    fn every_tool_has_a_short_glyph() {
        for id in ToolId::ALL {
            let glyph = id.meta().glyph;
            assert!(
                (1..=3).contains(&glyph.chars().count()),
                "{glyph} does not fit a tile"
            );
        }
    }

    #[test]
    fn requires_every_word_to_match() {
        let ids: Vec<ToolId> = search_tools("key rsa").iter().map(|t| t.id).collect();
        assert_eq!(ids, [ToolId::KeyPair]);
        assert!(search_tools("json zebra").is_empty());
    }
}
