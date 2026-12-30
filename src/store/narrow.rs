//! Read-side memos over the snapshot (docs/design/perf-pass.md, P3): each
//! holds one part of it behind an `Rc`, and changes only when that part
//! does. A refresh that finds only the work tree's status different sets
//! the snapshot signal, but the graph, the history's rows and the
//! sidebar's lists read these, and none of them runs again.

use std::collections::HashSet;
use std::ops::Deref;
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::git::{Commit, Ref, Snapshot, Solo, Stash, Worktree};

/// A part of the snapshot, cheap to clone and equal while it is the same
/// allocation.
pub struct Shared<T>(Rc<T>);

impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(value))
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

/// The part of `snapshot` that `pick` takes, as a memo that changes only
/// when that part's value does. Each run compares the snapshot's part to
/// the one held (no clone) and keeps the old allocation when they are equal.
pub fn narrow<T: Clone + PartialEq + 'static>(snapshot: Signal<Snapshot>, pick: fn(&Snapshot) -> &T) -> Memo<Shared<T>> {
    let held = stored(None::<Shared<T>>);
    computed(move || {
        snapshot.with(|s| {
            let now = pick(s);
            if let Some(same) = held.with(|h| h.as_ref().filter(|h| ***h == *now).cloned()) {
                return same;
            }
            let fresh = Shared(Rc::new(now.clone()));
            held.replace(Some(fresh.clone()));
            fresh
        })
    })
}

/// The snapshot's parts the readers narrow to.
#[derive(Clone, Copy)]
pub struct Narrow {
    pub commits: Memo<Shared<Vec<Commit>>>,
    pub more: Memo<bool>,
    pub stashes: Memo<Shared<Vec<Stash>>>,
    pub local: Memo<Shared<Vec<Ref>>>,
    pub remote: Memo<Shared<Vec<Ref>>>,
    pub tags: Memo<Shared<Vec<Ref>>>,
    pub worktrees: Memo<Shared<Vec<Worktree>>>,
    pub trunk: Memo<Option<String>>,
    /// The commit HEAD is at: the graph keeps lane 0 for its line
    /// (docs/design/head-lane.md), so a checkout lays it out again.
    pub head_id: Memo<Option<String>>,
    /// The checked-out branch (`None`: detached).
    pub head: Memo<Option<String>>,
    /// The branch the listed history was read for alone
    /// (docs/design/branch-solo.md).
    pub solo: Memo<Option<Solo>>,
    /// The remote branches' names, to tell them from local branches with a
    /// slash in their name.
    pub remote_names: Memo<Shared<HashSet<String>>>,
}

impl Narrow {
    pub fn new(snapshot: Signal<Snapshot>) -> Self {
        let remote = narrow(snapshot, |s| &s.remote);
        Self {
            commits: narrow(snapshot, |s| &s.commits),
            more: computed(move || snapshot.with(|s| s.more)),
            stashes: narrow(snapshot, |s| &s.stashes),
            local: narrow(snapshot, |s| &s.local),
            remote,
            tags: narrow(snapshot, |s| &s.tags),
            worktrees: narrow(snapshot, |s| &s.worktrees),
            trunk: computed(move || snapshot.with(|s| s.trunk.clone())),
            head_id: computed(move || snapshot.with(|s| s.head_id.clone())),
            head: computed(move || snapshot.with(|s| s.head.clone())),
            solo: computed(move || snapshot.with(|s| s.solo.clone())),
            remote_names: computed(move || remote.with(|r| Shared(Rc::new(r.iter().map(|r| r.name.clone()).collect())))),
        }
    }
}
