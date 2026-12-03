//! "/" in an empty group (behind `[desktop_ui] tab_groups`): a picker of the space's agents, "New terminal", then the
//! space's files (`files.find`, ranked by the daemon). Enter on an agent moves its tab into the group (`layout.move`),
//! on a file opens it there (`layout.open` kind file), on "New terminal" makes a shell tab there.

use serde_json::json;

use crate::palette_search::fold;
use crate::picker::Kind;
use crate::workspace_app::DroverApp;

/// An agent of the space that can be moved: its tab and what to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub tab: String,
    pub name: String,
    pub kind: String,
    pub detail: String,
}

/// What Enter does on a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Agent(String),
    NewTerminal,
    File(String),
    /// Open this address as a browser tab (see `browser_tab`).
    Url(String),
}

/// Rows in order: "Open <url>" when the text is clearly an address, agents that match, "New terminal" (when it matches), then the files as the daemon ranked them.
/// Each row: what Enter does, label, detail.
pub fn rows(agents: &[Agent], files: &[String], query: &str) -> Vec<(Item, String, String)> {
    let q = fold(query.trim());
    let has = |hay: &str| q.is_empty() || fold(hay).contains(&q);
    let mut out: Vec<(Item, String, String)> = crate::browser_tab::url_from_query(query).into_iter()
        .map(|u| (Item::Url(u.clone()), format!("Open {u}"), "browser tab".to_string())).collect();
    out.extend(agents.iter().filter(|a| has(&format!("{} {} {}", a.name, a.kind, a.detail)))
        .map(|a| (Item::Agent(a.tab.clone()), a.name.clone(), format!("{} · {}", a.kind, a.detail))));
    if has("new terminal") { out.push((Item::NewTerminal, "New terminal".into(), "shell in this group".into())) }
    out.extend(files.iter().map(|f| {
        let (dir, name) = f.rsplit_once('/').unwrap_or(("", f));
        (Item::File(f.clone()), name.to_string(), if dir.is_empty() { "file".to_string() } else { dir.to_string() })
    }));
    out
}

impl DroverApp {
    /// Agents of the shown space that are not already in `group`: one row per tab (its most urgent non-shell pane).
    pub fn quick_agents(&self, group: &str) -> Vec<Agent> {
        let Some(space) = self.space.as_deref() else { return vec![] };
        let here: Vec<&String> = self.store.space_layout(space).map(|l| crate::group_focus::leaves(&l.root).into_iter()
            .filter(|(g, _, _)| *g == group).flat_map(|(_, t, _)| t.iter()).collect()).unwrap_or_default();
        let mut out: Vec<Agent> = vec![];
        for p in self.store.panes.iter().filter(|p| p.space_id == space && p.kind != "shell" && !here.contains(&&p.tab_id)) {
            if out.iter().any(|a| a.tab == p.tab_id) { continue }
            out.push(Agent { tab: p.tab_id.clone(), name: p.name.clone(), kind: p.kind.clone(), detail: crate::widgets::short_path(&p.cwd) });
        }
        out
    }

    /// "/" or the command: open the picker for the focused group.
    pub fn open_quick_open(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) {
        let Some(group) = self.space.as_deref().and_then(|s| self.store.space_layout(s)).map(|l| l.focused.clone()) else { return };
        self.nav.quick_files = Default::default();
        self.open_picker_with(Kind::QuickOpen, ("Open an agent, file or URL in this group…", String::new()), Some(group), window, cx);
        self.quick_fetch(String::new());
    }

    /// Ask for the files that match `query`; a late answer for an older text is dropped.
    pub fn quick_fetch(&mut self, query: String) {
        let Some(space) = self.space.clone() else { return };
        self.rpc_reply("files.find", json!({"space": space, "query": query.trim(), "limit": 30}), move |app, r| {
            if app.picker.as_ref().is_none_or(|p| p.kind != Kind::QuickOpen || p.query != query) { return }
            let files = r.ok().and_then(|v| v["files"].as_array().cloned()).unwrap_or_default();
            app.nav.quick_files = (query.clone(), files.iter().filter_map(|f| f.as_str().map(String::from)).collect());
        });
    }

    /// Enter on a row; `group` is the group the picker was opened for.
    pub fn quick_open_run(&mut self, item: Item, group: &str, cx: &mut gpui::Context<Self>) {
        let Some(space) = self.space.clone() else { return };
        match item {
            Item::Agent(tab) => {
                self.layout_rpc("layout.move", json!({"space": space, "item": tab, "group": group}));
                self.select_tab(tab, cx);
            }
            Item::NewTerminal => self.new_tab_in_group(group),
            Item::Url(url) => self.open_browser_tab(&url, group),
            Item::File(path) => {
                if !crate::doc_tabs::safe_rel(&path) { return }
                let mut params = crate::doc_tabs::open_params(&space, "file", &path, "", false);
                params["group"] = json!(group);
                self.rpc_reply("layout.open", params, |app, r| if let Err(e) = r { app.toasts.error(e) });
            }
        }
    }
}

#[cfg(test)]
#[path = "quick_open_tests.rs"]
mod tests;
