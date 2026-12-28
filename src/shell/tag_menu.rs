//! A tag's menu (docs/design/tag-menu.md): right-click on its chip in the
//! history, or ⌃↩ on its TAGS row. Checkout (detached), Solo, New branch,
//! Compare, Push to a remote, Delete (an alert; here, or here and on the
//! push remote), and Copy. The delete is one undo step that restores the
//! tag. Nothing here waits for the network: whether a remote has the tag
//! is a cache the store warms in the background.

use std::rc::Rc;

use nsh_base::alert_dialog;
use nsh_core::{
    element::desktop::{MenuItem, popup_menu_at},
    prelude::*,
};

use crate::actions::CommitAction;
use crate::find::Solo;
use crate::git::{self, DiffSource, TagFacts};
use crate::store::{RemoteTag, Store};

fn short(id: &str) -> &str {
    &id[..id.len().min(7)]
}

/// `“Release 1.2.0”`, cut to 60 characters with `…`.
fn quoted(subject: &str) -> String {
    let cut: String = subject.chars().take(60).collect();
    if cut.chars().count() < subject.chars().count() { format!("“{}…”", cut.trim_end()) } else { format!("“{subject}”") }
}

/// Opens tag `name`'s menu at `at` (the window's coordinates). `done` runs
/// once the menu has closed (or did not open). The first menu of a tab
/// starts reading what the remotes have; it opens without that.
pub fn open(store: Store, name: &str, at: Point<Points>, done: Option<Rc<dyn Fn()>>) {
    let (root, head) = store.snapshot.with_untracked(|s| (s.root.clone(), s.head.clone()));
    let name = name.to_owned();
    store.warm_remote_tags();
    spawn(async move {
        let facts = blocking(move || git::tag_facts(&root, &name, head.as_deref())).await;
        // A tag that vanished since the list was read: no menu, and the
        // next read removes its row.
        if let Ok(Ok(facts)) = facts {
            popup_menu_at(items(store, &facts), at).await;
        }
        if let Some(done) = done {
            done();
        }
    });
}

/// ⌘⌫ on a TAGS row, and the menu's Delete: the alert for tag `name`.
pub fn delete_named(store: Store, name: String) {
    if store.busy.get_untracked() {
        return;
    }
    let (root, head) = store.snapshot.with_untracked(|s| (s.root.clone(), s.head.clone()));
    spawn(async move {
        if let Ok(Ok(facts)) = blocking(move || git::tag_facts(&root, &name, head.as_deref())).await {
            confirm_delete(store, facts);
        }
    });
}

/// The menu of the tag `f` describes. It opens while busy, its items
/// disabled but the Copy ones.
fn items(store: Store, f: &TagFacts) -> Vec<MenuItem> {
    let busy = store.busy.get_untracked();
    let loaded = store.loaded.get_untracked();
    let name = f.name.clone();
    let commit = f.commit.clone();
    let on_commit = commit.is_some();
    let mut menu = Vec::new();
    if f.annotated && !f.subject.is_empty() {
        menu.push(MenuItem::new(quoted(&f.subject)).disabled(true));
        menu.push(MenuItem::separator());
    }

    // Already there: HEAD is detached at the tag's commit. Waits while an
    // operation (a merge, a rebase) is in progress.
    let here = store.snapshot.with_untracked(|s| s.head.is_none() && s.head_id.is_some() && s.head_id == commit);
    menu.push(
        MenuItem::new(format!("Checkout {name}")).disabled(busy || !on_commit || here || store.operation_untracked().is_some()).on_select(
            {
                let (name, commit) = (name.clone(), commit.clone());
                move || {
                    if let Some(commit) = commit.clone() {
                        super::commit_menu::checkout(store, commit, name.clone(), CommitAction::CheckoutTag(name.clone()));
                    }
                }
            },
        ),
    );
    let solo = Solo::tag(name.clone());
    let soloed = store.search().solo.with_untracked(|now| now.as_ref() == Some(&solo));
    menu.push(
        MenuItem::new(format!("Solo {name}"))
            .checked(soloed)
            .disabled(busy || !loaded || !on_commit)
            .on_select(move || store.solo(solo.clone())),
    );
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new(format!("New branch from {name}…")).disabled(busy || !on_commit).on_select({
        let name = name.clone();
        move || super::branch_menu::ask_branch_from_at(store, name.clone(), format!("refs/tags/{name}"))
    }));
    menu.push(MenuItem::new(format!("Compare {name} against working directory")).disabled(busy || !on_commit).on_select({
        let commit = commit.clone();
        move || {
            if let Some(commit) = commit.clone() {
                store.open_diff(DiffSource::AgainstWorkTree(commit));
            }
        }
    }));
    menu.push(MenuItem::separator());

    menu.extend(push_items(store, f, busy));
    menu.push(MenuItem::new(format!("Delete {name}…")).disabled(busy).on_select({
        let facts = f.clone();
        move || confirm_delete(store, facts.clone())
    }));
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new("Copy tag name").on_select({
        let name = name.clone();
        move || drop(set_clipboard_text(name.clone()))
    }));
    if f.annotated {
        let message = f.message.clone();
        menu.push(MenuItem::new("Copy tag message").on_select(move || drop(set_clipboard_text(message.clone()))));
    }
    menu
}

/// Push to each remote, by what the last read of the remotes says: plain
/// while unknown or absent, ✓ and disabled when it has this tag, disabled
/// and saying so when it has another of the name. One remote: an item;
/// more: a submenu, the push remote first.
fn push_items(store: Store, f: &TagFacts, busy: bool) -> Vec<MenuItem> {
    let name = &f.name;
    let item = |remote: &str, label: String| {
        let (remote, name, oid) = (remote.to_owned(), name.clone(), f.object.clone());
        match store.remote_tag(&remote, &name) {
            RemoteTag::Has(held) if held == oid => MenuItem::new(label).checked(true).disabled(true),
            RemoteTag::Has(_) => MenuItem::new(format!("{remote} has a different {name}")).disabled(true),
            _ => MenuItem::new(label).disabled(busy).on_select(move || store.push_tag(remote.clone(), name.clone(), oid.clone())),
        }
    };
    match f.remotes.as_slice() {
        [] => vec![MenuItem::new(format!("Push {name}")).disabled(true)],
        [one] => vec![item(one, format!("Push {name} to {one}"))],
        many => {
            let entries: Vec<MenuItem> = many.iter().map(|r| item(r, r.clone())).collect();
            vec![MenuItem::submenu(format!("Push {name} to"), entries)]
        }
    }
}

/// How the alert's answer reads.
enum Answer {
    Here,
    HereAndThere,
}

/// The delete alert (docs/design/tag-menu.md, section 3.4): the tag's
/// commit, and whether the push remote has it too. The local delete is
/// plain, not red: Undo brings the tag back. The remote one is red: it
/// can't be undone. Return is the safe button.
fn confirm_delete(store: Store, f: TagFacts) {
    let name = f.name.clone();
    let target = match (&f.commit, f.summary.is_empty()) {
        (Some(c), false) => format!("It points at {} {}.", short(c), quoted(&f.summary)),
        (Some(c), true) => format!("It points at {}.", short(c)),
        (None, _) => format!("It points at {}.", short(&f.object)),
    };
    let remote = f.remotes.first().cloned();
    let state = remote.as_ref().map(|r| store.remote_tag(r, &name));
    // The remote delete is offered only for the very tag held here (the
    // delete there is leased to it) or when the remote's content is not
    // known; a different tag of the name there is never touched.
    let (description, there) = match (&remote, state) {
        (Some(r), Some(RemoteTag::Has(held))) if held == f.object => (
            format!(
                "{target} {r} has it too: deleting it there affects everyone who fetches from {r}, and Undo can't bring it back there."
            ),
            true,
        ),
        (Some(r), Some(RemoteTag::Has(_))) => {
            (format!("{target} {r} has a different {name}, which stays. Undo brings back the tag here."), false)
        }
        (Some(r), Some(RemoteTag::Unknown)) => {
            (format!("{target} If {r} has it too, it can be deleted there as well; Undo brings back only the tag here."), true)
        }
        _ => (format!("{target} Undo brings it back."), false),
    };
    spawn(async move {
        let mut alert = alert_dialog().title(format!("Delete tag {name}?")).description(description).cancel("cancel", "Cancel");
        alert = if there {
            let r = remote.clone().unwrap_or_default();
            alert.action("here", "Delete here").destructive("there", format!("Delete here and on {r}"))
        } else {
            alert.action("here", "Delete")
        };
        let answer = match alert.show().await {
            Ok(r) => match r.action.as_deref() {
                Some("here") => Answer::Here,
                Some("there") => Answer::HereAndThere,
                _ => return,
            },
            Err(_) => return,
        };
        let remote = matches!(answer, Answer::HereAndThere).then_some(remote).flatten();
        store.delete_tag(name, f.object, remote);
    });
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn a_subject_is_quoted_and_cut_at_sixty() {
        assert_eq!(quoted("Release 1.2.0"), "“Release 1.2.0”");
        let long = "x".repeat(80);
        assert_eq!(quoted(&long), format!("“{}…”", "x".repeat(60)));
    }
}
