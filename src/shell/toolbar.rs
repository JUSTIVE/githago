//! The window's top: the tab strip in the title bar, then the toolbar of
//! the repository, its branch and the actions.

use nsh_base::theme;
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes},
    element::desktop::{current_window, title_bar},
    prelude::*,
};

use crate::git::Remote;
use crate::store::store;
use crate::ui::controls::{icon_button, tool_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

/// The title bar, drawn by the app: the open repository as a tab.
pub fn tabs() -> impl IntoElement {
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(px(t::TABS_H));
    let mut attributes = WindowAttributes::default();
    attributes.title_bar = Some(bar);
    current_window().set(attributes);

    let store = store();
    view()
        .h(px(t::TABS_H))
        .flex_shrink_0()
        .flex_row()
        .items_end()
        .window_drag(true)
        .pl(move || title_bar().left + px(8.0))
        .pr(move || title_bar().right + px(8.0))
        .bg(move || theme().card)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .h(px(30.0))
                .px_3()
                .min_w(px(160.0))
                .rounded_t(move || theme().radius)
                .bg(move || theme().background)
                .border_1()
                .border_b(px(0.0))
                .border_color(move || theme().border)
                .child(icon(Icon::Branch, 13.0).text_color(move || theme().muted_foreground))
                .child(text(move || store.snapshot.with(|s| s.name.clone())).text_sm().font_weight(FontWeight::MEDIUM)),
        )
        .child(view().flex_1())
}

/// A caption over a value, with a chevron: the repository and branch pickers.
fn picker(caption: &'static str, value: impl IntoReactive<SharedString>, bold: bool) -> impl IntoElement {
    view()
        .gap(px(1.0))
        .px_2()
        .window_drag(false)
        .child(text(caption).text_xs().text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    text(value)
                        .text_size(px(15.0))
                        .when(bold, |t| t.font_weight(FontWeight::BOLD))
                        .max_w(px(200.0))
                        .truncate(),
                )
                .child(icon(Icon::ChevronDown, 12.0).text_color(move || theme().muted_foreground)),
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
        .px_3()
        .gap_1()
        .window_drag(true)
        .bg(move || theme().background)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            view()
                .flex_row()
                .items_center()
                .w(px(t::SIDEBAR_W + 120.0))
                .flex_shrink_0()
                .child(picker("repository", move || SharedString::from(store.snapshot.with(|s| s.name.clone())), true))
                .child(icon(Icon::ChevronRight, 14.0).text_color(move || theme().muted_foreground))
                .child(picker("branch", move || store.head_name(), false)),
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
                .child(view().w(px(12.0)))
                .child(tool_button(Icon::Fetch, "Fetch", move || store.sync(Remote::Fetch)).disabled(busy))
                .child(tool_button(Icon::Pull, "Pull", move || store.sync(Remote::Pull)).disabled(busy))
                .child(tool_button(Icon::Push, "Push", move || store.sync(Remote::Push)).disabled(busy))
                .child(tool_button(Icon::Branch, "Branch", noop))
                .child(tool_button(Icon::Stash, "Stash", noop))
                .child(tool_button(Icon::Pop, "Pop", noop))
                .child(view().w(px(12.0)))
                .child(tool_button(Icon::Terminal, "Terminal", noop))
                .child(tool_button(Icon::Github, "GitHub", move || store.browse_github())),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    text(move || store.remote.get().map(|r| format!("{}…", r.label())).unwrap_or_default())
                        .text_sm()
                        .text_color(move || theme().muted_foreground),
                )
                .child(icon_button(Icon::Clock, "Refresh", move || {
                    store.refresh();
                    store.refresh_hub();
                }))
                .child(tool_button(Icon::Search, "Search", noop)),
        )
}
