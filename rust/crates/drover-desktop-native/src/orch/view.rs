//! The Runs view: the runs on the left; on the right the shown run with what needs you, its coordinator, tasks and mail.

use gpui::{Context, Div, FontWeight, MouseButton, div, prelude::*, rgb};

use super::logic::{Chip, Tone, clip, needs_you, run_state, short_id, sort_runs, task_chip, active_dispatch, NeedsYou};
use super::pane_states;
use super::types::{Run, Task};
use crate::theme::{self, blocked, dim, done, error, muted, working};
use crate::ui_scale::px;
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

pub fn tone_color(t: Tone) -> u32 {
    match t { Tone::Done => done(), Tone::Working => working(), Tone::Needs => blocked(), Tone::Pending => dim(), Tone::Blocked => 0xb48ef0, Tone::Failed => error() }
}

pub fn dot(t: Tone) -> Div {
    let d = div().size(px(9.)).flex_none().rounded_full();
    if t == Tone::Pending { d.border_1().border_color(rgb(tone_color(t))) } else { d.bg(rgb(tone_color(t))) }
}

pub fn card() -> Div {
    div().flex().flex_col().rounded(px(10.)).border_1().border_color(theme::border()).bg(rgb(theme::card()))
}

pub fn chip_el(c: &Chip) -> Div {
    div().flex().items_center().flex_wrap().gap(px(6.)).child(dot(c.tone))
        .child(div().text_color(rgb(tone_color(c.tone))).child(c.label.clone()))
        .when(!c.note.is_empty(), |d| d.child(div().text_size(px(11.)).text_color(rgb(dim())).child(c.note.clone())))
}

pub fn body(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    if app.orch.supported == Some(false) {
        return ui::note("This drover-server is too old for Runs. Update it, then open this view again.", false);
    }
    if !app.orch.enabled {
        return off(app, cx);
    }
    ui::split(300., list(app, cx), detail(app, cx))
}

fn off(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    let waiting = app.orch.turning_on;
    div().flex().flex_1().justify_center().pt(px(48.)).child(
        card().w(px(520.)).p(px(20.)).gap(px(10.))
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Runs are off"))
            .child(div().text_size(px(12.5)).text_color(rgb(muted())).child("A run is one goal that a coordinator agent splits into tasks with dependencies; supervised worker agents do them in their own worktrees and report back. It is experimental, so it is off until you turn it on."))
            .child(div().flex().child(ui::button(if waiting { "Turning on…" } else { "Turn on Runs" }, Kind::Primary).when(waiting, |b| b.opacity(0.45))
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| { if !app.orch.turning_on { app.orch_enable(); } cx.notify(); }))))
            .child(div().text_size(px(12.)).text_color(rgb(dim())).child("This sets orchestration.enabled = true in settings.toml.")),
    )
}

fn list(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    let states = pane_states(app);
    let runs = sort_runs(&app.orch.snap, &states);
    let shown = app.orch_run_id();
    let mut col = div().flex().flex_col().gap(px(6.)).p(px(10.)).flex_1().min_h_0().overflow_hidden()
        .child(ui::button("+ New run", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(|app, _, window, cx| app.orch_new_run_open(window, cx))));
    if runs.is_empty() {
        col = col.child(div().p(px(8.)).text_size(px(12.)).text_color(rgb(dim())).child("No runs yet. A run is one goal that a coordinator agent splits into tasks for worker agents."));
    }
    for r in runs {
        let st = run_state(&r, &app.orch.snap, &states);
        let on = shown.as_deref() == Some(r.id.as_str());
        let id = r.id.clone();
        col = col.child(div().flex().flex_col().gap(px(3.)).px(px(11.)).py(px(9.)).rounded(px(9.)).border_1()
            .border_color(if on { rgb(theme::accent()) } else { theme::border().into() })
            .when(on, |d| d.bg(theme::selected())).when(!on, |d| d.hover(|d| d.bg(theme::hover())))
            .child(div().flex().items_center().gap(px(8.)).child(dot(st.tone))
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(clip(r.objective.lines().next().unwrap_or(""), 60))))
            .child(div().text_size(px(11.5)).text_color(rgb(if st.tone == Tone::Needs { blocked() } else { dim() })).child(st.line))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { app.orch_select_run(id.clone()); cx.notify(); })));
    }
    col
}

fn small(label: &str, cx: &mut Context<DroverApp>, on: impl Fn(&mut DroverApp, &mut gpui::Window, &mut Context<DroverApp>) + 'static) -> Div {
    ui::button(label, Kind::Plain).h(px(26.)).px(px(9.)).text_size(px(12.)).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, w, cx| { on(app, w, cx); cx.notify(); }))
}

fn detail(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    let Some(run_id) = app.orch_run_id() else { return ui::note("Start a run to see its tasks here.", false) };
    let Some(run) = app.orch.snap.runs.iter().find(|r| r.id == run_id).cloned() else { return ui::note("Start a run to see its tasks here.", false) };
    let states = pane_states(app);
    let st = run_state(&run, &app.orch.snap, &states);
    let needs = needs_you(&run.id, &app.orch.snap, &states);
    let tasks: Vec<Task> = app.orch.snap.tasks.iter().filter(|t| t.run == run.id).cloned().collect();
    let mut col = div().flex().flex_col().gap(px(14.)).p(px(20.)).child(head(app, &run, &st.label, st.tone, &states, cx));
    if needs.count() > 0 { col = col.child(needs_card(&needs, cx)); }
    col = col.child(coordinator(app, &run, cx));
    if let Some(task) = app.orch.task.as_ref().and_then(|id| tasks.iter().find(|t| &t.id == id)) { col = col.child(super::view_task::panel(app, task, &run, cx)); }
    col = col.child(table(app, &tasks, cx)).child(super::view_task::mail(app, cx));
    div().flex().flex_col().flex_1().min_h_0().child(div().id("runs-detail").flex_1().min_h_0().overflow_y_scroll().child(col))
}

fn head(app: &DroverApp, run: &Run, label: &str, tone: Tone, states: &super::logic::States, cx: &mut Context<DroverApp>) -> Div {
    let alive = run.coordinator.as_ref().is_some_and(|c| states.contains_key(c));
    let (rid, rid2, rid3) = (run.id.clone(), run.id.clone(), run.id.clone());
    let buttons = div().flex().flex_wrap().items_center().gap(px(8.))
        .child(ui::button("Nudge coordinator", Kind::Plain).when(!alive, |b| b.opacity(0.45))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { app.orch_nudge(&rid); cx.notify(); })))
        .child(ui::button(if app.orch.stop_ask { "Click again to stop everything" } else { "Stop all" }, if app.orch.stop_ask { Kind::Danger } else { Kind::Plain })
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { app.orch_stop_all(&rid2); cx.notify(); })))
        .child(ui::button("⋯", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| { app.orch.menu = !app.orch.menu; cx.notify(); })));
    let mut menu = div().flex().flex_wrap().gap(px(6.));
    if app.orch.menu {
        let r = rid3.clone();
        menu = if run.status == "active" {
            let r2 = rid3.clone();
            menu.child(small("Mark run done", cx, move |a, _, _| a.orch_set_status(&r, "done"))).child(small("Cancel run", cx, move |a, _, _| a.orch_set_status(&r2, "cancelled")))
        } else {
            menu.child(small("Reopen run", cx, move |a, _, _| a.orch_set_status(&r, "active")))
        };
        menu = menu.child(small(if app.orch.forget_ask { "Click again: forget all tasks" } else { "Forget all tasks…" }, cx, |a, _, _| a.orch_forget()));
    }
    let objective = run.objective.clone();
    let first = objective.lines().next().unwrap_or("").to_string();
    div().flex().flex_col().gap(px(8.))
        .child(div().flex().items_center().flex_wrap().gap(px(10.))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(first))
            .child(div().px(px(9.)).rounded(px(10.)).border_1().border_color(rgb(tone_color(tone))).text_size(px(12.)).text_color(rgb(tone_color(tone))).child(label.to_string()))
            .child(div().text_size(px(11.)).text_color(rgb(dim())).child(short_id(&run.id))))
        .when(objective.contains('\n'), |d| d.child(div().text_size(px(12.5)).text_color(rgb(muted())).child(objective.clone())))
        .child(buttons)
        .child(menu)
}

fn needs_card(n: &NeedsYou, cx: &mut Context<DroverApp>) -> Div {
    let mut c = card().border_color(theme::tint(blocked(), 0.45))
        .child(div().flex().items_center().gap(px(8.)).px(px(14.)).py(px(9.)).font_weight(FontWeight::MEDIUM).child(dot(Tone::Needs)).child("Needs you"));
    for (_, task, pane) in &n.prompts {
        let p = pane.clone();
        c = c.child(div().flex().items_center().flex_wrap().gap(px(12.)).px(px(14.)).py(px(10.)).border_t_1().border_color(theme::border())
            .child(div().w(px(62.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(blocked())).child("PROMPT"))
            .child(div().flex_1().min_w_0().text_size(px(12.5)).child(format!("{} waits at a permission prompt", task.title)))
            .child(ui::button("Answer in pane", Kind::Primary).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, w, cx| app.orch_open_pane(p.clone(), w, cx)))));
    }
    for (gate, task) in &n.gates {
        let mut row = div().flex().items_center().flex_wrap().gap(px(10.)).px(px(14.)).py(px(10.)).border_t_1().border_color(theme::border())
            .child(div().w(px(62.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xb48ef0)).child("GATE"))
            .child(div().flex_1().min_w_0().text_size(px(12.5)).child(match task { Some(t) => format!("{} is blocked: {}", t.title, gate.question), None => gate.question.clone() }));
        if gate.options.is_empty() {
            row = row.child(div().text_size(px(11.5)).font_family("monospace").text_color(rgb(dim())).child(format!("dr orchestration gate-resolve --id {} --resolution <answer>", gate.id)));
        }
        for o in &gate.options {
            let (id, answer) = (gate.id.clone(), o.clone());
            row = row.child(ui::button(o, Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                app.rpc("orch.gate_resolve", serde_json::json!({"id": id, "resolution": answer}));
                cx.notify();
            })));
        }
        c = c.child(row);
    }
    c
}

fn coordinator(app: &DroverApp, run: &Run, cx: &mut Context<DroverApp>) -> Div {
    let pane = run.coordinator.as_ref().and_then(|id| app.store.pane(id));
    let (tone, text) = match pane {
        Some(p) if p.state == "blocked" => (Tone::Needs, format!("{} · waits at a prompt", p.name)),
        Some(p) if p.state == "working" => (Tone::Working, format!("{} · working", p.name)),
        Some(p) => (Tone::Pending, format!("{} · ended its turn, wakes on the next mail", p.name)),
        None => (Tone::Pending, "not running".to_string()),
    };
    let id = pane.map(|p| p.id.clone());
    card().flex_row().items_center().gap(px(12.)).px(px(14.)).py(px(11.)).child(dot(tone))
        .child(div().flex_1().min_w_0().text_size(px(12.5)).child(div().flex().gap(px(6.)).child(div().font_weight(FontWeight::MEDIUM).child("Coordinator")).child(div().text_color(rgb(dim())).child(text))))
        .when_some(id, |d, id| d.child(small("Open pane", cx, move |app, w, cx| app.orch_open_pane(id.clone(), w, cx))))
}

fn table(app: &DroverApp, tasks: &[Task], cx: &mut Context<DroverApp>) -> Div {
    if tasks.is_empty() {
        return card().p(px(14.)).text_size(px(12.5)).text_color(rgb(dim())).child("No tasks yet. The coordinator adds them with `dr orchestration task-create`.");
    }
    let states = pane_states(app);
    let snap = &app.orch.snap;
    let title = |id: &str| snap.tasks.iter().find(|t| t.id == id).map_or_else(|| short_id(id), |t| t.title.clone());
    let head = div().flex().gap(px(10.)).px(px(12.)).py(px(8.)).text_size(px(12.)).text_color(rgb(dim()))
        .child(div().w(px(210.)).flex_none().child("Task")).child(div().w(px(150.)).flex_none().child("Depends on"))
        .child(div().w(px(170.)).flex_none().child("Status")).child(div().w(px(140.)).flex_none().child("Worker")).child(div().flex_1().child("Last result"));
    let mut t = card().overflow_hidden().child(head);
    for task in tasks {
        let chip = task_chip(task, snap, &states);
        let d = active_dispatch(snap, task).or_else(|| snap.dispatches.iter().filter(|d| d.task == task.id).next_back());
        let pane_name = d.and_then(|d| d.pane.as_ref()).and_then(|p| app.store.pane(p)).map(|p| p.name.clone());
        let worker = match d { Some(d) => div().flex().flex_col().child(div().child(pane_name.unwrap_or_else(|| "(closed)".into()))).child(div().text_size(px(11.)).text_color(rgb(dim())).child(d.agent.clone())),
                               None => div().text_color(rgb(dim())).child("not started") };
        let result = match (&task.outcome, &task.reason) {
            (Some(o), _) => div().flex().gap(px(6.)).child(div().text_color(rgb(if o == "succeeded" { done() } else { error() })).child(o.clone())).child(div().text_color(rgb(dim())).child(clip(&task.summary, 70))),
            (None, Some(r)) => div().text_color(rgb(dim())).child(r.clone()),
            _ => div().text_color(rgb(dim())).child("none yet"),
        };
        let id = task.id.clone();
        let on = app.orch.task.as_deref() == Some(task.id.as_str());
        t = t.child(div().flex().items_start().gap(px(10.)).px(px(12.)).py(px(9.)).border_t_1().border_color(theme::border()).text_size(px(12.5))
            .when(on, |d| d.bg(theme::selected())).when(!on, |d| d.hover(|d| d.bg(theme::hover())))
            .child(div().w(px(210.)).flex_none().flex().flex_col().child(div().font_weight(FontWeight::MEDIUM).child(task.title.clone())).child(div().text_size(px(11.)).text_color(rgb(dim())).child(short_id(&task.id))))
            .child(div().w(px(150.)).flex_none().text_color(rgb(dim())).child(if task.deps.is_empty() { "none".to_string() } else { task.deps.iter().map(|d| title(d)).collect::<Vec<_>>().join(", ") }))
            .child(div().w(px(170.)).flex_none().child(chip_el(&chip)))
            .child(div().w(px(140.)).flex_none().child(worker))
            .child(div().flex_1().min_w_0().child(result))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { app.orch_select_task(Some(id.clone())); cx.notify(); })));
    }
    t
}
