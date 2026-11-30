//! The history's context menu: the native menu of what can be done with a
//! commit, opened by a right click on its row.

use std::rc::Rc;

use nsh_base::alert_dialog;
use nsh_core::{
    element::desktop::{MenuItem, popup_menu_at},
    file_dialog::SaveDialog,
    prelude::*,
};

use crate::actions::{self, CommitAction, ResetMode};
use crate::git::{Commit, DiffSource, RefName};
use crate::store::{Prompt, PromptField, Store};

/// What the menu needs to know that takes a `git` call to find out.
struct Facts {
    rewritable: bool,
    url: Option<String>,
    /// The commits on HEAD after this one: what a reset, rebase or
    /// rewrite of it touches.
    after: usize,
}

/// Opens the menu for `commit` at `at` (the window's coordinates).
pub fn open(store: Store, commit: Commit, at: Point<Points>) {
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    let id = commit.id.clone();
    spawn(async move {
        let facts = blocking(move || Facts {
            rewritable: actions::rewritable(&root, &id),
            url: actions::commit_url(&root, &id),
            after: actions::commits_after(&root, &id).unwrap_or(0),
        })
        .await;
        let Ok(facts) = facts else { return };
        let _ = popup_menu_at(items(store, &commit, &facts), at);
    });
}

fn short(id: &str) -> &str {
    &id[..id.len().min(7)]
}

/// "1 commit", "3 commits".
fn commits(n: usize) -> String {
    if n == 1 { "1 commit".to_owned() } else { format!("{n} commits") }
}

/// "it and the 2 commits after it get", or "it gets" for the newest.
fn rewritten(after: usize) -> String {
    match after {
        0 => "it gets a new id".to_owned(),
        n => format!("it and the {} after it get new ids", commits(n)),
    }
}

/// Asks for a ref's name (and a message), then acts with them; the name
/// is checked as it is typed.
fn ask(store: Store, title: String, confirm: &'static str, fields: Vec<PromptField>, kind: RefName, then: impl Fn(Vec<String>) + 'static) {
    let check: fn(&str) -> Option<String> = match kind {
        RefName::Branch => |name| RefName::Branch.check(name).err(),
        RefName::Tag => |name| RefName::Tag.check(name).err(),
    };
    store.ask(Prompt { title, confirm, fields, on_confirm: Rc::new(then), note: None, check: Some(check) });
}

fn field(placeholder: &'static str) -> PromptField {
    PromptField { placeholder, initial: String::new(), multiline: false }
}

/// How a confirm's button reads: red for what loses work or rewrites
/// history, plain for what git itself guards.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Risk {
    Destructive,
    Guarded,
}

/// Runs `action` once the user confirms a native alert that names what
/// changes.
fn confirm(store: Store, id: String, title: String, description: String, button: &'static str, risk: Risk, action: CommitAction) {
    spawn(async move {
        let alert = alert_dialog().title(title).description(description).cancel("cancel", "Cancel");
        let alert = match risk {
            Risk::Destructive => alert.destructive("ok", button),
            Risk::Guarded => alert.action("ok", button),
        };
        let answer = alert.show().await;
        if matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
            store.act(id, action);
        }
    });
}

/// A checkout: straight away on a clean tree; with changes, a confirm
/// first that says git carries them over or refuses.
fn checkout(store: Store, id: String, target: String, action: CommitAction) {
    let changed = store.snapshot.with_untracked(|s| s.staged.len() + s.unstaged.len());
    if changed == 0 {
        store.act(id, action);
        return;
    }
    let files = if changed == 1 { "1 changed file".to_owned() } else { format!("{changed} changed files") };
    confirm(
        store,
        id,
        format!("Check out {target} with uncommitted changes?"),
        format!(
            "Your {files} come along to {target}. If {target} changes any of them too, git refuses the checkout and nothing changes."
        ),
        "Check out",
        Risk::Guarded,
        action,
    );
}

fn items(store: Store, commit: &Commit, facts: &Facts) -> Vec<MenuItem> {
    let id = commit.id.clone();
    let head = store.snapshot.with_untracked(|s| s.head.clone());
    let is_head = commit.refs.iter().any(|r| r.starts_with("HEAD"));
    let is_root = commit.parents.is_empty();
    let branch = head.clone().unwrap_or_else(|| "HEAD".to_owned());
    let local_here: Vec<String> = store.snapshot.with_untracked(|s| {
        s.local.iter().filter(|r| r.target == id && Some(&r.name) != head.as_ref()).map(|r| r.name.clone()).collect()
    });
    let act = move |action: CommitAction| {
        let id = id.clone();
        move || store.act(id.clone(), action.clone())
    };
    let id = commit.id.clone();

    let mut menu = Vec::new();
    for name in local_here {
        let id = id.clone();
        menu.push(MenuItem::new(format!("Checkout {name}")).on_select(move || {
            checkout(store, id.clone(), name.clone(), CommitAction::CheckoutBranch(name.clone()));
        }));
    }
    menu.push(MenuItem::new("Checkout this commit").disabled(is_head && head.is_none()).on_select({
        let id = id.clone();
        move || checkout(store, id.clone(), short(&id).to_owned(), CommitAction::Checkout)
    }));
    menu.push(MenuItem::separator());
    menu.push(MenuItem::new("Create worktree from this commit").on_select(act(CommitAction::CreateWorktree)));
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new("Create branch here…").on_select({
        let id = id.clone();
        move || {
            let id = id.clone();
            ask(store, format!("New branch at {}", short(&id)), "Create branch", vec![field("Branch name")], RefName::Branch, move |v| {
                store.act(id.clone(), CommitAction::CreateBranch(v[0].clone()));
            });
        }
    }));
    menu.push(MenuItem::new("Cherry pick commit").disabled(is_head).on_select(act(CommitAction::CherryPick)));
    let after = facts.after;
    menu.push(MenuItem::new(format!("Rebase {branch} onto this commit")).disabled(head.is_none() || is_head).on_select({
        let id = id.clone();
        let branch = branch.clone();
        move || {
            confirm(
                store,
                id.clone(),
                format!("Rebase {branch} onto {}?", short(&id)),
                format!(
                    "{branch}'s commits that {} doesn't have are replayed on top of it and get new ids. Uncommitted changes are set aside and put back; on a conflict the rebase is undone.",
                    short(&id)
                ),
                "Rebase",
                Risk::Destructive,
                CommitAction::RebaseOnto,
            );
        }
    }));
    let reset = |mode: ResetMode, title: String, description: String, button: &'static str| {
        let id = id.clone();
        move || confirm(store, id.clone(), title.clone(), description.clone(), button, Risk::Destructive, CommitAction::Reset(mode))
    };
    let leaving = if after == 0 { "No commits leave".to_owned() } else { format!("The {} after it leave", commits(after)) };
    menu.push(MenuItem::submenu(
        format!("Reset {branch} to this commit"),
        [
            MenuItem::new("Soft – keep all changes").on_select(reset(
                ResetMode::Soft,
                format!("Reset {branch} to {}, keeping all changes?", short(&id)),
                format!("{leaving} {branch}; their changes stay staged. Undo puts them back."),
                "Reset",
            )),
            MenuItem::new("Mixed – keep working copy but reset index").on_select(reset(
                ResetMode::Mixed,
                format!("Reset {branch} to {}, keeping the working copy?", short(&id)),
                format!("{leaving} {branch}; their changes and yours stay in the working copy, all unstaged. Undo puts the commits back."),
                "Reset",
            )),
            MenuItem::new("Hard – discard all changes…").on_select(reset(
                ResetMode::Hard,
                format!("Reset {branch} to {} and discard all changes?", short(&id)),
                format!(
                    "Uncommitted changes are thrown away, and cannot be brought back. {leaving} {branch}; Undo can put the commits back."
                ),
                "Reset",
            )),
        ],
    ));
    menu.push(MenuItem::new("Revert commit").on_select(act(CommitAction::Revert)));
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new("Edit commit message…").disabled(!facts.rewritable).on_select({
        let id = id.clone();
        let summary = commit.summary.clone();
        move || {
            let id = id.clone();
            let root = store.snapshot.with_untracked(|s| s.root.clone());
            let summary = summary.clone();
            spawn(async move {
                let lookup = id.clone();
                let message = blocking(move || crate::git::CommitDetail::load(&root, &lookup, None).map(|d| d.message))
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or(summary);
                let (subject, body) = crate::git::split_message(&message);
                let fields = vec![
                    PromptField { placeholder: "Commit summary", initial: subject, multiline: false },
                    PromptField { placeholder: "Description", initial: body, multiline: true },
                ];
                // The dialog is the confirm: it says what Save rewrites.
                let act_id = id.clone();
                store.ask(Prompt {
                    title: format!("Edit message of {}", short(&id)),
                    confirm: "Save",
                    fields,
                    on_confirm: Rc::new(move |v: Vec<String>| {
                        store.act(act_id.clone(), CommitAction::Reword(crate::git::message(&v[0], &v[1])));
                    }),
                    note: Some(format!("Saving rewrites this commit: {}.", rewritten(after))),
                    check: None,
                });
            });
        }
    }));
    menu.push(MenuItem::new("Drop commit…").disabled(!facts.rewritable).on_select({
        let id = id.clone();
        let branch = branch.clone();
        move || {
            let and_after = match after {
                0 => String::new(),
                n => format!(", and the {} after it are rewritten with new ids", commits(n)),
            };
            confirm(
                store,
                id.clone(),
                format!("Drop commit {}?", short(&id)),
                format!("Its changes are removed from {branch}{and_after}. Undo puts it back."),
                "Drop",
                Risk::Destructive,
                CommitAction::Drop,
            );
        }
    }));
    let mover = |action: CommitAction, title: &'static str, swap: &'static str, touched: String| {
        let id = id.clone();
        move || {
            confirm(
                store,
                id.clone(),
                format!("Move commit {} {title}?", short(&id)),
                format!("It swaps places with {swap}; {touched}. Undo puts them back."),
                "Move",
                Risk::Destructive,
                action.clone(),
            );
        }
    };
    menu.push(
        MenuItem::new("Move commit up")
            .disabled(!facts.rewritable || is_head)
            .on_select(mover(CommitAction::MoveUp, "up", "the commit after it", rewritten(after))),
    );
    menu.push(
        MenuItem::new("Move commit down")
            .disabled(!facts.rewritable || is_root)
            .on_select(mover(
                CommitAction::MoveDown,
                "down",
                "its parent",
                match after {
                    0 => "both get new ids".to_owned(),
                    n => format!("both and the {} after it get new ids", commits(n)),
                },
            )),
    );
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new("Copy commit sha").on_select({
        let id = id.clone();
        move || set_clipboard(id.clone())
    }));
    if let Some(url) = facts.url.clone() {
        menu.push(MenuItem::new("Copy link to this commit on remote: origin").on_select(move || set_clipboard(url.clone())));
    }
    menu.push(MenuItem::new("Create patch from commit…").on_select({
        let id = id.clone();
        let summary = commit.summary.clone();
        move || {
            let id = id.clone();
            let mut dialog = SaveDialog::default();
            dialog.file_name = Some(format!("{}-{}.patch", short(&id), slug(&summary)));
            dialog.title = Some("Save patch".to_owned());
            spawn(async move {
                if let Ok(Some(path)) = pick_save_path(dialog).await {
                    store.act(id, CommitAction::SavePatch(path));
                }
            });
        }
    }));
    menu.push(MenuItem::separator());
    menu.push(MenuItem::new("Compare commit against working directory").on_select({
        let id = id.clone();
        move || store.open_diff(DiffSource::AgainstWorkTree(id.clone()))
    }));
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new("Create tag here…").on_select({
        let id = id.clone();
        move || {
            let id = id.clone();
            ask(store, format!("New tag at {}", short(&id)), "Create tag", vec![field("Tag name")], RefName::Tag, move |v| {
                store.act(id.clone(), CommitAction::CreateTag(v[0].clone()));
            });
        }
    }));
    menu.push(MenuItem::new("Create annotated tag here…").on_select(move || {
        let id = id.clone();
        let fields = vec![field("Tag name"), PromptField { placeholder: "Message", initial: String::new(), multiline: true }];
        ask(store, format!("New annotated tag at {}", short(&id)), "Create tag", fields, RefName::Tag, move |v| {
            store.act(id.clone(), CommitAction::CreateAnnotatedTag { name: v[0].clone(), message: v[1].clone() });
        });
    }));
    menu
}

/// A file-name-safe form of a commit summary, as `git format-patch` makes.
fn slug(summary: &str) -> String {
    let words: Vec<String> = summary
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(8)
        .map(str::to_lowercase)
        .collect();
    words.join("-")
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugs() {
        assert_eq!(super::slug("Fix: the README's typo!"), "fix-the-readme-s-typo");
    }
}
