//! Browser tab of a group (behind `[desktop_ui] tab_groups`): a card with the URL and an "Open in browser" button.
//! The page itself is NOT embedded in this version (GPUI has no webview). Only http/https is ever opened.

use drover_core::group_tree::SpaceLayout;
use gpui::{AnyElement, Context, MouseButton, div, prelude::*, rgb};
use serde_json::json;

use crate::theme::{dim, fg};
use crate::ui_scale::px;
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

/// A web address from what the user typed: `localhost:3000` becomes `http://localhost:3000`. None for an empty text,
/// spaces, any scheme but http/https (`javascript:`, `file:`, `data:`, `mailto:`...) or a host with odd characters.
pub fn normalize_url(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.chars().any(|c| c.is_whitespace() || c.is_control()) { return None }
    let (scheme, rest) = match s.split_once("://") {
        Some((sch, rest)) if sch.eq_ignore_ascii_case("http") || sch.eq_ignore_ascii_case("https") => (sch.to_ascii_lowercase(), rest),
        Some(_) => return None,
        None => ("http".to_string(), s),
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let name = match host.rsplit_once(':') {
        Some((n, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => n,
        Some(_) => return None, // `javascript:alert(1)`, `data:text/html,...`, `mailto:a@b`
        None => host,
    };
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']' | ':'));
    ok.then(|| format!("{scheme}://{rest}"))
}

/// The quick-open "/" entry: only text that clearly is an address (a scheme, `localhost`, `host:port` or `www.`), so a
/// file name like `main.rs` stays a file search.
pub fn url_from_query(query: &str) -> Option<String> {
    let q = query.trim();
    let host = q.split_once("://").map_or(q, |(_, r)| r).split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let clear = q.contains("://") || host.contains(':') || host == "localhost" || host.starts_with("www.");
    if clear { normalize_url(q) } else { None }
}

/// `layout.open` params for a browser tab (the daemon allows http/https only, too).
pub fn open_params(space: &str, url: &str) -> serde_json::Value {
    let host = url.split_once("://").map_or(url, |(_, r)| r).split(['/', '?', '#']).next().unwrap_or(url);
    json!({"space": space, "kind": "browser", "props": {"url": url}, "title": host})
}

/// Open `url` in the system browser, only when it passes `normalize_url` and has an explicit http(s) scheme.
pub fn open_external(url: &str) {
    match normalize_url(url).filter(|u| u.eq_ignore_ascii_case(url.trim())) {
        Some(u) => crate::actions::open_in_browser(&u),
        None => eprintln!("drover: not opening a non-http(s) address"),
    }
}

/// The body of a browser tab.
pub fn card(app: &DroverApp, layout: &SpaceLayout, id: &str, cx: &mut Context<DroverApp>) -> Option<AnyElement> {
    let item = layout.items.get(id)?;
    let url = item.props.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string();
    let open = url.clone();
    Some(div().flex().flex_col().flex_1().min_w_0().min_h_0().items_center().justify_center().gap(px(8.))
        .child(div().text_size(px(13.)).text_color(rgb(fg())).child(item.title.clone()))
        .child(div().max_w(px(560.)).truncate().font_family(app.code_family.clone()).text_size(px(12.5)).text_color(rgb(fg())).child(url))
        .child(ui::button("Open in browser", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(move |_, _, _, cx| {
            cx.stop_propagation();
            open_external(&open);
        })))
        .child(div().text_size(px(12.)).text_color(rgb(dim())).child("The page itself is not shown here in this version: it opens in your browser."))
        .into_any_element())
}

impl DroverApp {
    /// Open a browser tab for `url` in `group` (quick open) after checking it again.
    pub fn open_browser_tab(&mut self, url: &str, group: &str) {
        let (Some(space), Some(url)) = (self.space.clone(), normalize_url(url)) else { return };
        let mut params = open_params(&space, &url);
        params["group"] = json!(group);
        self.rpc_reply("layout.open", params, |app, r| if let Err(e) = r { app.toasts.error(e) });
    }
}

#[cfg(test)]
#[path = "browser_tab_tests.rs"]
mod tests;
