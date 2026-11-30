//! The open repositories: one [`Store`] each, the one shown, and the list
//! remembered between launches. The window shows the active repository;
//! the tabs down its left edge switch between them.

use std::path::{Path, PathBuf};

use nsh_core::prelude::*;

use crate::store::Store;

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
}

/// What the workspace file holds: the paths, in tab order, and the one shown.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Saved {
    pub repos: Vec<PathBuf>,
    pub active: Option<usize>,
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
        let at = match self.repos.iter().position(|r| *r == dir) {
            Some(i) => i,
            None => {
                self.repos.push(dir);
                self.repos.len() - 1
            }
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

    pub fn show(&self, id: u64) {
        self.active.set(Some(id));
        if let Some(repo) = self.get(id) {
            // A tab's first showing reads it; back to a tab, what changed
            // on disk meanwhile shows (specs/LazyTabs.tla, `Show`).
            repo.store.shown();
        }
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
            self.active.set(next);
            // The tab shown in its place may never have been shown: it
            // reads now (specs/LazyTabs.tla, `Close`).
            if let Some(repo) = next.and_then(|id| self.get(id)) {
                repo.store.shown();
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
        spawn(async move {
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
        Saved { repos, active }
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
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}

