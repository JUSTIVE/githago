//! A LOCAL branch's menu (right-click or ⌃↩ on its row) and the branch
//! dialogs it shares with the toolbar's Branch (A7,
//! docs/design/everyday-git-1.md): checkout, new branch, rename, delete
//! (a second, red confirm when commits would be lost), upstream; and Solo
//! (docs/design/branch-solo.md), on REMOTE branches' menus too.

use std::fmt::Write as _;
use std::rc::Rc;

use nsh_base::alert_dialog;
use nsh_core::{
    element::desktop::{MenuItem, popup_menu_at},
    prelude::*,
};

use crate::actions::CommitAction;
use crate::find::Solo;
use crate::git::{self, BranchOp, Ref, RefName};
use crate::store::{Check, Prompt, PromptField, Store};

/// "1 commit", "3 commits".
fn commits(n: usize) -> String {
    if n == 1 { "1 commit".to_owned() } else { format!("{n} commits") }
}

/// The branch dialogs' check: git's rules (F7), then a name already
/// taken; `keep` (a rename's own name) is refused too, quietly.
fn branch_check(store: Store, keep: Option<String>) -> Check {
    let taken: Vec<String> = store.snapshot.with_untracked(|s| s.local.iter().map(|r| r.name.clone()).collect());
    Rc::new(move |name: &str| {
        let name = match RefName::Branch.check(name) {
            Ok(name) => name,
            Err(why) => return Some(why),
        };
        if keep.as_deref() == Some(name.as_str()) {
            return Some("That is its name now.".to_owned());
        }
        taken.contains(&name).then(|| format!("A branch named {name} already exists."))
    })
}

/// The local branch `name`, as last read.
fn local(store: Store, name: &str) -> Option<Ref> {
    store.snapshot.with_untracked(|s| s.local.iter().find(|r| r.name == name).cloned())
}

/// The toolbar's Branch (⇧⌘N): a branch at HEAD, checked out.
pub fn ask_new_branch(store: Store) {
    if store.busy.get_untracked() || !store.loaded.get_untracked() {
        return;
    }
    let title = store.snapshot.with_untracked(|s| match &s.head {
        Some(head) => format!("New branch from {head}"),
        None => format!("New branch at {}", s.commits.iter().find(|c| c.is_head()).map_or("HEAD", |c| c.short_id())),
    });
    store.ask(Prompt {
        title,
        confirm: "Create branch",
        fields: vec![PromptField::line("Branch name", "")],
        on_confirm: Rc::new(move |v: Vec<String>| store.new_branch(v[0].clone())),
        note: Some("It is checked out, and your changes come along.".to_owned()),
        check: Some(branch_check(store, None)),
    });
}

/// New branch from `from` (a row's menu): created, not checked out.
fn ask_branch_from(store: Store, from: String) {
    ask_branch_from_at(store, from.clone(), from);
}

/// [`ask_branch_from`] where `from` is a full ref (a tag's), told to the
/// user as `label`.
pub(super) fn ask_branch_from_at(store: Store, label: String, from: String) {
    store.ask(Prompt {
        title: format!("New branch from {label}"),
        confirm: "Create branch",
        fields: vec![PromptField::line("Branch name", "")],
        on_confirm: Rc::new(move |v: Vec<String>| {
            store.branch_op(BranchOp::Create { name: v[0].clone(), from: from.clone(), switch: false });
        }),
        note: None,
        check: Some(branch_check(store, None)),
    });
}

fn ask_rename(store: Store, name: String) {
    let upstream = local(store, &name).and_then(|r| r.upstream);
    store.ask(Prompt {
        title: format!("Rename {name}"),
        confirm: "Rename",
        fields: vec![PromptField::line("Branch name", name.clone())],
        on_confirm: Rc::new({
            let name = name.clone();
            move |v: Vec<String>| store.branch_op(BranchOp::Rename { from: name.clone(), to: v[0].clone() })
        }),
        note: upstream.map(|u| format!("Its upstream stays {u}.")),
        check: Some(branch_check(store, Some(name))),
    });
}

/// Whether a native alert was answered with its "ok" button.
async fn confirmed(alert: nsh_base::AlertDialogOptions) -> bool {
    matches!(alert.show().await, Ok(r) if r.action.as_deref() == Some("ok"))
}

/// Delete (the menu, ⌘⌫ on the row): first the commits only this branch
/// has are counted, at the commits the branch, HEAD and the upstream are
/// on (`git::merged_at`). None: one plain alert naming where they are
/// (HEAD's branch, else the upstream, else both), then the delete: the
/// count proves nothing is lost, and `-d` would refuse a branch merged
/// into HEAD but not pushed to its upstream (it checks only the
/// upstream). Some: the first alert says how many and continues to a
/// second, red one naming them; only its "Delete anyway" deletes with
/// `force`. Either delete is refused when any of the three commits moved
/// while the alerts were open, and removes the ref only at the tip
/// counted (`git::Confirmed`).
pub fn confirm_delete(store: Store, name: String) {
    let Some(branch) = local(store, &name) else { return };
    if branch.is_head || store.busy.get_untracked() {
        return;
    }
    let upstream = branch.upstream.clone().filter(|_| !branch.track.gone);
    let (root, head, remote) = store.snapshot.with_untracked(|s| {
        let remote = upstream.as_ref().is_some_and(|u| s.remote.iter().any(|r| &r.name == u));
        (s.root.clone(), s.head.clone().unwrap_or_else(|| "HEAD".to_owned()), remote)
    });
    spawn(async move {
        let (count_name, count_upstream) = (name.clone(), upstream.clone());
        let counted =
            blocking(move || git::merged_at(&root, &count_name, count_upstream.as_deref())).await.unwrap_or_else(|e| Err(e.to_string()));
        let (merged, tips) = match counted {
            Ok(m) => m,
            Err(e) => {
                store.error.set(Some(format!("Couldn't delete {name}.\n\n{e}").into()));
                return;
            }
        };
        let count = merged.count;
        let on = match (&upstream, count == 0) {
            (_, true) if merged.on_head => head,
            (Some(u), true) if merged.on_upstream => u.clone(),
            (Some(u), true) => format!("{head} and {u}"),
            (Some(u), false) => u.clone(),
            (None, _) => head,
        };
        let stays = match (&upstream, remote) {
            (Some(u), true) => format!(" The remote branch {u} stays."),
            _ => String::new(),
        };
        let (description, button) = if count == 0 {
            (format!("Its commits are all on {on}, so nothing is lost.{stays}"), "Delete")
        } else {
            (format!("It has {} that {} not on {on}.{stays}", commits(count), if count == 1 { "is" } else { "are" }), "Continue…")
        };
        let first =
            alert_dialog().title(format!("Delete branch {name}?")).description(description).cancel("cancel", "Cancel").action("ok", button);
        if !confirmed(first).await {
            return;
        }
        // The delete checks that the branch, HEAD and the upstream are
        // still the commits counted, so the count the alerts named is
        // still the truth (specs/BranchDelete.tla, `Recheck`).
        let expect = Some(git::Confirmed { count, tips });
        if count == 0 {
            store.branch_op(BranchOp::Delete { name, force: false, expect });
            return;
        }
        let lost = if count == 1 {
            "This commit is on no other branch. It is left unreachable, and git deletes it in time. Undo can't bring it back.".to_owned()
        } else {
            format!(
                "These {count} commits are on no other branch. They are left unreachable, and git deletes them in time. Undo can't bring them back."
            )
        };
        let second = alert_dialog()
            .title(format!("Delete {name} and its {} unmerged {}?", count, if count == 1 { "commit" } else { "commits" }))
            .description(lost)
            .cancel("cancel", "Cancel")
            .destructive("ok", "Delete anyway");
        if confirmed(second).await {
            store.branch_op(BranchOp::Delete { name, force: true, expect });
        }
    });
}

/// Whether Merge can be offered now: on a branch, not busy, nothing in
/// progress.
pub fn can_merge(store: Store) -> bool {
    store.snapshot.with_untracked(|s| s.head.is_some()) && !store.busy.get_untracked() && store.operation_untracked().is_none()
}

/// Merge `other` (a local or remote branch) into HEAD's branch (A8): the
/// commits are counted first, then a plain alert says what happens (a
/// fast-forward of N commits, or a merge commit joining N), then the
/// merge. Nothing to merge: one OK. A merge commit over uncommitted
/// changes is refused before git runs, offering `Stash changes…`.
pub fn confirm_merge(store: Store, other: String) {
    if !can_merge(store) {
        return;
    }
    let (root, head, changed, remote) = store.snapshot.with_untracked(|s| {
        (s.root.clone(), s.head.clone().unwrap_or_default(), s.staged.len() + s.unstaged.len(), s.remote.iter().any(|r| r.name == other))
    });
    spawn(async move {
        let at = other.clone();
        let counted = blocking(move || crate::operation::MergePlan::count(&root, &at)).await.unwrap_or_else(|e| Err(e.to_string()));
        let plan = match counted {
            Ok(plan) => plan,
            Err(e) => {
                store.error.set(Some(format!("Couldn't merge {other}.\n\n{e}").into()));
                return;
            }
        };
        let n = commits(plan.commits);
        if plan.commits == 0 {
            let _ = alert_dialog()
                .title(format!("{head} already has {other}"))
                .description(format!("Every commit of {other} is on {head}. Nothing to merge."))
                .action("ok", "OK")
                .show()
                .await;
            return;
        }
        let files = if changed == 1 { "1 changed file".to_owned() } else { format!("{changed} changed files") };
        if !plan.fast_forward && changed > 0 {
            let refused = alert_dialog()
                .title("Commit or stash your changes first")
                .description(format!(
                    "A merge that stops on conflicts can't be aborted cleanly over {} uncommitted {}.",
                    changed,
                    if changed == 1 { "file" } else { "files" }
                ))
                .cancel("cancel", "Cancel")
                .action("ok", "Stash changes…");
            if confirmed(refused).await {
                super::stash::ask_stash(store);
            }
            return;
        }
        let (description, button) = if plan.fast_forward {
            let mut d = format!("{head} moves forward to {other}: {n}, no merge commit. Undo moves it back.");
            if changed > 0 {
                let _ = write!(d, " Your {files} come along. If the merge changes them too, git refuses and nothing changes.");
            }
            (d, "Fast-forward")
        } else {
            let message = if remote { format!("Merge remote-tracking branch '{other}'") } else { format!("Merge branch '{other}'") };
            (
                format!(
                    "A merge commit joins {other}'s {n} into {head}, with the message “{message}”. If they conflict, you resolve them here, or abort."
                ),
                "Merge",
            )
        };
        let alert = alert_dialog()
            .title(format!("Merge {other} into {head}?"))
            .description(description)
            .cancel("cancel", "Cancel")
            .action("ok", button);
        if confirmed(alert).await {
            crate::ui::controls::glide(crate::ui::theme::motion::BASE);
            store.merge(other, plan);
        }
    });
}

/// The menu item that merges `other` into HEAD's branch.
pub fn merge_item(store: Store, other: &str) -> MenuItem {
    let head = store.snapshot.with_untracked(|s| s.head.clone());
    let into = head.clone().unwrap_or_else(|| "HEAD".to_owned());
    let current = head.as_deref() == Some(other);
    let other = other.to_owned();
    MenuItem::new(format!("Merge {other} into {into}…"))
        .disabled(current || !can_merge(store))
        .on_select(move || confirm_merge(store, other.clone()))
}

/// The menu item that solos `solo` (docs/design/branch-solo.md): the
/// history lists only its commits. Ticked while it is the soloed branch;
/// choosing it then leaves it.
pub fn solo_item(store: Store, solo: Solo) -> MenuItem {
    solo_item_named(store, format!("Solo {}", solo.name), solo)
}

/// [`solo_item`] read as `label` (a submenu's entry names the branch alone).
pub fn solo_item_named(store: Store, label: String, solo: Solo) -> MenuItem {
    let on = store.search().solo.with_untracked(|now| now.as_ref() == Some(&solo));
    MenuItem::new(label).checked(on).disabled(!store.loaded.get_untracked()).on_select(move || store.solo(solo.clone()))
}

/// The Upstream submenu: the remote branches of the same name first, then
/// the rest alphabetically, then Unset.
fn upstream_items(store: Store, branch: &Ref, busy: bool) -> Vec<MenuItem> {
    let mut remotes: Vec<String> = store.snapshot.with_untracked(|s| s.remote.iter().map(|r| r.name.clone()).collect());
    if remotes.is_empty() {
        return vec![MenuItem::new("No remote branches").disabled(true)];
    }
    remotes.sort();
    let same = |r: &String| r.split_once('/').is_some_and(|(_, n)| n == branch.name);
    let (first, rest): (Vec<String>, Vec<String>) = remotes.into_iter().partition(same);
    let set = branch.upstream.clone().filter(|_| !branch.track.gone);
    let item = |upstream: String| {
        let name = branch.name.clone();
        MenuItem::new(upstream.clone())
            .checked(set.as_deref() == Some(upstream.as_str()))
            .disabled(busy)
            .on_select(move || store.branch_op(BranchOp::SetUpstream { name: name.clone(), upstream: upstream.clone() }))
    };
    let mut items: Vec<MenuItem> = first.into_iter().map(item).collect();
    if !items.is_empty() && !rest.is_empty() {
        items.push(MenuItem::separator());
    }
    items.extend(rest.into_iter().map(item));
    items.push(MenuItem::separator());
    let name = branch.name.clone();
    items.push(
        MenuItem::new("Unset upstream")
            .disabled(busy || branch.upstream.is_none())
            .on_select(move || store.branch_op(BranchOp::UnsetUpstream { name: name.clone() })),
    );
    items
}

/// The menu of LOCAL branch `name`. It opens while busy, its items
/// disabled.
fn items(store: Store, branch: &Ref) -> Vec<MenuItem> {
    let busy = store.busy.get_untracked();
    let name = branch.name.clone();
    let current = branch.is_head;
    let mut menu = vec![MenuItem::new(format!("Checkout {name}")).disabled(busy || current).on_select({
        let (name, target) = (name.clone(), branch.target.clone());
        move || super::commit_menu::checkout(store, target.clone(), name.clone(), CommitAction::CheckoutBranch(name.clone()))
    })];
    menu.push(solo_item(store, Solo::local(name.clone())));
    menu.push(MenuItem::separator());
    menu.push(MenuItem::new(format!("New branch from {name}…")).disabled(busy).on_select({
        let name = name.clone();
        move || ask_branch_from(store, name.clone())
    }));
    menu.push(MenuItem::new(format!("Rename {name}…")).disabled(busy).on_select({
        let name = name.clone();
        move || ask_rename(store, name.clone())
    }));
    menu.push(MenuItem::new(format!("Delete {name}…")).disabled(busy || current).on_select({
        let name = name.clone();
        move || confirm_delete(store, name.clone())
    }));
    menu.push(MenuItem::separator());
    menu.push(merge_item(store, &name));
    menu.push(MenuItem::separator());
    menu.push(MenuItem::submenu("Upstream", upstream_items(store, branch, busy)));
    menu
}

/// Opens REMOTE branch `name`'s menu at `at`: Solo it, Merge it into
/// HEAD's branch. `done` runs once the menu has closed.
pub fn open_remote(store: Store, name: &str, at: Point<Points>, done: Option<Rc<dyn Fn()>>) {
    let items = vec![solo_item(store, Solo::remote(name)), MenuItem::separator(), merge_item(store, name)];
    let menu = popup_menu_at(items, at);
    spawn(async move {
        menu.await;
        if let Some(done) = done {
            done();
        }
    });
}

/// Opens branch `name`'s menu at `at` (the window's coordinates). `done`
/// runs once the menu has closed (or did not open).
pub fn open(store: Store, name: &str, at: Point<Points>, done: Option<Rc<dyn Fn()>>) {
    let Some(branch) = local(store, name) else {
        if let Some(done) = done {
            done();
        }
        return;
    };
    // Nothing waits for the menu to close.
    let menu = popup_menu_at(items(store, &branch), at);
    spawn(async move {
        menu.await;
        if let Some(done) = done {
            done();
        }
    });
}
