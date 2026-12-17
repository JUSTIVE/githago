//! The authors highlighted in the history (docs/design/author-highlight.md):
//! a set of e-mails, picked from the AUTHOR header's list. Rows by anyone
//! else fade; nothing is filtered. Saved per repository in Settings.

use std::collections::HashSet;

use nsh_core::prelude::*;

use super::{Load, Store};
use crate::git::{self, Commit};

/// The highlight's state. Behind one handle of the store's.
#[derive(Clone, Copy)]
pub struct Picks {
    /// The picked authors' e-mails, lower case. Empty: no highlight.
    pub set: Signal<HashSet<String>>,
    /// `git config user.email` here, once asked for (Only me).
    pub me: Signal<Load<Option<String>>>,
    /// Where the picks are saved (none in a store made without settings).
    prefs: Option<crate::prefs::Prefs>,
}

impl Picks {
    /// The picks `prefs` saved for the repository at `dir`.
    pub fn new(dir: &std::path::Path, prefs: Option<crate::prefs::Prefs>) -> Self {
        let saved = prefs.map(|p| untracked(|| p.authors_of(dir))).unwrap_or_default();
        Self { set: signal(saved.into_iter().collect()), me: signal(Load::Loading), prefs }
    }
}

/// One person of the loaded history, as the list shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorCount {
    /// Lower case: who they are.
    pub email: String,
    /// The name on their newest commit.
    pub name: String,
    pub commits: usize,
}

/// The authors of `commits` (newest first; stashes and worktrees left
/// out), one per e-mail (any case), most commits first, then by name.
pub fn count_authors(commits: &[Commit]) -> Vec<AuthorCount> {
    let mut at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut out: Vec<AuthorCount> = Vec::new();
    for c in commits.iter().filter(|c| c.stash.is_none() && c.worktree.is_none()) {
        let email = c.email.trim().to_lowercase();
        if let Some(&i) = at.get(&email) {
            out[i].commits += 1;
        } else {
            at.insert(email.clone(), out.len());
            out.push(AuthorCount { email, name: c.author.trim().to_owned(), commits: 1 });
        }
    }
    out.sort_by(|a, b| {
        b.commits.cmp(&a.commits).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then(a.email.cmp(&b.email))
    });
    out
}

impl Store {
    /// The highlight's state.
    pub fn picks(&self) -> Picks {
        self.handles.with(|h| h.7)
    }

    /// Whether a commit by `email` (lower case) fades: some authors are
    /// picked and they are not among them (tracked).
    pub fn author_faded(&self, email: &str) -> bool {
        self.picks().set.with(|p| !p.is_empty() && !p.contains(email))
    }

    /// How many authors are picked (tracked).
    pub fn picked_count(&self) -> usize {
        self.picks().set.with(HashSet::len)
    }

    /// Whether `email` is picked (tracked).
    pub fn author_picked(&self, email: &str) -> bool {
        self.picks().set.with(|p| p.contains(email))
    }

    /// The authors of the loaded history, for the AUTHOR header's list
    /// (tracked).
    pub fn history_authors(&self) -> Vec<AuthorCount> {
        self.narrow().commits.with(|c| count_authors(c))
    }

    /// Picks `email`, or drops it when picked.
    pub fn toggle_author(&self, email: &str) {
        let email = email.trim().to_lowercase();
        self.set_picks(|p| {
            if !p.remove(&email) {
                p.insert(email);
            }
        });
    }

    /// Picks `email` alone.
    pub fn pick_only(&self, email: &str) {
        let email = email.trim().to_lowercase();
        self.set_picks(|p| {
            p.clear();
            p.insert(email);
        });
    }

    /// Drops every pick: no row fades.
    pub fn clear_authors(&self) {
        self.set_picks(HashSet::clear);
    }

    /// Picks the author git signs new commits with here alone, once it is
    /// known ([`Store::read_me`]).
    pub fn pick_me(&self) {
        if let Load::Ready(Some(me)) = self.picks().me.get_untracked() {
            self.pick_only(&me);
        }
    }

    /// Reads `git config user.email` for Only me, once.
    pub fn read_me(&self) {
        let me = self.picks().me;
        if !me.with_untracked(|m| matches!(m, Load::Loading)) || self.snapshot.with_untracked(|s| s.root.as_os_str().is_empty()) {
            return;
        }
        let root = self.root();
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let found = blocking(move || git::user_email(&root)).await;
                me.set(Load::Ready(found.ok().flatten()));
            });
        });
    }

    /// Changes the picks by `f`, and saves them when they changed.
    fn set_picks(&self, f: impl FnOnce(&mut HashSet<String>)) {
        let picks = self.picks();
        let mut next = picks.set.get_untracked();
        f(&mut next);
        if picks.set.with_untracked(|p| *p == next) {
            return;
        }
        let mut saved: Vec<String> = next.iter().cloned().collect();
        saved.sort();
        picks.set.set(next);
        if let Some(prefs) = picks.prefs {
            let dir = self.dir.with(|d| d.clone());
            prefs.set_repo_authors(&dir, saved);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(name: &str, email: &str) -> Commit {
        Commit { id: format!("{name}{email}"), author: name.to_owned(), email: email.to_owned(), ..Commit::default() }
    }

    #[test]
    fn authors_are_counted_by_email_most_first() {
        let mut stash = commit("Me", "me@e");
        stash.stash = Some(git::Stash { name: "stash@{0}".into(), id: "s".into(), time: 0, message: String::new(), base: String::new() });
        let commits = [
            commit("Ann Lee", "ANN@e"),
            commit("Bo", "bo@e"),
            commit("Ann", "ann@e"),
            commit("Cy", "cy@e"),
            commit("Bo", "bo@e"),
            commit("Ann", "ann@e"),
            stash,
        ];
        let got = count_authors(&commits);
        let want = [("ann@e", "Ann Lee", 3), ("bo@e", "Bo", 2), ("cy@e", "Cy", 1)];
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, (email, name, n)) in got.iter().zip(want) {
            assert_eq!((g.email.as_str(), g.name.as_str(), g.commits), (email, name, n));
        }
    }

    #[test]
    fn ties_go_by_name() {
        let got = count_authors(&[commit("bea", "b@e"), commit("Al", "a@e")]);
        assert_eq!(got.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Al", "bea"]);
    }
}
