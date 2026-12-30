//! The left pane: branches, remotes, tags, worktrees and stashes, under a
//! filter. A ref selects its commit in the history.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::actions::CommitAction;
use crate::git::Ref;
use crate::keymap::CommandId;
use crate::shell::KeyRefs;
use crate::shell::github;
use crate::store::{Load, Pin, RowFocus, Shared, SidebarTab, Store, store};
use crate::ref_tree::{RefRow, RefTree};
use crate::ui::controls::{
    HeaderTabs, RowMeta, SidebarFolder, SidebarTabSpec, TabInto, TreeLeaf, empty_row, ever_open, glide, keep_place_on_zoom, sidebar_field,
    sidebar_folder_row_bound, sidebar_leaf_bound, sidebar_row_meta, sidebar_tabs, skeleton, skeleton_bar, sticky_section_list,
    with_double_click, with_hint_bound,
};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, motion, size, typography::Type};
use crate::workspace::workspace;

/// The rows of a list by key (a branch's name, a stash's id), so the
/// focus can be put on one after an operation (`Focusing::row`). Each
/// row adds its ref as it is made and takes it out as it goes; a key's
/// newer row (a branch checked out makes its row again) is not taken out
/// by the older one going.
#[derive(Clone, Default)]
struct RowRefs(Rc<RefCell<Rows>>);

/// [`RowRefs`]' rows: the count of refs made, and each key's newest ref
/// with its number.
type Rows = (u64, HashMap<String, (u64, ElementRef)>);

impl RowRefs {
    /// A ref for the row of `key`, made under the row's owner.
    fn row(&self, key: String) -> ElementRef {
        let at = element_ref();
        let made = {
            let mut refs = self.0.borrow_mut();
            refs.0 += 1;
            let made = refs.0;
            refs.1.insert(key.clone(), (made, at));
            made
        };
        let refs = self.clone();
        cleanup(move || {
            let mut refs = refs.0.borrow_mut();
            if refs.1.get(&key).is_some_and(|(m, _)| *m == made) {
                refs.1.remove(&key);
            }
        });
        at
    }

    /// Focuses the row of `key`, else runs `fallback` (the Stashes tab).
    fn focus(&self, key: Option<&str>, fallback: impl FnOnce()) {
        match key.and_then(|k| self.0.borrow().1.get(k).map(|(_, r)| *r)) {
            Some(row) => row.focus(),
            None => fallback(),
        }
    }
}

/// Two skeleton rows, for a section before the first read.
pub(super) fn skeleton_list() -> impl IntoElement {
    skeleton(view().children([0.6, 0.42].map(|w| {
        view()
            .flex_row()
            .items_center()
            .gap(zpx(8.0))
            .h(zpx(size::LIST_ROW))
            .px(zpx(12.0))
            .child(view().size(zpx(size::GLYPH_SM)).rounded_full().bg(t::skeleton))
            .child(skeleton_bar(percentage(w)))
    })))
}

/// Shows `list` once the repository has been read; skeletons before.
fn loaded(store: Store, list: impl IntoElement + 'static) -> impl IntoElement {
    view()
        .child(view().style_when(move || !store.loaded.get(), Styled::hidden).child(list))
        .child(when(move || !store.loaded.get() && !store.quiet().get(), skeleton_list))
}

/// Checks out a remote branch `name` (at `target`): if a local branch with
/// the same short name already exists, checks out that local branch; otherwise
/// creates a tracking branch via `CheckoutTracking`.
pub(super) fn checkout_remote(store: Store, target: String, name: String) {
    if store.busy.get_untracked() {
        return;
    }
    let short = name.split_once('/').map_or(name.as_str(), |(_, n)| n).to_owned();
    let local_exists = store.snapshot.with_untracked(|s| s.local.iter().any(|r| r.name == short));
    let is_head = store.snapshot.with_untracked(|s| s.head.as_deref() == Some(short.as_str()));
    if local_exists && is_head {
        return;
    }
    if local_exists {
        super::commit_menu::checkout(store, target, short.clone(), CommitAction::CheckoutBranch(short));
    } else {
        super::commit_menu::checkout(store, target, name.clone(), CommitAction::CheckoutTracking(name));
    }
}

/// The rows a list shows now: its tree's rows, their keys (a ref's name, a
/// folder's path) and, for each, the ref it is (its place in the list's
/// refs; `NO_REF` for a folder).
#[derive(Clone, Default, PartialEq)]
struct Shown {
    rows: Vec<RefRow>,
    keys: Vec<String>,
    at: Vec<usize>,
    /// The first row is the pinned (checked-out) branch.
    pinned: bool,
}

const NO_REF: usize = usize::MAX;

/// The rows of `names` as `tree`'s list shows them: the folders the user
/// opened or closed, else (a query opens them all) their defaults. `head`
/// is the checked-out branch's name and `upstream` its upstream's: the
/// default open folders are on their paths.
fn tree_rows(store: Store, tree: RefTree, names: &[&str], pinned: Option<usize>, head: Option<&str>, upstream: Option<&str>) -> Vec<RefRow> {
    let sidebar = store.sidebar();
    let queried = match tree {
        RefTree::Worktrees => sidebar.worktree_filter.with(|q| !q.is_empty()),
        _ => store.filter.with(|q| !q.is_empty()),
    };
    // Only this list's folders, and only the set the query state uses: a
    // press in another list, or a close for a query not in, runs nothing.
    if queried {
        return sidebar.query_closed(tree).with(|closed| crate::ref_tree::ref_rows(names, pinned, |path, _| !closed.contains(path)));
    }
    sidebar.folders(tree).with(|folders| {
        crate::ref_tree::ref_rows(names, pinned, |path, depth| {
            if let Some(&open) = folders.get(path) {
                return open;
            }
            match tree {
                RefTree::Local | RefTree::Worktrees => crate::ref_tree::on_path(path, head),
                RefTree::Remote => depth == 0 || crate::ref_tree::on_path(path, upstream),
                RefTree::Tags => false,
            }
        })
    })
}

/// One kind of ref and the filter on it (docs/design/perf-pass.md, P2): the
/// names folded to lower case once per change of the refs, the indices of
/// the refs that pass the filter, worked out once per keystroke, and the
/// tree of those (docs/design/sidebar-tree-and-accent-selection.md): one
/// memo per change of the refs, the query, the open folders or HEAD, made
/// only once the section has been open. The list and the section's height
/// both read it.
#[derive(Clone, Copy)]
struct Listing {
    refs: Memo<Shared<Vec<Ref>>>,
    shown: Memo<Shown>,
    /// The shown rows' keys, in order: the list's keys.
    keys: Memo<Vec<String>>,
}

impl Listing {
    /// The refs of `refs` that contain the filter (case-insensitive, on the
    /// whole name), as a tree; `head_first` pins the checked-out branch
    /// first, outside the tree. `made`: the section's list has been made.
    fn new(store: Store, tree: RefTree, refs: Memo<Shared<Vec<Ref>>>, head_first: bool, made: Signal<bool>) -> Self {
        let lower = computed(move || refs.with(|r| Shared::new(r.iter().map(|r| r.name.to_lowercase()).collect::<Vec<_>>())));
        let at = computed(move || {
            if !made.get() {
                return Vec::new();
            }
            let filter = store.filter.get().to_lowercase();
            let mut at: Vec<usize> = lower
                .with(|names| names.iter().enumerate().filter(|(_, n)| filter.is_empty() || n.contains(&filter)).map(|(i, _)| i).collect());
            if head_first {
                refs.with(|r| at.sort_by_key(|&i| !r[i].is_head));
            }
            at
        });
        let shown = computed(move || {
            refs.with(|r| {
                at.with(|at| {
                    let names: Vec<&str> = at.iter().map(|&i| r[i].name.as_str()).collect();
                    let pinned = (head_first && at.first().is_some_and(|&i| r[i].is_head)).then_some(0);
                    let upstream = (tree == RefTree::Remote)
                        .then(|| store.narrow().local.with(|l| l.iter().find(|r| r.is_head).and_then(|r| r.upstream.clone())))
                        .flatten();
                    let head = pinned.map(|p| names[p]);
                    let rows = tree_rows(store, tree, &names, pinned, head, upstream.as_deref());
                    let keys = rows.iter().map(|r| r.key(&names)).collect();
                    let idx = rows.iter().map(|r| if let RefRow::Ref { at: a, .. } = r { at[*a] } else { NO_REF }).collect();
                    Shown { rows, keys, at: idx, pinned: pinned.is_some() }
                })
            })
        });
        let keys = computed(move || shown.with(|s| s.keys.clone()));
        Self { refs, shown, keys }
    }

    fn len(self) -> usize {
        self.shown.with(|s| s.rows.len())
    }

    /// The section's body height before the rows are in their places: two
    /// skeleton rows until the first read, then a row per shown row (one
    /// for the empty row).
    fn body_h(self, store: Store) -> f32 {
        if !store.loaded.get() {
            return 2.0 * size::LIST_ROW;
        }
        (self.len().max(1) as f32) * size::LIST_ROW
    }

    /// The row the cell at `at` shows now.
    fn row(self, at: Position) -> Memo<Option<RefRow>> {
        computed(move || self.shown.with(|s| s.rows.get(at.index()).cloned()))
    }

    /// The ref the cell at `at` shows now (none for a folder).
    fn item(self, at: Position) -> Memo<Option<Ref>> {
        computed(move || {
            let i = self.shown.with(|s| s.at.get(at.index()).copied().filter(|&i| i != NO_REF))?;
            self.refs.with(|r| r.get(i).cloned())
        })
    }

    /// Whether the first row is the pinned branch.
    fn pinned(self) -> Memo<bool> {
        computed(move || self.shown.with(|s| s.pinned))
    }
}

/// What a leaf's cell makes its row from: its place in the list, the ref it
/// shows, and where the row stands in the tree (depth, the byte of the
/// ref's name where its row starts).
#[derive(Clone, Copy)]
struct Leaf {
    at: Position,
    item: Memo<Option<Ref>>,
    place: Memo<(usize, usize)>,
}

impl Leaf {
    fn tree(self) -> TreeLeaf {
        let (a, b) = (self.place, self.place);
        TreeLeaf { depth: Box::new(move || a.get().0), from: Box::new(move || b.get().1) }
    }
}

/// The part of a section's list that makes its rows: the cells' own scroll
/// (a `list`, only the rows near its viewport are made), the
/// skeleton before the first read, the empty row when nothing passes.
/// `leaf` makes a ref's row; the folders' are made here. The keyboard:
/// ↑ ↓ ← → on a row (`tree_keys`).
#[allow(clippy::too_many_arguments)]
fn virtual_refs(
    store: Store,
    listing: Listing,
    (tree, noun): (RefTree, (&'static str, &'static str)),
    walk: &Walk,
    none: &'static str,
    id: &'static str,
    sticky_first: Option<Memo<bool>>,
    leaf: impl Fn(Leaf) -> View + 'static,
) -> AnyElement {
    let list_ref = walk.list;
    let leaf: Rc<dyn Fn(Leaf) -> View> = Rc::new(leaf);
    let me = element_ref();
    {
        let w = walk.clone();
        tree_keys(store, tree, listing.shown, listing.keys, walk.cursor, me, move |i| w.go(i));
    }
    let make = {
        let walk = walk.clone();
        move |sticky: bool| {
            let (walk, leaf) = (walk.clone(), leaf.clone());
            let list = nsh_core::element::list(move || listing.len(), move |at| {
                let (walk, leaf) = (walk.clone(), leaf.clone());
                let row = listing.row(at);
                let folder = computed(move || row.with(|r| matches!(r, Some(RefRow::Folder { .. }))));
                let place = computed(move || {
                    row.with(|r| match r {
                        Some(RefRow::Ref { depth, shown_from, .. }) => (*depth, *shown_from),
                        _ => (0, 0),
                    })
                });
                let item = listing.item(at);
                let pinned = listing.pinned();
                let w = walk.clone();
                // A recycled cell can show a folder's row, then a ref's: one
                // switch, and no view of the cell's own around the row.
                when(move || folder.get(), move || folder_cell(store, tree, noun, &w, at, row)).otherwise(move || {
                    leaf(Leaf { at, item, place })
                        // The pinned branch's row stays at the top of its
                        // section as it scrolls, on the sidebar's own fill so
                        // the rows beneath pass under it.
                        .style_when(move || at.index() == 0 && pinned.get(), |s| s.bg(move || theme().sidebar))
                })
            })
            .keys(move || listing.keys.get())
            .estimated_item_size(zpx(size::LIST_ROW))
            .content_padding_bottom(zpx(4.0))
            .element_ref(&list_ref)
            .test_id(id)
            .on_scroll(keep_place_on_zoom(list_ref))
            .flex_1()
            .min_h(px(0.0))
            .style_when(move || !store.loaded.get() || listing.len() == 0, Styled::hidden);
            // The checked-out branch's row stays at the top as the list scrolls.
            if sticky { list.sticky_header_indices([0]) } else { list }
        }
    };
    let list = match sticky_first {
        Some(first) => when(move || first.get(), {
            let make = make.clone();
            move || make(true)
        })
        .otherwise(move || make(false))
        .into_element(),
        None => make(false).into_element(),
    };
    view()
        .w(percentage(1.0))
        .h(percentage(1.0))
        .min_h(px(0.0))
        .element_ref(&me)
        .role(AccessibilityRole::Tree)
        .label(match tree {
            RefTree::Local => "Local branches",
            RefTree::Remote => "Remote branches",
            RefTree::Tags => "Tags",
            RefTree::Worktrees => "Worktrees",
        })
        .child(list)
        .child(when(move || !store.loaded.get() && !store.quiet().get(), skeleton_list))
        .child(when(
            move || store.loaded.get() && listing.len() == 0,
            move || {
                // A query that passes none of a list that has rows says so.
                empty_row(move || SharedString::from(if listing.refs.with(|r| r.is_empty()) { none } else { "No matches" }))
            },
        ))
        .into_element()
}

/// A folder's row in a list's cell: a press (or Return) opens or closes it,
/// and the keyboard goes on it. It has no menu, and walks Tab as a ref's
/// row does.
fn folder_cell(store: Store, tree: RefTree, noun: (&'static str, &'static str), walk: &Walk, at: Position, row: Memo<Option<RefRow>>) -> AnyElement {
    let key = move || {
        row.with(|r| match r {
            Some(RefRow::Folder { path, .. }) => path.clone(),
            _ => String::new(),
        })
    };
    let row_ref = element_ref();
    walk.bind(row_ref, key);
    let shown = move || match row.get() {
        Some(RefRow::Folder { name, depth, count, open, .. }) => SidebarFolder { name: SharedString::from(name), depth, count, open, noun },
        _ => SidebarFolder::default(),
    };
    let button = sidebar_folder_row_bound(shown, move || {
        if let Some(RefRow::Folder { path, open, .. }) = row.get_untracked() {
            store.set_folder(tree, &path, !open);
        }
        // The arrows go on from the row pressed.
        row_ref.focus();
    })
    .element_ref(&row_ref);
    with_menu(button, |_| {}, || {}, Some((walk.clone(), at))).into_element()
}

/// The keys of a tree's rows while one of them (inside `me`) has the
/// keyboard: ↑ / ↓ move to the previous or next row and stop at the first
/// and last; → opens a closed folder, or goes to an open one's first
/// child; ← closes an open folder, or goes to the row's folder
/// (docs/design/sidebar-tree-and-accent-selection.md, 6.1). `focus` gives
/// row `i` the keyboard. The changes tree's keys (`details::tree_list`).
fn tree_keys(
    store: Store,
    tree: RefTree,
    shown: Memo<Shown>,
    keys: Memo<Vec<String>>,
    cursor: Stored<Option<String>>,
    me: ElementRef,
    focus: impl Fn(usize) + Clone + 'static,
) {
    let focused = signal(false);
    me.on_focus_in(move || focused.set(true));
    me.on_focus_out(move || focused.set(false));
    effect(move || {
        if !focused.get() {
            return;
        }
        super::details::hold_keyboard();
        let at = move || super::details::at_key(keys, cursor);
        super::details::step_keys(keys, at, focus.clone());
        let keys_of = KeyOptions { for_focus: true, repeat: true, ..KeyOptions::default() };
        let into = focus.clone();
        on_key_with("right", keys_of, move |_| {
            let Some(i) = at() else { return };
            shown.with_untracked(|s| match s.rows.get(i) {
                Some(RefRow::Folder { path, open: false, .. }) => {
                    glide(motion::BASE);
                    store.set_folder(tree, path, true);
                }
                Some(RefRow::Folder { depth, open: true, .. }) if s.rows.get(i + 1).is_some_and(|n| n.depth() > *depth) => into(i + 1),
                _ => {}
            });
        });
        let focus = focus.clone();
        on_key_with("left", keys_of, move |_| {
            let Some(i) = at() else { return };
            let up = shown.with_untracked(|s| match s.rows.get(i) {
                Some(RefRow::Folder { path, open: true, .. }) => {
                    glide(motion::BASE);
                    store.set_folder(tree, path, false);
                    None
                }
                _ => crate::ref_tree::parent(&s.rows, i),
            });
            if let Some(up) = up {
                focus(up);
            }
        });
    });
}

thread_local! {
    /// The newest focus move asked of a list that had to scroll first. A wait
    /// for a cell ends when it is not the newest, and when its section's header
    /// (where the keyboard waits) loses the keyboard: a click, the filter, Tab
    /// out, another section (docs/design/perf-pass.md, section 7).
    static FOCUS_ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The most hops (a frame each) a wait for a cell makes before it gives up
/// and leaves the keyboard on the header.
const MAX_HOPS: u32 = 120;

/// Waits for the cell of `key` to have its row, then focuses it: one hop
/// after the app's answer (where the scroll's cells are made), and, while
/// the cell is not there, again a frame later, for as long as the key is
/// on the list, the section is open and the keyboard is still on the
/// header the wait put it on. Stops at `MAX_HOPS`, or when a newer move
/// was asked (`asked`), or the owner went.
fn focus_when_made(walk: Walk, key: String, asked: u64, hops: u32) {
    after_answer(move || {
        if FOCUS_ASKED.with(std::cell::Cell::get) != asked || !walk.open.get_untracked() {
            return;
        }
        if let Some(row) = walk.refs.get(&key) {
            walk.waiting.set(0);
            row.focus();
        } else if hops >= MAX_HOPS {
            // The keyboard is on the header already.
        } else if walk.keys.with_untracked(|k| k.contains(&key)) {
            set_timeout(std::time::Duration::from_millis(16), move || focus_when_made(walk, key, asked, hops + 1));
        }
    });
}

/// The keyboard within a virtualized list (docs/design/perf-pass.md, section
/// 7): Tab and Shift+Tab walk the rows in order, made or not, as they do a
/// list whose every row is made, and leave the list at its ends as before.
#[derive(Clone)]
struct Walk {
    keys: Memo<Vec<String>>,
    refs: KeyRefs<String>,
    list: ElementRef,
    header: ElementRef,
    /// Whether the section is unfolded (its list has a viewport).
    open: Signal<bool>,
    /// The wait (its `FOCUS_ASKED` number) that put the keyboard on this
    /// section's header, 0 for none. Only that header losing the keyboard
    /// ends a wait: the header the keyboard came from losing it (Shift+Tab
    /// from the REMOTE header into LOCAL's last row) does not.
    waiting: Rc<std::cell::Cell<u64>>,
    /// The key of the row with the keyboard now (the arrows go on from it).
    cursor: Stored<Option<String>>,
}

/// Keeps `row` as the element of `key()` among `refs`, and notes in
/// `cursor` the row that takes the keyboard.
fn bind_row(refs: &KeyRefs<String>, cursor: Stored<Option<String>>, row: ElementRef, key: impl Fn() -> String + Clone + 'static) {
    refs.bound_at(row, key.clone());
    row.on_focus_in(move || {
        cursor.replace(Some(untracked(&key)));
    });
}

impl Walk {
    /// A walk whose header losing the keyboard, while a wait put it there,
    /// ends that wait.
    fn new(keys: Memo<Vec<String>>, refs: KeyRefs<String>, list: ElementRef, header: ElementRef, open: Signal<bool>) -> Self {
        let waiting = Rc::new(std::cell::Cell::new(0));
        let mine = waiting.clone();
        header.on_focus_out(move || {
            let w = mine.replace(0);
            FOCUS_ASKED.with(|n| {
                if w != 0 && n.get() == w {
                    n.set(w + 1);
                }
            });
        });
        Walk { keys, refs, list, header, open, waiting, cursor: stored(None) }
    }

    /// Binds a row's element to its key (a ref's name, a folder's path).
    fn bind(&self, row: ElementRef, key: impl Fn() -> String + Clone + 'static) {
        bind_row(&self.refs, self.cursor, row, key);
    }

    fn go(&self, i: usize) {
        let key = self.keys.with_untracked(|k| k.get(i).cloned());
        self.focus_key(key.as_deref());
    }

    /// Gives the row of `key` the keyboard: at once when it is made. Else
    /// the keyboard waits on the section's header (a stable element: the
    /// scroll may take the focused row's cell away) while the list scrolls
    /// to the row, and goes to it once the cell has its row, unless the
    /// keyboard was moved off the header meanwhile. A key not on the list
    /// gets the header.
    fn focus_key(&self, key: Option<&str>) {
        let asked = FOCUS_ASKED.with(|n| {
            n.set(n.get() + 1);
            n.get()
        });
        let Some(key) = key else { return self.header.focus() };
        if let Some(row) = self.refs.get(&key.to_owned()) {
            return row.focus();
        }
        let Some(i) = self.keys.with_untracked(|k| k.iter().position(|k| k == key)) else { return self.header.focus() };
        self.waiting.set(asked);
        self.header.focus();
        self.list.scroll_to_index(i as u32, percentage(0.5), px(0.0), false);
        focus_when_made(self.clone(), key.to_owned(), asked, 0);
    }

    fn len(&self) -> usize {
        self.keys.with(|v| v.len())
    }

    /// The headers' side of it: whether the list has rows to go into, and
    /// going to its first or last.
    fn tabs_into(&self, open: Signal<bool>, last: bool) -> TabInto {
        let (me, go) = (self.clone(), self.clone());
        (
            Rc::new(move || open.get() && me.len() > 0),
            Rc::new(move || {
                let n = go.keys.with_untracked(Vec::len);
                if n > 0 {
                    go.go(if last { n - 1 } else { 0 });
                }
            }),
        )
    }
}

/// A row with its menu: a right-click, or ⌃↩ on the focused row, opens
/// it (`open`, at the row's leading bottom corner for the key); ⌘⌫ asks to
/// remove it (`remove`). The keys are heard on a wrapper that adds nothing
/// to the row's frame. In a virtualized list (`walk`, with the cell's
/// position) Tab and Shift+Tab go to the next or previous row.
fn with_menu(
    row: View,
    open: impl Fn(Point<Points>) + Clone + 'static,
    remove: impl Fn() + 'static,
    walk: Option<(Walk, Position)>,
) -> View {
    let at = element_ref();
    let on_key = open.clone();
    let heard = walk.clone();
    let captured = walk;
    let wrapper = view()
        .element_ref(&at)
        .on_key_down(move |e: &KeyEvent| {
            let m = e.modifiers;
            if e.key == "Enter" && m.ctrl && !m.cmd && !m.alt && !m.shift {
                let open = on_key.clone();
                spawn(async move {
                    if let Some(place) = at.measure().await {
                        open(Point::new(place.page.x, place.page.y + place.frame.size.height));
                    }
                });
            } else if e.key == "Backspace" && m.cmd && !m.ctrl && !m.alt && !m.shift {
                remove();
            } else if e.key == "Tab"
                && !m.cmd
                && !m.ctrl
                && !m.alt
                && let Some((walk, pos)) = &heard
            {
                let (i, n) = (pos.index(), walk.keys.with_untracked(Vec::len));
                if m.shift && i > 0 {
                    walk.go(i - 1);
                } else if !m.shift && i + 1 < n {
                    walk.go(i + 1);
                }
            }
        })
        .capture_keys(move || {
            let mut keys = Vec::new();
            if let Some((walk, pos)) = &captured {
                let (i, n) = (pos.index(), walk.len());
                if i + 1 < n {
                    keys.extend(nsh_core::keymap::Keystroke::parse_with("tab", false));
                }
                if i > 0 {
                    keys.extend(nsh_core::keymap::Keystroke::parse_with("shift+tab", false));
                }
            }
            KeyCapture::keys(keys)
        });
    wrapper.child(row.on_context_menu(move |e: &ContextMenuEvent| open(e.page_position)))
}

/// REMOTE's and TAGS' list: each ref with its glyph, in a tree by the `/`
/// in its name. A press selects the commit a ref points at and scrolls the
/// history to it. REMOTE rows have a menu (`menu`): Merge into HEAD's
/// branch (A8), and double-click checks them out. TAGS rows (`tags`) have
/// the tag menu (⌃↩, right-click) and ⌘⌫ deletes (docs/design/tag-menu.md);
/// after a delete the keyboard goes to the row now in its place.
#[allow(clippy::too_many_arguments)]
fn ref_rows(
    store: Store,
    listing: Listing,
    glyph: Icon,
    none: &'static str,
    id: &'static str,
    (menu, tags): (bool, bool),
    (header, open): (ElementRef, Signal<bool>),
) -> (impl Fn() -> AnyElement + 'static, Walk) {
    let list_ref = element_ref();
    let walk = Walk::new(listing.keys, KeyRefs::default(), list_ref, header, open);
    if tags {
        // Only TAGS records here: LOCAL records its own keys (it owns
        // `shown_local`), and REMOTE writing there would clobber them.
        effect(move || store.note_shown_keys(true, listing.keys.get()));
        effect({
            let walk = walk.clone();
            move || {
                let Some(RowFocus::TagAfter { keys, name }) = store.focus().row.get() else { return };
                let walk = walk.clone();
                after_answer(move || {
                    let key = listing.keys.with_untracked(|k| crate::ref_tree::key_after(&keys, &name, k));
                    walk.focus_key(key.as_deref());
                });
            }
        });
    }
    let (tree, noun) = if tags { (RefTree::Tags, ("tag", "tags")) } else { (RefTree::Remote, ("branch", "branches")) };
    let w = walk.clone();
    let make = move || {
        let w = w.clone();
        let walk = w.clone();
        virtual_refs(store, listing, (tree, noun), &walk, none, id, None, move |leaf| {
            let (at, item) = (leaf.at, leaf.item);
            let name = move || item.with(|r| r.as_ref().map(|r| SharedString::from(r.name.clone())).unwrap_or_default());
            let target = move || item.with_untracked(|r| r.as_ref().map(|r| r.target.clone()).unwrap_or_default());
            let on_press = with_double_click(
                // A remote branch's line leads the graph (a tag is not a line:
                // its commit is shown on whatever line holds it).
                move || store.select_branch((!tags).then(|| Pin::Remote(name().to_string())), &target()),
                move || {
                    if menu {
                        checkout_remote(store, target(), name().to_string());
                    }
                },
            );
            let selected =
                move || item.with(|r| r.as_ref().is_some_and(|r| store.selected.with(|s| s.as_deref() == Some(r.target.as_str()))));
            let row_ref = element_ref();
            w.bind(row_ref, move || name().to_string());
            let row = sidebar_leaf_bound(
                glyph,
                name,
                move || item.with(|r| r.as_ref().is_some_and(|r| r.is_head)),
                None,
                selected,
                on_press,
                leaf.tree(),
            )
            .element_ref(&row_ref);
            if menu {
                with_menu(row, move |at| super::branch_menu::open_remote(store, name().as_str(), at, None), || {}, Some((w.clone(), at)))
            } else if tags {
                with_menu(
                    row.label(move || SharedString::from(format!("{}, tag", name()))),
                    move |at| super::tag_menu::open(store, name().as_str(), at, None),
                    move || super::tag_menu::delete_named(store, name().to_string()),
                    Some((w.clone(), at)),
                )
            } else {
                // The wrapper only walks the keys here.
                with_menu(row, |_| {}, || {}, Some((w.clone(), at)))
            }
        })
    };
    (make, walk)
}

/// Opens the folders `name` lies in, so the keyboard can go to its row.
fn reveal(store: Store, tree: RefTree, name: &str) {
    for (i, _) in name.match_indices('/') {
        store.set_folder(tree, &name[..=i], true);
    }
}

/// LOCAL: each branch with how far it is from its upstream (`↑2 ↓5`) in
/// its lane, and its menu (docs/design/everyday-git-1.md, A7), in a tree by
/// the `/` in its name. The checked-out branch is first, and stays at the
/// top as the list scrolls.
fn local_rows(store: Store, listing: Listing, header: ElementRef, open: Signal<bool>) -> (impl Fn() -> AnyElement + 'static, Walk) {
    let list_ref = element_ref();
    let walk = Walk::new(listing.keys, KeyRefs::default(), list_ref, header, open);
    effect(move || store.note_shown_keys(false, listing.keys.get()));
    // After a Rename, the row under its new name (its folders opened); after
    // a Delete, the row now in its place on the list (the next), else the
    // last, else the header. Once the rows the read changed are rendered,
    // and scrolled to if they are not in view.
    effect({
        let walk = walk.clone();
        move || {
            let Some(focus) = store.focus().row.get() else { return };
            if let RowFocus::Local(name) = &focus {
                reveal(store, RefTree::Local, name);
            }
            let walk = walk.clone();
            after_answer(move || {
                let key = match focus {
                    RowFocus::Local(name) => Some(name),
                    RowFocus::LocalAfter { keys, name } => listing.keys.with_untracked(|k| crate::ref_tree::key_after(&keys, &name, k)),
                    RowFocus::Stash(_) | RowFocus::TagAfter { .. } => return,
                };
                walk.focus_key(key.as_deref());
            });
        }
    });
    let w = walk.clone();
    let head_shown = listing.pinned();
    let make = move || {
        let w = w.clone();
        let walk = w.clone();
        virtual_refs(store, listing, (RefTree::Local, ("branch", "branches")), &walk, "No branches", "local-list", Some(head_shown), move |leaf| {
            let (at, item) = (leaf.at, leaf.item);
            let name = move || item.with(|r| r.as_ref().map(|r| SharedString::from(r.name.clone())).unwrap_or_default());
            let is_head = move || item.with(|r| r.as_ref().is_some_and(|r| r.is_head));
            let meta = move || {
                let (shown, spoken) = item.with(|r| r.as_ref().map(|r| r.track.lane()).unwrap_or_default());
                RowMeta { shown: shown.into(), spoken: spoken.into() }
            };
            let selected =
                move || item.with(|r| r.as_ref().is_some_and(|r| store.selected.with(|s| s.as_deref() == Some(r.target.as_str()))));
            let on_press = with_double_click(
                move || {
                    if let Some(r) = item.with_untracked(Clone::clone) {
                        // HEAD's own branch is pinned too: it leads already (the
                        // lead is the same, nothing is laid out again), and a
                        // checkout whose read has not landed yet, so `is_head`
                        // is stale, keeps the branch the user chose
                        // (specs/BranchLeadPinCode.tla, `Press`).
                        store.select_branch(Some(Pin::Local(r.name)), &r.target);
                    }
                },
                move || {
                    let Some(r) = item.with_untracked(Clone::clone) else { return };
                    if !r.is_head && !store.busy.get_untracked() {
                        super::commit_menu::checkout(store, r.target, r.name.clone(), CommitAction::CheckoutBranch(r.name));
                    }
                },
            );
            let row_ref = element_ref();
            w.bind(row_ref, move || name().to_string());
            let row = sidebar_leaf_bound(Icon::Branch, name, is_head, Some(Box::new(meta)), selected, on_press, leaf.tree())
                .element_ref(&row_ref);
            with_menu(
                row,
                move |at| super::branch_menu::open(store, name().as_str(), at, None),
                move || super::branch_menu::confirm_delete(store, name().to_string()),
                Some((w.clone(), at)),
            )
        })
    };
    (make, walk)
}

/// The checked-out branch's or this window's worktree's row (first in its
/// list) stays at the top of its section as the section scrolls, on the
/// sidebar's own fill so the rows beneath pass under it.
fn pinned(current: bool, row: View) -> View {
    if current { row.sticky().top(px(0.0)).z_index(1).bg(move || theme().sidebar) } else { row }
}

/// A signal that turns true the first time `tab` is shown, and stays: the
/// tab's panel is made then and kept (hidden while another tab shows).
fn ever_shown(store: Store, tab: SidebarTab) -> Signal<bool> {
    let made = signal(store.sidebar().tab.get_untracked() == tab);
    effect(move || {
        if store.sidebar().tab.get() == tab && !made.get_untracked() {
            made.set(true);
        }
    });
    made
}

/// One tab's panel: the sidebar's remaining height, no layout at all while
/// another tab shows.
fn panel(store: Store, tab: SidebarTab) -> View {
    view()
        .flex_1()
        .min_h(px(0.0))
        .role(AccessibilityRole::TabPanel)
        .label(tab.name())
        .style_when(move || store.sidebar().tab.get() != tab, Styled::hidden)
}

/// The Worktrees' and Stashes' body: one scroll the panel's height.
fn full_list(body: impl IntoElement) -> impl IntoElement {
    let at = element_ref();
    scroll().flex_1().min_h(px(0.0)).element_ref(&at).on_scroll(keep_place_on_zoom(at)).child(view().pb(zpx(4.0)).child(body))
}

/// "No matches" while a query passes nothing on a list that has rows
/// (`total`), else `none`.
fn empty_message(total: impl Fn() -> usize + 'static, none: &'static str) -> impl Fn() -> SharedString + 'static {
    move || SharedString::from(if total() == 0 { none } else { "No matches" })
}

/// STASHES: each stash's message and age; a press selects it (the stash
/// pane, its diff), and its menu pops, applies or drops it (A12). After a
/// Pop or Drop the keyboard goes to the row now in its place, else to the
/// Stashes tab (`focus_tab` gives the chosen tab the keyboard).
fn stash_list(store: Store, focus_tab: Signal<u64>) -> impl Fn() -> AnyElement + 'static {
    let stashes = computed(move || {
        let query = store.sidebar().stash_filter.get().to_lowercase();
        store.narrow().stashes.with(|s| s.iter().filter(|s| s.matches(&query)).cloned().collect::<Vec<_>>())
    });
    let refs = RowRefs::default();
    let to_tab = move || focus_tab.update(|n| *n += 1);
    // After a Pop or Drop, the row now in its place (the next), else the
    // last (the previous), else the tab. Without the panel shown, the
    // chosen tab has the keyboard.
    effect({
        let refs = refs.clone();
        move || {
            let Some(RowFocus::Stash(at)) = store.focus().row.get() else { return };
            let refs = refs.clone();
            after_answer(move || {
                if store.sidebar().tab.get_untracked() != SidebarTab::Stashes {
                    return to_tab();
                }
                // The stash after the dropped one that the filter shows, else the last shown.
                let keys = stashes.with_untracked(|s| s.iter().map(|s| s.id.clone()).collect::<Vec<_>>());
                let key = store
                    .narrow()
                    .stashes
                    .with_untracked(|all| all.iter().skip(at).find(|s| keys.contains(&s.id)).map(|s| s.id.clone()))
                    .or_else(|| keys.last().cloned());
                refs.focus(key.as_deref(), to_tab);
            });
        }
    });
    move || {
        // The ages follow the clock, a minute at a time.
        let now = signal(super::stash::unix_now());
        set_interval(std::time::Duration::from_mins(1), move || now.set(super::stash::unix_now()));
        let refs = refs.clone();
        loaded(
            store,
            view()
                .child(each(
                    stashes,
                    |s: &crate::git::Stash| s.id.clone(),
                    move |s, _| {
                        let first = s.get_untracked();
                        let id = first.id.clone();
                        let meta = move || {
                            let (shown, spoken) = crate::git::age_lane(now.get(), s.with(|s| s.time));
                            RowMeta { shown: shown.into(), spoken: spoken.into() }
                        };
                        let (mine, press) = (id.clone(), id.clone());
                        let row = sidebar_row_meta(
                            Icon::Archive,
                            first.label(),
                            false,
                            meta,
                            move || store.stash().selected.with(|s| s.as_deref() == Some(mine.as_str())),
                            move || {
                                batch(|| {
                                    store.clear_pin();
                                    store.select_stash(Some(press.clone()));
                                });
                                // Its row of the history, in view for when the diff closes.
                                store.reveal_stash(&press);
                            },
                        )
                        .element_ref(&refs.row(id.clone()));
                        let (open_id, drop_id) = (id.clone(), id);
                        with_menu(
                            row,
                            move |at| {
                                let menu = nsh_core::element::desktop::popup_menu_at(super::stash::menu_items(store, &open_id), at);
                                spawn(async move {
                                    menu.await;
                                });
                            },
                            move || super::stash::confirm_drop(store, drop_id.clone()),
                            None,
                        )
                    },
                ))
                .child(when(
                    move || stashes.with(Vec::is_empty),
                    move || empty_row(empty_message(move || untracked(|| store.narrow().stashes.with(|v| v.len())), "No stashes")),
                )),
        )
        .into_element()
    }
}

/// The commit a worktree's row stands for: its branch's (from `tips`, the
/// local branches' commits by name), or (this window's own detached
/// worktree) HEAD's. Read tracked, from narrowed memos only: a refresh that
/// changes only the status runs no row again.
fn worktree_target(store: Store, tips: Memo<Shared<HashMap<String, String>>>, branch: Option<&str>, current: bool) -> Option<String> {
    branch
        .and_then(|b| tips.with(|t| t.get(b).cloned()))
        .or_else(|| if current { store.narrow().head_id.get() } else { None })
}

/// One row of the Worktrees tree: a folder, or a worktree (by its place in
/// the list) at a depth, showing its branch from a byte.
#[derive(Clone, PartialEq)]
struct WorktreeRow {
    key: String,
    row: RefRow,
    worktree: Option<crate::git::Worktree>,
}

/// WORKTREES: this window's worktree first and pinned, the rest as a tree by
/// the `/` in their branches' names, then the detached ones by folder
/// name. A press selects the worktree's branch commit; the menu opens it
/// in a new tab or in Finder.
fn worktree_list(store: Store) -> impl Fn() -> AnyElement + 'static {
    // This window's worktree first, the rest in git's order.
    let root = computed(move || store.snapshot.with(|s| s.root.to_string_lossy().into_owned()));
    let worktrees = computed(move || {
        let root = root.get();
        let query = store.sidebar().worktree_filter.get().to_lowercase();
        let mut list = store.narrow().worktrees.with(|w| w.iter().filter(|w| w.matches(&query)).cloned().collect::<Vec<_>>());
        list.sort_by_key(|w| w.path != root);
        list
    });
    // The local branches' commits by name, once per change of the branches.
    let tips = computed(move || {
        store.narrow().local.with(|l| Shared::new(l.iter().map(|r| (r.name.clone(), r.target.clone())).collect::<HashMap<_, _>>()))
    });
    let folder_of = |w: &crate::git::Worktree| w.path.rsplit('/').next().unwrap_or_default().to_owned();
    let rows = computed(move || {
        let root = root.get();
        worktrees.with(|list| {
            let branched: Vec<(usize, &str)> = list.iter().enumerate().filter_map(|(i, w)| w.branch.as_deref().map(|b| (i, b))).collect();
            let names: Vec<&str> = branched.iter().map(|(_, b)| *b).collect();
            let pinned = branched.iter().position(|(i, _)| list[*i].path == root);
            let head = pinned.map(|p| names[p]);
            let mut rows = tree_rows(store, RefTree::Worktrees, &names, pinned, head, None);
            for r in &mut rows {
                if let RefRow::Ref { at, .. } = r {
                    *at = branched[*at].0;
                }
            }
            // The detached ones, after the named, by folder; this window's
            // own first of all.
            let mut detached: Vec<usize> = list.iter().enumerate().filter(|(_, w)| w.branch.is_none()).map(|(i, _)| i).collect();
            detached.sort_by_key(|&i| (list[i].path != root, folder_of(&list[i]).to_lowercase()));
            let loose = |at| RefRow::Ref { at, depth: 0, shown_from: 0 };
            let mut out: Vec<WorktreeRow> = Vec::with_capacity(rows.len() + detached.len());
            let own_detached = detached.first().is_some_and(|&i| list[i].path == root);
            if own_detached {
                out.push(WorktreeRow { key: list[detached[0]].path.clone(), row: loose(detached[0]), worktree: Some(list[detached[0]].clone()) });
            }
            for r in rows {
                let (key, worktree) = match &r {
                    RefRow::Folder { path, .. } => (path.clone(), None),
                    RefRow::Ref { at, .. } => (list[*at].path.clone(), Some(list[*at].clone())),
                };
                out.push(WorktreeRow { key, row: r, worktree });
            }
            for &i in detached.iter().skip(usize::from(own_detached)) {
                out.push(WorktreeRow { key: list[i].path.clone(), row: loose(i), worktree: Some(list[i].clone()) });
            }
            out
        })
    });
    let shown = computed(move || {
        rows.with(|r| Shown {
            rows: r.iter().map(|r| r.row.clone()).collect(),
            keys: r.iter().map(|r| r.key.clone()).collect(),
            at: Vec::new(),
            pinned: false,
        })
    });
    let keys = computed(move || shown.with(|s| s.keys.clone()));
    let refs: KeyRefs<String> = KeyRefs::default();
    let cursor = stored(None::<String>);
    let me = element_ref();
    let focus = {
        let refs = refs.clone();
        move |i: usize| {
            if let Some(row) = keys.with_untracked(|k| k.get(i).cloned()).and_then(|k| refs.get(&k)) {
                row.focus();
            }
        }
    };
    tree_keys(store, RefTree::Worktrees, shown, keys, cursor, me, focus);
    move || {
        let refs = refs.clone();
        loaded(
            store,
            view()
                .element_ref(&me)
                .role(AccessibilityRole::Tree)
                .label("Worktrees")
                .child(each(
                    rows,
                    |r: &WorktreeRow| r.key.clone(),
                    move |item, _| {
                        let refs = refs.clone();
                        let key = item.with_untracked(|i| i.key.clone());
                        let row_ref = element_ref();
                        bind_row(&refs, cursor, row_ref, {
                            let key = key.clone();
                            move || key.clone()
                        });
                        let folder = item.with_untracked(|i| i.worktree.is_none());
                        if folder {
                            let shown = move || match item.with(|i| i.row.clone()) {
                                RefRow::Folder { name, depth, count, open, .. } => {
                                    SidebarFolder { name: SharedString::from(name), depth, count, open, noun: ("worktree", "worktrees") }
                                }
                                RefRow::Ref { .. } => SidebarFolder::default(),
                            };
                            let button = sidebar_folder_row_bound(shown, move || {
                                if let RefRow::Folder { path, open, .. } = item.with_untracked(|i| i.row.clone()) {
                                    store.set_folder(RefTree::Worktrees, &path, !open);
                                }
                                row_ref.focus();
                            })
                            .element_ref(&row_ref);
                            return with_menu(button, |_| {}, || {}, None).into_element();
                        }
                        let w = item.with_untracked(|i| i.worktree.clone()).unwrap_or_else(|| crate::git::Worktree {
                            path: String::new(),
                            branch: None,
                            head: None,
                            bare: false,
                            prunable: false,
                        });
                        let name = w.branch.clone().unwrap_or_else(|| "detached".into());
                        let folder_name = w.path.rsplit('/').next().unwrap_or_default().to_owned();
                        let current = store.snapshot.with_untracked(|s| s.root.to_string_lossy() == w.path);
                        let (branch, path) = (w.branch.clone(), w.path.clone());
                        let pin_branch = branch.clone();
                        let target = {
                            let branch = branch.clone();
                            computed(move || worktree_target(store, tips, branch.as_deref(), current))
                        };
                        let press_target = move || target.get_untracked();
                        let place = move || match item.with(|i| i.row.clone()) {
                            RefRow::Ref { depth, shown_from, .. } => (depth, shown_from),
                            RefRow::Folder { .. } => (0, 0),
                        };
                        let leaf = TreeLeaf {
                            depth: Box::new(move || place().0),
                            from: Box::new(move || if branch.is_some() { place().1 } else { 0 }),
                        };
                        let shown_name = name.clone();
                        let row = sidebar_leaf_bound(
                            Icon::Worktree,
                            move || SharedString::from(shown_name.clone()),
                            move || current,
                            None,
                            move || target.with(|t| t.as_deref().is_some_and(|t| store.selected.with(|s| s.as_deref() == Some(t)))),
                            move || {
                                // Scroll to the worktree's branch commit (never open Finder on click).
                                if let Some(id) = press_target() {
                                    // The worktree's branch leads the graph; this window's
                                    // own worktree is HEAD's. Detached: its commit.
                                    let pin = if current {
                                        None
                                    } else {
                                        Some(pin_branch.clone().map_or_else(|| Pin::Commit(id.clone()), Pin::Local))
                                    };
                                    store.select_branch(pin, &id);
                                }
                            },
                            leaf,
                        )
                        .element_ref(&row_ref)
                        .label({
                            let (name, folder_name) = (name.clone(), folder_name.clone());
                            move || SharedString::from(format!("{name}, {folder_name}"))
                        })
                        .child(Type::Meta.apply(text(folder_name)).truncate().max_w(zpx(80.0)));
                        pinned(
                            current,
                            with_menu(
                                row,
                                move |at| {
                                    use nsh_core::element::desktop::{MenuItem, popup_menu_at};
                                    let ws = workspace();
                                    let open_path = std::path::PathBuf::from(path.clone());
                                    let finder_path = std::path::PathBuf::from(path.clone());
                                    let items = vec![
                                        MenuItem::new("Open in new tab").on_select(move || ws.open(open_path.clone())),
                                        MenuItem::new("Reveal in Finder").on_select(move || {
                                            drop(reveal_path(finder_path.clone()));
                                        }),
                                    ];
                                    let menu = popup_menu_at(items, at);
                                    spawn(async move {
                                        menu.await;
                                    });
                                },
                                || {},
                                None,
                            ),
                        )
                        .into_element()
                    },
                ))
                .child(when(
                    move || worktrees.with(Vec::is_empty),
                    move || empty_row(empty_message(move || untracked(|| store.narrow().worktrees.with(|v| v.len())), "No worktrees")),
                )),
        )
        .into_element()
    }
}

/// The sidebar's header (docs/design/sidebar-tabs.md): the shown tab's
/// name and, on Worktrees and Stashes, its count, then the tab strip. The
/// word rises in as the tab changes (nothing under reduced motion).
fn header(store: Store, strip: View) -> View {
    let geometry = geometry();
    let m = motion();
    let last = stored(untracked(|| store.sidebar().tab.get()));
    effect(move || {
        let tab = store.sidebar().tab.get();
        if last.replace(tab) == tab || reduce_motion() {
            return;
        }
        m.reset();
        m.play(motion::rise());
    });
    let count = move || match store.sidebar().tab.get() {
        SidebarTab::Worktrees => store.narrow().worktrees.with(|v| v.len()),
        SidebarTab::Stashes => store.narrow().stashes.with(|v| v.len()),
        _ => 0,
    };
    let counted = move || {
        matches!(store.sidebar().tab.get(), SidebarTab::Worktrees | SidebarTab::Stashes)
            && store.loaded.get()
            && geometry.shown.get() >= t::SIDEBAR_COUNT_MIN_W
    };
    super::details::pane_header(false)
        .child(
            view()
                .flex_row()
                .items_baseline()
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .accessibility_elements_hidden(true)
                .bind_motion(&m)
                .child(
                    Type::Heading
                        .apply(text(move || SharedString::from(store.sidebar().tab.get().name())))
                        .text_color(move || theme().foreground)
                        .truncate()
                        .min_w(px(0.0))
                        .flex_shrink(1.0)
                        .test_id("sidebar-heading"),
                )
                .child(
                    Type::Meta
                        .apply(text(move || SharedString::from(count().to_string())))
                        .text_color(move || theme().muted_foreground)
                        .tabular_nums()
                        .ml(zpx(6.0))
                        .flex_shrink_0()
                        .number_of_lines(1)
                        .test_id("sidebar-count")
                        .style_when(move || !counted(), Styled::hidden),
                ),
        )
        .child(view().flex_1().min_w(zpx(4.0)))
        .child(strip)
}

pub fn sidebar(edge: Edge) -> impl IntoElement {
    let store = store();
    let local_open = signal(true);
    let remote_open = signal(false);
    let tags_open = signal(false);
    let local_header = element_ref();
    let filter = element_ref();
    let prefs = crate::prefs::prefs();
    // Each change gives the chosen tab the keyboard.
    let focus_tab = signal(0_u64);
    // Whether the keyboard is inside the panels or the filter fields: a tab
    // chosen by a shortcut hides the panel or field that holds it, and the
    // keyboard goes to the tab then.
    let in_panels = signal(false);
    let in_fields = signal(false);
    let panels = element_ref();
    panels.on_focus_in(move || in_panels.set(true));
    panels.on_focus_out(move || in_panels.set(false));
    let fields = element_ref();
    fields.on_focus_in(move || in_fields.set(true));
    fields.on_focus_out(move || in_fields.set(false));
    // The caret goes to Branches' field only for the show ⌥⌘F caused.
    let filter_wanted = stored(false);
    let show = move |tab: SidebarTab| {
        if store.sidebar().tab.get_untracked() == tab {
            return;
        }
        filter_wanted.replace(false);
        let held = in_panels.get_untracked() || in_fields.get_untracked();
        store.sidebar().tab.set(tab);
        if held {
            focus_tab.update(|n| *n += 1);
        }
    };
    for (id, tab) in [
        (CommandId::SidebarBranches, SidebarTab::Branches),
        (CommandId::SidebarWorktrees, SidebarTab::Worktrees),
        (CommandId::SidebarStashes, SidebarTab::Stashes),
        (CommandId::SidebarGithub, SidebarTab::GitHub),
    ] {
        super::keys::bind(id, KeyOptions::default(), move || {
            if !prefs.shown.get_untracked() {
                show(tab);
            }
        });
    }
    // ⌥⌘F shows Branches and puts the caret in its field, which waits for
    // its layout when Branches was hidden.
    super::keys::bind(CommandId::FilterBranches, KeyOptions::default(), move || {
        if prefs.shown.get_untracked() {
            return;
        }
        if store.sidebar().tab.get_untracked() == SidebarTab::Branches {
            filter.focus();
        } else {
            filter_wanted.replace(true);
            store.sidebar().tab.set(SidebarTab::Branches);
        }
    });

    let (local, remote, tags) = (
        Listing::new(store, RefTree::Local, store.narrow().local, true, ever_open(local_open)),
        Listing::new(store, RefTree::Remote, store.narrow().remote, false, ever_open(remote_open)),
        Listing::new(store, RefTree::Tags, store.narrow().tags, false, ever_open(tags_open)),
    );
    let (remote_header, tags_header) = (element_ref(), element_ref());
    let (local_make, local_walk) = local_rows(store, local, local_header, local_open);
    let (remote_make, remote_walk) =
        ref_rows(store, remote, Icon::Cloud, "No remote branches", "remote-list", (true, false), (remote_header, remote_open));
    let (tags_make, tags_walk) = ref_rows(store, tags, Icon::Tag, "No tags", "tags-list", (false, true), (tags_header, tags_open));
    // The stashes' list is made with its panel; its focus after a drop is
    // wired here, as the tab may never have been shown.
    let stash_make = stash_list(store, focus_tab);
    let worktree_make = worktree_list(store);
    #[cfg(debug_assertions)]
    super::scene::sidebar_tree(local_open, remote_open);
    #[cfg(debug_assertions)]
    super::scene::perf_sidebar(store, remote_open, tags_open, tags_walk.list);

    // The tabs: each says what it holds, and its shortcut as its hint.
    let specs: Vec<SidebarTabSpec> = SidebarTab::ALL
        .iter()
        .map(|&tab| {
            let (glyph, id) = match tab {
                SidebarTab::Branches => (Icon::Branch, CommandId::SidebarBranches),
                SidebarTab::Worktrees => (Icon::Worktree, CommandId::SidebarWorktrees),
                SidebarTab::Stashes => (Icon::Archive, CommandId::SidebarStashes),
                SidebarTab::GitHub => (Icon::Github, CommandId::SidebarGithub),
            };
            let name: Rc<dyn Fn() -> SharedString> = Rc::new(move || {
                let n = match tab {
                    SidebarTab::Branches => Some(store.narrow().local.with(|v| v.len())),
                    SidebarTab::Worktrees => Some(store.narrow().worktrees.with(|v| v.len())),
                    SidebarTab::Stashes => Some(store.narrow().stashes.with(|v| v.len())),
                    SidebarTab::GitHub => match store.hub.get() {
                        Load::Ready(hub) => Some(hub.pulls.len() + hub.issues.len()),
                        _ => None,
                    },
                };
                SharedString::from(match n {
                    Some(n) => format!("{} ({n})", tab.name()),
                    None => tab.name().to_owned(),
                })
            });
            let hint: Rc<dyn Fn() -> SharedString> = Rc::new(move || SharedString::from(crate::prefs::hinted(tab.name(), id)));
            (glyph, name, hint)
        })
        .collect();
    let strip =
        sidebar_tabs("Sidebar", specs, move || store.sidebar().tab.get().index(), move |i| show(SidebarTab::at(i)), Some(focus_tab));

    // The panels come in from the side the new tab lies on.
    let enter = motion();
    let from = stored(untracked(|| store.sidebar().tab.get()));
    effect(move || {
        let tab = store.sidebar().tab.get();
        let before = from.replace(tab);
        if before == tab || reduce_motion() {
            return;
        }
        let side = if tab.index() > before.index() { motion::slide() } else { -motion::slide() };
        enter.reset();
        enter.play(motion::enter(motion::FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateX, side)]));
    });

    let branches = panel(store, SidebarTab::Branches)
        .child(sticky_section_list(
            "LOCAL",
            move || store.narrow().local.with(|l| l.len()),
            local_open,
            Some(local_header),
            move || local.body_h(store),
            HeaderTabs { forward: Some(local_walk.tabs_into(local_open, false)), back: None },
            local_make,
        ))
        .child(sticky_section_list(
            "REMOTE",
            move || store.narrow().remote.with(|l| l.len()),
            remote_open,
            Some(remote_header),
            move || remote.body_h(store),
            HeaderTabs { forward: Some(remote_walk.tabs_into(remote_open, false)), back: Some(local_walk.tabs_into(local_open, true)) },
            remote_make,
        ))
        .child(sticky_section_list(
            "TAGS",
            move || store.narrow().tags.with(|l| l.len()),
            tags_open,
            Some(tags_header),
            move || tags.body_h(store),
            HeaderTabs { forward: Some(tags_walk.tabs_into(tags_open, false)), back: Some(remote_walk.tabs_into(remote_open, true)) },
            tags_make,
        ));
    let (worktrees_made, stashes_made, github_made) =
        (ever_shown(store, SidebarTab::Worktrees), ever_shown(store, SidebarTab::Stashes), ever_shown(store, SidebarTab::GitHub));
    let worktrees = panel(store, SidebarTab::Worktrees).child(when(move || worktrees_made.get(), move || full_list(worktree_make())));
    let stashes = panel(store, SidebarTab::Stashes).child(when(move || stashes_made.get(), move || full_list(stash_make())));
    let github = panel(store, SidebarTab::GitHub).child(when(
        move || github_made.get(),
        move || view().flex_1().min_h(px(0.0)).child(github::pull_requests(store)).child(github::issues(store)),
    ));

    // Shift+Tab from the edge's stop goes into the last tag, made or not.
    let (tags_whether, tags_go) = tags_walk.tabs_into(tags_open, true);
    let edge_back: TabInto = (Rc::new(move || store.sidebar().tab.get() == SidebarTab::Branches && tags_whether()), tags_go);

    let geometry = geometry();
    // One field per tab, only the shown tab's laid out: each keeps its own
    // caret and undo.
    let field = |tab: SidebarTab, input: nsh_base::Input, id: &'static str| {
        view().style_when(move || store.sidebar().tab.get() != tab, Styled::hidden).child(input.test_id(id))
    };
    let branches_field = with_hint_bound(
        sidebar_field("Filter branches", store.filter).pr(zpx(26.0)).element_ref(&filter).test_id("filter-branches"),
        || SharedString::from(crate::prefs::hinted("Filter branches", CommandId::FilterBranches)),
    );
    let branches_field = view()
        .style_when(move || store.sidebar().tab.get() != SidebarTab::Branches, Styled::hidden)
        .child(branches_field)
        .on_layout(move |b: &Bounds<Points>| {
            if b.size.height.0 > 0.0 && filter_wanted.replace(false) {
                filter.focus();
            }
        });
    view()
        .relative()
        .w(move || px(geometry.width.get()))
        .flex_shrink_0()
        .bg(move || theme().sidebar)
        .border_r(t::seam_w)
        .border_color(t::seam)
        .child(header(store, strip))
        .child(
            view()
                .relative()
                .px(zpx(12.0))
                .pb(zpx(8.0))
                .element_ref(&fields)
                .child(branches_field)
                .child(field(
                    SidebarTab::Worktrees,
                    sidebar_field("Filter worktrees", store.sidebar().worktree_filter).pr(zpx(26.0)),
                    "filter-worktrees",
                ))
                .child(field(
                    SidebarTab::Stashes,
                    sidebar_field("Filter stashes", store.sidebar().stash_filter).pr(zpx(26.0)),
                    "filter-stashes",
                ))
                .child(field(SidebarTab::GitHub, sidebar_field("Filter GitHub", store.sidebar().hub_filter).pr(zpx(26.0)), "filter-github"))
                .child(
                    view()
                        .absolute()
                        .right(zpx(18.0))
                        .top(zpx(7.0))
                        .text_color(move || theme().muted_foreground)
                        .accessibility_elements_hidden(true)
                        .child(icon(Icon::Search, size::GLYPH_SM)),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                // Room for the dock when it covers the sidebar.
                .pb(super::dock::sidebar_clearance())
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .element_ref(&panels)
                        .bind_motion(&enter)
                        .child(branches)
                        .child(worktrees)
                        .child(stashes)
                        .child(github),
                ),
        )
        // After the last panel, before the history, for Tab.
        .child(edge.stop(Some(edge_back)))
}

/// The sidebar's width and where it stands, made by the window and shared
/// with the repository's panes (the dock and the side pane read the width
/// shown) and the wash underneath the pane switching (docs/design/
/// repo-accent-and-sidebar-width.md §2.2, §7.2).
#[derive(Clone, Copy)]
pub struct Geometry {
    /// The panes row's width as laid out, in points as drawn.
    pub row: Signal<Option<f32>>,
    /// Where the panes row, which the sidebar fills the height of, starts
    /// in the content area, once laid out.
    pub top: Signal<Option<f32>>,
    /// The width while a drag goes on, at 100 %.
    live: Signal<Option<f32>>,
    /// The width shown at 100 %: the saved width (or the drag's), held so
    /// the side pane and the history keep their least.
    pub shown: Memo<f32>,
    /// The width shown, as drawn (at the zoom).
    pub width: Memo<f32>,
}

impl Geometry {
    pub fn new(prefs: crate::prefs::Prefs) -> Self {
        use crate::settings::sidebar;
        let row = signal(None::<f32>);
        let live = signal(None::<f32>);
        let shown = computed(move || {
            let w = live.get().unwrap_or_else(|| prefs.get(|s| s.sidebar_width));
            sidebar::clamp(w, row.get().map(|r| r / t::z()))
        });
        let width = computed(move || t::zf(shown.get()));
        Self { row, top: signal(None), live, shown, width }
    }
}

/// The window's [`Geometry`].
pub fn geometry() -> Geometry {
    use_context::<Geometry>().expect("the window provides the sidebar's geometry")
}

/// The sidebar's resize edge (docs/design/repo-accent-and-sidebar-width.md
/// §3.4): its state, shared by [`Edge::stop`] (its Tab stop, in the sidebar)
/// and [`Edge::handle`] (what is seen and pressed, over the panes row). A
/// drag follows the pointer and is saved once, on drop; a double-click glides
/// back to the default; ← / → (⌥ for more) step the width, each saved.
#[derive(Clone, Copy)]
pub struct Edge {
    geometry: Geometry,
    prefs: crate::prefs::Prefs,
    hovered: Signal<bool>,
    dragging: Signal<bool>,
    focused: Signal<bool>,
    /// The width the drag began at, at 100 %.
    from: Stored<f32>,
}

impl Edge {
    pub fn new(geometry: Geometry) -> Self {
        Self {
            geometry,
            prefs: crate::prefs::prefs(),
            hovered: signal(false),
            dragging: signal(false),
            focused: signal(false),
            from: stored(0.0),
        }
    }

    fn hot(self) -> bool {
        #[cfg(debug_assertions)]
        if super::scene::sidebar_hot() {
            return true;
        }
        self.hovered.get() || self.dragging.get() || self.focused.get()
    }

    fn row100(self) -> Option<f32> {
        self.geometry.row.get_untracked().map(|r| r / untracked(t::z))
    }

    fn save(self, w: f32) {
        self.prefs.update(|s| s.sidebar_width = w);
    }

    /// The width shown, `by` wider (narrower, below zero), saved.
    fn nudge(self, by: f32) {
        self.save(crate::settings::sidebar::clamp(self.geometry.shown.get_untracked() + by, self.row100()));
    }

    /// The drag ended (a release, or the platform took the touches).
    fn end(self) {
        if self.dragging.get_untracked() {
            self.dragging.set(false);
        }
        if let Some(w) = self.geometry.live.get_untracked() {
            batch(|| {
                // A press that never moved (a click of a double-click)
                // saves nothing, so it cannot undo the reset.
                if (w - self.from.get()).abs() >= 0.5 {
                    self.save(w);
                }
                self.geometry.live.set(None);
            });
        }
    }

    /// The pointer's part, for either strip: the resize cursor, hover, the
    /// drag and the double-click reset.
    fn wire(self, strip: View) -> View {
        use crate::settings::sidebar;
        let geometry = self.geometry;
        strip
            .on_mouse_enter(move |_: &MouseEvent| self.hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| self.hovered.set(false))
            .on_press(move |e: &PressEvent| {
                if e.clicks == 2 {
                    // Back to the default, gliding; it ends a drag the
                    // double-click's press began.
                    glide(motion::BASE);
                    batch(|| {
                        geometry.live.set(None);
                        self.save(sidebar::DEFAULT);
                    });
                }
            })
            .claim_touches(TouchClaim::on_start())
            .keep_touches(true)
            .on_responder_grant(move |_: &ResponderEvent| {
                let now = geometry.shown.get_untracked();
                self.from.replace(now);
                batch(|| {
                    self.dragging.set(true);
                    geometry.live.set(Some(now));
                });
            })
            .on_responder_move(move |e: &ResponderEvent| {
                geometry.live.set(Some(sidebar::clamp(self.from.get() + e.gesture.delta.x.0 / untracked(t::z), self.row100())));
            })
            .on_responder_release(move |_: &ResponderEvent| self.end())
            .on_responder_terminate(move |_: &ResponderEvent| self.end())
    }

    /// The edge's one Tab stop (`back`: where Shift+Tab goes from it, as a
    /// section header's does) and the one screen readers hear: a
    /// strip on the sidebar's hairline, in the sidebar (so it comes after
    /// the sidebar's last section and before the history for Tab), under the
    /// history and taking no pointer (the [`Edge::handle`] over it does).
    fn stop(self, back: Option<TabInto>) -> View {
        use crate::settings::sidebar;
        let geometry = self.geometry;
        effect(move || {
            if !self.focused.get() {
                return;
            }
            for (key, by) in
                [("right", sidebar::STEP), ("left", -sidebar::STEP), ("alt+right", sidebar::STEP_LARGE), ("alt+left", -sidebar::STEP_LARGE)]
            {
                on_key_with(key, KeyOptions { for_focus: true, ..KeyOptions::default() }, move |_| self.nudge(by));
            }
        });
        let action = |name: &str| nsh_core::AccessibilityActionDef { name: name.into(), label: None };
        let stop = edge_frame(view())
            .right(zpx(-5.0))
            .test_id("sidebar-edge-stop")
            .pointer_events(PointerEvents::None)
            .role(AccessibilityRole::Adjustable)
            .label("Resize the sidebar")
            .accessibility_value(move || {
                let now = geometry.shown.get();
                let row = geometry.row.get().map(|r| r / t::z());
                Some(nsh_core::AccessibilityValue {
                    min: Some(sidebar::MIN),
                    max: Some(sidebar::clamp(sidebar::MAX, row)),
                    now: Some(now),
                    text: Some(format!("{} points", now.round()).into()),
                    ..nsh_core::AccessibilityValue::default()
                })
            })
            .accessibility_actions(vec![action("increment"), action("decrement")])
            .on_accessibility_action(move |name: &str| match name {
                "increment" => self.nudge(sidebar::STEP),
                "decrement" => self.nudge(-sidebar::STEP),
                _ => {}
            })
            .focusable(true)
            .on_focus(move || self.focused.set(true))
            .on_blur(move || self.focused.set(false));
        // Shift+Tab goes into the shown panel's end (`back`).
        HeaderTabs { forward: None, back }.on(stop)
    }

    /// The edge as it is seen and pressed (`sidebar-edge`): the 8 pt strip
    /// centred on the sidebar's hairline, the last child of the panes row so
    /// that it is drawn above the history's leading 4 pt (stacking is among
    /// siblings, and the sidebar cannot be raised without moving it in the
    /// Tab order). It has the column-resize cursor, never the pointing hand,
    /// and a 2 × 14 pt pill lit while it is hovered, dragged or focused, as
    /// the history's column grips light, and the keyboard's focus line.
    pub fn handle(self) -> View {
        let geometry = self.geometry;
        let reduced = reduce_motion();
        self.wire(edge_frame(view()).left(move || px(geometry.width.get() - t::zf(4.0))))
            .test_id("sidebar-edge")
            .accessibility_elements_hidden(true)
            .child(
                // The pill, level with the history header's grips: 7 pt
                // down, as the header is 28 pt tall.
                view()
                    .absolute()
                    .top(zpx(7.0))
                    .left(zpx(3.0))
                    .w(zpx(2.0))
                    .h(zpx(14.0))
                    .rounded_full()
                    .test_id("sidebar-edge-pill")
                    .accessibility_elements_hidden(true)
                    .transition_colors()
                    .duration(if reduced { 0.0 } else { motion::INSTANT })
                    .bg(move || if self.hot() { theme().primary } else { theme().primary.opacity(0.0) }),
            )
            .child(
                // The keyboard's focus line, the full height on the hairline.
                view()
                    .absolute()
                    .top(px(0.0))
                    .bottom(px(0.0))
                    .left(zpx(3.0))
                    .w(zpx(2.0))
                    .test_id("sidebar-edge-line")
                    .accessibility_elements_hidden(true)
                    .transition_colors()
                    .duration(if reduced { 0.0 } else { motion::INSTANT })
                    .bg(move || if self.focused.get() { theme().primary } else { theme().primary.opacity(0.0) }),
            )
    }
}

/// The edge's 8 pt strip over the sidebar's full height, with the
/// column-resize cursor and never the pointing hand (the caller places it:
/// centred on the sidebar's hairline).
fn edge_frame<S: Styled>(frame: S) -> S {
    frame.absolute().top(px(0.0)).bottom(px(0.0)).w(zpx(8.0)).cursor(Cursor::ColResize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_shows_the_column_resize_cursor_and_never_the_pointing_hand() {
        let style = format!("{:?}", edge_frame(nsh_core::element::StyleRefinement::default()));
        assert!(style.contains("ColResize"), "{style}");
        assert!(!style.contains("Pointer"), "{style}");
    }
}
