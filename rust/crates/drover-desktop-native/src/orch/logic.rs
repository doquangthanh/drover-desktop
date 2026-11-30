//! Pure rules of the Runs view: how a task or run reads, what needs the user, sorting, and the settings.toml edit.
//! Same rules as the web view (`orchestration/orch-logic.ts`).

use std::collections::HashMap;

use super::types::{Dispatch, Gate, Run, Snap, Task};

pub const MAX_ATTEMPTS: u32 = 3;

/// Pane id -> its state (`working`, `blocked`, ...), for the panes that exist.
pub type States = HashMap<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone { Done, Working, Needs, Pending, Blocked, Failed }

#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub label: String,
    pub tone: Tone,
    pub note: String,
}

fn chip(label: &str, tone: Tone, note: impl Into<String>) -> Chip {
    Chip { label: label.into(), tone, note: note.into() }
}

pub fn active_dispatch<'a>(snap: &'a Snap, task: &Task) -> Option<&'a Dispatch> {
    snap.dispatches.iter().find(|d| d.task == task.id && d.status == "active")
}

fn pane_state<'a>(d: Option<&Dispatch>, states: &'a States) -> Option<&'a str> {
    d.and_then(|d| d.pane.as_ref()).and_then(|p| states.get(p)).map(String::as_str)
}

pub fn task_chip(task: &Task, snap: &Snap, states: &States) -> Chip {
    let attempt = format!("attempt {} of {MAX_ATTEMPTS}", task.attempts);
    match task.status.as_str() {
        "completed" => chip("Completed", Tone::Done, ""),
        "dispatched" if pane_state(active_dispatch(snap, task), states) == Some("blocked") => chip("Needs you", Tone::Needs, attempt),
        "dispatched" => chip("Working", Tone::Working, attempt),
        "ready" => chip("Ready", Tone::Pending, "can start now"),
        "pending" => {
            let unmet = task.deps.iter().filter_map(|id| snap.tasks.iter().find(|t| &t.id == id)).find(|t| t.status != "completed");
            chip("Pending", Tone::Pending, unmet.map_or("waits".to_string(), |t| format!("waits for {}", t.title)))
        }
        "blocked" => {
            let gate = snap.gates.iter().any(|g| g.task == task.id && g.resolution.is_none());
            chip("Blocked", Tone::Blocked, if gate { "open gate" } else { "blocked by hand" })
        }
        "failed" if task.attempts >= MAX_ATTEMPTS => chip("Failed", Tone::Failed, format!("{} attempts, none left", task.attempts)),
        _ => chip("Failed", Tone::Failed, attempt),
    }
}

#[derive(Clone, Debug, Default)]
pub struct NeedsYou {
    /// (dispatch, task, pane id) of workers at a permission prompt.
    pub prompts: Vec<(Dispatch, Task, String)>,
    pub gates: Vec<(Gate, Option<Task>)>,
}

impl NeedsYou {
    pub fn count(&self) -> usize { self.prompts.len() + self.gates.len() }
}

pub fn needs_you(run_id: &str, snap: &Snap, states: &States) -> NeedsYou {
    let mut out = NeedsYou::default();
    for d in snap.dispatches.iter().filter(|d| d.run == run_id && d.status == "active") {
        let (Some(pane), Some(task)) = (d.pane.as_ref(), snap.tasks.iter().find(|t| t.id == d.task)) else { continue };
        if states.get(pane).map(String::as_str) == Some("blocked") {
            out.prompts.push((d.clone(), task.clone(), pane.clone()));
        }
    }
    for g in snap.gates.iter().filter(|g| g.run == run_id && g.resolution.is_none()) {
        out.gates.push((g.clone(), snap.tasks.iter().find(|t| t.id == g.task).cloned()));
    }
    out
}

pub fn total_needs_you(snap: &Snap, states: &States) -> usize {
    snap.runs.iter().filter(|r| r.status == "active").map(|r| needs_you(&r.id, snap, states).count()).sum()
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunState {
    pub label: String,
    pub tone: Tone,
    pub needs: usize,
    pub line: String,
}

pub fn run_state(run: &Run, snap: &Snap, states: &States) -> RunState {
    let tasks: Vec<&Task> = snap.tasks.iter().filter(|t| t.run == run.id).collect();
    let needs = needs_you(&run.id, snap, states).count();
    let n = |s: &str| tasks.iter().filter(|t| t.status == s).count();
    let mut parts = vec![format!("{} task{}", tasks.len(), if tasks.len() == 1 { "" } else { "s" })];
    if n("completed") > 0 { parts.push(format!("{} done", n("completed"))); }
    if n("failed") > 0 { parts.push(format!("{} failed", n("failed"))); }
    if needs > 0 { parts.push(format!("{needs} need{} you", if needs == 1 { "s" } else { "" })); }
    let line = parts.join(" · ");
    let (label, tone) = if run.status == "done" { ("Done".to_string(), Tone::Done) }
        else if run.status == "cancelled" { ("Cancelled".into(), Tone::Pending) }
        else if needs > 0 { (format!("{needs} need{} you", if needs == 1 { "s" } else { "" }), Tone::Needs) }
        else if n("dispatched") > 0 { ("Working".into(), Tone::Working) }
        else if n("failed") > 0 { ("Failed".into(), Tone::Failed) }
        else if !tasks.is_empty() && n("completed") == tasks.len() { ("All tasks done".into(), Tone::Done) }
        else { (if tasks.is_empty() { "No tasks yet" } else { "Idle" }.into(), Tone::Pending) };
    RunState { label, tone, needs, line }
}

fn rank(t: Tone) -> u8 {
    match t { Tone::Needs => 0, Tone::Working => 1, Tone::Failed => 2, Tone::Blocked => 3, Tone::Pending => 4, Tone::Done => 5 }
}

/// Runs that need you first, then working, then the rest, newest first; finished runs last.
pub fn sort_runs(snap: &Snap, states: &States) -> Vec<Run> {
    let key = |r: &Run| if r.status == "active" { rank(run_state(r, snap, states).tone) } else { 9 };
    let mut runs = snap.runs.clone();
    runs.sort_by(|a, b| key(a).cmp(&key(b)).then(b.created_at.partial_cmp(&a.created_at).unwrap_or(std::cmp::Ordering::Equal)));
    runs
}

pub fn ago(now: f64, at: f64) -> String {
    let s = (now - at).max(0.0).round() as u64;
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        _ => format!("{} d ago", s / 86400),
    }
}

pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>()) } else { s.to_string() }
}

pub fn short_id(id: &str) -> String {
    let rest = id.split_once('_').map_or(id, |(_, r)| r);
    rest.chars().take(6).collect()
}

/// Set `key = value` under `[section]` of a TOML text, keeping the rest (comments, order). Creates the section when missing.
pub fn set_toml_bool(text: &str, section: &str, key: &str, value: bool) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let is_header = |l: &str| { let t = l.trim(); t.starts_with('[') && t.split('#').next().unwrap_or("").trim_end().ends_with(']') };
    let wanted = format!("[{section}]");
    let start = lines.iter().position(|l| l.trim().split('#').next().unwrap_or("").trim() == wanted);
    let Some(start) = start else {
        return if text.trim().is_empty() { format!("{wanted}\n{key} = {value}\n") } else { format!("{}\n\n{wanted}\n{key} = {value}\n", text.trim_end_matches('\n')) };
    };
    let end = lines.iter().enumerate().skip(start + 1).find(|(_, l)| is_header(l)).map_or(lines.len(), |(i, _)| i);
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    for i in start + 1..end {
        let t = lines[i].trim_start();
        if let Some(rest) = t.strip_prefix(key).map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
            let rest = rest.trim_start();
            let tail = ["true", "false"].iter().find_map(|v| rest.strip_prefix(v));
            if let Some(tail) = tail {
                let indent = &lines[i][..lines[i].len() - t.len()];
                out[i] = format!("{indent}{key} = {value}{tail}");
                return out.join("\n");
            }
        }
    }
    out.insert(start + 1, format!("{key} = {value}"));
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orch::types::{Dispatch, Gate, Run, Snap, Task};

    fn task(id: &str, status: &str, deps: &[&str]) -> Task {
        Task { id: id.into(), run: "r1".into(), title: format!("T {id}"), status: status.into(), deps: deps.iter().map(|d| d.to_string()).collect(), ..Default::default() }
    }
    fn disp(id: &str, task: &str, pane: &str) -> Dispatch {
        Dispatch { id: id.into(), task: task.into(), run: "r1".into(), pane: Some(pane.into()), status: "active".into(), attempt: 1, ..Default::default() }
    }
    fn gate(id: &str, task: &str, resolution: Option<&str>) -> Gate {
        Gate { id: id.into(), run: "r1".into(), task: task.into(), question: "ok?".into(), resolution: resolution.map(String::from), ..Default::default() }
    }
    fn run(id: &str, status: &str, at: f64) -> Run {
        Run { id: id.into(), objective: "x".into(), status: status.into(), created_at: at, ..Default::default() }
    }
    fn states(pairs: &[(&str, &str)]) -> States {
        pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }
    fn snap(tasks: Vec<Task>, dispatches: Vec<Dispatch>, gates: Vec<Gate>) -> Snap {
        Snap { runs: vec![run("r1", "active", 1.0)], tasks, dispatches, gates, current_run: Some("r1".into()) }
    }

    #[test]
    fn a_task_reads_by_its_status() {
        let mut b = task("b", "dispatched", &[]);
        b.attempts = 2;
        let mut f = task("f", "failed", &[]);
        f.attempts = 3;
        let s = snap(vec![task("a", "completed", &[]), b.clone(), task("c", "pending", &["b"]), task("d", "ready", &[]), task("e", "blocked", &[]), f.clone()],
                     vec![disp("d1", "b", "%2")], vec![gate("g", "e", None)]);
        let working = states(&[("%2", "working")]);
        let chip_of = |id: &str, st: &States| task_chip(s.tasks.iter().find(|t| t.id == id).unwrap(), &s, st);
        assert_eq!(chip_of("a", &working).label, "Completed");
        assert_eq!((chip_of("b", &working).label, chip_of("b", &working).note), ("Working".to_string(), "attempt 2 of 3".to_string()));
        assert_eq!(chip_of("b", &states(&[("%2", "blocked")])).tone, Tone::Needs);
        assert_eq!(chip_of("c", &working).note, "waits for T b");
        assert_eq!(chip_of("d", &working).label, "Ready");
        assert_eq!(chip_of("e", &working).note, "open gate");
        assert_eq!(chip_of("f", &working).note, "3 attempts, none left");
        let by_hand = snap(vec![task("e", "blocked", &[])], vec![], vec![]);
        assert_eq!(task_chip(&by_hand.tasks[0], &by_hand, &working).note, "blocked by hand");
    }

    #[test]
    fn needs_you_lists_blocked_workers_and_open_gates_only() {
        let s = snap(vec![task("a", "dispatched", &[]), task("b", "blocked", &[])], vec![disp("d1", "a", "%2")], vec![gate("g", "b", None), gate("g2", "b", Some("yes"))]);
        let n = needs_you("r1", &s, &states(&[("%2", "blocked")]));
        assert_eq!((n.prompts.len(), n.gates.len(), n.count()), (1, 1, 2));
        assert_eq!(n.prompts[0].1.id, "a");
        assert_eq!(needs_you("r1", &s, &states(&[("%2", "working")])).prompts.len(), 0);
        assert_eq!(total_needs_you(&s, &states(&[("%2", "blocked")])), 2);
        assert_eq!(total_needs_you(&Snap::default(), &States::new()), 0);
    }

    #[test]
    fn a_run_is_summarised_and_runs_sort_by_urgency() {
        let t = vec![task("a", "dispatched", &[]), task("b", "blocked", &[])];
        let s = snap(t.clone(), vec![disp("d1", "a", "%2")], vec![gate("g", "b", None)]);
        let r = &s.runs[0];
        let st = run_state(r, &s, &states(&[("%2", "blocked")]));
        assert_eq!((st.label.as_str(), st.tone, st.line.as_str()), ("2 need you", Tone::Needs, "2 tasks · 2 need you"));
        assert_eq!(run_state(r, &s, &states(&[("%2", "working")])).label, "1 needs you");
        let no_gate = snap(t, vec![disp("d1", "a", "%2")], vec![]);
        assert_eq!(run_state(&no_gate.runs[0], &no_gate, &states(&[("%2", "working")])).label, "Working");
        let done = snap(vec![task("a", "completed", &[]), task("b", "completed", &[])], vec![], vec![]);
        assert_eq!(run_state(&done.runs[0], &done, &States::new()).line, "2 tasks · 2 done");
        assert_eq!(run_state(&done.runs[0], &done, &States::new()).label, "All tasks done");
        assert_eq!(run_state(&run("r1", "done", 1.0), &done, &States::new()).label, "Done");
        assert_eq!(run_state(&run("r1", "cancelled", 1.0), &done, &States::new()).label, "Cancelled");
        assert_eq!(run_state(r, &snap(vec![task("a", "failed", &[])], vec![], vec![]), &States::new()).label, "Failed");
        assert_eq!(run_state(r, &snap(vec![], vec![], vec![]), &States::new()).label, "No tasks yet");
    }

    #[test]
    fn sorting_puts_urgent_runs_first_and_finished_ones_last() {
        let mut s = Snap::default();
        s.runs = vec![run("old", "done", 1.0), run("quiet", "active", 5.0), run("busy", "active", 2.0), run("new", "active", 9.0)];
        s.tasks = vec![Task { run: "busy".into(), id: "t".into(), status: "blocked".into(), ..Default::default() }, Task { run: "new".into(), id: "u".into(), status: "dispatched".into(), ..Default::default() }];
        s.gates = vec![Gate { run: "busy".into(), task: "t".into(), id: "g".into(), ..Default::default() }];
        let order: Vec<String> = sort_runs(&s, &States::new()).into_iter().map(|r| r.id).collect();
        assert_eq!(order, ["busy", "new", "quiet", "old"]);
    }

    #[test]
    fn small_helpers() {
        assert_eq!(ago(100.0, 95.0), "just now");
        assert_eq!(ago(1000.0, 700.0), "5 min ago");
        assert_eq!(ago(10000.0, 1000.0), "2 h ago");
        assert_eq!(short_id("task_a1b2c3d4e5"), "a1b2c3");
        assert_eq!(clip("héllo wörld", 6), "héllo…");
        assert_eq!(clip("short", 10), "short");
    }

    #[test]
    fn the_settings_edit_keeps_everything_else() {
        assert_eq!(set_toml_bool("[orchestration]\nenabled = false  # off\nmax = 3\n", "orchestration", "enabled", true), "[orchestration]\nenabled = true  # off\nmax = 3\n");
        assert_eq!(set_toml_bool("[a]\nenabled = false\n[orchestration]\nmax = 3\n[b]\nx = 1\n", "orchestration", "enabled", true), "[a]\nenabled = false\n[orchestration]\nenabled = true\nmax = 3\n[b]\nx = 1\n");
        assert_eq!(set_toml_bool("theme = \"dark\"\n", "orchestration", "enabled", true), "theme = \"dark\"\n\n[orchestration]\nenabled = true\n");
        assert_eq!(set_toml_bool("", "orchestration", "enabled", true), "[orchestration]\nenabled = true\n");
        assert_eq!(set_toml_bool("[orchestration]  # x\n  enabled=false\n", "orchestration", "enabled", true), "[orchestration]  # x\n  enabled = true\n");
    }

    #[test]
    fn the_snapshot_is_read_from_json() {
        let v = serde_json::json!({"current_run": "r1", "runs": [{"id": "r1", "objective": "go", "status": "active", "coordinator": "%1", "created_at": 3.0, "unread": 2, "counts": {"ready": 1}}],
            "tasks": [{"id": "t1", "run": "r1", "title": "T", "spec": "s", "deps": ["t0"], "status": "completed", "attempts": 1, "result": {"outcome": "succeeded", "summary": "ok"}}],
            "dispatches": [{"id": "d1", "task": "t1", "run": "r1", "attempt": 1, "pane": "%4", "agent": "claude", "status": "active", "keep_open": true, "started_at": 1.0}],
            "gates": [{"id": "g1", "run": "r1", "task": "t1", "question": "ok?", "options": ["yes"], "resolution": null}]});
        let s = Snap::from_json(&v);
        assert_eq!((s.runs[0].coordinator.as_deref(), s.runs[0].unread, s.runs[0].counts["ready"]), (Some("%1"), 2, 1));
        assert_eq!((s.tasks[0].outcome.as_deref(), s.tasks[0].deps.clone()), (Some("succeeded"), vec!["t0".to_string()]));
        assert!(s.dispatches[0].keep_open && s.gates[0].resolution.is_none());
        assert_eq!(s.current_run.as_deref(), Some("r1"));
        assert_eq!(Snap::from_json(&serde_json::json!({})), Snap::default());
    }
}
