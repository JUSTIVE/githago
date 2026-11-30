//! The diff viewer: in the middle pane, over the history, while a file or
//! commit is open. Escape or the back button returns to the history. It
//! travels in from the trailing edge and leaves faster.

use nsh_base::{DiffLayout, diff_view, theme};
use nsh_core::prelude::*;

use crate::git::{Change, DiffSource, Discard};
use crate::shell::details::pane_header;
use crate::store::{Load, Store, store};
use crate::ui::controls::{Size, Variant, after_delay, button, icon_button, segment};
use crate::ui::icons::Icon;
use crate::ui::theme::{motion, typography::Type};

/// Where the open diff comes from, in a few words; a stash by its place
/// on the list (`Stash stash@{0}`).
fn origin(source: &DiffSource, stashes: &[crate::git::Stash]) -> String {
    match source {
        DiffSource::Unstaged(_) => "Unstaged changes".to_owned(),
        DiffSource::Staged(_) => "Staged changes".to_owned(),
        DiffSource::Untracked(_) => "New file".to_owned(),
        DiffSource::Commit { id, .. } => format!("Commit {}", &id[..id.len().min(7)]),
        DiffSource::AgainstWorkTree(id) => format!("Commit {} vs working directory", &id[..id.len().min(7)]),
        DiffSource::Stash { id, .. } => match stashes.iter().find(|s| &s.id == id) {
            Some(s) => format!("Stash {}", s.name),
            None => "Stash".to_owned(),
        },
    }
}

/// The diff pane's motion and the history's, made by the window (they
/// outlive the pane, whose exit plays before it goes), and the close in
/// flight: the count of [`Store::diff_opens`] it started at.
#[derive(Clone, Copy)]
pub struct DiffMotion {
    pub pane: Motion,
    pub history: Motion,
    closing: Stored<Option<u64>>,
}

impl DiffMotion {
    pub fn new() -> Self {
        Self { pane: motion(), history: motion(), closing: stored(None) }
    }

    /// Closes the diff: the pane leaves toward the trailing edge, then the
    /// history comes back from the leading side, its scroll kept. Instant
    /// under reduced motion. A diff asked for during the exit (another, or
    /// the same again) cancels it and comes back in; a second close while
    /// one plays does nothing.
    pub fn close(self, store: Store) {
        if store.diff.with_untracked(Option::is_none) || self.closing.with(|c| c.is_some()) {
            return;
        }
        let at = store.diff_opens.get_untracked();
        self.closing.replace(Some(at));
        spawn(async move {
            self.pane
                .play(motion::exit(motion::FAST, Easing::EaseIn, &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, motion::SLIDE)]))
                .await;
            if self.closing.with(|c| *c == Some(at)) && store.diff_opens.get_untracked() == at {
                self.closing.replace(None);
                store.close_diff();
                self.history.play(motion::enter(
                    motion::FAST,
                    Easing::EaseOut,
                    &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, -motion::SLIDE)],
                ));
            }
        });
    }

    /// The view that made these motions goes (another tab is shown) while
    /// a close plays: the close the user asked for happens now.
    /// Its own state may already be gone when the tab itself is closed
    /// (Settings ▸ Remove): then there is nothing left to finish.
    pub fn finish(self, store: Store) {
        let closing = self.closing.try_with(Option::take).flatten();
        if closing.is_some_and(|at| store.diff_opens.get_untracked() == at) {
            store.close_diff();
        }
    }

    /// Plays the pane's entrance: in from the trailing edge.
    fn enter(self) {
        self.closing.replace(None);
        self.pane.value(MotionChannel::Opacity).set(0.0);
        self.pane.value(MotionChannel::TranslateX).set(motion::TRAVEL);
        self.pane.play(motion::enter(
            motion::BASE,
            Easing::EaseOut,
            &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, motion::TRAVEL)],
        ));
    }
}

/// Discard the open file's unstaged changes (a confirm first), when it
/// has some and is not in conflict.
fn discard_action(store: Store) -> impl IntoElement {
    let target = move || {
        let (path, untracked) = match store.diff.get() {
            Some(DiffSource::Unstaged(p)) => (p, false),
            Some(DiffSource::Untracked(p)) => (p, true),
            _ => return None,
        };
        let conflicted = store.snapshot.with(|s| s.unstaged.iter().any(|f| f.path == path && f.change == Change::Conflicted));
        (!conflicted).then_some((path, untracked))
    };
    icon_button(Icon::Trash, "Discard changes to this file", move || {
        if let Some(file) = target() {
            super::changes::confirm_discard(store, Discard { files: vec![file], all: false });
        }
    })
    .disabled(move || store.busy.get())
    .style_when(move || target().is_none(), Styled::hidden)
}

/// Stage or unstage the open file, when it is in the work in progress.
fn file_action(store: Store) -> impl IntoElement {
    let action = move || match store.diff.get() {
        Some(DiffSource::Unstaged(p) | DiffSource::Untracked(p)) => Some((true, p)),
        Some(DiffSource::Staged(p)) => Some((false, p)),
        _ => None,
    };
    button(
        move || SharedString::from(if action().is_some_and(|(stage, _)| stage) { "Stage file" } else { "Unstage file" }),
        Variant::Primary,
        Size::Sm,
        move || {
            // The file moves to the other side: follow it there.
            match action() {
                Some((true, p)) => {
                    store.stage(vec![p.clone()]);
                    store.open_diff(DiffSource::Staged(p));
                }
                Some((false, p)) => {
                    store.unstage(vec![p.clone()]);
                    store.open_diff(DiffSource::Unstaged(p));
                }
                None => {}
            }
        },
    )
    .disabled(move || store.busy.get())
    .style_when(move || action().is_none(), Styled::hidden)
}

fn header(store: Store, close: impl Fn() + 'static) -> impl IntoElement {
    let path = move || store.diff.with(|d| d.as_ref().and_then(|d| d.path().map(str::to_owned)));
    let dir = move || path().and_then(|p| p.rfind('/').map(|i| p[..=i].to_owned())).unwrap_or_default();
    let name = move || path().map_or_else(|| "All changes".to_owned(), |p| p.rsplit('/').next().unwrap_or_default().to_owned());
    pane_header(true)
        .gap_2()
        .child(icon_button(Icon::Back, "Back to history", close))
        .child(
            view()
                .flex_row()
                .items_baseline()
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .child(Type::Body.apply(text(dir)).truncate().min_w(px(0.0)).flex_shrink(1.0).text_color(move || theme().muted_foreground))
                .child(Type::Heading.apply(text(name)).truncate().flex_shrink_0()),
        )
        .child(Type::Meta.apply(text(move || store.diff.with(|d| d.as_ref().map(|d| store.snapshot.with(|s| origin(d, &s.stashes))).unwrap_or_default()))).flex_shrink_0())
        .child(view().flex_1())
        .child(
            view()
                .flex_row()
                .gap_1()
                .child(segment(Icon::Unified, "Unified", move || store.diff_layout.get() == DiffLayout::Unified, move || {
                    store.diff_layout.set(DiffLayout::Unified);
                }))
                .child(segment(Icon::Split, "Split", move || store.diff_layout.get() == DiffLayout::Split, move || {
                    store.diff_layout.set(DiffLayout::Split);
                })),
        )
        .child(discard_action(store))
        .child(file_action(store))
}

/// A line in the middle of the pane, for a diff that has nothing to draw.
fn notice(store: Store) -> impl IntoElement {
    let message = move || match store.patch.get() {
        Load::Failed(e) => Some(e),
        Load::Ready(p) if p.trim().is_empty() => Some("No changes in this file".into()),
        Load::Loading | Load::Ready(_) => None,
    };
    let loading = move || matches!(store.patch.get(), Load::Loading);
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .items_center()
        .justify_center()
        .style_when(move || message().is_none() && !loading(), Styled::hidden)
        .child(Type::Body.apply(text(move || message().unwrap_or_default())).text_color(move || theme().muted_foreground).style_when(
            move || message().is_none(),
            Styled::hidden,
        ))
        .child(when(loading, || {
            // Only a slow diff says it is loading.
            let arrive = motion().entering(motion::fade());
            after_delay(Type::Meta.apply(text("Loading…")).bind_motion(&arrive))
        }))
}

pub fn diff_pane(moves: DiffMotion) -> impl IntoElement {
    let store = store();
    let patch = move || match store.patch.get() {
        Load::Ready(p) if !p.trim().is_empty() => Some(p),
        _ => None,
    };
    // In from the trailing edge; and again when a diff is asked for while
    // the exit plays, so the pane never rests faded out.
    let first = stored(true);
    effect(move || {
        store.diff_opens.get();
        if first.replace(false) || moves.closing.with(|c| c.is_some()) {
            untracked(|| moves.enter());
        }
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .bind_motion(&moves.pane)
        .bg(move || theme().background)
        .child(header(store, move || moves.close(store)))
        .child(
            view()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    diff_view()
                        .patch(patch)
                        .layout(move || store.diff_layout.get())
                        .flex_1()
                        .style_when(move || patch().is_none(), Styled::hidden),
                )
                .child(notice(store)),
        )
}
