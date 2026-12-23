//! The diff viewer: in the middle pane, over the history, while a file or
//! commit is open. Escape or the back button returns to the history. It
//! travels in from the trailing edge and leaves faster.
//!
//! A work-tree file's hunks stage, unstage or discard one at a time from
//! their headers, and the lines selected on the line numbers from the
//! header's action (docs/design/everyday-git-2.md, A4). A conflicted
//! file's diff shows each conflict, ours against theirs, with a Take for
//! each side (A11).

use nsh_base::{
    DiffInline, DiffLayout, DiffLineRange, DiffSeparator, DiffSide, DiffView, DiffViewApi, DiffViewEvent, alert_dialog, diff_view, theme,
};
use nsh_core::element::desktop::{MenuItem, popup_menu, popup_menu_at};
use nsh_core::prelude::*;

use crate::diff_options::{Context, DiffOptions, Layout, Whitespace};
use crate::git::{Change, DiffSource, Discard};
use crate::hunks::{self, Apply, FileDiff, Pick, Side, Take};
use crate::keymap::CommandId;
use crate::operation::Operation;
use crate::shell::KeyRefs;
use crate::shell::details::pane_header;
use crate::shell::flight;
use crate::store::{Lens, Load, Return, Store, store};
use crate::ui::controls::{
    self, Size, Variant, after_delay, button, conflict_diff_styles, hunk_header, icon_button, icon_button_bound, image_version,
    segment_compact,
};
use crate::ui::icons::Icon;
use crate::ui::theme::{motion, typography::Type};
use crate::ui::theme::{size, zpx, zpx_text};

/// A branch name as a button says it: cut to 24 characters with `…`.
pub fn cut(name: &str) -> String {
    if name.chars().count() <= 24 { name.to_owned() } else { format!("{}…", name.chars().take(23).collect::<String>()) }
}

/// The diff's layout, as Settings keeps it (tracked).
pub fn layout(store: Store) -> DiffLayout {
    match store.diff_options().get().layout {
        Layout::Unified => DiffLayout::Unified,
        Layout::Split => DiffLayout::Split,
    }
}

/// Changes the diff's options, kept in Settings: every tab's diff follows.
fn set_options(f: impl FnOnce(&mut DiffOptions)) {
    crate::prefs::prefs().update(|s| f(&mut s.diff));
}

/// Unified / Split, remembered (D1): the diff's and a file history's.
pub fn layout_segments(store: Store, compact: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .gap(zpx(4.0))
        .child(segment_compact(
            Icon::Unified,
            "Unified",
            move || layout(store) == DiffLayout::Unified,
            move || {
                set_options(|o| o.layout = Layout::Unified);
            },
            compact,
        ))
        .child(segment_compact(
            Icon::Split,
            "Split",
            move || layout(store) == DiffLayout::Split,
            move || {
                set_options(|o| o.layout = Layout::Split);
            },
            compact,
        ))
}

/// Unified / Split as one button, for a header too narrow for both: it
/// switches to the layout not shown.
pub(super) fn layout_toggle(store: Store) -> impl IntoElement {
    let unified = move || layout(store) == DiffLayout::Unified;
    icon_button_bound(
        Icon::Split,
        move || SharedString::from(if unified() { "Switch to split layout" } else { "Switch to unified layout" }),
        move || {
            set_options(|o| o.layout = if unified() { Layout::Split } else { Layout::Unified });
        },
    )
}

/// The diff's whitespace and context options (D3), in a menu under the
/// header's options button, the chosen ones checked.
pub(super) fn options_menu(store: Store) -> impl IntoElement {
    let under = element_ref();
    let label = move || {
        let summary = store.diff_options().get().summary();
        SharedString::from(match summary {
            Some(s) => format!("Diff options: {s}"),
            None => "Diff options".to_owned(),
        })
    };
    icon_button_bound(Icon::Options, label, move || {
        let now = store.diff_options().get_untracked();
        let mut items: Vec<MenuItem> = Whitespace::ALL
            .into_iter()
            .map(|w| MenuItem::new(w.name()).checked(now.whitespace == w).on_select(move || set_options(|o| o.whitespace = w)))
            .collect();
        // The file view's Full fixes the context to the whole file: no
        // context items, rather than disabled ones.
        if !untracked(|| store.reads_whole_file()) {
            items.push(MenuItem::separator());
            items.extend(
                Context::ALL
                    .into_iter()
                    .map(|c| MenuItem::new(c.name()).checked(now.context == c).on_select(move || set_options(|o| o.context = c))),
            );
        }
        // Under the button; where the pointer is when it can't be measured.
        let owner = Owner::current();
        spawn(async move {
            let at = under.measure().await.map(|place| Point::new(place.page.x, place.page.y + place.frame.size.height));
            let menu = owner.run(|| match at {
                Some(at) => popup_menu_at(items, at),
                None => popup_menu(items),
            });
            menu.await;
        });
    })
    .element_ref(&under)
    .style_when(move || store.diff.with(|d| matches!(d, Some(DiffSource::Conflict(_)))), Styled::hidden)
}

/// The names of a conflict's sides now: (ours, theirs).
fn sides(store: Store) -> (String, String) {
    store.operation().map_or_else(|| ("ours".to_owned(), "theirs".to_owned()), |op| op.sides())
}

/// Where the open diff comes from, in a few words; a stash by its place
/// on the list (`Stash stash@{0}`); a conflict by which side is where; a
/// file whose hunks can't be staged one by one, why; then the diff
/// options that are not git's defaults (D3), and for a work-tree file,
/// that its hunks stage only with them.
fn origin(
    source: &DiffSource,
    stashes: &[crate::git::Stash],
    op: Option<&Operation>,
    layout: DiffLayout,
    refusal: Option<hunks::Refusal>,
    options: DiffOptions,
) -> String {
    let work_tree = matches!(source, DiffSource::Unstaged(_) | DiffSource::Staged(_) | DiffSource::Untracked(_));
    if let (true, Some(why)) = (work_tree, refusal) {
        return why.message().to_owned();
    }
    let base = origin_of(source, stashes, op, layout);
    if matches!(source, DiffSource::Conflict(_)) {
        return base;
    }
    match (work_tree, options.parts_hint(), options.summary()) {
        (true, Some(hint), _) => format!("{base} · {hint}"),
        (_, _, Some(summary)) => format!("{base} · {summary}"),
        _ => base,
    }
}

fn origin_of(source: &DiffSource, stashes: &[crate::git::Stash], op: Option<&Operation>, layout: DiffLayout) -> String {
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
        DiffSource::Conflict(_) => {
            let (ours, theirs) = op.map_or_else(|| ("ours".to_owned(), "theirs".to_owned()), Operation::sides);
            match layout {
                DiffLayout::Split => format!("Conflict · {ours} left, {theirs} right"),
                DiffLayout::Unified => format!("Conflict · {ours} above, {theirs} below"),
            }
        }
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
                .play(motion::exit(
                    motion::FAST,
                    Easing::EaseIn,
                    &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, motion::slide())],
                ))
                .await;
            if self.closing.with(|c| *c == Some(at)) && store.diff_opens.get_untracked() == at {
                self.closing.replace(None);
                store.close_diff();
                // Opened by Space in the history: the keyboard goes back
                // to the same row.
                if store.focus().from_history.replace(false) {
                    store.focus().history.set(true);
                }
                self.history.play(motion::enter(
                    motion::FAST,
                    Easing::EaseOut,
                    &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, -motion::slide())],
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

    /// Plays the pane's return in place: it fades in, with no travel (Back
    /// from the file view to another commit's diff).
    fn fade_in(self) {
        self.closing.replace(None);
        self.pane.value(MotionChannel::TranslateX).set(0.0);
        self.pane.value(MotionChannel::Opacity).set(0.0);
        self.pane.play(motion::enter(motion::FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0)]));
    }

    /// Puts the pane at rest, in place and fully shown, whatever an exit
    /// that was playing left of it (the diff comes back from the file view
    /// the pane was closing under): the close in flight is dropped, and the
    /// values' own set stops the exit's animation.
    fn rest(self) {
        self.closing.replace(None);
        self.pane.value(MotionChannel::TranslateX).set(0.0);
        self.pane.value(MotionChannel::Opacity).set(1.0);
    }

    /// Plays the pane's entrance: in from the trailing edge.
    fn enter(self) {
        self.closing.replace(None);
        self.pane.value(MotionChannel::Opacity).set(0.0);
        self.pane.value(MotionChannel::TranslateX).set(motion::travel());
        self.pane.play(motion::enter(
            motion::BASE,
            Easing::EaseOut,
            &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, motion::travel())],
        ));
    }
}

/// The open diff, its files read once per patch.
#[derive(Clone, Copy)]
struct Shown {
    /// The store, behind a handle: `Shown` is copied into every closure.
    handle: Stored<Store>,
    /// Every file of the patch (a commit, a stash or All changes has
    /// several): nsh numbers its hunk headers across all of them.
    files: Memo<Vec<FileDiff>>,
    /// The first file: the one a work-tree or conflict diff shows.
    file: Memo<Option<FileDiff>>,
    /// Each hunk header's Stage, Unstage, Discard and Takes, by (hunk,
    /// action), and the header's Back: where the focus goes after a hunk
    /// action.
    buttons: Stored<KeyRefs<(usize, Act)>>,
    back: ElementRef,
    /// The header's History button: where the keyboard lands as the file
    /// view gives the diff back.
    history: ElementRef,
    /// The header's [⋯]: where the keyboard lands instead while the
    /// header is folded and History is hidden.
    more: ElementRef,
    /// How tight the header is (shared so the refocus can tell a folded one).
    squeeze: Squeeze,
    /// A hunk button whose action was committed (its confirm answered,
    /// the operation started): its hunk and action, the patch it acted on
    /// and the file's path. The focus goes back to that button once the
    /// patch is read again; a diff of another file lets it go.
    pressed: Stored<Option<Pressed>>,
}

/// A hunk header's button: an action on a work-tree hunk, or a side taken
/// for a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    Apply(Apply),
    Take(Take),
}

/// [`Shown::pressed`]: (hunk, action, the patch acted on, its file).
type Pressed = (usize, Act, SharedString, Option<String>);

impl Shown {
    fn new(store: Store) -> Self {
        // A large patch is not read until Show anyway (D4).
        let held = computed(move || store.patch_extra.with(crate::store::PatchExtra::held));
        let files = computed(move || match store.patch.get() {
            Load::Ready(p) if !p.trim().is_empty() && !held.get() => hunks::parse(p.as_bytes()),
            _ => Vec::new(),
        });
        let file = computed(move || files.with(|f| f.first().cloned()));
        Self {
            handle: stored(store),
            files,
            file,
            buttons: stored(KeyRefs::default()),
            back: element_ref(),
            history: element_ref(),
            more: element_ref(),
            squeeze: Squeeze::new(),
            pressed: stored(None),
        }
    }

    /// nsh's hunk header `gap` (counted across every file of the patch)
    /// as (its file, the hunk's place in that file, that file's hunks).
    fn locate(self, gap: usize) -> Option<(usize, usize, usize)> {
        self.files.with(|files| hunks::locate(files, gap))
    }

    /// The hunk nsh's header `gap` stands for, through `read`.
    fn hunk_at<T>(self, gap: usize, read: impl FnOnce(&hunks::Hunk) -> T) -> Option<T> {
        let (file, at, _) = self.locate(gap)?;
        self.files.with(|files| files.get(file).and_then(|f| f.hunks.get(at)).map(read))
    }

    fn store(self) -> Store {
        self.handle.with(|s| *s)
    }

    /// Hunk `n`'s button `act` is acting on the patch shown now: once it
    /// is read again, the focus goes back to that button (or Back). Called
    /// only when the action is committed, so a cancelled confirm or a
    /// refused action leaves no refocus behind.
    fn press(self, n: usize, act: Act) {
        let store = self.store();
        if let Load::Ready(p) = store.patch.get_untracked() {
            let path = store.diff.with_untracked(|d| d.as_ref().and_then(|d| d.path().map(str::to_owned)));
            self.pressed.replace(Some((n, act, p, path)));
        }
    }

    /// After a hunk button's action, once the patch is read again (a
    /// different patch, or the diff of the file's other side): the same
    /// button of the hunk now at that index, else `fallback` (the pane's
    /// Back). A diff of another file (or none) lets the press go: the
    /// focus is never pulled back into a diff the user has left. Called
    /// under the owner of the view that shows the buttons (the diff pane's
    /// and the file view's).
    fn refocus_after_press(self, fallback: ElementRef) {
        let shown = self;
        let store = self.store();
        effect(move || {
            let file = store.diff.with(|d| d.as_ref().and_then(|d| d.path().map(str::to_owned)));
            let now = store.patch.get();
            let Some((n, act, then, at)) = shown.pressed.with(|p| p.clone()) else { return };
            if at != file {
                shown.pressed.replace(None);
                return;
            }
            let Load::Ready(now) = now else { return };
            if then == now {
                return;
            }
            shown.pressed.replace(None);
            set_timeout(std::time::Duration::ZERO, move || match shown.buttons.try_with(|b| b.get(&(n, act))).flatten() {
                Some(button) => button.focus(),
                None => fallback.focus(),
            });
        });
    }

    /// Why the open file's hunks can't be staged one by one: its diff's
    /// own reason, or a staged rename (the diff of one path shows a
    /// renamed file as added; the status knows).
    fn refusal(self) -> Option<hunks::Refusal> {
        if let Some(why) = self.file.with(|f| f.as_ref().and_then(FileDiff::refusal)) {
            return Some(why);
        }
        let Some(DiffSource::Staged(path)) = self.store().diff.get() else { return None };
        let renamed = self.store().snapshot.with(|s| s.staged.iter().any(|f| f.path == path && f.change == Change::Renamed));
        renamed.then_some(hunks::Refusal::Renamed)
    }

    /// The work-tree source whose hunks and lines can be staged,
    /// unstaged or discarded, and with which verb: `None` for a commit, a
    /// stash, a conflict or a refused file, and while the diff options are
    /// not git's defaults (`DiffOptions::stages_parts` says why).
    fn partial(self) -> Option<(DiffSource, bool)> {
        if !self.store().diff_options().with(|o| o.stages_parts()) {
            return None;
        }
        let source = self.store().diff.get()?;
        let stage = match source {
            DiffSource::Unstaged(_) | DiffSource::Untracked(_) => true,
            DiffSource::Staged(_) => false,
            _ => return None,
        };
        let refused = self.file.with(Option::is_none) || self.refusal().is_some();
        (!refused).then_some((source, stage))
    }

    /// The changed lines the line selection takes, and on which side.
    fn selected(self) -> Option<(usize, Side)> {
        let pick = self.store().progress().lines.get()?;
        let Pick::Lines { side, .. } = pick else { return None };
        let n = self.file.with(|f| f.as_ref().map_or(0, |f| f.chosen(&pick).len()));
        (n > 0).then_some((n, side))
    }

    /// The number of hunks.
    fn hunks(self) -> usize {
        self.file.with(|f| f.as_ref().map_or(0, |f| f.hunks.len()))
    }

    /// Header `n`'s range (`n` counted across the patch's files):
    /// (`Lines 12–18` or `Conflict 1 of 3 · lines 40–52`, spoken `lines 12
    /// to 18`, the words a discard uses).
    fn range(self, n: usize) -> Option<(String, String, String)> {
        let conflict = self.store().diff.with(|d| matches!(d, Some(DiffSource::Conflict(_))));
        let (_, at, count) = self.locate(n)?;
        self.hunk_at(n, |hunk| {
            if conflict {
                let (a, b) = hunks::conflict_range(hunk).unwrap_or_else(|| hunk.range());
                (hunks::conflict_text(at, count, a, b), hunks::range_spoken(a, b), String::new())
            } else {
                let (a, b) = hunk.range();
                let shown = hunks::range_text(a, b);
                let what = shown.replacen('L', "l", 1);
                (shown, hunks::range_spoken(a, b), what)
            }
        })
    }
}

/// "3 lines", "1 line".
fn lines_word(n: usize) -> String {
    if n == 1 { "1 line".to_owned() } else { format!("{n} lines") }
}

/// The open file's name.
fn file_name(source: &DiffSource) -> String {
    source.path().map(|p| p.rsplit('/').next().unwrap_or(p).to_owned()).unwrap_or_default()
}

/// Discard of hunk or lines `what` (`lines 12–18`, `3 lines`) after a red
/// confirm: a copy of the file goes on the stash list first. `committed`
/// runs once the confirm says Discard, just before the discard starts.
fn confirm_discard_part(store: Store, source: DiffSource, pick: Pick, what: String, committed: impl FnOnce() + 'static) {
    let Some(path) = source.path().map(str::to_owned) else { return };
    let name = file_name(&source);
    let title = format!("Discard {what} of {name}?");
    let description = format!(
        "They go back to how they are in the index. A copy of the file's changes goes on the stash list as “githago discard: {path} ({what})”: apply it there to get them back."
    );
    spawn(async move {
        let answer =
            alert_dialog().title(title).description(description).cancel("cancel", "Cancel").destructive("ok", "Discard").show().await;
        if matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
            committed();
            store.apply_part(source, pick, Apply::Discard, what);
        }
    });
}

/// A hunk's button: [`act_on_hunk`], then, once the patch is read again,
/// the focus on the same button of the hunk now at that index, else on
/// Back.
fn press_hunk(shown: Shown, n: usize, apply: Apply) {
    act_on_hunk(shown, n, apply, true);
}

/// Stage, Unstage or Discard of hunk `n` (S, U, ⌘⌫ and the hunk's
/// buttons); with `refocus` (a button), the focus follows the button once
/// the action is committed ([`Shown::press`]).
fn act_on_hunk(shown: Shown, n: usize, apply: Apply, refocus: bool) {
    let store = shown.store();
    let Some((source, stage)) = untracked(|| shown.partial()) else { return };
    if stage == (apply == Apply::Unstage) {
        return;
    }
    let Some((_, _, what)) = untracked(|| shown.range(n)) else { return };
    store.progress().hunk.set(Some(n));
    let committed = move || {
        if refocus {
            shown.press(n, Act::Apply(apply));
        }
    };
    if apply == Apply::Discard {
        confirm_discard_part(store, source, Pick::Hunk(n), what, committed);
    } else {
        committed();
        store.apply_part(source, Pick::Hunk(n), apply, what);
    }
}

/// The selected lines, staged, unstaged or discarded.
fn act_on_lines(shown: Shown, apply: Apply) -> bool {
    let store = shown.store();
    let Some((source, _)) = untracked(|| shown.partial()) else { return false };
    let Some(pick) = store.progress().lines.get_untracked() else { return false };
    let Some((n, _)) = untracked(|| shown.selected()) else { return false };
    if apply == Apply::Discard {
        confirm_discard_part(store, source, pick, lines_word(n), || {});
    } else {
        store.apply_part(source, pick, apply, lines_word(n));
    }
    true
}

/// A hunk's header (`render_separator`): where it is, the function git
/// names, and its actions by the diff's source.
fn separator(shown: Shown, gap: u32, header: Option<SharedString>) -> impl IntoElement {
    let store = shown.store();
    // nsh counts the headers across every file of the patch; each file's
    // hunks keep their own header and their own count.
    let n = gap as usize;
    let nsh_header = stored(header.map(|h| h.to_string()).unwrap_or_default());
    let range = move || shown.range(n);
    let lines = move || SharedString::from(range().map(|r| r.0).unwrap_or_default());
    let context = move || {
        let ctx = shown.hunk_at(n, |h| if hunks::conflict_range(h).is_some() { String::new() } else { h.context.clone() });
        SharedString::from(ctx.unwrap_or_else(|| nsh_header.with(|h| h.clone())))
    };
    let label = move || {
        let (at, count) = shown.locate(n).map_or((n, 0), |(_, at, count)| (at, count));
        let spoken = range().map(|r| r.1).unwrap_or_default();
        let conflict = store.diff.with(|d| matches!(d, Some(DiffSource::Conflict(_))));
        let ctx = context();
        SharedString::from(match (conflict, ctx.is_empty()) {
            (true, _) => format!("Conflict {} of {count}, {spoken}", at + 1),
            (false, true) => format!("Hunk {} of {count}, {spoken}", at + 1),
            (false, false) => format!("Hunk {} of {count}, {spoken}, in {ctx}", at + 1),
        })
    };
    let focused = move || store.progress().hunk.get() == Some(n);
    let busy = move || store.busy.get();
    // A hunk's Stage, Unstage and Discard wait while a command runs, and
    // are off while the diff options are not git's (the header says so).
    let off = move || busy() || !store.diff_options().with(|o| o.stages_parts());
    let source = untracked(|| store.diff.get());
    let partial = untracked(|| shown.partial());
    let mut actions = Vec::new();
    let spoken = move || range().map(|r| r.1).unwrap_or_default();
    match (&source, partial) {
        (Some(DiffSource::Conflict(path)), _) => {
            let (ours, theirs) = untracked(|| sides(store));
            for (word, take) in [(cut(&ours), Take::Ours), (cut(&theirs), Take::Theirs), ("both".to_owned(), Take::Both)] {
                let path = path.clone();
                let full = match take {
                    Take::Ours => ours.clone(),
                    Take::Theirs => theirs.clone(),
                    Take::Both => "both".to_owned(),
                };
                actions.push(
                    button(format!("Take {word}"), Variant::Ghost, Size::Xs, move || {
                        if store.busy.get_untracked() {
                            return;
                        }
                        shown.press(n, Act::Take(take));
                        store.take_region(path.clone(), n, take);
                    })
                    .accessibility_label(format!("Take {full} for conflict {}", n + 1))
                    .disabled(busy)
                    .element_ref(&shown.buttons.with(|b| b.of((n, Act::Take(take))))),
                );
            }
        }
        (_, Some((_, true))) => {
            actions.push(
                button("Discard", Variant::Ghost, Size::Xs, move || press_hunk(shown, n, Apply::Discard))
                    .accessibility_label(move || Some(SharedString::from(format!("Discard {}", spoken()))))
                    .disabled(off)
                    .element_ref(&shown.buttons.with(|b| b.of((n, Act::Apply(Apply::Discard))))),
            );
            actions.push(
                button("Stage", Variant::Ghost, Size::Xs, move || press_hunk(shown, n, Apply::Stage))
                    .accessibility_label(move || Some(SharedString::from(format!("Stage {}", spoken()))))
                    .disabled(off)
                    .element_ref(&shown.buttons.with(|b| b.of((n, Act::Apply(Apply::Stage))))),
            );
        }
        (_, Some((_, false))) => {
            actions.push(
                button("Unstage", Variant::Ghost, Size::Xs, move || press_hunk(shown, n, Apply::Unstage))
                    .accessibility_label(move || Some(SharedString::from(format!("Unstage {}", spoken()))))
                    .disabled(off)
                    .element_ref(&shown.buttons.with(|b| b.of((n, Act::Apply(Apply::Unstage))))),
            );
        }
        _ => {}
    }
    hunk_header(lines, context, label, focused, actions)
}

/// A hunk's header for a diff drawn outside the diff pane (the file view's
/// History): the same label, function name and actions.
/// After one of its buttons acts, the keyboard returns to the same hunk's
/// button, else to `back`.
pub(super) fn hunk_separator(store: Store, back: ElementRef) -> impl Fn(&DiffSeparator) -> AnyElement + 'static {
    let shown = Shown::new(store);
    shown.refocus_after_press(back);
    move |sep: &DiffSeparator| separator(shown, sep.gap, sep.header.clone()).into_element()
}

/// Discard the open file's unstaged changes, or the selected lines (a
/// confirm first), when it has some and is not in conflict.
fn discard_action(shown: Shown) -> impl IntoElement {
    let store = shown.store();
    let target = move || {
        let (path, untracked) = match store.diff.get() {
            Some(DiffSource::Unstaged(p)) => (p, false),
            Some(DiffSource::Untracked(p)) => (p, true),
            _ => return None,
        };
        let conflicted = store.snapshot.with(|s| s.unstaged.iter().any(|f| f.path == path && f.change == Change::Conflicted));
        (!conflicted).then_some((path, untracked))
    };
    let label = move || {
        SharedString::from(match shown.selected() {
            Some((n, _)) => format!("Discard {}", lines_word(n)),
            None => "Discard changes to this file".to_owned(),
        })
    };
    icon_button_bound(Icon::Trash, label, move || {
        if act_on_lines(shown, Apply::Discard) {
            return;
        }
        if let Some(file) = target() {
            super::changes::confirm_discard(store, Discard { files: vec![file], all: false });
        }
    })
    .disabled(move || store.busy.get())
    .style_when(move || target().is_none(), Styled::hidden)
}

/// Stage or unstage the open file, or the selected lines, when it is in
/// the work in progress: `Stage file`, `Stage 3 lines` (heard as `Stage 3
/// added lines`).
fn file_action(shown: Shown) -> impl IntoElement {
    let store = shown.store();
    let action = move || match store.diff.get() {
        Some(DiffSource::Unstaged(p) | DiffSource::Untracked(p)) => Some((true, p)),
        Some(DiffSource::Staged(p)) => Some((false, p)),
        _ => None,
    };
    let verb = move || if action().is_some_and(|(stage, _)| stage) { "Stage" } else { "Unstage" };
    let selected = move || shown.selected().filter(|_| shown.partial().is_some());
    button(
        move || {
            SharedString::from(match selected() {
                Some((n, _)) => format!("{} {}", verb(), lines_word(n)),
                None => format!("{} file", verb()),
            })
        },
        Variant::Primary,
        Size::Sm,
        move || {
            if selected().is_some() {
                act_on_lines(shown, if verb() == "Stage" { Apply::Stage } else { Apply::Unstage });
                return;
            }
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
    .accessibility_label(move || {
        Some(SharedString::from(match selected() {
            Some((n, side)) => {
                let kind = if side == Side::New { "added" } else { "deleted" };
                format!("{} {n} {kind} {}", verb(), if n == 1 { "line" } else { "lines" })
            }
            None => format!("{} file", verb()),
        }))
    })
    .disabled(move || store.busy.get())
    .style_when(move || action().is_none(), Styled::hidden)
}

/// A conflicted file's actions: Open in editor, Take each side whole
/// (a red confirm once the file was edited), Mark resolved. A binary file
/// is not opened in an editor: one side is taken whole.
fn conflict_actions(shown: Shown) -> impl IntoElement {
    let store = shown.store();
    let binary = move || shown.file.with(|f| f.as_ref().is_some_and(|f| f.binary));
    let path = move || match store.diff.get() {
        Some(DiffSource::Conflict(p)) => Some(p),
        _ => None,
    };
    let name = move || path().map(|p| p.rsplit('/').next().unwrap_or(&p).to_owned()).unwrap_or_default();
    let busy = move || store.busy.get();
    let take = move |take: Take| {
        let words = move || {
            let (ours, theirs) = sides(store);
            match take {
                Take::Ours => ours,
                _ => theirs,
            }
        };
        button(
            move || SharedString::from(format!("Take {}", cut(&words()))),
            Variant::Ghost,
            Size::Sm,
            move || {
                if let Some(p) = path() {
                    super::changes::confirm_take(store, p, take, words(), |_| {});
                }
            },
        )
        .accessibility_label(move || Some(SharedString::from(format!("Take {}'s version of {}", words(), name()))))
        .disabled(busy)
    };
    view()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .style_when(move || path().is_none(), Styled::hidden)
        .child(
            icon_button_bound(
                Icon::External,
                move || SharedString::from(format!("Open {} in editor", name())),
                move || {
                    if let Some(p) = path() {
                        store.open_in_editor(&p);
                    }
                },
            )
            .style_when(binary, Styled::hidden),
        )
        .child(take(Take::Ours))
        .child(take(Take::Theirs))
        .child(
            button("Mark resolved", Variant::Primary, Size::Sm, move || {
                if let Some(p) = path() {
                    super::changes::confirm_mark_resolved(store, p, |_| {});
                }
            })
            .accessibility_label(move || Some(SharedString::from(format!("Mark {} resolved", name()))))
            .disabled(busy),
        )
}

/// The narrowest a header keeps its words at (Unified, Split, History and
/// Blame), in points at 100 % (docs/design/file-history-from-diff.md,
/// "Narrow middle").
const PAIR_WORDS_MIN: f32 = 640.0;

/// Under this a header folds History and Blame into [⋯], which lists both.
const PAIR_FOLD_MIN: f32 = 440.0;

/// What the origin text keeps room for before the words go, in points at
/// 100 %: Unified, Split, History and Blame take only the width that leaves
/// it this much.
const ORIGIN_ROOM: f32 = 100.0;

/// The header's own width taken by its padding, Back and the gaps between
/// its five items, in points at 100 %.
const HEADER_FIXED: f32 = 24.0 + 28.0 + 4.0 * 8.0;

/// The narrowest a file name is cut to (middle ellipsis) to keep the folded
/// tail's words, in points at 100 %: about fourteen letters.
const NAME_CUT_MIN: f32 = 120.0;

/// The folder's flex shrink against the origin's 1: it gives its whole
/// width up before the origin loses a glyph.
const FOLDER_SHRINK: f32 = 1000.0;

/// How tight a file header is, from what it was laid out with (scaled by
/// the zoom).
#[derive(Clone, Copy)]
pub(super) struct Squeeze {
    /// The words of Unified, Split, History and Blame go, leaving glyphs:
    /// the header is under [`PAIR_WORDS_MIN`], or its name and trailing
    /// buttons leave the origin under [`ORIGIN_ROOM`].
    pub compact: Signal<bool>,
    /// Under [`PAIR_FOLD_MIN`]: History and Blame are only in [⋯], Unified
    /// and Split are one button, the origin is left out and the gaps close.
    pub fold: Signal<bool>,
    /// Under the narrower `tight_min` (a header that keeps more than the
    /// toggle and [⋯] while folded, as the file view's Diff Full File):
    /// those go to [⋯] too. Never set without `tight_min`.
    pub shut: Signal<bool>,
    /// The name is cut in the middle, to `name_room`, so the folded tail
    /// keeps its `tight_min`: the name gives way before the display words.
    pub name_cut: Signal<bool>,
    /// The width the cut name takes, in points.
    pub name_room: Signal<f32>,
    /// The origin is left out whole (hidden, its gap closed): folded, or
    /// less than [`ORIGIN_ROOM`] left for it once the name and buttons are
    /// placed. It is never shown cut to a bare ellipsis.
    pub gone: Signal<bool>,
    /// The width the tail needs even with glyphs only, in points at 100 %
    /// (0: only [`PAIR_FOLD_MIN`] folds it).
    tail_min: f32,
    /// The width the folded tail needs (0: none, [`Self::shut`] never set).
    tight_min: f32,
    head: Signal<f32>,
    name: Signal<f32>,
    /// The buttons right of the spacer, as wide as they were last laid out
    /// with their words.
    tail: Signal<f32>,
    /// The buttons right of the spacer as they are laid out now (glyphs
    /// only while compact): what the folder's room is worked out from.
    tail_now: Signal<f32>,
    /// The origin text as laid out (nothing while it is folded away).
    origin: Signal<f32>,
    /// What the folder may take: the header less its fixed parts, the name,
    /// the buttons and the origin (negative when there is none to give).
    room: Signal<f32>,
}

impl Squeeze {
    pub(super) fn new() -> Self {
        Self::with_tail_min(0.0)
    }

    /// A header whose tail is `tail_min` wide at least, glyphs only: it
    /// folds before the name and that tail would overlap.
    pub(super) fn with_tail_min(tail_min: f32) -> Self {
        Self::with_tail_mins(tail_min, 0.0)
    }

    /// [`Self::with_tail_min`], and a folded tail of `tight_min`: under
    /// it the header gives up that too.
    pub(super) fn with_tail_mins(tail_min: f32, tight_min: f32) -> Self {
        Self {
            tail_min,
            tight_min,
            compact: signal(false),
            fold: signal(false),
            shut: signal(false),
            name_cut: signal(false),
            name_room: signal(0.0),
            gone: signal(false),
            head: signal(0.0),
            name: signal(0.0),
            tail: signal(0.0),
            tail_now: signal(0.0),
            origin: signal(0.0),
            room: signal(f32::MAX),
        }
    }

    fn update(self) {
        let zf = crate::ui::theme::zf;
        let (head, name, tail) = untracked(|| (self.head.get(), self.name.get(), self.tail.get()));
        if head <= 0.0 {
            return;
        }
        let crowded = tail > 0.0 && head - zf(HEADER_FIXED) - name - tail < zf(ORIGIN_ROOM);
        let compact = untracked(|| head < zf(PAIR_WORDS_MIN) || crowded);
        let fold = head < zf(PAIR_FOLD_MIN) || (name > 0.0 && head - zf(HEADER_FIXED) - name < zf(self.tail_min));
        // The name is cut to what the folded tail leaves; only a header
        // too narrow for even a short name there puts the tail's words
        // away.
        let name_room = head - zf(HEADER_FIXED) - zf(self.tight_min);
        let tight = self.tight_min > 0.0 && name > 0.0;
        let shut = tight && name_room < zf(NAME_CUT_MIN);
        let name_cut = tight && !shut && name > name_room;
        let tail_now = untracked(|| self.tail_now.get());
        let gone = fold || (tail_now > 0.0 && head - zf(HEADER_FIXED) - name - tail_now < zf(ORIGIN_ROOM));
        // The gaps close while folded, and the origin's with it when gone.
        let gaps = (if gone { 3.0 } else { 4.0 }) * if fold { 4.0 } else { 8.0 };
        let origin = if gone { 0.0 } else { untracked(|| self.origin.get()) };
        let room = head - zf(HEADER_FIXED - 4.0 * 8.0 + gaps) - name - tail_now - origin;
        if self.gone.get_untracked() != gone {
            self.gone.set(gone);
        }
        if (self.room.get_untracked() - room).abs() > 0.5 {
            self.room.set(room);
        }
        if self.compact.get_untracked() != compact {
            self.compact.set(compact);
        }
        if self.fold.get_untracked() != fold {
            self.fold.set(fold);
        }
        if self.shut.get_untracked() != shut {
            self.shut.set(shut);
        }
        if self.name_cut.get_untracked() != name_cut {
            self.name_cut.set(name_cut);
        }
        if (self.name_room.get_untracked() - name_room).abs() > 0.5 {
            self.name_room.set(name_room);
        }
    }

    /// Set on the header's layout.
    pub(super) fn watch(self) -> impl Fn(&Bounds<Points>) + 'static {
        move |b: &Bounds<Points>| {
            if (self.head.get_untracked() - b.size.width.0).abs() > 0.5 {
                self.head.set(b.size.width.0);
            }
            self.update();
        }
    }

    /// Set on the header's origin text: its width as laid out.
    pub(super) fn watch_origin(self) -> impl Fn(&Bounds<Points>) + 'static {
        move |b: &Bounds<Points>| {
            if (self.origin.get_untracked() - b.size.width.0).abs() > 0.5 {
                self.origin.set(b.size.width.0);
                self.update();
            }
        }
    }

    /// Set on the buttons right of the spacer: their width with words is
    /// kept while they show them.
    pub(super) fn watch_tail(self) -> impl Fn(&Bounds<Points>) + 'static {
        move |b: &Bounds<Points>| {
            if (self.tail_now.get_untracked() - b.size.width.0).abs() > 0.5 {
                self.tail_now.set(b.size.width.0);
                self.update();
            }
            if !self.compact.get_untracked() && !self.fold.get_untracked() && (self.tail.get_untracked() - b.size.width.0).abs() > 0.5 {
                self.tail.set(b.size.width.0);
                self.update();
            }
        }
    }
}

/// The narrowest room the folder is shown cut at its head in (`…/[lang]/`),
/// in points at 100 %; under it, `…/` alone. The platform's head cut of a
/// long path draws nothing at all in a box much narrower than this (a
/// blank gap, found by shooting a deep path at 100 to 120 points), so a cut
/// folder gets no less.
const FOLDER_MIN: f32 = 120.0;

/// The width of `…/` in Body, in points at 100 % (a little over).
const DOTS_W: f32 = 22.0;

/// How a header shows the path's folder for `room` points to spare
/// (docs/design/file-history-from-diff.md, section 2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Folder {
    /// Its whole width, or cut at its head to the room (`…/[lang]/`).
    Text,
    /// `…/`.
    Dots,
    /// Nothing, and no gap left for it.
    Gone,
}

impl Folder {
    /// `room`, `natural` (the folder's width uncut; 0 until measured), `min`
    /// and `dots` in the same unit. A folder that fits whole is whole at any
    /// room it fits; the head cut needs `min`.
    fn of(room: f32, natural: f32, min: f32, dots: f32) -> Self {
        if (natural > 0.0 && room >= natural) || room >= min {
            Self::Text
        } else if room >= dots {
            Self::Dots
        } else {
            Self::Gone
        }
    }

    /// Whether the folder is shown less than whole (so the path group's hint
    /// is the whole path).
    fn is_cut(self, room: f32, natural: f32) -> bool {
        self != Self::Text || (natural > 0.0 && room < natural)
    }
}

/// A file header's path: its folder muted and cut first, its name in
/// Heading, never cut (the group keeps the name's own width, measured, so
/// the folder gives way and the name never runs over what follows). The
/// folder is shown whole, cut at its head, as `…/` or not at all, by the
/// room the header measures for it, never as a lone letter.
///
/// `flight` makes the name the destination of a flight from a row for the
/// commit the header is made in; `fade` fades the folder in place.
pub(super) fn path_group(
    squeeze: Squeeze,
    dir: impl Fn() -> String + Copy + 'static,
    name: impl Fn() -> String + Copy + 'static,
    flight: Option<flight::NameFlight>,
    fade: bool,
) -> impl IntoElement {
    let name_w = squeeze.name;
    // The folder's width uncut, from an invisible copy laid out unclamped.
    let natural = signal(0.0_f32);
    let mode = computed(move || {
        let zf = crate::ui::theme::zf;
        let has = !dir().is_empty();
        if has { Folder::of(squeeze.room.get(), natural.get(), zf(FOLDER_MIN), zf(DOTS_W)) } else { Folder::Gone }
    });
    let cut = move || !dir().is_empty() && mode.get().is_cut(squeeze.room.get(), natural.get());
    let whole = move || SharedString::from(format!("{}{}", dir(), name()));
    view()
        .flex_row()
        .items_baseline()
        .relative()
        .min_w(move || px(if squeeze.name_cut.get() { squeeze.name_room.get().max(0.0) } else { name_w.get() }))
        .flex_shrink(FOLDER_SHRINK)
        // The whole path, while the folder is cut.
        .tooltip(controls::hint_if(whole, cut))
        .child(
            // A zero-size box clips nothing it measures: the text inside
            // keeps its own width (it does not shrink in a row).
            view()
                .flex_row()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size(px(0.0))
                .overflow_hidden()
                .pointer_events(nsh_core::PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(Type::Body.apply(text(dir)).number_of_lines(1u32).flex_shrink_0().on_layout(move |b: &Bounds<Points>| {
                    let w = b.size.width.0;
                    if (natural.get_untracked() - w).abs() > 0.5 {
                        natural.set(w);
                    }
                })),
        )
        .child(flight::fade_in(
            Type::Body
                .apply(text(dir))
                .number_of_lines(1u32)
                .text_overflow(nsh_core::EllipsizeMode::Head)
                .min_w(px(0.0))
                .flex_shrink(FOLDER_SHRINK)
                // No box and no room (and while it is `…/`): nothing of it.
                .style_with(move |s| match mode.get() {
                    Folder::Text => s.max_w(px(squeeze.room.get().max(0.0))),
                    Folder::Dots | Folder::Gone => s.max_w(px(0.0)),
                })
                .style_when(move || mode.get() != Folder::Text, Styled::hidden)
                .text_color(move || theme().muted_foreground),
            fade,
        ))
        // `…/` is a view of its own, its text never changing: the one text
        // that was `…/` after a flight (the folder's own view, its text
        // changed while the header's leading group flew) drew nothing in
        // nsh 0.10. It is drawn whole, with no clamp to cut it again.
        .child(flight::fade_in(
            Type::Body
                .apply(text("…/"))
                .number_of_lines(1u32)
                .flex_shrink_0()
                .style_when(move || mode.get() != Folder::Dots, Styled::hidden)
                .text_color(move || theme().muted_foreground),
            fade,
        ))
        // The name's width uncut, from an invisible copy (as the folder's),
        // since the shown one is cut when the header is tight.
        .child(
            view()
                .flex_row()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .size(px(0.0))
                .overflow_hidden()
                .pointer_events(nsh_core::PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(Type::Heading.apply(text(name)).number_of_lines(1u32).flex_shrink_0().on_layout(move |b: &Bounds<Points>| {
                    let w = b.size.width.0;
                    if (name_w.get_untracked() - w).abs() > 0.5 {
                        name_w.set(w);
                        squeeze.update();
                    }
                })),
        )
        .child({
            let name = Type::Heading
                .apply(text(name))
                .number_of_lines(1u32)
                .text_overflow(nsh_core::EllipsizeMode::Middle)
                .min_w(px(0.0))
                .flex_shrink(1.0);
            match &flight {
                Some(f) => f.wrap(name).into_element(),
                None => name.into_element(),
            }
        })
}

/// Puts a diff view at the offset `y` it was read at, once, as the view
/// reports its rows: the first `Scroll` event comes with the first layout
/// that knows their height, so the offset is set before the first frame is
/// drawn (no timer, no hiding). Give it to the diff view's `on_scroll`.
/// It waits while the rows cannot yet reach `y` and the patch is still
/// being read; a diff shorter than `y` is shown as far as it goes.
pub(super) fn restore_scroll(store: Store, dv: ComponentRef<DiffView>, y: Option<f32>) -> impl Fn(&DiffViewEvent) + 'static {
    let pending = stored(y.filter(|y| *y > 0.0));
    move |e: &DiffViewEvent| {
        let DiffViewEvent::Scroll(_, content, size) = e else { return };
        let Some(y) = pending.with(|p| *p) else { return };
        let reaches = content.height.0 - size.height.0 >= y - 0.5;
        let read = untracked(|| matches!(store.patch.get(), Load::Ready(_)));
        if !reaches && !read {
            return;
        }
        pending.replace(None);
        if let Some(api) = dv.api::<DiffViewApi>() {
            api.set_scroll_offset(Point::new(px(0.0), px(y)));
        }
    }
}

/// [History] [Blame] in a single-file diff's header: they open the file
/// view on that lens, the diff staying where it is. Disabled for a file
/// never committed; hidden for a conflict and for All changes.
fn history_pair(shown: Shown, squeeze: Squeeze) -> impl IntoElement {
    let store = shown.store();
    let path = move || store.diff.with(|d| d.as_ref().and_then(|d| d.path().map(str::to_owned)));
    let name = move || path().map(|p| p.rsplit('/').next().unwrap_or_default().to_owned()).unwrap_or_default();
    let hidden = move || store.diff.with(|d| d.as_ref().is_none_or(|d| d.path().is_none() || matches!(d, DiffSource::Conflict(_))));
    let why = move || super::menu_bar::file_subject(store).filter(|f| !f.committed).map(|_| SharedString::from("not committed yet"));
    let open = move |lens: Lens| {
        if let Some(p) = untracked(path) {
            store.open_file(p, lens);
        }
    };
    let said = move |verb: &'static str, noun: &'static str| {
        move || {
            SharedString::from(if why().is_some() {
                format!("{noun} of {}, not committed yet", name())
            } else {
                format!("{verb} of {}", name())
            })
        }
    };
    view()
        .flex_row()
        .gap(zpx(4.0))
        .style_when(move || hidden() || squeeze.fold.get(), Styled::hidden)
        .child(controls::segment_button(
            (Icon::Clock, "History"),
            shown.history,
            || SharedString::from(crate::prefs::hinted("File history", CommandId::FileHistory)),
            said("Show history", "History"),
            why,
            move || squeeze.compact.get(),
            move || open(Lens::History),
        ))
        .child(controls::segment_button(
            (Icon::List, "Blame"),
            element_ref(),
            || SharedString::from(crate::prefs::hinted("Blame", CommandId::Blame)),
            said("Show blame", "Blame"),
            why,
            move || squeeze.compact.get(),
            move || open(Lens::Blame),
        ))
}

fn header(
    shown: Shown,
    close: impl Fn() + 'static,
    entry: flight::Entry,
    name_flight: Option<flight::NameFlight>,
    pane: Motion,
) -> impl IntoElement {
    let store = shown.store();
    let squeeze = shown.squeeze;
    let path = move || store.diff.with(|d| d.as_ref().and_then(|d| d.path().map(str::to_owned)));
    let dir = move || path().and_then(|p| p.rfind('/').map(|i| p[..=i].to_owned())).unwrap_or_default();
    let name = move || path().map_or_else(|| "All changes".to_owned(), |p| p.rsplit('/').next().unwrap_or_default().to_owned());
    let origin_text = move || {
        let op = store.operation();
        let layout = layout(store);
        let options = store.diff_options().get();
        store.diff.with(|d| {
            d.as_ref()
                .map(|d| {
                    let refusal = shown.refusal();
                    store.snapshot.with(|s| origin(d, &s.stashes, op.as_ref(), layout, refusal, options))
                })
                .unwrap_or_default()
        })
    };
    let parts = entry.fades_parts();
    // Back, the path and its origin are one view, so they move as one.
    let lead = flight::lead(store, path, move || squeeze.fold.get(), move || flight::read("diff-pane", pane))
        .child(flight::fade_in(icon_button(Icon::Back, "Back to history", close).element_ref(&shown.back), parts))
        .child(path_group(squeeze, dir, name, name_flight, parts))
        .child(flight::fade_in(
            Type::Meta
                .apply(text(origin_text))
                .truncate()
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .on_layout(squeeze.watch_origin())
                // All or nothing: too narrow for it, it is hidden, no gap.
                .style_when(move || squeeze.gone.get(), Styled::hidden),
            parts,
        ));
    pane_header(true)
        .style_with(move |s| s.gap(zpx(if squeeze.fold.get() { 4.0 } else { 8.0 })))
        .on_layout(squeeze.watch())
        .child(lead)
        .child(view().flex_1())
        // Everything right of the spacer keeps its size: the folder, then
        // the origin, give way first.
        .child(flight::fade_in(
            view()
                .flex_row()
                .items_center()
                .style_with(move |s| s.gap(zpx(if squeeze.fold.get() { 4.0 } else { 8.0 })))
                .flex_shrink_0()
                .on_layout(squeeze.watch_tail())
                .child(
                    view()
                        .style_when(move || squeeze.fold.get(), Styled::hidden)
                        .child(layout_segments(store, move || squeeze.compact.get())),
                )
                .child(view().style_when(move || !squeeze.fold.get(), Styled::hidden).child(layout_toggle(store)))
                .child(options_menu(store))
                .child(history_pair(shown, squeeze))
                .child(file_more(shown))
                .child(discard_action(shown))
                .child(file_action(shown))
                .child(conflict_actions(shown)),
            parts,
        ))
}

/// The file's menu ([⋯]: File History, Blame, Open in Editor, Copy Path),
/// on a single file's diff.
fn file_more(shown: Shown) -> impl IntoElement {
    let store = shown.store();
    let path = move || store.diff.with(|d| d.as_ref().and_then(|d| d.path().map(str::to_owned)));
    let name = move || path().map(|p| p.rsplit('/').next().unwrap_or_default().to_owned()).unwrap_or_default();
    let more = shown.more;
    icon_button_bound(
        Icon::More,
        move || SharedString::from(format!("More actions for {}", name())),
        move || {
            if let Some(p) = path() {
                super::file_menu::open_under(store, p, more);
            }
        },
    )
    .element_ref(&more)
    .style_when(move || path().is_none(), Styled::hidden)
}

/// A line in the middle of the pane, for a diff that has nothing to draw.
fn notice(shown: Shown) -> impl IntoElement {
    let store = shown.store();
    let message = move || {
        let conflict = store.diff.with(|d| matches!(d, Some(DiffSource::Conflict(_))));
        let binary = shown.file.with(|f| f.as_ref().is_some_and(|f| f.binary));
        let (held, image, facts) = store.patch_extra.with(|e| (e.held(), e.images.is_some(), e.facts));
        match store.patch.get() {
            Load::Failed(e) => Some(e),
            Load::Ready(_) if held => Some(facts.notice().into()),
            Load::Ready(_) if image && !conflict => None,
            Load::Ready(_) if conflict && binary => Some("Binary file in conflict: take one side.".into()),
            Load::Ready(p) if p.trim().is_empty() && conflict => {
                Some("No conflicts left in this file. Mark it resolved to stage it.".into())
            }
            Load::Ready(p) if p.trim().is_empty() => Some("No changes in this file".into()),
            Load::Ready(_) => shown
                .file
                .with(|f| f.as_ref().filter(|f| f.hunks.is_empty()).and_then(FileDiff::refusal).map(|r| SharedString::from(r.message()))),
            Load::Loading => None,
        }
    };
    let loading = move || matches!(store.patch.get(), Load::Loading);
    let held = move || matches!(store.patch.get(), Load::Ready(_)) && store.patch_extra.with(crate::store::PatchExtra::held);
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .pb(crate::shell::dock::diff_clearance())
        .items_center()
        .justify_center()
        .gap(zpx(12.0))
        .style_when(move || message().is_none() && !loading(), Styled::hidden)
        .child(
            Type::Body
                .apply(text(move || message().unwrap_or_default()))
                .text_color(move || theme().muted_foreground)
                .style_when(move || message().is_none(), Styled::hidden),
        )
        // A large diff (D4) is drawn only when asked: drawing it all at
        // once would hold the window up.
        .child(
            button("Show anyway", Variant::Default, Size::Sm, move || store.show_large_diff())
                .accessibility_label("Show the large diff anyway")
                .style_when(move || !held(), Styled::hidden),
        )
        .child(when(loading, || {
            // Only a slow diff says it is loading.
            let arrive = motion().entering(motion::fade());
            after_delay(Type::Meta.apply(text("Loading…")).bind_motion(&arrive))
        }))
}

/// nsh's line selection as a pick.
fn pick_of(range: DiffLineRange) -> Pick {
    let side = if range.side == DiffSide::Old { Side::Old } else { Side::New };
    Pick::Lines { side, start: range.start as usize, end: range.end as usize }
}

/// The keys of the diff (A4): ⌥↓ / ⌥↑ move the focused hunk, S stages, U
/// unstages and ⌘⌫ discards (the selected lines, else the focused hunk,
/// else the hunk at the top of the view). Heard only while no dialog is
/// open, Settings is closed and no text field is being edited, once per
/// press.
fn keys(shown: Shown, dv: ComponentRef<DiffView>) {
    let store = shown.store();
    let prefs = crate::prefs::prefs();
    let quiet = move || prefs.shown.get_untracked() || store.prompt.with_untracked(Option::is_some);
    let options = || KeyOptions { when: nsh_core::keymap::When::NotEditing, ..KeyOptions::default() };
    // The hunk the view shows at its top, by nsh's change there.
    let at_top = move || -> Option<usize> {
        let api = dv.api::<DiffViewApi>()?;
        let change = api.current_hunk()?;
        let h = api.hunks().into_iter().find(|h| h.index == change)?;
        shown.file.with_untracked(|f| hunks::hunk_of_change(f.as_ref()?, h.old_start as usize, h.old_lines as usize, h.new_start as usize))
    };
    let target = move || store.progress().hunk.get_untracked().or_else(at_top);
    let go = move |by: isize| {
        if quiet() {
            return;
        }
        let count = untracked(|| shown.hunks());
        if count == 0 {
            return;
        }
        let next = match store.progress().hunk.get_untracked().or_else(at_top) {
            Some(at) if store.progress().hunk.get_untracked().is_some() => (at as isize + by).clamp(0, count as isize - 1) as usize,
            Some(at) => at,
            None => 0,
        };
        store.progress().hunk.set(Some(next));
        // Scroll it to the top: nsh's first change in that hunk.
        if let Some(api) = dv.api::<DiffViewApi>() {
            let first = api.hunks().into_iter().find(|h| {
                shown.file.with_untracked(|f| {
                    f.as_ref().and_then(|f| hunks::hunk_of_change(f, h.old_start as usize, h.old_lines as usize, h.new_start as usize))
                }) == Some(next)
            });
            if let Some(h) = first {
                api.go_to_hunk(h.index);
            }
        }
    };
    super::keys::bind(CommandId::DiffNextHunk, options(), move || go(1));
    super::keys::bind(CommandId::DiffPreviousHunk, options(), move || go(-1));
    let act = move |apply: Apply| {
        if quiet() || store.busy.get_untracked() {
            return;
        }
        if act_on_lines(shown, apply) {
            return;
        }
        // ⌘⌫ discards only what was chosen (lines, or the hunk ⌥↓ / ⌥↑
        // focused), never the hunk that happens to be at the top: the same
        // keys delete a focused sidebar row.
        let n = if apply == Apply::Discard { store.progress().hunk.get_untracked() } else { target() };
        if let Some(n) = n {
            act_on_hunk(shown, n, apply, false);
        }
    };
    super::keys::bind(CommandId::DiffStage, options(), move || act(Apply::Stage));
    super::keys::bind(CommandId::DiffUnstage, options(), move || act(Apply::Unstage));
    super::keys::bind(CommandId::DiffDiscard, options(), move || act(Apply::Discard));
}

pub fn diff_pane(moves: DiffMotion) -> impl IntoElement {
    let store = store();
    let shown = Shown::new(store);
    let conflict = move || store.diff.with(|d| matches!(d, Some(DiffSource::Conflict(_))));
    // An image shows its versions instead; a large patch waits for Show
    // anyway (D4).
    let images = move || !conflict() && store.patch_extra.with(|e| e.images.is_some());
    let held = move || store.patch_extra.with(crate::store::PatchExtra::held);
    let patch = move || match store.patch.get() {
        Load::Ready(p)
            if !p.trim().is_empty()
                && !held()
                && !images()
                && shown.file.with(|f| f.as_ref().is_none_or(|f| !f.hunks.is_empty() || f.refusal().is_none())) =>
        {
            Some(p)
        }
        _ => None,
    };
    // The words changed within a pair of lines (D1). nsh pairs and diffs
    // the lines of the rows in view only, as they scroll in, and skips a
    // pair with a line too long to be worth it (over 10,000 bytes: a
    // minified file), that pair only: the rest of the patch keeps its
    // highlight.
    let inline = || DiffInline::WordAlt;
    // In from the trailing edge; and again when a diff is asked for while
    // the exit plays, so the pane never rests faded out.
    // Back from the file view: the same diff stays still; another fades.
    let returned = store.inspect().back.replace(Return::Enter);
    let first = stored(Some(returned));
    // How the pane comes in (docs/design/shared-element-transitions.md,
    // 4): where a view of it flies in, its root plays nothing, or the
    // flying view would carry the pane's opacity and slide with it.
    let repo = flight::repo_id(store);
    let source = store.diff.get_untracked();
    let file = source.as_ref().and_then(|d| d.path().map(str::to_owned));
    let name_key = source.as_ref().and_then(|d| flight::name_key_of(&repo, d));
    let entry = if flight::on() {
        match returned {
            Return::Still => flight::Entry::Rest,
            Return::Fade => flight::Entry::RestFade,
            Return::Enter if name_key.as_ref().is_some_and(|k| flight::shown(k)) => flight::Entry::Fly,
            // The file view this diff replaces: its leading group flies in.
            Return::Enter if file.as_ref().is_some_and(|p| flight::shown(&flight::lead_key(&repo, p))) => flight::Entry::RestFade,
            Return::Enter => flight::Entry::Slide,
        }
    } else {
        flight::Entry::Today
    };
    let name_flight =
        if entry == flight::Entry::Fly { flight::NameFlight::of(name_key, move || flight::read("diff-pane", moves.pane)) } else { None };
    effect(move || {
        store.diff_opens.get();
        let back = first.replace(None);
        if back.is_some() || moves.closing.with(|c| c.is_some()) {
            untracked(|| match (back, entry) {
                // The same diff: at rest where it was, even when an exit
                // was playing as the file view took its place. So is a pane
                // a view of which flies in: its own root plays nothing.
                (Some(_), flight::Entry::Fly | flight::Entry::Rest | flight::Entry::RestFade) | (Some(Return::Still), _) => moves.rest(),
                (Some(Return::Fade), _) => moves.fade_in(),
                _ => moves.enter(),
            });
        }
    });
    let dv = component_ref::<DiffView>();
    // The file view can ask where this diff is scrolled to, and gives it
    // back there.
    store.inspect().watch_scroll(move || dv.api::<DiffViewApi>().map(|api| api.scroll_offset().y.0));
    // Back to the same diff: the offset is set on the view's first layout
    // with its rows, before a frame is drawn: no hold, no timer.
    let restore_at = restore_scroll(store, dv, if returned == Return::Still { store.inspect().scroll.with(|s| *s) } else { None });
    // Whether the view was last reported scrolled to its end, at the zoom
    // the zoom effect last saw. A report made between a zoom step and that
    // effect (the new inset with the old rows, in either order of the two
    // in one flush) is not taken: the effect reads the old zoom's answer.
    let at_end = stored(false);
    let zoomed_from = stored(untracked(crate::ui::theme::z));
    // The last report's offset and content height: a report that changes
    // only the viewport (the header grew with a zoom step, the window was
    // resized) keeps a view that was at its end there.
    let last = stored((0.0_f32, 0.0_f32));
    let restore = move |e: &DiffViewEvent| {
        if let DiffViewEvent::Scroll(offset, content, size) = e
            && (untracked(crate::ui::theme::z) - zoomed_from.with(|z| *z)).abs() <= f32::EPSILON
        {
            let (y, h) = (offset.y.0, content.height.0);
            let (was_y, was_h) = last.replace((y, h));
            let ended = y + size.height.0 >= h - 1.0;
            let only_viewport = (y - was_y).abs() < 0.5 && (h - was_h).abs() < 0.5;
            if !ended && only_viewport && at_end.with(|e| *e) && y > 0.0 {
                set_timeout(std::time::Duration::ZERO, move || {
                    if let Some(api) = dv.api::<DiffViewApi>() {
                        api.set_scroll_offset(Point::new(px(0.0), px(f32::MAX / 4.0)));
                    }
                });
            } else {
                at_end.replace(ended);
            }
        }
        restore_at(e);
    };
    // Back from the file view: the keyboard lands on the History button
    // (the pane was rebuilt: what had it before is gone).
    if store.inspect().refocus.replace(false) {
        let (history, more, fold) = (shown.history, shown.more, shown.squeeze.fold);
        set_timeout(std::time::Duration::from_millis(50), move || {
            // Folded, the History button is hidden: [⋯] lists it.
            if fold.get_untracked() {
                more.focus();
            } else {
                history.focus();
            }
        });
    }
    // The selection the store let go of (Escape, a staged range) leaves
    // nsh's view too.
    let lines = store.progress().lines;
    effect(move || {
        if lines.with(Option::is_none)
            && let Some(api) = dv.api::<DiffViewApi>()
            && api.selected_lines().is_some()
        {
            api.set_selected_lines(None);
        }
    });
    // A zoom step changes every line's height: the line at the top stays
    // at the top (the offset is read at the step, before the layout moves
    // it, and set on the next frame).
    effect(move || {
        let zoom = crate::ui::theme::z();
        let old = zoomed_from.replace(zoom);
        if (old - zoom).abs() <= f32::EPSILON || old <= 0.0 {
            return;
        }
        let Some(api) = dv.api::<DiffViewApi>() else { return };
        let at = api.scroll_offset().y.0;
        // At the end, the end stays the target: the scaled offset would
        // fall short of the new end by the viewport's growth, leaving the
        // last row under the dock. Whether it sits at the end is what the
        // view last reported, at the old zoom (a probe against the view's
        // clamp would mix the new inset with the old rows).
        let at_end = at_end.with(|e| *e);
        let y = zoom_target(at, zoom, old, at_end);
        if y > 0.0 {
            set_timeout(std::time::Duration::ZERO, move || {
                if let Some(api) = dv.api::<DiffViewApi>() {
                    api.set_scroll_offset(Point::new(px(0.0), px(y)));
                }
            });
        }
    });
    keys(shown, dv);
    // Opened by Space in the history: Back takes the keyboard, once the
    // pane is laid out and the diff view has settled (a turn later, the
    // history it hides lets go of the keyboard first).
    if store.focus().from_history.with(|f| *f) {
        let back = shown.back;
        set_timeout(std::time::Duration::from_millis(50), move || back.focus());
    }
    super::palette::remember_focus(shown.back);
    shown.refocus_after_press(shown.back);
    view()
        .flex_1()
        .min_w(px(0.0))
        .bind_motion(&moves.pane)
        .bg(move || theme().background)
        .child(header(shown, move || moves.close(store), entry, name_flight, moves.pane))
        .child(flight::fade_in(
            view()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    diff_view()
                        .font_size(zpx_text(13.0))
                        .line_height(zpx(size::DIFF_LINE))
                        .patch(patch)
                        .layout(move || layout(store))
                        .inline(inline)
                        .styles(move || if conflict() { conflict_diff_styles() } else { nsh_base::DiffViewStyles::default() })
                        .render_separator(move |sep: &DiffSeparator| separator(shown, sep.gap, sep.header.clone()))
                        .on_line_selection_change(move |r: &Option<DiffLineRange>| lines.set(r.map(pick_of)))
                        // Room under the last line for the floating dock.
                        .content_inset({
                            let clear = crate::shell::dock::diff_clearance();
                            move || EdgeInsets { bottom: clear(), ..EdgeInsets::default() }
                        })
                        .on_scroll(restore)
                        .component_ref(&dv)
                        .flex_1()
                        .style_when(move || patch().is_none(), Styled::hidden),
                )
                .child(image_versions(store).style_when(move || !images(), Styled::hidden))
                .child(notice(shown)),
            entry.fades_body(),
        ))
}

/// An image's old and new versions side by side, each with its size and
/// dimensions (D4): before on the leading side, after on the trailing one.
fn image_versions(store: Store) -> View {
    // Each side: (its `data:` URI, built once when the image was read, its
    // caption), `None` when the file has no such side.
    type Shown = Option<(Option<SharedString>, SharedString)>;
    let sides = computed(move || -> (Shown, Shown) {
        let of = |s: Option<&crate::image_diff::Side>| s.map(|s| (s.data_uri().map(SharedString::from), SharedString::from(s.caption())));
        store.patch_extra.with(|e| e.images.as_ref().map_or((None, None), |i| (of(i.old.as_ref()), of(i.new.as_ref()))))
    });
    let version = move |old: bool, name: &'static str| {
        let side = move || sides.with(|s| if old { s.0.clone() } else { s.1.clone() });
        let src = move || side().and_then(|s| s.0);
        let caption = move || side().map(|s| s.1).unwrap_or_default();
        let missing = move || {
            SharedString::from(match side() {
                Some(_) => "Too large to show",
                None if old => "Added",
                None => "Deleted",
            })
        };
        image_version(name, src, caption, missing)
    };
    view()
        .flex_row()
        .flex_1()
        .gap(zpx(16.0))
        .p(zpx(16.0))
        .pb(crate::shell::dock::diff_clearance())
        .h_full()
        .child(version(true, "Before"))
        .child(version(false, "After"))
}

/// Where a zoom step from `old` to `zoom` sends a diff scrolled to `at`:
/// the same line at the top, or, from the end, a far offset the view
/// clamps to the new end.
fn zoom_target(at: f32, zoom: f32, old: f32, at_end: bool) -> f32 {
    if at_end && at > 0.0 { f32::MAX / 4.0 } else { at * zoom / old }
}

#[cfg(test)]
mod tests {
    use super::{DOTS_W, FOLDER_MIN, Folder, zoom_target};

    #[test]
    fn a_folder_that_fits_is_whole_and_the_hint_follows_the_cut() {
        // 85 pt of folder in 100 pt of room: whole, not `…/`, though under FOLDER_MIN.
        assert_eq!(Folder::of(100.0, 85.0, FOLDER_MIN, DOTS_W), Folder::Text);
        assert!(!Folder::Text.is_cut(100.0, 85.0));
        // Wider than the room and under FOLDER_MIN: `…/`.
        assert_eq!(Folder::of(100.0, 150.0, FOLDER_MIN, DOTS_W), Folder::Dots);
        // Head-cut text is a cut folder.
        assert_eq!(Folder::of(130.0, 150.0, FOLDER_MIN, DOTS_W), Folder::Text);
        assert!(Folder::Text.is_cut(130.0, 150.0));
        assert!(Folder::Dots.is_cut(100.0, 150.0));
        // Unmeasured: no claim of a cut.
        assert!(!Folder::Text.is_cut(130.0, 0.0));
    }

    #[test]
    fn the_folder_is_whole_cut_at_its_head_dots_or_gone_never_a_letter() {
        // Room for the folder to be cut at its head (or whole).
        assert_eq!(Folder::of(FOLDER_MIN, 0.0, FOLDER_MIN, DOTS_W), Folder::Text);
        assert_eq!(Folder::of(300.0, 0.0, FOLDER_MIN, DOTS_W), Folder::Text);
        // Under that, `…/`; under that, nothing: no width in between shows a lone glyph.
        assert_eq!(Folder::of(FOLDER_MIN - 0.1, 0.0, FOLDER_MIN, DOTS_W), Folder::Dots);
        assert_eq!(Folder::of(DOTS_W, 0.0, FOLDER_MIN, DOTS_W), Folder::Dots);
        assert_eq!(Folder::of(DOTS_W - 0.1, 0.0, FOLDER_MIN, DOTS_W), Folder::Gone);
        assert_eq!(Folder::of(-50.0, 0.0, FOLDER_MIN, DOTS_W), Folder::Gone);
        for room in 0..400 {
            let at = Folder::of(room as f32 / 2.0, 0.0, FOLDER_MIN, DOTS_W);
            assert!(matches!(at, Folder::Gone | Folder::Dots | Folder::Text));
            if room as f32 / 2.0 < DOTS_W {
                assert_eq!(at, Folder::Gone);
            }
        }
    }

    #[test]
    fn a_zoom_step_from_the_end_goes_to_the_new_end() {
        assert_eq!(zoom_target(100.0, 1.1, 1.0, false), 110.0);
        assert!(zoom_target(100.0, 1.1, 1.0, true) > 1.0e9);
        assert_eq!(zoom_target(0.0, 1.1, 1.0, true), 0.0);
    }
}
