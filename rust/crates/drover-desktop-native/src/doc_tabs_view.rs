//! What a diff / file tab of a group draws (state from `doc_tabs`), the card for kinds this version does not know,
//! and the "open in split" menu of the Changes and Files rows. The diff and the text use the existing renderers.

use drover_core::group_tree::SpaceLayout;
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, div, prelude::*, rgb};

use crate::context_menu::{Act, Entry, item};
use crate::doc_tabs::{DocState, safe_rel};
use crate::path_refs::to_space_path;
use crate::theme::{self, dim, fg};
use crate::ui_scale::px;
use crate::views::changes::diff_view;
use crate::views::files::content::text_view;
use crate::views::ui::{self, Kind};
use crate::workspace_app::DroverApp;

/// The body of a doc tab, or None for an unknown id.
pub fn body(app: &DroverApp, layout: &SpaceLayout, group: &str, id: &str, cx: &mut Context<DroverApp>) -> Option<AnyElement> {
    let item = layout.items.get(id)?;
    let focus = group.to_string();
    let frame = |d: Div| d.flex().flex_col().flex_1().min_w_0().min_h_0()
        .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| app.focus_group(&focus, cx)));
    match item.kind.as_str() {
        "browser" => crate::browser_tab::card(app, layout, id, cx),
        "diff" | "file" => {
            let path = item.props.get("path").and_then(|p| p.as_str()).unwrap_or("").to_string();
            let body = match app.doc_cache.state(id) {
                None | Some(DocState::Loading) => ui::note("Loading…", false),
                Some(DocState::Error(e)) => ui::note(e.clone(), true),
                Some(DocState::Note(n)) => ui::note(n.clone(), false),
                Some(DocState::Diff(rows)) => diff_view(rows.clone(), app.code_family.clone()),
                Some(DocState::Text(lines)) => text_view(lines.clone(), app.code_family.clone()),
            };
            let (refresh_id, files_path) = (id.to_string(), path.clone());
            let head = div().h(px(34.)).flex_none().flex().items_center().gap(px(8.)).px(px(12.)).border_b_1().border_color(theme::border())
                .child(div().flex_1().min_w_0().truncate().font_family(app.code_family.clone()).text_size(px(12.5)).text_color(rgb(fg())).child(path))
                .when(item.kind == "file", |d| d.child(ui::button("Open in Files", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.open_doc_in_files(&files_path, cx);
                }))))
                .child(ui::button("Refresh", Kind::Plain).on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    app.doc_cache.invalidate(&refresh_id);
                    cx.notify();
                })));
            Some(frame(div()).child(head).child(body).into_any_element())
        }
        other => Some(frame(div().items_center().justify_center().gap(px(6.)))
            .child(div().text_size(px(13.)).text_color(rgb(fg())).child("Not supported in this version"))
            .child(div().text_size(px(12.)).text_color(rgb(dim())).child(format!("\"{}\" ({other}) needs a newer Drover.", item.title)))
            .into_any_element()),
    }
}

impl DroverApp {
    /// "Open in Files" of a file tab: show it in the Files panel of the focused pane (its folder may be below the space's).
    pub fn open_doc_in_files(&mut self, path: &str, cx: &mut Context<Self>) {
        let (Some(space_cwd), Some(sc)) = (self.space_target().map(|t| t.0), crate::views::panel::scope(self)) else { return };
        let abs = format!("{}/{path}", space_cwd.trim_end_matches(['/', '\\']));
        match to_space_path(&abs, "", &sc.cwd) {
            Some(rel) => self.open_in_files(&rel, None, None, cx),
            None => self.toasts.error("This file is outside the folder of the focused pane.".into()),
        }
    }

    /// Right-click on a changed file (`kind` diff, `dir` = its worktree) or a Files row (`kind` file, `dir` = the
    /// panel's folder): "open in split / as tab". Only with tab groups on, and for files inside the space.
    pub fn doc_row_menu(&mut self, kind: &'static str, file: &str, dir: &str, base: &str, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(space_cwd) = self.space_target().map(|t| t.0).filter(|_| self.groups_on()) else { return };
        // A diff is read in the space's folder: the worktree must be that folder.
        let rel = to_space_path(file, dir, &space_cwd).filter(|r| safe_rel(r) && (kind == "file" || r == file));
        let Some(rel) = rel else { return };
        let act = |split| Act::OpenDoc(kind.into(), rel.clone(), base.into(), split);
        let entries: Vec<Entry> = vec![Entry::Head(rel.rsplit('/').next().unwrap_or(&rel).to_string()),
            item("Open in split right", act(true)), item("Open as tab", act(false))];
        self.open_menu(ev.position, entries, cx);
    }
}
