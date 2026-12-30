//! Settings while the app runs: the values (saved as each changes),
//! whether the Settings page is shown, and what it reads off the engine
//! thread (the git version, `gh auth status`). Views read the signals and
//! call these methods; they never write the signals.

use std::path::{Path, PathBuf};
use std::time::Duration;

use nsh_core::prelude::*;

use crate::git::GitInstall;
use crate::github::SignIn;
use crate::keymap::{self, CommandId, Keymap};
use crate::settings::{Note, Page, Settings};
use crate::store::{Load, Store};
use crate::ui::theme::{Accent, zoom};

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
    /// How many times the zoom was stepped or reset (⌘=, ⌘-, ⌘0, the menu,
    /// Settings): the pill that says the new percentage shows on each.
    pub zoomed: Signal<u64>,
    /// The keys of the commands (docs/design/shortcuts.md): the defaults
    /// with the user's changes, read from `keymap.json` and saved as they
    /// change.
    pub keymap: Signal<Keymap>,
    /// A shortcut is being recorded: every window binding and menu key
    /// stands down, so the recorder hears every key.
    pub recording: Signal<bool>,
    /// The lines under the Shortcuts page's title about `keymap.json`.
    pub keymap_notes: Signal<Vec<keymap::Note>>,
    /// Where the keymap is saved; `None` keeps it in memory.
    keymap_file: Stored<Option<PathBuf>>,
    /// The file's text as last read or written: a reload of the same text
    /// changes nothing.
    keymap_seen: Stored<Option<String>>,
    /// The file could not be read: it is moved aside before the next save.
    keymap_broken: Stored<bool>,
    keymap_saving: Stored<bool>,
    /// Counts edits of the keymap: a read that began before an edit is stale.
    keymap_gen: Stored<u64>,
    keymap_dirty: Stored<bool>,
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
        let keymap_file = file.as_deref().map(keymap::file_beside);
        let (keys, seen, notes, broken) = match keymap_file.as_deref().map(keymap::read) {
            Some(keymap::Read::Text { text, parsed: keymap::Parsed::Keys { keymap, skipped } }) => {
                (keymap, Some(text), keymap::skipped_note(&skipped).map(keymap::Note::Skipped).into_iter().collect(), false)
            }
            Some(keymap::Read::Text { text, parsed: keymap::Parsed::Broken(why) }) => {
                (Keymap::default(), Some(text), vec![keymap::Note::Broken(why)], true)
            }
            _ => (Keymap::default(), None, Vec::new(), false),
        };
        let this = Self {
            keymap: signal(keys),
            recording: signal(false),
            keymap_notes: signal(notes),
            keymap_file: stored(keymap_file),
            keymap_seen: stored(seen),
            keymap_broken: stored(broken),
            keymap_saving: stored(false),
            keymap_gen: stored(0),
            keymap_dirty: stored(false),
            values: signal(settings),
            shown: signal(false),
            page: signal(Page::default()),
            note: signal(note),
            git: signal(Load::Loading),
            sign_in: signal(Load::Loading),
            checking: signal(false),
            opens: signal(0),
            closes: signal(0),
            zoomed: signal(0),
            palette_recent: signal(Vec::new()),
            file: stored(file),
            saving: stored(false),
            dirty: stored(false),
            owner: stored(Owner::current()),
        };
        this.watch_keymap();
        this
    }

    /// A value of the settings (tracked).
    pub fn get<T>(&self, f: impl FnOnce(&Settings) -> T) -> T {
        self.values.with(f)
    }

    /// The accent of the repository at `dir` shown as `name` (the folder
    /// name its tab shows): its pick, else Auto, the colour its name gives
    /// (tracked).
    pub fn accent_of(&self, dir: &Path, name: &str) -> Accent {
        #[cfg(debug_assertions)]
        if let Some(forced) = crate::shell::scene_accent() {
            return forced;
        }
        self.get(|s| s.repo_accents.get(dir.to_string_lossy().as_ref()).copied()).unwrap_or_else(|| Accent::auto(name))
    }

    /// [`Prefs::accent_of`] for the repository of `store`.
    pub fn accent_for(&self, store: Store) -> Accent {
        store.dir.with(|d| self.accent_of(d, &crate::workspace::repo_name(d)))
    }

    /// Picks `accent` for the repository at `dir`; `None` is Auto, which
    /// removes the entry.
    pub fn set_repo_accent(&self, dir: &Path, accent: Option<Accent>) {
        let key = dir.to_string_lossy().into_owned();
        self.update(|s| match accent {
            Some(a) => {
                s.repo_accents.insert(key, a);
            }
            None => {
                s.repo_accents.remove(&key);
            }
        });
    }

    /// The authors highlighted in the repository at `dir`: their e-mails,
    /// lower case (docs/design/author-highlight.md §4).
    pub fn authors_of(&self, dir: &Path) -> Vec<String> {
        self.get(|s| s.repo_authors.get(dir.to_string_lossy().as_ref()).cloned()).unwrap_or_default()
    }

    /// Saves `emails` as the authors highlighted in the repository at
    /// `dir`; none removes the entry.
    pub fn set_repo_authors(&self, dir: &Path, emails: Vec<String>) {
        let key = dir.to_string_lossy().into_owned();
        self.update(|s| {
            if emails.is_empty() {
                s.repo_authors.remove(&key);
            } else {
                s.repo_authors.insert(key, emails);
            }
        });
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

    /// Zooms to `to`, one of the steps: saved, announced to `VoiceOver` and
    /// shown in the pill, even when it is the zoom already (a press at a
    /// limit says why nothing grew). Nothing else changes: no view is
    /// remade and no repository read again.
    pub fn zoom_to(&self, to: f32) {
        let to = zoom::snap(to);
        batch(|| {
            self.update(|s| s.zoom = to);
            self.zoomed.update(|n| *n += 1);
        });
        announce_for_accessibility(format!("Zoom {}", zoom::label(to)));
    }

    /// Zooms to the step `next` finds from the zoom (`zoom::bigger`,
    /// `zoom::smaller`); at the limit it stays.
    pub fn zoom_by(&self, next: impl Fn(f32) -> Option<f32>) {
        let now = self.values.with_untracked(|s| s.zoom);
        self.zoom_to(next(now).unwrap_or(now));
    }

    /// Where `keymap.json` is kept; `None` in a run that keeps it in memory.
    pub fn keymap_path(&self) -> Option<PathBuf> {
        self.keymap_file.with(|f| f.clone())
    }

    /// The keymap as it is now, a copy changed by `f` and saved; the
    /// notes about the file are replaced by what saving says. Nothing
    /// changes when `f` leaves it as it was.
    pub fn edit_keymap(&self, f: impl FnOnce(&mut Keymap)) {
        let mut next = self.keymap.get_untracked();
        f(&mut next);
        if self.keymap.with_untracked(|k| *k == next) {
            return;
        }
        self.keymap_gen.with(|g| *g += 1);
        self.keymap.set(next);
        self.save_keymap();
    }

    /// Writes the keymap, one save at a time (as [`Prefs::update`] does);
    /// a broken file is kept as `keymap.json.bak` first.
    fn save_keymap(&self) {
        let Some(file) = self.keymap_file.with(|f| f.clone()) else { return };
        if self.keymap_saving.get() {
            self.keymap_dirty.replace(true);
            return;
        }
        self.keymap_saving.replace(true);
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                loop {
                    this.keymap_dirty.replace(false);
                    let keys = this.keymap.get_untracked();
                    let moved = this.keymap_broken.get();
                    let file = file.clone();
                    let saved = blocking(move || {
                        if moved {
                            let _ = std::fs::rename(&file, file.with_extension("json.bak"));
                        }
                        keymap::save(&file, &keys)
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                    // Whatever was written is what the file holds now, even
                    // when another save follows.
                    if let Ok(text) = &saved {
                        this.keymap_seen.replace(Some(text.clone()));
                    }
                    if this.keymap_dirty.get() {
                        continue;
                    }
                    this.keymap_saving.replace(false);
                    batch(|| match saved {
                        Ok(text) => {
                            this.keymap_seen.replace(Some(text));
                            this.keymap_notes.set(if moved { vec![keymap::Note::Backup] } else { Vec::new() });
                            this.keymap_broken.replace(false);
                        }
                        Err(reason) => this.keymap_notes.set(vec![keymap::Note::SaveFailed(reason)]),
                    });
                    break;
                }
            })
        });
    }

    /// Reads `keymap.json` again every 2 s while the app runs: a hand edit
    /// is in use at once. Parsed off the main thread; the old keys stay
    /// until the new ones replace them in one step. A file with the text
    /// last read or written changes nothing, a broken one keeps the last
    /// keys (and is left alone), a deleted one is the defaults.
    fn watch_keymap(&self) {
        let Some(file) = self.keymap_file.with(|f| f.clone()) else { return };
        let this = *self;
        let owner = self.owner.with(|o| *o);
        drop(set_interval(Duration::from_secs(2), move || {
            // A save is running or waiting: its text is newer than the file.
            if this.keymap_saving.get() {
                return;
            }
            let file = file.clone();
            let began = this.keymap_gen.get();
            owner.run(|| {
                spawn(async move {
                    let Ok(read) = blocking(move || keymap::read(&file)).await else { return };
                    if this.keymap_saving.get() || this.keymap_gen.get() != began {
                        return;
                    }
                    this.apply_read(read);
                })
            });
        }));
    }

    /// Takes what a read of the file found (see [`Prefs::watch_keymap`]).
    pub fn apply_read(&self, read: keymap::Read) {
        let seen = self.keymap_seen.with(|s| s.clone());
        match read {
            keymap::Read::Missing => {
                if seen.is_none() {
                    return;
                }
                self.keymap_seen.replace(None);
                self.keymap_broken.replace(false);
                batch(|| {
                    self.keymap.set(Keymap::default());
                    self.keymap_notes.set(Vec::new());
                });
            }
            keymap::Read::Text { text, parsed } => {
                if seen.as_deref() == Some(text.as_str()) {
                    return;
                }
                self.keymap_seen.replace(Some(text));
                match parsed {
                    keymap::Parsed::Keys { keymap, skipped } => {
                        self.keymap_broken.replace(false);
                        batch(|| {
                            if self.keymap.with_untracked(|k| *k != keymap) {
                                self.keymap.set(keymap);
                            }
                            self.keymap_notes.set(keymap::skipped_note(&skipped).map(keymap::Note::Skipped).into_iter().collect());
                        });
                    }
                    keymap::Parsed::Broken(why) => {
                        self.keymap_broken.replace(true);
                        self.keymap_notes.set(vec![keymap::Note::Broken(why)]);
                    }
                }
            }
        }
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

/// The key `id` has now, as a hint writes it (`⇧⌘F`); `None` when it has
/// none (tracked: a tooltip that follows the keymap).
pub fn shortcut_label(id: CommandId) -> Option<String> {
    prefs().keymap.with(|k| k.first(id)).map(keymap::chord_label)
}

/// `words` and the key of `id` in parentheses (`Fetch (⇧⌘F)`), or the words
/// alone while it has none (tracked).
pub fn hinted(words: &str, id: CommandId) -> String {
    match shortcut_label(id) {
        Some(key) => format!("{words} ({key})"),
        None => words.to_owned(),
    }
}

pub fn prefs() -> Prefs {
    use_context::<Prefs>().expect("the root provides the settings")
}
