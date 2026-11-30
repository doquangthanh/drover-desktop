//! Send a failed check, or what the branch's pull request still needs (failing CI, unresolved review comments, read
//! with `gh` by the daemon: `git.pr_feedback`), to an agent: pasted into its prompt without Enter, like Alt+S in Files.
//! Same texts as the web UI's `changes/agent-text-logic.ts`.

use gpui::{Context, Div, MouseButton, div, prelude::*, rgb};
use serde_json::{Value, json};

use super::{shown, with_machine};
use crate::code_editor::marks;
use crate::theme::{self, dim, error, fg};
use crate::ui_scale::px;
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

const MAX_OUTPUT_LINES: usize = 60;
const MAX_OUTPUT_CHARS: usize = 4000;
const MAX_BODY_CHARS: usize = 600;

/// What was read for one worktree.
#[derive(Default)]
pub struct PrState {
    pub path: String,
    pub busy: bool,
    pub data: Option<Result<Value, String>>,
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n).collect::<String>()) } else { s.to_string() }
}

/// The end of a check's output: what failed is at the bottom.
pub fn tail_output(output: &str) -> String {
    let lines: Vec<&str> = output.trim_end().lines().collect();
    let text = lines[lines.len().saturating_sub(MAX_OUTPUT_LINES)..].join("\n");
    let n = text.chars().count();
    if n > MAX_OUTPUT_CHARS { format!("…{}", text.chars().skip(n - MAX_OUTPUT_CHARS).collect::<String>()) } else { text }
}

pub fn format_check_failure(name: &str, command: &[String], output: &str) -> String {
    let cmd = if command.is_empty() { String::new() } else { format!(" ({})", command.join(" ")) };
    format!("The check \"{name}\"{cmd} failed. Its output:\n```\n{}\n```\nPlease fix it.\n", tail_output(output))
}

pub fn format_check(c: &Value) -> String {
    let link = c["link"].as_str().filter(|l| !l.is_empty()).map(|l| format!(": {l}")).unwrap_or_default();
    format!("CI check \"{}\" is failing{link}", c["name"].as_str().unwrap_or("check"))
}

pub fn format_comment(c: &Value) -> String {
    let path = c["path"].as_str().unwrap_or("");
    let line = c["line"].as_i64().filter(|l| *l > 0).map(|l| format!(":{l}")).unwrap_or_default();
    let where_ = if path.is_empty() { "(general)".to_string() } else { format!("{path}{line}") };
    let author = c["author"].as_str().filter(|a| !a.is_empty()).map(|a| format!(" (@{a})")).unwrap_or_default();
    let outdated = if c["outdated"] == true { " [outdated]" } else { "" };
    let body = c["body"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{where_}{author}{outdated}: {}", clip(&body, MAX_BODY_CHARS))
}

fn failing(data: &Value) -> Vec<&Value> {
    data["checks"].as_array().map(|a| a.iter().filter(|c| c["state"] == "failing").collect()).unwrap_or_default()
}

/// Everything open on the pull request, as one message; "" when there is nothing to fix.
pub fn format_feedback(data: &Value) -> String {
    let (checks, comments) = (failing(data), data["comments"].as_array().cloned().unwrap_or_default());
    if checks.is_empty() && comments.is_empty() { return String::new() }
    let url = data["pr"]["url"].as_str().filter(|u| !u.is_empty()).map(|u| format!(" ({u})")).unwrap_or_default();
    let mut parts = vec![format!("Please fix these on pull request #{}{url}:", data["pr"]["number"])];
    if !checks.is_empty() {
        parts.extend(["".into(), "Failing CI checks:".into()]);
        parts.extend(checks.iter().map(|c| format!("- {}", format_check(c))));
    }
    if !comments.is_empty() {
        parts.extend(["".into(), "Unresolved review comments:".into()]);
        parts.extend(comments.iter().map(|c| format!("- {}", format_comment(c))));
    }
    parts.join("\n") + "\n"
}

impl DroverApp {
    /// Paste `text` into the prompt of an agent of the Changes space (the focused one first), without Enter.
    pub fn send_text_to_agent(&mut self, text: &str, what: &str) {
        let space = super::space(self).map(|s| s.id.clone()).unwrap_or_default();
        let agents: Vec<_> = self.store.panes.iter().filter(|p| p.space_id == space && p.kind != "shell" && p.state != "exited").collect();
        let pane = agents.iter().find(|p| Some(&p.id) == self.focused.as_ref()).or(agents.first()).map(|p| (p.id.clone(), p.name.clone()));
        let Some((pane, name)) = pane else { return self.toasts.error("No agent in this space: run claude, codex… in a terminal first.".into()) };
        let _ = self.client.commands.send(drover_proto::client::Command::Input { pane, data: marks::as_paste(text) });
        self.toasts.push(format!("Sent to {name}"), what.to_string(), String::new(), crate::toasts::Tone::Done, "", crate::toasts::Target::Nothing);
    }

    fn pr_feedback_load(&mut self, cx: &mut Context<Self>) {
        let (Some(path), _, _) = shown(self, cx) else { return };
        self.changes.pr = PrState { path: path.clone(), busy: true, data: None };
        self.rpc_reply("git.pr_feedback", with_machine(self, json!({"path": path})), move |app, r| {
            if app.changes.pr.path == path { app.changes.pr = PrState { path, busy: false, data: Some(r) }; }
        });
    }
}

/// The "Pull request" strip under the checks: Load feedback, then what is open, each item sendable.
pub fn strip(app: &DroverApp, cx: &mut Context<DroverApp>) -> Option<Div> {
    let (path, _, _) = shown(app, cx);
    let st = &app.changes.pr;
    let data = if Some(&st.path) == path.as_ref() { st.data.as_ref() } else { None };
    let busy = st.busy && Some(&st.path) == path.as_ref();
    let ok = data.and_then(|d| d.as_ref().ok());
    let all = ok.map(format_feedback).unwrap_or_default();
    let label = if busy { "Reading…" } else if ok.is_some() { "Refresh" } else { "Load feedback" };
    let mut head = div().flex().flex_wrap().items_center().gap(px(6.)).child(div().text_color(rgb(dim())).child("Pull request"));
    if let Some(d) = ok {
        head = head.child(div().text_color(rgb(dim())).child(format!("#{}", d["pr"]["number"])));
        if all.is_empty() { head = head.child(div().text_color(rgb(dim())).child("Nothing to fix")); }
    }
    head = head.child(div().flex_1());
    if !all.is_empty() {
        let n = ok.map(|d| d["pr"]["number"].to_string()).unwrap_or_default();
        head = head.child(ui::button("Send all to agent", Kind::Primary).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
            app.send_text_to_agent(&all, &format!("PR #{n} feedback"));
            cx.notify();
        })));
    }
    head = head.child(ui::button(label, Kind::Plain).when(busy, |b| b.opacity(0.45)).on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
        if !app.changes.pr.busy { app.pr_feedback_load(cx); }
        cx.notify();
    })));
    let mut col = div().flex_none().flex().flex_col().gap(px(6.)).px(px(12.)).py(px(7.)).border_b_1().border_color(theme::border()).text_size(px(12.)).child(head);
    if let Some(Err(e)) = data { col = col.child(div().text_color(rgb(error())).child(e.clone())); }
    let item = |text: String, send: String, what: String, cx: &mut Context<DroverApp>| {
        div().flex().items_center().gap(px(8.))
            .child(div().flex_1().min_w_0().truncate().text_color(rgb(fg())).child(text))
            .child(ui::button("Send", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                app.send_text_to_agent(&send, &what);
                cx.notify();
            })))
    };
    if let Some(d) = ok {
        for c in failing(d) {
            let name = c["name"].as_str().unwrap_or("check").to_string();
            col = col.child(item(format!("✗ {name}"), format_check(c) + "\n", name, cx));
        }
        for c in d["comments"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let line = format_comment(c);
            col = col.child(item(line.clone(), line + "\n", c["path"].as_str().filter(|p| !p.is_empty()).unwrap_or("comment").to_string(), cx));
        }
    }
    Some(col)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feedback() -> Value {
        json!({"pr": {"number": 7, "url": "https://gh/pr/7"},
            "checks": [{"name": "build", "state": "failing", "link": "https://ci/1"}, {"name": "lint", "state": "passing", "link": ""}, {"name": "e2e", "state": "pending", "link": ""}],
            "comments": [{"path": "src/a.py", "line": 12, "author": "rev", "body": "Please\n rename   this", "outdated": false}]})
    }

    #[test]
    fn tail_output_keeps_the_last_lines_and_caps_the_size() {
        let many: String = (0..200).map(|i| format!("line {i}\n")).collect();
        let out = tail_output(&many);
        assert_eq!(out.lines().count(), 60);
        assert!(out.ends_with("line 199"));
        assert!(tail_output(&"x".repeat(9000)).chars().count() <= 4001);
    }

    #[test]
    fn check_failure_names_the_check_command_and_output() {
        let t = format_check_failure("tests", &["npm".into(), "test".into()], "boom\n");
        assert!(t.contains("\"tests\" (npm test) failed") && t.contains("```\nboom\n```") && t.ends_with("Please fix it.\n"));
    }

    #[test]
    fn feedback_lists_only_failing_checks_and_the_comments() {
        let t = format_feedback(&feedback());
        assert!(t.contains("pull request #7 (https://gh/pr/7)"));
        assert!(t.contains("- CI check \"build\" is failing: https://ci/1"));
        assert!(t.contains("- src/a.py:12 (@rev): Please rename this"));
        assert!(!t.contains("lint") && !t.contains("e2e"));
    }

    #[test]
    fn feedback_is_empty_with_nothing_to_fix_and_comments_without_fields_read_well() {
        let ok = json!({"pr": {"number": 1, "url": ""}, "checks": [{"name": "lint", "state": "passing"}], "comments": []});
        assert_eq!(format_feedback(&ok), "");
        assert_eq!(format_comment(&json!({"path": "", "line": 0, "author": "", "body": "hi", "outdated": true})), "(general) [outdated]: hi");
        assert!(format_comment(&json!({"path": "a", "line": 0, "author": "x", "body": "y".repeat(900)})).chars().count() < 640);
    }
}
