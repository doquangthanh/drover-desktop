//! Drag a tab chip (tab groups only): reorder in a bar, move to another group, or drop on a group's right / bottom
//! edge to split it. The geometry is `tab_drag_logic`; this file records painted bounds, runs the drag
//! (`drag.rs` calls in) and draws the preview. The daemon does the change (`layout.move` / `layout.split`).

use gpui::{Bounds, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, canvas, div, prelude::*, rgb};
use serde_json::json;

use crate::drag::{Drag, SplitBounds};
use crate::group_focus::leaves;
use crate::tab_drag_logic::{GroupGeom, Rect, Target, drop_target, is_noop, moved_enough, preview_rect, rpc_for};
use crate::theme::{self, accent, fg, raised};
use crate::ui_scale::px;
use crate::workspace_app::DroverApp;

/// Keys in `split_bounds` ("#" cannot start a tab id or a "@space" key).
pub fn group_key(group: &str) -> String { format!("#g|{group}") }
pub fn bar_key(group: &str) -> String { format!("#b|{group}") }
pub fn chip_key(item: &str) -> String { format!("#c|{item}") }

/// Makes `el` report where it was painted under `key`.
pub fn track(el: Div, key: String, bounds: SplitBounds) -> Div {
    el.relative().child(canvas(|_, _, _| {}, move |b: Bounds<Pixels>, _, _, _| { bounds.lock().unwrap().insert(key.clone(), b); })
        .absolute().top_0().left_0().size_full())
}

/// A chip of a group's bar: tracked, and a press on it may turn into a drag (a plain click still selects).
pub fn chip_drag(chip: Div, item: &str, bounds: SplitBounds, cx: &mut Context<DroverApp>) -> Div {
    let item_c = item.to_string();
    track(chip, chip_key(item), bounds).on_mouse_down(MouseButton::Left, cx.listener(move |app, ev: &MouseDownEvent, _, _| {
        if ev.click_count == 1 { app.begin_tab_drag(&item_c, ev) }
    }))
}

fn rect_of(b: &Bounds<Pixels>) -> Rect {
    Rect::new(f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height))
}

impl DroverApp {
    /// Armed on press; it becomes visible and active once the pointer moved (`moved_enough`).
    pub fn begin_tab_drag(&mut self, item: &str, ev: &MouseDownEvent) {
        if !self.groups_on() || self.drag.is_some() { return }
        let p = (f32::from(ev.position.x), f32::from(ev.position.y));
        self.drag = Some(Drag::Tab { item: item.into(), start: p, pos: p, moved: false, target: None });
    }

    /// Painted boxes of the shown space's groups, left/top first (a group not painted yet is left out).
    fn group_geoms(&self) -> Vec<GroupGeom> {
        let Some(layout) = self.space.as_deref().and_then(|s| self.store.space_layout(s)) else { return vec![] };
        let map = self.split_bounds.lock().unwrap();
        leaves(&layout.root).into_iter().filter_map(|(id, tabs, _)| {
            let (body, bar) = (map.get(&group_key(id))?, map.get(&bar_key(id))?);
            let chips = tabs.iter().filter_map(|t| map.get(&chip_key(t)).map(|b| (t.clone(), rect_of(b)))).collect();
            Some(GroupGeom { id: id.into(), body: rect_of(body), bar: rect_of(bar), chips })
        }).collect()
    }

    /// The target is None when it would change nothing (the preview then stays off).
    pub fn tab_drag_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        if ev.pressed_button != Some(MouseButton::Left) { self.drag = None; return cx.notify() } // the release was missed
        let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
        let Some(Drag::Tab { item, start, moved, .. }) = &self.drag else { return };
        let (item, start, was_moved) = (item.clone(), *start, *moved);
        if !was_moved && !moved_enough(start, pos) { return }
        let target = drop_target(pos, &self.group_geoms(), &item).filter(|t| !self.tab_drop_is_noop(t, &item));
        if let Some(Drag::Tab { pos: p, moved, target: tg, .. }) = &mut self.drag { (*p, *moved, *tg) = (pos, true, target) }
        cx.notify();
    }

    fn tab_drop_is_noop(&self, t: &Target, item: &str) -> bool {
        let Some(layout) = self.space.as_deref().and_then(|s| self.store.space_layout(s)) else { return true };
        match leaves(&layout.root).into_iter().find(|(_, tabs, _)| tabs.iter().any(|x| x == item)) {
            Some((g, tabs, _)) => is_noop(t, g, tabs.iter().position(|x| x == item).unwrap_or(0), tabs.len()),
            None => true,
        }
    }

    /// Release: drop it (RPC) when there is a real target. A press without movement is just a click.
    pub fn tab_drag_end(&mut self, item: &str, target: Option<Target>) {
        let (Some(space), Some(t)) = (self.space.clone(), target) else { return };
        let (method, params) = rpc_for(&t, &space, item);
        self.layout_rpc(method, params);
    }

    /// Escape during a drag. True when there was one to cancel.
    pub fn cancel_tab_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let on = matches!(self.drag, Some(Drag::Tab { .. }));
        if on { self.drag = None; cx.notify() }
        on
    }

    /// Terminal tab menu: move the tab into a new group right / below its own.
    pub fn move_tab_to_split(&mut self, tab: &str, direction: &str) {
        let Some(space) = self.space.clone() else { return };
        let Some(group) = self.store.space_layout(&space).and_then(|l| l.group_of(tab)) else { return };
        self.layout_rpc("layout.split", json!({"space": space, "item": tab, "group": group, "direction": direction}));
    }

    /// Terminal tab menu: split the tab's focused pane (the pane-header split).
    pub fn split_tab_terminal(&mut self, tab: &str, direction: &str) {
        let pane = self.store.tab(tab).and_then(|t| t.focused.clone());
        if let Some(pane) = pane { self.split(&pane, direction) }
    }
}

/// Drop preview (tinted zone or insert line) and the ghost chip at the pointer, while a tab is dragged.
pub fn overlay(app: &DroverApp) -> Option<Div> {
    let Some(Drag::Tab { item, pos, moved: true, target, .. }) = &app.drag else { return None };
    let zone = target.as_ref().and_then(|t| preview_rect(t, &app.group_geoms(), item));
    let title = app.store.tab(item).map(|t| t.name.clone())
        .or_else(|| app.space.as_deref().and_then(|s| app.store.space_layout(s)).and_then(|l| l.items.get(item)).map(|i| i.title.clone()))
        .unwrap_or_default();
    let at = |x: f32, y: f32| div().absolute().left(gpui::px(x)).top(gpui::px(y));
    let mut root = div().absolute().top_0().left_0().size_full();
    if let Some(r) = zone {
        root = root.child(at(r.x, r.y).w(gpui::px(r.w)).h(gpui::px(r.h)).rounded(px(6.)).bg(rgb(accent())).opacity(0.28));
    }
    Some(root.child(at(pos.0 + 12., pos.1 + 12.).h(px(26.)).px(px(10.)).flex().items_center().rounded(px(7.)).border_1()
        .border_color(theme::border2()).bg(rgb(raised())).text_color(rgb(fg())).text_size(px(12.5)).opacity(0.9).child(title)))
}
