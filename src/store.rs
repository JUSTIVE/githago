//! The window's state: the repository snapshot and what the user picked.

use std::path::{Path, PathBuf};

use nsh_base::DiffLayout;
use nsh_core::prelude::*;

use crate::actions::CommitAction;
use crate::git::{self, Commit, CommitDetail, DiffSource, Discard, Op, Remote, Snapshot};
use crate::github::{self, Hub};
use crate::graph::{self, Row};
use crate::undo::{History, Kind, Position, Refused, Step};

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
    /// A line under the title saying what confirming changes.
    pub note: Option<String>,
    /// Why the first field's value cannot be confirmed (shown under the
    /// fields, the confirm disabled); `None` when it can.
    pub check: Option<fn(&str) -> Option<String>>,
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
#[derive(Debug)]
struct Loads {
    /// The generation the last started load got: 0 until the tab is
    /// first shown (`Store::shown`).
    started: u64,
    /// The generation of the last load applied.
    applied: u64,
    in_flight: usize,
    /// How many commits a load reads: a page more each time the history
    /// is scrolled near its end (`Store::load_more`). It only grows, and a
    /// load reads it as it starts (specs/HistoryPage.tla).
    limit: usize,
}

impl Default for Loads {
    fn default() -> Self {
        Self { started: 0, applied: 0, in_flight: 0, limit: git::HISTORY_PAGE }
    }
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

/// What talking to the remote shows: the command running, and the
/// background fetch's state. Behind one handle of the store's.
#[derive(Clone, Copy)]
pub struct Remoting {
    /// The remote command running, for the toolbar to say so.
    pub running: Signal<Option<Remote>>,
    /// A background fetch nobody asked for is running (the toolbar says
    /// so quietly). It does not hold `busy`: a user operation that comes
    /// meanwhile stops it and waits for it to end (specs/AutoFetch.tla,
    /// `UserStart`, `Finish`).
    pub background: Signal<bool>,
    /// When the repository was last fetched (the user's Fetch, Pull or
    /// Push, or a background fetch), on the engine's clock.
    pub last_fetch: Signal<Option<nsh_core::time::Instant>>,
    /// Why the last background fetch failed (git's first line): a quiet
    /// note, never the error bar.
    pub fetch_note: Signal<Option<SharedString>>,
    /// When the tab opened: the background fetch counts from it until the
    /// first fetch.
    opened: nsh_core::time::Instant,
    /// When the last background fetch started, whatever came of it: a
    /// failing remote is tried once per interval, not on every check
    /// (specs/AutoFetchRetry.tla, `CountAttempts`).
    last_attempt: Stored<Option<nsh_core::time::Instant>>,
    /// Stops the running background fetch.
    stop: Stored<Option<git::Stop>>,
    /// A user operation that came while a background fetch of the
    /// repository ran (this store's or a closed tab's): it starts once
    /// that fetch has ended.
    queued: Stored<Option<Box<dyn FnOnce()>>>,
    /// The tab was closed: a background fetch still running drops its
    /// result (specs/AutoFetch.tla, `Finish`).
    closed: Stored<bool>,
}

/// One repository's remote work across its stores (specs/AutoFetchReopen.tla,
/// `PerRepo`): a closed tab's git can still be running when the folder is
/// opened again as a new [`Store`], so the gate between a background fetch
/// and a user operation is kept per repository path, not per store.
#[derive(Default)]
struct RepoGate {
    /// A background fetch of the repository is running.
    fetching: bool,
    /// Stops that fetch.
    stop: Option<git::Stop>,
    /// User operations of the repository running (any of its stores).
    ops: usize,
    /// Stores whose operation waits for the fetch to end.
    waiting: Vec<Store>,
}

thread_local! {
    static REPOS: std::cell::RefCell<std::collections::HashMap<PathBuf, RepoGate>> = std::cell::RefCell::default();
}

/// Reads or changes `key`'s gate; an idle gate is forgotten.
fn gate<R>(key: &Path, f: impl FnOnce(&mut RepoGate) -> R) -> R {
    REPOS.with(|repos| {
        let mut repos = repos.borrow_mut();
        let g = repos.entry(key.to_path_buf()).or_default();
        let out = f(g);
        if !g.fetching && g.ops == 0 && g.waiting.is_empty() {
            repos.remove(key);
        }
        out
    })
}

#[derive(Clone, Copy)]
pub struct Store {
    pub dir: Stored<PathBuf>,
    pub snapshot: Signal<Snapshot>,
    pub rows: Memo<Vec<Row>>,
    pub lanes: Memo<usize>,
    pub loading: Signal<bool>,
    /// A read of the repository has been applied: before it, the panes
    /// show skeletons (or, with `load_error`, why it could not be read).
    pub loaded: Signal<bool>,
    /// Why the repository could not be read.
    pub load_error: Signal<Option<SharedString>>,
    /// Why the last operation failed.
    pub error: Signal<Option<SharedString>>,
    /// The selected commit's id: `None` is the work in progress. Keyed by
    /// id, not row, so a refresh that adds or removes rows leaves it on
    /// the same commit (or, once that commit is gone, clears it:
    /// specs/SelectionById.tla).
    pub selected: Signal<Option<String>>,
    /// The selected commit's history row, following the rows.
    pub selected_row: Memo<Option<usize>>,
    /// The selected commit, as the history has it now.
    pub selected_commit: Memo<Option<Commit>>,
    /// The selected commit's message and files.
    pub detail: Signal<Load<CommitDetail>>,
    /// What the diff viewer shows; `None` shows the history.
    pub diff: Signal<Option<DiffSource>>,
    /// How many times a diff has been asked for: each [`Store::open_diff`]
    /// counts, the diff already open included, so a close that was
    /// playing its exit knows to stay its hand.
    pub diff_opens: Signal<u64>,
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
    /// The remote command running and the background fetch
    /// ([`Store::remote`]).
    remoting: Stored<Remoting>,
    /// Pull requests and issues from GitHub.
    pub hub: Signal<Load<Hub>>,
    /// The open text dialog.
    pub prompt: Signal<Option<Prompt>>,
    /// The commit whose row to scroll into view, asked for by a press
    /// outside the history (a ref in the sidebar, a parent in the details)
    /// or the arrow keys.
    pub reveal: Signal<Option<String>>,
    /// What Undo and Redo can move HEAD back and forth over.
    pub history: Signal<History>,
    /// The first read's rows come in as a wave; set when it lands.
    pub wave: Stored<bool>,
    /// The commit the user's Commit made, so its row can land.
    landing: Stored<Option<String>>,
    /// The composer holds the message amending put there.
    amend_loaded: Stored<bool>,
    /// The repository loads `refresh` has started and applied, and the
    /// history's limit. None has started until the tab is shown: a tab
    /// reopened at launch reads nothing before (specs/LazyTabs.tla).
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
        let lanes = computed(move || rows.with(|r| graph::width(r)).clamp(1, graph::MAX_LANES));
        let selected: Signal<Option<String>> = signal(None);
        let selected_row = computed(move || {
            let id = selected.get()?;
            snapshot.with(|s| s.commits.iter().position(|c| c.id == id))
        });
        let selected_commit = computed(move || {
            let at = selected_row.get()?;
            snapshot.with(|s| s.commits.get(at).cloned())
        });
        let this = Self {
            dir: stored(dir),
            snapshot,
            rows,
            lanes,
            loading: signal(false),
            loaded: signal(false),
            error: signal(None),
            load_error: signal(None),
            selected,
            selected_row,
            selected_commit,
            detail: signal(Load::Loading),
            diff: signal(None),
            diff_opens: signal(0),
            patch: signal(Load::Loading),
            diff_layout: signal(DiffLayout::Unified),
            filter: signal(String::new()),
            file_view: signal(FileView::Path),
            summary: signal(String::new()),
            description: signal(String::new()),
            amend: signal(false),
            busy: signal(false),
            remoting: stored(Remoting {
                running: signal(None),
                background: signal(false),
                last_fetch: signal(None),
                fetch_note: signal(None),
                opened: nsh_core::time::now(),
                last_attempt: stored(None),
                stop: stored(None),
                queued: stored(None),
                closed: stored(false),
            }),
            hub: signal(Load::Loading),
            prompt: signal_with(None, SignalEquals::Never),
            reveal: signal_with(None, SignalEquals::Never),
            history: signal(History::default()),
            wave: stored(false),
            landing: stored(None),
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
            let Some(commit) = this.selected_commit.get() else { return };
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
        let (limit, generation) = self.loads.with(|l| (l.limit, l.start()));
        this.loading.set(true);
        let owner = self.owner.with(|o| *o);
        owner.run(|| spawn(async move {
            let result = blocking(move || {
                let snapshot = Snapshot::load_upto(&dir, limit);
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
                            // The selection stays on its commit; one the
                            // history no longer has is let go.
                            let gone = this.selected.with_untracked(|id| {
                                id.as_ref().is_some_and(|id| !snapshot.commits.iter().any(|c| &c.id == id))
                            });
                            if gone {
                                this.selected.set(None);
                            }
                            this.snapshot.set(snapshot);
                            this.load_error.set(None);
                            if !this.loaded.get_untracked() {
                                this.wave.replace(true);
                                this.loaded.set(true);
                            }
                        }
                        Ok(Err(e)) => this.load_error.set(Some(e.into())),
                        Err(e) => this.load_error.set(Some(e.to_string().into())),
                    }
                }
                this.loading.set(in_flight);
            });
        }));
    }

    /// The tab is shown (`Workspace::show`, the tab shown at launch or
    /// after a close): the first time, its first read and GitHub's lists
    /// start; after that, a read shows what changed on disk meanwhile
    /// (specs/LazyTabs.tla, `Show`).
    pub fn shown(&self) {
        if self.loads.with(|l| l.started == 0) {
            self.refresh_hub();
        }
        self.refresh();
    }

    /// The history was scrolled near its end: once the last read filled
    /// its page (older commits may follow), the next read takes a page
    /// more. Asked again before that read lands, it does nothing: the
    /// limit is already past the rows (specs/HistoryPage.tla, `More`).
    pub fn load_more(&self) {
        let (more, len) = self.snapshot.with_untracked(|s| (s.more, s.commits.len()));
        if !more || self.loads.with(|l| l.limit) > len {
            return;
        }
        self.loads.with(|l| l.limit = len + git::HISTORY_PAGE);
        self.refresh();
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
        self.run_recorded(None, work, done);
    }

    /// [`Store::run`] of an operation that may move HEAD: with `undo`
    /// (what to call it, and how to move back), HEAD is read on the same
    /// thread right before and after `work`, and if it moved the step goes
    /// on the undo list as the busy gate opens (specs/UndoRun.tla, `Run`,
    /// `Finish`). The gate keeps the two reads around this operation alone.
    fn run_recorded(
        &self,
        undo: Option<(String, Kind)>,
        work: impl FnOnce(&Path) -> Result<(), String> + Send + 'static,
        done: impl FnOnce() + 'static,
    ) {
        self.run_then(
            move |root| {
                let Some((what, kind)) = undo else { return work(root).map(|()| None) };
                let before = Position::read(root);
                work(root)?;
                let after = Position::read(root);
                Ok(Step::of(what, kind, before, after))
            },
            move |this, step| {
                if let Some(step) = step {
                    this.history.update(|h| h.record(step));
                }
                done();
            },
        );
    }

    /// The gate itself: `work`'s value goes to `done` on success, with the
    /// busy flag cleared in the same batch (specs/UndoRun.tla, `Start`,
    /// `Finish`). While a background fetch runs, the operation takes the
    /// gate at once, stops the fetch and starts once it has ended
    /// (specs/AutoFetch.tla, `UserStart`, `Finish`).
    fn run_then<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(Store, T) + 'static,
    ) {
        // Nothing runs before the repository has been read: its root is
        // empty until then, and `git -C ""` would act on githago's own
        // working directory, another repository perhaps.
        if self.busy.get_untracked() || self.root().as_os_str().is_empty() {
            return;
        }
        let this = *self;
        this.busy.set(true);
        // A background fetch of this repository, this store's or a closed
        // tab's store's (specs/AutoFetchReopen.tla, `UserStart`).
        let stop = gate(&self.repo_key(), |g| {
            g.fetching.then(|| {
                g.waiting.push(this);
                g.stop.clone()
            })
        });
        if let Some(stop) = stop {
            self.remote().queued.replace(Some(Box::new(move || this.start(work, done))));
            if let Some(stop) = stop {
                stop.stop();
            }
            return;
        }
        self.start(work, done);
    }

    /// Runs an operation that holds the gate.
    fn start<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(Store, T) + 'static,
    ) {
        let this = *self;
        let root = self.root();
        let key = self.repo_key();
        gate(&key, |g| g.ops += 1);
        let owner = self.owner.with(|o| *o);
        owner.run(|| spawn(async move {
            let result = blocking(move || work(&root)).await.unwrap_or_else(|e| Err(e.to_string()));
            gate(&key, |g| g.ops -= 1);
            batch(|| {
                this.busy.set(false);
                this.remote().running.set(None);
                match result {
                    Ok(value) => {
                        this.error.set(None);
                        done(this, value);
                    }
                    Err(e) => this.error.set(Some(e.into())),
                }
            });
            this.refresh();
        }));
    }

    /// Undoes the last step (toolbar Undo, ⌘Z): moves HEAD back to where
    /// it was before it (specs/UndoRun.tla, `Undo`). A step whose HEAD has
    /// moved since is forgotten; one git refuses (changes in the way)
    /// stays, with git's reason in the error bar.
    pub fn undo(&self) {
        let Some(step) = self.history.with_untracked(|h| h.undo.last().cloned()) else { return };
        self.travel(step, true);
    }

    /// Redoes the last undone step (Redo, ⇧⌘Z).
    pub fn redo(&self) {
        let Some(step) = self.history.with_untracked(|h| h.redo.last().cloned()) else { return };
        self.travel(step, false);
    }

    fn travel(&self, step: Step, back: bool) {
        let go = step.clone();
        self.run_then(
            move |root| Ok(if back { go.undo(root) } else { go.redo(root) }),
            move |this, outcome: Result<(), Refused>| match outcome {
                Ok(()) => this.history.update(|h| if back { h.undone(&step) } else { h.redone(&step) }),
                Err(refused) => {
                    if matches!(refused, Refused::Moved(_)) {
                        this.history.update(|h| h.forget(&step));
                    }
                    this.error.set(Some(refused.message().to_owned().into()));
                }
            },
        );
    }

    /// What Undo would undo ("Undo commit “Fix it”"), or `None`.
    pub fn undo_label(&self) -> Option<String> {
        self.history.with(|h| h.undo.last().map(Step::undo_label))
    }

    pub fn redo_label(&self) -> Option<String> {
        self.history.with(|h| h.redo.last().map(Step::redo_label))
    }

    /// Throws away the work tree's changes `discard` names, keeping a
    /// copy on the stash list first.
    /// A diff of a discarded file closes: there is nothing left to show.
    pub fn discard(&self, discard: Discard) {
        let this = *self;
        let paths: Vec<String> = discard.files.iter().map(|(p, _)| p.clone()).collect();
        let all = discard.all;
        self.run(move |root| discard.run(root), move || {
            let shown = this.diff.with_untracked(|d| match d {
                Some(DiffSource::Unstaged(p) | DiffSource::Untracked(p)) => all || paths.contains(p),
                Some(DiffSource::Staged(_)) => all,
                _ => false,
            });
            if shown {
                this.close_diff();
            }
        });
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
        // The commit this Commit made, read right after it: only its row
        // lands, not one a fetch or another tool put on top.
        let made = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
        let wrote = made.clone();
        let summary = self.summary.with_untracked(|s| s.trim().to_owned());
        let what = if self.amend.get_untracked() { format!("amend of “{summary}”") } else { format!("commit “{summary}”") };
        self.run_recorded(
            Some((what, Kind::Soft)),
            move |root| {
                op.run(root)?;
                let head = git::git(root, &["rev-parse", "HEAD"])?;
                *wrote.lock().map_err(|e| e.to_string())? = Some(head.trim().to_owned());
                Ok(())
            },
            move || {
                this.landing.replace(made.lock().ok().and_then(|m| m.clone()));
                this.summary.set(String::new());
                this.description.set(String::new());
                this.amend.set(false);
            },
        );
    }

    /// Fetches, pulls or pushes; GitHub's lists follow. It counts as the
    /// last fetch, and clears a failed background fetch's note.
    pub fn sync(&self, remote: Remote) {
        if self.busy.get_untracked() {
            return;
        }
        let this = *self;
        let r = self.remote();
        batch(|| {
            r.running.set(Some(remote));
            r.fetch_note.set(None);
        });
        let undo = matches!(remote, Remote::Pull(_)).then(|| ("pull".to_owned(), Kind::Keep));
        self.run_recorded(undo, move |root| remote.run(root), move || {
            r.last_fetch.set(Some(nsh_core::time::now()));
            this.refresh_hub();
        });
    }

    /// When the background fetch counts from: the later of the last fetch
    /// and the last background attempt, else when the tab opened.
    pub fn fetch_since(&self) -> nsh_core::time::Instant {
        let r = self.remote();
        let attempt = r.last_attempt.with(|a| *a);
        r.last_fetch.get_untracked().max(attempt).unwrap_or(r.opened)
    }

    /// The remote command running and the background fetch's state.
    pub fn remote(&self) -> Remoting {
        self.remoting.with(|r| *r)
    }

    /// The tab is closing (`Workspace::close`): its background fetch, if
    /// one runs, is stopped, so git ends now rather than beside the
    /// folder's next tab.
    pub fn mark_closed(&self) {
        let r = self.remote();
        r.closed.replace(true);
        if let Some(stop) = r.stop.with(|s| s.clone()) {
            stop.stop();
        }
    }

    /// The repository's key in the per-repository gate: its top level,
    /// or the folder opened before it has been read.
    fn repo_key(&self) -> PathBuf {
        let root = self.root();
        if root.as_os_str().is_empty() { self.dir.with(|d| d.clone()) } else { root }
    }

    pub fn is_closed(&self) -> bool {
        self.remote().closed.with(|c| *c)
    }

    /// A background fetch (Settings ▸ Fetch automatically), never with an
    /// operation: skipped while one runs (`busy`) or another background
    /// fetch does, before the repository is read, or once the tab is
    /// closed (`StartFetch`), and while any store of the same repository
    /// (a closed tab's) runs an operation or a fetch
    /// (specs/AutoFetchReopen.tla, `StartFetch`). Whether it started. It
    /// leaves `busy` alone, so nothing is disabled meanwhile; a user
    /// operation stops it and starts once it has ended (`run_then`). It
    /// writes `fetch_note`, never `error`, and nothing when stopped; a tab
    /// closed meanwhile stops git, drops the result and any queued
    /// operation, and the repository's other waiting stores start theirs
    /// (specs/AutoFetch.tla, specs/AutoFetchReopen.tla, `Finish`).
    pub fn background_fetch(&self) -> bool {
        let r = self.remote();
        if self.busy.get_untracked() || r.background.get_untracked() || self.is_closed() || !self.loaded.get_untracked() {
            return false;
        }
        let this = *self;
        let root = self.root();
        let key = self.repo_key();
        let stop = git::Stop::default();
        let free = gate(&key, |g| {
            let free = !g.fetching && g.ops == 0;
            if free {
                g.fetching = true;
                g.stop = Some(stop.clone());
            }
            free
        });
        if !free {
            return false;
        }
        r.stop.replace(Some(stop.clone()));
        r.last_attempt.replace(Some(nsh_core::time::now()));
        r.background.set(true);
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let result = blocking({
                    let stop = stop.clone();
                    move || git::background_fetch(&root, &stop)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let closed = this.is_closed();
                let stopped = stop.is_stopped();
                // Refs after the fetch that match those shown leave the
                // window as it is; any other (a ref moved by this fetch or
                // by one made outside githago, or unreadable) reads again
                // (specs/FetchNoReload.tla, `Compare = "snapshot"`).
                let fetched = match &result {
                    // A load in flight may have read the refs before the fetch moved
                    // them and land last: a read started now lands after it
                    // (specs/FetchLoadsRace.tla, `InFlight`).
                    Ok(Some((remote, tags))) => {
                        this.loads.with(|l| l.in_flight()) || this.snapshot.with_untracked(|s| s.remote != *remote || s.tags != *tags)
                    }
                    Ok(None) => true,
                    Err(_) => false,
                };
                r.stop.replace(None);
                // This store's own operation waited: it reads the
                // repository again when done, so no refresh here.
                let own = r.queued.with(|q| q.is_some());
                let waiting = gate(&key, |g| {
                    g.fetching = false;
                    g.stop = None;
                    std::mem::take(&mut g.waiting)
                });
                // The operations that waited for this fetch: those of
                // open stores start, those of closed ones are dropped.
                let mut starts = Vec::new();
                batch(|| {
                    for w in waiting {
                        let Some(start) = w.remote().queued.replace(None) else { continue };
                        if w.is_closed() {
                            w.busy.set(false);
                        } else {
                            starts.push(start);
                        }
                    }
                });
                batch(|| {
                    r.background.set(false);
                    if closed {
                        return;
                    }
                    match result {
                        Ok(_) => {
                            r.last_fetch.set(Some(nsh_core::time::now()));
                            r.fetch_note.set(None);
                        }
                        Err(_) if stopped => {}
                        Err(e) => {
                            let first = e.lines().find(|l| !l.trim().is_empty()).unwrap_or("git fetch failed").trim().to_owned();
                            r.fetch_note.set(Some(first.into()));
                        }
                    }
                });
                // An operation reads the repository again when done.
                for start in starts {
                    start();
                }
                if fetched && !own && !closed {
                    this.refresh();
                }
            })
        });
        true
    }

    /// Runs `action` on commit `id`; one that moves HEAD can be undone.
    /// The selection is by id, so a rewrite that replaces the selected
    /// commit lets it go when the history is read again.
    pub fn act(&self, id: String, action: CommitAction) {
        let undo = action.undo(&id);
        self.run_recorded(undo, move |root| action.run(root, &id), || {});
    }

    pub fn ask(&self, prompt: Prompt) {
        self.prompt.set(Some(prompt));
    }

    pub fn close_prompt(&self) {
        self.prompt.set(None);
    }

    pub fn create_pull_request(&self) {
        self.run(github::create_pull_request, || {});
    }

    pub fn browse_github(&self) {
        self.run(github::browse, || {});
    }

    pub fn checkout_pull_request(&self, number: u64) {
        let undo = Some((format!("checkout of pull request #{number}"), Kind::Checkout));
        self.run_recorded(undo, move |root| github::checkout_pull_request(root, number), || {});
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

    /// Selects commit `id` (`None`: the work in progress), closing a diff.
    pub fn select(&self, id: Option<String>) {
        batch(|| {
            self.selected.set(id);
            self.diff.set(None);
        });
    }

    /// Selects the commit at history row `row`.
    pub fn select_row(&self, row: Option<usize>) {
        let id = row.and_then(|i| self.snapshot.with_untracked(|s| s.commits.get(i).map(|c| c.id.clone())));
        self.select(id);
    }

    /// Whether `id`, now the newest commit, is the one the user's Commit
    /// just made: once, for its row to land.
    pub fn landed(&self, id: &str) -> bool {
        let landed = self.landing.with(|l| l.as_deref() == Some(id));
        if landed {
            self.landing.replace(None);
        }
        landed
    }

    /// Selects commit `id` (a full or abbreviated sha) and scrolls its row
    /// into view: a press from outside the history (a ref, a parent). A
    /// commit the history does not show is not selected.
    pub fn select_and_reveal(&self, id: &str) {
        let Some(id) = self.snapshot.with_untracked(|s| s.commits.iter().find(|c| c.id.starts_with(id)).map(|c| c.id.clone()))
        else {
            return;
        };
        batch(|| {
            self.select(Some(id.clone()));
            self.reveal.set(Some(id));
        });
    }

    /// The history row of commit `id` (a full or abbreviated sha), now.
    pub fn row_of(&self, id: &str) -> Option<usize> {
        self.snapshot.with_untracked(|s| s.commits.iter().position(|c| c.id.starts_with(id)))
    }

    fn reveal_row(&self, row: usize) {
        if let Some(id) = self.snapshot.with_untracked(|s| s.commits.get(row).map(|c| c.id.clone())) {
            self.select_and_reveal(&id);
        }
    }

    /// Moves the history's selection by `by` rows (↑ ↓), from the work in
    /// progress (above the first commit, while it shows) to the last.
    pub fn step_selection(&self, by: isize) {
        let count = self.snapshot.with_untracked(|s| s.commits.len());
        if count == 0 {
            return;
        }
        let wip = self.change_count_untracked() > 0;
        let at = self.selected_row.get_untracked().map_or(-1, |i| i as isize);
        let low = if wip { -1 } else { 0 };
        let next = (at + by).clamp(low, count as isize - 1);
        if next < 0 {
            self.select(None);
        } else {
            self.reveal_row(next as usize);
        }
    }

    /// Selects the first or last commit (⌘↑ ⌘↓).
    pub fn select_end(&self, last: bool) {
        let count = self.snapshot.with_untracked(|s| s.commits.len());
        if count > 0 {
            self.reveal_row(if last { count - 1 } else { 0 });
        }
    }

    fn change_count_untracked(&self) -> usize {
        self.snapshot.with_untracked(|s| s.staged.len() + s.unstaged.len())
    }

    /// Escape: closes the dialog, else the diff, else the selection.
    /// `close_prompt` and `close_diff` are how those leave (they play
    /// their exits).
    pub fn step_back(&self, close_prompt: impl FnOnce(), close_diff: impl FnOnce()) {
        if self.prompt.with_untracked(Option::is_some) {
            close_prompt();
        } else if self.diff.with_untracked(Option::is_some) {
            close_diff();
        } else if self.selected.get_untracked().is_some() {
            self.select(None);
        }
    }

    /// Shows `source` in the diff viewer.
    pub fn open_diff(&self, source: DiffSource) {
        self.diff_opens.update(|n| *n += 1);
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

    /// The branch checked out, "detached" without one; nothing before the
    /// first read.
    pub fn head_name(&self) -> SharedString {
        if !self.loaded.get() {
            return SharedString::default();
        }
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
