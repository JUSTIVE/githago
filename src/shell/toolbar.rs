//! The window's top, in Metro: the app's title in small capitals in the
//! title bar, then the repository as a light page title beside the app bar
//! of actions.

use nsh_base::theme;
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes},
    element::desktop::{current_window, title_bar},
    prelude::*,
};

use crate::git::Remote;
use crate::store::store;
use crate::ui::controls::{SMALL, tool_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

/// The title bar, drawn by the app: Metro's upper-case app title.
pub fn tabs() -> impl IntoElement {
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(px(t::TABS_H));
    let mut attributes = WindowAttributes::default();
    attributes.title_bar = Some(bar);
    current_window().set(attributes);

    view()
        .h(px(t::TABS_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .window_drag(true)
        .pl(move || title_bar().left + px(12.0))
        .pr(move || title_bar().right + px(12.0))
        .bg(move || theme().background)
        .child(
            text("GITHAGO")
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .letter_spacing(px(1.2))
                .text_color(move || theme().foreground),
        )
}

pub fn toolbar() -> impl IntoElement {
    let store = store();
    let noop = || {};
    let busy = move || store.busy.get();
    view()
        .h(px(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .pl_3()
        .pr_3()
        .gap_1()
        .window_drag(true)
        .bg(move || theme().background)
        .child(
            // The page title: the repository, light and large, its branch under it.
            view()
                .w(px(t::SIDEBAR_W + 60.0))
                .flex_shrink_0()
                .gap(px(2.0))
                .child(
                    text(move || store.snapshot.with(|s| s.name.to_lowercase()))
                        .text_size(px(34.0))
                        .font_weight(FontWeight::LIGHT)
                        .truncate(),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .text_color(move || theme().muted_foreground)
                        .child(icon(Icon::Branch, 12.0))
                        .child(text(move || store.head_name()).text_size(px(SMALL)))
                        .child(
                            text(move || store.remote.get().map(|r| format!("· {}…", r.label().to_lowercase())).unwrap_or_default())
                                .text_size(px(SMALL))
                                .text_color(move || theme().primary),
                        ),
                ),
        )
        .child(
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_1()
                .child(tool_button(Icon::Undo, "Undo", noop))
                .child(tool_button(Icon::Redo, "Redo", noop))
                .child(view().w(px(10.0)))
                .child(tool_button(Icon::Fetch, "Fetch", move || store.sync(Remote::Fetch)).disabled(busy))
                .child(tool_button(Icon::Pull, "Pull", move || store.sync(Remote::Pull)).disabled(busy))
                .child(tool_button(Icon::Push, "Push", move || store.sync(Remote::Push)).disabled(busy))
                .child(tool_button(Icon::Branch, "Branch", noop))
                .child(tool_button(Icon::Stash, "Stash", noop))
                .child(tool_button(Icon::Pop, "Pop", noop))
                .child(view().w(px(10.0)))
                .child(tool_button(Icon::Terminal, "Terminal", noop))
                .child(tool_button(Icon::Github, "GitHub", move || store.browse_github())),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(tool_button(Icon::Fetch, "Refresh", move || {
                    store.refresh();
                    store.refresh_hub();
                }))
                .child(tool_button(Icon::Search, "Search", noop))
                .child(tool_button(Icon::Settings, "Settings", move || store.settings_open.set(true))),
        )
}
