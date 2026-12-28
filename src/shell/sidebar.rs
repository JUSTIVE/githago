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
use crate::store::{Load, RowFocus, Shared, SidebarTab, Store, store};
use crate::ui::controls::{
    HeaderTabs, RowMeta, SidebarTabSpec, TabInto, empty_row, glide, keep_place_on_zoom, sidebar_field, sidebar_row, sidebar_row_bound,
    sidebar_row_meta, sidebar_row_meta_bound, sidebar_tabs, skeleton, skeleton_bar, sticky_section_list, with_double_click,
    with_hint_bound,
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

/// One kind of ref and the filter on it (docs/design/perf-pass.md, P2): the
/// names folded to lower case once per change of the refs, and the indices
/// of the refs that pass the filter, worked out once per keystroke. The
/// list and the section's height both read it.
#[derive(Clone, Copy)]
struct Listing {
    refs: Memo<Shared<Vec<Ref>>>,
    at: Memo<Vec<usize>>,
    /// The shown refs' names, in order: the list's keys.
    keys: Memo<Vec<String>>,
}

impl Listing {
    /// The refs of `refs` that contain the filter (case-insensitive, on the
    /// whole name); `head_first` puts the checked-out branch first, the rest
    /// in git's order.
    fn new(store: Store, refs: Memo<Shared<Vec<Ref>>>, head_first: bool) -> Self {
        let lower = computed(move || refs.with(|r| Shared::new(r.iter().map(|r| r.name.to_lowercase()).collect::<Vec<_>>())));
        let at = computed(move || {
            let filter = store.filter.get().to_lowercase();
            let mut at: Vec<usize> = lower
                .with(|names| names.iter().enumerate().filter(|(_, n)| filter.is_empty() || n.contains(&filter)).map(|(i, _)| i).collect());
            if head_first {
                refs.with(|r| at.sort_by_key(|&i| !r[i].is_head));
            }
            at
        });
        let keys = computed(move || at.with(|at| refs.with(|r| at.iter().map(|&i| r[i].name.clone()).collect::<Vec<_>>())));
        Self { refs, at, keys }
    }

    fn len(self) -> usize {
        self.at.with(|v| v.len())
    }

    /// The section's body height before the rows are in their places: two
    /// skeleton rows until the first read, then a row per ref (one for the
    /// empty row).
    fn body_h(self, store: Store) -> f32 {
        if !store.loaded.get() {
            return 2.0 * size::LIST_ROW;
        }
        (self.len().max(1) as f32) * size::LIST_ROW
    }

    /// The ref the cell at `at` shows now.
    fn item(self, at: Position) -> Memo<Option<Ref>> {
        computed(move || {
            let i = self.at.with(|a| a.get(at.index()).copied())?;
            self.refs.with(|r| r.get(i).cloned())
        })
    }
}

/// The part of a section's list that makes its rows: the cells' own scroll
/// (a `list`, only the rows near its viewport are made), the
/// skeleton before the first read, the empty row when nothing passes.
/// `row` makes a cell's row from the ref the cell shows.
fn virtual_refs(
    store: Store,
    listing: Listing,
    none: &'static str,
    id: &'static str,
    list_ref: ElementRef,
    sticky_first: Option<Memo<bool>>,
    row: impl Fn(Position, Memo<Option<Ref>>) -> AnyElement + Clone + 'static,
) -> AnyElement {
    let make = move |sticky: bool| {
        let row = row.clone();
        let list = nsh_core::element::list(move || listing.len(), move |at| row(at, listing.item(at)))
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
        Walk { keys, refs, list, header, open, waiting }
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
    row: nsh_base::ButtonElement,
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

/// REMOTE's and TAGS' list: each ref with its glyph. A press selects the
/// commit a ref points at and scrolls the history to it. REMOTE rows have
/// a menu (`menu`): Merge into HEAD's branch (A8), and double-click checks
/// them out. TAGS rows (`tags`) have the tag menu (⌃↩, right-click) and
/// ⌘⌫ deletes (docs/design/tag-menu.md); after a delete the keyboard goes
/// to the row now in its place.
#[allow(clippy::too_many_arguments)]
fn ref_rows(
    store: Store,
    listing: Listing,
    glyph: Icon,
    none: &'static str,
    id: &'static str,
    menu: bool,
    tags: bool,
    (header, open): (ElementRef, Signal<bool>),
) -> (impl Fn() -> AnyElement + 'static, Walk) {
    let refs: KeyRefs<String> = KeyRefs::default();
    let list_ref = element_ref();
    let walk = Walk::new(listing.keys, refs.clone(), list_ref, header, open);
    if tags {
        effect({
            let walk = walk.clone();
            move || {
                let Some(RowFocus::TagAt(at)) = store.focus().row.get() else { return };
                let walk = walk.clone();
                after_answer(move || {
                    // The row after the deleted one that the filter shows.
                    let shown = listing.keys.with_untracked(|k| k.iter().cloned().collect::<std::collections::HashSet<_>>());
                    let key = store.narrow().tags.with_untracked(|tags| {
                        tags.iter()
                            .skip(at)
                            .find(|r| shown.contains(&r.name))
                            .map(|r| r.name.clone())
                            .or_else(|| listing.keys.with_untracked(|k| k.last().cloned()))
                    });
                    walk.focus_key(key.as_deref());
                });
            }
        });
    }
    let w = walk.clone();
    let make = move || {
        let w = w.clone();
        let refs = refs.clone();
        virtual_refs(store, listing, none, id, list_ref, None, move |at, item| {
            let name = move || item.with(|r| r.as_ref().map(|r| SharedString::from(r.name.clone())).unwrap_or_default());
            let target = move || item.with_untracked(|r| r.as_ref().map(|r| r.target.clone()).unwrap_or_default());
            let on_press = with_double_click(
                move || store.select_and_reveal(&target()),
                move || {
                    if menu {
                        checkout_remote(store, target(), name().to_string());
                    }
                },
            );
            let selected =
                move || item.with(|r| r.as_ref().is_some_and(|r| store.selected.with(|s| s.as_deref() == Some(r.target.as_str()))));
            let row_ref = element_ref();
            refs.bound_at(row_ref, move || name().to_string());
            let row = sidebar_row_bound(glyph, name, move || item.with(|r| r.as_ref().is_some_and(|r| r.is_head)), selected, on_press)
                .element_ref(&row_ref);
            let row = if menu {
                with_menu(row, move |at| super::branch_menu::open_remote(store, name().as_str(), at, None), || {}, Some((w.clone(), at)))
            } else if tags {
                with_menu(
                    row.accessibility_label(move || Some(SharedString::from(format!("{}, tag", name())))),
                    move |at| super::tag_menu::open(store, name().as_str(), at, None),
                    move || super::tag_menu::delete_named(store, name().to_string()),
                    Some((w.clone(), at)),
                )
            } else {
                // The wrapper only walks the keys here.
                with_menu(row, |_| {}, || {}, Some((w.clone(), at)))
            };
            row.into_element()
        })
    };
    (make, walk)
}

/// LOCAL: each branch with how far it is from its upstream (`↑2 ↓5`) in
/// its lane, and its menu (docs/design/everyday-git-1.md, A7). The
/// checked-out branch is first, and stays at the top as the list scrolls.
fn local_rows(store: Store, listing: Listing, header: ElementRef, open: Signal<bool>) -> (impl Fn() -> AnyElement + 'static, Walk) {
    let refs: KeyRefs<String> = KeyRefs::default();
    let list_ref = element_ref();
    let walk = Walk::new(listing.keys, refs.clone(), list_ref, header, open);
    // After a Rename, the row under its new name; after a Delete, the row
    // now in its place on the list (the next), else the last, else the
    // header. Once the rows the read changed are rendered, and scrolled to
    // if they are not in view.
    effect({
        let walk = walk.clone();
        move || {
            let Some(focus) = store.focus().row.get() else { return };
            let walk = walk.clone();
            after_answer(move || {
                let key = match focus {
                    RowFocus::Local(name) => Some(name),
                    RowFocus::LocalAt(at) => {
                        // The row after the deleted one that the filter shows.
                        let shown = listing.keys.with_untracked(|k| k.iter().cloned().collect::<std::collections::HashSet<_>>());
                        store.narrow().local.with_untracked(|local| {
                            local
                                .iter()
                                .skip(at)
                                .find(|r| shown.contains(&r.name))
                                .map(|r| r.name.clone())
                                .or_else(|| listing.keys.with_untracked(|k| k.last().cloned()))
                        })
                    }
                    RowFocus::Stash(_) | RowFocus::TagAt(_) => return,
                };
                walk.focus_key(key.as_deref());
            });
        }
    });
    let w = walk.clone();
    let list_ref = walk.list;
    let head_shown = computed(move || listing.refs.with(|r| listing.at.with(|a| a.first().is_some_and(|&i| r[i].is_head))));
    let make = move || {
        let w = w.clone();
        let refs = w.refs.clone();
        virtual_refs(store, listing, "No branches", "local-list", list_ref, Some(head_shown), move |at, item| {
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
                    if let Some(target) = item.with_untracked(|r| r.as_ref().map(|r| r.target.clone())) {
                        store.select_and_reveal(&target);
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
            refs.bound_at(row_ref, move || name().to_string());
            let row = sidebar_row_meta_bound(Icon::Branch, name, is_head, meta, selected, on_press).element_ref(&row_ref);
            with_menu(
                row,
                move |at| super::branch_menu::open(store, name().as_str(), at, None),
                move || super::branch_menu::confirm_delete(store, name().to_string()),
                Some((w.clone(), at)),
            )
            // The checked-out branch's row stays at the top of its section
            // as it scrolls, on the sidebar's own fill so the rows beneath
            // pass under it.
            .style_when(is_head, |s| s.bg(move || theme().sidebar))
            .into_element()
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
                                store.select_stash(Some(press.clone()));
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

/// WORKTREES: this window's worktree first and pinned, the rest in git's
/// order. A press selects the worktree's branch commit; the menu opens it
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
    move || {
        loaded(
            store,
            view()
                .child(each(
                    worktrees,
                    |w: &crate::git::Worktree| w.path.clone(),
                    move |w, _| {
                        let w = w.get_untracked();
                        let folder = w.path.rsplit('/').next().unwrap_or_default().to_owned();
                        let current = store.snapshot.with_untracked(|s| s.root.to_string_lossy() == w.path);
                        let branch = w.branch.clone();
                        let path = w.path.clone();
                        let row = sidebar_row(
                            Icon::Worktree,
                            w.branch.unwrap_or_else(|| "detached".into()),
                            current,
                            || false,
                            move || {
                                // Scroll to the worktree's branch commit (never open Finder on click).
                                let target = store.snapshot.with_untracked(|s| {
                                    branch.as_deref().and_then(|b| s.local.iter().find(|r| r.name == b).map(|r| r.target.clone())).or_else(
                                        || {
                                            if current { s.commits.iter().find(|c| c.is_head()).map(|c| c.id.clone()) } else { None }
                                        },
                                    )
                                });
                                if let Some(id) = target {
                                    store.select_and_reveal(&id);
                                }
                            },
                        )
                        .child(Type::Meta.apply(text(folder)).truncate().max_w(zpx(80.0)));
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
        Listing::new(store, store.narrow().local, true),
        Listing::new(store, store.narrow().remote, false),
        Listing::new(store, store.narrow().tags, false),
    );
    let (remote_header, tags_header) = (element_ref(), element_ref());
    let (local_make, local_walk) = local_rows(store, local, local_header, local_open);
    let (remote_make, remote_walk) =
        ref_rows(store, remote, Icon::Cloud, "No remote branches", "remote-list", true, false, (remote_header, remote_open));
    let (tags_make, tags_walk) = ref_rows(store, tags, Icon::Tag, "No tags", "tags-list", false, true, (tags_header, tags_open));
    // The stashes' list is made with its panel; its focus after a drop is
    // wired here, as the tab may never have been shown.
    let stash_make = stash_list(store, focus_tab);
    let worktree_make = worktree_list(store);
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
        .border_r_1()
        .border_color(move || theme().border)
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
