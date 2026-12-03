use drover_core::group_tree::{GNode, group_leaf};
use drover_core::layout_tree::Dir;
use serde_json::{Map, Value, json};

use super::*;

fn props(v: Value) -> Map<String, Value> { v.as_object().cloned().unwrap() }

#[test]
fn doc_tabs_unsafe_paths_are_refused() {
    for bad in ["", "/etc/passwd", "\\win", "C:x", "../x", "a/../../x", "a\\..\\x"] {
        assert!(!safe_rel(bad), "{bad}");
    }
    assert!(safe_rel("src/main.rs"));
    assert!(safe_rel("a..b/c"));
}

#[test]
fn doc_tabs_file_props_map_to_files_read() {
    let plan = fetch_plan("file", &props(json!({"path": "src/a.rs"})), "s1", "/w").unwrap();
    assert_eq!(plan, ("files.read", json!({"space": "s1", "path": "src/a.rs"})));
}

#[test]
fn doc_tabs_diff_props_map_to_worktree_diff_in_the_space_folder() {
    let plan = fetch_plan("diff", &props(json!({"path": "a.rs", "base": "main"})), "s1", "/w").unwrap();
    assert_eq!(plan, ("worktree.diff", json!({"path": "/w", "base": "main", "file": "a.rs"})));
    let plan = fetch_plan("diff", &props(json!({"path": "a.rs"})), "s1", "/w").unwrap();
    assert_eq!(plan.1["base"], "HEAD");
}

#[test]
fn doc_tabs_no_plan_for_bad_path_or_other_kinds() {
    assert!(fetch_plan("file", &props(json!({"path": "../x"})), "s1", "/w").is_none());
    assert!(fetch_plan("file", &props(json!({})), "s1", "/w").is_none());
    assert!(fetch_plan("browser", &props(json!({"path": "a", "url": "https://x"})), "s1", "/w").is_none());
    assert!(fetch_plan("pr", &props(json!({"path": "a"})), "s1", "/w").is_none());
}

#[test]
fn doc_tabs_key_changes_with_path_base_or_dirty_count() {
    let p = props(json!({"path": "a.rs", "base": "main"}));
    let k = fetch_key("diff", &p, 1);
    assert_eq!(k, fetch_key("diff", &p, 1));
    assert_ne!(k, fetch_key("diff", &p, 2));
    assert_ne!(k, fetch_key("diff", &props(json!({"path": "b.rs", "base": "main"})), 1));
    assert_ne!(k, fetch_key("diff", &props(json!({"path": "a.rs", "base": "dev"})), 1));
}

#[test]
fn doc_tabs_file_reply_becomes_text_note_or_error() {
    let text = file_state(Ok(json!({"binary": false, "size": 3, "text": "a\n\tb", "mtime_us": 0})));
    assert!(matches!(&text, DocState::Text(l) if l.as_slice() == ["a", "    b"]));
    assert!(matches!(file_state(Ok(json!({"binary": true, "size": 9, "mtime_us": 0}))), DocState::Note(n) if n.contains("9 bytes")));
    assert!(matches!(file_state(Ok(json!({"error": "gone", "binary": false, "size": 0, "mtime_us": 0}))), DocState::Error(e) if e == "gone"));
    assert!(matches!(file_state(Ok(json!({"binary": false, "size": 0, "mtime_us": 0}))), DocState::Note(_)));
    assert!(matches!(file_state(Err("boom".into())), DocState::Error(e) if e == "boom"));
}

#[test]
fn doc_tabs_diff_reply_is_parsed_into_rows() {
    let diff = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\n";
    assert!(matches!(diff_state(Ok(json!({"diff": diff}))), DocState::Diff(r) if !r.is_empty()));
    assert!(matches!(diff_state(Ok(json!({"diff": ""}))), DocState::Diff(r) if r.is_empty()));
    assert!(matches!(diff_state(Err("no repo".into())), DocState::Error(_)));
}

#[test]
fn doc_tabs_only_shown_non_terminal_tabs_are_docs() {
    let mut left = group_leaf("g1", vec!["t1".into(), "d9".into()]);
    if let GNode::Group { active, .. } = &mut left { *active = Some("d9".into()) }
    let tree = GNode::Split { split: Dir::Row, ratio: 0.5, a: Box::new(left), b: Box::new(group_leaf("g2", vec!["t2".into(), "d3".into()])) };
    assert_eq!(shown_docs(&tree, |t| t.starts_with('t')), vec!["d9"]); // g2 shows terminal t2, d3 is hidden
}

#[test]
fn doc_tabs_open_params_for_diff_and_file() {
    let p = open_params("s1", "diff", "src/a.rs", "", true);
    assert_eq!(p["props"], json!({"path": "src/a.rs", "base": "HEAD"}));
    assert_eq!(p["split"], "right");
    assert_eq!(p["title"], "a.rs (diff)");
    let p = open_params("s1", "file", "src/a.rs", "main", false);
    assert_eq!(p["props"], json!({"path": "src/a.rs"}));
    assert!(p.get("split").is_none());
    assert_eq!(p["title"], "a.rs");
}

#[test]
fn doc_tabs_cache_invalidate_forgets_the_tab() {
    let mut c = DocCache::default();
    c.entries.insert("d1".into(), Entry { key: "k".into(), state: DocState::Loading });
    assert!(c.state("d1").is_some());
    c.invalidate("d1");
    assert!(c.state("d1").is_none());
}
