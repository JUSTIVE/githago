//! The window: tab strip, toolbar, and the three panes under them.

mod changes;
mod commit_menu;
mod details;
mod diff;
mod github;
mod history;
mod prompt;
mod settings;
mod sidebar;
mod toolbar;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::store::store;
use crate::ui::controls::icon_button;
use crate::ui::icons::Icon;

pub fn window() -> impl IntoElement {
    let store = store();
    view()
        .relative()
        .flex_1()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(toolbar::tabs())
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
                    .bg(move || theme().destructive.opacity(0.12))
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
                .child(when(move || store.diff.with(Option::is_some), || {
                    // Metro's turnstile: the diff swings in on its left edge.
                    nsh_metro::motion::turnstile_in(nsh_metro::motion::Direction::Forward, 0.0, 0.0, diff::diff_pane())
                        .flex_1()
                        .min_w(px(0.0))
                }))
                .child(right_pane(store)),
        )
        .child(settings::settings(store))
        .child(prompt::prompt_layer())
}

/// The right pane: a pivot of the work in progress and the selected commit.
/// Choosing "commit" with nothing selected selects the newest.
fn right_pane(store: crate::store::Store) -> impl IntoElement {
    view()
        .w(px(crate::ui::theme::CHANGES_W))
        .flex_shrink_0()
        .border_l_1()
        .border_color(move || theme().border)
        .child(
            nsh_metro::pivot(["changes", "commit"], move || usize::from(store.selected.get().is_some()))
                .panes([changes::changes as fn() -> AnyElement, details::details])
                .on_select(move |i| {
                    if i == 0 {
                        store.select(None);
                    } else if store.selected.get_untracked().is_none() {
                        store.select(Some(0));
                    }
                }),
        )
}
