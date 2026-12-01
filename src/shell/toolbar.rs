//! The open repository's top bar, which is also the window's title bar:
//! its name, branch and remote status, and the history's search. The
//! actions are in the floating dock (`shell::dock`).

use nsh_base::theme;
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes},
    element::desktop::current_window,
    prelude::*,
};

use crate::git::Remote;
use crate::store::store;
use crate::ui::controls::{hint_bound, tool_toggle, with_hint};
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

/// The toolbar's leading padding beside an unfolded rail (`px_3`).
const LEAD: f32 = 12.0;

/// The top bar: the window's drag area, the repository's name, its branch
/// and remote status, and Search.
pub fn toolbar() -> impl IntoElement {
    let store = store();
    // A background fetch says so quietly; a failed one leaves a quiet note,
    // never the error bar.
    let r = store.remote();
    let remote = move || match r.running.get() {
        Some(running) => Some(format!("· {}…", running.label())),
        None if r.background.get() => Some(format!("· {}…", Remote::Fetch.label())),
        None => r.fetch_note.with(Option::is_some).then(|| "· Couldn't fetch".to_owned()),
    };
    let quiet = move || r.running.get().is_none() && (r.background.get() || r.fetch_note.with(Option::is_some));
    // Past the window's controls, which reach over the toolbar's leading
    // end while the rail is folded (and glide with it).
    let fold = use_context::<crate::ui::controls::RailFold>();
    view()
        .h(px(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap_4()
        .pl(move || px(super::rail::toolbar_lead(fold, LEAD)))
        .pr_3()
        .window_drag(true)
        .bg(move || theme().background)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .test_id("toolbar-title")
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
        // The history's search band (⌘F), selected while it shows.
        .child(with_hint(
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
        ))
}
