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
use crate::store::{Store, store};
use crate::ui::controls::{IconSize, busy_icon_button, hint_bound, tool_button, tool_button_why, tool_toggle, with_hint};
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

/// Whether HEAD's branch has an upstream (a force push needs one).
fn has_upstream(store: Store) -> bool {
    store.snapshot.with(|s| {
        let head = s.head.as_deref();
        s.local.iter().any(|r| Some(r.name.as_str()) == head && r.upstream.is_some() && !r.track.gone)
    })
}

/// Force push with lease (A14): counted from the last fetch, then a red
/// alert naming the branch, its upstream and the commits replaced; with
/// nothing to replace, a plain one for an ordinary push.
pub fn confirm_force_push(store: Store) {
    if store.busy.get_untracked() || !store.loaded.get_untracked() {
        return;
    }
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    spawn(async move {
        let counted = blocking(move || crate::operation::PushPlan::count(&root)).await.unwrap_or_else(|e| Err(e.to_string()));
        let plan = match counted {
            Ok(plan) => plan,
            Err(e) => {
                store.error.set(Some(e.into()));
                return;
            }
        };
        let commits = |n: usize| if n == 1 { "1 commit".to_owned() } else { format!("{n} commits") };
        let (branch, upstream) = (plan.branch.clone(), plan.upstream.clone());
        if plan.replaced == 0 {
            let alert = nsh_base::alert_dialog()
                .title(format!("Push {branch} to {upstream}?"))
                .description(format!("Nothing on {upstream} would be replaced: this is an ordinary push."))
                .cancel("cancel", "Cancel")
                .action("ok", "Push");
            if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
                store.sync(Remote::Push);
            }
            return;
        }
        let alert = nsh_base::alert_dialog()
            .title(format!("Force push {branch} to {upstream}?"))
            .description(format!(
                "{upstream} has {} that {branch} doesn't. They are replaced by {branch}'s {}. If anyone pushed to {upstream} since your last fetch, the push is refused and nothing is lost.",
                commits(plan.replaced),
                plan.pushed
            ))
            .cancel("cancel", "Cancel")
            .destructive("ok", "Force push");
        if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
            store.force_push(plan);
        }
    });
}

/// The Push button's menu (a right-click, ⌃↩): Push, and Force push with
/// lease….
fn push_menu(store: Store, at: Point<Points>) {
    use nsh_core::element::desktop::{MenuItem, popup_menu_at};
    let busy = store.busy.get_untracked() || !store.loaded.get_untracked();
    let rebasing = store.operation_untracked().is_some_and(|o| o.kind == crate::operation::Kind::Rebase);
    let waits = store.operation_untracked().map(|o| format!(" · finish or abort the {} first", o.noun()));
    let in_progress = waits.is_some();
    let upstream = untracked(|| has_upstream(store));
    let (head, up) = store.snapshot.with_untracked(|s| {
        let head = s.head.clone().unwrap_or_else(|| "HEAD".to_owned());
        let up = s.local.iter().find(|r| r.name == head).and_then(|r| r.upstream.clone());
        (head, up)
    });
    let push = match up {
        Some(up) => format!("Push {head} to {up}"),
        None => format!("Push {head}"),
    };
    // A menu item has no tooltip: a disabled one's reason is in its words.
    let push = if rebasing { format!("{push}{}", waits.clone().unwrap_or_default()) } else { push };
    let force = match &waits {
        Some(waits) => format!("Force push with lease{waits}"),
        None => "Force push with lease…".to_owned(),
    };
    let items = vec![
        MenuItem::new(push).shortcut("mod+p").disabled(busy || rebasing).on_select(move || store.sync(Remote::Push)),
        MenuItem::new(force).shortcut("mod+alt+p").disabled(busy || in_progress || !upstream).on_select(move || confirm_force_push(store)),
    ];
    let menu = popup_menu_at(items, at);
    spawn(async move {
        menu.await;
    });
}

/// The toolbar; `refresh` is put on its Refresh button, for the error
/// bar's Dismiss to give it the focus.
pub fn toolbar(refresh: ElementRef) -> impl IntoElement {
    let store = store();
    let prefs = prefs();
    // A repository not read yet takes no action (Store::run_then).
    let busy = move || store.busy.get() || !store.loaded.get();
    // What would fight an operation in progress waits for it (A11): Pull,
    // New branch, Stash, Pop, Undo, Redo; Push during a rebase (HEAD is
    // detached).
    let in_progress = move || store.operation().is_some();
    let rebasing = move || store.operation().is_some_and(|o| o.kind == crate::operation::Kind::Rebase);
    // Their tooltips say why while one is: "· finish or abort the merge first".
    let waits = move || store.operation().map(|o| format!("finish or abort the {} first", o.noun()));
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
    let pull_tip = move || {
        SharedString::from(match waits() {
            Some(why) => format!("Pull{} (⇧⌘P) · {why}", pull().suffix()),
            None => format!("Pull{} (⇧⌘P)", pull().suffix()),
        })
    };
    let undo_label = move || SharedString::from(store.undo_label().unwrap_or_else(|| "Nothing to undo".to_owned()));
    let redo_label = move || SharedString::from(store.redo_label().unwrap_or_else(|| "Nothing to redo".to_owned()));
    let undo = tool_button_why(
        Icon::Undo,
        undo_label,
        "⌘Z",
        waits,
        move || busy() || in_progress() || store.undo_label().is_none(),
        move || store.undo(),
    );
    let redo = tool_button_why(
        Icon::Redo,
        redo_label,
        "⇧⌘Z",
        waits,
        move || busy() || in_progress() || store.redo_label().is_none(),
        move || store.redo(),
    );
    // Push, with its menu on a right-click or ⌃↩.
    let push_at = element_ref();
    let push_tip = move || {
        if rebasing() {
            return SharedString::from(format!("Push (⌘P) · {}", waits().unwrap_or_default()));
        }
        SharedString::from(if has_upstream(store) {
            "Push (⌘P) · right-click for Force push"
        } else {
            "Push (⌘P) · Force push needs an upstream"
        })
    };
    let push = view()
        .element_ref(&push_at)
        .tooltip(hint_bound(push_tip))
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                spawn(async move {
                    if let Some(place) = push_at.measure().await {
                        push_menu(store, Point::new(place.page.x, place.page.y + place.frame.size.height));
                    }
                });
            }
        })
        .child(
            tool_button(Icon::Push, "Push", move || store.sync(Remote::Push))
                .disabled(move || busy() || rebasing())
                .on_context_menu(move |e: &ContextMenuEvent| push_menu(store, e.page_position)),
        );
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
                                        untracked(|| {
                                            view()
                                                .tooltip(hint_bound(move || r.fetch_note.get().unwrap_or_default()))
                                                .child(line())
                                                .into_element()
                                        })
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
                        tool_button(Icon::Pull, "Pull", move || store.sync(Remote::Pull(untracked(pull))))
                            .disabled(move || busy() || in_progress()),
                    ),
                    push,
                ]))
                .child(group([
                    // ⇧⌘N, ⌥⌘S and ⇧⌥⌘S are the menu bar's (shell::menu_bar).
                    tool_button_why(
                        Icon::Branch,
                        || SharedString::from("New branch"),
                        "⇧⌘N",
                        waits,
                        move || busy() || in_progress(),
                        move || {
                            super::branch_menu::ask_new_branch(store);
                        },
                    ),
                    tool_button_why(
                        Icon::Stash,
                        move || super::stash::stash_label(store),
                        "⌥⌘S",
                        waits,
                        move || busy() || in_progress() || store.change_count() == 0,
                        move || super::stash::ask_stash(store),
                    ),
                    tool_button_why(
                        Icon::Pop,
                        move || super::stash::pop_label(store),
                        "⇧⌥⌘S",
                        waits,
                        move || busy() || in_progress() || store.newest_stash().is_none(),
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
            // The history's search band (⌘F), selected while it shows.
            with_hint(
                tool_toggle(
                    Icon::Search,
                    "Search history",
                    move || store.search().open.get(),
                    move || {
                        if store.search().open.get_untracked() {
                            store.close_search();
                        } else {
                            store.open_search();
                        }
                    },
                )
                .disabled(move || !store.loaded.get()),
                "Search history (⌘F)",
            ),
        ]))
}
