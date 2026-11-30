//! What the daemon sends for orchestration (`orch` in the state and in `orch` events), read once into plain structs.

use std::collections::BTreeMap;

use serde_json::Value;

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}
fn opt(v: &Value, k: &str) -> Option<String> {
    v[k].as_str().filter(|x| !x.is_empty()).map(String::from)
}
fn list(v: &Value, k: &str) -> Vec<String> {
    v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub id: String,
    pub objective: String,
    /// active | done | cancelled
    pub status: String,
    pub coordinator: Option<String>,
    pub created_at: f64,
    pub counts: BTreeMap<String, u32>,
    pub unread: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub run: String,
    pub title: String,
    pub spec: String,
    pub deps: Vec<String>,
    /// pending | ready | dispatched | completed | failed | blocked
    pub status: String,
    pub outcome: Option<String>,
    pub summary: String,
    pub reason: Option<String>,
    pub attempts: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dispatch {
    pub id: String,
    pub task: String,
    pub run: String,
    pub attempt: u32,
    pub pane: Option<String>,
    pub worktree: Option<String>,
    pub agent: String,
    pub model: Option<String>,
    /// active | succeeded | failed | stopped | abandoned
    pub status: String,
    pub keep_open: bool,
    pub released: bool,
    pub started_at: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    pub id: String,
    pub run: String,
    pub task: String,
    pub question: String,
    pub options: Vec<String>,
    pub resolution: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub body: String,
    pub task_id: Option<String>,
    pub outcome: Option<String>,
    pub files: Vec<String>,
    pub options: Vec<String>,
    pub resolution: Option<String>,
    pub at: f64,
    pub handled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snap {
    pub runs: Vec<Run>,
    pub tasks: Vec<Task>,
    pub dispatches: Vec<Dispatch>,
    pub gates: Vec<Gate>,
    pub current_run: Option<String>,
}

impl Snap {
    pub fn from_json(v: &Value) -> Snap {
        let each = |k: &str| v[k].as_array().map(Vec::as_slice).unwrap_or(&[]).to_vec();
        Snap {
            runs: each("runs").iter().map(|r| Run {
                id: s(r, "id"), objective: s(r, "objective"), status: s(r, "status"), coordinator: opt(r, "coordinator"),
                created_at: r["created_at"].as_f64().unwrap_or(0.0), unread: r["unread"].as_u64().unwrap_or(0) as usize,
                counts: r["counts"].as_object().map(|o| o.iter().filter_map(|(k, n)| Some((k.clone(), n.as_u64()? as u32))).collect()).unwrap_or_default(),
            }).collect(),
            tasks: each("tasks").iter().map(|t| Task {
                id: s(t, "id"), run: s(t, "run"), title: s(t, "title"), spec: s(t, "spec"), deps: list(t, "deps"), status: s(t, "status"),
                outcome: opt(&t["result"], "outcome"), summary: s(&t["result"], "summary"), reason: opt(&t["result"], "reason"),
                attempts: t["attempts"].as_u64().unwrap_or(0) as u32,
            }).collect(),
            dispatches: each("dispatches").iter().map(|d| Dispatch {
                id: s(d, "id"), task: s(d, "task"), run: s(d, "run"), attempt: d["attempt"].as_u64().unwrap_or(0) as u32, pane: opt(d, "pane"),
                worktree: opt(d, "worktree"), agent: s(d, "agent"), model: opt(d, "model"), status: s(d, "status"),
                keep_open: d["keep_open"] == true, released: d["released"] == true, started_at: d["started_at"].as_f64().unwrap_or(0.0),
            }).collect(),
            gates: each("gates").iter().map(|g| Gate {
                id: s(g, "id"), run: s(g, "run"), task: s(g, "task"), question: s(g, "question"), options: list(g, "options"), resolution: opt(g, "resolution"),
            }).collect(),
            current_run: opt(v, "current_run"),
        }
    }
}

impl Message {
    pub fn from_json(m: &Value) -> Message {
        Message {
            id: s(m, "id"), kind: s(m, "kind"), subject: s(m, "subject"), body: s(m, "body"), task_id: opt(m, "task_id"), outcome: opt(m, "outcome"),
            files: list(m, "files"), options: list(m, "options"), resolution: opt(m, "resolution"), at: m["at"].as_f64().unwrap_or(0.0), handled: m["handled"] == true,
        }
    }
}
