//! Settings while the app runs: the values (saved as each changes),
//! whether the Settings page is shown, and what it reads off the engine
//! thread (the git version, `gh auth status`). Views read the signals and
//! call these methods; they never write the signals.

use std::path::PathBuf;

use nsh_core::prelude::*;

use crate::git::GitInstall;
use crate::github::SignIn;
use crate::settings::{Note, Page, Settings};
use crate::store::Load;

#[derive(Clone, Copy)]
pub struct Prefs {
    pub values: Signal<Settings>,
    /// The Settings page is shown, over the repository.
    pub shown: Signal<bool>,
    /// The page of Settings shown: the last one chosen, which ⌘, opens
    /// again (kept for the session).
    pub page: Signal<Page>,
    /// The line under the page's title: a broken file, a failed save.
    pub note: Signal<Option<Note>>,
    /// The git githago runs (`None` inside: not found).
    pub git: Signal<Load<Option<GitInstall>>>,
    /// The GitHub CLI's sign-in.
    pub sign_in: Signal<Load<SignIn>>,
    /// `gh auth status` is being asked again (Check again).
    pub checking: Signal<bool>,
    /// How many times Settings was opened or asked to take the keyboard.
    pub opens: Signal<u64>,
    /// How many times Settings was closed by Escape, ⌘W or its Close: the
    /// keyboard goes back to the rail's Settings row.
    pub closes: Signal<u64>,
    /// What was last chosen from the command palette, newest first, at
    /// most five ids (`command:Fetch`, `tab:<path>`, `branch:<name>`,
    /// `commit:<id>`): its RECENT group. Kept for the session; ids that no
    /// longer name anything are dropped as the palette lists them.
    pub palette_recent: Signal<Vec<String>>,
    /// Where the values are saved; `None` keeps them in memory.
    file: Stored<Option<PathBuf>>,
    /// A save is running: one at a time, since every save writes the same
    /// temporary file and renames it (specs/SettingsSave.tla, Serial).
    saving: Stored<bool>,
    /// The values changed while a save ran: it saves once more when done.
    dirty: Stored<bool>,
    owner: Stored<Owner>,
}

impl Prefs {
    pub fn new(settings: Settings, note: Option<Note>, file: Option<PathBuf>) -> Self {
        Self {
            values: signal(settings),
            shown: signal(false),
            page: signal(Page::default()),
            note: signal(note),
            git: signal(Load::Loading),
            sign_in: signal(Load::Loading),
            checking: signal(false),
            opens: signal(0),
            closes: signal(0),
            palette_recent: signal(Vec::new()),
            file: stored(file),
            saving: stored(false),
            dirty: stored(false),
            owner: stored(Owner::current()),
        }
    }

    /// A value of the settings (tracked).
    pub fn get<T>(&self, f: impl FnOnce(&Settings) -> T) -> T {
        self.values.with(f)
    }

    /// Changes the settings and saves them; a failed save keeps the value
    /// for this run and says why under the page's title.
    ///
    /// One save runs at a time. A change made while one runs only marks
    /// the values dirty; the running save, once done, saves the values as
    /// they are then, until none changed meanwhile. Only that newest save
    /// sets the note.
    pub fn update(&self, f: impl FnOnce(&mut Settings)) {
        let mut next = self.values.get_untracked();
        f(&mut next);
        if self.values.with_untracked(|v| *v == next) {
            return;
        }
        self.values.set(next);
        let Some(file) = self.file.with(|f| f.clone()) else { return };
        if self.saving.get() {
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
                    let values = this.values.get_untracked();
                    let file = file.clone();
                    let saved = blocking(move || values.save(&file)).await.unwrap_or_else(|e| Err(e.to_string()));
                    if this.dirty.get() {
                        continue;
                    }
                    this.saving.replace(false);
                    this.note.set(saved.err().map(Note::SaveFailed));
                    break;
                }
            })
        });
    }

    /// Shows Settings (⌘,, the menu, the rail): it takes the keyboard, and
    /// reads the git version and the sign-in again.
    pub fn open(&self) {
        batch(|| {
            self.opens.update(|n| *n += 1);
            self.shown.set(true);
        });
        self.check_git();
        self.check_sign_in();
    }

    /// Shows `page` of Settings (its list: a press, ↑ or ↓).
    pub fn show_page(&self, page: Page) {
        if self.page.get_untracked() != page {
            self.page.set(page);
        }
    }

    /// Escape, ⌘W, Close settings: the keyboard goes back to the rail.
    pub fn close(&self) {
        if self.shown.get_untracked() {
            batch(|| {
                self.closes.update(|n| *n += 1);
                self.shown.set(false);
            });
        }
    }

    /// Leaves for a tab (a press on it, ⌘1 …), which keeps the keyboard.
    pub fn leave(&self) {
        self.shown.set(false);
    }

    fn check_git(&self) {
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let found = blocking(GitInstall::find).await;
                this.git.set(found.map_or_else(|e| Load::Failed(e.to_string().into()), Load::Ready));
            })
        });
    }

    /// Asks `gh auth status` (Check again): the last answer stays,
    /// dimmed, until the new one comes.
    pub fn check_sign_in(&self) {
        if self.checking.get_untracked() {
            return;
        }
        let this = *self;
        self.checking.set(true);
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let status = blocking(SignIn::check).await;
                batch(|| {
                    this.checking.set(false);
                    this.sign_in.set(status.map_or_else(|e| Load::Failed(e.to_string().into()), Load::Ready));
                });
            })
        });
    }
}

pub fn prefs() -> Prefs {
    use_context::<Prefs>().expect("the root provides the settings")
}
