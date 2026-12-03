//! Tab groups (Orca-style, behind `[desktop_ui] tab_groups`): when they are on, which terminal tabs are on screen,
//! and how a click or a tab switch tells the daemon which group has the focus (`layout.focus`). The daemon owns the tree.

use std::sync::atomic::{AtomicBool, Ordering};

use drover_core::group_tree::GNode;
use serde_json::{Value, json};

use crate::workspace_app::DroverApp;

/// Groups are for spaces on this computer. A remote space (id "alias:…", machine set) keeps the old UI: its daemon
/// is not asked for group operations.
pub fn is_local_space(id: &str, machine: Option<&str>) -> bool {
    !id.contains(':') && machine.is_none_or(|m| m.is_empty() || m == "local")
}

/// A group's shown tab: the stored active one if it is still in the group, else the first.
pub fn shown_tab<'a>(tabs: &'a [String], active: Option<&str>) -> Option<&'a str> {
    active.and_then(|a| tabs.iter().find(|t| *t == a)).or_else(|| tabs.first()).map(String::as_str)
}

/// Every group of the tree, left/top first, with its shown tab.
pub fn leaves(node: &GNode) -> Vec<(&str, &[String], Option<&str>)> {
    match node {
        GNode::Group { group, tabs, active } => vec![(group.as_str(), tabs.as_slice(), shown_tab(tabs, active.as_deref()))],
        GNode::Split { a, b, .. } => leaves(a).into_iter().chain(leaves(b)).collect(),
    }
}

/// The terminal tabs on screen: each group's shown tab, when `is_terminal` says it is one (not a doc).
pub fn visible_tabs(node: &GNode, is_terminal: impl Fn(&str) -> bool) -> Vec<String> {
    leaves(node).into_iter().filter_map(|(_, _, shown)| shown).filter(|t| is_terminal(t)).map(String::from).collect()
}

/// One toast per run when the daemon has no `layout.*` (the Python daemon only keeps the data).
static WARNED: AtomicBool = AtomicBool::new(false);

impl DroverApp {
    /// True when the shown space draws tab groups: flag on, a local space, a layout known.
    pub fn groups_on(&self) -> bool {
        let Some(space) = self.space.as_deref().filter(|_| self.ui.tab_groups) else { return false };
        let machine = self.store.spaces.iter().find(|s| s.id == space).and_then(|s| s.machine.as_deref());
        is_local_space(space, machine) && self.store.space_layout(space).is_some()
    }

    /// Terminal tabs of the shown space that are on screen (all of them need their panes attached).
    pub fn visible_group_tabs(&self) -> Vec<String> {
        let layout = self.space.as_deref().filter(|_| self.groups_on()).and_then(|s| self.store.space_layout(s));
        layout.map(|l| visible_tabs(&l.root, |t| self.store.tab(t).is_some())).unwrap_or_default()
    }

    pub(crate) fn layout_rpc(&mut self, method: &str, params: Value) {
        self.rpc_reply(method, params, |app, r| {
            if let Err(e) = r && !WARNED.swap(true, Ordering::Relaxed) {
                app.toasts.error(format!("Tab groups need the Rust daemon: {e}"));
            }
        });
    }

    /// `tab` came to the front (chip, sidebar, jump): make it its group's shown tab and focus that group.
    pub fn group_follow_tab(&mut self, tab: &str) {
        if !self.groups_on() { return }
        let Some(space) = self.space.clone() else { return };
        let Some(layout) = self.store.space_layout(&space) else { return };
        let Some((group, _, shown)) = leaves(&layout.root).into_iter().find(|(_, tabs, _)| tabs.iter().any(|t| t == tab)) else { return };
        if layout.focused == group && shown == Some(tab) { return }
        let params = json!({"space": space, "group": group, "item": tab});
        self.layout_rpc("layout.focus", params);
    }

    /// A pane was focused: its tab becomes the shown one, wherever its group is.
    pub fn group_follow_pane(&mut self, pane: &str) {
        let Some(tab) = self.groups_on().then(|| self.store.pane(pane).map(|p| p.tab_id.clone())).flatten() else { return };
        self.tab = Some(tab.clone());
        self.group_follow_tab(&tab);
    }

    /// A click on a group's empty bar, an empty body or a doc stub: focus the group (and show its terminal tab).
    pub fn focus_group(&mut self, group: &str, cx: &mut gpui::Context<Self>) {
        let Some(space) = self.space.clone() else { return };
        let Some(layout) = self.store.space_layout(&space) else { return };
        let Some((_, _, shown)) = leaves(&layout.root).into_iter().find(|(g, _, _)| *g == group) else { return };
        let (shown, was_focused) = (shown.map(String::from), layout.focused == group);
        match shown.filter(|t| self.store.tab(t).is_some()) {
            Some(tab) if self.tab.as_deref() != Some(tab.as_str()) => self.select_tab(tab, cx),
            Some(_) => {}
            None if !was_focused => self.layout_rpc("layout.focus", json!({"space": space, "group": group})),
            None => {}
        }
    }

    /// "+" of a group: a new shell tab in the space, moved into `group` once the daemon made it.
    pub fn new_tab_in_group(&mut self, group: &str) {
        let (Some(space), Some((cwd, _))) = (self.space.clone(), self.space_target()) else { return };
        let group = group.to_string();
        self.rpc_reply("pane.create", json!({"command": "", "cwd": cwd}), move |app, r| match r {
            Ok(v) => {
                let tab = v["tab_id"].as_str().map(String::from);
                Self::focus_created(app, v);
                if let Some(tab) = tab {
                    app.layout_rpc("layout.move", json!({"space": space, "item": tab, "group": group}));
                }
            }
            Err(e) => app.toasts.error(e),
        });
    }

    /// Split button of a group: an empty group to its right.
    pub fn split_group(&mut self, group: &str) {
        let Some(space) = self.space.clone() else { return };
        self.layout_rpc("layout.split_empty", json!({"space": space, "group": group, "direction": "right"}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drover_core::group_tree::group_leaf;
    use drover_core::layout_tree::Dir;

    fn two_groups() -> GNode {
        let mut left = group_leaf("g1", vec!["t1".into(), "d9".into()]);
        if let GNode::Group { active, .. } = &mut left { *active = Some("d9".into()) }
        GNode::Split { split: Dir::Row, ratio: 0.6, a: Box::new(left), b: Box::new(group_leaf("g2", vec!["t2".into()])) }
    }

    #[test]
    fn group_remote_spaces_keep_the_old_ui() {
        assert!(is_local_space("s1", None));
        assert!(is_local_space("s1", Some("local")));
        assert!(is_local_space("s1", Some("")));
        assert!(!is_local_space("box:s1", None));
        assert!(!is_local_space("s1", Some("box")));
    }

    #[test]
    fn group_shown_tab_is_the_active_one_or_the_first() {
        let tabs = vec!["t1".to_string(), "t2".to_string()];
        assert_eq!(shown_tab(&tabs, Some("t2")), Some("t2"));
        assert_eq!(shown_tab(&tabs, Some("gone")), Some("t1"));
        assert_eq!(shown_tab(&tabs, None), Some("t1"));
        assert_eq!(shown_tab(&[], None), None);
    }

    #[test]
    fn group_visible_tabs_are_the_shown_terminal_tabs() {
        let tree = two_groups();
        assert_eq!(visible_tabs(&tree, |t| t.starts_with('t')), vec!["t2"]); // g1 shows the doc d9
        assert_eq!(visible_tabs(&tree, |_| true), vec!["d9", "t2"]);
        let one = group_leaf("g1", vec!["t1".into(), "t2".into()]);
        assert_eq!(visible_tabs(&one, |_| true), vec!["t1"]);
    }
}
