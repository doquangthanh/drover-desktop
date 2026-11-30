//! The task panel (spec, dependencies, every attempt with the worker's actions) and the coordinator's mail.

use gpui::{Context, Div, FontWeight, MouseButton, div, prelude::*, rgb};
use serde_json::json;

use super::logic::{ago, clip, short_id, task_chip};
use super::pane_states;
use super::types::{Run, Task};
use super::view::{card, chip_el, tone_color};
use crate::theme::{self, accent, blocked, dim, done, error, fg, muted};
use crate::ui_scale::px;
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

fn small(label: &str, kind: Kind, cx: &mut Context<DroverApp>, on: impl Fn(&mut DroverApp, &mut gpui::Window, &mut Context<DroverApp>) + 'static) -> Div {
    ui::button(label, kind).h(px(26.)).px(px(9.)).text_size(px(12.)).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, w, cx| { on(app, w, cx); cx.notify(); }))
}

fn fact(label: &str, value: String) -> Div {
    div().flex().flex_col().child(div().text_size(px(11.5)).text_color(rgb(dim())).child(label.to_string())).child(div().text_size(px(12.5)).child(value))
}

pub fn panel(app: &DroverApp, task: &Task, run: &Run, cx: &mut Context<DroverApp>) -> Div {
    let snap = &app.orch.snap;
    let states = pane_states(app);
    let chip = task_chip(task, snap, &states);
    let name = |id: &String| snap.tasks.iter().find(|t| &t.id == id).map_or_else(|| short_id(id), |t| t.title.clone());
    let blocks: Vec<String> = snap.tasks.iter().filter(|t| t.deps.contains(&task.id)).map(|t| t.title.clone()).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let mut c = card().gap(px(10.)).p(px(14.))
        .child(div().flex().items_center().gap(px(10.))
            .child(div().flex_1().min_w_0().flex().flex_col().child(div().text_size(px(11.)).text_color(rgb(dim())).child(short_id(&task.id))).child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(task.title.clone())))
            .child(chip_el(&chip))
            .child(small("✕", Kind::Plain, cx, |a, _, _| a.orch_select_task(None))))
        .child(div().text_size(px(11.5)).text_color(rgb(dim())).child("Spec"))
        .child(div().px(px(10.)).py(px(8.)).rounded(px(8.)).border_1().border_color(theme::border()).text_size(px(12.5)).child(if task.spec.is_empty() { "no spec".to_string() } else { task.spec.clone() }))
        .child(div().flex().flex_wrap().gap(px(24.))
            .child(fact("Depends on", if task.deps.is_empty() { "none".into() } else { task.deps.iter().map(name).collect::<Vec<_>>().join(", ") }))
            .child(fact("Blocks", if blocks.is_empty() { "none".into() } else { blocks.join(", ") }))
            .child(fact("Attempts", format!("{} of {}", task.attempts, super::logic::MAX_ATTEMPTS))))
        .child(div().text_size(px(11.5)).text_color(rgb(dim())).child("Dispatches"));
    let ds: Vec<_> = snap.dispatches.iter().filter(|d| d.task == task.id).rev().cloned().collect();
    if ds.is_empty() { c = c.child(div().text_size(px(12.5)).text_color(rgb(dim())).child("No worker has started for this task.")); }
    for d in ds {
        let alive = d.pane.as_ref().is_some_and(|p| states.contains_key(p));
        let active = d.status == "active";
        let mut row = div().flex().flex_wrap().gap(px(6.));
        if alive {
            let (p1, d1, d2) = (d.pane.clone().unwrap_or_default(), d.id.clone(), d.id.clone());
            row = row.child(small("Open pane", Kind::Plain, cx, move |a, w, cx| a.orch_open_pane(p1.clone(), w, cx)))
                .child(small("Read output", Kind::Plain, cx, move |a, _, _| a.orch_show_text(format!("Output of {}", short_id(&d1)), "orch.worker_read", json!({"dispatch": d1, "lines": 80}), "text")))
                .child(small(if d.keep_open { "Stop keeping open" } else { "Keep open" }, Kind::Plain, cx, { let keep = !d.keep_open; move |a, _, _| a.rpc("orch.worker_keep_open", json!({"dispatch": d2, "keep": keep})) }));
        }
        if active { let id = d.id.clone(); row = row.child(small("Stop", Kind::Danger, cx, move |a, _, _| a.rpc("orch.worker_stop", json!({"dispatch": id})))); }
        else if alive && !d.released { let id = d.id.clone(); row = row.child(small("Release", Kind::Plain, cx, move |a, _, _| a.rpc("orch.worker_release", json!({"dispatch": id})))); }
        c = c.child(div().flex().flex_col().gap(px(5.)).px(px(11.)).py(px(9.)).rounded(px(9.)).border_1().border_color(if active { rgb(theme::working()) } else { theme::border().into() })
            .child(div().flex().items_center().gap(px(6.)).child(div().font_weight(FontWeight::MEDIUM).child(format!("Attempt {}", d.attempt))).child(div().text_color(rgb(dim())).child(format!("· {}", d.status))).child(div().flex_1()).child(div().text_size(px(11.)).text_color(rgb(dim())).child(short_id(&d.id))))
            .child(div().text_size(px(11.5)).text_color(rgb(dim())).child(format!("{}{} · started {}", d.agent, d.model.as_ref().map(|m| format!(" · {m}")).unwrap_or_default(), ago(now, d.started_at))))
            .child(row));
    }
    let tid = task.id.clone();
    c = c.child(small("Show what the worker was told", Kind::Plain, cx, move |a, _, _| a.orch_show_text("What the worker was told".into(), "orch.dispatch_show", json!({"task": tid, "preamble": true}), "preamble")));
    if let Some((title, text)) = &app.orch.output {
        let tail: Vec<&str> = text.lines().collect();
        let shown = tail[tail.len().saturating_sub(80)..].join("\n");
        c = c.child(div().flex().flex_col().gap(px(4.)).child(div().flex().items_center().child(div().flex_1().text_size(px(11.5)).text_color(rgb(dim())).child(title.clone())).child(small("Close", Kind::Plain, cx, |a, _, _| a.orch.output = None)))
            .child(div().max_h(px(260.)).overflow_hidden().p(px(10.)).rounded(px(8.)).bg(theme::ink(0.04)).font_family(app.code_family.clone()).text_size(px(11.5)).text_color(rgb(fg())).child(shown)));
    }
    let mut foot = div().flex().gap(px(8.));
    if task.status == "failed" { let (t, r) = (task.id.clone(), run.id.clone()); foot = foot.child(small("Retry", Kind::Primary, cx, move |a, _, _| a.orch_retry(&t, &r))); }
    if matches!(task.status.as_str(), "pending" | "ready" | "blocked") {
        let (t, blocked_now) = (task.id.clone(), task.status == "blocked");
        foot = foot.child(small(if blocked_now { "Unblock" } else { "Mark blocked" }, Kind::Plain, cx, move |a, _, _| a.rpc("orch.task_update", json!({"id": t, "status": if blocked_now { "ready" } else { "blocked" }}))));
    }
    c.child(foot)
}

const KINDS: [(&str, &str); 7] = [("worker_done", "WORKER_DONE"), ("question", "QUESTION"), ("escalation", "ESCALATION"), ("status", "STATUS"), ("dispatch", "DISPATCH"), ("answer", "ANSWER"), ("heartbeat", "HEARTBEAT")];

fn kind_color(kind: &str) -> u32 {
    match kind { "worker_done" => done(), "question" | "answer" => accent(), "escalation" => blocked(), _ => dim() }
}

pub fn mail(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    let unread = app.orch_run_id().and_then(|id| app.orch.snap.runs.iter().find(|r| r.id == id).map(|r| r.unread)).unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let msgs: Vec<_> = app.orch.mail.as_ref().map(|(_, m)| m.iter().filter(|m| m.kind != "answer" && m.kind != "heartbeat").rev().cloned().collect()).unwrap_or_default();
    let mut c = card().child(div().flex().items_center().px(px(14.)).py(px(9.)).font_weight(FontWeight::MEDIUM).child(div().flex_1().child("Mail to the coordinator")).child(div().text_size(px(12.)).text_color(rgb(dim())).child(format!("{unread} unread"))));
    if msgs.is_empty() { c = c.child(div().px(px(14.)).py(px(10.)).text_size(px(12.5)).text_color(rgb(dim())).child("Nothing yet. Workers report here when they finish, ask or wait at a prompt.")); }
    for m in msgs {
        let label = KINDS.iter().find(|(k, _)| *k == m.kind).map_or("MAIL", |(_, l)| *l);
        let mut body = div().flex_1().min_w_0().flex().flex_col().gap(px(3.))
            .child(div().flex().gap(px(8.)).child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(kind_color(&m.kind))).child(label))
                .child(div().text_size(px(11.5)).text_color(rgb(dim())).child(format!("{}{}", m.task_id.as_ref().map(|t| format!("{} · ", short_id(t))).unwrap_or_default(), ago(now, m.at)))));
        body = match (&m.kind[..], &m.outcome) {
            ("worker_done", Some(o)) => body.child(div().flex().gap(px(6.)).text_size(px(12.5)).child(div().text_color(rgb(if o == "succeeded" { done() } else { error() })).child(o.clone())).child(div().child(clip(&m.body, 240)))),
            _ => body.child(div().text_size(px(12.5)).text_color(rgb(muted())).child(clip(if m.body.is_empty() { &m.subject } else { &m.body }, 400))),
        };
        if !m.files.is_empty() { body = body.child(div().text_size(px(11.5)).font_family("monospace").text_color(rgb(dim())).child(m.files.join(", "))); }
        if m.kind == "question" {
            body = match &m.resolution {
                Some(r) => body.child(div().text_size(px(12.)).text_color(rgb(dim())).child(format!("answered: {r}"))),
                None if m.options.is_empty() => body.child(div().text_size(px(11.5)).text_color(rgb(dim())).child(format!("answer with: dr orchestration answer --message {} --answer \"<answer>\"", m.id))),
                None => {
                    let mut row = div().flex().flex_wrap().gap(px(6.));
                    for o in &m.options {
                        let (id, a) = (m.id.clone(), o.clone());
                        row = row.child(small(o, Kind::Plain, cx, move |app, _, _| app.rpc("orch.answer", json!({"message": id, "answer": a}))));
                    }
                    body.child(row)
                }
            };
        }
        c = c.child(div().flex().gap(px(10.)).px(px(14.)).py(px(10.)).border_t_1().border_color(theme::border())
            .child(div().size(px(7.)).mt(px(6.)).flex_none().rounded_full().when(!m.handled, |d| d.bg(rgb(accent()))))
            .child(body));
    }
    let _ = tone_color;
    c
}
