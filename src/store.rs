//! The window's state: the repository snapshot and what the user picked.

use std::path::{Path, PathBuf};

use nsh_core::prelude::*;

use crate::ui::controls::glide;

use crate::actions::CommitAction;
use crate::diff_options::{DiffOptions, PatchFacts};
use crate::find;
use crate::git::{self, BranchOp, Commit, CommitDetail, DiffSource, Discard, FileChange, Op, Remote, Snapshot, StashOp};
use crate::github::{self, Hub};
use crate::graph::{self, Row};
use crate::hunks::{Apply, Pick, Take};
use crate::image_diff::ImagePair;
use crate::ref_tree::RefTree;
use crate::operation::{self, Follow, MergePlan, Operation, PushPlan, RemoteUrl};
use crate::undo::{History, Kind, Position, Refused, Step};

mod authors;
mod hubbing;
mod insights;
mod inspect;
mod narrow;
mod search;

pub use authors::Picks;
pub use hubbing::Hubbing;
#[cfg(debug_assertions)]
pub use insights::insights_hold;
pub use insights::{CHANGED_STEP, Insights, LinesState};
pub use inspect::{Inspect, Lens, Return, TextRead};
pub use narrow::{Narrow, Shared};
#[cfg(debug_assertions)]
pub use search::search_hold;
pub use search::{Search, SeekTo};

pub use crate::settings::FileView;

/// A list of changed files whose folders open and close (Tree view).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FileGroup {
    Conflicted,
    Unstaged,
    Staged,
}

/// A field of a [`Prompt`].
#[derive(Clone)]
pub struct PromptField {
    pub placeholder: &'static str,
    pub initial: String,
    pub multiline: bool,
    /// The field may be left blank (a stash's message): its confirm stays
    /// enabled while it is.
    pub optional: bool,
    /// Why this field's value cannot be confirmed, shown under it (the
    /// confirm disabled), and a note that is no error (`Not encrypted.`):
    /// for fields past the first (Add remote's URL). `Prompt.check` stays
    /// the first field's.
    pub check: Option<FieldCheck>,
}

impl PromptField {
    /// A single-line field that must be filled.
    pub fn line(placeholder: &'static str, initial: impl Into<String>) -> Self {
        Self { placeholder, initial: initial.into(), multiline: false, optional: false, check: None }
    }
}

/// Why a field's value cannot be confirmed, or `None` when it can.
pub type Check = std::rc::Rc<dyn Fn(&str) -> Option<String>>;

/// A field's own check: `Err` why it can't be confirmed, `Ok` a note to
/// show under it (none when `None`).
pub type FieldCheck = std::rc::Rc<dyn Fn(&str) -> Result<Option<String>, String>>;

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
    pub check: Option<Check>,
}

/// A loaded value, or why it is not there.
#[derive(Clone, PartialEq, Debug)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(SharedString),
}

/// What a patch brings with it, read with it off the engine thread
/// ([`Store::patch_extra`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PatchExtra {
    pub facts: PatchFacts,
    /// An image's old and new versions, instead of "binary file" (D4).
    pub images: Option<ImagePair>,
    /// Show anyway was pressed on this file's large diff.
    pub forced: bool,
    /// The patch was read with the whole file as context (the file view's
    /// Full), not the saved context: what a body checks before it draws
    /// the patch as its own.
    pub whole: bool,
}

impl PatchExtra {
    /// The patch waits behind a notice: large, and not asked for.
    pub fn held(&self) -> bool {
        self.facts.large() && !self.forced && self.images.is_none()
    }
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
    /// The loads in flight the watcher did not start: what the toolbar's
    /// Refresh glyph shows (A2: a watcher read never turns it).
    shown_in_flight: usize,
    /// How many commits a load reads: a page more each time the history
    /// is scrolled near its end (`Store::load_more`). It only grows, and a
    /// load reads it as it starts (specs/HistoryPage.tla).
    limit: usize,
    /// `started` when a stash Pop or Apply stopped (`Progress.stash` was
    /// set): only a load with a later generation may clear the stop or the
    /// resolutions, so an older read, in flight when Pop started, never
    /// does (specs/StashStop.tla, `StashStopGen.cfg`).
    stash_from: u64,
}

impl Default for Loads {
    fn default() -> Self {
        Self { started: 0, applied: 0, in_flight: 0, shown_in_flight: 0, limit: git::HISTORY_PAGE, stash_from: 0 }
    }
}

impl Loads {
    /// A load starts (`StartLoad`, `Change`; specs/Watcher.tla `Fire` for
    /// one the watcher starts): its generation.
    fn start(&mut self, watcher: bool) -> u64 {
        self.started += 1;
        self.in_flight += 1;
        if !watcher {
            self.shown_in_flight += 1;
        }
        self.started
    }

    /// Load `generation` finished (`Finish`): whether to apply it.
    fn finish(&mut self, generation: u64, watcher: bool) -> bool {
        self.in_flight = self.in_flight.saturating_sub(1);
        if !watcher {
            self.shown_in_flight = self.shown_in_flight.saturating_sub(1);
        }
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

/// Who started a load of the repository.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Origin {
    /// The user's Refresh (toolbar, Cmd-R): the one read that forces a
    /// status pass over the other worktrees.
    Refresh,
    /// A tab shown, a page, a fetch's read, or an operation's own read.
    User,
    /// The read after a user's stash or branch operation that adds,
    /// removes or renames a sidebar row: the rows glide as it lands.
    Glide,
    /// The file-system watcher (A2): no glide, no Refresh glyph.
    Watcher,
}

/// What the sidebar shows (docs/design/sidebar-tabs.md): one tab at a time,
/// at the sidebar's full height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarTab {
    #[default]
    Branches,
    Worktrees,
    Stashes,
    GitHub,
}

/// What the sidebar's tabs keep for the repository (docs/design/
/// sidebar-tabs.md), for the session, not saved. Behind one handle.
#[derive(Clone, Copy)]
pub struct SidebarState {
    /// The shown tab; every repository opens on Branches.
    pub tab: Signal<SidebarTab>,
    /// The Worktrees, Stashes and GitHub tabs' own queries (`Store::filter`
    /// is Branches').
    pub worktree_filter: Signal<String>,
    pub stash_filter: Signal<String>,
    pub hub_filter: Signal<String>,
    /// The folder rows of the ref trees the user opened or closed (docs/
    /// design/sidebar-tree-and-accent-selection.md, 2.3), by list and
    /// path (`feature/`, `origin/feature/`), one signal per list
    /// (`RefTree::index`): a press in LOCAL makes only LOCAL's tree again.
    /// A folder not in it takes its default. Kept for the session, per
    /// repository; not saved.
    pub folders: [Signal<std::collections::HashMap<String, bool>>; 4],
    /// The folders closed while the list's query is in, per list; cleared
    /// as that list's query changes. (A query opens every folder; a press
    /// closes one for it.)
    pub query_closed: [Signal<std::collections::HashSet<String>>; 4],
}

impl SidebarState {
    /// `tree`'s open and closed folders.
    pub fn folders(self, tree: RefTree) -> Signal<std::collections::HashMap<String, bool>> {
        self.folders[tree.index()]
    }

    /// `tree`'s folders closed for its current query.
    pub fn query_closed(self, tree: RefTree) -> Signal<std::collections::HashSet<String>> {
        self.query_closed[tree.index()]
    }
}

impl SidebarTab {
    pub const ALL: [SidebarTab; 4] = [SidebarTab::Branches, SidebarTab::Worktrees, SidebarTab::Stashes, SidebarTab::GitHub];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub fn at(index: usize) -> SidebarTab {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// The tab's name: the heading and the tab's spoken name.
    pub fn name(self) -> &'static str {
        match self {
            SidebarTab::Branches => "Branches",
            SidebarTab::Worktrees => "Worktrees",
            SidebarTab::Stashes => "Stashes",
            SidebarTab::GitHub => "GitHub",
        }
    }
}

/// Where the keyboard focus goes once the read of a sidebar row's own
/// operation lands (docs/design/everyday-git-1.md, section 6, "Focus
/// after actions"): the row it acted on is gone or renamed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowFocus {
    /// The stash row now at this place on the list (the next one), else
    /// the last (the previous one), else the STASHES header: after a Pop
    /// or Drop.
    Stash(usize),
    /// The LOCAL row of this name: after a Rename, its new name.
    Local(String),
    /// After a Delete: the first row after `name`'s in `keys` (the rows
    /// LOCAL showed when it was chosen) that is still shown, else the last,
    /// else the LOCAL header.
    LocalAfter { keys: Vec<String>, name: String },
    /// The same for TAGS after a tag's Delete.
    TagAfter { keys: Vec<String>, name: String },
}

/// What the last read of a remote's tags says about one tag
/// (docs/design/tag-menu.md, section 5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteTag {
    /// Not read (yet), or the read failed: git decides.
    Unknown,
    Absent,
    /// The remote has it, holding this object.
    Has(String),
}

/// The tags each remote has, read in the background (never on a menu's
/// path): remote name to tag name to object.
#[derive(Default)]
struct RemoteTags {
    by_remote: std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    /// A first tag menu has started the reads: every fetch reads again.
    asked: bool,
    reading: bool,
    /// A fetch ended while a read ran: read once more.
    again: bool,
    /// Bumped by githago's own push or delete ([`Store::note_remote_tag`]):
    /// a read that started before lands nothing and reads again, so it
    /// never undoes the note (specs/RemoteTagsCache.tla, `Gen`).
    notes: u64,
}

/// How often the watcher looks (A2): `.git`'s metadata each check, every
/// `WATCH_STAT` in front and `WATCH_STAT_AWAY` otherwise (and the changed
/// files' stat data, while there are at most `WATCH_FILES_EACH` of them),
/// the work tree's status and those files every `WATCH_STATUS` in front
/// and `WATCH_STATUS_AWAY` otherwise, and once at once when the app comes
/// to the front (where the user looks after editing elsewhere). A burst of changes read once it has been quiet
/// for `WATCH_QUIET` (or, while it goes on, every `WATCH_CEILING`). A
/// status slower than `WATCH_SLOW` asks whether the index is stale, and
/// the index is repaired at most every `WATCH_REPAIR`.
const WATCH_TICK: std::time::Duration = std::time::Duration::from_millis(100);
const WATCH_STAT: std::time::Duration = std::time::Duration::from_millis(500);
const WATCH_STAT_AWAY: std::time::Duration = std::time::Duration::from_secs(3);
const WATCH_STATUS: std::time::Duration = std::time::Duration::from_secs(5);
const WATCH_STATUS_AWAY: std::time::Duration = std::time::Duration::from_secs(30);
const WATCH_QUIET: std::time::Duration = std::time::Duration::from_millis(300);
const WATCH_CEILING: std::time::Duration = std::time::Duration::from_secs(2);
const WATCH_FILES_EACH: usize = 500;
const WATCH_SLOW: std::time::Duration = std::time::Duration::from_millis(25);
const WATCH_REPAIR: std::time::Duration = std::time::Duration::from_secs(10);

/// A change the watcher saw and has not read yet: a burst, read once
/// quiet (specs/Watcher.tla, `pending`).
#[derive(Clone, Copy, Debug)]
struct Pending {
    first: nsh_core::time::Instant,
    last: nsh_core::time::Instant,
    /// `Loads.started` when it was seen: a load started after it reads it.
    started: u64,
}

/// What one check of the watcher found: the `.git` signature, the
/// changed files' stat data (when looked at), the status (every
/// `WATCH_STATUS`), and whether it repaired a stale index.
struct WatchCheck {
    signature: u64,
    files: Option<u64>,
    status: Option<(Vec<FileChange>, Vec<FileChange>)>,
    repaired: bool,
}

/// The file-system watcher's state (A2, specs/Watcher.tla). It runs only
/// while the tab's repository view is mounted (the tab shown), and only
/// after a first read: never for a hidden, lazy or closed tab.
#[derive(Default)]
struct Watch {
    /// Bumped by each start and stop: an older run's tick or check does
    /// nothing.
    run: u64,
    on: bool,
    /// The `.git` signature the newest applied load read under: what a
    /// check compares with. githago's own writes come before its own
    /// read, so they are in it.
    baseline: Option<u64>,
    /// The signature and work-tree files' stat data the last check saw
    /// (a further change re-arms).
    seen: Option<(u64, Option<u64>)>,
    checking: bool,
    /// When the watcher last repaired a stale index (`git::repair_index`).
    last_repair: Option<nsh_core::time::Instant>,
    last_stat: Option<nsh_core::time::Instant>,
    last_status: Option<nsh_core::time::Instant>,
    /// Whether the app was in front at the last tick: coming to the front
    /// checks the status at once.
    away: bool,
    pending: Option<Pending>,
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
    /// The repository's remotes (Settings ▸ Repositories), read when
    /// asked ([`Store::load_remotes`]), never with every read.
    pub urls: Signal<Load<Vec<RemoteUrl>>>,
    /// The tags the remotes have ([`Store::remote_tag`]).
    tags: Stored<RemoteTags>,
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

/// The store's handles behind one `Stored` ([`Store`]'s `handles`).
type Handles = (Focusing, Progress, Search, Inspect, Hubbing, Listing, Insights, Picks, SidebarState);

#[derive(Clone, Copy)]
pub struct Store {
    pub dir: Stored<PathBuf>,
    pub snapshot: Signal<Snapshot>,
    /// The history's commits with the stash list's entries woven in as
    /// rows of their own ([`git::weave_stashes`]); `None` while there is
    /// none to show (no stashes, the setting off), when the snapshot's commits are the listed ones.
    weaving: Stored<Weaving>,
    pub rows: Memo<Vec<Row>>,
    pub lanes: Memo<usize>,
    pub loading: Signal<bool>,
    /// A load the watcher did not start is in flight: the toolbar's
    /// Refresh glyph turns for it (a watcher read plays nothing, A2).
    pub refreshing: Signal<bool>,
    /// The selected stash and its files ([`Store::stash`]).
    stashing: Stored<Stashing>,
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
    /// What came with the patch (its size, an image's versions) and
    /// whether a large one was asked to show anyway.
    pub patch_extra: Signal<PatchExtra>,
    pub filter: Signal<String>,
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
    /// What to scroll into view or focus ([`Focusing`]), and the open
    /// diff's line selection, focused hunk and a stopped stash
    /// ([`Progress`]): one handle, so `Store` stays small to copy.
    /// The history search and the file view (docs/design/finding-things.md)
    /// share it too, and the checks and the PR pane ([`Hubbing`]).
    handles: Stored<Handles>,
    /// What Undo and Redo can move HEAD back and forth over.
    pub history: Signal<History>,
    /// The repository loads `refresh` has started and applied, and the
    /// history's limit. None has started until the tab is shown: a tab
    /// reopened at launch reads nothing before (specs/LazyTabs.tla).
    loads: Stored<Loads>,
    /// The app's root, which the store's tasks belong to: an action
    /// started from a menu or dialog outlives it.
    owner: Stored<Owner>,
    /// What the store marks for later: the wave, the landing, the
    /// watcher ([`Marks`]).
    marks: Stored<Marks>,
}

/// How the changed files are listed. Behind one handle.
#[derive(Clone, Copy)]
pub struct Listing {
    /// Path or Tree, as Settings keeps it.
    view: Memo<FileView>,
    /// The file view's Diff, Full or File, as Settings keeps it: narrowed,
    /// so a settings save that leaves it alone wakes nothing.
    display: Memo<crate::settings::FileDisplay>,
    /// The Tree view's closed folders, by group and path: every folder is
    /// open until closed. Kept while the window runs, not saved.
    closed: Signal<std::collections::HashSet<(FileGroup, String)>>,
    /// Where the choice is saved (none in a store made without settings).
    prefs: Option<crate::prefs::Prefs>,
}

/// What hunk and line staging and an operation in progress keep
/// (docs/design/everyday-git-2.md, A4, A11). Behind one handle.
#[derive(Clone, Copy)]
pub struct Progress {
    /// The lines selected on the open diff's line numbers (a
    /// `Pick::Lines`), as nsh's `DiffView` last reported them.
    pub lines: Signal<Option<Pick>>,
    /// The hunk S, U, ⌘⌫ and ⌥↓/⌥↑ act on, by index.
    pub hunk: Signal<Option<usize>>,
    /// githago's own stash Pop or Apply stopped on conflicts: no marker
    /// file says so, so the store does, until no file is conflicted or
    /// Done.
    pub stash: Signal<Option<Operation>>,
    /// The files resolved (a Take, Mark resolved) in this operation: what
    /// Abort warns about and Restore conflict offers.
    pub resolved: Signal<Vec<String>>,
    /// The diff viewer's options, as Settings keeps them (defaults when
    /// there are no settings): changed by `Prefs::update`, read by every
    /// tab's diff. Hunks and lines stage only with git's defaults
    /// (`DiffOptions::stages_parts`).
    pub options: Memo<DiffOptions>,
}

/// What the store asks the views to scroll into view or focus. Behind
/// one handle of the store's.
#[derive(Clone, Copy)]
pub struct Focusing {
    /// The commit whose row to scroll into view, asked for by a press
    /// outside the history (a ref in the sidebar, a parent in the details)
    /// or the arrow keys.
    pub reveal: Signal<Option<String>>,
    /// The search's step to a match: the history scrolls its row into view
    /// (docs/design/search-highlight.md, section 7).
    pub seek: Signal<Option<SeekTo>>,
    /// The sidebar row to focus, asked for as the read of a row's own
    /// operation lands ([`RowFocus`]); the sidebar acts on it.
    pub row: Signal<Option<RowFocus>>,
    /// Set to focus the history's list (its selected row): the banner
    /// went with the keyboard's focus in it.
    pub history: Signal<bool>,
    /// The next reveal is a key's step: it scrolls at once, never eased,
    /// so a held key never trails (docs/design/finding-things.md, C4).
    pub instant: Stored<bool>,
    /// Bumped by ↩ in the history: the details' first file row takes the
    /// keyboard.
    pub details: Signal<u64>,
    /// The keyboard is in the details pane: Escape brings it back to the
    /// history before it clears the selection.
    pub in_details: Stored<bool>,
    /// How many file lists have the keyboard (tracked: the history's keys
    /// are not bound while any does, `shell::keys::bind_while`).
    pub lists: Signal<usize>,
    /// A diff opened by Space in the history: its Back takes the keyboard,
    /// and closing it gives the keyboard back to the history.
    pub from_history: Stored<bool>,
    /// The keys of the rows LOCAL and TAGS show now, as the sidebar last
    /// listed them (`Store::note_shown_keys`): a Delete keeps them, so the
    /// keyboard goes to the row that was next on screen.
    pub shown_local: Stored<Vec<String>>,
    pub shown_tags: Stored<Vec<String>>,
}

/// How stashes are woven into the history: the listed commits with each
/// stash's row in them (`None` while there is none to show), and whether
/// stashes may be rows at all now (the setting is on). Behind one handle.
#[derive(Clone, Copy)]
struct Weaving {
    woven: Memo<Option<Vec<Commit>>>,
    on: Memo<bool>,
    /// Other worktrees' uncommitted work, as the last status pass found it
    /// (docs/design/worktree-wip.md), and whether worktree rows may show.
    wips: Signal<Vec<git::WorktreeWip>>,
    /// The setting alone: whether status passes run.
    wips_setting: Memo<bool>,
    /// What each row is colored by (Settings ▸ Graph colors), worked out
    /// once with the rows: not by the selection, the scroll or the zoom.
    inks: Memo<graph::Inks>,
    /// The snapshot's parts ([`Store::narrow`]).
    narrow: Narrow,
    /// See [`Store::quiet`].
    quiet: Signal<bool>,
    /// The branch chosen in the sidebar, whose line leads the graph's lane 0
    /// (docs/design/branch-lead-lane.md).
    pin: Signal<Option<Pin>>,
    /// How many times the rows were laid out: a band reads it to tell a
    /// colour that changed with the layout (it does not ease) from one that
    /// changed with the selection.
    laid: Stored<u64>,
    /// `Loads.started` when the pin was set or moved, or an operation
    /// ended: only a read started after it may let the pin go
    /// (specs/BranchLeadPinExternal.tla, `pinAt`).
    pin_at: Stored<u64>,
    /// `Loads.started` when the last operation ended: a read started
    /// before it may have read the disk mid-operation, so it does not
    /// record `head_seen` (specs/BranchLeadPinExternal.tla, `opAt`).
    op_at: Stored<u64>,
    /// HEAD's branch name as the last read started after the last
    /// operation's end and landed outside an operation saw it (`Some`; the
    /// inner `None` is a detached HEAD); `None` after an operation ends
    /// (or a press while a read is in flight) until such a read lands.
    /// Kept apart from the pin, so a press right before a checkout in a
    /// terminal still has the name from before it: a read that sees
    /// another name lets the pin go. Compared with this and not with the
    /// previous snapshot, a read of the disk between an operation's work
    /// and its `done` (a rename) cannot look like a checkout
    /// (specs/BranchLeadPinExternal.tla, `pinHead`, `BaseFix`).
    head_seen: Stored<Option<Option<String>>>,
}

/// What the sidebar chose to lead the graph's lane 0
/// (docs/design/branch-lead-lane.md): a branch by name, so a commit that
/// moves it moves the lead with it, or a commit (a detached worktree's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pin {
    Local(String),
    Remote(String),
    Commit(String),
}

/// The selected stash: its commit id (the stash pane, its diff), by id,
/// not `stash@{n}`, which shifts as stashes come and go; its files; and a
/// count the pane's Try again bumps to load them again.
#[derive(Clone, Copy)]
pub struct Stashing {
    pub selected: Signal<Option<String>>,
    pub files: Signal<Load<Vec<FileChange>>>,
    pub retry: Signal<u64>,
}

/// The store's plain state behind one handle.
#[derive(Default)]
struct Marks {
    /// The first read's rows come in as a wave; set when it lands.
    wave: bool,
    /// The commit the user's Commit made, so its row can land.
    landing: Option<String>,
    /// The composer holds the message amending put there.
    amend_loaded: bool,
    /// The file-system watcher (A2).
    watch: Watch,
    /// The operation that just ended added, removed or renamed a sidebar
    /// row: its own read glides as it lands.
    glide_next: bool,
    /// Where the focus goes as that read lands ([`RowFocus`]).
    focus_next: Option<RowFocus>,
    /// A key's step past the last loaded row, applied when the next page
    /// of the same list lands ([`KeyStep`]).
    pending: Option<KeyWait>,
    /// A commit id requested via `select_and_reveal` that is past the
    /// currently loaded page; kept while paging older commits until found.
    pending_reveal: Option<String>,
    /// A stash whose row the sidebar's press asks to scroll to, its base
    /// being past the loaded pages; kept while paging until it is woven in.
    pending_scroll: Option<String>,
    /// Stashes that just came onto the list: their rows land with a short
    /// fade and slide (once each).
    fresh_stashes: Vec<String>,
    /// The worktrees' status pass: when the last began, what it was for
    /// (the candidates' paths and HEADs), whether one is running, and
    /// whether another was asked for while it ran.
    wip_pass: WipPass,
    /// Worktree rows that just came with a status pass: each lands with a
    /// short fade, once.
    fresh_wips: Vec<String>,
}

#[derive(Default)]
struct WipPass {
    started: Option<std::time::Instant>,
    key: Vec<(String, String)>,
    /// The candidates' paths a pass read to the end (clean ones too): the
    /// next gives them the plain limit, the others four times it.
    read: Vec<String>,
    running: bool,
    again: bool,
    /// A Refresh asked for the follow-up (the ghost `againExplicit` of
    /// specs/WorktreePass.tla).
    asked: bool,
    /// How long the last pass took: the next waits ten times that.
    took: std::time::Duration,
}

impl WipPass {
    /// No candidate is left to read: the key and the start are dropped,
    /// running or not, so the same worktrees coming back run a pass again
    /// (specs/WorktreePassReturn.tla, `EmptyKeyAlways`); a pass already
    /// running reads candidates that are gone, so it is followed by another
    /// (specs/WorktreePassGone.tla).
    fn forget(&mut self) {
        if self.running {
            self.again = true;
        }
        self.key = Vec::new();
        self.started = None;
    }

    /// A pass lands: `(again, asked, stale)`. It is stale when the key was
    /// dropped meanwhile (`forget`): what it found must not be shown, only
    /// the follow-up runs.
    fn land(&mut self, timed_out: bool, took: std::time::Duration, read: Option<&[String]>) -> (bool, bool, bool) {
        self.running = false;
        // A pass with a killed status says nothing about the pace.
        if !timed_out {
            self.took = took;
        }
        if let Some(read) = read {
            self.read = read.to_vec();
        }
        (std::mem::take(&mut self.again), std::mem::take(&mut self.asked), self.key.is_empty())
    }
}

/// How long a status pass over the worktrees stays good.
const WIP_PASS_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// A key's step waiting for a page: the step and the rows its list had
/// (specs/HistoryKeyStep.tla, `pending`).
#[derive(Clone, Debug, PartialEq)]
struct KeyWait {
    step: KeyStep,
    at: usize,
    /// The row the step was pressed on (its id): the step is applied from
    /// where that row is when the page lands, which may be further down
    /// than `at` allows for when the page wove stashes in above it
    /// (specs/StashRows.tla, `ByAnchor`). `None`: no row (the work in
    /// progress, End).
    anchor: Option<String>,
}

/// A step of the history's keys waiting for the next page: `by` rows past
/// the last, or the new last row (End).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyStep {
    By(isize),
    End,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        #[cfg(debug_assertions)]
        let probe_dir = dir.clone();
        #[cfg(debug_assertions)]
        let probe_dir_lanes = dir.clone();
        let snapshot = signal(Snapshot::default());
        let narrow = Narrow::new(snapshot);
        let search = Search::new();
        // The rows the history lists: the snapshot's, whole while a search
        // is open (it lights matches, it does not narrow the list).
        let prefs = use_context::<crate::prefs::Prefs>();
        let settings = prefs.map(|p| p.values);
        // Each stash on the list is a row of the history, off its base
        // (docs/design/stash-graph.md): not with the setting off.
        // A soloed branch's history has none (docs/design/branch-solo.md).
        let stash_rows = computed(move || narrow.solo.with(Option::is_none) && settings.is_none_or(|s| s.with(|s| s.history_stashes)));
        // So is each other worktree's uncommitted work
        // (docs/design/worktree-wip.md), above the commit it is on.
        let wips: Signal<Vec<git::WorktreeWip>> = signal(Vec::new());
        let wips_setting = computed(move || settings.is_none_or(|s| s.with(|s| s.history_worktrees)));
        let wips_on = computed(move || narrow.solo.with(Option::is_none) && wips_setting.get());
        let woven = computed(move || {
            let stashed = if stash_rows.get() {
                narrow.commits.with(|commits| narrow.stashes.with(|stashes| git::weave_stashes(commits, stashes, narrow.more.get())))
            } else {
                None
            };
            if !wips_on.get() || wips.with(Vec::is_empty) {
                return stashed;
            }
            let listed = stashed.unwrap_or_else(|| narrow.commits.with(|c| c.to_vec()));
            let placed = wips.with(|w| git::weave_worktrees(listed, w));
            Some(placed)
        });
        // The commit whose line leads lane 0 (docs/design/head-lane.md,
        // docs/design/branch-lead-lane.md): a soloed branch's tip (the first
        // row of a walk from it alone), else the sidebar's pinned branch's
        // tip while it is listed, else HEAD's commit, kept for it even while
        // it is on a page not yet loaded, so paging moves no lane. A memo of
        // the id alone, so the rows run again only when the lead moves.
        let pin: Signal<Option<Pin>> = signal(None);
        let lead = computed(move || {
            if narrow.solo.with(Option::is_some) {
                return narrow.commits.with(|c| c.first().map(|c| c.id.clone()));
            }
            let tip = pin.with(|p| match p {
                Some(Pin::Local(name)) => narrow.local.with(|l| l.iter().find(|r| r.name == *name).map(|r| r.target.clone())),
                Some(Pin::Remote(name)) => narrow.remote.with(|l| l.iter().find(|r| r.name == *name).map(|r| r.target.clone())),
                Some(Pin::Commit(id)) => Some(id.clone()),
                None => None,
            });
            if let Some(tip) = tip
                && narrow.commits.with(|c| c.iter().any(|c| c.id == tip))
            {
                return Some(tip);
            }
            let more = narrow.more.get();
            narrow.head_id.get().filter(|h| more || narrow.commits.with(|c| c.iter().any(|c| c.id == *h)))
        });
        let laid = stored(0u64);
        let rows = computed(move || {
            #[cfg(debug_assertions)]
            git::probe::graph_ran(&probe_dir);
            laid.with(|n| *n += 1);
            let lead = lead.get();
            let history = |commits: &[Commit]| {
                let rows = graph::layout_wips(
                    commits.iter().map(|c| (c.id.as_str(), c.parents.as_slice(), c.stash.is_some(), c.worktree.is_some())),
                    lead.as_deref(),
                );
                #[cfg(debug_assertions)]
                git::probe::graph_lanes(&probe_dir_lanes, commits.iter().map(|c| c.id.as_str()), &rows);
                rows
            };
            woven.with(|w| match w {
                Some(w) => history(w),
                None => narrow.commits.with(|c| history(c)),
            })
        });
        let lanes = computed(move || rows.with(|r| graph::width(r)).clamp(1, graph::MAX_LANES));
        let selected: Signal<Option<String>> = signal(None);
        let stash_selected: Signal<Option<String>> = signal(None);
        let listed = move |f: &mut dyn FnMut(&[Commit])| {
            woven.with(|w| match w {
                Some(w) => f(w),
                None => narrow.commits.with(|c| f(c)),
            });
        };
        // The selected commit's row, or the selected stash's (only one of
        // them is ever set).
        let selected_row = computed(move || {
            let id = selected.get().or_else(|| stash_selected.get())?;
            let mut at = None;
            listed(&mut |c| at = c.iter().position(|c| c.id == id));
            at
        });
        // The selected commit: its row's, or, while its row is not listed,
        // the history's (the details stay on the right).
        let selected_commit = computed(move || {
            let id = selected.get()?;
            let mut found = None;
            match selected_row.get() {
                Some(at) => listed(&mut |c| found = c.get(at).cloned()),
                None => found = narrow.commits.with(|c| c.iter().find(|c| c.id == id).cloned()),
            }
            found
        });
        let color_by = computed(move || settings.map_or_else(Default::default, |s| s.with(|s| s.graph_colors)));
        let inks = computed(move || {
            use crate::settings::GraphColors;
            let mode = color_by.get();
            if mode == GraphColors::Depth {
                return graph::Inks::Depth;
            }
            let mut out = graph::Inks::Depth;
            narrow.trunk.with(|trunk| {
                narrow.remote_names.with(|remotes| {
                    let remotes: Vec<String> = remotes.iter().cloned().collect();
                    rows.with(|rows| {
                        listed(&mut |commits| {
                            let metas: Vec<graph::Meta<'_>> = commits
                                .iter()
                                .map(|c| graph::Meta {
                                    id: &c.id,
                                    parents: &c.parents,
                                    refs: &c.refs,
                                    email: &c.email,
                                    author: &c.author,
                                    summary: &c.summary,
                                    stash: c.stash.is_some(),
                                    wip: c.worktree.is_some(),
                                })
                                .collect();
                            out = graph::inks(mode, rows, &metas, trunk.as_deref(), &remotes, crate::ui::controls::hue_of);
                        });
                    });
                });
            });
            out
        });
        let diff_options = computed(move || settings.map_or_else(DiffOptions::default, |s| s.with(|s| s.diff)));
        let picks = Picks::new(&dir, prefs);
        let this = Self {
            dir: stored(dir),
            snapshot,
            weaving: stored(Weaving { woven, on: stash_rows, wips, wips_setting, inks, narrow, quiet: signal(false), pin, laid, pin_at: stored(0u64), op_at: stored(0u64), head_seen: stored(None) }),
            rows,
            lanes,
            loading: signal(false),
            refreshing: signal(false),
            stashing: stored(Stashing { selected: stash_selected, files: signal(Load::Loading), retry: signal(0) }),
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
            patch_extra: signal(PatchExtra::default()),
            filter: signal(String::new()),
            summary: signal(String::new()),
            description: signal(String::new()),
            amend: signal(false),
            busy: signal(false),
            remoting: stored(Remoting {
                running: signal(None),
                background: signal(false),
                last_fetch: signal(None),
                fetch_note: signal(None),
                urls: signal(Load::Loading),
                tags: stored(RemoteTags::default()),
                opened: nsh_core::time::now(),
                last_attempt: stored(None),
                stop: stored(None),
                queued: stored(None),
                closed: stored(false),
            }),
            hub: signal(Load::Loading),
            prompt: signal_with(None, SignalEquals::Never),
            handles: stored((
                Focusing {
                    reveal: signal_with(None, SignalEquals::Never),
                    seek: signal_with(None, SignalEquals::Never),
                    row: signal_with(None, SignalEquals::Never),
                    history: signal_with(false, SignalEquals::Never),
                    instant: stored(false),
                    details: signal(0),
                    in_details: stored(false),
                    lists: signal(0),
                    from_history: stored(false),
                    shown_local: stored(Vec::new()),
                    shown_tags: stored(Vec::new()),
                },
                Progress {
                    lines: signal(None),
                    hunk: signal(None),
                    stash: signal(None),
                    resolved: signal(Vec::new()),
                    options: diff_options,
                },
                search,
                Inspect::new(),
                Hubbing::new(),
                Listing {
                    view: computed(move || settings.map_or(FileView::Path, |s| s.with(|s| s.file_view))),
                    display: computed(move || settings.map_or(crate::settings::FileDisplay::Diff, |s| s.with(|s| s.file_display))),
                    closed: signal(std::collections::HashSet::new()),
                    prefs,
                },
                Insights::new(),
                picks,
                SidebarState {
                    tab: signal(SidebarTab::default()),
                    worktree_filter: signal(String::new()),
                    stash_filter: signal(String::new()),
                    hub_filter: signal(String::new()),
                    folders: std::array::from_fn(|_| signal(std::collections::HashMap::new())),
                    query_closed: std::array::from_fn(|_| signal(std::collections::HashSet::new())),
                },
            )),
            history: signal(History::default()),
            loads: stored(Loads::default()),
            owner: stored(Owner::current()),
            marks: stored(Marks::default()),
        };
        this.follow_selection();
        this.follow_query();
        this.follow_diff();
        this.follow_stash();
        this.follow_pages();
        this.follow_worktrees();
        this.follow_file();
        this.follow_text();
        this.follow_commit_pane();
        this.follow_insights();
        this
    }

    /// The history search.
    pub fn search(&self) -> Search {
        self.handles.with(|h| h.2)
    }

    /// The file view: a file's history and blame.
    pub fn inspect(&self) -> Inspect {
        self.handles.with(|h| h.3)
    }

    /// The snapshot's parts, each a memo that changes only when it does:
    /// what the graph, the history's rows and the sidebar's lists read, so a
    /// refresh that changes the status only reruns none of them.
    pub fn narrow(&self) -> Narrow {
        self.weaving.with(|w| w.narrow)
    }

    /// The sidebar's shown tab and the queries of its tabs.
    pub fn sidebar(&self) -> SidebarState {
        self.handles.with(|h| h.8)
    }

    /// The Insights page: the repository's commit statistics.
    pub fn insights(&self) -> Insights {
        self.handles.with(|h| h.6)
    }

    /// `f` of the commits the history lists now (tracked): the snapshot's,
    /// with its stashes and worktrees woven in, whatever the search holds.
    pub fn with_listed<R>(&self, f: impl FnOnce(&[Commit]) -> R) -> R {
        self.weaving.with(|w| *w).woven.with(|w| match w {
            Some(w) => f(w),
            None => self.narrow().commits.with(|c| f(c)),
        })
    }

    /// [`Store::with_listed`], untracked.
    pub fn with_listed_untracked<R>(&self, f: impl FnOnce(&[Commit]) -> R) -> R {
        untracked(|| self.with_listed(f))
    }

    /// Whether older rows may follow the listed ones (tracked).
    pub fn listed_more(&self) -> bool {
        self.narrow().more.get()
    }

    /// The work in progress row shows: there are changes, and the history
    /// is not soloed to a branch other than HEAD's
    /// (docs/design/branch-solo.md).
    pub fn wip_shows(&self) -> bool {
        self.change_count() > 0
            && self.narrow().solo.with(|solo| {
                solo.as_ref()
                    .is_none_or(|solo| !solo.remote && !solo.tag && self.snapshot.with(|s| s.head.as_deref() == Some(solo.name.as_str())))
            })
    }

    /// The sidebar tells the store which rows LOCAL (or TAGS) shows now.
    pub fn note_shown_keys(&self, tags: bool, keys: Vec<String>) {
        let f = self.focus();
        if tags { f.shown_tags.replace(keys) } else { f.shown_local.replace(keys) };
    }

    /// What to scroll into view or focus.
    pub fn focus(&self) -> Focusing {
        self.handles.with(|h| h.0)
    }

    /// The selected stash and its files.
    pub fn stash(&self) -> Stashing {
        self.stashing.with(|s| *s)
    }

    /// Whether the first read's rows still come in as a wave.
    pub fn wave(&self) -> bool {
        self.marks.with(|m| m.wave)
    }

    /// The wave has played.
    pub fn end_wave(&self) {
        self.marks.with(|m| m.wave = false);
    }

    fn watch_state<R>(&self, f: impl FnOnce(&mut Watch) -> R) -> R {
        self.marks.with(|m| f(&mut m.watch))
    }

    fn root(&self) -> PathBuf {
        self.snapshot.with_untracked(|s| s.root.clone())
    }

    /// A change of a sidebar query clears the folders closed for the
    /// query before it, in the lists under that query only: one effect per
    /// query (`filter`: LOCAL, REMOTE, TAGS; `worktree_filter`: Worktrees),
    /// so a keystroke in one field leaves the other lists' closes alone
    /// (specs/SidebarFolders.tla, `Clear`).
    fn follow_query(&self) {
        let sidebar = self.sidebar();
        let clear = move |trees: &[RefTree]| {
            for &tree in trees {
                let closed = sidebar.query_closed(tree);
                if closed.with_untracked(|c| !c.is_empty()) {
                    closed.set(std::collections::HashSet::new());
                }
            }
        };
        let filter = self.filter;
        effect(move || {
            filter.with(|_| ());
            clear(&RefTree::BRANCHES);
        });
        effect(move || {
            sidebar.worktree_filter.with(|_| ());
            clear(&[RefTree::Worktrees]);
        });
    }

    /// Whether `tree`'s list is under a query now (untracked).
    fn queried(&self, tree: RefTree) -> bool {
        match tree {
            RefTree::Worktrees => self.sidebar().worktree_filter.with_untracked(|q| !q.is_empty()),
            _ => self.filter.with_untracked(|q| !q.is_empty()),
        }
    }

    /// Opens or closes the folder `path` of `tree`'s list: the user's
    /// choice, kept. While a query is in, every folder is open, and a
    /// close lasts for the query only.
    pub fn set_folder(&self, tree: RefTree, path: &str, open: bool) {
        let sidebar = self.sidebar();
        let key = path.to_owned();
        if self.queried(tree) {
            sidebar.query_closed(tree).update(|c| {
                if open {
                    c.remove(&key);
                } else {
                    c.insert(key);
                }
            });
        } else {
            sidebar.folders(tree).update(|f| {
                f.insert(key, open);
            });
        }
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

    /// Loads the selected stash's files whenever another is selected.
    fn follow_stash(&self) {
        let this = *self;
        effect(move || {
            let stash = this.stash();
            stash.retry.get();
            let Some(id) = stash.selected.get() else { return };
            stash.files.set(Load::Loading);
            let root = this.root();
            spawn(async move {
                let result = blocking(move || git::stash_files(&root, &id)).await;
                stash.files.set(Load::of(result));
            });
        });
    }

    /// Loads the patch whenever the diff's source changes, and again when
    /// the repository is read again (the work tree may have changed).
    /// The diff options' git arguments (D3) count too: a new layout
    /// alone reads nothing. With the patch, off the engine thread, come
    /// its size (a large one waits for Show anyway) and, for an image,
    /// both its versions (D4). A load that finishes after the source or
    /// the options changed is dropped ([`crate::diff_options::still_asked`]):
    /// an older read landing last would show the diff of before.
    fn follow_diff(&self) {
        let this = *self;
        // The file view's Full reads the whole file; the saved context stays.
        let args = computed(move || {
            let mut options = this.diff_options().get();
            let whole = this.reads_whole_file();
            if whole {
                options.context = crate::diff_options::Context::WholeFile;
            }
            options.git_args()
        });
        // The file view's File shows no diff: it is not read (and a patch
        // left over is not shown as the new commit's).
        let plain = computed(move || this.shows_file_text());
        effect(move || {
            this.snapshot.with(|_| ());
            let Some(source) = this.diff.get() else { return };
            if plain.get() {
                if !matches!(this.patch.get_untracked(), Load::Loading) {
                    this.patch.set(Load::Loading);
                }
                return;
            }
            let options = args.get();
            let whole = untracked(|| this.reads_whole_file());
            let root = this.root();
            let asked = (source.clone(), options.clone());
            spawn(async move {
                let result = blocking(move || {
                    let patch = source.load_with(&root, &options)?;
                    let facts = PatchFacts::of(&patch);
                    let images = source.load_images(&root, &patch);
                    Ok::<_, String>((SharedString::from(patch), facts, images))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let now = args.get_untracked();
                if !this.diff.with_untracked(|d| crate::diff_options::still_asked(&asked, (d.as_ref(), &now))) {
                    return;
                }
                batch(|| match result {
                    Ok((patch, facts, images)) => {
                        this.patch_extra.update(|e| {
                            e.facts = facts;
                            e.images = images;
                            e.whole = whole;
                        });
                        this.patch.set(Load::Ready(patch));
                    }
                    Err(e) => this.patch.set(Load::Failed(e.into())),
                });
            });
        });
    }

    /// Show anyway, on a large diff's notice: drawn until another file's
    /// diff opens.
    pub fn show_large_diff(&self) {
        self.patch_extra.update(|e| e.forced = true);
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
        self.refresh_as(Origin::Refresh);
        // Checks gone quiet after a `gh` failure are asked again.
        self.wake_checks();
    }

    /// A read that is not the user's Refresh (a tab shown, Dismiss, a
    /// fetch's read): it never forces a worktree status pass.
    pub fn reread(&self) {
        self.refresh_as(Origin::User);
        self.wake_checks();
    }

    /// The history read again for what it lists now (a branch soloed or
    /// left, docs/design/branch-solo.md): its rows glide as it lands.
    fn reread_listed(&self) {
        self.refresh_as(Origin::Glide);
    }

    /// [`Store::refresh`], started by `origin`. The `.git` signature is
    /// taken on the load's thread right before it reads, the first load
    /// too ([`Snapshot::load_signed`] resolves the git directories first),
    /// and becomes the watcher's baseline if the load is applied
    /// (specs/Watcher.tla, `Start`, `Finish`; specs/WatcherFirstRead.tla).
    fn refresh_as(&self, origin: Origin) {
        self.refresh_focusing(origin, None);
    }

    /// [`Store::refresh_as`]; with `focus`, the sidebar row to focus once
    /// this read is applied (an operation's own read, `Origin::Glide`).
    fn refresh_focusing(&self, origin: Origin, focus: Option<RowFocus>) {
        self.refresh_focusing_held(origin, focus, false);
    }

    /// [`Store::refresh_focusing`]; with `hold`, the result is applied no
    /// earlier than the end of the rail's slide, if one is running. The
    /// read itself starts now.
    fn refresh_focusing_held(&self, origin: Origin, focus: Option<RowFocus>, hold: bool) {
        let this = *self;
        let watcher = origin == Origin::Watcher;
        let dir = self.dir.with(|d| d.clone());
        let (limit, generation) = self.loads.with(|l| (l.limit, l.start(watcher)));
        // The history of the soloed branch alone (docs/design/branch-solo.md).
        let solo = self.search().solo.get_untracked();
        #[cfg(debug_assertions)]
        if watcher {
            git::probe::watched(&dir);
        }
        batch(|| {
            this.loading.set(true);
            if !watcher {
                this.refreshing.set(true);
            }
        });
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let result = blocking(move || {
                    let (snapshot, signature) = Snapshot::load_signed_solo(&dir, limit, solo.as_ref());
                    #[cfg(debug_assertions)]
                    load_hold::after_read();
                    (snapshot, signature)
                })
                .await;
                if hold && slide::running() && slide::heavy(&result) {
                    // The pane keeps its skeleton while the read is held:
                    // the slide outlasts `REVEAL_DELAY`, so hushing it
                    // would leave a blank pane for most of the slide
                    // (docs/design/rail-first-show.md §9, mid-size).
                    #[cfg(debug_assertions)]
                    crate::rail_probe::record("ready", "read done, held".to_owned());
                    slide::ended().await;
                }
                let (apply, in_flight, shown_in_flight) =
                    this.loads.with(|l| (l.finish(generation, watcher), l.in_flight(), l.shown_in_flight > 0));
                // A closed tab's read is dropped (specs/Watcher.tla, `Finish`).
                let apply = apply && !this.is_closed();
                #[cfg(debug_assertions)]
                crate::rail_probe::record("land", format!("apply: {apply}, first: {hold}"));
                batch(|| {
                    this.quiet().set(false);
                    if apply {
                        match result {
                            Ok((Ok(snapshot), signature)) => {
                                this.watch_state(|w| w.baseline = signature);
                                // The selection stays on its commit; one the
                                // history no longer has is let go.
                                let gone = this
                                    .selected
                                    .with_untracked(|id| id.as_ref().is_some_and(|id| !snapshot.commits.iter().any(|c| &c.id == id)));
                                if gone {
                                    this.selected.set(None);
                                }
                                // So is a stash no longer on the list.
                                let stash_gone = this
                                    .stash()
                                    .selected
                                    .with_untracked(|id| id.as_ref().is_some_and(|id| !snapshot.stashes.iter().any(|s| &s.id == id)));
                                if stash_gone {
                                    this.leave_stash();
                                }
                                // The user's own stash or branch change: its
                                // rows glide in or out. Never for the watcher.
                                if origin == Origin::Glide {
                                    crate::ui::controls::glide(crate::ui::theme::motion::BASE);
                                }
                                // A stash that stopped ends with its last
                                // conflict; the resolutions end with the
                                // operation. Only a read started after the
                                // stop says so: one in flight before it read
                                // the disk before the conflicts were there.
                                let progress = this.progress();
                                let after_stop = generation > this.loads.with(|l| l.stash_from);
                                if after_stop && snapshot.conflicted() == 0 && progress.stash.with_untracked(Option::is_some) {
                                    progress.stash.set(None);
                                }
                                if after_stop
                                    && snapshot.operation.is_none()
                                    && snapshot.conflicted() == 0
                                    && progress.stash.with_untracked(Option::is_none)
                                {
                                    progress.resolved.set(Vec::new());
                                }
                                // HEAD or the shown file's change moved: the
                                // file view's history is read again
                                // (specs/FileViewRefresh.tla, `LoadApply`).
                                let file_moved = this.inspect().open.with_untracked(|o| {
                                    o.as_ref().is_some_and(|o| {
                                        this.snapshot.with_untracked(|old| {
                                            let tip = |s: &Snapshot| s.commits.iter().find(|c| c.is_head()).map(|c| c.id.clone());
                                            tip(old) != tip(&snapshot)
                                                || find::change_of(&old.staged, &old.unstaged, &o.path).is_some()
                                                    != find::change_of(&snapshot.staged, &snapshot.unstaged, &o.path).is_some()
                                        })
                                    })
                                });
                                // A stash new on the list lands with its row's
                                // entrance (not on the first read).
                                if this.loaded.get_untracked() {
                                    let fresh = this.snapshot.with_untracked(|old| {
                                        let new = snapshot.stashes.iter().filter(|s| !old.stashes.iter().any(|o| o.id == s.id));
                                        new.map(|s| s.id.clone()).collect::<Vec<_>>()
                                    });
                                    if !fresh.is_empty() {
                                        this.marks.with(|m| {
                                            m.fresh_stashes.extend(fresh);
                                            let extra = m.fresh_stashes.len().saturating_sub(16);
                                            m.fresh_stashes.drain(..extra);
                                        });
                                    }
                                }
                                this.snapshot.set(snapshot);
                                this.settle_pin(generation);
                                this.worktree_pass(origin == Origin::Refresh);
                                if file_moved {
                                    this.reread_file_log();
                                }
                                if let Some(focus) = focus {
                                    this.focus().row.set(Some(focus));
                                }
                                this.load_error.set(None);
                                if !this.loaded.get_untracked() {
                                    this.marks.with(|m| m.wave = true);
                                    this.loaded.set(true);
                                }
                                // A search shown runs again over the new
                                // read, its results staying until the rerun's
                                // land (specs/HistorySearch.tla, `Refresh`).
                                this.rerun_search();
                                this.seek_landed();
                                this.match_landed();
                                this.solo_landed();
                            }
                            // A failed read is a baseline too: the watcher reads
                            // again once something changes, not on every check.
                            Ok((Err(e), signature)) => {
                                this.watch_state(|w| w.baseline = signature);
                                this.load_error.set(Some(e.into()));
                            }
                            Err(e) => this.load_error.set(Some(e.to_string().into())),
                        }
                    }
                    // A read that failed or was dropped lands nothing: a
                    // step waiting on it lets go when no read is left.
                    this.let_go_if_idle();
                    this.loading.set(in_flight);
                    this.refreshing.set(shown_in_flight);
                });
            })
        });
    }

    /// Starts a status pass over the other worktrees when one is due
    /// (docs/design/worktree-wip.md, section 2.6), after an applied read:
    /// when the last pass began over 30 s ago (ten times its own length,
    /// if longer), or the candidates or a HEAD changed; always for `force`
    /// (the toolbar's Refresh and Cmd-R, the setting turned on). Only the
    /// worktrees whose HEAD is among the listed commits are read: a row
    /// for another is never drawn. One pass runs at a time; one asked for
    /// meanwhile, forced or for another key, follows it. Off the engine
    /// thread, results applied in one batch (specs/WorktreePass.tla).
    fn worktree_pass(&self, force: bool) {
        let this = *self;
        // A search showing does not stop a pass: the setting alone decides.
        if self.is_closed() || !self.weaving.with(|w| w.wips_setting).get_untracked() {
            return;
        }
        let candidates =
            self.snapshot.with_untracked(|s| git::listed_worktrees(git::worktree_candidates(&s.worktrees, &s.root), &s.commits));
        let wips = self.weaving.with(|w| w.wips);
        if candidates.is_empty() {
            // A pass already running reads candidates that are gone: it must
            // not put their rows back when it lands (specs/WorktreePassGone.tla).
            self.marks.with(|m| m.wip_pass.forget());
            if wips.with_untracked(|w| !w.is_empty()) {
                wips.set(Vec::new());
            }
            return;
        }
        let key: Vec<(String, String)> = candidates.iter().map(|w| (w.path.clone(), w.head.clone().unwrap_or_default())).collect();
        let due = self.marks.with(|m| {
            let p = &mut m.wip_pass;
            if p.running {
                p.again |= force || key != p.key;
                p.asked |= force;
                return false;
            }
            let every = WIP_PASS_EVERY.max(p.took * 10);
            let fresh = p.started.is_some_and(|t| t.elapsed() < every) && p.key == key;
            if fresh && !force {
                return false;
            }
            p.running = true;
            p.started = Some(std::time::Instant::now());
            p.key = key;
            true
        });
        if !due {
            return;
        }
        let previous = wips.get_untracked();
        let read = self.marks.with(|m| m.wip_pass.read.clone());
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let began = std::time::Instant::now();
                let found = blocking(move || git::read_worktree_wips_timed(&candidates, &previous, &read)).await;
                let timed_out = found.as_ref().is_ok_and(|f| f.timed_out);
                let (again, asked, stale) =
                    this.marks.with(|m| m.wip_pass.land(timed_out, began.elapsed(), found.as_ref().ok().map(|f| f.read.as_slice())));
                if this.is_closed() {
                    return;
                }
                if !stale
                    && let Ok(found) = found
                    && wips.with_untracked(|w| *w != found.wips)
                {
                    let found = found.wips;
                    let fresh: Vec<String> = wips.with_untracked(|old| {
                        found.iter().filter(|w| !old.iter().any(|o| o.path == w.path)).map(|w| format!("worktree:{}", w.path)).collect()
                    });
                    this.marks.with(|m| {
                        m.fresh_wips.extend(fresh);
                        let extra = m.fresh_wips.len().saturating_sub(32);
                        m.fresh_wips.drain(..extra);
                    });
                    wips.set(found);
                }
                if again {
                    // A changed key starts it through the key check.
                    this.worktree_pass(asked);
                }
            })
        });
    }

    /// Turning the setting on starts a pass at once.
    fn follow_worktrees(&self) {
        let this = *self;
        let on = self.weaving.with(|w| w.wips_setting);
        effect(move || {
            if on.get() && untracked(|| this.loaded.get()) {
                untracked(|| this.worktree_pass(true));
            }
        });
    }

    /// Starts the file-system watcher (A2) for as long as the current
    /// owner lives: the repository view of the tab shown, so a hidden,
    /// never-shown or closed tab is never watched (specs/Watcher.tla,
    /// `Show`, `Hide`, `Close`).
    pub fn watch(&self) {
        let this = *self;
        let run = self.watch_state(|w| {
            w.run += 1;
            w.on = true;
            w.checking = false;
            w.pending = None;
            w.run
        });
        set_interval(WATCH_TICK, move || this.tick(run));
        cleanup(move || {
            // The store may be gone already (its tab closed).
            let _ = this.marks.try_with(|m| {
                let w = &mut m.watch;
                if w.run == run {
                    w.on = false;
                    w.pending = None;
                }
            });
        });
    }

    /// Whether watcher run `run` is the one on, for an open tab.
    fn watching(&self, run: u64) -> bool {
        !self.is_closed() && self.marks.try_with(|m| m.watch.on && m.watch.run == run).unwrap_or(false)
    }

    /// One tick of the watcher: the gates (closed or hidden: nothing;
    /// `busy` or a background fetch: what was seen is dropped, as that
    /// work reads the repository itself when it changed it), then a burst
    /// that has gone quiet is read, else a check is started when due
    /// (specs/Watcher.tla, `Fire`, `Drop`).
    fn tick(&self, run: u64) {
        if !self.watching(run) || !self.loaded.get_untracked() {
            return;
        }
        let now = nsh_core::time::now();
        if self.busy.get_untracked() || self.remote().background.get_untracked() {
            self.watch_state(|w| w.pending = None);
            return;
        }
        let started = self.loads.with(|l| l.started);
        let in_flight = self.loads.with(|l| l.in_flight());
        let fire = self.watch_state(|w| {
            let p = w.pending?;
            // A load started after the change was seen reads it.
            if started > p.started {
                w.pending = None;
                return None;
            }
            let quiet = now.saturating_duration_since(p.last) >= WATCH_QUIET;
            let long = now.saturating_duration_since(p.first) >= WATCH_CEILING;
            (quiet || long).then(|| w.pending = None)
        });
        if fire.is_some() {
            self.refresh_as(Origin::Watcher);
            return;
        }
        // A load in flight takes the signature its read starts from: the
        // check after it lands compares with that.
        let due = |at: Option<nsh_core::time::Instant>, every| at.is_none_or(|at| now.saturating_duration_since(at) >= every);
        let front = untracked(nsh_core::element::lifecycle) == nsh_core::platform::Lifecycle::Active;
        let (stat_every, status_every) = if front { (WATCH_STAT, WATCH_STATUS) } else { (WATCH_STAT_AWAY, WATCH_STATUS_AWAY) };
        let Some((status, repair)) = self.watch_state(|w| {
            if front && std::mem::replace(&mut w.away, false) {
                // Back in front: the next check reads the status.
                w.last_stat = None;
                w.last_status = None;
            }
            w.away |= !front;
            if w.checking || in_flight || !due(w.last_stat, stat_every) {
                return None;
            }
            w.checking = true;
            w.last_stat = Some(now);
            let status = due(w.last_status, status_every);
            if status {
                w.last_status = Some(now);
            }
            Some((status, status && due(w.last_repair, WATCH_REPAIR)))
        }) else {
            return;
        };
        let this = *self;
        let (root, git_dir, common_dir, files) = self.snapshot.with_untracked(|s| {
            let files = (status || s.unstaged.len() <= WATCH_FILES_EACH).then(|| s.unstaged.clone());
            (s.root.clone(), s.git_dir.clone(), s.common_dir.clone(), files)
        });
        spawn(async move {
            let result = blocking(move || {
                let signature = git::signature(&git_dir, &common_dir)?;
                let files = files.as_deref().and_then(|f| git::files_signature(&root, f, None));
                // No status while another git writes the index.
                let begun = std::time::Instant::now();
                let status = status.then(|| git::status(&root).ok()).flatten();
                // A slow status may be hashing files whose stat data alone
                // changed: repair the index then, from this idle watcher
                // only (specs/IndexLock.tla). Its new mtime is a change
                // the next check sees, and one ordinary load re-baselines.
                let repaired = repair
                    && begun.elapsed() >= WATCH_SLOW
                    && status.as_ref().is_some_and(|(_, unstaged)| git::stale_index(&root, unstaged).unwrap_or(false))
                    && git::repair_index(&root, &git_dir);
                Some(WatchCheck { signature, files, status, repaired })
            })
            .await;
            this.checked(run, started, result.ok().flatten());
        });
    }

    /// A check came back: a change from the baseline (or from the status
    /// and changed files' stat data the window shows) arms the debounce;
    /// a further change re-arms it. Dropped when the watcher stopped, an
    /// operation or a load started meanwhile, or `index.lock` was there
    /// (specs/Watcher.tla, `See`).
    fn checked(&self, run: u64, started: u64, result: Option<WatchCheck>) {
        if !self.watching(run) {
            return;
        }
        let now = nsh_core::time::now();
        self.watch_state(|w| {
            w.checking = false;
            if result.as_ref().is_some_and(|c| c.repaired) {
                w.last_repair = Some(now);
            }
        });
        let newer = self.loads.with(|l| l.started != started || l.in_flight());
        if newer || self.busy.get_untracked() || self.remote().background.get_untracked() {
            return;
        }
        let Some(WatchCheck { signature, files, status, .. }) = result else { return };
        let (status_changed, files_changed) = self.snapshot.with_untracked(|s| {
            (
                status.is_some_and(|(staged, unstaged)| s.staged != staged || s.unstaged != unstaged),
                files.is_some_and(|f| s.files != Some(f)),
            )
        });
        self.watch_state(|w| {
            let changed = w.baseline != Some(signature) || status_changed || files_changed;
            // Files not looked at this check count as last seen.
            let files = files.or_else(|| w.seen.and_then(|(_, f)| f));
            let again = w.seen != Some((signature, files)) || status_changed;
            w.seen = Some((signature, files));
            if !changed {
                return;
            }
            match &mut w.pending {
                // A further change: the quiet counts from now, and only a
                // load started from now reads it (specs/Watcher.tla, `Check`).
                Some(p) if again => {
                    p.last = now;
                    p.started = started;
                }
                Some(_) => {}
                None => w.pending = Some(Pending { first: now, last: now, started }),
            }
        });
    }

    /// The tab is shown (`Workspace::show`, the tab shown at launch or
    /// after a close): the first time, its first read and GitHub's lists
    /// start; after that, a read shows what changed on disk meanwhile
    /// (specs/LazyTabs.tla, `Show`).
    pub fn shown(&self) {
        let first = self.loads.with(|l| l.started == 0);
        if first {
            self.refresh_hub();
        }
        // The first read of a tab shown by a press lands once the rail's
        // slide has ended, so its drain does not stop the slide (`slide`).
        self.refresh_focusing_held(Origin::User, None, first);
        self.wake_checks();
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
        self.refresh_as(Origin::User);
    }

    /// Reads the history up to `rows` commits in one read, not page by page
    /// (the search's step to a match not yet loaded). Whether a read that
    /// reaches `rows` is under way: started now, or already asked for.
    fn load_upto(&self, rows: usize) -> bool {
        let (limit, in_flight) = self.loads.with(|l| (l.limit, l.in_flight()));
        if limit >= rows {
            return in_flight;
        }
        self.loads.with(|l| l.limit = rows);
        self.refresh_as(Origin::User);
        true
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
        self.reread();
    }

    /// Asks GitHub for the pull requests and issues again (the user's
    /// refresh): checks gone quiet after a failure are asked again too.
    pub fn refresh_hub(&self) {
        self.load_hub();
        self.wake_checks();
    }

    /// [`Store::refresh_hub`] without waking the checks: after a fetch,
    /// pull or push, which asks them all again anyway.
    ///
    /// The list shows as soon as it lands; the pull requests' checks are
    /// asked after it, in one request of their own (GitHub takes longer
    /// over them than over the list), and fill in the rows' marks.
    fn load_hub(&self) {
        let this = *self;
        let dir = self.dir.with(|d| d.clone());
        let read = self.hubbing().hub_read();
        spawn(async move {
            let hub = blocking({
                let dir = dir.clone();
                move || Hub::load(&dir)
            })
            .await;
            let pulls = match &hub {
                Ok(hub) if hub.unavailable.is_none() => hub.pulls.clone(),
                _ => Vec::new(),
            };
            this.hub.set(match hub {
                Ok(hub) => Load::Ready(hub),
                Err(e) => Load::Failed(e.to_string().into()),
            });
            let checks = if pulls.is_empty() {
                Ok(std::collections::HashMap::new())
            } else {
                blocking(move || github::pull_checks(&dir, &pulls)).await.unwrap_or_else(|e| Err(e.to_string()))
            };
            this.hubbing().pull_checks_landed(read, checks);
        });
    }

    /// Runs `work` off the engine thread, then reads the repository again.
    /// `done` runs on success. Ignored while another operation runs.
    fn run(&self, work: impl FnOnce(&Path) -> Result<(), String> + Send + 'static, done: impl FnOnce() + 'static) {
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
                // One that stopped on conflicts records nothing yet:
                // Continue records it once it ends (A11).
                if operation::in_progress(root) {
                    return Ok(None);
                }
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
        owner.run(|| {
            spawn(async move {
                // Never beside the watcher's index repair (specs/IndexLock.tla,
                // `Mutex`): it waits for one running to let go.
                let result = blocking(move || {
                    let at = root.clone();
                    git::index_writer(&at, || work(&root))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                gate(&key, |g| g.ops -= 1);
                batch(|| {
                    this.busy.set(false);
                    // Reads started before this end do not judge the pin
                    // (specs/BranchLeadPinExternal.tla, `Done` / `Fail`).
                    this.operation_ended();
                    this.remote().running.set(None);
                    match result {
                        Ok(value) => {
                            this.error.set(None);
                            done(this, value);
                        }
                        Err(e) => this.error.set(Some(e.into())),
                    }
                });
                let (glide, focus) = this.marks.with(|m| (std::mem::take(&mut m.glide_next), m.focus_next.take()));
                this.refresh_focusing(if glide { Origin::Glide } else { Origin::User }, focus);
            })
        });
    }

    /// Undoes the last step (toolbar Undo, ⌘Z): moves HEAD back to where
    /// it was before it (specs/UndoRun.tla, `Undo`). A step whose HEAD has
    /// moved since is forgotten; one git refuses (changes in the way)
    /// stays, with git's reason in the error bar.
    pub fn undo(&self) {
        if self.operation_untracked().is_some() {
            return;
        }
        let Some(step) = self.history.with_untracked(|h| h.undo.last().cloned()) else { return };
        self.travel(step, true);
    }

    /// Redoes the last undone step (Redo, ⇧⌘Z).
    pub fn redo(&self) {
        if self.operation_untracked().is_some() {
            return;
        }
        let Some(step) = self.history.with_untracked(|h| h.redo.last().cloned()) else { return };
        self.travel(step, false);
    }

    fn travel(&self, step: Step, back: bool) {
        let go = step.clone();
        self.run_then(
            move |root| Ok(if back { go.undo(root) } else { go.redo(root) }),
            move |this, outcome: Result<(), Refused>| match outcome {
                Ok(()) => {
                    if step.kind == Kind::Tag {
                        // The tag's row leaves or comes back with the read.
                        this.marks.with(|m| m.glide_next = true);
                    }
                    this.history.update(|h| if back { h.undone(&step) } else { h.redone(&step) });
                }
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
        self.run(
            move |root| discard.run(root),
            move || {
                let shown = this.diff.with_untracked(|d| match d {
                    Some(DiffSource::Unstaged(p) | DiffSource::Untracked(p)) => all || paths.contains(p),
                    Some(DiffSource::Staged(_)) => all,
                    _ => false,
                });
                if shown {
                    this.close_diff();
                }
            },
        );
    }

    /// Path or Tree, as Settings keeps it (tracked).
    pub fn file_view(&self) -> FileView {
        self.handles.with(|h| h.5).view.get()
    }

    /// Path or Tree, saved in Settings: every tab's list follows.
    pub fn set_file_view(&self, view: FileView) {
        if let Some(prefs) = self.handles.with(|h| h.5).prefs {
            prefs.update(|s| s.file_view = view);
        }
    }

    /// The settings, when the store has them (not in a bare unit test).
    pub(crate) fn handles_prefs(&self) -> Option<crate::prefs::Prefs> {
        self.handles.with(|h| h.5).prefs
    }

    /// `group`'s closed folders in the Tree view, by path (tracked).
    pub fn closed_in(&self, group: FileGroup) -> std::collections::HashSet<String> {
        self.handles.with(|h| h.5).closed.with(|c| c.iter().filter(|(g, _)| *g == group).map(|(_, p)| p.clone()).collect())
    }

    /// Opens or closes `group`'s folder `path` in the Tree view.
    pub fn set_folder_open(&self, group: FileGroup, path: &str, open: bool) {
        let key = (group, path.to_owned());
        let closed = self.handles.with(|h| h.5).closed;
        if closed.with_untracked(|c| c.contains(&key) != open) {
            return;
        }
        closed.update(|c| {
            if open {
                c.remove(&key);
            } else {
                c.insert(key);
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
            && self.operation().is_none()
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
                let made = made.lock().ok().and_then(|m| m.clone());
                this.marks.with(|m| m.landing = made);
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
        self.run_recorded(
            undo,
            move |root| remote.run(root),
            move || {
                r.last_fetch.set(Some(nsh_core::time::now()));
                this.load_hub();
                this.refresh_checks();
                if remote != Remote::Push {
                    this.reread_remote_tags();
                }
            },
        );
    }

    /// Whether `remote` has tag `name`, by the last read ([`Store::warm_remote_tags`]).
    pub fn remote_tag(&self, remote: &str, name: &str) -> RemoteTag {
        self.remote().tags.with(|t| match t.by_remote.get(remote) {
            None => RemoteTag::Unknown,
            Some(tags) => tags.get(name).map_or(RemoteTag::Absent, |oid| RemoteTag::Has(oid.clone())),
        })
    }

    /// The first tag menu of the tab: starts reading what the remotes
    /// have, in the background. That menu opens without it.
    pub fn warm_remote_tags(&self) {
        let first = self.remote().tags.with(|t| !std::mem::replace(&mut t.asked, true));
        if first {
            self.read_remote_tags();
        }
    }

    /// After a fetch: the remotes' tags again, once they have been asked for.
    fn reread_remote_tags(&self) {
        if self.remote().tags.with(|t| t.asked) {
            self.read_remote_tags();
        }
    }

    fn read_remote_tags(&self) {
        let this = *self;
        let root = self.root();
        if root.as_os_str().is_empty() || self.is_closed() {
            return;
        }
        let (busy, notes) = self.remote().tags.with(|t| {
            if t.reading {
                t.again = true;
            }
            (std::mem::replace(&mut t.reading, true), t.notes)
        });
        if busy {
            return;
        }
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let read = blocking(move || {
                    git::remote_names(&root).into_iter().map(|r| (git::remote_tags(&root, &r).ok(), r)).collect::<Vec<_>>()
                })
                .await
                .unwrap_or_default();
                let again = this.remote().tags.with(|t| {
                    t.reading = false;
                    // Started before githago's own push or delete: what it
                    // read may predate it, so it lands nothing; read again.
                    if t.notes != notes {
                        t.again = false;
                        return true;
                    }
                    // A failed read leaves the remote unknown.
                    t.by_remote = read.into_iter().filter_map(|(tags, r)| tags.map(|tags| (r, tags))).collect();
                    std::mem::take(&mut t.again)
                });
                if again {
                    this.read_remote_tags();
                }
            })
        });
    }

    /// Notes that `remote` has (`oid`) or lacks (`None`) tag `name`, after
    /// githago's own push or delete there.
    fn note_remote_tag(&self, remote: &str, name: &str, oid: Option<&str>) {
        self.remote().tags.with(|t| {
            t.notes += 1;
            if let Some(tags) = t.by_remote.get_mut(remote) {
                match oid {
                    Some(oid) => tags.insert(name.to_owned(), oid.to_owned()),
                    None => tags.remove(name),
                };
            }
        });
    }

    /// Deletes local tag `name`, which held `oid` when the user chose it;
    /// with `remote`, then on that remote too, only while it still holds
    /// `oid`. The local delete goes first, so a tag that moved since the
    /// menu opened leaves the remote one alone; a remote that refuses
    /// leaves the local delete done and recorded as one undo step that
    /// restores the tag. The row glides out and the keyboard goes to the
    /// row in its place.
    pub fn delete_tag(&self, name: String, oid: String, remote: Option<String>) {
        if self.busy.get_untracked() {
            return;
        }
        let keys = self.focus().shown_tags.with(|k| k.clone());
        if remote.is_some() {
            self.remote().running.set(Some(Remote::Push));
        }
        let (run_name, run_oid, run_remote) = (name.clone(), oid.clone(), remote.clone());
        self.run_then(
            move |root| {
                git::TagOp::Delete { name: run_name.clone(), oid: run_oid.clone() }.run(root)?;
                let step = Step::of_tag(&run_name, &run_oid);
                let Some(remote) = run_remote else { return Ok((step, None, false)) };
                let there = git::TagOp::DeleteRemote { remote: remote.clone(), name: run_name, oid: run_oid }.run(root);
                Ok(match there {
                    Ok(()) => (step, None, true),
                    // The reason line stays, then git's detail.
                    Err(e) => (step, Some(format!("Deleted here; couldn't delete on {remote}. {e}")), false),
                })
            },
            move |this, (step, warning, there)| {
                this.history.update(|h| h.record(step));
                if let (Some(remote), true) = (&remote, there) {
                    this.note_remote_tag(remote, &name, None);
                }
                this.marks.with(|m| {
                    m.glide_next = true;
                    m.focus_next = Some(RowFocus::TagAfter { keys, name: name.clone() });
                });
                if let Some(warning) = warning {
                    this.error.set(Some(warning.into()));
                }
            },
        );
    }

    /// Pushes tag `name` (holding `oid`) to `remote`; the dock says it is pushing.
    pub fn push_tag(&self, remote: String, name: String, oid: String) {
        if self.busy.get_untracked() {
            return;
        }
        let this = *self;
        self.remote().running.set(Some(Remote::Push));
        let op = git::TagOp::Push { remote: remote.clone(), name: name.clone() };
        self.run(move |root| op.run(root), move || this.note_remote_tag(&remote, &name, Some(&oid)));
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
    /// What each row is colored by (Settings ▸ Graph colors).
    pub fn inks(&self) -> Memo<graph::Inks> {
        self.weaving.with(|w| w.inks)
    }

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
                let result_ok = result.is_ok();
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
                            this.reread_remote_tags();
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
                    this.reread();
                }
                // Checks may have moved on with the fetch.
                if result_ok && !closed {
                    this.refresh_checks();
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
        if matches!(undo, Some((_, Kind::Checkout))) {
            self.clear_pin_for_checkout();
        }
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
        self.clear_pin_for_checkout();
        self.run_recorded(undo, move |root| github::checkout_pull_request(root, number), || {});
    }

    /// Turns amending on or off. On, an empty composer takes the last
    /// commit's message; off, a message it took is cleared.
    pub fn toggle_amend(&self) {
        let this = *self;
        let on = !self.amend.get_untracked();
        self.amend.set(on);
        if !on {
            if self.marks.with(|m| std::mem::take(&mut m.amend_loaded)) {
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
                this.marks.with(|m| m.amend_loaded = true);
            }
        });
    }

    /// Selects commit `id` (`None`: the work in progress), closing a diff.
    pub fn select(&self, id: Option<String>) {
        // Any other selection lets a key's step waiting for a page go, and
        // a sidebar press's scroll to a stash still waiting for its page.
        self.marks.with(|m| {
            m.pending = None;
            m.pending_scroll = None;
        });
        // ... and a search's step waiting for its read (`land_seek` has
        // taken its own before it selects).
        self.search().drop_target();
        batch(|| {
            self.selected.set(id);
            self.stash().selected.set(None);
            self.hubbing().pull.set(None);
            self.diff.set(None);
        });
    }

    /// Selects stash `id` (its commit; `None`: back to the work in
    /// progress): the stash pane on the right, its whole diff in the
    /// middle.
    pub fn select_stash(&self, id: Option<String>) {
        self.search().drop_target();
        batch(|| {
            self.selected.set(None);
            self.hubbing().pull.set(None);
            match id {
                Some(id) => {
                    self.stash().selected.set(Some(id.clone()));
                    self.open_diff(DiffSource::Stash { id, path: None });
                }
                None => self.leave_stash(),
            }
        });
    }

    /// Selects stash `id` from its row of the history (a press, a key's
    /// step): as [`Store::select_stash`], but the history stays and the
    /// diff is left to Space or a file, as for a commit.
    pub fn select_stash_row(&self, id: String) {
        self.marks.with(|m| {
            m.pending = None;
            m.pending_scroll = None;
        });
        self.search().drop_target();
        batch(|| {
            self.selected.set(None);
            self.hubbing().pull.set(None);
            self.stash().selected.set(Some(id));
            self.diff.set(None);
        });
    }

    /// Selects the history entry `id`, a commit or a stash.
    fn select_listed(&self, id: String, stash: bool) {
        if stash {
            self.select_stash_row(id);
        } else {
            self.select(Some(id));
        }
    }

    /// Scrolls the history to stash `id`'s row (the sidebar's press), when
    /// stashes are rows (the setting on). A
    /// stash is a row by its time wherever its base is, so it is there
    /// at once unless it is older than every loaded row: then pages are
    /// read only until the loaded rows reach back to its time.
    pub fn reveal_stash(&self, id: &str) {
        if !untracked(|| self.weaving.with(|w| w.on).get()) {
            return;
        }
        if self.row_of(id).is_some() {
            self.marks.with(|m| m.pending_scroll = None);
            self.focus().reveal.set(Some(id.to_owned()));
        } else if self.snapshot.with_untracked(|s| s.stashes.iter().any(|s| s.id == id)) && untracked(|| self.listed_more()) {
            self.marks.with(|m| m.pending_scroll = Some(id.to_owned()));
            self.load_more();
        }
    }

    /// Whether `id`, a stash just put on the list, has not yet played its
    /// row's entrance: once.
    pub fn stash_landed(&self, id: &str) -> bool {
        self.marks.with(|m| {
            let at = m.fresh_stashes.iter().position(|s| s == id);
            if let Some(at) = at {
                m.fresh_stashes.remove(at);
            }
            at.is_some()
        })
    }

    /// Other worktrees' work in progress, as the last status pass found it.
    pub fn worktree_wips(&self) -> Signal<Vec<git::WorktreeWip>> {
        self.weaving.with(|w| w.wips)
    }

    /// Whether worktree row `id`, just come with a status pass, has not
    /// yet played its entrance: once.
    pub fn wip_landed(&self, id: &str) -> bool {
        self.marks.with(|m| {
            let at = m.fresh_wips.iter().position(|s| s == id);
            if let Some(at) = at {
                m.fresh_wips.remove(at);
            }
            at.is_some()
        })
    }

    /// The stash list's `Pop`, `Apply` or `Drop` from a history row's
    /// menu: the keyboard stays in the history.
    pub fn stash_op_in_history(&self, id: String, op: StashOp) {
        self.stash_op_focusing(id, op, false);
    }

    /// The stash selection goes, and a diff of a stash with it.
    fn leave_stash(&self) {
        batch(|| {
            self.stash().selected.set(None);
            if self.diff.with_untracked(|d| matches!(d, Some(DiffSource::Stash { .. }))) {
                self.diff.set(None);
            }
        });
    }

    /// The stash list's newest entry (`stash@{0}`): what the toolbar's Pop
    /// pops.
    pub fn newest_stash(&self) -> Option<git::Stash> {
        self.snapshot.with(|s| s.stashes.first().cloned())
    }

    /// Stash (toolbar, ⌥⌘S): every change, new files included, goes on
    /// the stash list with `message` (none when blank). No undo step:
    /// HEAD does not move, and Pop brings the changes back.
    pub fn stash_changes(&self, message: String) {
        let this = *self;
        self.run(
            move |root| git::stash_push(root, &message),
            move || {
                this.marks.with(|m| m.glide_next = true);
            },
        );
    }

    /// Pops, applies or drops stash `id` (its commit), whose place on the
    /// list is looked up as it runs. No undo step (HEAD does not move);
    /// a Pop that conflicts keeps the stash, and says so. A conflict
    /// shows the changes, where the conflicted files are. Started from
    /// its row or the stash pane, so a Pop or Drop gives the focus to the
    /// next stash row as its read lands ([`RowFocus::Stash`]).
    pub fn stash_op(&self, id: String, op: StashOp) {
        self.stash_op_focusing(id, op, true);
    }

    /// The toolbar's Pop (⇧⌥⌘S): the newest stash. The focus stays where
    /// it is unless that stash is the one selected (its pane goes).
    pub fn pop_newest_stash(&self) {
        let Some(s) = self.newest_stash() else { return };
        let selected = self.stash().selected.with_untracked(|id| id.as_deref() == Some(s.id.as_str()));
        self.stash_op_focusing(s.id, StashOp::Pop, selected);
    }

    fn stash_op_focusing(&self, id: String, op: StashOp, refocus: bool) {
        let (label, at) = self.snapshot.with_untracked(|s| {
            let at = s.stashes.iter().position(|s| s.id == id);
            (at.map(|i| s.stashes[i].label()).unwrap_or_default(), at.unwrap_or(0))
        });
        let run_id = id.clone();
        let (head, clean) = self.snapshot.with_untracked(|s| (s.head.clone(), s.staged.is_empty()));
        let stopped_label = label.clone();
        self.run_then(
            move |root| Ok(op.run(root, &run_id, &label)),
            move |this, outcome: Result<bool, String>| match outcome {
                // Stopped on conflicts (A11): the banner says so, with the
                // stash kept; Abort only when the index was clean before.
                Ok(true) => {
                    // Reads started before now may not clear it.
                    this.loads.with(|l| l.stash_from = l.started);
                    this.progress().stash.set(Some(Operation::stash(head.as_deref(), &stopped_label, clean)));
                    this.marks.with(|m| m.glide_next = true);
                    this.leave_stash();
                }
                Ok(false) => {
                    if op != StashOp::Apply {
                        // Its row leaves: the rows glide, and the pane gives
                        // way to the changes. The focus goes to the next row.
                        this.marks.with(|m| {
                            m.glide_next = true;
                            m.focus_next = refocus.then_some(RowFocus::Stash(at));
                        });
                        if this.stash().selected.with_untracked(|s| s.as_deref() == Some(id.as_str())) {
                            this.leave_stash();
                        }
                    }
                }
                Err(e) => this.error.set(Some(e.into())),
            },
        );
    }

    /// Runs a branch operation from a row's menu. No undo step: HEAD does
    /// not move (a rename of the checked-out branch keeps its commit). One
    /// that adds, removes or renames a row glides as its read lands.
    pub fn branch_op(&self, op: BranchOp) {
        let this = *self;
        let rows = matches!(op, BranchOp::Create { .. } | BranchOp::Rename { .. } | BranchOp::Delete { .. });
        let renamed = match &op {
            BranchOp::Rename { from, to } => Some((from.clone(), git::RefName::Branch.check(to).unwrap_or_else(|_| to.trim().to_owned()))),
            _ => None,
        };
        // A renamed row keeps the focus under its new name; a deleted
        // one gives it to the row after it.
        let focus = match &op {
            BranchOp::Rename { to, .. } => Some(RowFocus::Local(git::RefName::Branch.check(to).unwrap_or_else(|_| to.trim().to_owned()))),
            BranchOp::Delete { name, .. } => {
                Some(RowFocus::LocalAfter { keys: self.focus().shown_local.with(|k| k.clone()), name: name.clone() })
            }
            _ => None,
        };
        self.run(
            move |root| op.run(root),
            move || {
                if rows {
                    this.marks.with(|m| {
                        m.glide_next = true;
                        m.focus_next = focus;
                    });
                }
                // A renamed pinned branch keeps leading, under its new name.
                if let Some((from, to)) = renamed {
                    let moves = this.pin().with_untracked(|p| *p == Some(Pin::Local(from.clone())));
                    if moves {
                        this.pin().set(Some(Pin::Local(to)));
                        this.stamp_pin();
                    }
                }
            },
        );
    }

    /// The toolbar's New branch (⇧⌘N): branch `name` at HEAD, checked out
    /// (the changes come along). One undo step, which switches back.
    pub fn new_branch(&self, name: String) {
        let this = *self;
        let undo = Some((format!("new branch “{}”", name.trim()), Kind::Checkout));
        self.clear_pin_for_checkout();
        let op = BranchOp::Create { name, from: "HEAD".to_owned(), switch: true };
        self.run_recorded(
            undo,
            move |root| op.run(root),
            move || {
                this.marks.with(|m| m.glide_next = true);
            },
        );
    }

    /// Selects the commit at history row `row`.
    pub fn select_row(&self, row: Option<usize>) {
        // A worktree's work in progress is not selectable.
        if row.is_some_and(|i| self.is_worktree_row(i)) {
            return;
        }
        match row.and_then(|i| self.with_listed_untracked(|c| c.get(i).map(|c| (c.id.clone(), c.stash.is_some())))) {
            Some((id, stash)) => self.select_listed(id, stash),
            None => self.select(None),
        }
    }

    /// Whether `id`, now the newest commit, is the one the user's Commit
    /// just made: once, for its row to land.
    pub fn landed(&self, id: &str) -> bool {
        let landed = self.marks.with(|m| m.landing.as_deref() == Some(id));
        if landed {
            self.marks.with(|m| m.landing = None);
        }
        landed
    }

    /// Selects commit `id` (a full or abbreviated sha) and scrolls its row
    /// into view: a press from outside the history (a ref, a parent). If
    /// the commit is older than the currently loaded page, loads more pages
    /// until it appears and then selects and scrolls to it.
    pub fn select_and_reveal(&self, id: &str) {
        if let Some((found, stash)) =
            self.with_listed_untracked(|c| c.iter().find(|c| c.id.starts_with(id)).map(|c| (c.id.clone(), c.stash.is_some())))
        {
            self.marks.with(|m| m.pending_reveal = None);
            batch(|| {
                self.select_listed(found.clone(), stash);
                self.focus().reveal.set(Some(found));
            });
            return;
        }
        if untracked(|| self.listed_more()) {
            self.marks.with(|m| m.pending_reveal = Some(id.to_owned()));
            // A press asking for a commit not yet listed is the user's
            // selection too (specs/SearchSeek.tla, `UserDeferred`).
            self.search().drop_target();
            self.load_more();
        }
    }

    /// The branch the sidebar chose to lead the graph's lane 0, if any
    /// (docs/design/branch-lead-lane.md).
    pub fn pin(&self) -> Signal<Option<Pin>> {
        self.weaving.with(|w| w.pin)
    }

    /// How many times the history's rows were laid out (see `Weaving::laid`).
    pub fn layouts(&self) -> u64 {
        self.weaving.with(|w| w.laid.with(|n| *n))
    }

    /// A sidebar press on a branch (docs/design/branch-lead-lane.md): the
    /// branch's line leads the graph's lane 0 (`pin`; `None`: HEAD leads
    /// again), and its tip `target` is selected and revealed, in one batch,
    /// so the lanes, the selection and the scroll start in the same frame.
    pub fn select_branch(&self, pin: Option<Pin>, target: &str) {
        batch(|| {
            self.pin().set(pin);
            self.stamp_pin();
            // HEAD's name as last read stays the baseline, so a checkout in
            // a terminal right after this press lets the pin go; unless a
            // read that may still apply (started after the last applied
            // one) is in flight: it may have read a checkout that came
            // before the press. One older than the last applied is dropped
            // as it lands and records nothing, so it does not reset the
            // baseline (specs/BranchLeadPinExternal.tla, `Press`).
            if self.loads.with(|l| l.started > l.applied) {
                self.weaving.with(|w| w.head_seen.replace(None));
            }
            self.select_and_reveal(target);
        });
    }

    /// The pin was set or moved now: reads started before do not let it go.
    fn stamp_pin(&self) {
        let started = self.loads.with(|l| l.started);
        self.weaving.with(|w| w.pin_at.replace(started));
    }

    /// An operation ended (`Store::start`): reads started before it neither
    /// let the pin go nor record HEAD's name, which the operation may have
    /// changed (specs/BranchLeadPinExternal.tla, `Done` / `Fail`).
    fn operation_ended(&self) {
        let started = self.loads.with(|l| l.started);
        self.weaving.with(|w| {
            w.pin_at.replace(started);
            w.op_at.replace(started);
            w.head_seen.replace(None);
        });
    }

    /// HEAD leads the graph's lane 0 again.
    pub fn clear_pin(&self) {
        let pin = self.pin();
        if pin.with_untracked(Option::is_some) {
            pin.set(None);
        }
    }

    /// After read `generation` lands: a pin is let go when its branch, or
    /// its commit, is not there, or when HEAD's branch is not the one the
    /// last such read saw (`head_seen`: a checkout outside the app says
    /// "this is my line now"); only for a read that started after the pin
    /// was set or moved, or an operation ended, and landed outside an
    /// operation (one may be renaming it) (docs/design/branch-lead-lane.md,
    /// 3.2; specs/BranchLeadPinExternal.tla, `Land` with `BaseFix`). Every
    /// read started after the last operation's end and landing outside one
    /// records HEAD's name, pinned or not. The app's own checkouts let the
    /// pin go as they start ([`Store::clear_pin_for_checkout`]).
    fn settle_pin(&self, generation: u64) {
        if self.busy.get_untracked() || generation <= self.weaving.with(|w| w.op_at.with(|n| *n)) {
            return;
        }
        let narrow = self.narrow();
        let head = narrow.head.get_untracked();
        let seen = self.weaving.with(|w| w.head_seen.replace(Some(head.clone())));
        let Some(pin) = self.pin().get_untracked() else { return };
        if generation <= self.weaving.with(|w| w.pin_at.with(|n| *n)) {
            return;
        }
        let moved = seen.is_some_and(|seen| seen != head);
        let gone = match &pin {
            Pin::Local(name) => !narrow.local.with_untracked(|l| l.iter().any(|r| r.name == *name)),
            Pin::Remote(name) => !narrow.remote.with_untracked(|l| l.iter().any(|r| r.name == *name)),
            Pin::Commit(id) => !narrow.more.get_untracked() && !narrow.commits.with_untracked(|c| c.iter().any(|c| c.id == *id)),
        };
        if moved || gone {
            self.pin().set(None);
        }
    }

    /// The user's own checkout starts: HEAD's line leads again.
    fn clear_pin_for_checkout(&self) {
        if !self.busy.get_untracked() {
            self.clear_pin();
        }
    }

    /// The history row of commit `id` (a full or abbreviated sha), now.
    pub fn row_of(&self, id: &str) -> Option<usize> {
        self.with_listed_untracked(|c| c.iter().position(|c| c.id.starts_with(id)))
    }

    /// Whether history row `row` is another worktree's work in progress.
    fn is_worktree_row(&self, row: usize) -> bool {
        self.with_listed_untracked(|c| c.get(row).is_some_and(|c| c.worktree.is_some()))
    }

    /// `row`, or the first row from it in direction `dir` (+1 or -1) that
    /// is not a worktree's work in progress; `None` past either end.
    fn skip_worktree_rows(&self, row: isize, dir: isize) -> Option<usize> {
        self.with_listed_untracked(|c| {
            let mut i = row;
            while i >= 0 && (i as usize) < c.len() {
                if c[i as usize].worktree.is_none() {
                    return Some(i as usize);
                }
                i += if dir < 0 { -1 } else { 1 };
            }
            None
        })
    }

    /// Selects row `row` from a key: revealed at once, not eased.
    fn reveal_row(&self, row: usize) {
        if let Some(id) = self.with_listed_untracked(|c| c.get(row).map(|c| c.id.clone())) {
            self.focus().instant.replace(true);
            self.select_and_reveal(&id);
        }
    }

    /// Moves the history's selection by `by` rows (↑ ↓, ⇞ ⇟), from the
    /// work in progress (above the first commit, while it shows) to the
    /// last loaded row. A step forward from the last loaded row while
    /// older ones may follow asks for the next page and waits for it: the
    /// step is applied as the page lands (specs/HistoryPage.tla). A
    /// selected commit that is not listed counts as above the first.
    pub fn step_selection(&self, by: isize) {
        let count = self.with_listed_untracked(<[Commit]>::len);
        if count == 0 {
            return;
        }
        let wip = untracked(|| self.wip_shows());
        let at = self.selected_row.get_untracked().map_or(-1, |i| i as isize);
        let low = if wip { -1 } else { 0 };
        let last = count as isize - 1;
        if by > 0 && at == last && untracked(|| self.listed_more()) {
            let anchor = self.with_listed_untracked(|c| c.last().map(|c| c.id.clone()));
            self.wait_for_page(KeyStep::By(by.min(1)), count, anchor);
            return;
        }
        let mut next = (at + by).clamp(low, last);
        // A worktree's row is passed over, on in the direction of the step.
        if next >= 0 && self.is_worktree_row(next as usize) {
            match self.skip_worktree_rows(next, by) {
                Some(i) => next = i as isize,
                // Past the first row (the work in progress is there, or
                // nothing): the step has nowhere to go.
                None if by < 0 && low < 0 => next = -1,
                None => return,
            }
        }
        if next < 0 {
            self.select(None);
        } else {
            self.reveal_row(next as usize);
        }
    }

    /// Selects the first or last row (Home, End, ⌘↑ ⌘↓): the first is the
    /// work in progress while it shows; the last is the last loaded, and
    /// End there again, with older rows to follow, loads the next page and
    /// goes to its end.
    pub fn select_end(&self, last: bool) {
        let count = self.with_listed_untracked(<[Commit]>::len);
        if !last {
            if untracked(|| self.wip_shows()) {
                self.select(None);
            } else if let Some(i) = self.skip_worktree_rows(0, 1) {
                self.reveal_row(i);
            }
            return;
        }
        if count == 0 {
            return;
        }
        let at = self.selected_row.get_untracked();
        if at == Some(count - 1) && untracked(|| self.listed_more()) {
            self.wait_for_page(KeyStep::End, count, None);
        } else if let Some(i) = self.skip_worktree_rows(count as isize - 1, -1) {
            self.reveal_row(i);
        }
    }

    /// A key's step waits for the next page: asked for once, the step
    /// kept (at most a page ahead), with the list it was pressed in, until
    /// that list's page lands.
    fn wait_for_page(&self, step: KeyStep, count: usize, anchor: Option<String>) {
        self.marks.with(|m| {
            let step = match (m.pending.as_ref().map(|p| p.step), step) {
                (Some(KeyStep::By(a)), KeyStep::By(b)) => KeyStep::By((a + b).min(git::HISTORY_PAGE as isize)),
                _ => step,
            };
            m.pending = Some(KeyWait { step, at: count, anchor });
        });
        // The key's step is a selection the user asked for: a search's
        // step still waiting for its read must not land after it
        // (specs/SearchSeek.tla, `UserDeferred`, `NoYank`).
        self.search().drop_target();
        self.load_more();
    }

    /// Applies a key's step waiting for a page once the listed rows grow
    /// past where it was asked; lets it go once no more can follow
    /// (specs/HistoryKeyStep.tla, `Settle`). While its list waits at the
    /// same length with more to come (a rerun replaced it), the page is
    /// asked for again.
    fn follow_pages(&self) {
        let this = *self;
        effect(move || {
            let len = this.with_listed(<[Commit]>::len);
            let more = this.listed_more();
            untracked(|| {
                if let Some(target) = this.marks.with(|m| m.pending_reveal.clone()) {
                    if let Some((found, stash)) = this
                        .with_listed_untracked(|c| c.iter().find(|c| c.id.starts_with(&target)).map(|c| (c.id.clone(), c.stash.is_some())))
                    {
                        this.marks.with(|m| m.pending_reveal = None);
                        batch(|| {
                            this.select_listed(found.clone(), stash);
                            this.focus().reveal.set(Some(found));
                        });
                    } else if more {
                        this.load_more();
                    } else {
                        this.marks.with(|m| m.pending_reveal = None);
                    }
                }
                // A stash the sidebar pressed, its row woven in once its
                // base's page lands (nothing is selected again).
                if let Some(target) = this.marks.with(|m| m.pending_scroll.clone()) {
                    if this.row_of(&target).is_some() {
                        this.marks.with(|m| m.pending_scroll = None);
                        this.focus().reveal.set(Some(target));
                    } else if more
                        && this.weaving.with(|w| w.on).get_untracked()
                        && this.snapshot.with_untracked(|s| s.stashes.iter().any(|s| s.id == target))
                    {
                        // The stash is placed once the loaded rows reach
                        // back to its time (`graph::weave`): no further.
                        this.load_more();
                    } else {
                        this.marks.with(|m| m.pending_scroll = None);
                    }
                }
                let Some(KeyWait { step, at, anchor }) = this.marks.with(|m| m.pending.clone()) else { return };
                if len > at {
                    this.marks.with(|m| m.pending = None);
                    // From the row it was pressed on, wherever it is now.
                    let from = anchor.and_then(|id| this.row_of(&id)).map_or(at as isize - 1, |r| r as isize);
                    let row = match step {
                        KeyStep::By(n) => (from + n).clamp(0, len as isize - 1) as usize,
                        KeyStep::End => len - 1,
                    };
                    let dir = if matches!(step, KeyStep::By(n) if n < 0) { -1 } else { 1 };
                    if let Some(row) = this.skip_worktree_rows(row as isize, dir) {
                        this.reveal_row(row);
                    }
                } else if !more {
                    this.marks.with(|m| m.pending = None);
                } else {
                    this.load_more();
                }
            });
        });
    }

    /// How many files changed, untracked.
    pub fn change_count_now(&self) -> usize {
        self.change_count_untracked()
    }

    fn change_count_untracked(&self) -> usize {
        self.snapshot.with_untracked(|s| s.staged.len() + s.unstaged.len())
    }

    /// Escape: closes the dialog, else the Insights page, else lets go of the diff's line
    /// selection, then its focused hunk, then closes the diff, else the
    /// file view, else clears the search's query, then closes its band,
    /// else brings the keyboard back from the details to the history, else
    /// leaves a soloed branch, else closes the PR pane, else lets go of the
    /// stash, then the selection
    /// (docs/design/finding-things.md, section 6). `close_prompt` and
    /// `close_diff` are how those leave (they play their exits).
    pub fn step_back(&self, close_prompt: impl FnOnce(), close_diff: impl FnOnce()) {
        let progress = self.progress();
        let search = self.search();
        let focus = self.focus();
        let file_view = self.inspect().open.with_untracked(Option::is_some);
        if self.prompt.with_untracked(Option::is_some) {
            close_prompt();
        } else if self.insights().open.get_untracked() {
            self.close_insights();
        } else if self.diff.with_untracked(Option::is_some) && progress.lines.with_untracked(Option::is_some) {
            // The line selection first, then the focused hunk (A4).
            progress.lines.set(None);
        } else if self.diff.with_untracked(Option::is_some) && progress.hunk.with_untracked(Option::is_some) {
            progress.hunk.set(None);
        } else if self.diff.with_untracked(Option::is_some) && !file_view {
            close_diff();
        } else if file_view {
            self.close_file();
        } else if search.open.get_untracked() && search.query.with_untracked(|q| !q.is_empty()) {
            self.set_search_text(String::new());
        } else if search.open.get_untracked() {
            self.close_search();
        } else if focus.in_details.with(|d| *d)
            && (self.selected.with_untracked(Option::is_some) || self.stash().selected.with_untracked(Option::is_some))
        {
            // Into the details with ↩: back to the same row of the history.
            focus.in_details.replace(false);
            focus.history.set(true);
        } else if search.solo.with_untracked(Option::is_some) {
            // A soloed branch is left before the selection is
            // (docs/design/branch-solo.md), the selected row kept in view.
            self.leave_solo();
        } else if self.hubbing().pull.with_untracked(Option::is_some) {
            self.select_pull(None);
        } else if self.stash().selected.with_untracked(Option::is_some) {
            self.leave_stash();
        } else if self.selected.get_untracked().is_some() {
            // The pin goes with the selection (docs/design/branch-lead-lane.md).
            batch(|| {
                self.select(None);
                self.clear_pin();
            });
        } else {
            self.clear_pin();
        }
    }

    /// Shows `source` in the diff viewer.
    pub fn open_diff(&self, source: DiffSource) {
        // A diff takes the history's place, and so the Insights page's.
        self.insights().open.set(false);
        self.diff_opens.update(|n| *n += 1);
        if self.diff.get_untracked().as_ref() == Some(&source) {
            return;
        }
        let progress = self.progress();
        batch(|| {
            self.patch.set(Load::Loading);
            self.patch_extra.set(PatchExtra::default());
            self.diff.set(Some(source));
            progress.lines.set(None);
            progress.hunk.set(None);
        });
    }

    pub fn close_diff(&self) {
        self.diff.set(None);
    }

    /// The open diff's line selection, focused hunk and a stopped stash.
    pub fn progress(&self) -> Progress {
        self.handles.with(|h| h.1)
    }

    /// The diff viewer's options ([`Progress::options`]).
    pub fn diff_options(&self) -> Memo<DiffOptions> {
        self.progress().options
    }

    /// What is in progress (tracked): a merge, rebase, cherry-pick,
    /// revert or `am` (its marker files), else a stash of githago's that
    /// stopped, else conflicted files with no operation (A11).
    pub fn operation(&self) -> Option<Operation> {
        let stash = self.progress().stash.get();
        self.snapshot
            .with(|s| s.operation.clone().or(stash).or_else(|| (s.conflicted() > 0).then(|| Operation::conflicts(s.head.as_deref()))))
    }

    pub fn operation_untracked(&self) -> Option<Operation> {
        untracked(|| self.operation())
    }

    /// How many files are in conflict (tracked).
    pub fn conflicted(&self) -> usize {
        self.snapshot.with(Snapshot::conflicted)
    }

    /// Stages, unstages or discards `pick` of the open diff `source`
    /// (A4): one operation through the busy gate, under `index_writer`,
    /// which reads the file's diff again and runs nothing when it is not
    /// the one shown (`operation::apply_part`, specs/PartialStage.tla).
    /// The diff then reads again in place, or follows the file to its
    /// other side, or closes when nothing is left.
    pub fn apply_part(&self, source: DiffSource, pick: Pick, apply: Apply, what: String) {
        let Load::Ready(shown) = self.patch.get_untracked() else { return };
        if self.diff.with_untracked(|d| d.as_ref() != Some(&source)) {
            return;
        }
        let shown = shown.to_string();
        self.run_then(
            move |root| operation::apply_part(root, &source, &shown, &pick, apply, &what),
            move |this, follow| {
                this.progress().lines.set(None);
                match follow {
                    Follow::Stay => {}
                    Follow::Open(next) => this.open_diff(next),
                    Follow::Close => this.close_diff(),
                }
            },
        );
    }

    /// Merges `other` into HEAD as `plan` counted it (A8): one undo step,
    /// `Undo merge of X`, when it completes; none when it stops (Continue
    /// records it). A merge commit lands as a Commit's does.
    pub fn merge(&self, other: String, plan: MergePlan) {
        let this = *self;
        let made = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
        let wrote = made.clone();
        let ff = plan.fast_forward;
        let undo = Some((format!("merge of {other}"), Kind::Keep));
        self.run_recorded(
            undo,
            move |root| {
                operation::merge(root, &other, &plan)?;
                if !ff && !operation::in_progress(root) {
                    let head = git::git(root, &["rev-parse", "HEAD"])?;
                    *wrote.lock().map_err(|e| e.to_string())? = Some(head.trim().to_owned());
                }
                Ok(())
            },
            move || {
                let made = made.lock().ok().and_then(|m| m.clone());
                this.marks.with(|m| {
                    m.landing = made;
                    m.glide_next = true;
                });
            },
        );
    }

    /// The banner's Continue (or Done, for a stash): rechecks inside its
    /// operation that no path is unmerged, then finishes the step. Once
    /// the operation has ended, one undo step goes on the list, from
    /// where the branch was before it (a rebase's `orig-head`) to where it
    /// ends (specs/InProgress.tla, `Continue`).
    pub fn continue_op(&self) {
        let Some(op) = self.operation_untracked() else { return };
        if op.done_only() {
            if self.conflicted_untracked() == 0 {
                glide(crate::ui::theme::motion::BASE);
                self.progress().stash.set(None);
                self.progress().resolved.set(Vec::new());
            }
            return;
        }
        let kind = op.kind;
        self.run_then(
            move |root| {
                let before = match (&op.orig_head, kind) {
                    (Some(orig), operation::Kind::Rebase) => {
                        Some(crate::undo::Position { commit: orig.clone(), branch: Some(op.head.clone()) })
                    }
                    _ => Position::read(root),
                };
                operation::continue_op(root, kind)?;
                if operation::in_progress(root) {
                    return Ok(None);
                }
                Ok(Step::of(op.undo_what(), Kind::Keep, before, Position::read(root)))
            },
            move |this, step| {
                let ended = step.is_some();
                if let Some(step) = step {
                    this.history.update(|h| h.record(step));
                }
                this.marks.with(|m| m.glide_next = ended);
            },
        );
    }

    /// The banner's Abort: back to where it was; nothing goes on the undo
    /// list, and the steps there stay valid (HEAD is back where they
    /// expect it).
    pub fn abort_op(&self) {
        let Some(op) = self.operation_untracked() else { return };
        if !op.abortable() {
            return;
        }
        self.run_then(
            move |root| operation::abort(root, op.kind),
            move |this, ()| {
                this.progress().stash.set(None);
                this.progress().resolved.set(Vec::new());
                this.marks.with(|m| m.glide_next = true);
            },
        );
    }

    /// The banner's Skip commit: a rebase (or a sequence, `am`) goes on
    /// without the commit it stopped at.
    pub fn skip_op(&self) {
        let Some(op) = self.operation_untracked() else { return };
        if !op.skippable() {
            return;
        }
        self.run_then(
            move |root| operation::skip(root, op.kind),
            move |this, ()| {
                this.progress().resolved.set(Vec::new());
            },
        );
    }

    /// How many files are in conflict, untracked.
    pub fn conflicted_now(&self) -> usize {
        self.conflicted_untracked()
    }

    fn conflicted_untracked(&self) -> usize {
        self.snapshot.with_untracked(Snapshot::conflicted)
    }

    fn resolved(&self, path: &str, on: bool) {
        let path = path.to_owned();
        self.progress().resolved.update(|r| {
            r.retain(|p| *p != path);
            if on {
                r.push(path);
            }
        });
    }

    /// Takes one side of conflicted `path` whole, and marks it resolved.
    /// With `expected`, the file's id when it was checked: if it changed
    /// since (an editor saved it), nothing is taken.
    pub fn take_file(&self, path: String, take: Take, expected: Option<String>) {
        let run_path = path.clone();
        let this = *self;
        // Resolved only once the take ran: a refused or failed one is not.
        self.run(move |root| operation::take_file(root, &run_path, take, expected.as_deref()), move || this.resolved(&path, true));
    }

    /// Takes `take` for conflict `index` of the open conflict diff of
    /// `path`, if the file is still as the diff showed it.
    pub fn take_region(&self, path: String, index: usize, take: Take) {
        let Load::Ready(shown) = self.patch.get_untracked() else { return };
        let shown = shown.to_string();
        self.run(move |root| operation::take_region(root, &path, index, take, &shown), || {});
    }

    /// Marks `path` resolved: staged as it is.
    pub fn mark_resolved(&self, path: String) {
        let run_path = path.clone();
        let this = *self;
        self.run(move |root| operation::mark_resolved(root, &run_path), move || this.resolved(&path, true));
    }

    /// Puts `path`'s conflict back as git left it.
    pub fn restore_conflict(&self, path: String) {
        let run_path = path.clone();
        self.run(move |root| operation::restore_conflict(root, &run_path), || {});
        self.resolved(&path, false);
    }

    /// Opens `path` in the user's editor, never through a shell.
    pub fn open_in_editor(&self, path: &str) {
        let file = self.root().join(path);
        let this = *self;
        spawn(async move {
            let result = blocking(move || operation::open_in_editor(&file)).await.unwrap_or_else(|e| Err(e.to_string()));
            if let Err(e) = result {
                this.error.set(Some(e.into()));
            }
        });
    }

    /// Force push with lease (A14), as `plan` counted it: the toolbar
    /// says it is pushing.
    pub fn force_push(&self, plan: PushPlan) {
        if self.busy.get_untracked() {
            return;
        }
        let this = *self;
        self.remote().running.set(Some(Remote::Push));
        self.run(
            move |root| operation::force_push(root, &plan),
            move || {
                this.load_hub();
                this.refresh_checks();
            },
        );
    }

    /// Reads the repository's remotes (Settings ▸ Repositories).
    pub fn load_remotes(&self) {
        self.read_remotes(false);
    }

    /// [`Store::load_remotes`]; with `glide`, the remotes list's rows
    /// glide as the reread lands (an Add or Remove of the user's).
    fn read_remotes(&self, glide: bool) {
        let root = self.root();
        let urls = self.remote().urls;
        if root.as_os_str().is_empty() {
            return;
        }
        spawn(async move {
            let result = blocking(move || operation::remotes(&root)).await;
            batch(|| {
                if glide {
                    crate::ui::controls::glide(crate::ui::theme::motion::BASE);
                }
                urls.set(Load::of(result));
            });
        });
    }

    /// Adds remote `name` at `url` (checked again as it runs).
    pub fn add_remote(&self, name: String, url: String) {
        let this = *self;
        self.run(
            move |root| operation::add_remote(root, &name, &url),
            move || {
                this.marks.with(|m| m.glide_next = true);
                this.read_remotes(true);
            },
        );
    }

    /// Removes remote `name`: its remote branches leave the sidebar.
    pub fn remove_remote(&self, name: String) {
        let this = *self;
        self.run(
            move |root| operation::remove_remote(root, &name),
            move || {
                this.marks.with(|m| m.glide_next = true);
                this.read_remotes(true);
            },
        );
    }

    pub fn commit_at(&self, index: usize) -> Option<Commit> {
        self.with_listed(|c| c.get(index).cloned())
    }

    /// The first read has finished, before the skeleton would have shown,
    /// and waits for the rail's slide to end (`slide`): the panes show no
    /// skeleton for it (docs/design/rail-first-show.md §5). Kept apart from
    /// the fields: `Store` is passed by value and is at its size budget.
    pub fn quiet(&self) -> Signal<bool> {
        self.weaving.with(|w| w.quiet)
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

/// Whether the rail's selection fill is sliding to a tab just shown, for
/// the first read of that tab to wait for its end (docs/design/
/// rail-first-show.md §7.2, H): a drain landing mid-slide would stop it.
/// The engine thread's alone. The press begins a slide ([`begin`]), the
/// rail ends it when the fill's animation does ([`done`]) or at once when
/// the fill jumps; a slide whose end never comes is ended `SAFETY` after
/// its time. The latest press decides.
pub mod slide {
    use std::cell::RefCell;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, Waker};
    use std::time::Duration;

    use nsh_core::prelude::*;

    /// How long past the slide's own time one may wait for its end.
    const SAFETY: f32 = 500.0;

    /// The weight (commits, refs, changed files) from which a first read's
    /// landing is held for the slide. Below it the drain is a frame or two
    /// (a three-commit repository lands in about 27 ms) and the pane shows
    /// its rows as it did before the hold; crepe (2,000 commits, 2,700
    /// refs) drains in one batch of about 530 ms.
    pub const HEAVY: usize = 600;

    /// Whether a first read is big enough to hold for the slide. A failed
    /// read is cheap to show.
    pub fn heavy<E>(result: &Result<(Result<crate::git::Snapshot, E>, impl Sized), impl Sized>) -> bool {
        matches!(result, Ok((Ok(s), _)) if weight(s) >= HEAVY)
    }

    fn weight(s: &crate::git::Snapshot) -> usize {
        s.commits.len() + s.local.len() + s.remote.len() + s.tags.len() + s.unstaged.len() + s.staged.len()
    }

    #[derive(Default)]
    struct State {
        /// The press whose slide is running (0: none).
        running: u64,
        /// The presses so far.
        last: u64,
        waiting: Vec<Waker>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::default());
    }

    fn wake(state: &mut State) {
        for w in state.waiting.drain(..) {
            w.wake();
        }
    }

    /// A slide starts: the press of a tab. Returns its number.
    pub fn begin() -> u64 {
        // Debug builds: `GITHAGO_RAIL_NOHOLD=1` turns the hold off, to
        // measure the slide as it was (docs/design/rail-first-show.md §9).
        #[cfg(debug_assertions)]
        if std::env::var_os("GITHAGO_RAIL_NOHOLD").is_some_and(|v| v == "1") {
            none();
            return 0;
        }
        let n = STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.last += 1;
            s.running = s.last;
            s.last
        });
        set_timeout(Duration::from_millis((crate::ui::theme::motion::BASE + SAFETY) as u64), move || done(n));
        n
    }

    /// The slide of press `n` (or the latest, for 0) is over; an older
    /// one ending after a later press began is not the later one's end.
    pub fn done(n: u64) {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if n == s.running || n == 0 {
                s.running = 0;
                wake(&mut s);
            }
        });
    }

    /// The press now sliding (0: none).
    pub fn current() -> u64 {
        STATE.with(|s| s.borrow().running)
    }

    /// No slide: reduced motion, a zoom step, launch.
    pub fn none() {
        done(0);
    }

    /// Whether a slide is running.
    pub fn running() -> bool {
        current() != 0
    }

    /// Ready once no slide is running (the latest press's).
    pub fn ended() -> Ended {
        Ended
    }

    pub struct Ended;

    impl Future for Ended {
        type Output = ();

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                if s.running == 0 {
                    Poll::Ready(())
                } else {
                    s.waiting.push(cx.waker().clone());
                    Poll::Pending
                }
            })
        }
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
    use super::{Loads, WipPass};

    /// R4: with no candidates the key and start go, a pass running or not.
    #[test]
    fn no_candidates_forget_the_key_and_the_start_whether_or_not_a_pass_runs() {
        for running in [false, true] {
            let mut p =
                WipPass { started: Some(std::time::Instant::now()), key: vec![("/w".into(), "h".into())], running, ..WipPass::default() };
            p.forget();
            assert!(p.key.is_empty() && p.started.is_none(), "running: {running}");
            assert_eq!(p.again, running, "a running pass is followed by another");
        }
    }

    /// R3: a pass landing after its key was forgotten is stale and follows up.
    #[test]
    fn a_pass_landing_with_its_key_forgotten_is_stale_and_runs_the_follow_up() {
        let mut p = WipPass { key: vec![("/w".into(), "h".into())], running: true, ..WipPass::default() };
        p.forget();
        let (again, asked, stale) = p.land(false, std::time::Duration::from_secs(1), Some(&["/w".to_owned()]));
        assert!(again && stale && !asked && !p.running);
        assert_eq!(p.read, ["/w"], "what it read still counts");
        // A pass whose key held lands fresh.
        let mut q = WipPass { key: vec![("/w".into(), "h".into())], running: true, ..WipPass::default() };
        assert_eq!(q.land(true, std::time::Duration::from_secs(9), None), (false, false, false));
        assert_eq!(q.took, std::time::Duration::ZERO, "a timed-out pass says nothing about the pace");
    }

    /// The trace specs/StoreRefresh.tla found: a load starts, a commit's
    /// refresh starts after it and finishes first; the first load's older
    /// read must then be dropped.
    #[test]
    fn a_load_finishing_after_a_later_one_is_dropped() {
        let mut loads = Loads::default();
        let before_commit = loads.start(false);
        let after_commit = loads.start(false);
        assert!(loads.finish(after_commit, false));
        assert!(loads.in_flight());
        assert!(!loads.finish(before_commit, false));
        assert!(!loads.in_flight());
    }

    #[test]
    fn loads_finishing_in_order_are_all_applied() {
        let mut loads = Loads::default();
        let first = loads.start(false);
        let second = loads.start(false);
        assert!(loads.finish(first, false));
        assert!(loads.in_flight());
        assert!(loads.finish(second, false));
        assert!(!loads.in_flight());
        let third = loads.start(false);
        assert!(loads.in_flight());
        assert!(loads.finish(third, false));
        assert!(!loads.in_flight());
    }

    /// A watcher load counts as in flight (`loading`) but not for the
    /// Refresh glyph; and a watcher load that started before an
    /// operation's read and finished after it is dropped
    /// (specs/Watcher.tla, `NoStaleOverOp`).
    #[test]
    fn a_watcher_load_is_in_flight_but_not_shown() {
        let mut loads = Loads::default();
        let watcher = loads.start(true);
        assert!(loads.in_flight());
        assert_eq!(loads.shown_in_flight, 0);
        let op = loads.start(false);
        assert_eq!(loads.shown_in_flight, 1);
        assert!(loads.finish(op, false));
        assert_eq!(loads.shown_in_flight, 0);
        assert!(!loads.finish(watcher, true), "older than the op's read");
        assert!(!loads.in_flight());
    }
}
