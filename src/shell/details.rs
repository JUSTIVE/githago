//! The right pane while a commit is selected: its message, author,
//! parents and the files it changed. A file opens its diff in the middle
//! pane.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::git::{Change, Commit, CommitDetail, DiffSource, FileChange};
use crate::shell::history::format_date_time;
use crate::store::{FileView, Load, Store, store};
use crate::ui::controls::{
    FolderRow, Size, Tone, Variant, avatar, button, check_row, fact_line, file_lines_bound, file_row_at, folder_row_bound, icon_button,
    skeleton, skeleton_bar, status_glyph, status_tone,
};
use crate::ui::icons::Icon;
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, size, typography::Type};

/// The conflict glyph's tone (A11).
fn destructive() -> AdaptiveColor {
    theme().destructive
}

pub(super) fn change_glyph(change: Change) -> (Icon, fn() -> AdaptiveColor) {
    match change {
        Change::Added | Change::Untracked => (Icon::Plus, t::added),
        Change::Deleted => (Icon::Minus, t::deleted),
        Change::Conflicted => (Icon::Conflict, destructive),
        Change::Modified | Change::Renamed => (Icon::Pencil, t::modified),
    }
}

/// A pane's header: 40 tall, its content on the 12 pt spine, a hairline
/// under it when `rule`.
pub(super) fn pane_header(rule: bool) -> View {
    view()
        .h(zpx(size::PANE_HEADER))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap(zpx(4.0))
        .px(zpx(12.0))
        .when(rule, |v| v.border_b_1().border_color(move || theme().border))
}

/// The rows a file list builds before the user asks for the rest: a
/// changeset of thousands of files must not hold the window up.
pub(super) const FILES_SHOWN: usize = 200;

/// The first [`FILES_SHOWN`] of `files`, or all of them once `all`.
pub(super) fn first_files(files: Memo<Vec<FileChange>>, all: Signal<bool>) -> Memo<Vec<FileChange>> {
    computed(move || if all.get() { files.get() } else { files.with(|f| f.iter().take(FILES_SHOWN).cloned().collect()) })
}

/// Under a list cut at [`FILES_SHOWN`]: how many it holds back, and the
/// button that builds the rest.
pub(super) fn show_all(files: Memo<Vec<FileChange>>, all: Signal<bool>) -> impl IntoElement {
    let hidden = move || files.with(Vec::len).saturating_sub(FILES_SHOWN);
    view()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .pl(zpx(12.0))
        .pr(zpx(12.0))
        .h(zpx(size::LIST_ROW))
        .style_when(move || all.get() || hidden() == 0, Styled::hidden)
        .child(Type::Meta.apply(text(move || SharedString::from(format!("{} more", hidden())))).tabular_nums())
        .child(button(
            move || SharedString::from(format!("Show all {} files", files.with(Vec::len))),
            Variant::Ghost,
            Size::Sm,
            move || all.set(true),
        ))
}

/// The files of a list, virtualized in the pane's scroll: only the rows
/// near its viewport are made, however many there are. `row` makes a
/// cell's row from the file it shows now (a memo of the row's file) and
/// the ref the row must carry (the list's keys move the focus with it).
///
/// The keyboard, on a row: ↑ / ↓ move, stopping at the list's first and
/// last row ([`step_keys`]).
pub(super) fn file_list<R: IntoElement>(
    files: Memo<Vec<FileChange>>,
    row: impl Fn(Memo<Option<FileChange>>, ElementRef) -> R + 'static,
) -> impl IntoElement {
    let keys = computed(move || files.with(|f| f.iter().map(|f| f.path.clone()).collect::<Vec<_>>()));
    let refs: crate::shell::KeyRefs<String> = crate::shell::KeyRefs::default();
    // The row with the keyboard, by key.
    let cursor = stored(None::<String>);
    let (me, list_ref) = (element_ref(), element_ref());
    let focused = signal(false);
    me.on_focus_in(move || focused.set(true));
    me.on_focus_out(move || focused.set(false));
    let focus = focus_row(keys, refs.clone(), list_ref, |p| p.to_owned());
    effect(move || {
        if focused.get() {
            hold_keyboard();
            step_keys(keys, move || at_key(keys, cursor), focus.clone());
        }
    });
    let list = list(
        move || files.with(Vec::len),
        move |at| {
            let file = computed(move || files.with(|f| f.get(at.index()).cloned()));
            let key = move || keys.with(|k| k.get(at.index()).cloned().unwrap_or_default());
            let row_ref = element_ref();
            refs.bound_at(row_ref, key);
            row_ref.on_focus_in(move || {
                cursor.replace(Some(untracked(key)));
            });
            row(file, row_ref)
        },
    )
    .keys(move || keys.get())
    .estimated_item_size(zpx(size::LIST_ROW))
    .viewport(ListViewport::Parent)
    .element_ref(&list_ref);
    view().element_ref(&me).child(list)
}

/// Counts the current effect's run as a file list with the keyboard until
/// it runs again or goes: the history's arrow keys are not bound meanwhile,
/// so a rebind of them (a keymap change) can never put them ahead of the
/// list's own ↑ / ↓ (`keys::bind_while`).
pub(super) fn hold_keyboard() {
    let lists = store().focus().lists;
    lists.update(|n| *n += 1);
    cleanup(move || lists.update(|n| *n = n.saturating_sub(1)));
}

/// The index of the row whose key `cursor` holds.
pub(super) fn at_key(keys: Memo<Vec<String>>, cursor: Stored<Option<String>>) -> Option<usize> {
    let key = cursor.with(|c| c.clone())?;
    keys.with_untracked(|k| k.iter().position(|k| *k == key))
}

/// The scroll a file list sits in, when a header sticks at its top: a row
/// the keyboard moves to is never left under it.
#[derive(Clone)]
struct Stuck {
    /// The scroll.
    pane: ElementRef,
    /// The stuck header's height at 100 %.
    inset: f32,
    /// The shown file list's way to clear a row it holds from under the
    /// header, by the file's path; the list sets it, a focus that bypasses the list
    /// ([`body`]'s ↩) calls it.
    clear: std::rc::Rc<std::cell::RefCell<Option<std::rc::Rc<dyn Fn(&str)>>>>,
}

/// Scrolls row `i` of the list in `list_ref` out from under the stuck
/// header, once it is measured there.
fn clear_of_stuck(stuck: &Stuck, row: ElementRef, list_ref: ElementRef, i: usize) {
    let pane = stuck.pane;
    let inset = crate::ui::theme::zf(stuck.inset);
    spawn(async move {
        let (Some(pane), Some(at)) = (pane.measure().await, row.measure().await) else { return };
        if at.page.y.0 < pane.page.y.0 + inset - 0.5 {
            list_ref.scroll_to_index(i as u32, percentage(0.0), px(inset), false);
        }
    });
}

/// Gives row `i` of a list (by its key in `keys`) the keyboard: at once
/// when its row is made, else once the list has scrolled it into view. A
/// row that sits under a stuck header ([`Stuck`]) is scrolled out from
/// under it.
fn focus_row(keys: Memo<Vec<String>>, refs: crate::shell::KeyRefs<String>, list_ref: ElementRef, key_of_path: fn(&str) -> String) -> impl Fn(usize) + Clone + 'static {
    let stuck = use_context::<Stuck>();
    if let Some(stuck) = &stuck {
        let (keys, refs, again) = (keys, refs.clone(), stuck.clone());
        *stuck.clear.borrow_mut() = Some(std::rc::Rc::new(move |path: &str| {
            let key = key_of_path(path);
            let (Some(i), Some(row)) = (keys.with_untracked(|k| k.iter().position(|k| *k == key)), refs.get(&key)) else { return };
            clear_of_stuck(&again, row, list_ref, i);
        }));
    }
    move |i: usize| {
        let Some(key) = keys.with_untracked(|k| k.get(i).cloned()) else { return };
        if let Some(row) = refs.get(&key) {
            row.focus();
            if let Some(stuck) = &stuck {
                clear_of_stuck(stuck, row, list_ref, i);
            }
        } else {
            // Not made yet: scrolled to, then focused.
            list_ref.scroll_to_index(i as u32, percentage(0.5), px(0.0), false);
            let refs = refs.clone();
            set_timeout(std::time::Duration::ZERO, move || {
                if let Some(row) = refs.get(&key) {
                    row.focus();
                }
            });
        }
    }
}

/// The keys of a file list while a row of it has the keyboard (call in
/// an effect that runs while it has): ↓ / ↑ move to the next or previous
/// row and stop at the list's last or first, in the Path look and in the
/// tree alike (docs/design/file-lists.md). `at` is the row with the
/// keyboard, by index.
pub(super) fn step_keys(keys: Memo<Vec<String>>, at: impl Fn() -> Option<usize> + Copy + 'static, focus: impl Fn(usize) + Clone + 'static) {
    let keys_of = KeyOptions { for_focus: true, repeat: true, ..KeyOptions::default() };
    for (key, by) in [("down", 1_isize), ("up", -1)] {
        let focus = focus.clone();
        on_key_with(key, keys_of, move |_| {
            super::keys::cancel();
            let n = keys.with_untracked(Vec::len);
            if n == 0 {
                return;
            }
            focus(step(at(), by, n));
        });
    }
}

/// Where ↓ (`by` 1) or ↑ (−1) goes from row `at` of `n`: the next or
/// previous row, held at the first and last; the first from none.
fn step(at: Option<usize>, by: isize, n: usize) -> usize {
    at.map_or(0, |i| i.saturating_add_signed(by).min(n.saturating_sub(1)))
}

/// A folder row's action, about to take its files out of the list (Stage
/// all, Unstage all, a confirmed Discard all): [`Leaving::go`] notes the
/// row, and once its key has left the list the keyboard goes to the row
/// now at its place (the next), else the last row (the one before it),
/// else the group's header.
#[derive(Clone, Copy)]
pub(super) struct Leaving {
    pending: Stored<Option<(String, usize)>>,
    key: Memo<String>,
    keys: Memo<Vec<String>>,
}

impl Leaving {
    /// The action goes ahead now.
    pub(super) fn go(self) {
        let key = self.key.get_untracked();
        if let Some(at) = self.keys.with_untracked(|k| k.iter().position(|k| *k == key)) {
            self.pending.replace(Some((key, at)));
        }
    }
}

/// Where the keyboard goes once the row at `at` has left a list of `n`
/// rows: the row now at its place, else the last, else (`None`) the
/// group's header.
fn after_leaving(at: usize, n: usize) -> Option<usize> {
    (n > 0).then(|| at.min(n - 1))
}

/// The files of a list as a folder tree ([`crate::tree`]), virtualized
/// as [`file_list`] is. The folders in `closed` (by path) are closed;
/// `set_open` opens or closes one. `folder_actions` makes a folder row's
/// hover actions from the folder it shows now (its path) and the row's
/// [`Leaving`], which an action that takes the folder's files out of the
/// list calls; the keyboard then goes on to the next row, else the one
/// before, else `header`. `row` makes a file's row from the file it shows
/// now, its depth, and the ref the row must carry (the tree's keys move
/// the focus with it).
///
/// The keyboard, on a row: ↑ / ↓ move, stopping at the list's first and
/// last row as the Path look's do ([`step_keys`]); → opens a folder or
/// moves into it, ← closes it or moves to the folder a row is in.
pub(super) fn tree_list<R: IntoElement>(
    files: Memo<Vec<FileChange>>,
    closed: Memo<std::collections::HashSet<String>>,
    set_open: impl Fn(&str, bool) + Copy + 'static,
    folder_actions: impl Fn(Memo<Option<String>>, Leaving) -> Vec<nsh_base::ButtonElement> + 'static,
    row: impl Fn(Memo<Option<FileChange>>, Memo<usize>, ElementRef) -> R + 'static,
    header: Option<ElementRef>,
) -> impl IntoElement {
    use crate::tree::{self, TreeRow};
    let rows = computed(move || {
        files.with(|f| {
            let paths: Vec<&str> = f.iter().map(|f| f.path.as_str()).collect();
            closed.with(|c| tree::rows(&paths, c))
        })
    });
    let keys = computed(move || {
        files.with(|f| {
            let paths: Vec<&str> = f.iter().map(|f| f.path.as_str()).collect();
            rows.with(|r| r.iter().map(|r| r.key(&paths)).collect::<Vec<_>>())
        })
    });
    let refs: crate::shell::KeyRefs<String> = crate::shell::KeyRefs::default();
    // The row with the keyboard, by key.
    let cursor = stored(None::<String>);
    let me = element_ref();
    let list_ref = element_ref();
    let focused = signal(false);
    me.on_focus_in(move || focused.set(true));
    me.on_focus_out(move || focused.set(false));
    let focus = focus_row(keys, refs.clone(), list_ref, |p| format!("f:{p}"));
    {
        let focus = focus.clone();
        effect(move || {
            if !focused.get() {
                return;
            }
            hold_keyboard();
            let at = move || at_key(keys, cursor);
            step_keys(keys, at, focus.clone());
            let keys_of = KeyOptions { for_focus: true, repeat: true, ..KeyOptions::default() };
            let into = focus.clone();
            on_key_with("right", keys_of, move |_| {
                super::keys::cancel();
                let Some(i) = at() else { return };
                rows.with_untracked(|r| match r.get(i) {
                    Some(TreeRow::Folder { path, open: false, .. }) => set_open(path, true),
                    Some(TreeRow::Folder { depth, open: true, .. }) if r.get(i + 1).is_some_and(|n| n.depth() > *depth) => into(i + 1),
                    _ => {}
                });
            });
            let focus = focus.clone();
            on_key_with("left", keys_of, move |_| {
                super::keys::cancel();
                let Some(i) = at() else { return };
                let up = rows.with_untracked(|r| match r.get(i) {
                    Some(TreeRow::Folder { path, open: true, .. }) => {
                        set_open(path, false);
                        None
                    }
                    _ => tree::parent(r, i),
                });
                if let Some(up) = up {
                    focus(up);
                }
            });
        });
    }
    // A folder's action under way: once its row has left, the keyboard
    // goes on.
    let pending = stored(None::<(String, usize)>);
    effect(move || {
        let n = keys.with(Vec::len);
        let Some((gone, at)) = pending.with(|p| p.clone()) else { return };
        if keys.with_untracked(|k| k.contains(&gone)) {
            return;
        }
        pending.replace(None);
        let focus = focus.clone();
        set_timeout(std::time::Duration::ZERO, move || match after_leaving(at, n) {
            Some(i) => focus(i),
            None => {
                if let Some(header) = header {
                    header.focus();
                }
            }
        });
    });
    let folder_actions = std::rc::Rc::new(folder_actions);
    let row = std::rc::Rc::new(row);
    let list = list(
        move || rows.with(Vec::len),
        move |at| {
            let (folder_actions, row) = (folder_actions.clone(), row.clone());
            let item = computed(move || rows.with(|r| r.get(at.index()).cloned()));
            let key = move || keys.with(|k| k.get(at.index()).cloned().unwrap_or_default());
            let folder = computed(move || item.with(|r| matches!(r, Some(TreeRow::Folder { .. }))));
            let depth = computed(move || item.with(|r| r.as_ref().map_or(0, TreeRow::depth)));
            let file = computed(move || match item.get() {
                Some(TreeRow::File { at, .. }) => files.with(|f| f.get(at).cloned()),
                _ => None,
            });
            let path = computed(move || match item.get() {
                Some(TreeRow::Folder { path, .. }) => Some(path),
                _ => None,
            });
            let shown = move || match item.get() {
                Some(TreeRow::Folder { name, depth, count, open, .. }) => FolderRow { name: SharedString::from(name), depth, count, open },
                _ => FolderRow::default(),
            };
            let row_ref = element_ref();
            refs.bound_at(row_ref, key);
            row_ref.on_focus_in(move || {
                cursor.replace(Some(untracked(key)));
            });
            let leaving = Leaving { pending, key: computed(key), keys };
            view()
                .child(when(
                    move || folder.get(),
                    move || {
                        let actions = folder_actions(path, leaving);
                        folder_row_bound(
                            shown,
                            move || {
                                if let Some(TreeRow::Folder { path, open, .. }) = item.get_untracked() {
                                    set_open(&path, !open);
                                }
                                // A press puts the keyboard on the row, as
                                // an outline's does: the arrows go on from it.
                                row_ref.focus();
                            },
                            actions,
                        )
                        .element_ref(&row_ref)
                    },
                ))
                .child(when(move || !folder.get(), move || row(file, depth, row_ref)))
        },
    )
    .keys(move || keys.get())
    .estimated_item_size(zpx(size::LIST_ROW))
    .viewport(ListViewport::Parent)
    .element_ref(&list_ref);
    view().element_ref(&me).child(list)
}

/// A file's change glyph and tone, of the file a cell shows now.
pub(super) fn glyph_of(file: Memo<Option<FileChange>>) -> (impl Fn() -> Icon, impl Fn() -> AdaptiveColor) {
    let change = move || file.with(|f| f.as_ref().map_or(Change::Modified, |f| f.change));
    (move || change_glyph(change()).0, move || (change_glyph(change()).1)())
}

/// The path of the file a cell shows now.
pub(super) fn path_of(file: Memo<Option<FileChange>>) -> impl Fn() -> SharedString + Copy {
    move || file.with(|f| f.as_ref().map(|f| SharedString::from(f.path.clone())).unwrap_or_default())
}

/// How the commit's body stands in the file view's Commit pane
/// (docs/design/file-history-from-diff.md): the file whose history is open
/// has its row selected, another file moves the file view to it, View all
/// changes is not offered and the body does not rise.
#[derive(Clone, Copy)]
pub(super) struct InFile {
    /// The open file's path.
    pub path: Memo<String>,
    /// The body rises in (a commit other than the one on show).
    pub rise: bool,
}

/// A commit's lines added and removed per file, compared by identity
/// (one map per load).
#[derive(Clone, Default)]
struct Lines(std::sync::Arc<std::collections::HashMap<String, (usize, usize)>>);

impl PartialEq for Lines {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

/// A commit's file: in the Path look (`depth` `None`), or in its tree.
/// `row` is the cell's ref and whether the list it is in is crowded (no twin).
fn commit_file(
    store: Store,
    in_file: Option<InFile>,
    commit: &Commit,
    file: Memo<Option<FileChange>>,
    depth: Option<Memo<usize>>,
    (row_ref, crowd): (ElementRef, Memo<bool>),
    refs: &crate::shell::KeyRefs<String>,
    lines: Memo<Lines>,
) -> View {
    let (id, parent) = (commit.id.clone(), commit.parents.first().cloned());
    let source = computed(move || {
        file.with(|f| f.as_ref().map(|f| DiffSource::Commit { id: id.clone(), parent: parent.clone(), path: Some(f.path.clone()) }))
    });
    let (glyph, tone) = glyph_of(file);
    refs.bound_at(row_ref, move || path_of(file)().to_string());
    let repo = super::flight::repo_id(store);
    let twin: crate::ui::controls::MakeTwin = std::rc::Rc::new(move |name| {
        let repo = repo.clone();
        super::flight::twin(
            store,
            move || source.with(|s| s.as_ref().and_then(|s| super::flight::name_key_of(&repo, s))),
            name,
            false,
            move || crowd.get(),
        )
        .into_element()
    });
    let row = file_row_at(
        move || depth.map(|d| d.get()),
        (glyph, tone),
        path_of(file),
        move || match in_file {
            Some(f) => file.with(|file| file.as_ref().is_some_and(|file| f.path.with(|p| *p == file.path))),
            None => source.with(|s| s.is_some() && store.diff.with(|d| d == s)),
        },
        move || match in_file {
            Some(_) => {
                if let Some(path) = file.with_untracked(|f| f.as_ref().map(|f| f.path.clone())) {
                    store.switch_file(path);
                }
            }
            None => {
                if let Some(source) = source.get_untracked() {
                    store.open_diff(source);
                }
            }
        },
        Vec::new(),
        Some((twin, super::flight::arming(row_ref))),
    )
    // Its lines added and removed, at the row's end.
    .child(file_lines_bound(move || {
        let path = file.with(|f| f.as_ref().map(|f| f.path.clone()))?;
        lines.with(|l| l.0.get(&path).copied())
    }))
    .element_ref(&row_ref)
    // The file's menu: File History, Blame, Open in Editor, Copy Path.
    .on_context_menu(move |e: &ContextMenuEvent| super::file_menu::open(store, &path_of(file)(), e.page_position));
    let me = element_ref();
    view()
        .element_ref(&me)
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                super::file_menu::open_under(store, path_of(file)().to_string(), me);
            }
        })
        .child(row)
}

/// What shows while the commit's details load: bars for the message and
/// three files, after a moment.
pub(super) fn loading() -> impl IntoElement {
    skeleton(
        view()
            .p(zpx(16.0))
            .gap(zpx(12.0))
            .child(view().h(zpx(18.0)).justify_center().child(skeleton_bar(percentage(0.8))))
            .child(loading_rows()),
    )
}

/// The skeleton under the commit's head, which already shows its title: the
/// message's bars and three files'.
fn loading_files() -> impl IntoElement {
    skeleton(view().p(zpx(16.0)).pt(zpx(4.0)).gap(zpx(12.0)).child(loading_rows()))
}

fn loading_rows() -> View {
    view()
        .gap(zpx(12.0))
        .child(skeleton_bar(percentage(1.0)))
        .child(skeleton_bar(percentage(0.6)))
        .child(view().h(zpx(16.0)))
        .children((0..3).map(|_| view().h(zpx(size::LIST_ROW)).justify_center().child(skeleton_bar(percentage(0.5)))))
}

/// A commit's message under its summary (docs/design/markdown-rendering.md
/// §2): nothing when it has none; as written, in Body, unless it reads as
/// Markdown; else the Markdown rendered, with its line breaks kept, and
/// its trailers under it as written.
fn message_body(body: &str) -> AnyElement {
    if body.is_empty() {
        return view().into_element();
    }
    let plain = |t: &str| Type::Body.apply(text(t.to_owned())).selectable(true);
    if !crate::markdown::reads_as_markdown(body) {
        return plain(body).into_element();
    }
    let (prose, trailers) = crate::markdown::split_trailers(body);
    view()
        .gap(zpx(8.0))
        .test_id("commit-message")
        .child(crate::ui::markdown::markdown(prose.to_owned().into(), crate::ui::markdown::Doc::commit()))
        .children((!trailers.is_empty()).then(|| plain(trailers)))
        .into_element()
}

/// A commit's body: message, author, parents, checks and changed files,
/// from `detail` (the history's selected commit's, or the file view's).
pub(super) fn body(store: Store, commit: Commit, detail: Signal<Load<CommitDetail>>, in_file: Option<InFile>) -> impl IntoElement {
    let all = DiffSource::Commit { id: commit.id.clone(), parent: commit.parents.first().cloned(), path: None };
    let message = move || match detail.get() {
        Load::Ready(d) => d.message,
        _ => String::new(),
    };
    let files = computed(move || match detail.get() {
        Load::Ready(d) => d.files,
        _ => Vec::new(),
    });
    let lines = computed(move || match detail.get() {
        Load::Ready(d) => Lines(d.lines),
        _ => Lines::default(),
    });
    // The sum over the files git counted (a binary file has no lines);
    // nothing when none has.
    let total_lines = move || {
        lines.with(|l| {
            (!l.0.is_empty()).then(|| l.0.values().fold((0, 0), |(a, r), &(fa, fr)| (a + fa, r + fr)))
        })
    };
    let all_files = signal(false);
    let ready = move || matches!(detail.get(), Load::Ready(_));
    let failed = move || match detail.get() {
        Load::Failed(e) => Some(e),
        _ => None,
    };
    let summary = commit.summary.clone();
    let row_commit = commit.clone();
    // ↩ in the history: the first file row takes the keyboard (or View all
    // changes, with no files).
    let refs: crate::shell::KeyRefs<String> = crate::shell::KeyRefs::default();
    let view_all = element_ref();
    let asked = stored(untracked(|| store.focus().details.get()));
    let pane = element_ref();
    let stuck = Stuck { pane, inset: size::PANE_HEADER, clear: Default::default() };
    provide_context(stuck.clone());
    {
        let refs = refs.clone();
        effect(move || {
            let n = store.focus().details.get();
            let ready = matches!(detail.get(), Load::Ready(_));
            if !ready || asked.with(|a| *a) == n {
                return;
            }
            asked.replace(n);
            let first = files.with_untracked(|f| f.first().map(|f| f.path.clone()));
            let (refs, stuck) = (refs.clone(), stuck.clone());
            set_timeout(std::time::Duration::ZERO, move || match first.as_ref().and_then(|p| refs.get(p)) {
                Some(row) => {
                    row.focus();
                    // Not left under the stuck CHANGED FILES header.
                    let clear = stuck.clear.borrow().clone();
                    if let (Some(clear), Some(p)) = (clear, &first) {
                        clear(p);
                    }
                }
                None => view_all.focus(),
            });
        });
    }
    // The details of each commit come in rising, head and scroll as one.
    let arrive = motion().entering(motion::rise());
    let rise = in_file.is_none_or(|f| f.rise);
    // One scroll for the message and the files: a long message must not
    // push the files out of reach. The commit's head is above it, outside it.
    #[cfg(debug_assertions)]
    super::scene::perf_files(pane, refs.clone(), store);
    // The scroll's offset, for the rule under the head.
    let offset = animated_value(0.0);
    let title = move || {
        let m = message();
        m.lines().next().map_or_else(|| summary.clone(), str::to_owned)
    };
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .when(rise, |v| v.bind_motion(&arrive))
        .child(commit_head(store, in_file.is_some(), &commit, title, &offset))
        .child(
            scroll().flex_1().element_ref(&pane).scroll_value(&offset).child(
                view()
                    // Room for the dock when it covers the pane.
                    .pb(super::dock::pane_clearance(0.0))
                    .child(when(move || matches!(detail.get(), Load::Loading), loading_files))
                    .child(when(
                        move || failed().is_some(),
                        move || {
                            view()
                                .p(zpx(16.0))
                                .gap(zpx(8.0))
                                .items_start()
                                .child(Type::Meta.apply(text(move || failed().unwrap_or_default())).text_color(move || theme().destructive))
                                .child(button("Try again", Variant::Ghost, Size::Sm, move || match in_file {
                                    Some(_) => store.inspect().detail_retry.update(|n| *n += 1),
                                    None => store.reread(),
                                }))
                        },
                    ))
                    .child(
                        view()
                            .style_when(move || !ready(), Styled::hidden)
                            .child(dynamic(move || {
                                let m = message();
                                let rest = m.split_once('\n').map(|(_, rest)| rest.trim().to_owned()).unwrap_or_default();
                                if rest.is_empty() {
                                    return view().into_element();
                                }
                                untracked(|| view().px(zpx(16.0)).pt(zpx(4.0)).pb(zpx(16.0)).child(message_body(&rest)).into_element())
                            }))
                            .child(commit_checks(store, commit.id.clone()))
                            .child(
                                view()
                                    .child(
                                        pane_header(false)
                                            .sticky()
                                            .top(px(0.0))
                                            .z_index(1)
                                            .bg(move || theme().background)
                                            .test_id("changed-files-header")
                                            .label(move || SharedString::from(format!("Changed files ({})", files.with(Vec::len))))
                                            .gap(zpx(6.0))
                                            .child(Type::Eyebrow.apply(text("CHANGED FILES")))
                                            .child(Type::Meta.apply(text(move || files.with(Vec::len).to_string())).tabular_nums())
                                            // The whole commit's lines added and removed.
                                            .child(view().ml(zpx(6.0)).child(file_lines_bound(total_lines)).test_id("changed-files-lines"))
                                            .child(view().flex_1())
                                            .child(
                                                button("View all changes", Variant::Ghost, Size::Sm, move || store.open_diff(all.clone()))
                                                    .element_ref(&view_all)
                                                    .style_when(move || in_file.is_some(), Styled::hidden),
                                            ),
                                    )
                                    .child(
                                        view()
                                            .pb(zpx(8.0))
                                            .child(dynamic(move || {
                                                let (row_commit, refs) = (row_commit.clone(), refs.clone());
                                                let shown = first_files(files, all_files);
                                                let crowd = computed(move || super::flight::crowded(files.with(Vec::len)));
                                                match store.file_view() {
                                                    FileView::Path => untracked(|| {
                                                        file_list(shown, move |f, at| {
                                                            commit_file(store, in_file, &row_commit, f, None, (at, crowd), &refs, lines)
                                                        })
                                                    })
                                                    .into_element(),
                                                    // A commit's folders open and close for
                                                    // as long as its details show.
                                                    FileView::Tree => untracked(|| {
                                                        let closed = signal(std::collections::HashSet::<String>::new());
                                                        tree_list(
                                                            shown,
                                                            computed(move || closed.get()),
                                                            move |path, open| {
                                                                closed.update(|c| {
                                                                    if open {
                                                                        c.remove(path);
                                                                    } else {
                                                                        c.insert(path.to_owned());
                                                                    }
                                                                });
                                                            },
                                                            |_, _| Vec::new(),
                                                            move |f, depth, at| {
                                                                commit_file(store, in_file, &row_commit, f, Some(depth), (at, crowd), &refs, lines)
                                                            },
                                                            None,
                                                        )
                                                    })
                                                    .into_element(),
                                                }
                                            }))
                                            .child(show_all(files, all_files)),
                                    ),
                            ),
                    ),
            ),
        )
}

/// A commit's head, above its scroll and never in it: the title, the
/// author and the parents, from the [`Commit`] itself, so it shows at once
/// and stays while the details load, fail or scroll. A rule under it shows
/// as the scroll (`offset`) moves, with no engine work per frame.
fn commit_head(store: Store, in_file: bool, commit: &Commit, title: impl Fn() -> String + 'static, offset: &AnimatedValue) -> View {
    let rule = offset.interpolate(&[0.0, 8.0], &[0.0, 1.0]);
    view()
        .test_id("commit-head")
        .flex_shrink_0()
        .pt(zpx(16.0))
        .px(zpx(16.0))
        .pb(zpx(12.0))
        .role(AccessibilityRole::Group)
        .label(format!("Commit {}, by {}", commit.summary, commit.author))
        .child(
            Type::Title
                .apply(text(move || SharedString::from(title())))
                .number_of_lines(3u32)
                .selectable(true)
                .test_id("commit-title"),
        )
        .child(
            view()
                .mt(zpx(12.0))
                .flex_row()
                .items_center()
                .gap(zpx(8.0))
                .child(avatar(&commit.author, &commit.email, 28.0, Tone::Solid))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(Type::Heading.apply(text(commit.author.clone())).truncate())
                        .child(Type::Meta.apply(text(format!("authored {}", format_date_time(commit.time))))),
                ),
        )
        .child(parents(store, in_file, commit))
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .h(t::seam_w)
                .bg(move || theme().border)
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .bind_opacity(&rule)
                .test_id("commit-head-rule"),
        )
}

/// The commit's checks on GitHub (B3), once asked: a CHECKS header with
/// their state together, then a row per check, which opens its page.
/// Nothing while there are none, or GitHub cannot be asked.
fn commit_checks(store: Store, id: String) -> impl IntoElement {
    store.want_checks_of(id.clone());
    let checks = computed(move || store.hubbing().checks_of(&id));
    dynamic(move || match checks.get() {
        Some(c) => untracked(|| checks_list(&c, true)).into_element(),
        None => view().into_element(),
    })
}

/// A header and a row per check, for the details and the PR pane.
pub(super) fn checks_list(c: &crate::github::CommitChecks, sticky: bool) -> View {
    let (status, spoken) = super::github::status_of(c.state);
    view()
        .child(
            pane_header(false)
                .when(sticky, |h| h.sticky().top(px(0.0)).z_index(1).bg(move || theme().background))
                .label(format!("Checks ({}), {spoken}", c.checks.len()))
                .gap(zpx(6.0))
                .child(Type::Eyebrow.apply(text("CHECKS")))
                .child(Type::Meta.apply(text(c.checks.len().to_string())).tabular_nums())
                .child(view().flex_1())
                .child(fact_line(status_glyph(status), status_tone(status), spoken.clone())),
        )
        .child(view().pb(zpx(8.0)).children(c.checks.iter().map(|ch| {
            let (s, _) = super::github::status_of(ch.state);
            check_row(s, &ch.name, ch.state.word(), ch.url.clone())
        })))
}

/// `Parents`, then each parent's short id as a button that selects it.
fn parents(store: Store, in_file: bool, commit: &Commit) -> impl IntoElement {
    let row = view().mt(zpx(8.0)).flex_row().flex_wrap().items_center().gap(zpx(4.0)).child(Type::Meta.apply(text(if commit.parents.is_empty() {
        "Root commit"
    } else {
        "Parents"
    })));
    row.children(commit.parents.iter().map(|p| {
        let short = p[..p.len().min(7)].to_owned();
        let id = p.clone();
        button(short.clone(), Variant::Ghost, Size::Sm, move || {
            if in_file {
                // Leaves the file view for the history, as a blame run does.
                store.select_in_history(id.clone());
            } else {
                store.select_and_reveal(&id);
            }
        })
        .accessibility_label(format!("Select parent {short}"))
        .font_family(move || theme().font_mono.clone().unwrap_or_else(|| "Menlo".into()))
    }))
}

pub fn details() -> impl IntoElement {
    let store = store();
    let commit = store.selected_commit;
    let short = move || commit.with(|c| c.as_ref().map(|c| SharedString::from(c.short_id().to_owned())).unwrap_or_default());
    // Coming in from the changes: a cross-fade.
    let arrive = motion().entering(motion::fade());
    // The keyboard in the details: Escape brings it back to the history.
    let me = element_ref();
    me.on_focus_in(move || {
        store.focus().in_details.replace(true);
    });
    me.on_focus_out(move || {
        store.focus().in_details.replace(false);
    });
    view()
        .element_ref(&me)
        .flex_1()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l(t::seam_w)
        .border_color(t::seam)
        .child(
            pane_header(false)
                .child(icon_button(Icon::Close, "Back to work in progress", move || store.select(None)))
                .child(Type::Heading.apply(text("Commit")).ml(zpx(4.0)))
                .child(view().flex_1())
                .child(Type::Mono.apply(text(short)).selectable(true))
                .child(icon_button(Icon::Copy, "Copy commit sha", move || {
                    if let Some(c) = commit.get_untracked() {
                        drop(set_clipboard_text(c.id));
                    }
                })),
        )
        // The body is made again for each commit: its texts are the commit's.
        .child(dynamic(move || match commit.get() {
            Some(c) => untracked(|| body(store, c, store.detail, None)).into_element(),
            None => view().into_element(),
        }))
}

/// The right pane while the file view is open
/// (docs/design/file-history-from-diff.md, "Commit pane"): the details of
/// the commit selected in FILE HISTORY, for the file view's file: its
/// header without a ×, its body with the open file's row selected and no
/// View all changes. The work in progress shows how the file is changed
/// and Open in Changes. The history's selection is never changed here.
pub fn commit_pane() -> impl IntoElement {
    let store = store();
    let inspect = store.inspect();
    let wip = computed(move || inspect.at.with(|a| a.as_deref() == Some(crate::find::WORK_TREE)));
    let commit_id = computed(move || inspect.commit().map(|c| c.id));
    let short = move || SharedString::from(commit_id.with(|id| id.as_ref().map(|id| id[..id.len().min(7)].to_owned()).unwrap_or_default()));
    let open_path = computed(move || inspect.open.with(|o| o.as_ref().map(|o| o.path.clone()).unwrap_or_default()));
    // The first body is the one the history's details show: no rise.
    let first = stored(true);
    let arrive = motion().entering(motion::fade());
    view()
        .flex_1()
        .bind_motion(&arrive)
        .bg(move || theme().background)
        .border_l(t::seam_w)
        .border_color(t::seam)
        .role(AccessibilityRole::Group)
        .label(move || SharedString::from(if wip.get() { "Work in progress".to_owned() } else { format!("Commit {}", short()) }))
        .child(
            pane_header(false)
                .child(Type::Heading.apply(text(move || if wip.get() { "Work in progress" } else { "Commit" })))
                .child(view().flex_1())
                .child(
                    Type::Mono
                        .apply(text(short))
                        .selectable(true)
                        .style_when(move || wip.get() || commit_id.with(Option::is_none), Styled::hidden),
                )
                .child(
                    icon_button(Icon::Copy, "Copy commit sha", move || {
                        if let Some(id) = commit_id.get_untracked() {
                            drop(set_clipboard_text(id));
                        }
                    })
                    .style_when(move || wip.get() || commit_id.with(Option::is_none), Styled::hidden),
                ),
        )
        // Made again for each commit: its texts are the commit's.
        .child(dynamic(move || {
            let (wip, id) = (wip.get(), commit_id.get());
            untracked(|| {
                if wip {
                    first.replace(false);
                    return wip_body(store, open_path).into_element();
                }
                match inspect.commit() {
                    Some(c) => {
                        let same = store.selected_commit.with_untracked(|s| s.as_ref().is_some_and(|s| Some(&s.id) == id.as_ref()));
                        let quiet = first.replace(false) && same;
                        let pane = body(store, c, inspect.detail, Some(InFile { path: open_path, rise: !quiet }));
                        pane.into_element()
                    }
                    None => view().into_element(),
                }
            })
        }))
}

/// The work in progress's body: that it is not committed, how the file
/// is changed, and the way to Changes.
fn wip_body(store: Store, path: Memo<String>) -> impl IntoElement {
    let line = move || {
        let p = path.get();
        store.snapshot.with(|s| crate::find::wip_line(&s.staged, &s.unstaged, &p)).unwrap_or_default()
    };
    let name = move || path.with(|p| p.rsplit('/').next().unwrap_or_default().to_owned());
    let arrive = motion().entering(motion::fade());
    view()
        .p(zpx(16.0))
        .bind_motion(&arrive)
        .child(Type::Title.apply(text("Not committed yet")))
        .child(Type::Meta.apply(text(move || SharedString::from(line()))).mt(zpx(4.0)))
        .child(
            view().mt(zpx(12.0)).flex_row().child(
                button("Open in Changes", Variant::Ghost, Size::Sm, move || store.open_in_changes())
                    .accessibility_label(move || Some(SharedString::from(format!("Open {} in Changes", name())))),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::{after_leaving, step};

    #[test]
    fn the_arrows_stop_at_a_lists_ends() {
        assert_eq!(step(None, 1, 4), 0, "from none, the first");
        assert_eq!(step(Some(1), 1, 4), 2);
        assert_eq!(step(Some(3), 1, 4), 3, "held at the last");
        assert_eq!(step(Some(0), -1, 4), 0, "held at the first");
        assert_eq!(step(Some(2), -1, 4), 1);
    }

    #[test]
    fn a_left_row_hands_the_keyboard_on() {
        assert_eq!(after_leaving(1, 4), Some(1), "the row now at its place");
        assert_eq!(after_leaving(4, 4), Some(3), "else the last");
        assert_eq!(after_leaving(0, 0), None, "else the header");
    }
}
