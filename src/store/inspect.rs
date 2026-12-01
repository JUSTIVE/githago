//! The file view (docs/design/finding-things.md, A16): a file's history,
//! following renames, with each commit's diff of it, and its blame. It
//! takes the middle and right panes; the sidebar stays.

use nsh_core::prelude::*;

use super::{Load, Store};
use crate::find::{self, Blame, FileCommit, Scope};
use crate::git::{self, DiffSource, Stop};
use crate::ui::controls::glide;
use crate::ui::theme::motion;

/// What the file view's middle pane shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lens {
    /// The selected commit's diff of the file.
    History,
    /// The file at the selected commit (or HEAD), each line's commit in a
    /// gutter.
    Blame,
}

/// The file shown, and how.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileOpen {
    pub path: String,
    pub lens: Lens,
}

/// The file view's state.
#[derive(Clone, Copy)]
pub struct Inspect {
    /// The file shown; `None` while the history and details show.
    pub open: Signal<Option<FileOpen>>,
    /// The commits that touched it, newest first, as far as read.
    pub log: Signal<Load<Vec<FileCommit>>>,
    /// Older commits may follow the ones read (a page more as the list
    /// nears its end).
    pub more: Signal<bool>,
    /// The commit selected in FILE HISTORY (by id; [`find::WORK_TREE`] for
    /// the work in progress): its diff of the file, and the revision
    /// blamed. `None` blames HEAD.
    pub at: Signal<Option<String>>,
    /// The blame of the file at `at`.
    pub blame: Signal<Load<Blame>>,
    /// Bumped as a blame read before is shown again for another file or
    /// revision (Ready to Ready, with no Loading between): the blame's
    /// lines are built again for it.
    pub blame_shown: Signal<u64>,
    /// A read of the list failed while a list is shown (a read again, a
    /// page more): git's line, with Try again; the list stays as it was.
    pub note: Signal<Option<SharedString>>,
    /// Bumped by Try again: the list and the blame read again.
    pub retry: Signal<u64>,
    /// Bumped as the view opens: FILE HISTORY's list takes the keyboard.
    pub focus: Signal<u64>,
    /// A commit pressed in the blame that the history has not loaded yet,
    /// and how many pages more may be read to find it.
    seek: Stored<Option<(String, u8)>>,
    /// The blames read while the view lives, by (path, revision); never
    /// the work tree's, which changes under it.
    blames: Stored<std::collections::HashMap<(String, String), Blame>>,
    /// Stops the newest read of the list (its first page or the next):
    /// another file, Try again or a newer page stops it.
    log_stop: Stored<Option<Stop>>,
    /// A page more of the list is being read.
    paging: Stored<bool>,
    /// Stops the newest blame's git: a newer one stops it.
    blame_stop: Stored<Option<Stop>>,
    /// The (path, revision) of the blame asked last.
    blame_key: Stored<Option<(String, String)>>,
}

/// Stops the read `slot` holds and keeps a new one's handle there.
fn restart(slot: Stored<Option<Stop>>) -> Stop {
    let stop = Stop::default();
    if let Some(old) = slot.replace(Some(stop.clone())) {
        old.stop();
    }
    stop
}

/// How many pages a blame's commit is looked for in before the history
/// search finds it by sha.
const SEEK_PAGES: u8 = 5;

impl Inspect {
    pub(super) fn new() -> Self {
        Self {
            open: signal(None),
            log: signal_with(Load::Loading, SignalEquals::Never),
            more: signal(false),
            at: signal(None),
            blame: signal_with(Load::Loading, SignalEquals::Never),
            blame_shown: signal(0),
            note: signal(None),
            retry: signal(0),
            focus: signal(0),
            seek: stored(None),
            blames: stored(std::collections::HashMap::new()),
            log_stop: stored(None),
            paging: stored(false),
            blame_stop: stored(None),
            blame_key: stored(None),
        }
    }

    /// The selected commit's entry of the file's history (the work in
    /// progress's for [`find::WORK_TREE`]).
    pub fn selected(&self) -> Option<FileCommit> {
        let at = self.at.get()?;
        if at == find::WORK_TREE {
            return self.open.with(|o| o.as_ref().map(|o| FileCommit::work_in_progress(&o.path)));
        }
        self.log.with(|l| match l {
            Load::Ready(list) => list.iter().find(|f| f.commit.id == at).cloned(),
            _ => None,
        })
    }
}

impl Store {
    /// How the shown file is changed in the work tree, if it is (tracked):
    /// FILE HISTORY then lists the work in progress first.
    pub fn file_change(&self) -> Option<git::Change> {
        let path = self.inspect().open.with(|o| o.as_ref().map(|o| o.path.clone()))?;
        self.snapshot.with(|s| find::change_of(&s.staged, &s.unstaged, &path))
    }

    /// FILE HISTORY's entries (tracked): the work in progress while the
    /// file is changed, then the commits read.
    pub fn file_entries(&self) -> Vec<FileCommit> {
        let inspect = self.inspect();
        let mut list = Vec::new();
        if self.file_change().is_some()
            && let Some(path) = inspect.open.with(|o| o.as_ref().map(|o| o.path.clone()))
        {
            list.push(FileCommit::work_in_progress(&path));
        }
        inspect.log.with(|l| {
            if let Load::Ready(l) = l {
                list.extend(l.iter().cloned());
            }
        });
        list
    }

    /// Opens `path`'s file view in `lens` (File History ⇧⌘H, Blame ⇧⌘B):
    /// its history is read off the thread, the newest commit selected.
    pub fn open_file(&self, path: String, lens: Lens) {
        let inspect = self.inspect();
        // It takes the history's place, and so the Insights page's.
        self.insights().open.set(false);
        if inspect.open.with_untracked(|o| o.as_ref().is_some_and(|o| o.path == path)) {
            self.set_lens(lens);
            return;
        }
        inspect.blame_key.replace(None);
        batch(|| {
            self.stash().selected.set(None);
            inspect.blames.with(std::collections::HashMap::clear);
            inspect.at.set(None);
            inspect.log.set(Load::Loading);
            inspect.more.set(false);
            inspect.blame.set(Load::Loading);
            inspect.note.set(None);
            inspect.open.set(Some(FileOpen { path, lens }));
            inspect.focus.update(|n| *n += 1);
        });
        self.read_file_log(false);
    }

    /// History or Blame.
    pub fn set_lens(&self, lens: Lens) {
        let inspect = self.inspect();
        inspect.open.update(|o| {
            if let Some(o) = o {
                o.lens = lens;
            }
        });
    }

    /// Selects commit `id` of FILE HISTORY.
    pub fn select_file_commit(&self, id: String) {
        self.inspect().at.set(Some(id));
    }

    /// Closes the file view: the history and details come back.
    pub fn close_file(&self) {
        let inspect = self.inspect();
        if inspect.open.with_untracked(Option::is_none) {
            return;
        }
        for slot in [inspect.log_stop, inspect.blame_stop] {
            if let Some(stop) = slot.replace(None) {
                stop.stop();
            }
        }
        inspect.paging.replace(false);
        inspect.blame_key.replace(None);
        batch(|| {
            inspect.open.set(None);
            inspect.at.set(None);
            inspect.note.set(None);
            self.diff.set(None);
        });
    }

    /// Try again: the history (and so the blame) read again. A list shown
    /// (a read again or a page more failed) is read again as far as shown,
    /// and stays if this read fails too.
    pub fn retry_file(&self) {
        let inspect = self.inspect();
        inspect.blames.with(std::collections::HashMap::clear);
        let shown = inspect.log.with_untracked(|l| matches!(l, Load::Ready(_)));
        batch(|| {
            inspect.note.set(None);
            inspect.retry.update(|n| *n += 1);
        });
        self.read_file_log(shown);
    }

    /// An applied read moved HEAD or the file's change while the file view
    /// shows: FILE HISTORY is read again, so a commit made meanwhile (a
    /// terminal's, seen by the watcher) is listed, and selected when it
    /// took the work in progress (specs/FileViewRefresh.tla, `LoadApply`
    /// with `Reread`).
    pub(super) fn reread_file_log(&self) {
        if self.inspect().open.with_untracked(Option::is_some) {
            self.read_file_log(true);
        }
    }

    /// Reads FILE HISTORY's list (specs/FileViewRefresh.tla, `LogRead`,
    /// `LogLand`). A first read asks one page; `reread` (the repository
    /// moved under the view) asks as many rows as are shown. A failure
    /// keeps a list shown (`Load::Ready`), its error in the pane's note
    /// with Try again, and selects its first row if none is; with no list
    /// shown it is the failure, with Try again (specs/FileViewReread.tla,
    /// `Land` with `Fix`).
    fn read_file_log(&self, reread: bool) {
        let inspect = self.inspect();
        let Some(path) = inspect.open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())) else { return };
        let shown = inspect.log.with_untracked(|l| match l {
            Load::Ready(l) => l.len(),
            _ => 0,
        });
        let n = if reread { shown.max(git::HISTORY_PAGE) } else { git::HISTORY_PAGE };
        let stop = restart(inspect.log_stop);
        inspect.paging.replace(false);
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        let asked = path.clone();
        owner.run(|| {
            spawn(async move {
                let read_stop = stop.clone();
                let result =
                    blocking(move || find::file_history(&root, &asked, n, &read_stop)).await.unwrap_or_else(|e| Err(e.to_string()));
                // Another file opened (or none), or a newer read began,
                // meanwhile: dropped.
                if stop.is_stopped() || this.inspect().open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())) != Some(path.clone()) {
                    return;
                }
                // The work in progress first, while the file is changed.
                let changed = this.snapshot.with_untracked(|s| find::change_of(&s.staged, &s.unstaged, &path).is_some());
                let first_of = |log: &Load<Vec<FileCommit>>| {
                    if changed {
                        Some(find::WORK_TREE.to_owned())
                    } else {
                        match log {
                            Load::Ready(list) => list.first().map(|f| f.commit.id.clone()),
                            _ => None,
                        }
                    }
                };
                if let Err(e) = &result
                    && inspect.log.with_untracked(|l| matches!(l, Load::Ready(_)))
                {
                    // The list shown stays; with nothing selected (the
                    // work in progress went), its first row.
                    let first = inspect.log.with_untracked(first_of);
                    batch(|| {
                        inspect.note.set(Some(e.clone().into()));
                        if inspect.at.with_untracked(Option::is_none) {
                            inspect.at.set(first);
                        }
                    });
                    return;
                }
                let (log, more) = match result {
                    Ok(page) => (Load::Ready(page.commits), page.more),
                    Err(e) => (Load::Failed(e.into()), false),
                };
                let first = first_of(&log);
                // Nothing selected, or a commit the list no longer has
                // (amended, reset away): the first row.
                let keep = inspect.at.with_untracked(|at| {
                    at.as_ref()
                        .is_some_and(|at| at == find::WORK_TREE || matches!(&log, Load::Ready(l) if l.iter().any(|f| &f.commit.id == at)))
                });
                batch(|| {
                    inspect.log.set(log);
                    inspect.more.set(more);
                    inspect.note.set(None);
                    if !keep {
                        inspect.at.set(first);
                    }
                });
            })
        });
    }

    /// FILE HISTORY nears its end: a page more of the file's commits, read
    /// from the top (as the history's pages are), one read at a time; it
    /// replaces the list only while the list is still the one it was asked
    /// of (docs/design/finding-things.md, section 5). A page that fails
    /// ends the paging and shows the pane's note with Try again.
    pub fn file_log_more(&self) {
        let inspect = self.inspect();
        if !inspect.more.get_untracked() || inspect.paging.with(|p| *p) {
            return;
        }
        let Some(path) = inspect.open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())) else { return };
        let Some(len) = inspect.log.with_untracked(|l| match l {
            Load::Ready(l) => Some(l.len()),
            _ => None,
        }) else {
            return;
        };
        let stop = restart(inspect.log_stop);
        inspect.paging.replace(true);
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        let asked = path.clone();
        owner.run(|| {
            spawn(async move {
                let read_stop = stop.clone();
                let page = blocking(move || find::file_history(&root, &asked, len + git::HISTORY_PAGE, &read_stop)).await;
                let inspect = this.inspect();
                if stop.is_stopped() || inspect.open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())) != Some(path) {
                    return;
                }
                inspect.paging.replace(false);
                let page = match page.unwrap_or_else(|e| Err(e.to_string())) {
                    Ok(page) => page,
                    Err(e) => {
                        batch(|| {
                            inspect.more.set(false);
                            inspect.note.set(Some(e.into()));
                        });
                        return;
                    }
                };
                let same = inspect.log.with_untracked(|l| matches!(l, Load::Ready(l) if l.len() == len));
                // Never fewer rows than shown.
                if same && page.commits.len() >= len {
                    batch(|| {
                        inspect.log.set(Load::Ready(page.commits));
                        inspect.more.set(page.more);
                    });
                }
            })
        });
    }

    /// The file view follows its selection: History shows the selected
    /// commit's diff of the file under the path it had there; Blame reads
    /// the file at that commit (or HEAD), once per path and revision.
    pub(super) fn follow_file(&self) {
        let this = *self;
        // Whether the file is changed, not how: a watcher's read that
        // leaves it so reads nothing again.
        let changed = computed(move || this.file_change().is_some());
        effect(move || {
            let inspect = this.inspect();
            let Some(open) = inspect.open.get() else { return };
            inspect.retry.get();
            let selected = inspect.selected();
            let log_ready = inspect.log.with(|l| matches!(l, Load::Ready(_)));
            // The work in progress went (committed, or undone): its row
            // goes, and the selection is left to the list's read again
            // (started by the read that saw it go), whose landing selects
            // the newest commit: the one that took it, when committed
            // (specs/FileViewRefresh.tla, `LoadApply`, `LogLand`).
            if selected.as_ref().is_some_and(FileCommit::is_work_tree) && !changed.get() {
                untracked(|| inspect.at.set(None));
                return;
            }
            untracked(|| match open.lens {
                Lens::History => {
                    if let Some(f) = selected.as_ref().filter(|f| f.is_work_tree()) {
                        // Its unstaged diff, else its staged one.
                        let unstaged = this.snapshot.with(|s| s.unstaged.iter().any(|u| u.path == f.path));
                        this.open_diff(if unstaged { DiffSource::Unstaged(f.path.clone()) } else { DiffSource::Staged(f.path.clone()) });
                    } else if let Some(f) = selected {
                        this.open_diff(DiffSource::Commit {
                            id: f.commit.id.clone(),
                            parent: f.commit.parents.first().cloned(),
                            path: Some(f.path.clone()),
                        });
                    }
                }
                Lens::Blame => {
                    // Wait for the history: the file's path at the
                    // selected commit comes from it.
                    if !log_ready && inspect.at.get_untracked().is_some() {
                        return;
                    }
                    let (rev, path) = match &selected {
                        // The work tree's file: the rev git's blame leaves out.
                        Some(f) if f.is_work_tree() => (find::WORK_TREE.to_owned(), f.path.clone()),
                        Some(f) => (f.commit.id.clone(), f.path.clone()),
                        None => ("HEAD".to_owned(), open.path.clone()),
                    };
                    this.read_blame(rev, path);
                }
            });
        });
    }

    fn read_blame(&self, rev: String, path: String) {
        let inspect = self.inspect();
        let key = (path.clone(), rev.clone());
        let other = inspect.blame_key.replace(Some(key.clone())).as_ref() != Some(&key);
        if let Some(cached) = inspect.blames.with(|b| b.get(&key).cloned()) {
            if let Some(old) = inspect.blame_stop.replace(None) {
                old.stop();
            }
            batch(|| {
                inspect.blame.set(Load::Ready(cached));
                // Ready to Ready: the lines are built again for it.
                if other {
                    inspect.blame_shown.update(|n| *n += 1);
                }
            });
            return;
        }
        let stop = restart(inspect.blame_stop);
        inspect.blame.set(Load::Loading);
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let (r, p, read_stop) = (rev.clone(), path.clone(), stop.clone());
                let result = blocking(move || find::blame(&root, (r != find::WORK_TREE).then_some(r.as_str()), &p, &read_stop))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                let inspect = this.inspect();
                if stop.is_stopped() {
                    return;
                }
                let still = inspect.open.with_untracked(|o| o.as_ref().is_some_and(|o| o.lens == Lens::Blame))
                    && untracked(|| inspect.selected()).map_or_else(|| ("HEAD".to_owned(), path.clone()), |f| (f.commit.id, f.path))
                        == (rev.clone(), path.clone());
                if !still {
                    return;
                }
                let load = match result {
                    Ok(b) => Load::Ready(b),
                    Err(e) => Load::Failed(e.into()),
                };
                if let Load::Ready(b) = &load
                    && rev != find::WORK_TREE
                {
                    inspect.blames.with(|m| m.insert((path, rev), b.clone()));
                }
                inspect.blame.set(load);
            })
        });
    }

    /// A blame run's commit pressed: the file view closes and the history
    /// selects it. A commit the history has not loaded is looked for over
    /// up to five more pages, then found by the history search in Sha
    /// scope.
    pub fn select_in_history(&self, id: String) {
        glide(motion::BASE);
        self.close_file();
        if self.row_of(&id).is_some() {
            self.select_and_reveal(&id);
            self.focus().history.set(true);
            return;
        }
        if self.search().shown.with_untracked(Option::is_some) {
            self.search_for(Scope::Sha, id);
            return;
        }
        self.inspect().seek.replace(Some((id, SEEK_PAGES)));
        self.seek_landed();
    }

    /// A read landed while a blame's commit is looked for: selected once
    /// listed; else another page, while pages remain; else the search.
    pub(super) fn seek_landed(&self) {
        let inspect = self.inspect();
        let Some((id, pages)) = inspect.seek.with(|s| s.clone()) else { return };
        if self.row_of(&id).is_some() {
            inspect.seek.replace(None);
            self.select_and_reveal(&id);
            self.focus().history.set(true);
            return;
        }
        let more = self.snapshot.with_untracked(|s| s.more);
        if more && pages > 0 {
            inspect.seek.replace(Some((id, pages - 1)));
            self.load_more();
        } else {
            inspect.seek.replace(None);
            self.search_for(Scope::Sha, id);
        }
    }
}
