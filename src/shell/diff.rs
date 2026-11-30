//! The diff viewer: in the middle pane, over the history, while a file or
//! commit is open. Escape or the back button returns to the history.

use nsh_base::{DiffLayout, diff_view, theme};
use nsh_core::prelude::*;

use crate::git::DiffSource;
use crate::store::{Load, Store, store};
use crate::ui::controls::{icon_button, segment, text_button};
use crate::ui::icons::Icon;

/// Where the open diff comes from, in a few words.
fn origin(source: &DiffSource) -> String {
    match source {
        DiffSource::Unstaged(_) => "Unstaged changes".to_owned(),
        DiffSource::Staged(_) => "Staged changes".to_owned(),
        DiffSource::Untracked(_) => "New file".to_owned(),
        DiffSource::Commit { id, .. } => format!("Commit {}", &id[..id.len().min(7)]),
        DiffSource::AgainstWorkTree(id) => format!("Commit {} vs working directory", &id[..id.len().min(7)]),
    }
}

/// Stage or unstage the open file, when it is in the work in progress.
fn file_action(store: Store) -> impl IntoElement {
    let action = move || match store.diff.get() {
        Some(DiffSource::Unstaged(p) | DiffSource::Untracked(p)) => Some((true, p)),
        Some(DiffSource::Staged(p)) => Some((false, p)),
        _ => None,
    };
    text_button(
        move || SharedString::from(if action().is_some_and(|(stage, _)| stage) { "Stage File" } else { "Unstage File" }),
        true,
        move || {
            // The file moves to the other side: follow it there.
            match action() {
                Some((true, p)) => {
                    store.stage(vec![p.clone()]);
                    store.open_diff(DiffSource::Staged(p));
                }
                Some((false, p)) => {
                    store.unstage(vec![p.clone()]);
                    store.open_diff(DiffSource::Unstaged(p));
                }
                None => {}
            }
        },
    )
    .disabled(move || store.busy.get())
    .style_when(move || action().is_none(), |s| s.hidden())
}

fn header(store: Store) -> impl IntoElement {
    let title = move || {
        store.diff.with(|d| d.as_ref().map(|d| d.path().unwrap_or("All changes").to_owned()).unwrap_or_default())
    };
    view()
        .h(px(36.0))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .border_b_1()
        .border_color(move || theme().border)
        .child(icon_button(Icon::Back, "Back to history", move || store.close_diff()))
        .child(text(title).text_sm().font_weight(FontWeight::MEDIUM).truncate().min_w(px(0.0)).flex_shrink(1.0))
        .child(
            text(move || store.diff.with(|d| d.as_ref().map(origin).unwrap_or_default()))
                .text_xs()
                .flex_shrink_0()
                .text_color(move || theme().muted_foreground),
        )
        .child(view().flex_1())
        .child(segment(Icon::List, "Unified", move || store.diff_layout.get() == DiffLayout::Unified, move || {
            store.diff_layout.set(DiffLayout::Unified);
        }))
        .child(segment(Icon::Tree, "Split", move || store.diff_layout.get() == DiffLayout::Split, move || {
            store.diff_layout.set(DiffLayout::Split);
        }))
        .child(file_action(store))
}

/// A line in the middle of the pane, for a diff that has nothing to draw.
fn notice(store: Store) -> impl IntoElement {
    let message = move || match store.patch.get() {
        Load::Loading => Some(SharedString::from("Loading…")),
        Load::Failed(e) => Some(e),
        Load::Ready(p) if p.trim().is_empty() => Some("No changes".into()),
        Load::Ready(_) => None,
    };
    view()
        .absolute()
        .top(px(0.0)).bottom(px(0.0)).left(px(0.0)).right(px(0.0))
        .items_center()
        .justify_center()
        .style_when(move || message().is_none(), |s| s.hidden())
        .child(text(move || message().unwrap_or_default()).text_sm().text_color(move || theme().muted_foreground))
}

pub fn diff_pane() -> impl IntoElement {
    let store = store();
    on_key("escape", move |_| store.close_diff());
    let patch = move || match store.patch.get() {
        Load::Ready(p) if !p.trim().is_empty() => Some(p),
        _ => None,
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(move || theme().background)
        .child(header(store))
        .child(
            view()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    diff_view()
                        .patch(patch)
                        .layout(move || store.diff_layout.get())
                        .flex_1()
                        .style_when(move || patch().is_none(), |s| s.hidden()),
                )
                .child(notice(store)),
        )
}
