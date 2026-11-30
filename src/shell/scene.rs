//! Debug builds only: `GITHAGO_SCENE` opens the window in a given state,
//! so a screenshot (`scripts/shot.sh`) can show it without clicking.
//!
//! | value | shows |
//! |---|---|
//! | `history` (or unset) | the history and the work in progress |
//! | `commit` | the newest commit selected, its details on the right |
//! | `diff` | the first changed file's diff, or else the newest commit's |
//! | `split` | the same diff, side by side |
//! | `prompt` | the new-branch dialog |
//! | `prompt-error` | the new-branch dialog with a name git would refuse: its inline error |
//! | `error` | the error bar |
//! | `load-error` | the error bar, as a failed read of the repository leaves it |
//! | `loading` | a load in flight for good: the Refresh glyph turning |
//! | `first-load` | the first read held for good: the skeletons |
//! | `wip` | the work in progress selected (shoot a repository with changes) |
//! | `empty-window` | no repository open |
//! | `empty-repo` | the history (shoot a fresh `git init`: "No commits yet") |

use std::time::Duration;

use nsh_base::DiffLayout;
use nsh_core::prelude::*;

use crate::git::DiffSource;
use crate::store::{Prompt, PromptField, Store};

/// Before the workspace is made: whether to start with no tabs
/// (`empty-window`). `first-load` holds the first read for good.
pub fn prepare() -> bool {
    match std::env::var("GITHAGO_SCENE").as_deref() {
        Ok("empty-window") => true,
        Ok("first-load") => {
            // Never released: the read waits after reading, the panes stay
            // as before any read.
            std::mem::forget(crate::store::load_hold::hold_next());
            false
        }
        _ => false,
    }
}

pub fn apply(store: Store) {
    let Ok(scene) = std::env::var("GITHAGO_SCENE") else { return };
    // Once the repository has been read.
    set_timeout(Duration::from_millis(1500), move || match scene.as_str() {
        "commit" => store.select_row(Some(0)),
        "diff" | "split" => {
            if scene == "split" {
                store.diff_layout.set(DiffLayout::Split);
            }
            let file = store.snapshot.with_untracked(|s| {
                s.unstaged.first().map(|f| (f.clone(), false)).or_else(|| s.staged.first().map(|f| (f.clone(), true)))
            });
            match file {
                Some((f, staged)) => store.open_diff(DiffSource::of_file(&f, staged)),
                None => {
                    if let Some(c) = store.commit_at(0) {
                        store.select(Some(c.id.clone()));
                        store.open_diff(DiffSource::Commit { id: c.id, parent: c.parents.first().cloned(), path: None });
                    }
                }
            }
        }
        "prompt" | "prompt-error" => store.ask(Prompt {
            title: "New branch at HEAD".to_owned(),
            confirm: "Create branch",
            fields: vec![PromptField {
                placeholder: "Branch name",
                initial: if scene == "prompt" { "feature/example" } else { "-d my branch" }.to_owned(),
                multiline: false,
            }],
            on_confirm: std::rc::Rc::new(|_| {}),
            note: None,
            check: Some(|name| crate::git::RefName::Branch.check(name).err()),
        }),
        "error" => store.error.set(Some("fatal: an example error from git, to see the bar.".into())),
        "load-error" => store.load_error.set(Some(
            "fatal: Unable to create '.git/index.lock': File exists. An example error reading the repository.".into(),
        )),
        // Left on: no load finishes to turn it off.
        "loading" => store.loading.set(true),
        "wip" => store.select(None),
        _ => {}
    });
}
