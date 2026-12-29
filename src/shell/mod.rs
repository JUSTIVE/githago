//! The window: the repository tabs, then the open repository's toolbar
//! and its three panes.

mod branch_menu;
mod changes;
mod commit_menu;
mod details;
mod diff;
mod dock;
mod file_menu;
mod file_view;
pub(crate) mod flight;
mod github;
mod history;
mod insights;
pub(crate) mod keys;
mod menu_bar;
mod palette;
mod prompt;
mod pull;
mod rail;
#[cfg(debug_assertions)]
mod scene;
mod settings;
mod shortcuts;
mod sidebar;
mod stash;
mod tag_menu;
mod toolbar;

use std::rc::Rc;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::prefs::prefs;
use crate::store::{Store, store};
use crate::ui::controls::{Divider, Size, Variant, banner, button, glide, hint_bound, icon_button, pane_divider};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, size, typography::Type};
use crate::workspace::workspace;

/// Elements the focus can be put on after an action, by key (a hunk's
/// button, a file row): each adds its ref as it is made, or as its key
/// changes (a recycled list cell), and takes it out as it goes; a key's
/// newer element is not taken out by an older one going.
#[derive(Clone)]
pub(crate) struct KeyRefs<K>(std::rc::Rc<std::cell::RefCell<Keyed<K>>>);

/// [`KeyRefs`]' elements: the count of refs made, and each key's newest
/// ref with its number.
type Keyed<K> = (u64, std::collections::HashMap<K, (u64, ElementRef)>);

impl<K> Default for KeyRefs<K> {
    fn default() -> Self {
        Self(std::rc::Rc::default())
    }
}

impl<K: std::hash::Hash + Eq + Clone + 'static> KeyRefs<K> {
    fn put(&self, key: K, at: ElementRef) -> u64 {
        let mut refs = self.0.borrow_mut();
        refs.0 += 1;
        let made = refs.0;
        refs.1.insert(key, (made, at));
        made
    }

    fn take(&self, key: &K, made: u64) {
        let mut refs = self.0.borrow_mut();
        if refs.1.get(key).is_some_and(|(m, _)| *m == made) {
            refs.1.remove(key);
        }
    }

    /// A ref for the element of `key`, made under the element's owner.
    pub(crate) fn of(&self, key: K) -> ElementRef {
        let at = element_ref();
        let made = self.put(key.clone(), at);
        let refs = self.clone();
        cleanup(move || refs.take(&key, made));
        at
    }

    /// Keeps `at` as the element whose key is `key()` now (a list cell
    /// that shows another item as the list changes). The ref is made by
    /// the caller: a row may be kept by two lists of refs.
    pub(crate) fn bound_at(&self, at: ElementRef, key: impl Fn() -> K + 'static) {
        let refs = self.clone();
        let held: std::rc::Rc<std::cell::RefCell<Option<(K, u64)>>> = std::rc::Rc::default();
        let now = held.clone();
        effect(move || {
            let key = key();
            let mut now = now.borrow_mut();
            if let Some((old, made)) = now.take() {
                refs.take(&old, made);
            }
            let made = refs.put(key.clone(), at);
            *now = Some((key, made));
        });
        let refs = self.clone();
        cleanup(move || {
            if let Some((old, made)) = held.borrow_mut().take() {
                refs.take(&old, made);
            }
        });
    }

    /// The element of `key`, if there is one now.
    pub(crate) fn get(&self, key: &K) -> Option<ElementRef> {
        self.0.borrow().1.get(key).map(|(_, r)| *r)
    }
}

/// Debug builds: the accent `GITHAGO_SCENE=accent-<key>` forces on every
/// repository for the run.
#[cfg(debug_assertions)]
pub fn scene_accent() -> Option<crate::ui::theme::Accent> {
    scene::forced_accent()
}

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

/// At the root: the window follows Settings (appearance, live; the accent
/// follows the shown repository, in `window`),
/// the shown repository is fetched in the background, and the menu bar
/// follows the window.
pub fn follow_settings() {
    let prefs = prefs();
    let ws = workspace();
    // `GITHAGO_APPEARANCE` (screenshots) holds for this run until the user
    // picks another appearance; the launch one came with the window.
    let fixed = std::env::var_os("GITHAGO_APPEARANCE").is_some();
    let first = stored(true);
    // Narrowed: another setting saved (a column's width, a highlighted
    // author) does not set the appearance again, which would undo the
    // fixed one.
    let appearance = computed(move || prefs.get(|s| s.appearance));
    effect(move || {
        let chosen = appearance.get();
        if first.replace(false) && fixed {
            // Set here too: a host that runs the root without `main` (nsh's
            // test host, scripts/shot.sh) opened the window in the system's.
            set_color_scheme(crate::launch_appearance());
        } else {
            set_color_scheme(platform_appearance(chosen));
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

/// What the mouse's Back button does in the repository shown: the pane
/// there sets it while it lives (`repository`), and the window, which hears
/// the button over every pane, calls it. The token is the pane's, so a pane
/// going away never clears the one that replaced it.
#[derive(Clone, Copy)]
struct MouseBack(Stored<Option<BackSlot>>);

/// A pane's Back and its token.
struct BackSlot {
    token: u64,
    back: Rc<dyn Fn()>,
}

impl MouseBack {
    fn new() -> Self {
        Self(stored(None))
    }

    /// The shown pane's: returns its token.
    fn set(self, back: impl Fn() + 'static) -> u64 {
        let token = self.0.with(|b| b.as_ref().map_or(0, |s| s.token)) + 1;
        self.0.replace(Some(BackSlot { token, back: Rc::new(back) }));
        token
    }

    fn clear(self, token: u64) {
        self.0.try_with(|b| {
            if b.as_ref().is_some_and(|s| s.token == token) {
                *b = None;
            }
        });
    }

    /// The mouse's Back button was pressed (docs/design/nsh-0.10.md, 4.1):
    /// the same as the on-screen Back of the page shown. Nothing with the
    /// palette or the Clone dialog up (a stray button never dismisses what
    /// asks a question), and never what Escape clears (a search, a selection).
    fn press(self, ws: crate::workspace::Workspace, prefs: crate::prefs::Prefs) {
        if untracked(palette::is_open) || ws.cloning.get_untracked() {
            return;
        }
        // Settings' own dialog (Add remote, Remove) is the repository's
        // prompt, and a shortcut being recorded is Escape's too: Back
        // leaves both alone.
        if prefs.recording.get_untracked() || ws.current().is_some_and(|r| r.store.prompt.with_untracked(Option::is_some)) {
            return;
        }
        if prefs.shown.get_untracked() {
            prefs.close();
            return;
        }
        if let Some(back) = self.0.with(|b| b.as_ref().map(|s| s.back.clone())) {
            back();
        }
    }
}

/// The window: the repository tabs down the left, and the open
/// repository beside them, made again (cross-fading in) when another tab
/// is shown. Settings covers the repository, which stays mounted under it
/// (hidden), so leaving returns to it as it was.
pub fn window() -> impl IntoElement {
    let ws = workspace();
    let prefs = prefs();
    let mouse_back = MouseBack::new();
    provide_context(mouse_back);
    // The title bar is as tall as the toolbar band, so the window's
    // controls stay centred in it as the zoom steps. It is set once, at
    // the zoom read at launch; a step sets it again on the next frame
    // (after the layout, so AppKit's buttons are not left half-placed) and
    // only when the height changed.
    let applied = stored(untracked(|| crate::ui::theme::zf(crate::ui::theme::TOOLBAR_H)));
    toolbar::hide_title_bar();
    effect(move || {
        let height = crate::ui::theme::zf(crate::ui::theme::TOOLBAR_H);
        if (applied.with(|a| *a) - height).abs() <= f32::EPSILON {
            return;
        }
        set_timeout(Duration::ZERO, move || {
            let height = crate::ui::theme::zf(crate::ui::theme::TOOLBAR_H);
            if (applied.replace(height) - height).abs() > f32::EPSILON {
                toolbar::hide_title_bar();
            }
        });
    });
    // The rail's fold, which the toolbar follows too.
    provide_context(rail::fold(prefs));
    // The sidebar's width and where it stands, for the panes and for the
    // wash under the pane that is switching.
    let geometry = sidebar::Geometry::new(prefs);
    provide_context(geometry);
    // The app's accent is the shown repository's colour (its pick, else the
    // one its name gives; Blue with none open).
    let accent_of =
        move |id: Option<u64>| id.and_then(|id| ws.get(id)).map_or_else(crate::ui::theme::Accent::default, |r| prefs.accent_for(r.store));
    let installed = stored(untracked(|| accent_of(ws.active.get())));
    // Whatever the root installed before the workspace existed, the shown
    // tab's colour is the one in the tokens from here on: `installed` is
    // only a cache of it, so it is written once, unconditionally.
    crate::ui::theme::install_repo_accent(installed.get());
    let install = move |a: crate::ui::theme::Accent| {
        if installed.replace(a) != a {
            crate::ui::theme::install_repo_accent(a);
        }
    };
    // The repository pane follows the shown tab, one frame after the press,
    // so the press's own commit carries only the rail's change and the fill
    // starts at once (docs/design/rail-first-show.md §7.2, N). The tokens
    // swap in that same commit as the pane, so the new pane never shows the
    // old repository's colour and the slide's first frames stay clear
    // (docs/design/repo-accent-and-sidebar-width.md §7.2). A closed tab's
    // pane, and every pane under reduced motion, go at once: nothing slides.
    let shown = signal(untracked(|| ws.active.get()));
    let show = move |id: Option<u64>| {
        batch(|| {
            install(untracked(|| accent_of(id)));
            shown.set(id);
        });
    };
    effect(move || {
        let id = ws.active.get();
        untracked(|| {
            let gone = shown.get_untracked().is_some_and(|s| ws.get(s).is_none());
            if gone || reduce_motion() || shown.get_untracked() == id {
                show(id);
            } else {
                spawn(async move {
                    next_frame().await;
                    if ws.active.get_untracked() == id {
                        show(id);
                    }
                });
            }
        });
    });
    // A pick in Settings for the shown repository recolours the app at once.
    effect(move || install(accent_of(shown.get())));
    // The sidebar's wash behind the repository pane: while the pane fades
    // in on a switch, its place shows the old hue crossing to the new, not
    // the window's background. It starts where the sidebar does (under the
    // toolbar and the bars, which have fills of their own).
    let underlay = when(
        move || shown.get().is_some() && geometry.top.get().is_some(),
        move || {
            view()
                .absolute()
                .left(px(0.0))
                .bottom(px(0.0))
                .top(move || px(geometry.top.get().unwrap_or_default()))
                .w(move || px(geometry.width.get()))
                // Under the panel's rounded corner when nothing stands
                // between the title bar and the sidebar.
                .rounded_tl(move || {
                    let under_title = geometry.top.get().unwrap_or_default() <= crate::ui::theme::zf(crate::ui::theme::TOOLBAR_H) + 0.5;
                    if under_title { crate::ui::theme::radius::lg() } else { px(0.0) }
                })
                .bg(move || theme().sidebar)
                .transition_colors()
                .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
                .ease_in_out()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .test_id("sidebar-underlay")
        },
    );
    // The toolbar's band under the title bar, in the frame's fill (the
    // rail's): the toolbar fades in with its pane (at launch, and on every
    // switch), and without this the title bar showed the window's
    // background until the fade was done, so its colour seemed to arrive
    // late. A square of it reaches below the band at the leading edge, so
    // the frame shows past the content panel's rounded corner while the
    // pane fades in too (docs/design/rail.md §4).
    let frame = move || {
        view()
            .absolute()
            .bg(t::rail)
            .transition_colors()
            .duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR })
            .ease_in_out()
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
    };
    let title_underlay = when(
        move || shown.get().is_some(),
        move || {
            view()
                .absolute()
                .inset(px(0.0))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(frame().left(px(0.0)).right(px(0.0)).top(px(0.0)).h(move || px(t::zf(t::TOOLBAR_H))).test_id("title-underlay"))
                .child(frame().left(px(0.0)).top(move || px(t::zf(t::TOOLBAR_H))).size(t::radius::lg))
        },
    );
    let in_settings = move || prefs.shown.get();
    view()
        .relative()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        // The mouse's Back button, over every pane; Forward and the others
        // do nothing here.
        .on_aux_click(move |e: &AuxClickEvent| {
            if e.button == AuxClickButton::Back {
                mouse_back.press(ws, prefs);
            }
        })
        .child(rail::rail())
        .child(
            view()
                .relative()
                .flex_1()
                .min_w(px(0.0))
                .child(view().relative().flex_1().style_when(in_settings, Styled::hidden).child(title_underlay).child(underlay).child(
                    dynamic(move || {
                        let id = shown.get();
                        untracked(|| match id.and_then(|id| ws.get(id)) {
                            Some(repo) => {
                                #[cfg(debug_assertions)]
                                crate::rail_probe::record(
                                    "pane",
                                    format!("repository pane made, loaded: {}", repo.store.loaded.get_untracked()),
                                );
                                provide_context(repo.store);
                                let arrive = motion().entering(motion::fade());
                                view().flex_1().bind_motion(&arrive).child(repository()).into_element()
                            }
                            None => empty().into_element(),
                        })
                    }),
                ))
                .child(when(in_settings, settings::settings_page))
                .child(zoom_indicator()),
        )
        // ⌘K's palette, over everything, rail included.
        .child(palette::palette_layer())
        .child(when(move || ws.cloning.get(), rail::clone_dialog))
}

/// The percentage after a zoom step: a pill over the content, centred
/// below the toolbar. One pill serves repeated steps (its number updates in
/// place and the hold restarts); it fades out `INDICATOR_HOLD` after the
/// last, or just goes under reduced motion. Not shown at launch.
fn zoom_indicator() -> impl IntoElement {
    use crate::ui::theme::zoom;
    let prefs = prefs();
    let shown = signal(false);
    let m = motion();
    // Each step's number, and which step's hold is still running.
    let seen = stored(untracked(|| prefs.zoomed.get()));
    let step = stored(0_u64);
    effect(move || {
        let n = prefs.zoomed.get();
        if seen.replace(n) == n {
            return;
        }
        let mine = step.with(|s| {
            *s += 1;
            *s
        });
        let mounted = untracked(|| shown.get());
        // Another step during the fade: the pill is back at rest.
        m.reset();
        if !mounted && !reduce_motion() {
            m.play(motion::enter(motion::FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0), (MotionChannel::Scale, motion::ENTER)]));
        }
        shown.set(true);
        set_timeout(Duration::from_millis(zoom::INDICATOR_HOLD as u64), move || {
            if step.with(|s| *s) != mine {
                return;
            }
            #[cfg(debug_assertions)]
            if scene::holds_zoom_pill() {
                return;
            }
            if reduce_motion() {
                shown.set(false);
                return;
            }
            let end = m.play(motion::exit(motion::FAST, Easing::EaseIn, &[(MotionChannel::Opacity, 0.0)]));
            spawn(async move {
                let _ = end.await;
                if step.with(|s| *s) == mine {
                    shown.set(false);
                }
            });
        });
    });
    let label = move || SharedString::from(zoom::label(prefs.get(|s| s.zoom)));
    when(
        move || shown.get(),
        move || {
            view()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .top(move || px(crate::ui::theme::zf(crate::ui::theme::TOOLBAR_H) + crate::ui::theme::zf(zoom::INDICATOR_TOP)))
                .flex_row()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(crate::ui::controls::zoom_pill(label).bind_motion(&m))
        },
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
        &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, motion::slide())],
    ));
    view().flex_1().window_drag(true).child(
        view()
            .flex_1()
            .items_center()
            .bind_motion(&arrive)
            .child(view().flex_grow(1.0))
            .child(Type::Hero.apply(text("No repository open")))
            .child(
                Type::Body
                    .apply(text("Open a folder that holds a git repository."))
                    .mt(zpx(8.0))
                    .text_color(move || theme().muted_foreground),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(zpx(8.0))
                    .mt(zpx(24.0))
                    .child(button("Open repository…", Variant::Primary, Size::Lg, move || ws.pick()).element_ref(&open))
                    .child(button("Clone from GitHub…", Variant::Default, Size::Lg, move || ws.ask_clone())),
            )
            .child(
                Type::Meta
                    .apply(text(move || {
                        SharedString::from(crate::prefs::shortcut_label(crate::keymap::CommandId::OpenRepository).unwrap_or_default())
                    }))
                    .mt(zpx(8.0)),
            )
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
        .gap(zpx(8.0))
        .px(zpx(12.0))
        .py(zpx(8.0))
        .min_h(zpx(36.0))
        .bg(move || theme().destructive.opacity(0.1))
        // A seam where its tint meets the panes under it.
        .border_b(t::seam_w)
        .border_color(t::seam)
        .role(AccessibilityRole::Alert)
        .label(move || SharedString::from(format!("Error: {}", message())))
        .child(icon(Icon::Alert, size::GLYPH_SM).text_color(move || theme().destructive).bind_motion(&arrive))
        .child(Type::Body.apply(text(message)).flex_1().min_w(px(0.0)).number_of_lines(4).selectable(true).bind_motion(&arrive))
        .child(icon_button(Icon::Copy, "Copy error", move || {
            drop(set_clipboard_text(message().to_string()));
        }))
        .child(
            icon_button(Icon::Close, "Dismiss", move || {
                // Read before the bar goes: dismissing disposes the bar,
                // and `dismiss_focused` with it.
                let focused = dismiss_focused.replace(false);
                // The user closed it: the panes below glide up.
                glide(motion::BASE);
                store.dismiss_error();
                // The button goes with the bar: the keyboard's
                // focus moves to Refresh, which says it is reading.
                if focused {
                    refresh.focus();
                }
            })
            .element_ref(&dismiss),
        )
}

/// Abort (the banner, the menu bar): a confirm naming what happens, red
/// once a file has been resolved in this operation (its resolution is
/// lost), then `--abort`.
pub fn confirm_abort(store: Store) {
    let Some(op) = store.operation_untracked() else { return };
    if !op.abortable() || store.busy.get_untracked() {
        return;
    }
    let resolved = store.progress().resolved.with_untracked(Vec::len);
    let noun = op.noun();
    let mut description = format!("{} goes back to where it was before the {noun}.", op.head);
    if resolved > 0 {
        let files = if resolved == 1 {
            "The file you resolved loses its resolution.".to_owned()
        } else {
            format!("The {resolved} files you resolved lose their resolutions.")
        };
        description = format!("{description} {files}");
    }
    let button = if op.kind == crate::operation::Kind::Stash { "Abort".to_owned() } else { format!("Abort {noun}") };
    spawn(async move {
        let alert = nsh_base::alert_dialog().title(format!("Abort the {noun}?")).description(description).cancel("cancel", "Cancel");
        let alert = if resolved > 0 { alert.destructive("ok", button) } else { alert.action("ok", button) };
        if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
            glide(motion::BASE);
            store.abort_op();
        }
    });
}

/// Skip commit (the banner, the menu bar): a plain confirm, as Undo after
/// the rebase brings the branch back.
pub fn confirm_skip(store: Store) {
    let Some(op) = store.operation_untracked() else { return };
    if !op.skippable() || store.busy.get_untracked() {
        return;
    }
    let what = op.stopped_at.clone().unwrap_or_else(|| "this commit".to_owned());
    let description = format!(
        "The rebased {head} won't have this commit. Undo after the {noun} brings {head} back as it was.",
        head = op.head,
        noun = op.noun()
    );
    spawn(async move {
        let alert = nsh_base::alert_dialog()
            .title(format!("Skip {what}?"))
            .description(description)
            .cancel("cancel", "Cancel")
            .action("ok", "Skip commit");
        if matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok")) {
            store.skip_op();
        }
    });
}

/// The in-progress banner (docs/design/everyday-git-2.md, A11): what is
/// under way and how many files are conflicted, with Abort, Skip commit
/// (a rebase, a sequence, `am`) and Continue (or Done, for a stash),
/// enabled once no conflict is left.
fn in_progress_banner(store: Store, refocus: Stored<bool>) -> impl IntoElement {
    let op = computed(move || store.operation());
    // The keyboard is in the banner: a Continue, Skip or Abort pressed
    // then gives it to the history (or Refresh) if the banner goes.
    let me = element_ref();
    let inside = stored(false);
    me.on_focus_in(move || {
        inside.replace(true);
    });
    me.on_focus_out(move || {
        inside.replace(false);
    });
    let pressed = move || {
        refocus.replace(inside.with(|i| *i));
    };
    let title = move || SharedString::from(op.with(|o| o.as_ref().map(crate::operation::Operation::title).unwrap_or_default()));
    let detail = move || SharedString::from(op.with(|o| o.as_ref().map(|o| o.detail(store.conflicted())).unwrap_or_default()));
    let busy = move || store.busy.get();
    let left = move || store.conflicted();
    let noun = move || op.with(|o| o.as_ref().map_or("operation", crate::operation::Operation::noun));
    let abort = button("Abort", Variant::Ghost, Size::Md, move || {
        pressed();
        confirm_abort(store);
    })
    .accessibility_label(move || Some(SharedString::from(format!("Abort {}", noun()))))
    .disabled(busy);
    let abort = view()
        .style_when(move || !op.with(|o| o.as_ref().is_some_and(crate::operation::Operation::abortable)), Styled::hidden)
        .child(abort);
    let skip = button("Skip commit", Variant::Default, Size::Md, move || {
        pressed();
        confirm_skip(store);
    })
    .accessibility_label(move || {
        Some(SharedString::from(format!("Skip commit {}", op.with(|o| o.as_ref().and_then(|o| o.stopped_at.clone()).unwrap_or_default()))))
    })
    .disabled(busy);
    let skip =
        view().style_when(move || !op.with(|o| o.as_ref().is_some_and(crate::operation::Operation::skippable)), Styled::hidden).child(skip);
    let done = move || op.with(|o| o.as_ref().is_some_and(crate::operation::Operation::done_only));
    let go = button(
        move || SharedString::from(if done() { "Done" } else { "Continue" }),
        Variant::Primary,
        Size::Md,
        move || {
            pressed();
            glide(motion::BASE);
            store.continue_op();
        },
    )
    .accessibility_label(move || {
        let name = if done() { "Done".to_owned() } else { format!("Continue {}", noun()) };
        Some(SharedString::from(match left() {
            0 => name,
            1 => format!("{name}, resolve 1 file first"),
            n => format!("{name}, resolve {n} files first"),
        }))
    })
    .disabled(move || busy() || left() > 0);
    // Disabled, its tooltip says why: "Resolve 3 files first".
    let tip = move || {
        SharedString::from(match left() {
            0 if done() => crate::prefs::hinted("Done", crate::keymap::CommandId::Commit),
            0 => crate::prefs::hinted(&format!("Continue the {}", noun()), crate::keymap::CommandId::Commit),
            1 => "Resolve 1 file first".to_owned(),
            n => format!("Resolve {n} files first"),
        })
    };
    let go = view()
        .tooltip(hint_bound(tip))
        .style_when(move || op.with(|o| o.as_ref().is_some_and(|o| o.kind == crate::operation::Kind::Conflicts)), Styled::hidden)
        .child(go);
    let arrive = motion().entering(motion::fade());
    banner(Icon::Conflict, title, detail, vec![abort, skip, go]).element_ref(&me).bind_motion(&arrive)
}

/// One repository: its toolbar, then the sidebar, history and changes,
/// and the dock of its actions floating over them.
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
    // The mouse's Back button: the Back of the diff, the file view or
    // Insights, whichever is shown; never a dialog's.
    if let Some(back) = use_context::<MouseBack>() {
        let token = back.set(move || {
            // A dialog asks a question: a stray button does not answer it.
            if store.prompt.with_untracked(Option::is_some) {
                return;
            }
            if store.insights().open.get_untracked() {
                store.close_insights();
            } else if store.inspect().open.with_untracked(Option::is_some) {
                file_view::back(store, diff_moves);
            } else if store.diff.with_untracked(Option::is_some) {
                diff_moves.close(store);
            }
        });
        cleanup(move || back.clear(token));
    }
    // Escape steps back: the dialog, then the diff, then the selection.
    let prefs = prefs();
    on_key("escape", move |_| {
        // Settings over the repository owns Escape, and so does the
        // palette over it.
        if prefs.shown.get_untracked() || untracked(palette::is_open) {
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
    // So does the in-progress banner (it leaves with a glide when the
    // user's Continue or Abort ended it: their reads glide).
    let in_progress = computed(move || store.operation().is_some());
    effect(move || {
        if in_progress.get() {
            glide(motion::BASE);
        }
    });
    // The banner went after a press of its own with the keyboard in it:
    // the focus moves to the history's selected row, else Refresh, never
    // to nothing.
    let banner_refocus = stored(false);
    let file_open = computed(move || store.inspect().open.with(Option::is_some));
    let file_open = move || file_open.get();
    let insights_open = computed(move || store.insights().open.get());
    let insights_open = move || insights_open.get();
    effect(move || {
        if !in_progress.get() && banner_refocus.replace(false) {
            set_timeout(Duration::ZERO, move || {
                let history = store.diff.with_untracked(Option::is_none) && store.selected.with_untracked(Option::is_some);
                if history {
                    store.focus().history.set(true);
                } else {
                    refresh.focus();
                }
            });
        }
    });
    // The width the sidebar is shown at, by the user and held by the window;
    // the history and the side pane share the rest of the row.
    let geometry = sidebar::geometry();
    let row = geometry.row;
    let room = computed(move || row.get().map(|r| r - geometry.width.get()));
    let edge = sidebar::Edge::new(geometry);
    // The side pane's width as laid out, and where the dock goes: over
    // the area right of the rail, clear of the pane's divider when it can
    // be (the panes it covers read it to leave room at their ends).
    let pane_w = signal(crate::settings::side_pane::DEFAULT);
    let placement = dock::Placement::new(
        move || row.get(),
        move || geometry.width.get(),
        move || pane_w.get(),
        // The file view's FILE HISTORY column stands left of the diff.
        move || if file_open() { crate::ui::theme::zf(crate::ui::theme::FILE_HISTORY_W) } else { 0.0 },
    );
    provide_context(placement);
    // Where the wash underneath starts (`window`): the row's top in the
    // panel, plus the panel's under the title bar.
    let panel_y = stored(0.0_f32);
    let row_y = stored(0.0_f32);
    let write_top = move || {
        let top = Some(panel_y.get() + row_y.get());
        if geometry.top.get_untracked() != top {
            geometry.top.set(top);
        }
    };
    view()
        .relative()
        .flex_1()
        .child(toolbar::toolbar())
        .child(
            // The content panel inside the window's frame (the rail and
            // the title bar): the content's own background, its top
            // leading corner rounded, the frame's fill showing past it.
            // It clips, so no pane's fill squares the corner off
            // (docs/design/rail.md §4).
            view()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .bg(move || theme().background)
                .rounded_tl(crate::ui::theme::radius::lg)
                .overflow_hidden()
                .test_id("content-panel")
                .on_layout(move |b: &Bounds<Points>| {
                    if (panel_y.replace(b.origin.y.0) - b.origin.y.0).abs() > f32::EPSILON {
                        write_top();
                    }
                })
                .child(when(move || in_progress.get(), move || in_progress_banner(store, banner_refocus)))
                .child(when(move || has_error.get(), move || error_bar(refresh)))
                .child(
                    view()
                        .relative()
                        .flex_1()
                        .min_h(px(0.0))
                        .flex_row()
                        // What the history and the right pane share is this row
                        // less the sidebar.
                        .on_layout(move |b: &Bounds<Points>| {
                            let width = Some(b.size.width.0);
                            if row.get_untracked() != width {
                                row.set(width);
                            }
                            row_y.replace(b.origin.y.0);
                            write_top();
                        })
                        .child(sidebar::sidebar(edge))
                        .child(
                            // The history stays mounted under a diff, the file
                            // view or Insights, keeping its scroll.
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .bind_motion(&diff_moves.history)
                                .style_when(move || store.diff.with(Option::is_some) || file_open() || insights_open(), Styled::hidden)
                                .child(history::history()),
                        )
                        // FILE HISTORY, between the sidebar and the diff.
                        .child(when(file_open, file_view::file_history_column))
                        .child(when(move || store.diff.with(Option::is_some) && !file_open(), move || diff::diff_pane(diff_moves)))
                        .child(when(file_open, move || file_view::file_pane(diff_moves)))
                        .child(when(insights_open, insights::insights_pane))
                        .child(side_pane(room, pane_w, file_open, move || {
                            // The file view's commit, a pull request, the stash
                            // pane, a commit's details, or the changes.
                            let pane = if file_open() {
                                3
                            } else if store.hubbing().pull.with(Option::is_some) {
                                4
                            } else if store.stash().selected.with(Option::is_some) {
                                0
                            } else if store.selected.with(Option::is_some) {
                                1
                            } else {
                                2
                            };
                            untracked(|| match pane {
                                0 => stash::stash_pane().into_element(),
                                1 => details::details().into_element(),
                                3 => details::commit_pane().into_element(),
                                4 => pull::pull_pane().into_element(),
                                _ => changes::changes().into_element(),
                            })
                        }))
                        // Last, so above the history: the sidebar's resize edge.
                        .child(edge.handle()),
                )
                // Over everything in the panel: its seam on the frame.
                .child(panel_seam()),
        )
        // The actions float over the panes, after them for Tab, under the
        // dialog and the palette; not over Settings.
        .child(when(move || !prefs.shown.get(), move || dock::dock(refresh, placement)))
        .child(prompt::prompt_layer(store, prompt_moves, move || !prefs.shown.get()))
}

/// The content panel's seam (docs/design/rail.md §4, "Seams"): a hairline
/// along its leading and top edges, round its rounded corner, where the
/// panel meets the frame. Drawn inside the panel (it clips) in the frame's
/// own fill with the seam over it, so the line is the frame's rim, a quiet
/// step deeper than the frame in its hue (lighter, in dark), whatever the
/// panel shows at its edge. It eases with the frame on a switch, and lets
/// the pointer through.
fn panel_seam() -> View {
    let layer = || {
        view()
            .absolute()
            .inset(px(0.0))
            .rounded_tl(t::radius::lg)
            .border_l(t::seam_w)
            .border_t(t::seam_w)
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
    };
    view()
        .absolute()
        .inset(px(0.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .test_id("panel-seam")
        .child(
            layer().border_color(t::rail).transition_colors().duration(if reduce_motion() { 0.0 } else { motion::RECOLOUR }).ease_in_out(),
        )
        .child(layer().border_color(t::seam))
}

/// The right pane (`pane` chooses which), as wide as Settings keeps it,
/// with the divider on its leading edge. A drag follows the pointer live
/// and is saved once, as it ends; ← / → and a double-click save at once.
/// The width shown is held so the history keeps its room (`room`: the
/// width the history and the pane share, once laid out), whatever was
/// saved. `shown` follows the width it is laid out at. While the file view
/// is open (`file_open`) the diff keeps `FILE_DIFF_MIN` beside FILE
/// HISTORY's column instead: the pane narrows down to its floor, then is
/// not shown (`shown` is 0).
fn side_pane(
    room: Memo<Option<f32>>,
    shown: Signal<f32>,
    file_open: impl Fn() -> bool + Copy + 'static,
    pane: impl Fn() -> AnyElement + 'static,
) -> View {
    use crate::settings::side_pane as sp;
    use crate::ui::theme::{FILE_DIFF_MIN, FILE_HISTORY_W};
    use std::rc::Rc;
    let prefs = prefs();
    // The width while a drag goes on, and the width it began at.
    let live = signal(None::<f32>);
    let from = stored(0.0_f32);
    // Widths are kept in points at 100 %, and shown at the zoom: the room
    // the window leaves is turned to 100 % to be held against them.
    let room100 = move || room.get().map(|r| r / crate::ui::theme::z());
    let room100_now = move || room.get_untracked().map(|r| r / untracked(crate::ui::theme::z));
    // The pane's (least, most) width now, `None` while it is not shown.
    let bounds = move |room: Option<f32>| {
        if file_open() { sp::file_range(room.map(|r| r - FILE_HISTORY_W), FILE_DIFF_MIN) } else { Some((sp::min(room), sp::max(room))) }
    };
    let held = move |w: f32, room: Option<f32>| {
        let w = if w.is_finite() { w } else { sp::DEFAULT };
        bounds(room).map_or(0.0, |(lo, hi)| w.clamp(lo, hi))
    };
    let width = move || held(live.get().unwrap_or_else(|| prefs.get(|s| s.side_pane_width)), room100());
    let save = move |w: f32| prefs.update(|s| s.side_pane_width = w);
    // Not shown: the dock and the panes beside it see no pane.
    let hidden = move || width() <= 0.0;
    effect(move || {
        if hidden() && shown.get_untracked() != 0.0 {
            shown.set(0.0);
        }
    });
    let divider = Divider {
        value: Rc::new(move || {
            let (lo, hi) = bounds(room100()).unwrap_or((0.0, 0.0));
            (width(), lo, hi)
        }),
        step: sp::STEP,
        large_step: sp::STEP_LARGE,
        grab: Rc::new(move || {
            let now = untracked(width);
            from.replace(now);
            live.set(Some(now));
        }),
        drag: Rc::new(move |dx| live.set(Some(held(from.get() - dx / untracked(crate::ui::theme::z), room100_now())))),
        // A press that never moved (a click of a double-click) saves
        // nothing, so it cannot undo the reset.
        drop: Rc::new(move || {
            if let Some(w) = live.get_untracked() {
                batch(|| {
                    if (w - from.get()).abs() >= 0.5 {
                        save(w);
                    }
                    live.set(None);
                });
            }
        }),
        // It ends a drag the double-click's press began.
        reset: Rc::new(move || {
            batch(|| {
                live.set(None);
                save(sp::DEFAULT);
            });
        }),
        nudge: Rc::new(move |by| save(held(untracked(width) + by, room100_now()))),
    };
    view()
        .relative()
        .flex_shrink_0()
        .w(move || px(crate::ui::theme::zf(width())))
        .style_when(hidden, Styled::hidden)
        .test_id("side-pane")
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if (shown.get_untracked() - w).abs() >= 0.5 {
                shown.set(w);
            }
        })
        .child(dynamic(pane))
        .child(pane_divider("Resize the side pane", divider))
}
