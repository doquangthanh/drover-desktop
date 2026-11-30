//! Runs (experimental): one goal split into tasks that supervised worker agents do, with the mail between them.
//! The daemon owns the state (`orch.*` RPCs, `orch` events); this module keeps a copy for drawing and sends the clicks.
//! Mirrors the web view (`drover-web/frontend/src/orchestration/`), except the task graph (the table lists each task's dependencies).

pub mod actions;
pub mod logic;
pub mod new_run;
pub mod types;
pub mod view;
mod view_task;

use std::time::Instant;

use gpui::Entity;
use serde_json::Value;

use crate::views::text_input::TextInput;
use crate::workspace_app::DroverApp;
use logic::States;
use types::{Message, Snap};

/// The "New run" dialog while it is open.
pub struct NewRun {
    pub objective: Entity<TextInput>,
    pub repo: Entity<TextInput>,
    /// Indexes into `new_run::AGENTS` and `new_run::PLACES`.
    pub agent: usize,
    pub worker: usize,
    pub place: usize,
    pub busy: bool,
}

#[derive(Default)]
pub struct OrchState {
    /// The daemon sends `orch` at all (an older one does not).
    pub supported: Option<bool>,
    pub enabled: bool,
    pub snap: Snap,
    pub run: Option<String>,
    pub task: Option<String>,
    /// The coordinator's mail for the shown run: (key it was asked for, messages).
    pub mail: Option<(String, Vec<Message>)>,
    pub mail_key: String,
    pub turning_on: bool,
    pub probed: Option<Instant>,
    pub menu: bool,
    pub stop_ask: bool,
    pub forget_ask: bool,
    /// Text of a worker's pane or a preamble shown under the task: (title, text).
    pub output: Option<(String, String)>,
    pub dialog: Option<NewRun>,
}

impl OrchState {
    /// Follow one daemon event; true when something the view shows changed.
    pub fn apply_event(&mut self, name: &str, data: &Value) -> bool {
        match name {
            "state" | "resync" => {
                self.supported = Some(data.get("orch").is_some());
                self.enabled = data["orchestration"]["enabled"] == true;
                if let Some(o) = data.get("orch") {
                    self.snap = Snap::from_json(o);
                }
                true
            }
            "orch" => {
                self.snap = Snap::from_json(data);
                true
            }
            _ => false,
        }
    }
}

/// Pane id -> state of every pane the window knows.
pub fn pane_states(app: &DroverApp) -> States {
    app.store.panes.iter().map(|p| (p.id.clone(), p.state.clone())).collect()
}

/// How many things wait for the user (for the sidebar badge); 0 while the feature is off.
pub fn needs_count(app: &DroverApp) -> usize {
    if app.orch.enabled { logic::total_needs_you(&app.orch.snap, &pane_states(app)) } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_state_event_tells_whether_the_daemon_has_runs_and_whether_they_are_on() {
        let mut s = OrchState::default();
        assert_eq!((s.supported, s.enabled), (None, false));
        assert!(s.apply_event("state", &json!({"orchestration": {"enabled": true}, "orch": {"runs": [{"id": "r1", "objective": "go", "status": "active"}]}})));
        assert_eq!((s.supported, s.enabled, s.snap.runs.len()), (Some(true), true, 1));
        s.apply_event("resync", &json!({"orchestration": {"enabled": false}, "orch": {"runs": []}}));
        assert_eq!((s.enabled, s.snap.runs.len()), (false, 0));
        s.apply_event("state", &json!({"orchestration": {"max_panes": 0}}));
        assert_eq!(s.supported, Some(false)); // an older daemon sends no `orch`
    }

    #[test]
    fn an_orch_event_replaces_the_snapshot_and_other_events_are_ignored() {
        let mut s = OrchState::default();
        assert!(s.apply_event("orch", &json!({"current_run": "r2", "runs": [{"id": "r2", "objective": "x", "status": "active"}]})));
        assert_eq!(s.snap.current_run.as_deref(), Some("r2"));
        assert!(!s.apply_event("chat", &json!({})));
        assert!(!s.apply_event("pane", &json!({})));
        assert_eq!(s.snap.runs.len(), 1);
    }

    #[test]
    fn the_new_run_choices_are_the_ones_the_daemon_accepts() {
        assert_eq!(new_run::AGENTS, ["claude", "codex"]);
        assert_eq!(new_run::PLACES.map(|p| p.0), ["new-child", "current"]);
    }
}
