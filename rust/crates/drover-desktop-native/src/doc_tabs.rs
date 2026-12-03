//! Diff and file tabs of a group (behind `[desktop_ui] tab_groups`): what a doc tab shows is fetched with the
//! existing RPCs (`worktree.diff`, `files.read`) and cached per tab id. A tab is read again when its props or the
//! space's dirty count change, or on its Refresh button; the cache of a closed tab is dropped. Read-only.

use std::collections::HashMap;
use std::sync::Arc;

use drover_core::group_tree::GNode;
use drover_proto::changes::{self, DiffRow};
use drover_proto::files::FileContent;
use serde_json::{Map, Value, json};

use crate::group_focus::leaves;
use crate::workspace_app::DroverApp;

#[derive(Clone)]
pub enum DocState {
    Loading,
    Diff(Arc<Vec<DiffRow>>),
    Text(Arc<Vec<String>>),
    /// Nothing to draw, said in words (binary file, no text).
    Note(String),
    Error(String),
}

struct Entry {
    key: String,
    state: DocState,
}

#[derive(Default)]
pub struct DocCache {
    entries: HashMap<String, Entry>,
}

impl DocCache {
    pub fn state(&self, id: &str) -> Option<&DocState> { self.entries.get(id).map(|e| &e.state) }
    /// The Refresh button: forget the tab, the next tick reads it again.
    pub fn invalidate(&mut self, id: &str) { self.entries.remove(id); }
}

fn prop<'a>(props: &'a Map<String, Value>, key: &str) -> &'a str { props.get(key).and_then(Value::as_str).unwrap_or("") }

/// A path inside the space: relative, no drive, no `..` (the daemon checks the same; this keeps a bad tab from asking).
pub fn safe_rel(path: &str) -> bool {
    !path.is_empty() && !path.starts_with(['/', '\\']) && !path.contains(':') && !path.split(['/', '\\']).any(|c| c == "..")
}

/// The RPC that fills a tab: `files.read` for a file, `worktree.diff` (in the space's folder) for a diff.
/// None when the kind has no body or the path is not safe.
pub fn fetch_plan(kind: &str, props: &Map<String, Value>, space: &str, cwd: &str) -> Option<(&'static str, Value)> {
    let path = prop(props, "path");
    if !safe_rel(path) { return None }
    match kind {
        "file" => Some(("files.read", json!({"space": space, "path": path}))),
        "diff" => {
            let base = Some(prop(props, "base")).filter(|b| !b.is_empty()).unwrap_or("HEAD");
            Some(("worktree.diff", json!({"path": cwd, "base": base, "file": path})))
        }
        _ => None,
    }
}

/// A tab is fetched again when this changes.
pub fn fetch_key(kind: &str, props: &Map<String, Value>, dirty: i64) -> String {
    format!("{kind}|{}|{}|{dirty}", prop(props, "path"), prop(props, "base"))
}

pub fn lines_of(text: &str) -> Vec<String> { text.split('\n').map(|l| l.replace('\t', "    ")).collect() }

pub fn file_state(reply: Result<Value, String>) -> DocState {
    match reply.and_then(|v| serde_json::from_value::<FileContent>(v).map_err(|e| e.to_string())) {
        Err(e) => DocState::Error(e),
        Ok(FileContent { error: Some(e), .. }) => DocState::Error(e),
        Ok(FileContent { binary: true, size, .. }) => DocState::Note(format!("Binary file ({size} bytes): not shown.")),
        Ok(FileContent { text: Some(t), .. }) => DocState::Text(Arc::new(lines_of(&t))),
        Ok(_) => DocState::Note("This file has no text to show.".into()),
    }
}

pub fn diff_state(reply: Result<Value, String>) -> DocState {
    match reply {
        Ok(v) => DocState::Diff(Arc::new(changes::parse_diff(v["diff"].as_str().unwrap_or("")))),
        Err(e) => DocState::Error(e),
    }
}

/// The tabs on screen that are docs (each group's shown tab, when it is not a terminal tab).
pub fn shown_docs<'a>(root: &'a GNode, is_terminal: impl Fn(&str) -> bool) -> Vec<&'a str> {
    leaves(root).into_iter().filter_map(|(_, _, shown)| shown).filter(|t| !is_terminal(t)).collect()
}

/// `layout.open` params: a diff or a file of the space in the focused group, or in a new group to its right.
pub fn open_params(space: &str, kind: &str, path: &str, base: &str, split: bool) -> Value {
    let name = path.rsplit('/').next().unwrap_or(path);
    let mut props = json!({"path": path});
    if kind == "diff" {
        props["base"] = json!(if base.is_empty() { "HEAD" } else { base });
    }
    let title = if kind == "diff" { format!("{name} (diff)") } else { name.to_string() };
    let mut p = json!({"space": space, "kind": kind, "props": props, "title": title});
    if split {
        p["split"] = json!("right");
    }
    p
}

/// Called from the app's drain loop: start the reads the shown doc tabs need, drop the cache of closed ones.
pub fn tick(app: &mut DroverApp) -> bool {
    if !app.groups_on() { return false }
    let Some(space) = app.space.clone() else { return false };
    let Some((cwd, dirty)) = app.store.spaces.iter().find(|s| s.id == space).map(|s| (s.cwd.clone(), s.dirty.unwrap_or(0))) else { return false };
    let Some(layout) = app.store.space_layout(&space) else { return false };
    let mut jobs = vec![];
    for id in shown_docs(&layout.root, |t| app.store.tab(t).is_some()) {
        let Some(item) = layout.items.get(id).filter(|i| matches!(i.kind.as_str(), "diff" | "file")) else { continue };
        let key = fetch_key(&item.kind, &item.props, dirty);
        if app.doc_cache.entries.get(id).is_some_and(|e| e.key == key) { continue }
        jobs.push((id.to_string(), item.kind.clone(), key, fetch_plan(&item.kind, &item.props, &space, &cwd)));
    }
    let live: Vec<String> = layout.items.keys().cloned().collect();
    app.doc_cache.entries.retain(|id, _| live.contains(id));
    let started = !jobs.is_empty();
    for (id, kind, key, plan) in jobs {
        // The old content stays on screen while the new one is read.
        let state = app.doc_cache.entries.remove(&id).map_or(DocState::Loading, |e| e.state);
        let Some((method, params)) = plan else {
            let msg = "This tab has no valid path inside the space.".to_string();
            app.doc_cache.entries.insert(id, Entry { key, state: DocState::Error(msg) });
            continue;
        };
        app.doc_cache.entries.insert(id.clone(), Entry { key: key.clone(), state });
        app.rpc_reply(method, params, move |app, r| {
            if let Some(e) = app.doc_cache.entries.get_mut(&id).filter(|e| e.key == key) {
                e.state = if kind == "file" { file_state(r) } else { diff_state(r) };
            }
        });
    }
    started
}

impl DroverApp {
    /// Open a diff or file tab (`path` relative to the space) in the focused group, or in a new group to its right.
    pub fn open_doc(&mut self, kind: &str, path: &str, base: &str, split: bool) {
        let Some(space) = self.space.clone().filter(|_| safe_rel(path)) else { return };
        self.rpc_reply("layout.open", open_params(&space, kind, path, base, split), |app, r| {
            if let Err(e) = r { app.toasts.error(e) }
        });
    }
}

#[cfg(test)]
#[path = "doc_tabs_tests.rs"]
mod tests;
