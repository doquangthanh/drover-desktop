//! The "New run" dialog: the objective, the folder, which agents run it and where the workers work.

use gpui::{Context, Div, FontWeight, MouseButton, div, prelude::*, rgb, rgba};

use crate::theme::{self, dim, fg, muted, UI_FONT};
use crate::ui_scale::px;
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

pub const AGENTS: [&str; 2] = ["claude", "codex"];
pub const PLACES: [(&str, &str); 2] = [("new-child", "A new worktree each"), ("current", "In the folder itself")];

/// A labelled button that moves to the next choice when clicked.
fn cycle(label: &str, value: &str, cx: &mut Context<DroverApp>, next: impl Fn(&mut DroverApp) + 'static) -> Div {
    div().flex_1().flex().flex_col().gap(px(4.))
        .child(div().text_size(px(12.)).text_color(rgb(muted())).child(label.to_string()))
        .child(div().h(px(30.)).px(px(10.)).flex().items_center().rounded(px(7.)).border_1().border_color(theme::border2()).text_size(px(12.5))
            .text_color(rgb(fg())).hover(|d| d.bg(theme::hover())).child(format!("{value}  ⟳"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { next(app); cx.notify(); })))
}

pub fn overlay(app: &DroverApp, cx: &mut Context<DroverApp>) -> Option<Div> {
    let d = app.orch.dialog.as_ref()?;
    let busy = d.busy;
    let card = div().w(px(600.)).p(px(22.)).flex().flex_col().gap(px(10.)).rounded(px(12.)).bg(rgb(theme::card()))
        .border_1().border_color(theme::border2()).shadow_lg().font_family(UI_FONT)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().flex().items_center()
            .child(div().flex_1().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg())).child("New run"))
            .child(div().text_size(px(12.)).text_color(rgb(dim())).child("Esc")))
        .child(div().text_size(px(12.)).text_color(rgb(muted())).child("Objective (Ctrl+Enter starts)"))
        .child(div().h(px(100.)).child(d.objective.clone()))
        .child(div().text_size(px(12.)).text_color(rgb(dim())).child("The coordinator turns this into tasks with dependencies and starts a worker for each task that is ready."))
        .child(div().text_size(px(12.)).text_color(rgb(muted())).child("Folder (the repo the work happens in)"))
        .child(div().h(px(32.)).child(d.repo.clone()))
        .child(div().flex().gap(px(10.))
            .child(cycle("Coordinator", AGENTS[d.agent], cx, |a| if let Some(d) = a.orch.dialog.as_mut() { d.agent = (d.agent + 1) % AGENTS.len() }))
            .child(cycle("Workers", AGENTS[d.worker], cx, |a| if let Some(d) = a.orch.dialog.as_mut() { d.worker = (d.worker + 1) % AGENTS.len() }))
            .child(cycle("Where workers run", PLACES[d.place].1, cx, |a| if let Some(d) = a.orch.dialog.as_mut() { d.place = (d.place + 1) % PLACES.len() })))
        .child(div().text_size(px(12.)).text_color(rgb(dim())).child("Every permission prompt still comes to you. Nothing is pushed and no pull request is opened."))
        .child(div().flex().items_center().gap(px(8.)).pt(px(4.))
            .child(div().flex_1().text_size(px(12.)).text_color(rgb(dim())).child("Creates a run and starts the coordinator"))
            .child(ui::button("Cancel", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| app.orch_new_run_close(cx))))
            .child(ui::button(if busy { "Starting…" } else { "Start run" }, Kind::Primary).when(busy, |b| b.opacity(0.45))
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| app.orch_new_run_start(cx)))));
    Some(div().absolute().top_0().left_0().size_full().flex().items_center().justify_center().bg(rgba(0x00000073))
        .occlude().child(card)
        .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| app.orch_new_run_close(cx))))
}
