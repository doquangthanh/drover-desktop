//! The tab bar of one group: its tabs (terminal tabs as in the top strip, docs as plain chips), "+" and split.

use drover_core::group_tree::SpaceLayout;
use gpui::{Context, Div, MouseButton, div, prelude::*, rgb};
use serde_json::json;

use crate::theme::{self, chrome, dim};
use crate::topbar::{chip_frame, tab_chip};
use crate::ui_scale::px;
use crate::widgets::icon;
use crate::workspace_app::DroverApp;

fn square(name: &str) -> Div {
    div().size(px(24.)).flex_none().flex().items_center().justify_center().rounded(px(6.))
        .hover(|d| d.bg(theme::hover())).child(icon(name, 14., dim()))
}

/// A diff / file / browser tab: title only (the body comes with its own phase). Click shows it, the x closes it.
fn doc_chip(app: &DroverApp, layout: &SpaceLayout, space: &str, group: &str, id: &str, on: bool, cx: &mut Context<DroverApp>) -> Div {
    let title = layout.items.get(id).map(|i| if i.title.is_empty() { i.kind.clone() } else { i.title.clone() }).unwrap_or_else(|| id.to_string());
    let (space_c, group_c, id_c, close_space, close_id) = (space.to_string(), group.to_string(), id.to_string(), space.to_string(), id.to_string());
    let bounds = app.split_bounds.clone();
    crate::tab_drag::chip_drag(chip_frame(on), id, bounds, cx).child(title)
        .when(on, |d| d.child(div().rounded(px(4.)).hover(|d| d.bg(theme::hover())).child(icon("close", 12., dim()))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                app.layout_rpc("layout.close", json!({"space": close_space, "item": close_id}));
            }))))
        .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, _| {
            app.layout_rpc("layout.focus", json!({"space": space_c, "group": group_c, "item": id_c}));
        }))
}

pub fn bar(app: &DroverApp, layout: &SpaceLayout, space: &str, group: &str, tabs: &[String], shown: Option<&str>, cx: &mut Context<DroverApp>) -> Div {
    let mut bar = crate::tab_drag::track(div(), crate::tab_drag::bar_key(group), app.split_bounds.clone()).h(px(36.)).flex_none().flex().items_center().gap(px(3.)).px(px(6.)).overflow_hidden()
        .bg(rgb(chrome())).border_b_1().border_color(theme::border());
    // A tab put away stays out of the bars, as of the top strip.
    for id in tabs.iter().filter(|id| !app.settled.contains(*id)) {
        let on = shown == Some(id.as_str());
        let chip = match app.store.tab(id) {
            Some(t) => crate::tab_drag::chip_drag(tab_chip(app, t, on, cx), id, app.split_bounds.clone(), cx),
            None => doc_chip(app, layout, space, group, id, on, cx),
        };
        bar = bar.child(crate::tab_hover_card::wrap(chip, id, cx));
    }
    let (plus_group, split_group, spacer_group) = (group.to_string(), group.to_string(), group.to_string());
    bar.child(square("plus").on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { cx.stop_propagation(); app.new_tab_in_group(&plus_group); })))
        .child(square("split").on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { cx.stop_propagation(); app.split_group(&split_group); })))
        .child(div().flex_1().h_full().on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| app.focus_group(&spacer_group, cx))))
}
