//! The left pane: branches, remotes, tags, worktrees and stashes.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::git::Ref;
use crate::shell::github;
use crate::store::{Store, store};
use crate::ui::controls::{field, section, sidebar_row};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme as t;

fn matches(filter: &str, name: &str) -> bool {
    filter.is_empty() || name.to_lowercase().contains(&filter.to_lowercase())
}

/// The refs of one kind that pass the filter.
fn ref_list(store: Store, glyph: Icon, pick: fn(&crate::git::Snapshot) -> &Vec<Ref>) -> impl IntoElement {
    let items = computed(move || {
        let filter = store.filter.get();
        store.snapshot.with(|s| pick(s).iter().filter(|r| matches(&filter, &r.name)).cloned().collect::<Vec<_>>())
    });
    view().child(each(
        items,
        |r: &Ref| r.name.clone(),
        move |r, _| {
            let r = r.get_untracked();
            sidebar_row(glyph, r.name.clone(), r.is_head)
                .child(when(move || r.is_head, || view().size(px(7.0)).rounded_full().bg(move || theme().primary)))
        },
    ))
}

pub fn sidebar() -> impl IntoElement {
    let store = store();
    let local_open = signal(true);
    let remote_open = signal(false);
    let tags_open = signal(false);
    let worktrees_open = signal(true);
    let stashes_open = signal(false);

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
                .p_2()
                .gap_2()
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    text(move || {
                        let n = store.snapshot.with(|s| s.local.len() + s.remote.len());
                        format!("viewing {n}")
                    })
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    view()
                        .relative()
                        .child(field("filter (⌘⌥F)", store.filter).pr(px(26.0)))
                        .child(
                            view()
                                .absolute()
                                .right(px(6.0))
                                .top(px(5.0))
                                .text_color(move || theme().muted_foreground)
                                .child(icon(Icon::Search, 15.0)),
                        ),
                ),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .child(section(
                        Icon::Laptop,
                        "LOCAL",
                        count(|s| s.local.len()),
                        local_open,
                        ref_list(store, Icon::Branch, |s| &s.local),
                    ))
                    .child(section(
                        Icon::Cloud,
                        "REMOTE",
                        count(|s| s.remote.len()),
                        remote_open,
                        ref_list(store, Icon::Branch, |s| &s.remote),
                    ))
                    .child(section(
                        Icon::Tag,
                        "TAGS",
                        count(|s| s.tags.len()),
                        tags_open,
                        ref_list(store, Icon::Tag, |s| &s.tags),
                    ))
                    .child(section(
                        Icon::Worktree,
                        "WORKTREES",
                        count(|s| s.worktrees.len()),
                        worktrees_open,
                        view().child(each(
                            worktrees,
                            |w: &crate::git::Worktree| w.path.clone(),
                            move |w, _| {
                                let w = w.get_untracked();
                                let folder = w.path.rsplit('/').next().unwrap_or_default().to_owned();
                                let current = store.snapshot.with_untracked(|s| s.root.to_string_lossy() == w.path);
                                sidebar_row(Icon::Branch, w.branch.unwrap_or_else(|| "detached".into()), current)
                                    .child(icon(Icon::Folder, 12.0).text_color(move || theme().muted_foreground))
                                    .child(text(folder).text_sm().text_color(move || theme().muted_foreground))
                            },
                        )),
                    ))
                    .child(section(
                        Icon::Archive,
                        "STASHES",
                        count(|s| s.stashes.len()),
                        stashes_open,
                        view().child(each(
                            stashes,
                            |s: &crate::git::Stash| s.name.clone(),
                            |s, _| {
                                let s = s.get_untracked();
                                sidebar_row(Icon::Archive, s.message, false)
                            },
                        )),
                    ))
                    .child(github::pull_requests(store))
                    .child(github::issues(store)),
            ),
        )

}
