//! Commit and "Push & open PR" dialogs with a Draft button: the daemon (`git.draft_commit`, `git.draft_pr`) writes the
//! text with the user's own claude, the user edits it, and only the confirm button commits or pushes. Same as the web UI's
//! `changes/git-ai-dialogs.tsx`.
//!
//! RPC replies only reach the app, not a GPUI context, so a draft is queued in `incoming` and put into the text boxes
//! in `sync`, which the window calls on every render. Typing while a draft runs is overwritten by it.

use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{Context, Div, Entity, Focusable, FontWeight, MouseButton, Window, div, prelude::*, rgb, rgba};
use serde_json::{Value, json};

use super::{shown, with_machine};
use crate::theme::{self, dim, error, fg, muted, UI_FONT};
use crate::ui_scale::px;
use crate::views::text_input::{InputEvent, TextInput};
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

const SUBJECT_LIMIT: usize = 72;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DialogKind { Commit, Pr }

pub struct GitAiDialog {
    id: u64,
    kind: DialogKind,
    path: String,
    base: String,
    title: Entity<TextInput>,
    body: Entity<TextInput>,
    /// Can this machine draft (is claude installed)? None while asking.
    available: Option<bool>,
    busy: bool,
    error: Option<String>,
    /// A newer start or a cancel makes older replies stale.
    run: u64,
    /// A reply waiting for `sync`: (run, (title, body)).
    incoming: Option<(u64, Result<(String, String), String>)>,
    auto_asked: bool,
}

/// A hint when the first line is longer than the usual limit.
pub fn subject_warning(message: &str) -> Option<String> {
    let n = message.lines().next().unwrap_or("").trim().chars().count();
    (n > SUBJECT_LIMIT).then(|| format!("The first line is {n} characters; {SUBJECT_LIMIT} or fewer reads best."))
}

/// Params for `git.pr`: an empty title leaves it to `gh pr create --fill`.
pub fn pr_params(title: &str, body: &str) -> Value {
    let t = title.trim();
    if t.is_empty() { json!({}) } else { json!({"title": t, "body": body.trim()}) }
}

/// Why the Draft button is off, or None when it can be used.
pub fn draft_hint(available: Option<bool>) -> Option<&'static str> {
    match available {
        None => Some("Checking for Claude Code…"),
        Some(true) => None,
        Some(false) => Some("Drafting needs Claude Code on the machine that holds this folder"),
    }
}

/// (title, body) from a draft reply of the given kind.
fn parse_draft(kind: DialogKind, v: &Value) -> Result<(String, String), String> {
    let text = |k: &str| v[k].as_str().map(str::to_string);
    match kind {
        DialogKind::Commit => text("message").map(|m| (String::new(), m)),
        DialogKind::Pr => text("title").map(|t| (t, text("body").unwrap_or_default())),
    }
    .ok_or_else(|| "The daemon sent no draft".to_string())
}

impl DroverApp {
    pub fn open_git_ai(&mut self, kind: DialogKind, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(path), base, _) = shown(self, cx) else { return };
        let title = cx.new(|cx| TextInput::new("Title (empty: let gh fill it from the commits)", cx));
        let body = cx.new(TextInput::new_multiline);
        for input in [&title, &body] {
            cx.subscribe(input, |app, _, ev, cx| match ev {
                InputEvent::Submit => app.git_ai_confirm(cx),
                InputEvent::Cancel => app.git_ai_close(cx),
                _ => {}
            }).detach();
        }
        let first = if kind == DialogKind::Pr { &title } else { &body };
        window.focus(&first.read(cx).focus_handle(cx));
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        self.changes.git_ai = Some(GitAiDialog { id, kind, path, base, title, body, available: None, busy: false, error: None, run: 0, incoming: None, auto_asked: false });
        let params = with_machine(self, json!({}));
        self.rpc_reply("git.draft_available", params, move |app, r| {
            if let Some(d) = app.changes.git_ai.as_mut().filter(|d| d.id == id) {
                d.available = Some(r.ok().and_then(|v| v["available"].as_bool()).unwrap_or(false)); // an older daemon: not available
            }
        });
        cx.notify();
    }

    pub fn git_ai_close(&mut self, cx: &mut Context<Self>) {
        self.git_ai_cancel_draft();
        self.changes.git_ai = None;
        self.want_term_focus = true;
        cx.notify();
    }

    fn git_ai_start_draft(&mut self) {
        let Some(d) = self.changes.git_ai.as_mut() else { return };
        d.run += 1;
        (d.busy, d.error, d.auto_asked) = (true, None, true);
        let (id, run, kind) = (d.id, d.run, d.kind);
        let (method, params) = match kind {
            DialogKind::Commit => ("git.draft_commit", json!({"path": d.path})),
            DialogKind::Pr => ("git.draft_pr", json!({"path": d.path, "base": d.base})),
        };
        let params = with_machine(self, params);
        self.rpc_reply(method, params, move |app, r| {
            if let Some(d) = app.changes.git_ai.as_mut().filter(|d| d.id == id && d.run == run) {
                d.incoming = Some((run, r.and_then(|v| parse_draft(kind, &v))));
            }
        });
    }

    fn git_ai_cancel_draft(&mut self) {
        let Some(d) = self.changes.git_ai.as_mut().filter(|d| d.busy) else { return };
        d.run += 1;
        d.busy = false;
        let params = with_machine(self, json!({"path": self.changes.git_ai.as_ref().map(|d| d.path.clone()).unwrap_or_default()}));
        self.rpc("git.draft_cancel", params);
    }

    /// Commit with the message, or push and open the PR with the title and body. Nothing happens while a draft runs.
    pub fn git_ai_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.changes.git_ai.as_ref().filter(|d| !d.busy) else { return };
        let (kind, path) = (d.kind, d.path.clone());
        let (title, body) = (d.title.read(cx).value(), d.body.read(cx).value());
        match kind {
            DialogKind::Commit if body.trim().is_empty() => return,
            DialogKind::Commit => self.changes_run("Commit…", "git.commit", json!({"path": path, "message": body.trim()})),
            DialogKind::Pr => self.changes_push_pr(&path, pr_params(&title, &body)),
        }
        self.git_ai_close(cx);
    }
}

/// Called on every render: ask for the first PR draft once drafting is known to work, and show a finished draft.
pub fn sync(app: &mut DroverApp, cx: &mut Context<DroverApp>) {
    let Some(d) = app.changes.git_ai.as_ref() else { return };
    if d.kind == DialogKind::Pr && d.available == Some(true) && !d.auto_asked {
        return app.git_ai_start_draft();
    }
    let Some(d) = app.changes.git_ai.as_mut() else { return };
    let Some((run, result)) = d.incoming.take() else { return };
    if run != d.run { return }
    d.busy = false;
    match result {
        Ok((title, body)) => {
            let (t, b) = (d.title.clone(), d.body.clone());
            if d.kind == DialogKind::Pr { t.update(cx, |i, cx| i.set_text(&title, cx)); }
            b.update(cx, |i, cx| i.set_text(&body, cx));
        }
        Err(e) => d.error = Some(e),
    }
}

pub fn overlay(app: &DroverApp, cx: &mut Context<DroverApp>) -> Option<Div> {
    let d = app.changes.git_ai.as_ref()?;
    let (head, label) = match d.kind {
        DialogKind::Commit => ("Commit", "Commit message (everything changed is committed; Ctrl+Enter commits)"),
        DialogKind::Pr => ("Push & open PR", "Description (Ctrl+Enter pushes and creates the PR)"),
    };
    let hint = draft_hint(d.available);
    let warn = (d.kind == DialogKind::Commit).then(|| subject_warning(&d.body.read(cx).value())).flatten();
    let draft = if d.busy {
        ui::button("Cancel draft", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| { app.git_ai_cancel_draft(); cx.notify(); }))
    } else {
        ui::button("✨ Draft", Kind::Plain).when(hint.is_some(), |b| b.opacity(0.45))
            .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                if draft_hint(app.changes.git_ai.as_ref().and_then(|d| d.available)).is_none() { app.git_ai_start_draft(); }
                cx.notify();
            }))
    };
    let confirm = if d.kind == DialogKind::Commit { "Commit" } else { "Push & create PR" };
    let note = |text: String, color: u32| div().text_size(px(12.)).text_color(rgb(color)).child(text);
    let mut card = div().w(px(560.)).p(px(22.)).flex().flex_col().gap(px(10.)).rounded(px(12.)).bg(rgb(theme::card()))
        .border_1().border_color(theme::border2()).shadow_lg().font_family(UI_FONT)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().flex().items_center()
            .child(div().flex_1().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg())).child(head))
            .child(div().text_size(px(12.)).text_color(rgb(dim())).child("Esc")));
    if d.kind == DialogKind::Pr {
        card = card.child(note("Title".into(), muted())).child(div().h(px(32.)).child(d.title.clone()));
    }
    card = card.child(note(label.into(), muted())).child(div().h(px(if d.kind == DialogKind::Pr { 200. } else { 130. })).child(d.body.clone()));
    if d.busy { card = card.child(note("Drafting with Claude…".into(), muted())); }
    if let Some(w) = warn { card = card.child(note(w, muted())); }
    if let Some(e) = &d.error { card = card.child(note(e.clone(), error())); }
    if let (Some(h), false) = (hint, d.busy) { card = card.child(note(h.into(), dim())); }
    let card = card.child(div().flex().items_center().gap(px(8.))
        .child(draft).child(div().flex_1())
        .child(ui::button("Cancel", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| app.git_ai_close(cx))))
        .child(ui::button(confirm, Kind::Primary).when(d.busy, |b| b.opacity(0.45))
            .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| app.git_ai_confirm(cx)))));
    Some(div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().bg(rgba(0x00000073))
        .occlude().child(card)
        .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| app.git_ai_close(cx))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subject_warning_only_for_a_long_first_line() {
        assert_eq!(subject_warning("fix: a bug\n\n".to_string().as_str()), None);
        assert_eq!(subject_warning(&format!("fix\n{}", "x".repeat(300))), None);
        assert!(subject_warning(&"x".repeat(80)).unwrap().contains("80 characters"));
        assert_eq!(subject_warning(&"é".repeat(72)), None); // characters, not bytes
    }

    #[test]
    fn pr_params_trim_and_leave_empty_titles_to_gh() {
        assert_eq!(pr_params("  Add x ", "\n## Summary\n"), json!({"title": "Add x", "body": "## Summary"}));
        assert_eq!(pr_params("  ", "body"), json!({}));
    }

    #[test]
    fn draft_hint_explains_why_it_is_off() {
        assert_eq!(draft_hint(Some(true)), None);
        assert!(draft_hint(Some(false)).unwrap().contains("Claude Code"));
        assert!(draft_hint(None).unwrap().contains("Checking"));
    }

    #[test]
    fn parse_draft_reads_both_kinds_and_rejects_empty_replies() {
        assert_eq!(parse_draft(DialogKind::Commit, &json!({"message": "fix: x"})), Ok((String::new(), "fix: x".into())));
        assert_eq!(parse_draft(DialogKind::Pr, &json!({"title": "T", "body": "B"})), Ok(("T".into(), "B".into())));
        assert_eq!(parse_draft(DialogKind::Pr, &json!({"title": "T"})), Ok(("T".into(), String::new())));
        assert!(parse_draft(DialogKind::Commit, &json!({})).is_err());
    }
}
