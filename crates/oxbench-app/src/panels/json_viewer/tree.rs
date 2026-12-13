use crate::backend::json::{PathSegment, SearchResult, Value, format_json_path, search_json};
use eframe::egui;

use crate::components::search_field::show_search_field;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const AUTO_OPEN_DEPTH: usize = 2;
/// Very large arrays and objects show their first children only; Query reaches the rest.
const MAX_CHILDREN_SHOWN: usize = 500;
const SEARCH_LIMIT: usize = 500;

#[derive(Default)]
pub struct TreeView {
    search: String,
    cached_search: Option<CachedSearch>,
}

struct CachedSearch {
    revision: u64,
    query: String,
    result: SearchResult,
}

impl TreeView {
    pub fn show(&mut self, ui: &mut egui::Ui, document: &Value, revision: u64) {
        show_search_field(ui, &mut self.search, "Search keys and values", 14.0);
        ui.add_space(4.0);
        if self.search.trim().is_empty() {
            show_tree(ui, document);
            return;
        }
        let result = self.search_result(document, revision);
        show_search_hits(ui, result);
    }

    fn search_result(&mut self, document: &Value, revision: u64) -> &SearchResult {
        let cached = match self.cached_search.take() {
            Some(cached) if cached.revision == revision && cached.query == self.search => cached,
            _ => CachedSearch {
                revision,
                query: self.search.clone(),
                result: search_json(document, &self.search, SEARCH_LIMIT),
            },
        };
        &self.cached_search.insert(cached).result
    }
}

fn show_tree(ui: &mut egui::Ui, document: &Value) {
    egui::ScrollArea::both()
        .id_salt("json_tree")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.spacing_mut().indent = 20.0;
            ui.visuals_mut().indent_has_left_vline = false;
            let mut path = Vec::new();
            show_node(ui, &NodeLabel::Root, document, &mut path);
        });
}

/// What a tree row is called: the document root, an object key or an array index.
enum NodeLabel<'a> {
    Root,
    Key(&'a str),
    Index(usize),
}

impl NodeLabel<'_> {
    fn text(&self) -> String {
        match self {
            NodeLabel::Root => "root".to_owned(),
            NodeLabel::Key(key) => (*key).to_owned(),
            NodeLabel::Index(index) => index.to_string(),
        }
    }

    fn color(&self, palette: &Palette) -> egui::Color32 {
        match self {
            NodeLabel::Root => palette.text,
            NodeLabel::Key(_) => palette.syntax_key,
            NodeLabel::Index(_) => palette.text_faint,
        }
    }
}

fn code_text(text: &str, color: egui::Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    append_code(&mut job, text, color);
    job
}

fn append_code(job: &mut egui::text::LayoutJob, text: &str, color: egui::Color32) {
    job.append(
        text,
        0.0,
        egui::TextFormat::simple(mono_font(13.0, Weight::Regular), color),
    );
}

fn describe_container(value: &Value) -> String {
    match value {
        Value::Object(map) => match map.len() {
            1 => "Object · 1 key".to_owned(),
            count => format!("Object · {count} keys"),
        },
        Value::Array(items) => match items.len() {
            1 => "Array · 1 item".to_owned(),
            count => format!("Array · {count} items"),
        },
        _ => String::new(),
    }
}

fn show_node(ui: &mut egui::Ui, label: &NodeLabel<'_>, value: &Value, path: &mut Vec<PathSegment>) {
    let palette = Palette::of(ui);
    match value {
        Value::Object(_) | Value::Array(_) => {
            let mut header = code_text(&label.text(), label.color(&palette));
            append_code(&mut header, " ", palette.text);
            append_code(&mut header, &describe_container(value), palette.text_faint);
            let response = egui::CollapsingHeader::new(header)
                .id_salt(format_json_path(path))
                .default_open(path.len() < AUTO_OPEN_DEPTH)
                .show(ui, |ui| show_children(ui, value, path));
            add_node_menu(&response.header_response, path, value);
        }
        scalar => {
            let row = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let mut key = code_text(&label.text(), label.color(&palette));
                    append_code(&mut key, ": ", palette.text);
                    ui.label(key);
                    ui.label(code_text(&scalar.to_string(), scalar_color(ui, scalar)));
                })
                .response
                .interact(egui::Sense::click());
            add_node_menu(&row, path, value);
        }
    }
}

fn show_children(ui: &mut egui::Ui, value: &Value, path: &mut Vec<PathSegment>) {
    let total = match value {
        Value::Object(map) => {
            for (key, child) in map.iter().take(MAX_CHILDREN_SHOWN) {
                path.push(PathSegment::Key(key.clone()));
                show_node(ui, &NodeLabel::Key(key), child, path);
                path.pop();
            }
            map.len()
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate().take(MAX_CHILDREN_SHOWN) {
                path.push(PathSegment::Index(index));
                show_node(ui, &NodeLabel::Index(index), child, path);
                path.pop();
            }
            items.len()
        }
        _ => 0,
    };
    if total > MAX_CHILDREN_SHOWN {
        ui.weak(format!(
            "{} more not shown. Use the Query tab to reach them.",
            total - MAX_CHILDREN_SHOWN
        ));
    }
}

fn add_node_menu(response: &egui::Response, path: &[PathSegment], value: &Value) {
    response.context_menu(|ui| {
        if ui.button("Copy path").clicked() {
            ui.ctx().copy_text(format_json_path(path));
        }
        if ui.button("Copy value").clicked() {
            ui.ctx().copy_text(value.to_string());
        }
    });
}

fn show_search_hits(ui: &mut egui::Ui, result: &SearchResult) {
    let summary = match (result.hits.len(), result.is_truncated) {
        (0, _) => "No matches.".to_owned(),
        (count, true) => format!("First {count} matches. Click a path to copy it."),
        (1, false) => "1 match. Click the path to copy it.".to_owned(),
        (count, false) => format!("{count} matches. Click a path to copy it."),
    };
    ui.weak(summary);
    egui::ScrollArea::both()
        .id_salt("json_tree_search")
        .auto_shrink(false)
        .show(ui, |ui| {
            for hit in &result.hits {
                ui.horizontal(|ui| {
                    let path_link = ui.link(egui::RichText::new(&hit.path).monospace());
                    if path_link.on_hover_text("Copy path").clicked() {
                        ui.ctx().copy_text(hit.path.clone());
                    }
                    ui.weak(&hit.preview);
                });
            }
        });
}

fn scalar_color(ui: &egui::Ui, value: &Value) -> egui::Color32 {
    let palette = Palette::of(ui);
    match value {
        Value::String(_) => palette.syntax_string,
        Value::Number(_) => palette.syntax_number,
        Value::Bool(_) => palette.syntax_bool,
        _ => palette.syntax_null,
    }
}
