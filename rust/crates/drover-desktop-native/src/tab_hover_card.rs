//! The card that appears under a tab chip of a group's bar (behind `[desktop_ui] tab_groups`): full title, kind,
//! program (agent kind / command / file path / URL) and state. It shows after the pointer rested on a chip for
//! 400 ms, and at once when the pointer comes from a neighbour chip while the card was just visible.

use std::time::{Duration, Instant};

use drover_core::group_tree::Item;
use gpui::{Context, Div, div, prelude::*, rgb};

use crate::theme::{self, dim, fg, muted, raised, UI_FONT};
use crate::tab_drag::chip_key;
use crate::ui_scale::px;
use crate::widgets::{kind_icon, state_mark};
use crate::workspace_app::DroverApp;

pub const DELAY: Duration = Duration::from_millis(400);
/// How long after the card went away a chip still gets it without the delay.
pub const WARM: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct Hover {
    item: Option<String>,
    since: Option<Instant>,
    instant: bool,
    last_visible: Option<Instant>,
}

impl Hover {
    pub fn enter(&mut self, item: &str, now: Instant) {
        self.instant = self.last_visible.is_some_and(|t| now.saturating_duration_since(t) < WARM);
        self.item = Some(item.to_string());
        self.since = Some(now);
    }

    /// The pointer left `item` (ignored when it already moved on to another chip).
    pub fn leave(&mut self, item: &str, now: Instant) {
        if self.item.as_deref() != Some(item) { return }
        if self.visible(now).is_some() { self.last_visible = Some(now) }
        self.item = None;
    }

    /// The chip whose card is shown at `now`.
    pub fn visible(&self, now: Instant) -> Option<&str> {
        let (item, since) = (self.item.as_deref()?, self.since?);
        (self.instant || now.saturating_duration_since(since) >= DELAY).then_some(item)
    }
}

/// What the card says.
#[derive(Debug, PartialEq, Default)]
pub struct Info {
    pub title: String,
    pub kind: String,
    pub program: String,
    pub state: String,
    pub exit_code: Option<i64>,
}

/// A diff / file / browser tab: its title and the path or URL in its props.
pub fn doc_info(id: &str, item: &Item) -> Info {
    let prop = |k: &str| item.props.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let program = [prop("path"), prop("url")].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
    Info { title: if item.title.is_empty() { id.to_string() } else { item.title.clone() }, kind: item.kind.clone(), program, ..Default::default() }
}

/// A terminal tab: its name, and what its lead pane runs (the agent kind, else the command).
pub fn terminal_info(tab_name: &str, pane_kind: &str, command: &str, state: &str, exit_code: Option<i64>) -> Info {
    let program = if pane_kind != "shell" && !pane_kind.is_empty() { pane_kind } else { command };
    Info { title: tab_name.to_string(), kind: if pane_kind.is_empty() { "shell".into() } else { pane_kind.to_string() }, program: program.to_string(), state: state.to_string(), exit_code }
}

fn info_of(app: &DroverApp, id: &str) -> Option<Info> {
    if let Some(t) = app.store.tab(id) {
        let lead = app.store.panes.iter().filter(|p| p.tab_id == id).max_by_key(|p| (p.kind != "shell", drover_proto::store::urgency(&p.state)));
        return Some(terminal_info(&t.name, lead.map_or("", |p| p.kind.as_str()), lead.map_or("", |p| p.command.as_str()), lead.map_or("", |p| p.state.as_str()), lead.and_then(|p| p.exit_code)));
    }
    let item = app.space.as_deref().and_then(|s| app.store.space_layout(s))?.items.get(id)?;
    Some(doc_info(id, item))
}

/// Wraps a chip so the pointer entering / leaving it drives the card.
pub fn wrap(chip: Div, id: &str, cx: &mut Context<DroverApp>) -> impl IntoElement {
    let id_c = id.to_string();
    div().id(gpui::SharedString::from(format!("hv-{id}"))).flex_none().flex().child(chip)
        .on_hover(cx.listener(move |app, hovered: &bool, _, cx| {
            let now = Instant::now();
            if *hovered {
                app.nav.hover.enter(&id_c, now);
                // Repaint once the delay is over (nothing else would).
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(DELAY + Duration::from_millis(20)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                }).detach();
            } else {
                app.nav.hover.leave(&id_c, now);
            }
            cx.notify();
        }))
}

pub fn overlay(app: &DroverApp) -> Option<Div> {
    if app.drag.is_some() { return None }
    let id = app.nav.hover.visible(Instant::now())?;
    let info = info_of(app, id)?;
    let at = app.split_bounds.lock().unwrap().get(&chip_key(id)).copied()?;
    let row = |label: &str, text: String| div().flex().gap(px(8.)).text_size(px(11.5)).child(div().w(px(52.)).flex_none().text_color(rgb(dim())).child(label.to_string())).child(div().min_w_0().text_color(rgb(muted())).child(text));
    let mut card = div().absolute().left(at.origin.x).top(at.origin.y + at.size.height + px(6.)).max_w(px(360.)).p(px(10.)).flex().flex_col().gap(px(5.))
        .rounded(px(8.)).border_1().border_color(theme::border2()).bg(rgb(raised())).shadow_lg().font_family(UI_FONT)
        .child(div().flex().items_center().gap(px(7.)).text_size(px(12.5)).text_color(rgb(fg())).child(kind_icon(&info.kind)).child(info.title.clone()))
        .child(row("Kind", info.kind.clone()));
    if !info.program.is_empty() { card = card.child(row("Program", info.program.clone())) }
    if !info.state.is_empty() {
        card = card.child(div().flex().items_center().gap(px(8.)).text_size(px(11.5)).child(div().w(px(52.)).flex_none().text_color(rgb(dim())).child("State"))
            .child(state_mark(&info.state, info.exit_code, gpui::SharedString::from(format!("hvs-{id}")))).child(div().text_color(rgb(muted())).child(info.state.clone())));
    }
    Some(div().absolute().top_0().left_0().size_full().child(card))
}

#[cfg(test)]
#[path = "tab_hover_card_tests.rs"]
mod tests;
