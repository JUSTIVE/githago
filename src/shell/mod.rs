//! The window: the repository tabs, then the open repository's toolbar
//! and its three panes.

mod branch_menu;
mod changes;
mod commit_menu;
mod details;
mod diff;
mod github;
mod history;
mod menu_bar;
mod prompt;
mod rail;
#[cfg(debug_assertions)]
mod scene;
mod settings;
mod sidebar;
mod stash;
mod toolbar;

use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::prefs::prefs;
use crate::store::store;
use crate::ui::controls::{Size, Variant, button, glide, icon_button};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{motion, size, typography::Type};
use crate::workspace::workspace;

/// Debug builds: whether the `GITHAGO_SCENE` asked for starts with no
/// repository open (`empty-window`), and holds the first read for
/// `first-load`. Called before the workspace is made.
#[cfg(debug_assertions)]
pub fn prepare_scene() -> bool {
    scene::prepare()
}

/// The platform's appearance for Settings' choice.
pub fn platform_appearance(chosen: crate::settings::Appearance) -> nsh_core::platform::Appearance {
    use crate::settings::Appearance as A;
    use nsh_core::platform::Appearance as P;
    match chosen {
        A::System => P::System,
        A::Light => P::Light,
        A::Dark => P::Dark,
    }
}

/// At the root: the window follows Settings (appearance and accent, live),
/// the shown repository is fetched in the background, and the menu bar
/// follows the window.
pub fn follow_settings() {
    let prefs = prefs();
    let ws = workspace();
    // `GITHAGO_APPEARANCE` (screenshots) holds for this run until the user
    // picks another appearance; the launch one came with the window.
    let fixed = std::env::var_os("GITHAGO_APPEARANCE").is_some();
    let first = stored(true);
    effect(move || {
        let chosen = prefs.get(|s| s.appearance);
        if !(first.replace(false) && fixed) {
            set_color_scheme(platform_appearance(chosen));
        }
    });
    let accent = computed(move || prefs.get(|s| s.accent));
    let installed = stored(untracked(|| accent.get()));
    effect(move || {
        let a = accent.get();
        if installed.replace(a) != a {
            crate::ui::theme::install_accent(a);
        }
    });
    auto_fetch(ws, prefs);
    menu_bar::menu_bar();
    #[cfg(debug_assertions)]
    scene::apply_root();
}

/// How often the background fetch looks whether it is due.
const FETCH_CHECK: Duration = Duration::from_secs(30);

/// The background fetch (Settings ▸ Fetch automatically): one app-level
/// check every `FETCH_CHECK`, on a tab switch and on a change of the
/// setting. It fetches only the shown tab, still open, once its interval
/// has passed since its last fetch or background attempt, never with an
/// operation: a busy store (or one already fetching) is skipped until the
/// next check, and an operation started meanwhile stops the fetch
/// (specs/AutoFetch.tla, `Check`; specs/AutoFetchRetry.tla).
fn auto_fetch(ws: crate::workspace::Workspace, prefs: crate::prefs::Prefs) {
    let check = move || {
        let every = prefs.values.with_untracked(crate::settings::Settings::auto_fetch_interval);
        // The shown tab, looked up now: a closed one is no longer listed.
        let Some(repo) = ws.active.get_untracked().and_then(|id| ws.get(id)) else { return };
        let store = repo.store;
        if crate::settings::fetch_due(every, store.fetch_since(), nsh_core::time::now()) {
            store.background_fetch();
        }
    };
    set_interval(FETCH_CHECK, check);
    effect(move || {
        ws.active.get();
        prefs.get(|s| s.auto_fetch_minutes);
        untracked(check);
    });
}

/// The window: the repository tabs down the left, and the open
/// repository beside them, made again (cross-fading in) when another tab
/// is shown. Settings covers the repository, which stays mounted under it
/// (hidden), so leaving returns to it as it was.
pub fn window() -> impl IntoElement {
    let ws = workspace();
    let prefs = prefs();
    toolbar::hide_title_bar();
    let shown = computed(move || ws.active.get());
    let in_settings = move || prefs.shown.get();
    view()
        .relative()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(rail::rail())
        .child(
            view()
                .relative()
                .flex_1()
                .min_w(px(0.0))
                .child(view().flex_1().style_when(in_settings, Styled::hidden).child(dynamic(move || {
                    let id = shown.get();
                    untracked(|| match id.and_then(|id| ws.get(id)) {
                        Some(repo) => {
                            provide_context(repo.store);
                            let arrive = motion().entering(motion::fade());
                            view().flex_1().bind_motion(&arrive).child(repository()).into_element()
                        }
                        None => empty().into_element(),
                    })
                })))
                .child(when(in_settings, settings::settings_page)),
        )
}

/// No repository open: a headline and the way to open one.
fn empty() -> impl IntoElement {
    let ws = workspace();
    let open = element_ref();
    // The one thing to do here has the keyboard.
    set_timeout(Duration::ZERO, move || open.focus());
    let arrive = motion().entering(motion::enter(
        motion::SLOW,
        Easing::EaseOut,
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, motion::SLIDE)],
    ));
    view().flex_1().window_drag(true).child(
        view()
            .flex_1()
            .items_center()
            .bind_motion(&arrive)
            .child(view().flex_grow(1.0))
            .child(Type::Hero.apply(text("No repository open")))
            .child(Type::Body.apply(text("Open a folder that holds a git repository.")).mt_2().text_color(move || theme().muted_foreground))
            .child(button("Open repository…", Variant::Primary, Size::Lg, move || ws.pick()).element_ref(&open).mt_6())
            .child(Type::Meta.apply(text("⌘O")).mt_2())
            .child(view().flex_grow(2.0)),
    )
}

/// The error bar under the toolbar: an alert glyph, git's message
/// (wrapping to four lines), Copy and Dismiss.
fn error_bar(refresh: ElementRef) -> impl IntoElement {
    let store = store();
    let message = move || store.error.get().or(store.load_error.get()).unwrap_or_default();
    // The Dismiss button has the keyboard focus (Tab took it there).
    let dismiss = element_ref();
    let dismiss_focused = stored(false);
    dismiss.on_focus_in(move || {
        dismiss_focused.replace(true);
    });
    dismiss.on_focus_out(move || {
        dismiss_focused.replace(false);
    });
    let arrive = motion().entering(motion::fade());
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .min_h(px(36.0))
        .bg(move || theme().destructive.opacity(0.1))
        .role(AccessibilityRole::Alert)
        .label(move || SharedString::from(format!("Error: {}", message())))
        .child(icon(Icon::Alert, size::GLYPH_SM).text_color(move || theme().destructive).bind_motion(&arrive))
        .child(Type::Body.apply(text(message)).flex_1().min_w(px(0.0)).number_of_lines(4).selectable(true).bind_motion(&arrive))
        .child(icon_button(Icon::Copy, "Copy error", move || set_clipboard(message().to_string())))
        .child(
            icon_button(Icon::Close, "Dismiss", move || {
                // The user closed it: the panes below glide up.
                glide(motion::BASE);
                store.dismiss_error();
                // The button goes with the bar: the keyboard's
                // focus moves to Refresh, which says it is reading.
                if dismiss_focused.replace(false) {
                    refresh.focus();
                }
            })
            .element_ref(&dismiss),
        )
}

/// One repository: its toolbar, then the sidebar, history and changes.
fn repository() -> impl IntoElement {
    let store = store();
    #[cfg(debug_assertions)]
    scene::apply(store);
    // The tab shown is watched while this view lives (A2): never a hidden,
    // never-shown or closed one.
    store.watch();
    let refresh = element_ref();
    let diff_moves = diff::DiffMotion::new();
    let prompt_moves = prompt::PromptMotion::new();
    // Another tab shown while the diff's exit plays: it still closes.
    cleanup(move || diff_moves.finish(store));
    // Escape steps back: the dialog, then the diff, then the selection.
    let prefs = prefs();
    on_key("escape", move |_| {
        // Settings over the repository owns Escape.
        if prefs.shown.get_untracked() {
            return;
        }
        // A second Escape while the dialog's exit plays is spent on it,
        // not on the diff behind it.
        if prompt_moves.leaving(store) {
            return;
        }
        store.step_back(
            move || {
                prompt_moves.close(store);
            },
            move || diff_moves.close(store),
        );
    });
    // The bar coming in: the panes below glide down.
    let has_error = computed(move || store.error.with(Option::is_some) || store.load_error.with(Option::is_some));
    effect(move || {
        if has_error.get() {
            glide(motion::BASE);
        }
    });
    view()
        .relative()
        .flex_1()
        .child(toolbar::toolbar(refresh))
        .child(when(move || has_error.get(), move || error_bar(refresh)))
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
                        .bind_motion(&diff_moves.history)
                        .style_when(move || store.diff.with(Option::is_some), Styled::hidden)
                        .child(history::history()),
                )
                .child(when(move || store.diff.with(Option::is_some), move || diff::diff_pane(diff_moves)))
                .child(
                    view()
                        .flex_shrink_0()
                        .child(dynamic(move || {
                            // The stash pane, a commit's details, or the changes.
                            let pane = if store.stash().selected.with(Option::is_some) {
                                0
                            } else if store.selected.with(Option::is_some) {
                                1
                            } else {
                                2
                            };
                            untracked(|| match pane {
                                0 => stash::stash_pane().into_element(),
                                1 => details::details().into_element(),
                                _ => changes::changes().into_element(),
                            })
                        })),
                ),
        )
        .child(prompt::prompt_layer(prompt_moves))
}
