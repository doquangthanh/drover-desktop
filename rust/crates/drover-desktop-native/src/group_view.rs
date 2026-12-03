//! The space's tab groups as nested flex boxes (the daemon's `space_layout`): a split draws two sides around a
//! gutter (drag = `layout.set_ratio` on release, double click = 0.5); a group draws its bar and its shown tab.
//! A terminal tab keeps its own inner splits (`layout_view::node_view`). The focused group has an accent bar on top.

use drover_core::group_tree::{GNode, SpaceLayout};
use drover_core::layout_tree::Dir;
use gpui::{AnyElement, Context, Div, MouseButton, div, prelude::*, rgb};

use crate::drag::{Drag, Scope, bounds_key};
use crate::group_bar;
use crate::group_focus::shown_tab;
use crate::layout_view::{gutter, node_view, split_frame};
use crate::theme::{self, accent, dim, pane};
use crate::ui_scale::px;
use crate::workspace_app::DroverApp;

pub fn body(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    let body = div().flex().flex_1().min_h_0().min_w_0().p(px(8.));
    let Some(space) = app.space.clone() else { return body };
    match app.store.space_layout(&space) {
        Some(layout) => body.child(node(app, layout, &space, &layout.root, String::new(), cx)),
        None => body,
    }
}

fn node(app: &DroverApp, layout: &SpaceLayout, space: &str, n: &GNode, path: String, cx: &mut Context<DroverApp>) -> AnyElement {
    match n {
        GNode::Group { group, tabs, active } => group_box(app, layout, space, group, tabs, active.as_deref(), cx),
        GNode::Split { split, ratio, a, b } => {
            let row = matches!(split, Dir::Row);
            let scope = Scope::Outer(space.to_string());
            let shown = app.shown_ratio(&scope.key(), &path, *ratio).clamp(0.05, 0.95) as f32;
            let (space_c, path_c, dir) = (space.to_string(), path.clone(), *split);
            let gutter = gutter(row).on_mouse_down(MouseButton::Left, cx.listener(move |app, ev: &gpui::MouseDownEvent, _, cx| {
                if ev.click_count >= 2 {
                    app.save_outer_ratio(&space_c, &path_c, 0.5);
                    cx.stop_propagation();
                } else {
                    app.start_drag(Drag::Split { scope: Scope::Outer(space_c.clone()), path: path_c.clone(), dir, ratio: shown as f64 }, cx);
                }
            }));
            split_frame(row, bounds_key(&scope.key(), &path), app.split_bounds.clone(), shown,
                node(app, layout, space, a, format!("{path}a"), cx), gutter, node(app, layout, space, b, format!("{path}b"), cx))
        }
    }
}

fn group_box(app: &DroverApp, layout: &SpaceLayout, space: &str, group: &str, tabs: &[String], active: Option<&str>, cx: &mut Context<DroverApp>) -> AnyElement {
    let shown = shown_tab(tabs, active);
    let focused = layout.focused == group;
    let content = match shown {
        Some(tab) => match app.store.tab_view(tab) {
            Some(n) => node_view(app, &n, tab, String::new(), cx),
            None => crate::doc_tabs_view::body(app, layout, group, tab, cx).unwrap_or_else(|| stub(layout, group, tab, cx)),
        },
        None => stub(layout, group, "", cx),
    };
    crate::tab_drag::track(div(), crate::tab_drag::group_key(group), app.split_bounds.clone())
        .flex().flex_col().flex_1().min_w_0().min_h_0().rounded(px(10.)).overflow_hidden().bg(rgb(pane()))
        .border_1().border_color(theme::border())
        .child(div().h(px(2.)).flex_none().when(focused, |d| d.bg(rgb(accent()))))
        .child(group_bar::bar(app, layout, space, group, tabs, shown, cx))
        .child(div().flex().flex_1().min_w_0().min_h_0().child(content))
        .into_any_element()
}

/// What a group shows for a browser tab (its renderer is phase 8), a gone tab or no tab at all.
fn stub(layout: &SpaceLayout, group: &str, item: &str, cx: &mut Context<DroverApp>) -> AnyElement {
    let text = match layout.items.get(item) {
        Some(i) => format!("{} tab \"{}\" is not shown by this version yet", i.kind, i.title),
        None if item.is_empty() => "Press / to open an agent or file here (or + for a new terminal)".to_string(),
        None => "This tab is gone".to_string(),
    };
    let group = group.to_string();
    div().flex().flex_1().items_center().justify_center().text_size(px(12.5)).text_color(rgb(dim())).child(text)
        .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| app.focus_group(&group, cx)))
        .into_any_element()
}
