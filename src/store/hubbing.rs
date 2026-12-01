//! GitHub beyond its lists (docs/quality.md, B2, B3): the checks of the
//! commits in view, asked in batches and kept by id, and the pull request
//! the PR pane shows. All through `gh`, off the engine thread; when `gh`
//! is missing, signed out or the repository is not on GitHub, the checks
//! stay quiet (no mark, no error).

use std::collections::{HashMap, HashSet};

use nsh_core::prelude::*;

use super::{Load, Store};
use crate::github::{self, CHECKS_BATCH, CommitChecks, PullDetail, Slug};

/// The checks and the pull request shown.
#[derive(Clone, Copy)]
pub struct Hubbing {
    /// Each asked commit's checks by id (`None`: it has none, or GitHub
    /// does not have it). A refresh keeps them shown until the new answer.
    pub checks: Signal<HashMap<String, Option<CommitChecks>>>,
    /// The pull request the PR pane shows, by number.
    pub pull: Signal<Option<u64>>,
    /// Its detail.
    pub pull_detail: Signal<Load<PullDetail>>,
    asking: Stored<Asking>,
}

/// What has been asked about checks, and what waits.
#[derive(Default)]
struct Asking {
    /// The ids answered or being asked in this generation.
    asked: HashSet<String>,
    /// The ids to ask in the next batch, in the order they came into view.
    waiting: Vec<String>,
    /// A batch is in flight: one at a time, so a scroll's rows gather
    /// into the next.
    running: bool,
    /// The repository on GitHub, once looked up (`looked`): `None` when
    /// it is not on GitHub.
    slug: Option<Slug>,
    looked: bool,
    /// `gh` could not answer: nothing more is asked until a refresh.
    quiet: bool,
    /// Bumped by a refresh: an answer from before it is dropped.
    generation: u64,
    /// The ids in view, asked again by a refresh.
    in_view: Vec<String>,
}

impl Hubbing {
    pub(super) fn new() -> Self {
        Self { checks: signal(HashMap::new()), pull: signal(None), pull_detail: signal(Load::Loading), asking: stored(Asking::default()) }
    }

    /// Commit `id`'s checks together, once asked (tracked).
    pub fn state_of(&self, id: &str) -> Option<github::CheckState> {
        self.checks.with(|c| c.get(id).and_then(|c| c.as_ref().map(|c| c.state)))
    }

    /// Commit `id`'s checks, once asked (tracked).
    pub fn checks_of(&self, id: &str) -> Option<CommitChecks> {
        self.checks.with(|c| c.get(id).cloned().flatten())
    }
}

impl Store {
    /// The checks and the PR pane's pull request.
    pub fn hubbing(&self) -> Hubbing {
        self.handles.with(|h| h.4)
    }

    /// The history's rows in view are `ids`: those not asked yet are
    /// asked, in batches of [`CHECKS_BATCH`], one batch at a time.
    pub fn want_checks(&self, ids: Vec<String>) {
        self.ask_for(ids, true);
    }

    /// The selected commit's details show its checks: asked if they have
    /// not been (a commit selected from outside the rows in view).
    pub fn want_checks_of(&self, id: String) {
        self.ask_for(vec![id], false);
    }

    fn ask_for(&self, ids: Vec<String>, in_view: bool) {
        let h = self.hubbing();
        let go = h.asking.with(|a| {
            if in_view {
                a.in_view.clone_from(&ids);
            }
            if a.quiet {
                return false;
            }
            for id in ids {
                if a.asked.insert(id.clone()) {
                    a.waiting.push(id);
                }
            }
            !a.waiting.is_empty() && !a.running
        });
        if go {
            self.ask_checks();
        }
    }

    /// After a fetch or a push: the checks are asked again, those in view
    /// first; the marks shown stay until the answer.
    pub fn refresh_checks(&self) {
        let h = self.hubbing();
        let go = h.asking.with(|a| {
            a.generation += 1;
            a.asked.clear();
            a.waiting.clear();
            a.quiet = false;
            a.slug = None;
            a.looked = false;
            for id in a.in_view.clone() {
                if a.asked.insert(id.clone()) {
                    a.waiting.push(id);
                }
            }
            !a.waiting.is_empty() && !a.running
        });
        if go {
            self.ask_checks();
        }
    }

    /// Asks the next batch, under the store's owner (a row's callback
    /// can go with its cell before the answer comes).
    fn ask_checks(&self) {
        let h = self.hubbing();
        let root = self.root();
        if root.as_os_str().is_empty() {
            return;
        }
        let (shas, slug, generation) = h.asking.with(|a| {
            a.running = true;
            let n = a.waiting.len().min(CHECKS_BATCH);
            (a.waiting.drain(..n).collect::<Vec<_>>(), a.looked.then(|| a.slug.clone()), a.generation)
        });
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let asked = shas.clone();
                let result = blocking(move || {
                    let slug = slug.unwrap_or_else(|| Slug::of_repository(&root));
                    let answer = slug.as_ref().map(|s| github::commit_checks(&root, s, &shas));
                    (slug, answer)
                })
                .await;
                let mut found = None;
                let again = h.asking.with(|a| {
                    a.running = false;
                    if a.generation == generation {
                        match result {
                            Ok((slug, Some(Ok(map)))) => {
                                (a.slug, a.looked) = (slug, true);
                                found = Some(map);
                            }
                            // Not on GitHub, no `gh`, signed out, or a
                            // failed request: quiet until a refresh.
                            Ok((slug, _)) => {
                                (a.slug, a.looked) = (slug, true);
                                a.quiet = true;
                                a.waiting.clear();
                            }
                            Err(_) => {
                                a.quiet = true;
                                a.waiting.clear();
                            }
                        }
                    }
                    // An answer from before a refresh is dropped; what the
                    // refresh queued is asked now.
                    !a.quiet && !a.waiting.is_empty()
                });
                if let Some(map) = found {
                    h.checks.update(|c| {
                        for id in asked {
                            let checks = map.get(&id).cloned().flatten();
                            c.insert(id, checks);
                        }
                    });
                }
                if again {
                    this.ask_checks();
                }
            });
        });
    }

    /// Shows pull request `number` in the PR pane (`None`: closes it). A
    /// commit or stash selection and a diff go.
    pub fn select_pull(&self, number: Option<u64>) {
        let h = self.hubbing();
        batch(|| {
            if number.is_some() {
                self.marks.with(|m| m.pending = None);
                self.selected.set(None);
                self.stash().selected.set(None);
                self.diff.set(None);
            }
            h.pull.set(number);
        });
        if let Some(n) = number {
            self.load_pull(n);
        }
    }

    /// Reads pull request `n` (the pane's Try again, too).
    pub fn load_pull(&self, n: u64) {
        let h = self.hubbing();
        h.pull_detail.set(Load::Loading);
        let dir = self.dir.with(|d| d.clone());
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let result = blocking(move || PullDetail::load(&dir, n)).await;
                // Another pull request shown meanwhile keeps its own.
                if h.pull.get_untracked() == Some(n) {
                    h.pull_detail.set(Load::of(result));
                }
            });
        });
    }
}
