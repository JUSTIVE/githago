//! The left pane: branches, remotes, tags, worktrees and stashes, under a
//! filter. A ref selects its commit in the history.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::actions::CommitAction;
use crate::git::Ref;
use crate::shell::github;
use crate::store::{RowFocus, Store, store};
use crate::ui::controls::{
    RowMeta, empty_row, field, sidebar_row, sidebar_row_meta, skeleton, skeleton_bar, sticky_section, with_double_click, with_hint,
};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::zpx;
use crate::ui::theme::{self as t, size, typography::Type};
use crate::workspace::workspace;

fn matches(filter: &str, name: &str) -> bool {
    filter.is_empty() || name.to_lowercase().contains(&filter.to_lowercase())
}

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

    /// Focuses the row of `key`, else `fallback` (the section's header).
    fn focus(&self, key: Option<&str>, fallback: ElementRef) {
        match key.and_then(|k| self.0.borrow().1.get(k).map(|(_, r)| *r)) {
            Some(row) => row.focus(),
            None => fallback.focus(),
        }
    }
}

/// The key of the row now at `at` on a list after one of its rows went:
/// that place's (the next row), else the last (the previous), else none
/// (the header).
fn at_or_last(keys: &[String], at: usize) -> Option<&str> {
    keys.get(at).or_else(|| keys.last()).map(String::as_str)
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
        .child(when(move || !store.loaded.get(), skeleton_list))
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

/// The refs of one kind that pass the filter. A press selects the commit
/// a ref points at and scrolls the history to it. REMOTE rows have a menu
/// (`menu`): Merge into HEAD's branch (A8), and double-click checks them out.
fn ref_list(store: Store, glyph: Icon, none: &'static str, pick: fn(&crate::git::Snapshot) -> &Vec<Ref>, menu: bool) -> impl IntoElement {
    let items = computed(move || {
        let filter = store.filter.get();
        store.snapshot.with(|s| pick(s).iter().filter(|r| matches(&filter, &r.name)).cloned().collect::<Vec<_>>())
    });
    loaded(
        store,
        view()
            .child(each(
                items,
                |r: &Ref| r.name.clone(),
                move |r, _| {
                    let r = r.get_untracked();
                    let target = r.target.clone();
                    let mine = target.clone();
                    let dbl_target = target.clone();
                    let dbl_name = r.name.clone();
                    let on_press = with_double_click(
                        move || store.select_and_reveal(&target),
                        move || {
                            if menu {
                                checkout_remote(store, dbl_target.clone(), dbl_name.clone());
                            }
                        },
                    );
                    let row = sidebar_row(
                        glyph,
                        r.name.clone(),
                        r.is_head,
                        move || store.selected.with(|s| s.as_deref() == Some(mine.as_str())),
                        on_press,
                    );
                    if menu {
                        let name = r.name.clone();
                        with_menu(row, move |at| super::branch_menu::open_remote(store, &name, at), || {})
                    } else {
                        view().child(row)
                    }
                },
            ))
            .child(when(move || items.with(Vec::is_empty), move || empty_row(none))),
    )
}

/// A row with its menu: a right-click, or ⌃↩ on the focused row, opens
/// it (`open`, at the row's leading bottom corner for the key); ⌘⌫ asks to
/// remove it (`remove`). The keys are heard on a wrapper that adds nothing
/// to the row's frame.
fn with_menu(row: nsh_base::ButtonElement, open: impl Fn(Point<Points>) + Clone + 'static, remove: impl Fn() + 'static) -> View {
    let at = element_ref();
    let on_key = open.clone();
    view()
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
            }
        })
        .child(row.on_context_menu(move |e: &ContextMenuEvent| open(e.page_position)))
}

/// The checked-out branch's or this window's worktree's row (first in its
/// list) stays at the top of its section as the section scrolls, on the
/// sidebar's own fill so the rows beneath pass under it.
fn pinned(current: bool, row: View) -> View {
    if current { row.sticky().top(px(0.0)).z_index(1).bg(move || theme().sidebar) } else { row }
}

/// LOCAL: each branch with how far it is from its upstream (`↑2 ↓5`) in
/// its lane, and its menu (docs/design/everyday-git-1.md, A7).
fn local_list(store: Store, header: ElementRef) -> impl IntoElement {
    let items = computed(move || {
        let filter = store.filter.get();
        // The checked-out branch first, the rest in git's order.
        let mut shown = store.snapshot.with(|s| s.local.iter().filter(|r| matches(&filter, &r.name)).cloned().collect::<Vec<_>>());
        shown.sort_by_key(|r| !r.is_head);
        shown
    });
    let refs = RowRefs::default();
    // After a Rename, the row under its new name; after a Delete, the row
    // now in its place on the list (the next), else the last, else the
    // header. Once the rows the read changed are rendered.
    effect({
        let refs = refs.clone();
        move || {
            let Some(focus) = store.focus().row.get() else { return };
            let refs = refs.clone();
            after_answer(move || match focus {
                RowFocus::Local(name) => refs.focus(Some(&name), header),
                RowFocus::LocalAt(at) => {
                    // The row after the deleted one that the filter shows.
                    let next = store.snapshot.with_untracked(|s| {
                        let shown = items.with_untracked(|items| items.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
                        s.local.iter().skip(at).find(|r| shown.contains(&r.name)).map(|r| r.name.clone()).or_else(|| shown.last().cloned())
                    });
                    refs.focus(next.as_deref(), header);
                }
                RowFocus::Stash(_) => {}
            });
        }
    });
    loaded(
        store,
        view()
            .child(each(
                items,
                // Checking another branch out makes its row (and the old
                // one's) again: `current` is fixed per row.
                |r: &Ref| (r.name.clone(), r.is_head),
                move |r, _| {
                    let first = r.get_untracked();
                    let name = first.name.clone();
                    let meta = move || {
                        let (shown, spoken) = r.with(|r| r.track.lane());
                        RowMeta { shown: shown.into(), spoken: spoken.into() }
                    };
                    let selected = move || r.with(|r| store.selected.with(|s| s.as_deref() == Some(r.target.as_str())));
                    let dbl_name = name.clone();
                    let is_head = first.is_head;
                    let on_press = with_double_click(
                        move || {
                            store.select_and_reveal(&r.with(|r| r.target.clone()));
                        },
                        move || {
                            if !is_head && !store.busy.get_untracked() {
                                let target = r.with_untracked(|r| r.target.clone());
                                super::commit_menu::checkout(
                                    store,
                                    target,
                                    dbl_name.clone(),
                                    CommitAction::CheckoutBranch(dbl_name.clone()),
                                );
                            }
                        },
                    );
                    let row = sidebar_row_meta(Icon::Branch, name.clone(), first.is_head, meta, selected, on_press)
                        .element_ref(&refs.row(name.clone()));
                    let (open_name, remove_name) = (name.clone(), name);
                    pinned(
                        first.is_head,
                        with_menu(
                            row,
                            move |at| super::branch_menu::open(store, &open_name, at),
                            move || super::branch_menu::confirm_delete(store, remove_name.clone()),
                        ),
                    )
                },
            ))
            .child(when(move || items.with(Vec::is_empty), move || empty_row("No branches"))),
    )
}

/// STASHES: each stash's message and age; a press selects it (the stash
/// pane, its diff), and its menu pops, applies or drops it (A12).
fn stash_list(store: Store, header: ElementRef) -> impl IntoElement {
    let stashes = computed(move || store.snapshot.with(|s| s.stashes.clone()));
    let refs = RowRefs::default();
    // After a Pop or Drop, the row now in its place (the next), else the
    // last (the previous), else the header.
    effect({
        let refs = refs.clone();
        move || {
            let Some(RowFocus::Stash(at)) = store.focus().row.get() else { return };
            let refs = refs.clone();
            after_answer(move || {
                let keys = stashes.with_untracked(|s| s.iter().map(|s| s.id.clone()).collect::<Vec<_>>());
                refs.focus(at_or_last(&keys, at), header);
            });
        }
    });
    // The ages follow the clock, a minute at a time.
    let now = signal(super::stash::unix_now());
    set_interval(std::time::Duration::from_secs(60), move || now.set(super::stash::unix_now()));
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
                    )
                },
            ))
            .child(when(move || stashes.with(Vec::is_empty), || empty_row("No stashes"))),
    )
}

pub fn sidebar() -> impl IntoElement {
    let store = store();
    let local_open = signal(true);
    let remote_open = signal(false);
    let tags_open = signal(false);
    let worktrees_open = signal(true);
    let stashes_open = signal(false);
    let (local_header, stashes_header) = (element_ref(), element_ref());
    let filter = element_ref();
    let prefs = crate::prefs::prefs();
    on_key("alt+mod+f", move |_| {
        if !prefs.shown.get_untracked() {
            filter.focus();
        }
    });

    let count = move |pick: fn(&crate::git::Snapshot) -> usize| move || store.snapshot.with(pick);

    // This window's worktree first, the rest in git's order.
    let worktrees = computed(move || {
        store.snapshot.with(|s| {
            let root = s.root.to_string_lossy();
            let mut list = s.worktrees.clone();
            list.sort_by_key(|w| w.path != root);
            list
        })
    });

    view()
        .w(zpx(t::SIDEBAR_W))
        .flex_shrink_0()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().border)
        .child(
            view()
                .relative()
                .px(zpx(12.0))
                .pt(zpx(12.0))
                .pb(zpx(8.0))
                .child(with_hint(field("Filter", store.filter).pr(zpx(26.0)).element_ref(&filter), "Filter branches (⌘⌥F)"))
                .child(
                    view()
                        .absolute()
                        .right(zpx(18.0))
                        .top(zpx(19.0))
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
                .child(sticky_section(
                    "LOCAL",
                    count(|s| s.local.len()),
                    local_open,
                    Some(local_header),
                    move || {
                        if !store.loaded.get() {
                            return 2.0 * size::LIST_ROW;
                        }
                        let filter = store.filter.get();
                        let n = store.snapshot.with(|s| s.local.iter().filter(|r| matches(&filter, &r.name)).count());
                        (n.max(1) as f32) * size::LIST_ROW
                    },
                    local_list(store, local_header),
                ))
                .child(sticky_section(
                    "REMOTE",
                    count(|s| s.remote.len()),
                    remote_open,
                    None,
                    move || {
                        if !store.loaded.get() {
                            return 2.0 * size::LIST_ROW;
                        }
                        let filter = store.filter.get();
                        let n = store.snapshot.with(|s| s.remote.iter().filter(|r| matches(&filter, &r.name)).count());
                        (n.max(1) as f32) * size::LIST_ROW
                    },
                    ref_list(store, Icon::Cloud, "No remote branches", |s| &s.remote, true),
                ))
                .child(sticky_section(
                    "TAGS",
                    count(|s| s.tags.len()),
                    tags_open,
                    None,
                    move || {
                        if !store.loaded.get() {
                            return 2.0 * size::LIST_ROW;
                        }
                        let filter = store.filter.get();
                        let n = store.snapshot.with(|s| s.tags.iter().filter(|r| matches(&filter, &r.name)).count());
                        (n.max(1) as f32) * size::LIST_ROW
                    },
                    ref_list(store, Icon::Tag, "No tags", |s| &s.tags, false),
                ))
                .child(sticky_section(
                    "WORKTREES",
                    count(|s| s.worktrees.len()),
                    worktrees_open,
                    None,
                    move || {
                        if !store.loaded.get() {
                            return 2.0 * size::LIST_ROW;
                        }
                        (store.snapshot.with(|s| s.worktrees.len()).max(1) as f32) * size::LIST_ROW
                    },
                    loaded(
                        store,
                        view().child(each(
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
                                            branch
                                                .as_deref()
                                                .and_then(|b| s.local.iter().find(|r| r.name == b).map(|r| r.target.clone()))
                                                .or_else(|| {
                                                    if current {
                                                        s.commits.iter().find(|c| c.is_head()).map(|c| c.id.clone())
                                                    } else {
                                                        None
                                                    }
                                                })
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
                                    ),
                                )
                            },
                        )),
                    ),
                ))
                .child(sticky_section(
                    "STASHES",
                    count(|s| s.stashes.len()),
                    stashes_open,
                    Some(stashes_header),
                    move || {
                        if !store.loaded.get() {
                            return 2.0 * size::LIST_ROW;
                        }
                        (store.snapshot.with(|s| s.stashes.len()).max(1) as f32) * size::LIST_ROW
                    },
                    stash_list(store, stashes_header),
                ))
                .child(github::pull_requests(store))
                .child(github::issues(store)),
        )
}
