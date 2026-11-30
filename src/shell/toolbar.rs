//! The open repository's toolbar, which is also the window's title bar:
//! its name and branch, the actions, and refresh and search.

use nsh_base::theme;
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes},
    element::desktop::current_window,
    prelude::*,
};

use crate::git::Remote;
use crate::prefs::prefs;
use crate::store::store;
use crate::ui::controls::{IconSize, busy_icon_button, hint_bound, tool_button, tool_button_bound, with_hint};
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
    let prefs = prefs();
    // A repository not read yet takes no action (Store::run_then).
    let busy = move || store.busy.get() || !store.loaded.get();
    // Actions with no handler yet are disabled, not presses that do nothing.
    let later = |glyph: Icon, label: &'static str| with_hint(tool_button(glyph, label, || {}).disabled(true), label);
    let tool = |glyph: Icon, label: &'static str, tip: &'static str, f: Box<dyn Fn()>, busy: Box<dyn Fn() -> bool>| {
        with_hint(tool_button(glyph, label, f).disabled(busy), tip)
    };
    let do_refresh = move || {
        store.refresh();
        store.refresh_hub();
    };
    // ⌘R, ⌘Z and ⇧⌘Z are the menu bar's (shell::menu_bar).
    let pull = move || prefs.get(|s| s.pull);
    let pull_tip = move || SharedString::from(format!("Pull{} (⇧⌘P)", pull().suffix()));
    let undo_label = move || SharedString::from(store.undo_label().unwrap_or_else(|| "Nothing to undo".to_owned()));
    let redo_label = move || SharedString::from(store.redo_label().unwrap_or_else(|| "Nothing to redo".to_owned()));
    let undo = tool_button_bound(Icon::Undo, undo_label, "⌘Z", move || busy() || store.undo_label().is_none(), move || store.undo());
    let redo = tool_button_bound(Icon::Redo, redo_label, "⇧⌘Z", move || busy() || store.redo_label().is_none(), move || store.redo());
    // A background fetch says so quietly; a failed one leaves a quiet note,
    // never the error bar.
    let r = store.remote();
    let remote = move || match r.running.get() {
        Some(running) => Some(format!("· {}…", running.label())),
        None if r.background.get() => Some(format!("· {}…", Remote::Fetch.label())),
        None => r.fetch_note.with(Option::is_some).then(|| "· Couldn't fetch".to_owned()),
    };
    let quiet = move || r.running.get().is_none() && (r.background.get() || r.fetch_note.with(Option::is_some));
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
                                let line = move || {
                                    Type::Meta
                                        .apply(text(move || remote().unwrap_or_default()))
                                        .text_color(move || if quiet() { theme().muted_foreground } else { theme().primary })
                                };
                                // The failure's reason as a hint, only while it shows:
                                // an empty hint would open a blank pill.
                                let failed = move || r.running.get().is_none() && !r.background.get() && r.fetch_note.with(Option::is_some);
                                view().bind_motion(&arrive).child(dynamic(move || {
                                    if failed() {
                                        untracked(|| view().tooltip(hint_bound(move || r.fetch_note.get().unwrap_or_default())).child(line()).into_element())
                                    } else {
                                        untracked(|| line().into_element())
                                    }
                                }))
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
                    tool(Icon::Fetch, "Fetch", "Fetch (⇧⌘F)", Box::new(move || store.sync(Remote::Fetch)), Box::new(busy)),
                    view().tooltip(hint_bound(pull_tip)).child(
                        tool_button(Icon::Pull, "Pull", move || store.sync(Remote::Pull(untracked(pull)))).disabled(busy),
                    ),
                    tool(Icon::Push, "Push", "Push (⌘P)", Box::new(move || store.sync(Remote::Push)), Box::new(busy)),
                ]))
                .child(group([
                    // ⇧⌘N, ⌥⌘S and ⇧⌥⌘S are the menu bar's (shell::menu_bar).
                    tool_button_bound(Icon::Branch, || SharedString::from("New branch"), "⇧⌘N", busy, move || {
                        super::branch_menu::ask_new_branch(store);
                    }),
                    tool_button_bound(
                        Icon::Stash,
                        move || super::stash::stash_label(store),
                        "⌥⌘S",
                        move || busy() || store.change_count() == 0,
                        move || super::stash::ask_stash(store),
                    ),
                    tool_button_bound(
                        Icon::Pop,
                        move || super::stash::pop_label(store),
                        "⇧⌥⌘S",
                        move || busy() || store.newest_stash().is_none(),
                        move || super::stash::pop_newest(store),
                    ),
                ]))
                .child(group([
                    later(Icon::Terminal, "Terminal"),
                    tool(Icon::Github, "GitHub", "GitHub", Box::new(move || store.browse_github()), Box::new(|| false)),
                ])),
        )
        .child(group([
            // Turns while a read the user or an operation started is in
            // flight (`Store.refreshing`): a watcher read plays nothing (A2).
            with_hint(
                busy_icon_button(Icon::Fetch, "Refresh", "Refreshing", IconSize::Md, move || store.refreshing.get(), do_refresh)
                    .element_ref(&refresh),
                "Refresh (⌘R)",
            ),
            later(Icon::Search, "Search"),
        ]))
}
