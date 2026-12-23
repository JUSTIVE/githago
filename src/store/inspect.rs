//! The file view (docs/design/finding-things.md, A16): a file's history,
//! following renames, with each commit's diff of it, and its blame. It
//! takes the middle and right panes; the sidebar stays.

use nsh_core::prelude::*;

use super::{Load, Store};
use crate::diff_options::PatchFacts;
use crate::find::{self, Blame, FileCommit};
use crate::git::{self, Commit, CommitDetail, DiffSource, FileText, Stop};
use crate::settings::FileDisplay;
use crate::ui::controls::{glide, glide_frames};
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
    /// The diff the view was opened from (History / Blame in a single-file
    /// diff, ⇧⌘H): Back returns to it. `None` when opened from the
    /// history, where Back goes to the history.
    pub from: Option<DiffSource>,
}

/// A file's text as the File display shows it, read off the engine thread
/// (docs/design/file-display.md).
#[derive(Clone, PartialEq, Debug)]
pub enum TextRead {
    /// Its text and what it says of itself (too large to draw at once).
    Text(SharedString, PatchFacts),
    Binary,
    /// The revision (or the work tree) has no such file.
    Missing,
}

/// How the diff pane comes back when the file view returns to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Return {
    /// In from the trailing edge, as a diff opens.
    Enter,
    /// The same diff was shown: no motion.
    Still,
    /// Another diff: it fades in place.
    Fade,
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
    /// The text of the file at `at` (the File display).
    pub text: Signal<Load<TextRead>>,
    /// The (revision, path) of the text in `text`: the body draws it only
    /// when it is the one asked for last.
    pub text_of: Signal<Option<(String, String)>>,
    /// Show anyway was pressed on this file's large text.
    pub text_forced: Signal<bool>,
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
    /// How the diff pane comes back after Back to a diff
    /// ([`Return`]); read once, as the pane is built.
    pub back: Stored<Return>,
    /// How far the diff the view stands on was scrolled, in points: taken
    /// as the view opens from a diff (and as it returns to it), applied by
    /// the pane that shows the same diff next, so the middle does not jump.
    pub scroll: Stored<Option<f32>>,
    /// Reads the scroll offset of the diff shown now (the diff pane's or
    /// the file view's), registered as each is built; `None` once it is
    /// gone or has nothing to read.
    probe: Stored<Option<ScrollProbe>>,
    /// Reads the file view's top line, by its number in the new text (from
    /// 1), as the body shown registered it.
    top_line: Stored<Option<ScrollProbe32>>,
    /// The line a Diff, Full or File switch keeps at the top: noted as the
    /// display is chosen, taken by the body that is built for it.
    pub keep_line: Stored<Option<u32>>,
    /// The diff pane takes the keyboard (its History button) as it comes
    /// back from the file view, once.
    pub refocus: Stored<bool>,
    /// The commit the view was opened on, when it was opened from that
    /// commit's file: its row until the list names it (and for good when
    /// the list never does: a merge's first-parent diff).
    origin: Signal<Option<Commit>>,
    /// The Commit pane's details: those of the commit selected here
    /// ([`Inspect::commit`]).
    pub detail: Signal<Load<CommitDetail>>,
    /// Bumped by the Commit pane's Try again: its details read again.
    pub detail_retry: Signal<u64>,
    /// The Commit pane's newest read (a held ↓ only lands the last).
    detail_read: Stored<u64>,
    /// The commit the view was opened on is looked for in the list's older
    /// pages (it was not in the first one).
    seeking: Signal<bool>,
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
    /// The texts read while the view lives, by (revision, path); never the
    /// work tree's.
    texts: Stored<std::collections::HashMap<(String, String), TextRead>>,
    /// The (revision, path) of the text asked last, and how many reads
    /// began (an older one landing later is dropped).
    text_key: Stored<Option<(String, String)>>,
    /// `text_key`, tracked: only a body drawing the skeleton for a stale
    /// text listens to it, so it is built again once the key comes back
    /// to the text held (a code view must not be rebuilt as a read starts).
    text_asked: Signal<Option<(String, String)>>,
    text_read: Stored<u64>,
}

/// Reads a diff's scroll offset ([`Inspect::watch_scroll`]).
type ScrollProbe32 = std::rc::Rc<dyn Fn() -> Option<u32>>;
type ScrollProbe = std::rc::Rc<dyn Fn() -> Option<f32>>;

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
            back: stored(Return::Enter),
            scroll: stored(None),
            probe: stored(None),
            top_line: stored(None),
            keep_line: stored(None),
            refocus: stored(false),
            origin: signal(None),
            detail: signal(Load::Loading),
            detail_retry: signal(0),
            detail_read: stored(0),
            seeking: signal(false),
            seek: stored(None),
            blames: stored(std::collections::HashMap::new()),
            log_stop: stored(None),
            paging: stored(false),
            blame_stop: stored(None),
            blame_key: stored(None),
            texts: stored(std::collections::HashMap::new()),
            text_key: stored(None),
            text_asked: signal(None),
            text_read: stored(0),
            text: signal(Load::Loading),
            text_of: signal(None),
            text_forced: signal(false),
        }
    }

    /// Whether the commit the view was opened on is still looked for in
    /// older pages of the list (tracked): the "not in this file's log"
    /// line waits for it to end, and the blame waits for the list.
    pub fn seeking(&self) -> bool {
        self.seeking.get()
    }

    /// The commit selected here, whose details the right pane shows
    /// (tracked): its row's, else the commit the view was opened on while
    /// the list does not name it. `None` for the work in progress, which
    /// is not a commit, and before either is known.
    pub fn commit(&self) -> Option<Commit> {
        match self.selected() {
            Some(f) if f.is_work_tree() => None,
            Some(f) => Some(f.commit),
            None => {
                let at = self.at.get()?;
                self.origin.with(|o| o.clone().filter(|c| c.id == at))
            }
        }
    }

    /// The commit whose diff the view was opened from (untracked): the log
    /// is read from it as well as from HEAD, so it is listed even when
    /// HEAD's branch does not contain it.
    fn origin_commit(&self) -> Option<String> {
        self.open.with_untracked(|o| match o.as_ref().and_then(|o| o.from.as_ref()) {
            Some(DiffSource::Commit { id, .. }) => Some(id.clone()),
            _ => None,
        })
    }

    /// The (revision, path) a blame reads: the selected commit's, the work
    /// tree's, else the commit the view was opened on when the list does
    /// not name it (another branch, a merge's first-parent diff), else HEAD.
    fn blame_target(&self, open_path: &str) -> (String, String) {
        match untracked(|| self.selected()) {
            Some(f) if f.is_work_tree() => (find::WORK_TREE.to_owned(), f.path),
            Some(f) => (f.commit.id, f.path),
            None => match self.at.get_untracked() {
                Some(at) if at != find::WORK_TREE => (at, open_path.to_owned()),
                _ => ("HEAD".to_owned(), open_path.to_owned()),
            },
        }
    }

    /// Forgets the texts read: another file is shown.
    fn reset_text(&self) {
        self.texts.with(std::collections::HashMap::clear);
        self.text_key.replace(None);
        self.text_asked.set(None);
        self.text_forced.set(false);
        self.keep_line.replace(None);
        batch(|| {
            self.text_of.set(None);
            self.text.set(Load::Loading);
        });
    }

    /// Whether the text held is not the one asked for last (tracked); a
    /// text held while nothing has been asked yet counts as stale, so a
    /// read that lands after `reset_text` never shows under another file.
    pub fn text_stale(&self) -> bool {
        let of = self.text_of.get();
        self.text_key.with(|k| of.is_some() && *k != of)
    }

    /// Listens for the key asked to move (tracked; see `text_asked`).
    pub fn track_text_asked(&self) {
        self.text_asked.with(|_| ());
    }

    /// Registers how to read the scroll offset of the diff that is shown
    /// (the newest registration wins).
    pub fn watch_scroll(&self, read: impl Fn() -> Option<f32> + 'static) {
        self.probe.replace(Some(std::rc::Rc::new(read)));
    }

    /// Registers how to read the line at the top of the body shown (the
    /// newest registration wins).
    pub fn watch_top_line(&self, read: impl Fn() -> Option<u32> + 'static) {
        self.top_line.replace(Some(std::rc::Rc::new(read)));
    }

    /// The new-text line at the top of the body shown now, if one can be
    /// read.
    fn top(&self) -> Option<u32> {
        let read = self.top_line.with(|p| p.clone())?;
        read()
    }

    /// The scroll offset of the diff shown now, if one can be read.
    fn scrolled(&self) -> Option<f32> {
        let read = self.probe.with(|p| p.clone())?;
        read()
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
    /// What the file view's History lens shows of the file (tracked): the
    /// saved choice.
    pub fn file_display(&self) -> FileDisplay {
        self.handles.with(|h| h.5).display.get()
    }

    /// Whether the file view shows the file's text, not a diff (tracked):
    /// its History lens in File.
    pub fn shows_file_text(&self) -> bool {
        self.file_display() == FileDisplay::File && self.inspect().open.with(|o| o.as_ref().is_some_and(|o| o.lens == Lens::History))
    }

    /// Chooses Diff, Full or File, kept in Settings for every tab.
    pub fn set_file_display(&self, display: FileDisplay) {
        if let Some(p) = self.handles_prefs() {
            if p.values.with_untracked(|s| s.file_display) != display {
                // The line at the top stays at the top in the next body.
                let inspect = self.inspect();
                let history = inspect.open.with_untracked(|o| o.as_ref().is_some_and(|o| o.lens == Lens::History));
                let line = if history { inspect.top() } else { None };
                inspect.keep_line.replace(line);
            }
            p.update(|s| s.file_display = display);
        }
    }

    /// Whether the diff is read with the whole file as context (tracked):
    /// the file view's History lens in Full. The saved context is not
    /// changed by it.
    pub fn reads_whole_file(&self) -> bool {
        self.file_display() == FileDisplay::Full && self.inspect().open.with(|o| o.as_ref().is_some_and(|o| o.lens == Lens::History))
    }

    /// Show anyway, on a large file's text.
    pub fn show_large_text(&self) {
        self.inspect().text_forced.set(true);
    }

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
        // Opened from this file's single-file diff: the diff stays where it
        // is (a commit's file selects that commit), and Back returns to it.
        let from = if inspect.open.with_untracked(Option::is_none) {
            self.diff
                .get_untracked()
                .filter(|d| d.path() == Some(path.as_str()) && !matches!(d, DiffSource::Untracked(_) | DiffSource::Conflict(_)))
        } else {
            None
        };
        let at = match &from {
            Some(DiffSource::Commit { id, .. }) => Some(id.clone()),
            _ => None,
        };
        inspect.blame_key.replace(None);
        inspect.reset_text();
        // The commit read, whose details the right pane keeps showing.
        let origin = self.selected_commit.get_untracked().filter(|c| at.as_ref() == Some(&c.id));
        // Where the diff was read, for the file view to stand on.
        inspect.scroll.replace(if from.is_some() { inspect.scrolled() } else { None });
        inspect.seeking.set(at.is_some());
        // The column arrives while the diff glides to its new width.
        // (Frames only: a create or delete fade would fade the diff's leading
        // group, which flies to the file view's header.)
        if from.is_some() {
            glide_frames(motion::BASE);
        }
        batch(|| {
            if from.is_none() {
                self.stash().selected.set(None);
            } else {
                self.progress().lines.set(None);
                self.progress().hunk.set(None);
            }
            inspect.blames.with(std::collections::HashMap::clear);
            inspect.origin.set(origin);
            inspect.at.set(at);
            inspect.log.set(Load::Loading);
            inspect.more.set(false);
            inspect.blame.set(Load::Loading);
            inspect.note.set(None);
            inspect.open.set(Some(FileOpen { path, lens, from }));
            inspect.focus.update(|n| *n += 1);
        });
        self.read_file_log(false);
    }

    /// Another file pressed in the Commit pane's CHANGED FILES: the file
    /// view moves to it at the same commit. The diff it was opened from
    /// (Back) and the commit stay; the list of the new file is read with
    /// the commit sought in it, as opening from a diff does.
    pub fn switch_file(&self, path: String) {
        let inspect = self.inspect();
        let Some(open) = inspect.open.get_untracked() else { return };
        if open.path == path {
            return;
        }
        let at = inspect.at.get_untracked().filter(|a| a != find::WORK_TREE);
        let commit = untracked(|| inspect.commit());
        inspect.blame_key.replace(None);
        inspect.reset_text();
        inspect.scroll.replace(None);
        inspect.seeking.set(at.is_some());
        batch(|| {
            inspect.blames.with(std::collections::HashMap::clear);
            // The row it was on stands in for the list while it is read
            // again: the Commit pane keeps the commit (no blank body, no
            // second read).
            inspect.origin.set(commit.clone());
            inspect.log.set(Load::Loading);
            inspect.more.set(false);
            inspect.blame.set(Load::Loading);
            inspect.note.set(None);
            inspect.open.set(Some(FileOpen { path: path.clone(), ..open.clone() }));
        });
        // The middle shows that commit's diff of the new file at once.
        if open.lens == Lens::History
            && let Some(c) = commit
        {
            self.open_diff(DiffSource::Commit { id: c.id.clone(), parent: c.parents.first().cloned(), path: Some(path) });
        }
        self.read_file_log(false);
    }

    /// Open in Changes (the Commit pane's work in progress): leaves the
    /// file view for the work in progress, with the file's diff open
    /// (unstaged, else staged).
    pub fn open_in_changes(&self) {
        let Some(path) = self.inspect().open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())) else { return };
        let unstaged = self.snapshot.with_untracked(|s| s.unstaged.iter().any(|u| u.path == path));
        glide_frames(motion::BASE);
        self.leave_file();
        self.select(None);
        self.open_diff(if unstaged { DiffSource::Unstaged(path) } else { DiffSource::Staged(path) });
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

    /// Closes the file view: back to the diff it was opened from, else the
    /// history and details.
    pub fn close_file(&self) {
        self.end_file(true);
    }

    /// Leaves the file view for the history (a commit chosen, a search,
    /// Insights): the diff it was opened from is not restored.
    pub fn leave_file(&self) {
        self.end_file(false);
    }

    fn end_file(&self, restore: bool) {
        let inspect = self.inspect();
        let Some(from) = inspect.open.with_untracked(|o| o.as_ref().map(|o| o.from.clone())) else { return };
        for slot in [inspect.log_stop, inspect.blame_stop] {
            if let Some(stop) = slot.replace(None) {
                stop.stop();
            }
        }
        inspect.paging.replace(false);
        inspect.seeking.set(false);
        inspect.blame_key.replace(None);
        let scrolled = inspect.scrolled();
        // The column goes while the diff glides back to its width.
        if restore && from.is_some() {
            glide_frames(motion::BASE);
        }
        batch(|| {
            inspect.open.set(None);
            inspect.at.set(None);
            inspect.note.set(None);
            match from.filter(|_| restore) {
                Some(source) => {
                    let same = self.diff.with_untracked(|d| d.as_ref() == Some(&source));
                    // The same diff keeps its place; another starts at the top.
                    let kept = if same { scrolled.or_else(|| inspect.scroll.with(|s| *s)) } else { None };
                    inspect.scroll.replace(kept);
                    inspect.refocus.replace(true);
                    inspect.back.replace(if same { Return::Still } else { Return::Fade });
                    self.open_diff(source);
                }
                None => self.diff.set(None),
            }
        });
    }

    /// Try again: the history (and so the blame) read again. A list shown
    /// (a read again or a page more failed) is read again as far as shown,
    /// and stays if this read fails too.
    pub fn retry_file(&self) {
        let inspect = self.inspect();
        inspect.blames.with(std::collections::HashMap::clear);
        inspect.texts.with(std::collections::HashMap::clear);
        inspect.text_key.replace(None);
        inspect.text_asked.set(None);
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
        let with = inspect.origin_commit();
        owner.run(|| {
            spawn(async move {
                let read_stop = stop.clone();
                let result = blocking(move || find::file_history(&root, &asked, n, with.as_deref(), &read_stop))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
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
                        // A seek ends here too: a blame waits on it
                        // (specs/FileHistoryBlameAtStuck.cfg).
                        inspect.seeking.set(false);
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
                // The commit the view was opened on is not in this page:
                // older pages are read until it is listed or they end.
                let seeking = !keep && more && inspect.seeking.get_untracked() && matches!(log, Load::Ready(_));
                let given_up = !keep && !seeking && inspect.seeking.get_untracked();
                batch(|| {
                    inspect.log.set(log);
                    inspect.more.set(more);
                    inspect.note.set(None);
                    // At the end of the list and still unlisted: the row
                    // stays unselected (the pane says so) and the middle
                    // stays on that commit's diff.
                    if !keep && !seeking && !given_up {
                        inspect.at.set(first);
                    }
                });
                if seeking {
                    this.file_log_more();
                } else {
                    inspect.seeking.set(false);
                }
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
        let with = inspect.origin_commit();
        owner.run(|| {
            spawn(async move {
                let read_stop = stop.clone();
                let page = blocking(move || find::file_history(&root, &asked, len + git::HISTORY_PAGE, with.as_deref(), &read_stop)).await;
                let inspect = this.inspect();
                if stop.is_stopped() || inspect.open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())) != Some(path) {
                    return;
                }
                inspect.paging.replace(false);
                let page = match page.unwrap_or_else(|e| Err(e.to_string())) {
                    Ok(page) => page,
                    Err(e) => {
                        inspect.seeking.set(false);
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
                    let more = page.more;
                    let listed = inspect.at.with_untracked(|at| {
                        at.as_ref().is_none_or(|at| at == find::WORK_TREE || page.commits.iter().any(|f| &f.commit.id == at))
                    });
                    batch(|| {
                        inspect.log.set(Load::Ready(page.commits));
                        inspect.more.set(more);
                    });
                    // The commit the view was opened on: on to the next page.
                    if inspect.seeking.get_untracked() {
                        if !listed && more {
                            this.file_log_more();
                        } else {
                            inspect.seeking.set(false);
                        }
                    }
                }
            })
        });
    }

    /// The Commit pane's details follow the commit selected in FILE
    /// HISTORY: the history's own details when they are of that commit,
    /// else read off the thread (a newer selection drops an older read).
    pub(super) fn follow_commit_pane(&self) {
        let this = *self;
        let inspect = self.inspect();
        let wanted = computed(move || inspect.commit().map(|c| (c.id, c.parents.first().cloned())));
        effect(move || {
            inspect.detail_retry.get();
            let Some((id, parent)) = wanted.get() else { return };
            let n = inspect.detail_read.with(|n| {
                *n += 1;
                *n
            });
            let held = this.selected_commit.with_untracked(|c| c.as_ref().is_some_and(|c| c.id == id));
            if held && let Load::Ready(d) = this.detail.get_untracked() {
                inspect.detail.set(Load::Ready(d));
                return;
            }
            inspect.detail.set(Load::Loading);
            let root = this.root();
            spawn(async move {
                let result = blocking(move || CommitDetail::load(&root, &id, parent.as_deref())).await;
                if inspect.detail_read.with(|r| *r) == n {
                    inspect.detail.set(Load::of(result));
                }
            });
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
            // The commit the view was opened on is looked for in older
            // pages: the blame waits for it (tracked, so it reads when the
            // search ends).
            let seeking = inspect.seeking.get();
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
                    if seeking || (!log_ready && inspect.at.get_untracked().is_some()) {
                        return;
                    }
                    let (rev, path) = inspect.blame_target(&open.path);
                    this.read_blame(rev, path);
                }
            });
        });
    }

    /// The File display reads the file's text at the selected commit (the
    /// work tree's for the work in progress), once per revision and path;
    /// the text shown stays until the new one lands.
    pub(super) fn follow_text(&self) {
        let this = *self;
        effect(move || {
            let inspect = this.inspect();
            let Some(open) = inspect.open.get() else { return };
            inspect.retry.get();
            let selected = inspect.selected();
            let at = inspect.at.get();
            if open.lens != Lens::History || this.file_display() != FileDisplay::File {
                return;
            }
            // The work tree's text is read again as the repository is.
            if selected.as_ref().is_some_and(FileCommit::is_work_tree) {
                this.snapshot.with(|_| ());
            }
            untracked(|| {
                let (rev, path) = match selected {
                    Some(f) if f.is_work_tree() => (None, f.path),
                    Some(f) => (Some(f.commit.id), f.path),
                    None => match at {
                        Some(a) if a != find::WORK_TREE => (Some(a), open.path.clone()),
                        _ => return,
                    },
                };
                this.read_text(rev, path);
            });
        });
    }

    fn read_text(&self, rev: Option<String>, path: String) {
        let inspect = self.inspect();
        let key = (rev.clone().unwrap_or_else(|| find::WORK_TREE.to_owned()), path.clone());
        let other = inspect.text_key.replace(Some(key.clone())).as_ref() != Some(&key);
        inspect.text_asked.set(Some(key.clone()));
        if other {
            inspect.text_forced.set(false);
            // The line at the top of the text shown stays at the top of
            // this version's (a step through FILE HISTORY).
            if let Some(line) = inspect.top() {
                inspect.keep_line.replace(Some(line));
            }
        }
        if rev.is_some()
            && let Some(cached) = inspect.texts.with(|t| t.get(&key).cloned())
        {
            inspect.text_read.with(|n| *n += 1);
            batch(|| {
                inspect.text_of.set(Some(key));
                inspect.text.set(Load::Ready(cached));
            });
            return;
        }
        let n = inspect.text_read.with(|n| {
            *n += 1;
            *n
        });
        // The text shown stays until the new one lands; with none, loading.
        if !inspect.text.with_untracked(|t| matches!(t, Load::Ready(_))) {
            inspect.text.set(Load::Loading);
        }
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let (r, p) = (rev.clone(), path.clone());
                let result = blocking(move || FileText::read(&root, r.as_deref(), &p)).await.unwrap_or_else(|e| Err(e.to_string()));
                let inspect = this.inspect();
                if inspect.text_read.with(|r| *r) != n {
                    return;
                }
                let load = match result {
                    Ok(FileText::Text(t)) => {
                        let facts = PatchFacts::of(&t);
                        Load::Ready(TextRead::Text(SharedString::from(t), facts))
                    }
                    Ok(FileText::Binary) => Load::Ready(TextRead::Binary),
                    Ok(FileText::Missing) => Load::Ready(TextRead::Missing),
                    Err(e) => Load::Failed(e.into()),
                };
                if let Load::Ready(t) = &load
                    && rev.is_some()
                {
                    inspect.texts.with(|m| m.insert(key.clone(), t.clone()));
                }
                // The work tree's text changed under the view (a save): the
                // code view is built again, at the line it shows now.
                if rev.is_none() && inspect.text.with_untracked(|old| *old != load) {
                    if let Some(line) = inspect.top() {
                        inspect.keep_line.replace(Some(line));
                    }
                }
                batch(|| {
                    inspect.text_of.set(Some(key));
                    inspect.text.set(load);
                });
            })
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
                let open_path = inspect.open.with_untracked(|o| o.as_ref().map(|o| o.path.clone())).unwrap_or_default();
                let still = inspect.open.with_untracked(|o| o.as_ref().is_some_and(|o| o.lens == Lens::Blame))
                    && inspect.blame_target(&open_path) == (rev.clone(), path.clone());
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
    /// up to five more pages, then found by the history search.
    pub fn select_in_history(&self, id: String) {
        glide(motion::BASE);
        self.leave_file();
        if self.row_of(&id).is_some() {
            self.select_and_reveal(&id);
            self.focus().history.set(true);
            return;
        }
        if self.search().lit.with_untracked(Option::is_some) {
            self.search_for(id);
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
            self.search_for(id);
        }
    }
}
