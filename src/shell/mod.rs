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
use nsh_core::{LayoutAnimation, LayoutCurve, LayoutTransition, prelude::*};

use crate::store::store;
use crate::workspace::workspace;
use crate::ui::controls::icon_button;
use crate::ui::icons::Icon;
use crate::ui::theme as t;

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
    let refresh = element_ref();
    // The Dismiss button has the keyboard focus (Tab took it there).
    let dismiss = element_ref();
    let dismiss_focused = stored(false);
    dismiss.on_focus_in(move || {
        dismiss_focused.replace(true);
    });
    dismiss.on_focus_out(move || {
        dismiss_focused.replace(false);
    });
    view()
        .relative()
        .flex_1()
        .child(toolbar::toolbar(refresh))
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
                    .child(
                        icon_button(Icon::Close, "Dismiss", move || {
                            // The user closed it: the panes below glide up.
                            if !reduce_motion() {
                                animate_layout(LayoutAnimation::all(LayoutTransition::new(
                                    LayoutCurve::EaseInEaseOut,
                                    t::motion::BASE,
                                )));
                            }
                            store.dismiss_error();
                            // The button goes with the bar: the keyboard's
                            // focus moves to Refresh, which says it is reading.
                            if dismiss_focused.replace(false) {
                                refresh.focus();
                            }
                        })
                        .element_ref(&dismiss),
                    )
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
