//! Mermaid entity–relationship diagrams (`erDiagram`), read into entities and relationships so
//! they can be drawn without a browser.

use crate::backend::{CoreError, CoreResult};

const HEADER: &str = "erDiagram";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErDiagram {
    /// In the order they first appear.
    pub entities: Vec<Entity>,
    pub relationships: Vec<Relationship>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entity {
    pub name: String,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attribute {
    pub kind: String,
    pub name: String,
    /// Such as `PK`, `FK` or `PK, FK`.
    pub keys: String,
    pub comment: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relationship {
    pub from: String,
    pub to: String,
    pub label: String,
    pub from_cardinality: Cardinality,
    pub to_cardinality: Cardinality,
    /// `--` in the source; `..` is a non-identifying relationship.
    pub is_identifying: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cardinality {
    ZeroOrOne,
    ExactlyOne,
    ZeroOrMore,
    OneOrMore,
}

/// Whether a Mermaid block is an ER diagram, the one kind Oxbench draws.
pub fn is_er_diagram(source: &str) -> bool {
    first_statement(source).is_some_and(|line| line == HEADER)
}

pub fn parse_er_diagram(source: &str) -> CoreResult<ErDiagram> {
    if !is_er_diagram(source) {
        return Err(CoreError::InvalidInput(format!(
            "A Mermaid ER diagram starts with \"{HEADER}\"."
        )));
    }
    let mut diagram = ErDiagram::default();
    let mut open_entity: Option<usize> = None;
    for (number, raw_line) in source.lines().enumerate() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() || line == HEADER || line.starts_with("direction ") {
            continue;
        }
        if let Some(index) = open_entity {
            if line == "}" {
                open_entity = None;
            } else {
                let attribute = parse_attribute(line);
                diagram.entities[index].attributes.push(attribute);
            }
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            open_entity = Some(diagram.find_or_add(entity_name(name)));
            continue;
        }
        match parse_relationship(line) {
            Some(relationship) => {
                diagram.find_or_add(&relationship.from);
                diagram.find_or_add(&relationship.to);
                diagram.relationships.push(relationship);
            }
            None if !line.contains(char::is_whitespace) => {
                diagram.find_or_add(entity_name(line));
            }
            None => {
                return Err(CoreError::InvalidInput(format!(
                    "Line {}: couldn't read \"{line}\" as a relationship such as \
                     users ||--o{{ sessions : has",
                    number + 1
                )));
            }
        }
    }
    Ok(diagram)
}

impl ErDiagram {
    fn find_or_add(&mut self, name: &str) -> usize {
        if let Some(index) = self.entities.iter().position(|entity| entity.name == name) {
            return index;
        }
        self.entities.push(Entity {
            name: name.to_owned(),
            attributes: Vec::new(),
        });
        self.entities.len() - 1
    }
}

fn first_statement(source: &str) -> Option<&str> {
    source
        .lines()
        .map(|line| strip_comment(line).trim())
        .find(|line| !line.is_empty())
}

fn strip_comment(line: &str) -> &str {
    line.split_once("%%").map_or(line, |(code, _)| code)
}

/// `users`, or `users["People"]` with an alias, which is shown as the plain name.
fn entity_name(text: &str) -> &str {
    let name = text.trim();
    name.split_once('[').map_or(name, |(name, _)| name.trim())
}

/// `users ||--o{ sessions : "signs in"`.
fn parse_relationship(line: &str) -> Option<Relationship> {
    let (left, label) = line.split_once(':')?;
    let mut parts = left.split_whitespace();
    let from = entity_name(parts.next()?).to_owned();
    let marker = parts.next()?;
    let to = entity_name(parts.next()?).to_owned();
    if parts.next().is_some() || marker.len() != 6 || !marker.is_ascii() {
        return None;
    }
    let from_cardinality = parse_cardinality(&marker[..2])?;
    let is_identifying = match &marker[2..4] {
        "--" => true,
        ".." => false,
        _ => return None,
    };
    let to_cardinality = parse_cardinality(&marker[4..])?;
    Some(Relationship {
        from,
        to,
        label: unquote(label.trim()),
        from_cardinality,
        to_cardinality,
        is_identifying,
    })
}

/// Either side's marker: `|o` or `o|`, `||`, `}o` or `o{`, `}|` or `|{`.
fn parse_cardinality(marker: &str) -> Option<Cardinality> {
    match marker {
        "|o" | "o|" => Some(Cardinality::ZeroOrOne),
        "||" => Some(Cardinality::ExactlyOne),
        "}o" | "o{" => Some(Cardinality::ZeroOrMore),
        "}|" | "|{" => Some(Cardinality::OneOrMore),
        _ => None,
    }
}

/// `bigint id PK, FK "null = skip"`.
fn parse_attribute(line: &str) -> Attribute {
    let (definition, comment) = match line.split_once('"') {
        Some((definition, rest)) => (definition, unquote(&format!("\"{rest}"))),
        None => (line, String::new()),
    };
    let mut words = definition.split_whitespace();
    let kind = words.next().unwrap_or_default().to_owned();
    let name = words.next().unwrap_or_default().to_owned();
    let keys = words.collect::<Vec<_>>().join(" ");
    Attribute {
        kind,
        name,
        keys,
        comment,
    }
}

fn unquote(text: &str) -> String {
    text.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(text)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_relationships_in_order() {
        let diagram = parse_er_diagram(
            "erDiagram\n    users ||--o{ user_roles : \"holds\"\n    roles ||--o{ user_roles : held by\n    %% a comment\n    users |o..}| login_attempts : attempts\n",
        )
        .unwrap();
        let names: Vec<_> = diagram
            .entities
            .iter()
            .map(|entity| entity.name.as_str())
            .collect();
        assert_eq!(names, ["users", "user_roles", "roles", "login_attempts"]);
        assert_eq!(
            diagram.relationships[0],
            Relationship {
                from: "users".to_owned(),
                to: "user_roles".to_owned(),
                label: "holds".to_owned(),
                from_cardinality: Cardinality::ExactlyOne,
                to_cardinality: Cardinality::ZeroOrMore,
                is_identifying: true,
            }
        );
        assert_eq!(diagram.relationships[1].label, "held by");
        let last = &diagram.relationships[2];
        assert_eq!(
            (
                last.from_cardinality,
                last.to_cardinality,
                last.is_identifying
            ),
            (Cardinality::ZeroOrOne, Cardinality::OneOrMore, false)
        );
    }

    #[test]
    fn reads_entity_blocks_with_attributes() {
        let diagram = parse_er_diagram(
            "erDiagram\n    approval_workflows {\n        bigint id PK\n        bigint fallback_desk_id FK \"null = skip\"\n        smallint position PK, FK\n    }\n    lone_table\n",
        )
        .unwrap();
        assert_eq!(diagram.entities.len(), 2);
        assert_eq!(
            diagram.entities[0].attributes,
            [
                Attribute {
                    kind: "bigint".to_owned(),
                    name: "id".to_owned(),
                    keys: "PK".to_owned(),
                    comment: String::new()
                },
                Attribute {
                    kind: "bigint".to_owned(),
                    name: "fallback_desk_id".to_owned(),
                    keys: "FK".to_owned(),
                    comment: "null = skip".to_owned()
                },
                Attribute {
                    kind: "smallint".to_owned(),
                    name: "position".to_owned(),
                    keys: "PK, FK".to_owned(),
                    comment: String::new()
                },
            ]
        );
        assert_eq!(diagram.entities[1].name, "lone_table");
    }

    #[test]
    fn rejects_other_diagrams_and_unreadable_lines() {
        assert!(!is_er_diagram("flowchart LR\n  a --> b"));
        assert!(parse_er_diagram("flowchart LR").is_err());
        let error = parse_er_diagram("erDiagram\n  users has many roles").unwrap_err();
        assert!(error.to_string().starts_with("Line 2:"), "{error}");
    }
}
