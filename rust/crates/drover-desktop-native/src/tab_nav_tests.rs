use std::collections::BTreeMap;

use drover_core::group_tree::{GNode, Item, SpaceLayout, group_leaf};
use drover_core::layout_tree::Dir;
use serde_json::Map;

use super::*;

/// g1 [t1, d1 (diff), t2] | g2 [t3, f1 (file)]; focus g1, d1 active.
fn layout() -> SpaceLayout {
    let mut g1 = group_leaf("g1", vec!["t1".into(), "d1".into(), "t2".into()]);
    if let GNode::Group { active, .. } = &mut g1 { *active = Some("d1".into()) }
    let item = |kind: &str| Item { kind: kind.into(), title: String::new(), props: Map::new() };
    SpaceLayout {
        v: 1,
        root: GNode::Split { split: Dir::Row, ratio: 0.5, a: Box::new(g1), b: Box::new(group_leaf("g2", vec!["t3".into(), "f1".into()])) },
        focused: "g1".into(),
        items: BTreeMap::from([("d1".into(), item("diff")), ("f1".into(), item("file"))]),
    }
}

#[test]
fn tab_nav_mru_puts_the_newest_first_and_skips_the_current() {
    let mut m = Mru::default();
    for i in ["a", "b", "c"] { m.push(i) }
    assert_eq!(m.previous("c", |_| true).as_deref(), Some("b"));
    m.push("a");
    assert_eq!(m.front(), Some("a"));
    assert_eq!(m.previous("a", |_| true).as_deref(), Some("c"));
    // Ctrl+Tab twice goes back and forth.
    m.push("c");
    assert_eq!(m.previous("c", |_| true).as_deref(), Some("a"));
}

#[test]
fn tab_nav_mru_skips_closed_tabs_and_has_no_duplicates() {
    let mut m = Mru::default();
    for i in ["a", "b", "b", "c"] { m.push(i) }
    assert_eq!(m, Mru(vec!["c".into(), "b".into(), "a".into()]));
    assert_eq!(m.previous("c", |i| i != "b").as_deref(), Some("a"));
    assert_eq!(m.previous("c", |_| false), None);
    assert_eq!(Mru::default().previous("x", |_| true), None);
}

#[test]
fn tab_nav_mru_is_capped() {
    let mut m = Mru::default();
    for n in 0..30 { m.push(&format!("t{n}")) }
    assert_eq!(m.0.len(), MRU_CAP);
    assert_eq!(m.front(), Some("t29"));
    assert_eq!(m.0.last().map(String::as_str), Some("t10"));
}

#[test]
fn tab_nav_current_item_is_the_shown_tab_of_the_focused_group() {
    let mut l = layout();
    assert_eq!(current_item(&l).as_deref(), Some("d1"));
    l.focused = "g2".into();
    assert_eq!(current_item(&l).as_deref(), Some("t3"));
    l.focused = "gone".into();
    assert_eq!(current_item(&l), None);
}

#[test]
fn tab_nav_step_all_kinds_follows_tree_order_across_groups() {
    let l = layout();
    assert_eq!(step_target(&l, "d1", 1, false).as_deref(), Some("t2"));
    assert_eq!(step_target(&l, "t2", 1, false).as_deref(), Some("t3"));
    assert_eq!(step_target(&l, "f1", 1, false).as_deref(), Some("t1")); // wraps
    assert_eq!(step_target(&l, "t1", -1, false).as_deref(), Some("f1"));
}

#[test]
fn tab_nav_step_same_kind_skips_other_kinds() {
    let l = layout();
    assert_eq!(step_target(&l, "t1", 1, true).as_deref(), Some("t2"));
    assert_eq!(step_target(&l, "t2", 1, true).as_deref(), Some("t3"));
    assert_eq!(step_target(&l, "t3", 1, true).as_deref(), Some("t1"));
    assert_eq!(step_target(&l, "d1", 1, true), None); // the only diff
    assert_eq!(step_target(&l, "gone", 1, false), None);
}

#[test]
fn tab_nav_step_does_not_change_the_layout_it_is_given() {
    let l = layout();
    let _ = step_target(&l, "d1", 1, false);
    assert_eq!(l, layout());
}

#[test]
fn tab_nav_default_chords() {
    assert_eq!(default_cmd(true, false, true, "]"), Some(Cmd::NextTabAll));
    assert_eq!(default_cmd(true, false, true, "}"), Some(Cmd::NextTabAll));
    assert_eq!(default_cmd(true, false, true, "["), Some(Cmd::PrevTabAll));
    assert_eq!(default_cmd(true, true, false, "]"), Some(Cmd::NextTabSame));
    assert_eq!(default_cmd(true, true, false, "["), Some(Cmd::PrevTabSame));
    assert_eq!(default_cmd(true, false, false, "tab"), Some(Cmd::RecentTab));
    // Not ours: no primary key, Ctrl+Shift+Tab (stays "previous tab"), plain keys.
    assert_eq!(default_cmd(false, false, true, "]"), None);
    assert_eq!(default_cmd(true, false, true, "tab"), None);
    assert_eq!(default_cmd(true, false, false, "]"), None);
}
