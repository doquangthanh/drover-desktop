//! Moving between the tabs of all groups (behind `[desktop_ui] tab_groups`): next / previous across groups in tree
//! order (all kinds, or the same kind), and Ctrl+Tab to the previous recent tab. The order is the core's
//! `SpaceLayout::step`; the daemon is told with `layout.focus` (terminal tabs go through `select_tab`, which sends it).
//! The recent list is per space, lives in this window only and is not saved.

use std::collections::HashMap;

use drover_core::group_tree::SpaceLayout;
use serde_json::json;

use crate::group_focus::leaves;
use crate::picker::Cmd;
use crate::workspace_app::DroverApp;

/// Most recent tabs kept per space.
pub const MRU_CAP: usize = 20;

/// The tabs of one space, the one in front first.
#[derive(Default, Debug, PartialEq)]
pub struct Mru(Vec<String>);

impl Mru {
    pub fn push(&mut self, item: &str) {
        self.0.retain(|i| i != item);
        self.0.insert(0, item.to_string());
        self.0.truncate(MRU_CAP);
    }

    /// The most recent tab other than `current` that `alive` still knows.
    pub fn previous(&self, current: &str, alive: impl Fn(&str) -> bool) -> Option<String> {
        self.0.iter().find(|i| *i != current && alive(i)).cloned()
    }

    pub fn front(&self) -> Option<&str> { self.0.first().map(String::as_str) }
}

/// Window state of this file: one recent list per space, and the hover card (tab_hover_card.rs).
#[derive(Default)]
pub struct Nav {
    pub mru: HashMap<String, Mru>,
    pub hover: crate::tab_hover_card::Hover,
    /// Quick open: the text the files below were asked for, and the ranked paths.
    pub quick_files: (String, Vec<String>),
}

/// The tab in front: the shown tab of the focused group.
pub fn current_item(layout: &SpaceLayout) -> Option<String> {
    leaves(&layout.root).into_iter().find(|(g, _, _)| *g == layout.focused).and_then(|(_, _, shown)| shown).map(String::from)
}

/// Where a step from `from` lands (the layout itself is not changed).
pub fn step_target(layout: &SpaceLayout, from: &str, delta: i32, same_kind: bool) -> Option<String> {
    layout.clone().step(from, delta, same_kind)
}

/// Default chords of the new commands. `primary` is Ctrl (Linux, Windows) or Ctrl / Cmd (macOS).
/// These are taken from terminal programs, so they only apply when tab groups are on.
pub fn default_cmd(primary: bool, alt: bool, shift: bool, key: &str) -> Option<Cmd> {
    if !primary { return None }
    match (shift, alt, key) {
        (true, false, "]" | "}") => Some(Cmd::NextTabAll),
        (true, false, "[" | "{") => Some(Cmd::PrevTabAll),
        (false, true, "]") => Some(Cmd::NextTabSame),
        (false, true, "[") => Some(Cmd::PrevTabSame),
        (false, false, "tab") => Some(Cmd::RecentTab),
        _ => None,
    }
}

/// Called every tick: remember the tab in front of the shown space.
pub fn observe(app: &mut DroverApp) {
    if !app.groups_on() { return }
    let Some(space) = app.space.clone() else { return };
    let Some(cur) = app.store.space_layout(&space).and_then(current_item) else { return };
    let mru = app.nav.mru.entry(space).or_default();
    if mru.front() != Some(cur.as_str()) { mru.push(&cur) }
}

impl DroverApp {
    /// Next / previous tab over all groups (`same_kind`: only tabs of the front tab's kind).
    pub fn step_group_tab(&mut self, delta: i32, same_kind: bool, cx: &mut gpui::Context<Self>) {
        let Some(space) = self.space.clone() else { return };
        let Some(layout) = self.store.space_layout(&space) else { return };
        let Some(to) = current_item(layout).and_then(|from| step_target(layout, &from, delta, same_kind)) else { return };
        self.focus_item(&space, &to, cx);
    }

    /// Ctrl+Tab: the tab that was in front before this one.
    pub fn recent_tab(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(space) = self.space.clone() else { return };
        let Some(layout) = self.store.space_layout(&space) else { return };
        let Some(cur) = current_item(layout) else { return };
        let alive = layout.all_items_in_order();
        let Some(to) = self.nav.mru.get(&space).and_then(|m| m.previous(&cur, |i| alive.iter().any(|a| a == i))) else { return };
        self.focus_item(&space, &to, cx);
    }

    /// Bring `item` to the front: a terminal tab is selected, a doc tab gets `layout.focus`.
    fn focus_item(&mut self, space: &str, item: &str, cx: &mut gpui::Context<Self>) {
        if self.store.tab(item).is_some() {
            return self.select_tab(item.to_string(), cx);
        }
        let group = self.store.space_layout(space).and_then(|l| leaves(&l.root).into_iter().find(|(_, t, _)| t.iter().any(|i| i == item)).map(|(g, _, _)| g.to_string()));
        if let Some(group) = group {
            self.layout_rpc("layout.focus", json!({"space": space, "group": group, "item": item}));
        }
    }

    /// The focused group has no tab (a new split, or its last tab was closed).
    pub fn focused_group_empty(&self) -> bool {
        self.groups_on() && self.space.as_deref().and_then(|s| self.store.space_layout(s)).is_some_and(|l| current_item(l).is_none())
    }
}

#[cfg(test)]
#[path = "tab_nav_tests.rs"]
mod tests;
