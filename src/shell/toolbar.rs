//! The open repository's toolbar, which is also the window's title bar:
//! its name and branch, the actions, and refresh and search.

use nsh_base::theme;
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes},
    element::desktop::current_window,
    prelude::*,
};

use crate::git::Remote;
use crate::store::store;
use crate::ui::controls::{busy_icon_button, icon_button, tool_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

/// Hides the system's title bar: the tabs and the toolbar draw their own,
/// the window's controls over the tabs' top.
pub fn hide_title_bar() {
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(px(t::TOOLBAR_H));
    let mut attributes = WindowAttributes::default();
    attributes.title_bar = Some(bar);
    current_window().set(attributes);
}

/// The toolbar; `refresh` is put on its Refresh button, for the error
/// bar's Dismiss to give it the focus.
pub fn toolbar(refresh: ElementRef) -> impl IntoElement {
    let store = store();
    let noop = || {};
    let busy = move || store.busy.get();
    view()
        .h(px(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .px_3()
        .gap_1()
        .window_drag(true)
        .bg(move || theme().background)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            view()
                .w(px(t::SIDEBAR_W - 12.0))
                .flex_shrink_0()
                .gap(px(1.0))
                .child(
                    text(move || store.snapshot.with(|s| s.name.clone()))
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate(),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .text_color(move || theme().muted_foreground)
                        .child(icon(Icon::Branch, 11.0))
                        .child(text(move || store.head_name()).text_size(px(12.0)).truncate().min_w(px(0.0)))
                        .child(
                            text(move || store.remote.get().map(|r| format!("· {}…", r.label())).unwrap_or_default())
                                .text_size(px(12.0))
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
                .gap(px(2.0))
                .child(tool_button(Icon::Undo, "Undo", noop))
                .child(tool_button(Icon::Redo, "Redo", noop))
                .child(view().w(px(14.0)))
                .child(tool_button(Icon::Fetch, "Fetch", move || store.sync(Remote::Fetch)).disabled(busy))
                .child(tool_button(Icon::Pull, "Pull", move || store.sync(Remote::Pull)).disabled(busy))
                .child(tool_button(Icon::Push, "Push", move || store.sync(Remote::Push)).disabled(busy))
                .child(view().w(px(14.0)))
                .child(tool_button(Icon::Branch, "Branch", noop))
                .child(tool_button(Icon::Stash, "Stash", noop))
                .child(tool_button(Icon::Pop, "Pop", noop))
                .child(view().w(px(14.0)))
                .child(tool_button(Icon::Terminal, "Terminal", noop))
                .child(tool_button(Icon::Github, "GitHub", move || store.browse_github())),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    // Turns while the repository is read (`Store.loading`).
                    busy_icon_button(Icon::Fetch, "Refresh", "Refreshing", move || store.loading.get(), move || {
                        store.refresh();
                        store.refresh_hub();
                    })
                    .element_ref(&refresh),
                )
                .child(icon_button(Icon::Search, "Search", noop)),
        )
}
