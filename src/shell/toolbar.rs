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
use crate::ui::controls::{IconSize, busy_icon_button, tool_button, tool_button_bound, with_hint};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self as t, motion, typography::Type};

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

/// A group of toolbar actions, 4 pt apart.
fn group(items: impl IntoIterator<Item = View>) -> View {
    view().flex_row().items_center().gap_1().children(items)
}

/// The toolbar; `refresh` is put on its Refresh button, for the error
/// bar's Dismiss to give it the focus.
pub fn toolbar(refresh: ElementRef) -> impl IntoElement {
    let store = store();
    let busy = move || store.busy.get();
    // Actions with no handler yet are disabled, not presses that do nothing.
    let later = |glyph: Icon, label: &'static str| with_hint(tool_button(glyph, label, || {}).disabled(true), label);
    let tool = |glyph: Icon, label: &'static str, f: Box<dyn Fn()>, busy: Box<dyn Fn() -> bool>| {
        with_hint(tool_button(glyph, label, f).disabled(busy), label)
    };
    let do_refresh = move || {
        store.refresh();
        store.refresh_hub();
    };
    on_key("mod+r", move |_| do_refresh());
    // ⌘Z and ⇧⌘Z are the text field's own while one is being edited.
    let keys = KeyOptions { when: nsh_core::keymap::When::NotEditing, ..KeyOptions::default() };
    let browsing = move || store.prompt.with_untracked(Option::is_none);
    on_key_with("mod+z", keys, move |_| {
        if browsing() {
            store.undo();
        }
    });
    on_key_with("mod+shift+z", keys, move |_| {
        if browsing() {
            store.redo();
        }
    });
    let undo_label = move || SharedString::from(store.undo_label().unwrap_or_else(|| "Nothing to undo".to_owned()));
    let redo_label = move || SharedString::from(store.redo_label().unwrap_or_else(|| "Nothing to redo".to_owned()));
    let undo = tool_button_bound(Icon::Undo, undo_label, "⌘Z", move || busy() || store.undo_label().is_none(), move || store.undo());
    let redo = tool_button_bound(Icon::Redo, redo_label, "⇧⌘Z", move || busy() || store.redo_label().is_none(), move || store.redo());
    let remote = move || store.remote.get().map(|r| format!("· {}…", r.label()));
    view()
        .h(px(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .px_3()
        .window_drag(true)
        .bg(move || theme().background)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            view()
                .w(px(t::SIDEBAR_W - 12.0))
                .flex_shrink_0()
                .gap(px(2.0))
                .child(Type::Title.apply(text(move || store.snapshot.with(|s| s.name.clone()))).truncate())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .text_color(move || theme().muted_foreground)
                        .child(icon(Icon::Branch, 12.0))
                        .child(Type::Meta.apply(text(move || store.head_name())).truncate().min_w(px(0.0)))
                        .child(when(
                            move || remote().is_some(),
                            move || {
                                let arrive = motion().entering(motion::rise());
                                Type::Meta
                                    .apply(text(move || remote().unwrap_or_default()))
                                    .text_color(move || theme().primary)
                                    .bind_motion(&arrive)
                            },
                        )),
                ),
        )
        .child(
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_4()
                .child(group([undo, redo]))
                .child(group([
                    tool(Icon::Fetch, "Fetch", Box::new(move || store.sync(Remote::Fetch)), Box::new(busy)),
                    tool(Icon::Pull, "Pull", Box::new(move || store.sync(Remote::Pull)), Box::new(busy)),
                    tool(Icon::Push, "Push", Box::new(move || store.sync(Remote::Push)), Box::new(busy)),
                ]))
                .child(group([later(Icon::Branch, "Branch"), later(Icon::Stash, "Stash"), later(Icon::Pop, "Pop")]))
                .child(group([
                    later(Icon::Terminal, "Terminal"),
                    tool(Icon::Github, "GitHub", Box::new(move || store.browse_github()), Box::new(|| false)),
                ])),
        )
        .child(group([
            // Turns while the repository is read (`Store.loading`).
            with_hint(
                busy_icon_button(Icon::Fetch, "Refresh", "Refreshing", IconSize::Md, move || store.loading.get(), do_refresh)
                    .element_ref(&refresh),
                "Refresh (⌘R)",
            ),
            later(Icon::Search, "Search"),
        ]))
}
