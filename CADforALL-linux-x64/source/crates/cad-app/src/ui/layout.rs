//! Docked pane layout (egui_tiles) + visibility of the fixed bars; persisted as
//! `layout.json` in the config dir.

use crate::settings::storage;
use egui_tiles::{Container, Linear, LinearDir, Tile, TileId, Tiles, Tree};
use serde::{Deserialize, Serialize};

pub const LAYOUT_FILE: &str = "layout.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pane {
    Viewport,
    FeatureTree,
    Properties,
    Log,
    Variables,
}

impl Pane {
    pub const ALL: [Pane; 5] = [Pane::FeatureTree, Pane::Viewport, Pane::Properties, Pane::Log, Pane::Variables];
    pub fn title(self) -> &'static str {
        match self {
            Pane::Viewport => "Graphics",
            Pane::FeatureTree => "Features",
            Pane::Properties => "Properties",
            Pane::Log => "Log",
            Pane::Variables => "Variables",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub tree: Tree<Pane>,
    pub show_toolbar: bool,
    pub show_status_bar: bool,
    pub show_doc_tabs: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self { tree: default_tree(), show_toolbar: true, show_status_bar: true, show_doc_tabs: true }
    }
}

fn default_tree() -> Tree<Pane> {
    let mut t = Tiles::default();
    let tabs = |t: &mut Tiles<Pane>, p| {
        let id = t.insert_pane(p);
        t.insert_tab_tile(vec![id])
    };
    let tree_tabs = tabs(&mut t, Pane::FeatureTree);
    let view_tabs = tabs(&mut t, Pane::Viewport);
    let log_tabs = tabs(&mut t, Pane::Log);
    let props_id = t.insert_pane(Pane::Properties);
    let vars_id = t.insert_pane(Pane::Variables);
    let props_tabs = t.insert_tab_tile(vec![props_id, vars_id]);
    let center = t.insert_container(Linear::new_binary(LinearDir::Vertical, [view_tabs, log_tabs], 0.82));
    let mut root = Linear::new(LinearDir::Horizontal, vec![tree_tabs, center, props_tabs]);
    root.shares.set_share(tree_tabs, 0.18);
    root.shares.set_share(center, 0.62);
    root.shares.set_share(props_tabs, 0.2);
    let root = t.insert_container(Container::Linear(root));
    let mut tree = Tree::new(egui::Id::unique("cad_layout"), root, t);
    // Log starts hidden
    set_pane_visible(&mut tree.tiles, Pane::Log, false);
    set_pane_visible(&mut tree.tiles, Pane::Variables, false);
    tree
}

/// Show/hide a pane; a single-child tab container is hidden with it.
pub fn set_pane_visible(tiles: &mut Tiles<Pane>, pane: Pane, visible: bool) {
    let Some(id) = tiles.find_pane(&pane) else { return };
    set_tile_visible(tiles, id, visible);
}

pub fn set_tile_visible(tiles: &mut Tiles<Pane>, id: TileId, visible: bool) {
    tiles.set_visible(id, visible);
    let mut cur = id;
    while let Some(parent) = tiles.parent_of(cur) {
        let single = matches!(tiles.get(parent), Some(Tile::Container(c)) if c.num_children() == 1);
        if visible || single {
            tiles.set_visible(parent, visible);
        }
        if !visible && !single {
            break;
        }
        cur = parent;
    }
}

impl Layout {
    pub fn is_open(&self, p: Pane) -> bool {
        self.tree.tiles.find_pane(&p).is_some_and(|id| self.tree.tiles.is_visible(id))
    }

    pub fn toggle(&mut self, p: Pane) {
        let open = self.is_open(p);
        self.set_open(p, !open);
    }

    pub fn set_open(&mut self, p: Pane, open: bool) {
        let open = open || p == Pane::Viewport;
        if self.tree.tiles.find_pane(&p).is_none() {
            // pane was lost (e.g. old layout file): rebuild the default layout
            *self = Layout { show_toolbar: self.show_toolbar, show_status_bar: self.show_status_bar, show_doc_tabs: self.show_doc_tabs, ..Default::default() };
        }
        set_pane_visible(&mut self.tree.tiles, p, open);
    }

    pub fn load() -> Self {
        let l: Option<Layout> = storage::config_file(LAYOUT_FILE).and_then(|p| storage::load_json(&p).ok());
        match l {
            // a layout must always contain every pane
            Some(mut l) if Pane::ALL.iter().all(|p| l.tree.tiles.find_pane(p).is_some()) => {
                // Graphics can't be closed; repair layouts saved by older versions.
                set_pane_visible(&mut l.tree.tiles, Pane::Viewport, true);
                l
            }
            _ => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let p = storage::config_file(LAYOUT_FILE).ok_or("No config directory")?;
        storage::save_json(&p, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_hides_and_reopens() {
        let mut l = Layout::default();
        assert!(l.is_open(Pane::Properties));
        assert!(!l.is_open(Pane::Log));
        l.toggle(Pane::Properties);
        assert!(!l.is_open(Pane::Properties));
        l.toggle(Pane::Properties);
        assert!(l.is_open(Pane::Properties));
        l.toggle(Pane::Log);
        assert!(l.is_open(Pane::Log));
    }

    #[test]
    fn json_roundtrip() {
        let l = Layout::default();
        let s = serde_json::to_string(&l).unwrap();
        let back: Layout = serde_json::from_str(&s).unwrap();
        assert!(back.is_open(Pane::Viewport));
    }

    #[test]
    fn graphics_pane_cannot_be_closed() {
        let mut l = Layout::default();
        l.set_open(Pane::Viewport, false);
        assert!(l.is_open(Pane::Viewport));
        l.toggle(Pane::Viewport);
        assert!(l.is_open(Pane::Viewport));
    }
}
