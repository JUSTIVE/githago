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
use crate::git::{Commit, DiffSource};
use crate::store::{Prompt, PromptField, Store};

/// What the menu needs to know that takes a `git` call to find out.
struct Facts {
    rewritable: bool,
    url: Option<String>,
}

/// Opens the menu for `commit` at `at` (the window's coordinates).
pub fn open(store: Store, commit: Commit, at: Point<Points>) {
    let root = store.snapshot.with_untracked(|s| s.root.clone());
    let id = commit.id.clone();
    spawn(async move {
        let facts = blocking(move || Facts { rewritable: actions::rewritable(&root, &id), url: actions::commit_url(&root, &id) }).await;
        let Ok(facts) = facts else { return };
        let _ = popup_menu_at(items(store, &commit, &facts), at);
    });
}

fn short(id: &str) -> &str {
    &id[..id.len().min(7)]
}

/// Asks for one or two lines of text, then acts with them.
fn ask(store: Store, title: String, confirm: &'static str, fields: Vec<PromptField>, then: impl Fn(Vec<String>) + 'static) {
    store.ask(Prompt { title, confirm, fields, on_confirm: Rc::new(then) });
}

fn field(placeholder: &'static str) -> PromptField {
    PromptField { placeholder, initial: String::new(), multiline: false }
}

/// Runs `action` once the user confirms a native alert.
fn confirm(store: Store, id: String, title: String, description: &'static str, button: &'static str, action: CommitAction) {
    spawn(async move {
        let answer = alert_dialog().title(title).description(description).cancel("cancel", "Cancel").destructive("ok", button).show().await;
        if matches!(answer, Ok(r) if r.action.as_deref() == Some("ok")) {
            store.act(id, action);
        }
    });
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
        menu.push(MenuItem::new(format!("Checkout {name}")).on_select(act(CommitAction::CheckoutBranch(name))));
    }
    menu.push(MenuItem::new("Checkout this commit").disabled(is_head && head.is_none()).on_select(act(CommitAction::Checkout)));
    menu.push(MenuItem::separator());
    menu.push(MenuItem::new("Create worktree from this commit").on_select(act(CommitAction::CreateWorktree)));
    menu.push(MenuItem::separator());

    menu.push(MenuItem::new("Create branch here…").on_select({
        let id = id.clone();
        move || {
            let id = id.clone();
            ask(store, format!("New branch at {}", short(&id)), "Create Branch", vec![field("branch name")], move |v| {
                store.act(id.clone(), CommitAction::CreateBranch(v[0].clone()));
            });
        }
    }));
    menu.push(MenuItem::new("Cherry pick commit").disabled(is_head).on_select(act(CommitAction::CherryPick)));
    menu.push(
        MenuItem::new(format!("Rebase {branch} onto this commit"))
            .disabled(head.is_none() || is_head)
            .on_select(act(CommitAction::RebaseOnto)),
    );
    menu.push(MenuItem::submenu(
        format!("Reset {branch} to this commit"),
        [
            MenuItem::new("Soft – keep all changes").on_select(act(CommitAction::Reset(ResetMode::Soft))),
            MenuItem::new("Mixed – keep working copy but reset index").on_select(act(CommitAction::Reset(ResetMode::Mixed))),
            MenuItem::new("Hard – discard all changes…").on_select({
                let id = id.clone();
                let branch = branch.clone();
                move || {
                    confirm(
                        store,
                        id.clone(),
                        format!("Reset {branch} to {} and discard all changes?", short(&id)),
                        "Uncommitted changes and the commits after this one are thrown away.",
                        "Reset",
                        CommitAction::Reset(ResetMode::Hard),
                    );
                }
            }),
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
                    PromptField { placeholder: "commit summary", initial: subject, multiline: false },
                    PromptField { placeholder: "description", initial: body, multiline: true },
                ];
                ask(store, format!("Edit message of {}", short(&id)), "Save", fields, move |v| {
                    store.act(id.clone(), CommitAction::Reword(crate::git::message(&v[0], &v[1])));
                });
            });
        }
    }));
    menu.push(MenuItem::new("Drop commit…").disabled(!facts.rewritable).on_select({
        let id = id.clone();
        move || {
            confirm(
                store,
                id.clone(),
                format!("Drop commit {}?", short(&id)),
                "Its changes are removed from the branch, and the commits after it are rewritten.",
                "Drop",
                CommitAction::Drop,
            );
        }
    }));
    menu.push(MenuItem::new("Move commit up").disabled(!facts.rewritable || is_head).on_select(act(CommitAction::MoveUp)));
    menu.push(MenuItem::new("Move commit down").disabled(!facts.rewritable || is_root).on_select(act(CommitAction::MoveDown)));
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
            ask(store, format!("New tag at {}", short(&id)), "Create Tag", vec![field("tag name")], move |v| {
                store.act(id.clone(), CommitAction::CreateTag(v[0].clone()));
            });
        }
    }));
    menu.push(MenuItem::new("Create annotated tag here…").on_select(move || {
        let id = id.clone();
        let fields = vec![field("tag name"), PromptField { placeholder: "message", initial: String::new(), multiline: true }];
        ask(store, format!("New annotated tag at {}", short(&id)), "Create Tag", fields, move |v| {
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
