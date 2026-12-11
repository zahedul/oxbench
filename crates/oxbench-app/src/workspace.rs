//! Which tool is showing, favorites and recents. Saved between launches.

use serde::{Deserialize, Serialize};

use crate::registry::{Category, ToolId};

pub const MAX_FAVORITES: usize = 9;
const MAX_RECENT: usize = 6;

/// A foldable group of rows in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarSection {
    Favorites,
    Category(Category),
}

/// How the home screen lays out its tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HomeLayout {
    #[default]
    Grid,
    List,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspace {
    /// `None` shows the home screen. Older saves called it `active_tab`.
    #[serde(alias = "active_tab")]
    pub active_tool: Option<ToolId>,
    pub favorites: Vec<ToolId>,
    /// Most recent first.
    pub recent: Vec<ToolId>,
    /// Sidebar sections folded shut.
    pub collapsed_sections: Vec<SidebarSection>,
    pub home_layout: HomeLayout,
}

impl Workspace {
    pub fn open_tool(&mut self, id: ToolId) {
        self.active_tool = Some(id);
        self.remember_recent(id);
    }

    pub fn show_home(&mut self) {
        self.active_tool = None;
    }

    pub fn is_favorite(&self, id: ToolId) -> bool {
        self.favorites.contains(&id)
    }

    /// Returns `false` when the tool could not be added because the favorites are full.
    pub fn toggle_favorite(&mut self, id: ToolId) -> bool {
        if let Some(index) = self.favorites.iter().position(|fav| *fav == id) {
            self.favorites.remove(index);
            return true;
        }
        if self.favorites.len() >= MAX_FAVORITES {
            return false;
        }
        self.favorites.push(id);
        true
    }

    /// Drops ids that came from an older or corrupt save so the restored state is consistent.
    pub fn normalize(&mut self) {
        dedupe_in_place(&mut self.favorites);
        dedupe_in_place(&mut self.recent);
        // Older saves had more categories, which now load as one and may repeat.
        dedupe_in_place(&mut self.collapsed_sections);
        self.favorites.truncate(MAX_FAVORITES);
        self.recent.truncate(MAX_RECENT);
    }

    pub fn is_collapsed(&self, section: SidebarSection) -> bool {
        self.collapsed_sections.contains(&section)
    }

    pub fn toggle_collapsed(&mut self, section: SidebarSection) {
        if let Some(index) = self.collapsed_sections.iter().position(|s| *s == section) {
            self.collapsed_sections.remove(index);
            return;
        }
        self.collapsed_sections.push(section);
    }

    fn remember_recent(&mut self, id: ToolId) {
        self.recent.retain(|recent| *recent != id);
        self.recent.insert(0, id);
        self.recent.truncate(MAX_RECENT);
    }
}

fn dedupe_in_place<T: Copy + PartialEq>(items: &mut Vec<T>) {
    let mut seen = Vec::with_capacity(items.len());
    items.retain(|item| {
        let is_new = !seen.contains(item);
        seen.push(*item);
        is_new
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ToolId::{Bcrypt, HashGenerator, JsonViewer, JwtDecoder};

    fn workspace_after_opening(tools: &[ToolId]) -> Workspace {
        let mut workspace = Workspace::default();
        for tool in tools {
            workspace.open_tool(*tool);
        }
        workspace
    }

    #[test]
    fn opening_a_tool_shows_it() {
        let workspace = workspace_after_opening(&[JsonViewer, JwtDecoder]);
        assert_eq!(workspace.active_tool, Some(JwtDecoder));
    }

    #[test]
    fn home_hides_the_tool() {
        let mut workspace = workspace_after_opening(&[JsonViewer]);
        workspace.show_home();
        assert_eq!(workspace.active_tool, None);
    }

    #[test]
    fn recent_tools_are_most_recent_first_without_duplicates() {
        let workspace = workspace_after_opening(&[JsonViewer, JwtDecoder, JsonViewer]);
        assert_eq!(workspace.recent, [JsonViewer, JwtDecoder]);
    }

    #[test]
    fn recent_tools_are_capped() {
        let workspace = workspace_after_opening(&ToolId::ALL);
        assert_eq!(workspace.recent.len(), MAX_RECENT);
        assert_eq!(workspace.recent[0], ToolId::ALL[ToolId::ALL.len() - 1]);
    }

    #[test]
    fn toggling_a_favorite_adds_then_removes_it() {
        let mut workspace = Workspace::default();
        assert!(workspace.toggle_favorite(HashGenerator));
        assert!(workspace.is_favorite(HashGenerator));
        assert!(workspace.toggle_favorite(HashGenerator));
        assert!(!workspace.is_favorite(HashGenerator));
    }

    #[test]
    fn favorites_stop_at_the_limit() {
        let mut workspace = Workspace::default();
        for id in ToolId::ALL.into_iter().take(MAX_FAVORITES) {
            assert!(workspace.toggle_favorite(id));
        }
        assert!(!workspace.toggle_favorite(ToolId::ALL[MAX_FAVORITES]));
        assert_eq!(workspace.favorites.len(), MAX_FAVORITES);
    }

    #[test]
    fn toggling_a_section_folds_then_unfolds_it() {
        let security = SidebarSection::Category(Category::Security);
        let mut workspace = Workspace::default();
        workspace.toggle_collapsed(security);
        assert!(workspace.is_collapsed(security));
        assert!(!workspace.is_collapsed(SidebarSection::Favorites));
        workspace.toggle_collapsed(security);
        assert!(!workspace.is_collapsed(security));
    }

    #[test]
    fn normalize_repairs_an_inconsistent_save() {
        let mut workspace = Workspace {
            active_tool: None,
            favorites: vec![Bcrypt, Bcrypt],
            recent: vec![JsonViewer, JsonViewer],
            collapsed_sections: vec![
                SidebarSection::Category(Category::Data),
                SidebarSection::Category(Category::Data),
            ],
            home_layout: HomeLayout::List,
        };
        workspace.normalize();
        assert_eq!(workspace.favorites, [Bcrypt]);
        assert_eq!(workspace.recent, [JsonViewer]);
        assert_eq!(
            workspace.collapsed_sections,
            [SidebarSection::Category(Category::Data)]
        );
    }
}
