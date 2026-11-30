//! What the clicks of the Runs view do: one RPC each (errors show as toasts), plus the per-render refresh.

use std::time::{Duration, Instant};

use gpui::{AppContext, Context, Focusable, Window};
use serde_json::{Value, json};

use super::logic::{set_toml_bool, sort_runs};
use super::types::{Message, Snap};
use super::{NewRun, pane_states};
use crate::views::View;
use crate::views::text_input::{InputEvent, TextInput};
use crate::workspace_app::DroverApp;

const POLL: Duration = Duration::from_millis(1200);

impl DroverApp {
    /// The run shown: the picked one, else the first of the sorted list.
    pub fn orch_run_id(&self) -> Option<String> {
        let snap = &self.orch.snap;
        self.orch.run.clone().filter(|id| snap.runs.iter().any(|r| &r.id == id))
            .or_else(|| sort_runs(snap, &pane_states(self)).first().map(|r| r.id.clone()))
    }

    /// Called on every render while the Runs view is shown: wait for the setting to take effect, and fetch the mail of the shown run.
    pub fn orch_refresh(&mut self) {
        if !self.orch.enabled {
            if self.orch.turning_on && self.orch.probed.is_none_or(|t| t.elapsed() > POLL) {
                self.orch.probed = Some(Instant::now());
                self.rpc_reply("orch.state", json!({}), |app, r| if let Ok(v) = r {
                    app.orch.snap = Snap::from_json(&v);
                    (app.orch.enabled, app.orch.turning_on) = (true, false);
                });
            }
            return;
        }
        let Some(run) = self.orch_run_id() else { return };
        let Some(r) = self.orch.snap.runs.iter().find(|r| r.id == run) else { return };
        let key = format!("{run}|{}|{:?}", r.unread, r.counts);
        if key != self.orch.mail_key {
            self.orch.mail_key = key.clone();
            self.rpc_reply("orch.check", json!({"run": run, "mode": "all"}), move |app, r| {
                if app.orch.mail_key != key { return }
                if let Ok(v) = r {
                    let msgs = v["messages"].as_array().map(|a| a.iter().map(Message::from_json).collect()).unwrap_or_default();
                    app.orch.mail = Some((key, msgs));
                }
            });
        }
    }

    /// Set `orchestration.enabled = true` in settings.toml; the daemon reloads it within 2 seconds.
    pub fn orch_enable(&mut self) {
        self.orch.turning_on = true;
        self.rpc_reply("settings.files", json!({}), |app, r| match r {
            Ok(v) => {
                let text = v["files"].as_array().into_iter().flatten().find(|f| f["name"] == "settings.toml").and_then(|f| f["text"].as_str()).unwrap_or("").to_string();
                app.rpc("settings.write", json!({"name": "settings.toml", "text": set_toml_bool(&text, "orchestration", "enabled", true)}));
            }
            Err(e) => { app.toasts.error(format!("Could not read settings.toml: {e}")); app.orch.turning_on = false; }
        });
    }

    pub fn orch_select_run(&mut self, id: String) {
        (self.orch.run, self.orch.task) = (Some(id), None);
        (self.orch.menu, self.orch.stop_ask, self.orch.forget_ask, self.orch.output) = (false, false, false, None);
    }

    pub fn orch_select_task(&mut self, id: Option<String>) {
        (self.orch.task, self.orch.output) = (id, None);
    }

    pub fn orch_open_pane(&mut self, pane: String, window: &mut Window, cx: &mut Context<Self>) {
        self.set_view(View::Terminals, window, cx);
        self.focus_pane(pane, window, cx);
    }

    pub fn orch_nudge(&mut self, run_id: &str) {
        let Some(pane) = self.orch.snap.runs.iter().find(|r| r.id == run_id).and_then(|r| r.coordinator.clone()) else { return };
        self.rpc("pane.prompt", json!({"pane": pane, "text": format!("Check your orchestration inbox and continue: dr orchestration check --run {run_id}")}));
        self.toasts.push("Nudged the coordinator".into(), String::new(), String::new(), crate::toasts::Tone::Done, "", crate::toasts::Target::Nothing);
    }

    /// Stop every running worker of the run, then cancel it (asked twice: the first click only arms the button).
    pub fn orch_stop_all(&mut self, run_id: &str) {
        if !self.orch.stop_ask {
            self.orch.stop_ask = true;
            return;
        }
        self.orch.stop_ask = false;
        let live: Vec<String> = self.orch.snap.dispatches.iter().filter(|d| d.run == run_id && d.status == "active").map(|d| d.id.clone()).collect();
        for d in live {
            self.rpc("orch.worker_stop", json!({"dispatch": d}));
        }
        self.rpc("orch.run_set_status", json!({"run": run_id, "status": "cancelled"}));
    }

    pub fn orch_set_status(&mut self, run_id: &str, status: &str) {
        self.orch.menu = false;
        self.rpc("orch.run_set_status", json!({"run": run_id, "status": status}));
    }

    /// Forget every task (asked twice).
    pub fn orch_forget(&mut self) {
        if !self.orch.forget_ask {
            self.orch.forget_ask = true;
            return;
        }
        (self.orch.forget_ask, self.orch.menu) = (false, false);
        self.rpc("orch.reset", json!({"scope": "tasks"}));
    }

    /// Show a worker's pane text or the preamble under the task.
    pub fn orch_show_text(&mut self, title: String, method: &str, params: Value, field: &'static str) {
        self.rpc_reply(method, params, move |app, r| {
            let text = match r {
                Ok(v) => v[field].as_str().unwrap_or("(nothing yet)").to_string(),
                Err(e) => format!("Could not read it: {e}"),
            };
            app.orch.output = Some((title, text));
        });
    }

    pub fn orch_retry(&mut self, task_id: &str, run_id: &str) {
        let Some(run) = self.orch.snap.runs.iter().find(|r| r.id == run_id) else { return };
        let prev = self.orch.snap.dispatches.iter().filter(|d| d.task == task_id).next_back();
        self.rpc("orch.worker_start", json!({"task": task_id, "caller": run.coordinator, "retry_of": prev.map(|d| d.id.clone()), "worktree": "current", "repo": prev.and_then(|d| d.worktree.clone())}));
    }

    pub fn orch_new_run_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let objective = cx.new(TextInput::new_multiline);
        let repo = cx.new(|cx| TextInput::new("folder of the repo", cx));
        let cwd = self.space.as_deref().and_then(|id| self.store.spaces.iter().find(|s| s.id == id)).map(|s| s.cwd.clone()).unwrap_or_default();
        repo.update(cx, |i, cx| i.set_text(&cwd, cx));
        for input in [&objective, &repo] {
            cx.subscribe(input, |app, _, ev, cx| match ev {
                InputEvent::Submit => app.orch_new_run_start(cx),
                InputEvent::Cancel => app.orch_new_run_close(cx),
                _ => {}
            }).detach();
        }
        window.focus(&objective.read(cx).focus_handle(cx));
        self.orch.dialog = Some(NewRun { objective, repo, agent: 0, worker: 0, place: 0, busy: false });
        cx.notify();
    }

    pub fn orch_new_run_close(&mut self, cx: &mut Context<Self>) {
        self.orch.dialog = None;
        cx.notify();
    }

    pub fn orch_new_run_start(&mut self, cx: &mut Context<Self>) {
        use super::new_run::{AGENTS, PLACES};
        let Some(d) = self.orch.dialog.as_mut().filter(|d| !d.busy) else { return };
        let (objective, repo) = (d.objective.read(cx).value().trim().to_string(), d.repo.read(cx).value().trim().to_string());
        if objective.is_empty() || repo.is_empty() { return }
        d.busy = true;
        let params = json!({"objective": objective, "repo": repo, "agent": AGENTS[d.agent], "worker_agent": AGENTS[d.worker], "worktree": PLACES[d.place].0});
        self.rpc_reply("orch.run_start", params, |app, r| match r {
            Ok(v) => {
                if let Some(run) = v["run"].as_str() { app.orch_select_run(run.to_string()); }
                app.orch.dialog = None;
            }
            Err(e) => {
                app.toasts.error(format!("Could not start the run: {e}"));
                if let Some(d) = app.orch.dialog.as_mut() { d.busy = false; }
            }
        });
        cx.notify();
    }
}
