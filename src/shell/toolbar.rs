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
use crate::keymap::CommandId;
use crate::prefs::hinted;
use crate::store::store;
use crate::ui::controls::{hint_bound, tool_toggle, with_hint_bound};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, typography::Type};

/// Where the window's controls sit from the window's left edge, and their
/// size (macOS's traffic lights, 100 % of the system's own).
const CONTROLS_X: f32 = 8.0;
const CONTROLS_SIZE: f32 = 14.0;

/// Hides the system's title bar: the tabs and the toolbar draw their own,
/// the window's controls over the tabs' top.
pub fn hide_title_bar() {
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    let height = t::zf(t::TOOLBAR_H);
    bar.height = Some(px(height));
    // The controls at an explicit place in the band's middle: nsh then
    // writes them once the system's layout is done, which keeps the three
    // on one row at a tall band (centring them itself, the green one was
    // sometimes left off the row at 150 %).
    bar.controls_offset = Some(Point::new(px(CONTROLS_X), px(((height - CONTROLS_SIZE) / 2.0).round())));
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
        .h(zpx(t::TOOLBAR_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap(zpx(16.0))
        .pl(move || px(super::rail::toolbar_lead(fold, t::zf(LEAD))))
        .pr(zpx(12.0))
        .window_drag(true)
        .test_id("toolbar")
        // The window's frame: the rail's fill, so the rail and the title
        // bar read as one L around the content panel, whose rounded corner
        // parts them from it (docs/design/rail.md §4). No hairline: the
        // panel's edge is the line.
        .bg(t::rail)
        .transition_colors()
        .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
        .ease_in_out()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(zpx(2.0))
                .test_id("toolbar-title")
                // The repository's name, bold, and its branch quieter: the
                // rail's tab's tones, which hold their contrast on the
                // frame's fill (the hue is the frame's own).
                .child(
                    Type::Title
                        .apply(text(move || store.snapshot.with(|s| s.name.clone())))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground)
                        .truncate(),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(zpx(4.0))
                        .text_color(t::rail_muted)
                        .child(icon(Icon::Branch, 12.0))
                        .child(Type::Meta.apply(text(move || store.head_name())).truncate().min_w(px(0.0)))
                        .child(when(
                            move || remote().is_some(),
                            move || {
                                let arrive = motion().entering(motion::rise());
                                let line = move || {
                                    Type::Meta
                                        .apply(text(move || remote().unwrap_or_default()))
                                        .text_color(move || if quiet() { t::rail_muted() } else { theme().foreground })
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
        // Insights (⇧⌘I) and Search (⌘F), one group at the window's corner:
        // each selected while its page or band shows (docs/design/insights-2.md,
        // §2.1).
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(zpx(4.0))
                .flex_shrink_0()
                .child(with_hint_bound(
                    tool_toggle(
                        Icon::Insights,
                        "Insights",
                        move || store.insights().open.get(),
                        move || {
                            if store.insights().open.get_untracked() {
                                store.close_insights();
                            } else {
                                store.open_insights();
                            }
                        },
                    )
                    .disabled(move || !store.loaded.get()),
                    || SharedString::from(hinted("Insights", CommandId::Insights)),
                ))
                .child(with_hint_bound(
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
                    || SharedString::from(hinted("Search history", CommandId::SearchHistory)),
                )),
        )
}
