//! The open repositories: one [`Store`] each, the one shown, the list
//! remembered between launches and the repositories opened recently. The
//! window shows the active repository; the tabs down its left edge switch
//! between them.

use std::path::{Path, PathBuf};

use nsh_core::prelude::*;

use crate::store::{Store, slide};

/// An open repository.
#[derive(Clone, Copy)]
pub struct Repo {
    /// Stable for the tab's life: what the tabs key by.
    pub id: u64,
    pub store: Store,
}

/// Tabs are the same tab when their ids are.
impl PartialEq for Repo {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Clone, Copy)]
pub struct Workspace {
    pub repos: Signal<Vec<Repo>>,
    /// The id of the repository shown.
    pub active: Signal<Option<u64>>,
    next_id: Stored<u64>,
    /// Where the list is saved; `None` keeps it in memory (tests).
    file: Stored<Option<PathBuf>>,
    /// The app's root: stores are made under it, so a repository's state
    /// lives until its tab closes, whatever was showing when it opened.
    owner: Stored<Owner>,
    /// A save of the list is running: one at a time, off the engine
    /// thread, each writing the list as it is then (the pattern of
    /// specs/SettingsSave.tla, `Serial`).
    saving: Stored<bool>,
    /// The list changed while a save ran: it saves once more when done.
    dirty: Stored<bool>,
    /// The repositories opened or shown recently, newest first (canonical
    /// paths, at most [`RECENT_MAX`]).
    pub recent: Signal<Vec<PathBuf>>,
    /// The Open repository step: the recent repositories it lists while
    /// it is shown.
    pub recents: Signal<Option<Vec<Recent>>>,
    /// Whether the "Clone from GitHub" dialog is open.
    pub cloning: Signal<bool>,
    /// Folders shown or opened, waiting to be put first in `recent`: one
    /// task resolves them in order, off the engine thread.
    noting: Stored<Vec<PathBuf>>,
    noting_busy: Stored<bool>,
}

/// What the workspace file holds: the paths, in tab order, the one shown,
/// and the repositories opened recently (canonical paths, newest first).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Saved {
    pub repos: Vec<PathBuf>,
    pub active: Option<usize>,
    /// A file from before the list was kept has none.
    #[serde(default)]
    pub recent: Vec<PathBuf>,
}

/// How many recently opened repositories are kept.
pub const RECENT_MAX: usize = 12;

/// `recent` with `dir` (a canonical path) first, listed once, at most
/// [`RECENT_MAX`] long.
pub fn remember(recent: &[PathBuf], dir: &Path) -> Vec<PathBuf> {
    std::iter::once(dir.to_path_buf()).chain(recent.iter().filter(|r| r.as_path() != dir).cloned()).take(RECENT_MAX).collect()
}

/// The folder name a repository's tab shows: what its Auto accent is
/// picked from.
pub fn repo_name(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `dir` with its links resolved, or as it is when it cannot be (gone).
pub fn canonical(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// A recently opened repository, as the Open repository step lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recent {
    /// Its canonical path.
    pub dir: PathBuf,
    /// The tab it is open in, if it is.
    pub tab: Option<u64>,
}

impl Saved {
    pub fn read(file: &Path) -> Self {
        std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Writes the whole file: a temporary file first, renamed over the old
    /// one (as `Settings::save`), so a quit, kill or crash mid-write leaves
    /// the old list or the new one, never an empty or cut file
    /// (specs/WorkspaceSaveQuit.tla, `Atomic`).
    /// Whether the list reached the disk: written in full to a temporary
    /// file, synced, then renamed over `file`.
    pub fn write(&self, file: &Path) -> bool {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(json) = serde_json::to_string_pretty(self) else { return false };
        let temp = file.with_extension("json.tmp");
        write_synced(&temp, json.as_bytes()).is_ok() && std::fs::rename(&temp, file).is_ok()
    }

    /// [`Saved::write`], unless a list taken later (a higher `seq`) has
    /// already been written to `file`. One write at a time per process, so
    /// the save task's write and the one at quit never share the temporary
    /// file, and an older list never lands over a newer one.
    fn write_newest(&self, file: &Path, seq: u64) {
        static WRITTEN: std::sync::Mutex<Vec<(PathBuf, u64)>> = std::sync::Mutex::new(Vec::new());
        let mut written = WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let at = written.iter().position(|(f, _)| f == file);
        if at.is_some_and(|i| written[i].1 > seq) {
            return;
        }
        // A failed write is not the newest written: an older list may still land.
        if !self.write(file) {
            return;
        }
        match at {
            Some(i) => written[i].1 = seq,
            None => written.push((file.to_owned(), seq)),
        }
    }

    /// `dir` added (or found) and made the one shown.
    pub fn with(mut self, dir: PathBuf) -> Self {
        let at = if let Some(i) = self.repos.iter().position(|r| *r == dir) {
            i
        } else {
            self.repos.push(dir);
            self.repos.len() - 1
        };
        self.active = Some(at);
        self
    }
}

/// The workspace file, in the user's Application Support folder.
pub fn default_file() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support/githago/workspace.json"))
}

/// Whether `dir` is inside a git work tree.
pub fn is_repository(dir: &Path) -> bool {
    std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Normalizes a GitHub shorthand (`owner/repo`) or git URL into
/// `(clone_url, repository_folder_name)`.
pub fn normalize_clone_source(input: &str) -> Option<(String, String)> {
    let raw = input.trim();
    if raw.is_empty() || raw.chars().any(char::is_whitespace) {
        return None;
    }
    let url = if raw.contains("://") || raw.starts_with("git@") {
        raw.to_owned()
    } else {
        // Accept `owner/repo` or `github.com/owner/repo`.
        let stripped = raw.strip_prefix("github.com/").unwrap_or(raw).trim_matches('/');
        let mut parts = stripped.split('/');
        let owner = parts.next()?;
        let repo = parts.next()?;
        if owner.is_empty() || repo.is_empty() || parts.next().is_some() {
            return None;
        }
        let repo_clean = repo.strip_suffix(".git").unwrap_or(repo);
        if repo_clean.is_empty() {
            return None;
        }
        format!("https://github.com/{owner}/{repo_clean}.git")
    };
    let tail = url.trim_end_matches('/').rsplit(['/', ':']).next()?;
    let name = tail.strip_suffix(".git").unwrap_or(tail).to_owned();
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    Some((url, name))
}

/// Clones `url` into `dest` using `git clone`.
pub fn clone_repository(url: &str, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        return Err(format!("Destination already exists: {}", dest.display()));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = std::process::Command::new("git").args(["clone", "--", url]).arg(dest).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(if err.is_empty() { "git clone failed.".to_owned() } else { err })
    }
}

/// Default parent folder for cloning repositories (`~/git` if it exists, else `~`).
pub fn default_clone_parent() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let git_dir = home.join("git");
    if git_dir.is_dir() { git_dir } else { home }
}

impl Workspace {
    /// The workspace of `saved`, saved to `file` as it changes.
    pub fn new(saved: Saved, file: Option<PathBuf>) -> Self {
        let this = Self {
            repos: signal_with(Vec::new(), SignalEquals::Never),
            active: signal(None),
            next_id: stored(1),
            file: stored(file),
            owner: stored(Owner::current()),
            saving: stored(false),
            dirty: stored(false),
            recent: signal(saved.recent),
            recents: signal(None),
            cloning: signal(false),
            noting: stored(Vec::new()),
            noting_busy: stored(false),
        };
        for dir in saved.repos {
            this.add(dir);
        }
        let ids = this.repos.with_untracked(|r| r.iter().map(|r| r.id).collect::<Vec<_>>());
        let active = saved.active.and_then(|i| ids.get(i).copied()).or(ids.first().copied());
        this.active.set(active);
        // Only the tab shown reads its repository now; the others wait
        // until they are shown (specs/LazyTabs.tla, `Launch`).
        if let Some(repo) = active.and_then(|id| this.get(id)) {
            repo.store.shown();
            this.note_recent(repo.store.dir.with(|d| d.clone()));
        }
        // As the app quits, the list is written once more as it is then:
        // a change whose save had not run yet is kept, and a save task cut
        // off by the quit loses nothing (specs/WorkspaceSaveQuit.tla,
        // `QuitWrite`). The engine waits for it `QUIT_TIMEOUT` at most;
        // past that the file holds the previous whole list.
        nsh_core::element::desktop::on_app_quit(move || {
            let last = this.file.with(|f| f.clone()).map(|file| (this.saved(), next_seq(), file));
            async move {
                if let Some((saved, seq, file)) = last {
                    let _ = blocking(move || saved.write_newest(&file, seq)).await;
                }
            }
        });
        this
    }

    fn add(&self, dir: PathBuf) -> u64 {
        let id = self.next_id.with(|n| {
            *n += 1;
            *n
        });
        let owner = self.owner.with(|o| *o);
        // Nothing is read until the tab is shown (`Store::shown`).
        let store = owner.run(|| Store::new(dir));
        self.repos.update(|r| r.push(Repo { id, store }));
        id
    }

    /// Opens `dir` (or shows it, if it is open already).
    pub fn open(&self, dir: PathBuf) {
        let open = self.repos.with_untracked(|r| r.iter().find(|r| r.store.dir.with(|d| *d == dir)).map(|r| r.id));
        let id = open.unwrap_or_else(|| self.add(dir));
        self.show(id);
    }

    /// The rail's fill is about to slide to another tab (the first read of
    /// a tab shown now waits for its end, `store::slide`). None under
    /// reduced motion, where the fill jumps.
    fn slides() {
        if reduce_motion() {
            slide::none();
        } else {
            slide::begin();
        }
    }

    pub fn show(&self, id: u64) {
        if self.active.get_untracked() != Some(id) {
            Self::slides();
        }
        #[cfg(debug_assertions)]
        crate::rail_probe::press(id, self.get(id).is_some_and(|r| r.store.loaded.get_untracked()));
        self.active.set(Some(id));
        if let Some(repo) = self.get(id) {
            // A tab's first showing reads it; back to a tab, what changed
            // on disk meanwhile shows (specs/LazyTabs.tla, `Show`).
            repo.store.shown();
            self.note_recent(repo.store.dir.with(|d| d.clone()));
        }
        self.save();
    }

    /// Runs `work` under the app's root, so it outlives what started it
    /// (the Open repository step, closed as a row of it is chosen).
    fn task(&self, work: impl std::future::Future<Output = ()> + 'static) {
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(work);
        });
    }

    /// Puts `dir` first among the recent repositories, once its links are
    /// resolved off the engine thread; folders noted meanwhile follow in
    /// the order they were noted, and the list is saved after each.
    fn note_recent(&self, dir: PathBuf) {
        self.noting.with(|q| q.push(dir));
        if self.noting_busy.replace(true) {
            return;
        }
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                loop {
                    let next = this.noting.with(|q| (!q.is_empty()).then(|| q.remove(0)));
                    let Some(dir) = next else {
                        this.noting_busy.replace(false);
                        break;
                    };
                    let resolved = blocking({
                        let dir = dir.clone();
                        move || canonical(&dir)
                    })
                    .await
                    .unwrap_or(dir);
                    if this.recent.with_untracked(|r| r.first() != Some(&resolved)) {
                        this.recent.update(|r| *r = remember(r, &resolved));
                        this.save();
                    }
                }
            })
        });
    }

    /// Open repository (the rail's row, ⌘O): the step listing the recent
    /// repositories, their folders looked at off the engine thread (one
    /// gone is dropped from the list), those open in a tab marked; with
    /// none to reopen (none, or each open already), the folder picker.
    /// Asked again while the step is shown, it closes it.
    pub fn ask_open(&self) {
        if self.recents.with_untracked(Option::is_some) {
            self.recents.set(None);
            return;
        }
        let recent = self.recent.get_untracked();
        if recent.is_empty() {
            self.pick();
            return;
        }
        let tabs: Vec<(u64, PathBuf)> = self.repos.with_untracked(|r| r.iter().map(|r| (r.id, r.store.dir.with(|d| d.clone()))).collect());
        let this = *self;
        self.task(async move {
            let found = blocking(move || {
                let open: Vec<(u64, PathBuf)> = tabs.into_iter().map(|(id, d)| (id, canonical(&d))).collect();
                recent
                    .into_iter()
                    .map(|dir| {
                        let tab = open.iter().find(|(_, d)| *d == dir).map(|(id, _)| *id);
                        (dir.is_dir(), Recent { dir, tab })
                    })
                    .collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            let gone: Vec<PathBuf> = found.iter().filter(|(here, _)| !here).map(|(_, r)| r.dir.clone()).collect();
            let listed: Vec<Recent> = found.into_iter().filter_map(|(here, r)| here.then_some(r)).collect();
            if !gone.is_empty() {
                this.recent.update(|r| r.retain(|d| !gone.contains(d)));
                this.save();
            }
            // The step shows whenever there are recents, open ones too
            // (choosing one shows its tab); with none, the picker.
            if listed.is_empty() {
                this.pick();
            } else {
                this.recents.set(Some(listed));
            }
        });
    }

    /// Closes the Open repository step.
    pub fn close_recents(&self) {
        if self.recents.with_untracked(Option::is_some) {
            self.recents.set(None);
        }
    }

    /// Opens the Clone from GitHub dialog.
    pub fn ask_clone(&self) {
        self.close_recents();
        self.cloning.set(true);
    }

    /// Closes the Clone from GitHub dialog.
    pub fn close_clone(&self) {
        self.cloning.set(false);
    }

    /// Opens the recent repository `dir`, or shows its tab if it is open;
    /// a folder gone or no longer a repository is dropped from the list
    /// and the active repository's error line says so.
    pub fn open_recent(&self, dir: PathBuf) {
        let tabs: Vec<(u64, PathBuf)> = self.repos.with_untracked(|r| r.iter().map(|r| (r.id, r.store.dir.with(|d| d.clone()))).collect());
        let this = *self;
        self.task(async move {
            let found = blocking({
                let dir = dir.clone();
                move || {
                    let tab = tabs.into_iter().find(|(_, d)| canonical(d) == dir).map(|(id, _)| id);
                    (tab, is_repository(&dir))
                }
            })
            .await;
            match found {
                Ok((Some(id), _)) if this.get(id).is_some() => this.show(id),
                Ok((_, true)) => this.open(dir),
                _ => {
                    this.recent.update(|r| r.retain(|d| *d != dir));
                    this.save();
                    if let Some(repo) = this.current() {
                        repo.store.error.set(Some(format!("{} is no longer a git repository.", dir.display()).into()));
                    }
                }
            }
        });
    }

    /// File ▸ Open Recent ▸ Clear Menu.
    pub fn clear_recent(&self) {
        self.recent.set(Vec::new());
        self.save();
    }

    /// Closes tab `id`; the one after it (or before) is shown.
    pub fn close(&self, id: u64) {
        let ids = self.repos.with_untracked(|r| r.iter().map(|r| r.id).collect::<Vec<_>>());
        let Some(at) = ids.iter().position(|i| *i == id) else { return };
        if let Some(repo) = self.get(id) {
            // A background fetch running for it is stopped and drops
            // its result.
            repo.store.mark_closed();
        }
        self.repos.update(|r| {
            r.remove(at);
        });
        if self.active.get_untracked() == Some(id) {
            let next = ids.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| ids.get(i))).copied();
            // The tab after it takes its place in the rail: the fill stays,
            // so there is no slide (the one before it is a step up).
            if ids.get(at + 1).is_none() {
                Self::slides();
            }
            self.active.set(next);
            // The tab shown in its place may never have been shown: it
            // reads now (specs/LazyTabs.tla, `Close`).
            if let Some(repo) = next.and_then(|id| self.get(id)) {
                repo.store.shown();
                self.note_recent(repo.store.dir.with(|d| d.clone()));
            }
        }
        self.save();
    }

    pub fn get(&self, id: u64) -> Option<Repo> {
        self.repos.with_untracked(|r| r.iter().find(|r| r.id == id).copied())
    }

    /// The repository shown (tracked).
    pub fn current(&self) -> Option<Repo> {
        let id = self.active.get()?;
        self.repos.with(|r| r.iter().find(|r| r.id == id).copied())
    }

    /// Shows the `n`th tab (from 0), if there is one.
    pub fn show_nth(&self, n: usize) {
        if let Some(id) = self.repos.with_untracked(|r| r.get(n).map(|r| r.id)) {
            self.show(id);
        }
    }

    /// Asks for a folder and opens it, telling the active repository's
    /// error line when it is not a repository.
    pub fn pick(&self) {
        let this = *self;
        self.task(async move {
            let Ok(Some(paths)) = pick_paths(nsh_core::file_dialog::OpenDialog::folders()).await else { return };
            for dir in paths {
                let dir = blocking({
                    let dir = dir.clone();
                    move || is_repository(&dir).then_some(dir)
                })
                .await
                .ok()
                .flatten();
                match dir {
                    Some(dir) => this.open(dir),
                    None => {
                        if let Some(repo) = this.current() {
                            repo.store.error.set(Some("That folder is not a git repository.".into()));
                        }
                    }
                }
            }
        });
    }

    /// The list as it is now.
    fn saved(&self) -> Saved {
        let (repos, active) = self.repos.with_untracked(|r| {
            let active = self.active.get_untracked();
            (r.iter().map(|r| r.store.dir.with(|d| d.clone())).collect::<Vec<_>>(), r.iter().position(|r| Some(r.id) == active))
        });
        Saved { repos, active, recent: self.recent.get_untracked() }
    }

    /// Saves the list off the engine thread. One save runs at a time (they
    /// write the same file); a change made meanwhile marks the list dirty,
    /// and the running save writes it again as it is then, so the file
    /// ends with the newest list (as `Prefs::update` does).
    fn save(&self) {
        let Some(file) = self.file.with(|f| f.clone()) else { return };
        if self.saving.with(|s| *s) {
            self.dirty.replace(true);
            return;
        }
        self.saving.replace(true);
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                loop {
                    this.dirty.replace(false);
                    let (saved, seq) = (this.saved(), next_seq());
                    let file = file.clone();
                    let _ = blocking(move || saved.write_newest(&file, seq)).await;
                    if !this.dirty.with(|d| *d) {
                        this.saving.replace(false);
                        break;
                    }
                }
            })
        });
    }
}

/// The order lists are taken in (on the engine thread), for
/// [`Saved::write_newest`].
fn next_seq() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub fn workspace() -> Workspace {
    use_context::<Workspace>().expect("the root provides the workspace")
}

/// `bytes` written to `path` and synced to the disk, so a rename after it
/// never leaves an empty file behind a power loss.
pub(crate) fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_clone_source_handles_shorthand_and_urls() {
        assert_eq!(
            normalize_clone_source("octocat/hello-world"),
            Some(("https://github.com/octocat/hello-world.git".to_owned(), "hello-world".to_owned()))
        );
        assert_eq!(
            normalize_clone_source("https://github.com/octocat/hello-world.git"),
            Some(("https://github.com/octocat/hello-world.git".to_owned(), "hello-world".to_owned()))
        );
        assert_eq!(
            normalize_clone_source("git@github.com:octocat/hello-world.git"),
            Some(("git@github.com:octocat/hello-world.git".to_owned(), "hello-world".to_owned()))
        );
        assert_eq!(normalize_clone_source(""), None);
        assert_eq!(normalize_clone_source("not a url"), None);
    }

    #[test]
    fn saved_lists_round_trip() {
        let file = std::env::temp_dir().join(format!("githago-ws-{}/workspace.json", std::process::id()));
        let saved = Saved::default().with("/a".into()).with("/b".into()).with("/a".into());
        assert_eq!(saved.repos, [PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(saved.active, Some(0));
        assert!(saved.write(&file));
        assert_eq!(Saved::read(&file), saved);
        assert!(!file.with_extension("json.tmp").exists(), "renamed over");
        // An older list taken before a newer one was written is not written.
        let newer = saved.clone().with("/c".into());
        newer.write_newest(&file, 20);
        saved.write_newest(&file, 10);
        assert_eq!(Saved::read(&file), newer);
        assert_eq!(Saved::read(Path::new("/nonexistent/x.json")), Saved::default());
        // A file from before the recent list was kept still reads.
        std::fs::write(&file, r#"{ "repos": ["/a"], "active": 0 }"#).unwrap();
        assert_eq!(Saved::read(&file), Saved { repos: vec!["/a".into()], active: Some(0), recent: Vec::new() });
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn the_recent_list_puts_the_newest_first_once_and_keeps_twelve() {
        let mut recent = Vec::new();
        for n in 0..15 {
            recent = remember(&recent, Path::new(&format!("/r{n}")));
        }
        assert_eq!(recent.len(), RECENT_MAX);
        assert_eq!(recent[0], PathBuf::from("/r14"));
        assert_eq!(recent[RECENT_MAX - 1], PathBuf::from("/r3"));
        let again = remember(&recent, Path::new("/r10"));
        assert_eq!(again.len(), RECENT_MAX);
        assert_eq!(again[0], PathBuf::from("/r10"));
        assert_eq!(again.iter().filter(|r| r.as_path() == Path::new("/r10")).count(), 1);
        assert_eq!(again[1], PathBuf::from("/r14"));
    }
}
