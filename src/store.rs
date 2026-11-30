//! The window's state: the repository snapshot and what the user picked.

use std::path::{Path, PathBuf};

use nsh_base::DiffLayout;
use nsh_core::prelude::*;

use crate::actions::CommitAction;
use crate::git::{self, Commit, CommitDetail, DiffSource, Op, Remote, Snapshot};
use crate::github::{self, Hub};
use crate::graph::{self, Row};

/// What the changes panel lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileView {
    Path,
    Tree,
}

/// A field of a [`Prompt`].
#[derive(Clone)]
pub struct PromptField {
    pub placeholder: &'static str,
    pub initial: String,
    pub multiline: bool,
}

/// A small dialog asking for text (a branch name, a message); its confirm
/// is told the fields' values.
#[derive(Clone)]
pub struct Prompt {
    pub title: String,
    pub confirm: &'static str,
    pub fields: Vec<PromptField>,
    pub on_confirm: std::rc::Rc<dyn Fn(Vec<String>)>,
}

/// A loaded value, or why it is not there.
#[derive(Clone, PartialEq, Debug)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(SharedString),
}

impl<T> Load<T> {
    fn of(result: Result<Result<T, String>, impl std::fmt::Display>) -> Self {
        match result {
            Ok(Ok(value)) => Self::Ready(value),
            Ok(Err(e)) => Self::Failed(e.into()),
            Err(e) => Self::Failed(e.to_string().into()),
        }
    }
}

/// The repository loads in flight, in the order they started: a load is
/// applied only if no later-started one has been (specs/StoreRefresh.tla,
/// `Guarded = TRUE`).
#[derive(Default, Debug)]
struct Loads {
    /// The generation the last started load got.
    started: u64,
    /// The generation of the last load applied.
    applied: u64,
    in_flight: usize,
}

impl Loads {
    /// A load starts (`StartLoad`, `Change`): its generation.
    fn start(&mut self) -> u64 {
        self.started += 1;
        self.in_flight += 1;
        self.started
    }

    /// Load `generation` finished (`Finish`): whether to apply it.
    fn finish(&mut self, generation: u64) -> bool {
        self.in_flight = self.in_flight.saturating_sub(1);
        let newer = generation > self.applied;
        if newer {
            self.applied = generation;
        }
        newer
    }

    fn in_flight(&self) -> bool {
        self.in_flight > 0
    }
}

#[derive(Clone, Copy)]
pub struct Store {
    pub dir: Stored<PathBuf>,
    pub snapshot: Signal<Snapshot>,
    pub rows: Memo<Vec<Row>>,
    pub lanes: Memo<usize>,
    pub loading: Signal<bool>,
    /// Why the repository could not be read.
    pub load_error: Signal<Option<SharedString>>,
    /// Why the last operation failed.
    pub error: Signal<Option<SharedString>>,
    /// The selected history row: `None` is the work in progress.
    pub selected: Signal<Option<usize>>,
    /// The selected commit's message and files.
    pub detail: Signal<Load<CommitDetail>>,
    /// What the diff viewer shows; `None` shows the history.
    pub diff: Signal<Option<DiffSource>>,
    /// The diff viewer's patch.
    pub patch: Signal<Load<SharedString>>,
    pub diff_layout: Signal<DiffLayout>,
    pub filter: Signal<String>,
    pub file_view: Signal<FileView>,
    pub summary: Signal<String>,
    pub description: Signal<String>,
    pub amend: Signal<bool>,
    /// A git command is running; actions wait for it.
    pub busy: Signal<bool>,
    /// The remote command running, for the toolbar to say so.
    pub remote: Signal<Option<Remote>>,
    /// Pull requests and issues from GitHub.
    pub hub: Signal<Load<Hub>>,
    /// The open text dialog.
    pub prompt: Signal<Option<Prompt>>,
    /// The composer holds the message amending put there.
    amend_loaded: Stored<bool>,
    /// The repository loads `refresh` has started and applied.
    loads: Stored<Loads>,
    /// The app's root, which the store's tasks belong to: an action
    /// started from a menu or dialog outlives it.
    owner: Stored<Owner>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let snapshot = signal(Snapshot::default());
        let rows = computed(move || {
            snapshot.with(|s| graph::layout(s.commits.iter().map(|c| (c.id.as_str(), c.parents.as_slice()))))
        });
        let lanes = computed(move || rows.with(|r| graph::width(r)).clamp(1, 8));
        let this = Self {
            dir: stored(dir),
            snapshot,
            rows,
            lanes,
            loading: signal(false),
            error: signal(None),
            load_error: signal(None),
            selected: signal(None),
            detail: signal(Load::Loading),
            diff: signal(None),
            patch: signal(Load::Loading),
            diff_layout: signal(DiffLayout::Unified),
            filter: signal(String::new()),
            file_view: signal(FileView::Path),
            summary: signal(String::new()),
            description: signal(String::new()),
            amend: signal(false),
            busy: signal(false),
            remote: signal(None),
            hub: signal(Load::Loading),
            prompt: signal_with(None, SignalEquals::Never),
            amend_loaded: stored(false),
            loads: stored(Loads::default()),
            owner: stored(Owner::current()),
        };
        this.follow_selection();
        this.follow_diff();
        this
    }

    fn root(&self) -> PathBuf {
        self.snapshot.with_untracked(|s| s.root.clone())
    }

    /// Loads the selected commit's details whenever the selection (or the
    /// history under it) changes. A newer selection cancels an older load.
    fn follow_selection(&self) {
        let this = *self;
        effect(move || {
            let Some(commit) = this.selected.get().and_then(|i| this.commit_at(i)) else { return };
            this.detail.set(Load::Loading);
            let root = this.root();
            spawn(async move {
                let parent = commit.parents.first().cloned();
                let result = blocking(move || CommitDetail::load(&root, &commit.id, parent.as_deref())).await;
                this.detail.set(Load::of(result));
            });
        });
    }

    /// Loads the patch whenever the diff's source changes, and again when
    /// the repository is read again (the work tree may have changed).
    fn follow_diff(&self) {
        let this = *self;
        effect(move || {
            this.snapshot.with(|_| ());
            let Some(source) = this.diff.get() else { return };
            let root = this.root();
            spawn(async move {
                let result = blocking(move || source.load(&root).map(SharedString::from)).await;
                this.patch.set(Load::of(result));
            });
        });
    }

    /// Reads the repository again, off the engine thread. Loads overlap
    /// (an operation ends while another load runs) and can finish out of
    /// order, so each gets a generation and one finishing after a later
    /// one was applied is dropped: it read the repository before that one
    /// did (specs/StoreRefresh.tla). The load runs under the store's
    /// owner, not the caller's: a load started from a view (the toolbar's
    /// Refresh) would otherwise be cancelled when that view is made again
    /// (another tab shown) before `Loads::finish` ran, leaving it counted
    /// in flight for good (specs/StoreRefreshCancel.tla).
    pub fn refresh(&self) {
        let this = *self;
        let dir = self.dir.with(|d| d.clone());
        let generation = self.loads.with(Loads::start);
        this.loading.set(true);
        let owner = self.owner.with(|o| *o);
        owner.run(|| spawn(async move {
            let result = blocking(move || {
                let snapshot = Snapshot::load(&dir);
                #[cfg(debug_assertions)]
                load_hold::after_read();
                snapshot
            })
            .await;
            let (apply, in_flight) = this.loads.with(|l| (l.finish(generation), l.in_flight()));
            batch(|| {
                if apply {
                    match result {
                        Ok(Ok(snapshot)) => {
                            this.snapshot.set(snapshot);
                            this.load_error.set(None);
                        }
                        Ok(Err(e)) => this.load_error.set(Some(e.into())),
                        Err(e) => this.load_error.set(Some(e.to_string().into())),
                    }
                }
                this.loading.set(in_flight);
            });
        }));
    }

    /// The error bar's Dismiss: clears both errors, then reads the
    /// repository again, so a window left stale by a failed read always
    /// has a load in flight or the error (specs/StoreRefreshError.tla,
    /// `Dismiss`). A read that fails again brings the error back.
    pub fn dismiss_error(&self) {
        batch(|| {
            self.error.set(None);
            self.load_error.set(None);
        });
        self.refresh();
    }

        /// Asks GitHub for the pull requests and issues again.
    pub fn refresh_hub(&self) {
        let this = *self;
        let dir = self.dir.with(|d| d.clone());
        spawn(async move {
            let hub = blocking(move || Hub::load(&dir)).await;
            this.hub.set(match hub {
                Ok(hub) => Load::Ready(hub),
                Err(e) => Load::Failed(e.to_string().into()),
            });
        });
    }

    /// Runs `work` off the engine thread, then reads the repository again.
    /// `done` runs on success. Ignored while another operation runs.
    fn run(
        &self,
        work: impl FnOnce(&Path) -> Result<(), String> + Send + 'static,
        done: impl FnOnce() + 'static,
    ) {
        if self.busy.get_untracked() {
            return;
        }
        let this = *self;
        let root = self.root();
        this.busy.set(true);
        let owner = self.owner.with(|o| *o);
        owner.run(|| spawn(async move {
            let result = blocking(move || work(&root)).await.unwrap_or_else(|e| Err(e.to_string()));
            batch(|| {
                this.busy.set(false);
                this.remote.set(None);
                match result {
                    Ok(()) => {
                        this.error.set(None);
                        done();
                    }
                    Err(e) => this.error.set(Some(e.into())),
                }
            });
            this.refresh();
        }));
    }

    pub fn stage(&self, paths: Vec<String>) {
        self.run(move |root| Op::Stage(paths).run(root), || {});
    }

    pub fn unstage(&self, paths: Vec<String>) {
        self.run(move |root| Op::Unstage(paths).run(root), || {});
    }

    /// Whether the composer can commit: a summary, and something staged
    /// (or the last commit to amend).
    pub fn can_commit(&self) -> bool {
        !self.busy.get()
            && self.summary.with(|s| !s.trim().is_empty())
            && (self.amend.get() || self.snapshot.with(|s| !s.staged.is_empty()))
    }

    pub fn commit(&self) {
        if !self.can_commit() {
            return;
        }
        let this = *self;
        let op = Op::Commit {
            message: git::message(&self.summary.get_untracked(), &self.description.get_untracked()),
            amend: self.amend.get_untracked(),
        };
        self.run(move |root| op.run(root), move || {
            this.summary.set(String::new());
            this.description.set(String::new());
            this.amend.set(false);
        });
    }

    /// Fetches, pulls or pushes; GitHub's lists follow.
    pub fn sync(&self, remote: Remote) {
        if self.busy.get_untracked() {
            return;
        }
        let this = *self;
        self.remote.set(Some(remote));
        self.run(move |root| remote.run(root), move || this.refresh_hub());
    }

    /// Runs `action` on commit `id`. One that rewrites history clears the
    /// selection, whose row may now be another commit.
    pub fn act(&self, id: String, action: CommitAction) {
        let this = *self;
        let rewrites = matches!(
            action,
            CommitAction::Reword(_)
                | CommitAction::Drop
                | CommitAction::MoveUp
                | CommitAction::MoveDown
                | CommitAction::Reset(_)
                | CommitAction::RebaseOnto
        );
        self.run(move |root| action.run(root, &id), move || {
            if rewrites {
                this.select(None);
            }
        });
    }

    pub fn ask(&self, prompt: Prompt) {
        self.prompt.set(Some(prompt));
    }

    pub fn create_pull_request(&self) {
        self.run(github::create_pull_request, || {});
    }

    pub fn browse_github(&self) {
        self.run(github::browse, || {});
    }

    pub fn checkout_pull_request(&self, number: u64) {
        self.run(move |root| github::checkout_pull_request(root, number), || {});
    }

    /// Turns amending on or off. On, an empty composer takes the last
    /// commit's message; off, a message it took is cleared.
    pub fn toggle_amend(&self) {
        let this = *self;
        let on = !self.amend.get_untracked();
        self.amend.set(on);
        if !on {
            if self.amend_loaded.replace(false) {
                batch(|| {
                    this.summary.set(String::new());
                    this.description.set(String::new());
                });
            }
            return;
        }
        if !self.summary.with_untracked(String::is_empty) {
            return;
        }
        let root = self.root();
        spawn(async move {
            let Ok(Some(message)) = blocking(move || git::head_message(&root)).await else { return };
            if this.amend.get_untracked() && this.summary.with_untracked(String::is_empty) {
                let (summary, description) = git::split_message(&message);
                batch(|| {
                    this.summary.set(summary);
                    this.description.set(description);
                });
                this.amend_loaded.replace(true);
            }
        });
    }

    /// Selects a history row (`None`: the work in progress), closing a diff.
    pub fn select(&self, row: Option<usize>) {
        batch(|| {
            self.selected.set(row);
            self.diff.set(None);
        });
    }

    /// Shows `source` in the diff viewer.
    pub fn open_diff(&self, source: DiffSource) {
        if self.diff.get_untracked().as_ref() == Some(&source) {
            return;
        }
        batch(|| {
            self.patch.set(Load::Loading);
            self.diff.set(Some(source));
        });
    }

    pub fn close_diff(&self) {
        self.diff.set(None);
    }

    pub fn commit_at(&self, index: usize) -> Option<Commit> {
        self.snapshot.with(|s| s.commits.get(index).cloned())
    }

    pub fn head_name(&self) -> SharedString {
        self.snapshot.with(|s| s.head.clone().unwrap_or_else(|| "detached".to_owned())).into()
    }

    pub fn change_count(&self) -> usize {
        self.snapshot.with(|s| s.staged.len() + s.unstaged.len())
    }
}

/// Debug builds only, for tests: holds a load after it has read the
/// repository and before `Loads::finish`, so a test can make loads finish
/// in the order it chooses (`tests/refresh.rs`). Release builds have no
/// such hook.
#[cfg(debug_assertions)]
pub mod load_hold {
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    type Gate = (mpsc::Sender<()>, mpsc::Receiver<()>);

    /// The gate the next load to read waits at, if a test set one.
    static NEXT: Mutex<Option<Gate>> = Mutex::new(None);

    /// A load held by [`hold_next`].
    pub struct Held {
        read: mpsc::Receiver<()>,
        release: mpsc::Sender<()>,
    }

    /// The next load to read the repository waits, once it has read it,
    /// until the returned [`Held`] is released (or dropped).
    pub fn hold_next() -> Held {
        let (read_tx, read) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        *NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((read_tx, release_rx));
        Held { read, release }
    }

    impl Held {
        /// Waits until the held load has read the repository.
        ///
        /// # Errors
        ///
        /// When no load has read it within `timeout`.
        pub fn wait_read(&self, timeout: Duration) -> Result<(), String> {
            self.read.recv_timeout(timeout).map_err(|e| format!("the held load did not read: {e}"))
        }

        /// Lets the held load finish.
        pub fn release(self) {
            let _ = self.release.send(());
        }
    }

    /// Called on the blocking thread after `Snapshot::load`.
    pub(super) fn after_read() {
        let gate = NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some((read, release)) = gate {
            let _ = read.send(());
            let _ = release.recv();
        }
    }
}

pub fn store() -> Store {
    use_context::<Store>().expect("the root provides the store")
}

#[cfg(test)]
mod tests {
    use super::Loads;

    /// The trace specs/StoreRefresh.tla found: a load starts, a commit's
    /// refresh starts after it and finishes first; the first load's older
    /// read must then be dropped.
    #[test]
    fn a_load_finishing_after_a_later_one_is_dropped() {
        let mut loads = Loads::default();
        let before_commit = loads.start();
        let after_commit = loads.start();
        assert!(loads.finish(after_commit));
        assert!(loads.in_flight());
        assert!(!loads.finish(before_commit));
        assert!(!loads.in_flight());
    }

    #[test]
    fn loads_finishing_in_order_are_all_applied() {
        let mut loads = Loads::default();
        let first = loads.start();
        let second = loads.start();
        assert!(loads.finish(first));
        assert!(loads.in_flight());
        assert!(loads.finish(second));
        assert!(!loads.in_flight());
        let third = loads.start();
        assert!(loads.in_flight());
        assert!(loads.finish(third));
        assert!(!loads.in_flight());
    }
}
