//! The history search (docs/design/finding-things.md, sections 5 and 9;
//! specs/HistorySearch.tla): its query, the generation each run takes, the
//! git it stops, and the results it shows. Searching writes nothing, so it
//! never takes the busy gate.

use std::sync::Arc;
use std::time::Duration;

use nsh_core::prelude::*;

use super::Store;
use crate::find::{self, Author, Branches, Query, Scope};
use crate::git::{self, Commit, Stop};
use crate::ui::controls::glide;
use crate::ui::theme::motion;

/// How long typing must pause before a search runs: behaviour, not motion
/// (it equals `motion::REVEAL_DELAY` only by coincidence).
pub const SEARCH_DEBOUNCE: Duration = Duration::from_millis(150);

/// What the history lists while a search shows: its commits, in history
/// order, of one generation.
#[derive(Clone, PartialEq, Debug)]
pub struct Results {
    /// The run they came from: only the newest run's land
    /// (specs/HistorySearch.tla, `NewestLands`, `NoStaleLand`).
    pub generation: u64,
    /// What was searched.
    pub query: Query,
    pub commits: Vec<Commit>,
    /// Older matches may follow (a page more as the list nears its end).
    pub more: bool,
    /// A sha query's whole id list, in history order: its next pages read
    /// from it and run no search again.
    pub ids: Option<Arc<Vec<String>>>,
}

/// The runs' bookkeeping (specs/HistorySearch.tla's `gen`, `running`).
#[derive(Default)]
struct Run {
    /// The generation the newest run took.
    generation: u64,
    /// Stops the newest run's git (its page, its count, its next page):
    /// a newer run stops it, so at most the newest runs and one being
    /// stopped (`BoundedRunning`).
    stop: Option<Stop>,
    /// Bumped by each keystroke: a debounce whose keystroke is not the
    /// last does nothing.
    typed: u64,
    /// A page of the shown results is being read.
    paging: bool,
    /// A count that landed before its page: (generation, count).
    count: Option<(u64, usize)>,
    /// The list reached its end while a sha search's id list was still
    /// being read: the next page is asked for as it lands.
    want_page: bool,
}

/// The search band's state.
#[derive(Clone, Copy)]
pub struct Search {
    /// The band shows.
    pub open: Signal<bool>,
    /// What the field holds.
    pub query: Signal<String>,
    /// What the field searches; the last one used this session.
    pub scope: Signal<Scope>,
    pub branches: Signal<Branches>,
    pub author: Signal<Option<Author>>,
    /// The results on screen; `None` lists the history itself.
    pub shown: Signal<Option<Results>>,
    /// How many of the shown results' query match in all, once
    /// `rev-list --count` has answered; `None` while nothing is shown. Its
    /// own signal, so the list and the graph do not rerun as it lands.
    pub count: Signal<Option<usize>>,
    /// A run is under way.
    pub searching: Signal<bool>,
    /// Why the last run failed (git's first line): the list keeps the
    /// results it had.
    pub error: Signal<Option<SharedString>>,
    /// Bumped to give the field the keyboard.
    pub focus: Signal<u64>,
    /// The field has the keyboard (⌘F there closes the band).
    pub field_focused: Stored<bool>,
    run: Stored<Run>,
    /// The ids each branch scope walks, for a sha search (dropped with the
    /// tab).
    shas: Stored<find::Shas>,
}

impl Search {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            query: signal(String::new()),
            scope: signal(Scope::Message),
            branches: signal(Branches::All),
            author: signal(None),
            shown: signal_with(None, SignalEquals::Never),
            count: signal(None),
            searching: signal(false),
            error: signal(None),
            focus: signal(0),
            field_focused: stored(false),
            run: stored(Run::default()),
            shas: stored(find::Shas::default()),
        }
    }

    /// The query the band holds now (untracked).
    pub fn query_now(&self) -> Query {
        Query {
            scope: self.scope.get_untracked(),
            text: self.query.get_untracked(),
            branches: self.branches.get_untracked(),
            author: self.author.get_untracked(),
        }
    }

    /// The query the band holds (tracked).
    pub fn query(&self) -> Query {
        Query { scope: self.scope.get(), text: self.query.get(), branches: self.branches.get(), author: self.author.get() }
    }

    /// A new generation: the older run's git is stopped
    /// (specs/HistorySearch.tla, `Run`, `Kill`).
    fn next(&self) -> (u64, Stop) {
        let stop = Stop::default();
        self.run.with(|r| {
            r.generation += 1;
            r.paging = false;
            r.count = None;
            r.want_page = false;
            if let Some(old) = r.stop.replace(stop.clone()) {
                old.stop();
            }
            (r.generation, stop)
        })
    }

    fn is_newest(&self, generation: u64) -> bool {
        self.run.with(|r| r.generation == generation)
    }
}

/// The first non-empty line of git's message.
fn first_line(e: &str) -> SharedString {
    e.lines().find(|l| !l.trim().is_empty()).unwrap_or("The search failed").trim().to_owned().into()
}

impl Store {
    /// Opens the search band (⌘F, the toolbar's Search, the palette): the
    /// history glides down and the field takes the keyboard.
    pub fn open_search(&self) {
        let s = self.search();
        if !s.open.get_untracked() {
            glide(motion::BASE);
            s.open.set(true);
            self.prefetch_shas();
        }
        s.focus.update(|n| *n += 1);
    }

    /// The sha indexes, aimed at the repository as the snapshot shows it
    /// (a build walks exactly those tips).
    fn shas(&self) -> find::Shas {
        let shas = self.search().shas.with(|x| x.clone());
        self.snapshot.with_untracked(|snap| shas.retarget(snap));
        shas
    }

    /// Starts reading the ids of the band's branch scope in the background
    /// (off the engine thread, nothing on screen), so a sha query finds
    /// them ready.
    fn prefetch_shas(&self) {
        let s = self.search();
        let (shas, branches, root) = (self.shas(), s.branches.get_untracked(), self.root());
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let _ = blocking(move || shas.ensure(&root, branches, &Stop::default())).await;
            })
        });
    }

    /// Opens the band searching `text` in `scope` at once (the palette's
    /// HISTORY row, a sha to go to).
    pub fn search_for(&self, scope: Scope, text: String) {
        self.open_search();
        let s = self.search();
        batch(|| {
            s.scope.set(scope);
            s.query.set(text);
        });
        self.run_search();
    }

    /// Opens the band listing `author`'s commits on `branches`, whatever
    /// the field holds (the Insights page's contributors).
    pub fn search_by_author(&self, author: Author, branches: Branches) {
        self.open_search();
        let s = self.search();
        batch(|| {
            s.branches.set(branches);
            s.author.set(Some(author));
        });
        self.run_search();
    }

    /// Closes the band: the query cleared, the chips back to their
    /// defaults, the full history back with the selected commit revealed
    /// and the keyboard in it.
    pub fn close_search(&self) {
        let s = self.search();
        if !s.open.get_untracked() {
            return;
        }
        glide(motion::BASE);
        s.next();
        batch(|| {
            s.open.set(false);
            s.query.set(String::new());
            s.branches.set(Branches::All);
            s.author.set(None);
            s.shown.set(None);
            s.count.set(None);
            s.searching.set(false);
            s.error.set(None);
        });
        let focus = self.focus();
        if let Some(id) = self.selected.get_untracked() {
            focus.reveal.set(Some(id));
        }
        focus.history.set(true);
    }

    /// The field changed: the search runs once typing has paused for
    /// [`SEARCH_DEBOUNCE`] (each keystroke restarts the wait), the shown
    /// results staying until the new ones land.
    pub fn set_search_text(&self, text: String) {
        let s = self.search();
        if s.query.with_untracked(|q| *q == text) {
            return;
        }
        s.query.set(text);
        let typed = s.run.with(|r| {
            r.typed += 1;
            r.typed
        });
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                timer(SEARCH_DEBOUNCE).await;
                if this.search().run.with(|r| r.typed == typed) {
                    this.run_search();
                }
            })
        });
    }

    /// Searches another scope: with a query typed, at once.
    pub fn set_search_scope(&self, scope: Scope) {
        let s = self.search();
        s.scope.set(scope);
        if s.query.with_untracked(|q| !q.trim().is_empty()) {
            self.run_search();
        }
    }

    pub fn set_search_branches(&self, branches: Branches) {
        self.search().branches.set(branches);
        self.prefetch_shas();
        self.run_search();
    }

    pub fn set_search_author(&self, author: Option<Author>) {
        self.search().author.set(author);
        self.run_search();
    }

    /// The empty state's Clear filters: the chips back to their defaults.
    pub fn clear_search_filters(&self) {
        let s = self.search();
        batch(|| {
            s.branches.set(Branches::All);
            s.author.set(None);
        });
        self.run_search();
    }

    /// Runs the band's query now as a new generation, stopping the older
    /// one's git. A query that narrows nothing shows the history itself; a
    /// Sha that is not one runs nothing. The shown results stay until this
    /// run's land, and only if no newer run started meanwhile
    /// (specs/HistorySearch.tla, `Run`, `Land`).
    pub fn run_search(&self) {
        self.run_search_reading(git::HISTORY_PAGE);
    }

    /// [`Store::run_search`], its first read taking `rows` rows.
    fn run_search_reading(&self, rows: usize) {
        let s = self.search();
        // A pending debounce is spent.
        s.run.with(|r| r.typed += 1);
        let query = s.query_now();
        if query.invalid().is_some() {
            s.next();
            s.searching.set(false);
            return;
        }
        if !query.active() {
            s.next();
            batch(|| {
                s.shown.set(None);
                s.count.set(None);
                s.searching.set(false);
                s.error.set(None);
            });
            return;
        }
        let (generation, stop) = s.next();
        s.searching.set(true);
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        let (page_root, page_query, page_stop) = (root.clone(), query.clone(), stop.clone());
        let (count_query, count_stop) = (query.clone(), stop.clone());
        let shas = self.shas();
        let page_shas = shas.clone();
        let (ids_root, ids_query, ids_shas) = (root.clone(), query.clone(), shas.clone());
        owner.run(|| {
            spawn(async move {
                let result = blocking(move || {
                    let page = find::search(&page_root, &page_query, 0, rows, &page_stop, &page_shas, None);
                    #[cfg(debug_assertions)]
                    search_hold::after_read();
                    page
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                // A sha query's first page may be the start of its list.
                let partial = result.as_ref().is_ok_and(|p| p.ids.is_none() && p.total.is_none());
                this.land(generation, query, result, &stop);
                let shown = this.search().shown.with_untracked(|r| r.as_ref().is_some_and(|r| r.generation == generation));
                if partial && shown && this.search().is_newest(generation) {
                    let ids_stop = stop.clone();
                    owner.run(|| {
                        spawn(async move {
                            let ids = blocking(move || find::sha_ids(&ids_root, &ids_query, &ids_stop, &ids_shas)).await;
                            if let Ok(Ok(ids)) = ids {
                                this.land_ids(generation, ids);
                            }
                        })
                    });
                }
            });
            // A sha query's count comes with its list.
            if count_query.sha_query() {
                return;
            }
            spawn(async move {
                let counted = blocking(move || find::count(&root, &count_query, &count_stop, &shas)).await;
                if let Ok(Ok(n)) = counted {
                    this.land_count(generation, n);
                }
            });
        });
    }

    /// A sha query's whole id list came back after its first page: the
    /// count is known, and the next pages read from it.
    fn land_ids(&self, generation: u64, ids: Arc<Vec<String>>) {
        let s = self.search();
        if self.is_closed() || !s.is_newest(generation) {
            return;
        }
        let n = ids.len();
        let shown = s.shown.with_untracked(|r| r.as_ref().is_some_and(|r| r.generation == generation));
        if !shown {
            return;
        }
        batch(|| {
            s.shown.update(|r| {
                if let Some(r) = r {
                    r.more = n > r.commits.len();
                    r.ids = Some(ids);
                }
            });
            s.count.set(Some(n));
        });
        announce_for_accessibility(commits_text(n, false));
        if s.run.with(|r| std::mem::take(&mut r.want_page)) {
            self.search_page();
        }
    }

    /// A run's first page came back: applied only if it is the newest
    /// run's, checked now, as it is applied.
    fn land(&self, generation: u64, query: Query, result: Result<find::Page, String>, stop: &Stop) {
        let s = self.search();
        if self.is_closed() || !s.is_newest(generation) {
            return;
        }
        match result {
            Ok(page) => {
                let count = page.total.or_else(|| s.run.with(|r| r.count.take().filter(|(g, _)| *g == generation).map(|(_, n)| n)));
                let n = count.unwrap_or(page.commits.len());
                batch(|| {
                    s.shown.set(Some(Results { generation, query, commits: page.commits, more: page.more, ids: page.ids }));
                    s.count.set(count);
                    s.searching.set(false);
                    s.error.set(None);
                });
                // Said once the search settles, not on every keystroke.
                if count.is_some() || !s.shown.with_untracked(|r| r.as_ref().is_some_and(|r| r.more)) {
                    announce_for_accessibility(commits_text(n, false));
                }
            }
            Err(_) if stop.is_stopped() => {}
            Err(e) => batch(|| {
                s.searching.set(false);
                s.error.set(Some(first_line(&e)));
            }),
        }
    }

    /// A run's count came back.
    fn land_count(&self, generation: u64, n: usize) {
        let s = self.search();
        if self.is_closed() || !s.is_newest(generation) {
            return;
        }
        let shown = s.shown.with_untracked(|r| r.as_ref().is_some_and(|r| r.generation == generation));
        if shown {
            s.count.set(Some(n));
            announce_for_accessibility(commits_text(n, false));
        } else {
            s.run.with(|r| r.count = Some((generation, n)));
        }
    }

    /// The next page of the shown results (the list near its end): asked
    /// of the shown generation only while it is the newest, and appended
    /// only if it still is as it lands (specs/HistorySearch.tla, `Page`,
    /// `PageOfSameQuery`).
    pub(super) fn search_page(&self) {
        let s = self.search();
        let Some((generation, query, len, ids)) = s.shown.with_untracked(|r| {
            r.as_ref().filter(|r| r.more).map(|r| (r.generation, r.query.clone(), r.commits.len(), r.ids.clone()))
        }) else {
            return;
        };
        let Some(stop) = s.run.with(|r| (r.generation == generation && !r.paging).then(|| r.stop.clone()).flatten()) else { return };
        // A sha search's first page came before its id list: the next page
        // is asked for as the list lands ([`Store::land_ids`]).
        if ids.is_none() && query.sha_query() {
            s.run.with(|r| r.want_page = true);
            return;
        }
        s.run.with(|r| r.paging = true);
        let root = self.root();
        let shas = self.shas();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let page = blocking(move || find::search(&root, &query, len, git::HISTORY_PAGE, &stop, &shas, ids.as_ref())).await;
                let s = this.search();
                if this.is_closed() || !s.is_newest(generation) {
                    return;
                }
                s.run.with(|r| r.paging = false);
                let Ok(Ok(page)) = page else { return };
                let same = s.shown.with_untracked(|r| r.as_ref().is_some_and(|r| r.generation == generation && r.commits.len() == len));
                if same {
                    s.shown.update(|r| {
                        if let Some(r) = r {
                            r.commits.extend(page.commits);
                            r.more = page.more;
                        }
                    });
                }
            })
        });
    }

    /// After a read of the repository is applied: a search that narrows
    /// the history runs again as a new generation; what it showed stays
    /// until the rerun lands (specs/HistorySearch.tla, `Refresh`,
    /// `FilterSurvivesRefresh`). The rerun of the query shown reads as many
    /// rows as it shows, so the pages the user scrolled to stay listed
    /// (specs/HistoryKeyStep.tla, `ResultsNotCut`), as the history's
    /// reads keep their limit.
    pub(super) fn rerun_search(&self) {
        let s = self.search();
        // The ids indexed of other ref tips are dropped.
        self.shas();
        if s.open.get_untracked() {
            self.prefetch_shas();
        }
        let query = s.query_now();
        if s.open.get_untracked() && query.active() {
            let shown = s.shown.with_untracked(|r| r.as_ref().filter(|r| r.query == query).map_or(0, |r| r.commits.len()));
            self.run_search_reading(shown.max(git::HISTORY_PAGE));
        }
    }
}

/// `14 commits`, `1 commit`, `2000+ commits` (`more`: the count has not
/// come back and older matches may follow).
pub fn commits_text(n: usize, more: bool) -> String {
    match (n, more) {
        (n, true) => format!("{n}+ commits"),
        (1, false) => "1 commit".to_owned(),
        (n, false) => format!("{n} commits"),
    }
}

/// Debug builds only, for tests: holds the next search's first page after
/// it has read it, so a test can type on while it is held
/// (`tests/search.rs`). Release builds have no such hook.
#[cfg(debug_assertions)]
pub mod search_hold {
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    type Gate = (mpsc::Sender<()>, mpsc::Receiver<()>);

    static NEXT: Mutex<Option<Gate>> = Mutex::new(None);

    /// A search held by [`hold_next`].
    pub struct Held {
        read: mpsc::Receiver<()>,
        release: mpsc::Sender<()>,
    }

    /// The next search to read waits, once it has read, until the
    /// returned [`Held`] is released (or dropped).
    pub fn hold_next() -> Held {
        let (read_tx, read) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        *NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((read_tx, release_rx));
        Held { read, release }
    }

    impl Held {
        /// Waits until the held search has read.
        ///
        /// # Errors
        ///
        /// When none has within `timeout`.
        pub fn wait_read(&self, timeout: Duration) -> Result<(), String> {
            self.read.recv_timeout(timeout).map_err(|e| format!("the held search did not read: {e}"))
        }

        /// Lets the held search land.
        pub fn release(self) {
            let _ = self.release.send(());
        }
    }

    pub(super) fn after_read() {
        let gate = NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some((read, release)) = gate {
            let _ = read.send(());
            let _ = release.recv();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::commits_text;

    #[test]
    fn counts() {
        assert_eq!(commits_text(1, false), "1 commit");
        assert_eq!(commits_text(14, false), "14 commits");
        assert_eq!(commits_text(2000, true), "2000+ commits");
        assert_eq!(commits_text(0, false), "0 commits");
    }
}
