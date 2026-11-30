//! The left pane: branches, remotes, tags, worktrees and stashes, under a
//! filter. A ref selects its commit in the history.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::git::Ref;
use crate::shell::github;
use crate::store::{Store, store};
use crate::ui::controls::{empty_row, field, section, sidebar_row, skeleton, skeleton_bar, with_hint};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self as t, size, typography::Type};

fn matches(filter: &str, name: &str) -> bool {
    filter.is_empty() || name.to_lowercase().contains(&filter.to_lowercase())
}

/// Two skeleton rows, for a section before the first read.
pub(super) fn skeleton_list() -> impl IntoElement {
    skeleton(view().children([0.6, 0.42].map(|w| {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .h(px(size::LIST_ROW))
            .px(px(12.0))
            .child(view().size(px(size::GLYPH_SM)).rounded_full().bg(t::skeleton))
            .child(skeleton_bar(percentage(w)))
    })))
}

/// Shows `list` once the repository has been read; skeletons before.
fn loaded(store: Store, list: impl IntoElement + 'static) -> impl IntoElement {
    view()
        .child(view().style_when(move || !store.loaded.get(), Styled::hidden).child(list))
        .child(when(move || !store.loaded.get(), skeleton_list))
}

/// The refs of one kind that pass the filter. A press selects the commit
/// a ref points at and scrolls the history to it.
fn ref_list(store: Store, glyph: Icon, none: &'static str, pick: fn(&crate::git::Snapshot) -> &Vec<Ref>) -> impl IntoElement {
    let items = computed(move || {
        let filter = store.filter.get();
        store.snapshot.with(|s| pick(s).iter().filter(|r| matches(&filter, &r.name)).cloned().collect::<Vec<_>>())
    });
    let selected_id = computed(move || store.selected.get().and_then(|i| store.commit_at(i)).map(|c| c.id));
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
                    sidebar_row(
                        glyph,
                        r.name.clone(),
                        r.is_head,
                        move || selected_id.with(|s| s.as_deref() == Some(mine.as_str())),
                        move || {
                            if let Some(row) = store.row_of(&target) {
                                store.select_and_reveal(row);
                            }
                        },
                    )
                },
            ))
            .child(when(move || items.with(Vec::is_empty), move || empty_row(none))),
    )
}

pub fn sidebar() -> impl IntoElement {
    let store = store();
    let local_open = signal(true);
    let remote_open = signal(false);
    let tags_open = signal(false);
    let worktrees_open = signal(true);
    let stashes_open = signal(false);
    let filter = element_ref();
    on_key("alt+mod+f", move |_| filter.focus());

    let count = move |pick: fn(&crate::git::Snapshot) -> usize| move || store.snapshot.with(pick);

    let worktrees = computed(move || store.snapshot.with(|s| s.worktrees.clone()));
    let stashes = computed(move || store.snapshot.with(|s| s.stashes.clone()));

    view()
        .w(px(t::SIDEBAR_W))
        .flex_shrink_0()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().border)
        .child(
            view()
                .relative()
                .px_3()
                .pt_3()
                .pb_2()
                .child(with_hint(field("Filter", store.filter).pr(px(26.0)).element_ref(&filter), "Filter branches (⌘⌥F)"))
                .child(
                    view()
                        .absolute()
                        .right(px(18.0))
                        .top(px(19.0))
                        .text_color(move || theme().muted_foreground)
                        .accessibility_elements_hidden(true)
                        .child(icon(Icon::Search, size::GLYPH_SM)),
                ),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .pb_3()
                    .child(section(
                        "LOCAL",
                        count(|s| s.local.len()),
                        local_open,
                        ref_list(store, Icon::Branch, "No branches", |s| &s.local),
                    ))
                    .child(section(
                        "REMOTE",
                        count(|s| s.remote.len()),
                        remote_open,
                        ref_list(store, Icon::Cloud, "No remote branches", |s| &s.remote),
                    ))
                    .child(section("TAGS", count(|s| s.tags.len()), tags_open, ref_list(store, Icon::Tag, "No tags", |s| &s.tags)))
                    .child(section(
                        "WORKTREES",
                        count(|s| s.worktrees.len()),
                        worktrees_open,
                        loaded(
                            store,
                            view().child(each(
                                worktrees,
                                |w: &crate::git::Worktree| w.path.clone(),
                                move |w, _| {
                                    let w = w.get_untracked();
                                    let folder = w.path.rsplit('/').next().unwrap_or_default().to_owned();
                                    let current = store.snapshot.with_untracked(|s| s.root.to_string_lossy() == w.path);
                                    let path = w.path.clone();
                                    sidebar_row(Icon::Worktree, w.branch.unwrap_or_else(|| "detached".into()), current, || false, move || {
                                        let _ = reveal_path(std::path::PathBuf::from(path.clone()));
                                    })
                                    .child(Type::Meta.apply(text(folder)).truncate().max_w(px(80.0)))
                                },
                            )),
                        ),
                    ))
                    .child(section(
                        "STASHES",
                        count(|s| s.stashes.len()),
                        stashes_open,
                        loaded(
                            store,
                            view()
                                .child(each(
                                    stashes,
                                    |s: &crate::git::Stash| s.name.clone(),
                                    |s, _| {
                                        let s = s.get_untracked();
                                        sidebar_row(Icon::Archive, s.message, false, || false, || {})
                                    },
                                ))
                                .child(when(move || stashes.with(Vec::is_empty), || empty_row("No stashes"))),
                        ),
                    ))
                    .child(github::pull_requests(store))
                    .child(github::issues(store)),
            ),
        )
}
