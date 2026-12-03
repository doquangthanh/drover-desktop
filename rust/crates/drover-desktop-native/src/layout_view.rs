//! A tab's split layout as nested flex boxes; each leaf is a pane frame with its terminal canvas.
//! The canvas sizes its pane to the frame (pane.resize when cols x rows change) and, for the focused pane,
//! registers the input method handler so composed text reaches the agent.

use alacritty_terminal::grid::Dimensions;
use drover_proto::client::Command;
use drover_proto::wire::{Dir, Node};
use gpui::{AnyElement, Bounds, Context, Div, ElementInputHandler, MouseButton, Pixels, canvas, div, prelude::*, relative, rgb};
use crate::ui_scale::px;
use serde_json::json;

use crate::terminal_paint;
use crate::theme::{self, accent, dim, pane};
use crate::widgets::{icon, kind_icon, short_path, state_mark};
use crate::workspace_app::DroverApp;

pub fn tab_body(app: &DroverApp, cx: &mut Context<DroverApp>) -> Div {
    if app.groups_on() {
        return crate::group_view::body(app, cx);
    }
    let body = div().flex().flex_1().min_h_0().min_w_0().p(px(8.));
    match app.tab.clone().and_then(|t| app.store.tab_view(&t).map(|n| (t, n))) {
        Some((tab, node)) => body.child(node_view(app, &node, &tab, String::new(), cx)),
        None if app.connected && app.store.spaces.is_empty() => body.items_center().justify_center().child(welcome(cx)),
        None => body.items_center().justify_center().text_color(rgb(dim()))
            .child(if app.connected { "No terminal in this space yet" } else { "Waiting for drover-server…" }),
    }
}

/// The first screen, before any space exists (Herdr's welcome): what a space, tab and pane are, and where to start.
fn welcome(cx: &mut Context<DroverApp>) -> gpui::Div {
    let line = |t: &str| div().text_size(px(12.5)).text_color(rgb(crate::theme::muted())).child(t.to_string());
    div().w(px(440.)).p(px(26.)).flex().flex_col().gap(px(10.)).rounded(px(12.)).bg(rgb(crate::theme::card())).border_1().border_color(crate::theme::border2())
        .child(div().text_size(px(17.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::fg())).child("Welcome to Drover"))
        .child(line("A space holds work on one machine, usually one repo. Each space has tabs; split a tab into panes to put terminals side by side."))
        .child(line("Agents (Claude, Codex, …) show their state in the sidebar: working, needs you, done."))
        .child(div().flex().pt(px(4.)).child(crate::views::ui::button("New space", crate::views::ui::Kind::Primary)
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|app, _, _, cx| app.new_space(cx)))))
        .child(div().text_size(px(11.5)).text_color(rgb(dim())).child("Ctrl+Shift+P: all commands · Ctrl+K Ctrl+S: keyboard shortcuts"))
}

/// A split draws its two sides around a gutter: drag it to resize, double-click to even it out (drag.rs).
pub(crate) fn node_view(app: &DroverApp, node: &Node, tab: &str, path: String, cx: &mut Context<DroverApp>) -> AnyElement {
    match node {
        Node::Pane { pane } => match app.stopped.iter().find(|s| &s.id == pane).filter(|_| app.store.pane(pane).is_none()) {
            Some(s) => crate::stopped::card(s, cx).into_any_element(),
            None => pane_frame(app, pane, false, cx).into_any_element(),
        },
        Node::Split { split, ratio, a, b } => {
            let row = matches!(split, Dir::Row);
            let shown = app.shown_ratio(tab, &path, *ratio).clamp(0.05, 0.95) as f32;
            let (t, p, dir) = (tab.to_string(), path.clone(), *split);
            let gutter = gutter(row).on_mouse_down(MouseButton::Left, cx.listener(move |app, ev: &gpui::MouseDownEvent, _, cx| {
                if ev.click_count >= 2 {
                    app.save_ratio(&t, &p, 0.5);
                    cx.stop_propagation();
                } else {
                    app.start_drag(crate::drag::Drag::Split { scope: crate::drag::Scope::Inner(t.clone()), path: p.clone(), dir, ratio: shown as f64 }, cx);
                }
            }));
            split_frame(row, crate::drag::bounds_key(tab, &path), app.split_bounds.clone(), shown,
                node_view(app, a, tab, format!("{path}a"), cx), gutter, node_view(app, b, tab, format!("{path}b"), cx))
        }
    }
}

/// The 8 px strip between two sides of a split; the caller adds the mouse handler (drag.rs).
pub fn gutter(row: bool) -> Div {
    div().flex_shrink_0().when(row, |d| d.w(px(8.)).cursor_col_resize()).when(!row, |d| d.h(px(8.)).cursor_row_resize())
        .hover(|d| d.bg(theme::hover()))
}

/// Two sides around a gutter; the frame reports where it was painted under `key` (drag.rs `bounds_key`).
pub fn split_frame(row: bool, key: String, bounds: crate::drag::SplitBounds, ratio: f32, a: AnyElement, gutter: Div, b: AnyElement) -> AnyElement {
    let first = div().flex().min_w_0().min_h_0().flex_basis(relative(ratio)).flex_shrink_0().child(a);
    let second = div().flex().flex_1().min_w_0().min_h_0().child(b);
    div().relative().flex().flex_1().min_w_0().min_h_0().when(row, |d| d.flex_row()).when(!row, |d| d.flex_col())
        .child(canvas(|_, _, _| {}, move |b: Bounds<Pixels>, _, _, _| { bounds.lock().unwrap().insert(key.clone(), b); })
            .absolute().top_0().left_0().size_full())
        .child(first).child(gutter).child(second).into_any_element()
}

/// `bare`: only the terminal (the Files view's agent dock has its own header).
pub fn pane_frame(app: &DroverApp, pane_id: &str, bare: bool, cx: &mut Context<DroverApp>) -> Div {
    let (name, state, kind, cwd, exit) = app.store.pane(pane_id)
        .map(|p| (p.name.clone(), p.state.clone(), p.kind.clone(), p.cwd.clone(), p.exit_code)).unwrap_or_default();
    let focused = app.focused.as_deref() == Some(pane_id);
    let id = pane_id.to_string();
    let (screens, tf, switched, sizes) = (app.screens.clone(), app.term_font.clone(), app.switched_at.clone(), app.sizes.clone());
    let graphics = app.graphics.clone();
    let (commands, cursor_at, focus) = (app.client.commands.clone(), app.cursor_bounds.clone(), app.term_focus.clone());
    let marked = if focused { app.marked.clone() } else { None };
    let link = app.hover_link.as_ref().filter(|l| l.pane == pane_id).map(|l| (l.line, l.cols.clone()));
    let on_link = link.is_some();
    let term_bounds = app.term_bounds.clone();
    let resize_sent = app.resize_sent.clone();
    let (sel_down, sel_move, sel_up) = (id.clone(), id.clone(), id.clone());
    let entity = cx.entity();
    let (click_id, wheel_id, menu_id) = (id.clone(), id.clone(), id.clone());
    let (split_id, down_id, zoom_id, close_id) = (id.clone(), id.clone(), id.clone(), id.clone());
    let hbtn = |n: &str| div().size(px(22.)).rounded(px(5.)).flex().items_center().justify_center()
        .hover(|d| d.bg(theme::hover())).child(icon(n, 13., dim()));
    div().flex().flex_col().flex_1().min_w_0().min_h_0().rounded(px(10.)).overflow_hidden()
        .border_1().when(focused, |d| d.border_color(rgb(accent()))).when(!focused, |d| d.border_color(theme::border())).bg(rgb(pane()))
        .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, window, cx| app.focus_pane(click_id.clone(), window, cx)))
        .on_mouse_down(MouseButton::Right, cx.listener(move |app, ev: &gpui::MouseDownEvent, window, cx| {
            app.focus_pane(menu_id.clone(), window, cx);
            app.open_menu(ev.position, crate::context_menu::pane_items(&menu_id, true), cx);
        }))
        .on_scroll_wheel(cx.listener(move |app, ev, _, cx| app.on_wheel(&wheel_id, ev, cx)))
        .children((!bare).then(|| div().h(px(30.)).flex_none().flex().items_center().gap(px(8.)).pl(px(10.)).pr(px(6.))
            .border_b_1().border_color(theme::border()).text_size(px(12.)).font_family(theme::UI_FONT)
            .child(kind_icon(&kind))
            .child(div().flex_none().font_weight(gpui::FontWeight::MEDIUM).child(name))
            .child(div().flex_1().min_w_0().truncate().text_color(rgb(dim())).child(short_path(&cwd)))
            .child(state_mark(&state, exit, gpui::SharedString::from(format!("ph-{pane_id}"))))
            .child(hbtn("split").on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { cx.stop_propagation(); app.split(&split_id, "row"); })))
            .child(hbtn("splitdown").on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { cx.stop_propagation(); app.split(&down_id, "col"); })))
            .child(hbtn("zoom").on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { cx.stop_propagation(); app.toggle_zoom(&zoom_id); cx.notify(); })))
            .child(hbtn("close").on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| { cx.stop_propagation(); app.ask_close_pane(&close_id, cx); })))))
        .children(crate::review_banner::banner(app, pane_id, cx))
        .child(div().flex().flex_1().min_h_0().min_w_0().pt(px(10.)).pr(px(6.)).pb(px(6.)).pl(px(14.))
            .when(on_link, |d| d.cursor_pointer()).when(!on_link, |d| d.cursor_text())
            // Select, copy on release, open links (terminal_selection.rs).
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, ev, window, cx| app.select_start(&sel_down, ev, window, cx)))
            .on_mouse_move(cx.listener(move |app, ev, window, cx| app.select_move(&sel_move, ev, window, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(move |app, ev, window, cx| app.select_end(&sel_up, ev, window, cx)))
            .child(canvas(|_, _, _| {}, move |bounds: Bounds<Pixels>, _, window, cx| {
            let started = std::time::Instant::now();
            term_bounds.lock().unwrap().insert(id.clone(), bounds);
            // Size the pane to this frame; ask the daemon only when cols x rows really change.
            let cell_w = terminal_paint::cell_width(&tf, window);
            let cols = (f32::from(bounds.size.width) / f32::from(cell_w)).floor().max(2.) as u16;
            let rows = (f32::from(bounds.size.height) / tf.line_height).floor().max(2.) as u16;
            if sizes.lock().unwrap().insert(id.clone(), (cols, rows)) != Some((cols, rows)) {
                let _ = commands.send(Command::Rpc { method: "pane.resize".into(),
                    params: json!({"pane": id, "cols": cols, "rows": rows}), reply: None });
                resize_sent.lock().unwrap().insert(id.clone(), std::time::Instant::now());
                if let Some(s) = screens.lock().unwrap().get_mut(&id)
                    && (s.term().grid().columns(), s.term().grid().screen_lines()) != (cols as usize, rows as usize)
                {
                    s.resize(cols as usize, rows as usize);
                }
            }
            if focused {
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
            }
            if let Some(screen) = screens.lock().unwrap().get(&id) {
                let images = graphics.lock().unwrap();
                let cursor = terminal_paint::paint(screen, &tf, bounds, focused, marked.as_deref(), link.clone(), images.get(&id), window, cx);
                if focused {
                    *cursor_at.lock().unwrap() = Some(cursor);
                }
            }
            if std::env::var_os("DROVER_NATIVE_TRACE").is_some() {
                if started.elapsed().as_millis() > 20 {
                    eprintln!("trace: painting {id} took {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                }
                if let Some(t) = switched.lock().unwrap().take() {
                    eprintln!("trace: switch painted {:.1} ms after click", t.elapsed().as_secs_f64() * 1000.0);
                }
            }
        }).size_full()))
}
