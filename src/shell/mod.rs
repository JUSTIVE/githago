//! The window: the repository tabs, then the open repository's toolbar
//! and its three panes.

mod changes;
mod commit_menu;
mod details;
mod diff;
mod github;
mod history;
mod prompt;
mod rail;
#[cfg(debug_assertions)]
mod scene;
mod sidebar;
mod toolbar;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::store::store;
use crate::workspace::workspace;
use crate::ui::controls::icon_button;
use crate::ui::icons::Icon;

/// The window: the repository tabs down the left, and the open
/// repository beside them, made again when another tab is shown.
pub fn window() -> impl IntoElement {
    let ws = workspace();
    toolbar::hide_title_bar();
    let shown = computed(move || ws.active.get());
    view()
        .relative()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(rail::rail())
        .child(view().flex_1().min_w(px(0.0)).child(dynamic(move || {
            let id = shown.get();
            untracked(|| match id.and_then(|id| ws.get(id)) {
                Some(repo) => {
                    provide_context(repo.store);
                    repository().into_element()
                }
                None => empty().into_element(),
            })
        })))
}

/// No repository open: a word and the way to open one.
fn empty() -> impl IntoElement {
    let ws = workspace();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .window_drag(true)
        .child(text("No repository open").text_size(px(17.0)).font_weight(FontWeight::MEDIUM))
        .child(text("Open a folder that holds a git repository.").text_sm().text_color(move || theme().muted_foreground))
        .child(crate::ui::controls::text_button("Open repository…", true, move || ws.pick()))
}

/// One repository: its toolbar, then the sidebar, history and changes.
fn repository() -> impl IntoElement {
    let store = store();
    #[cfg(debug_assertions)]
    scene::apply(store);
    view()
        .relative()
        .flex_1()
        .child(toolbar::toolbar())
        .child(when(
            move || store.error.get().or(store.load_error.get()).is_some(),
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(move || theme().destructive.opacity(0.1))
                    .child(
                        text(move || store.error.get().or(store.load_error.get()).unwrap_or_default())
                            .flex_1()
                            .text_sm()
                            .selectable(true),
                    )
                    .child(icon_button(Icon::Close, "Dismiss", move || {
                        store.error.set(None);
                        store.load_error.set(None);
                    }))
            },
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(sidebar::sidebar())
                .child(
                    // The history stays mounted under a diff, keeping its scroll.
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .style_when(move || store.diff.with(Option::is_some), |s| s.hidden())
                        .child(history::history()),
                )
                .child(when(move || store.diff.with(Option::is_some), diff::diff_pane))
                .child(
                    view()
                        .flex_shrink_0()
                        .child(when(move || store.selected.get().is_some(), details::details).otherwise(changes::changes)),
                ),
        )
        .child(prompt::prompt_layer())
}
