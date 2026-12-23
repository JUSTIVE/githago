//! The history search (docs/design/search-highlight.md, specs/HistorySearch.tla):
//! its query, the generation each run takes, the git it stops, the matches
//! it lights and the steps to them. The history is never narrowed: a run
//! produces the ids of its matches, and every row decides its own fill by
//! one set lookup. Searching writes nothing, so it never takes the busy
//! gate.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use nsh_core::prelude::*;

use super::Store;
use crate::find::{self, Branches, Query, Solo};
use crate::git::{HISTORY_PAGE, Stop};
use crate::ui::controls::glide;
use crate::ui::theme::motion;

/// A step this soon after the last is a held key's (or a quick tap):
/// it lands at once, never gliding.
const HELD_STEP: Duration = Duration::from_millis(500);

/// The rows a far step reads past its match: about a viewport and more,
/// not a page (`git::HISTORY_PAGE`).
const FAR_MARGIN: usize = 400;

/// How long typing must pause before a search runs: behaviour, not motion
/// (it equals `motion::REVEAL_DELAY` only by coincidence).
pub const SEARCH_DEBOUNCE: Duration = Duration::from_millis(150);

/// The matches the history lights: the ids of one generation's run, in
/// history order.
#[derive(Clone, PartialEq, Debug)]
pub struct Lit {
    /// The run they came from: only the newest run's land
    /// (specs/HistorySearch.tla, `NewestLands`, `NoStaleLand`).
    pub generation: u64,
    /// What was searched.
    pub query: Query,
    pub ids: Arc<Vec<String>>,
    /// The same ids, for a row's one lookup.
    pub set: Arc<HashSet<String>>,
    /// Every walk has ended: the ids are the whole list, not its start.
    pub complete: bool,
}

/// The history's scroll to a match, asked of the list.
#[derive(Clone, PartialEq, Debug)]
pub struct SeekTo {
    pub id: String,
    /// Which step asked, so each is a change.
    pub n: u64,
    /// A held key's step: no glide.
    pub instant: bool,
}

/// The newest step's target (specs/HistorySearch.tla, `Seek`).
#[derive(Clone, Debug)]
struct Target {
    id: String,
    step: u64,
    instant: bool,
    /// The query it is a match of: a step lands only while that query is
    /// still the one lit (`SeekGuard`).
    text: String,
    /// The history read that brings its row has started.
    loading: bool,
}

/// The runs' bookkeeping (specs/HistorySearch.tla's `gen`, `running`).
#[derive(Default)]
struct Run {
    /// The generation the newest run took.
    generation: u64,
    /// Stops the newest run's git: a newer run stops it, so at most the
    /// newest runs and one being stopped (`BoundedRunning`).
    stop: Option<Stop>,
    /// Bumped by each keystroke: a debounce whose keystroke is not the
    /// last does nothing.
    typed: u64,
    /// Bumped by each step to a match.
    step: u64,
    target: Option<Target>,
    /// When the last step was asked: a step soon after it is a held key's.
    stepped: Option<std::time::Instant>,
    /// The history's limit before the first far step of this query, put
    /// back when the query changes or the band closes.
    base_limit: Option<usize>,
}

/// What soloing a branch set aside, for leaving it
/// (docs/design/branch-solo.md).
#[derive(Default)]
struct Aside {
    /// The selected commit when the branch was soloed: a read of the
    /// branch alone lets it go when the branch does not reach it, and
    /// leaving solo selects it again.
    kept: Option<String>,
    /// The history's read size before solo, put back as it is left.
    limit: Option<usize>,
    /// The selected row is scrolled into view once the next read lands.
    reveal: bool,
}

/// The search band's state.
#[derive(Clone, Copy)]
pub struct Search {
    /// The band shows.
    pub open: Signal<bool>,
    /// What the field holds.
    pub query: Signal<String>,
    /// The matches lit, `None` while nothing is.
    pub lit: Signal<Option<Lit>>,
    /// A run is under way and has landed nothing yet.
    pub searching: Signal<bool>,
    /// Why the last run failed (git's first line): the matches it had stay lit.
    pub error: Signal<Option<SharedString>>,
    /// A step's history read has run past `REVEAL_DELAY`.
    pub loading: Signal<bool>,
    /// Bumped to give the field the keyboard.
    pub focus: Signal<u64>,
    /// The field has the keyboard (⌘F there closes the band).
    pub field_focused: Stored<bool>,
    /// The history's first row in view, where a first match is looked for from.
    pub top: Stored<usize>,
    /// The branch the history is soloed to (docs/design/branch-solo.md):
    /// the next read lists only its commits, the band or not.
    pub solo: Signal<Option<Solo>>,
    aside: Stored<Aside>,
    run: Stored<Run>,
    /// The ids the history's branches walk, for a text search (dropped with
    /// the tab).
    shas: Stored<find::Shas>,
}

impl Search {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            query: signal(String::new()),
            lit: signal_with(None, SignalEquals::Never),
            searching: signal(false),
            error: signal(None),
            loading: signal(false),
            focus: signal(0),
            field_focused: stored(false),
            top: stored(0),
            solo: signal(None),
            aside: stored(Aside::default()),
            run: stored(Run::default()),
            shas: stored(find::Shas::default()),
        }
    }

    /// The query the band holds now (untracked), over `branches`.
    pub fn query_now(&self, branches: Branches) -> Query {
        Query { text: self.query.get_untracked(), branches }
    }

    /// There is a match to step to (tracked).
    pub fn can_step(&self) -> bool {
        self.lit.with(|l| l.as_ref().is_some_and(|l| !l.ids.is_empty()))
    }

    /// A new generation: the older run's git is stopped
    /// (specs/HistorySearch.tla, `Run`, `Kill`).
    fn next(&self) -> (u64, Stop) {
        let stop = Stop::default();
        self.run.with(|r| {
            r.generation += 1;
            if let Some(old) = r.stop.replace(stop.clone()) {
                old.stop();
            }
            (r.generation, stop)
        })
    }

    /// A selection the user made lets a step still waiting for its
    /// history read go (specs/SearchSeek.tla, `NoYank`). `land_seek`
    /// takes its target before it selects, so its own selection finds
    /// none.
    pub(super) fn drop_target(&self) {
        let had = self.run.with(|r| r.target.take().is_some());
        if had {
            self.loading.set(false);
        }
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

    /// What the listed history walks: every branch, or the soloed one's
    /// ref (docs/design/branch-solo.md). The search looks in it alone, so
    /// its matches, count and far reads are of the rows the history can
    /// list.
    fn branches(&self) -> Branches {
        self.snapshot.with_untracked(Branches::of)
    }

    /// Starts reading the history's ids in the background (off the engine
    /// thread, nothing on screen), so a sha query finds them ready.
    fn prefetch_shas(&self) {
        let (shas, root, branches) = (self.shas(), self.root(), self.branches());
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let _ = blocking(move || shas.ensure(&root, branches, &Stop::default())).await;
            })
        });
    }

    /// Opens the band searching `text` at once (the palette's HISTORY row,
    /// a sha to go to).
    pub fn search_for(&self, text: String) {
        self.open_search();
        let s = self.search();
        s.query.set(text);
        self.run_search();
    }

    /// Closes the band: the query cleared, nothing lit, the selection kept
    /// on the last current match and revealed, the keyboard in the history.
    pub fn close_search(&self) {
        let s = self.search();
        if !s.open.get_untracked() {
            return;
        }
        glide(motion::BASE);
        s.next();
        s.run.with(|r| r.target = None);
        self.restore_limit();
        batch(|| {
            s.open.set(false);
            s.query.set(String::new());
            s.lit.set(None);
            s.searching.set(false);
            s.loading.set(false);
            s.error.set(None);
        });
        let focus = self.focus();
        if let Some(id) = self.selected.get_untracked() {
            focus.reveal.set(Some(id));
        }
        focus.history.set(true);
    }

    /// The field changed: the search runs once typing has paused for
    /// [`SEARCH_DEBOUNCE`] (each keystroke restarts the wait), the lit
    /// matches staying until the new ones land.
    pub fn set_search_text(&self, text: String) {
        let s = self.search();
        if s.query.with_untracked(|q| *q == text) {
            return;
        }
        let clear = text.trim().is_empty();
        s.query.set(text);
        let typed = s.run.with(|r| {
            r.typed += 1;
            r.typed
        });
        // Nothing to look for lights nothing at once (Esc).
        if clear {
            self.run_search();
            return;
        }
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

    /// Solos `solo` (docs/design/branch-solo.md): the history is read again
    /// as the commits its tip reaches alone, from its first page, with or
    /// without the band, until it is left. Another branch soloed takes its
    /// place; the same one again leaves it. The history shown stays until
    /// the read lands.
    pub fn solo(&self, solo: Solo) {
        let s = self.search();
        if s.solo.with_untracked(|now| now.as_ref() == Some(&solo)) {
            self.leave_solo();
            return;
        }
        let first = s.solo.with_untracked(Option::is_none);
        let selected = self.selected.get_untracked();
        let limit = self.loads.with(|l| l.limit);
        s.aside.with(|a| {
            if first {
                a.kept = selected;
                a.limit = Some(limit);
            } else if selected.is_some() {
                a.kept = selected;
            }
            a.reveal = true;
        });
        s.solo.set(Some(solo));
        self.loads.with(|l| l.limit = HISTORY_PAGE);
        self.reread_listed();
    }

    /// Leaves the soloed branch: the whole history is read again at the
    /// size it had, the commit selected before (or now) kept selected and
    /// scrolled into view as it lands, the keyboard in the list.
    pub fn leave_solo(&self) {
        let s = self.search();
        if s.solo.with_untracked(Option::is_none) {
            return;
        }
        let selected = self.selected.get_untracked();
        let limit = s.aside.with(|a| {
            if selected.is_some() {
                a.kept = selected;
            }
            a.reveal = true;
            a.limit.take()
        });
        s.solo.set(None);
        if let Some(limit) = limit {
            self.loads.with(|l| l.limit = l.limit.max(limit));
        }
        self.reread_listed();
        self.focus().history.set(true);
    }

    /// After a read is applied: a soloed branch that is gone is left; a
    /// read of the solo asked for brings back the commit set aside and
    /// scrolls the selection into view.
    pub(super) fn solo_landed(&self) {
        let s = self.search();
        let (listed, gone) =
            self.snapshot.with_untracked(|snap| (snap.solo.clone(), snap.solo.as_ref().is_some_and(|solo| !solo.exists_in(snap))));
        if gone {
            self.leave_solo();
            return;
        }
        if listed != s.solo.get_untracked() {
            return;
        }
        let Some(kept) = s.aside.with(|a| std::mem::take(&mut a.reveal).then(|| a.kept.clone())) else { return };
        if listed.is_none() {
            s.aside.with(|a| a.kept = None);
        }
        let now = self.selected.get_untracked();
        match (now, kept) {
            (Some(id), _) => self.focus().reveal.set(Some(id)),
            (None, Some(id)) if listed.is_none() => self.select_and_reveal(&id),
            (None, Some(id)) => {
                if self.row_of(&id).is_some() {
                    self.select_and_reveal(&id);
                }
            }
            (None, None) => {}
        }
    }

    /// Runs the band's query now as a new generation, stopping the older
    /// one's git, and goes to its first match.    /// Runs the band's query now as a new generation, stopping the older
    /// one's git, and goes to its first match. The lit matches stay until
    /// this run's land, and only if no newer run started meanwhile
    /// (specs/HistorySearch.tla, `Run`, `Land`).
    pub fn run_search(&self) {
        self.run_search_settling(true);
    }

    /// [`Store::run_search`]; with `settle` the selection moves to a match
    /// when it is on none.
    fn run_search_settling(&self, settle: bool) {
        let s = self.search();
        // A pending debounce is spent.
        s.run.with(|r| r.typed += 1);
        let query = s.query_now(self.branches());
        // Another query: the history is read at its plain size again.
        if s.lit.with_untracked(|l| l.as_ref().is_some_and(|l| l.query != query)) {
            self.restore_limit();
        }
        if !query.has_text() {
            s.next();
            s.run.with(|r| r.target = None);
            batch(|| {
                s.lit.set(None);
                s.searching.set(false);
                s.loading.set(false);
                s.error.set(None);
            });
            return;
        }
        let (generation, stop) = s.next();
        s.searching.set(true);
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        let shas = self.shas();
        owner.run(|| {
            spawn(async move {
                // The ids final so far, once the walks have made the start
                // of the list final; the walks go on to give the whole list.
                let (read_query, read_stop) = (query.clone(), stop.clone());
                let first = blocking(move || {
                    let hits = find::Hits::begin(&root, &read_query, &read_stop, &shas)?;
                    let (ids, complete) = hits.first(find::FIRST_IDS)?;
                    #[cfg(debug_assertions)]
                    search_hold::after_read();
                    Ok::<_, String>((hits, ids, complete))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let (hits, ids, complete) = match first {
                    Ok(first) => first,
                    Err(_) if stop.is_stopped() => return,
                    Err(e) => return this.fail(generation, &e),
                };
                let was_empty = this.land(generation, &query, ids, complete, settle);
                if complete || !this.search().is_newest(generation) {
                    return;
                }
                let ids_stop = stop.clone();
                match blocking(move || hits.all()).await {
                    Ok(Ok(ids)) => this.land_all(generation, ids, settle && was_empty),
                    Ok(Err(e)) if !ids_stop.is_stopped() => this.fail(generation, &e),
                    _ => {}
                }
            })
        });
    }

    /// A run failed: the error shows, and the matches it had stay lit.
    fn fail(&self, generation: u64, e: &str) {
        let s = self.search();
        if self.is_closed() || !s.is_newest(generation) {
            return;
        }
        batch(|| {
            s.searching.set(false);
            s.error.set(Some(first_line(e)));
        });
    }

    /// A run's first ids came back (or all of them): lit only if it is the
    /// newest run's, checked now, as it is applied. Whether the lit list was
    /// empty before.
    fn land(&self, generation: u64, query: &Query, ids: Vec<String>, complete: bool, settle: bool) -> bool {
        let s = self.search();
        if self.is_closed() || !s.is_newest(generation) {
            return true;
        }
        let n = ids.len();
        // A rerun of the query already lit in full keeps the whole list
        // until its own walks end (`LitNoShrink`): the start of the list
        // would unlight every match past it.
        let kept = !complete && s.lit.with_untracked(|l| l.as_ref().is_some_and(|l| l.complete && l.query == *query));
        if kept {
            batch(|| {
                s.lit.update(|l| l.iter_mut().for_each(|l| l.generation = generation));
                s.searching.set(false);
                s.error.set(None);
            });
            return false;
        }
        let set: HashSet<String> = ids.iter().cloned().collect();
        let lit = Lit { generation, query: query.clone(), ids: Arc::new(ids), set: Arc::new(set), complete };
        batch(|| {
            s.lit.set(Some(lit));
            s.searching.set(false);
            s.error.set(None);
        });
        self.drop_stale_target();
        if complete {
            announce_for_accessibility(matches_text(n, false));
        }
        if settle {
            self.settle();
        }
        n == 0
    }

    /// The walks ended: the whole list takes the start's place.
    fn land_all(&self, generation: u64, ids: Arc<Vec<String>>, settle: bool) {
        let s = self.search();
        if self.is_closed() || !s.is_newest(generation) {
            return;
        }
        let n = ids.len();
        let set: HashSet<String> = ids.iter().cloned().collect();
        s.lit.update(|l| {
            if let Some(l) = l.as_mut().filter(|l| l.generation == generation) {
                l.ids = ids;
                l.set = Arc::new(set);
                l.complete = true;
            }
        });
        announce_for_accessibility(matches_text(n, false));
        if settle {
            self.settle();
        }
    }

    /// A step whose query is no longer the one lit lands nowhere
    /// (specs/HistorySearch.tla, `SeekGuard`).
    fn drop_stale_target(&self) {
        let s = self.search();
        let text = s.lit.with_untracked(|l| l.as_ref().map(|l| l.query.text().to_owned()));
        let dropped = s.run.with(|r| {
            let stale = r.target.as_ref().is_some_and(|t| Some(&t.text) != text.as_ref());
            if stale {
                r.target = None;
            }
            stale
        });
        if dropped {
            s.loading.set(false);
        }
    }

    /// As a query lands: the selected match stays; else the search goes to
    /// the first match at or below the top row in view, or the last above
    /// it when there is none below.
    fn settle(&self) {
        let s = self.search();
        let Some((ids, set)) = s.lit.with_untracked(|l| l.as_ref().filter(|l| !l.ids.is_empty()).map(|l| (l.ids.clone(), l.set.clone())))
        else {
            return;
        };
        if self.selected.with_untracked(|id| id.as_ref().is_some_and(|id| set.contains(id))) {
            return;
        }
        let top = s.top.with(|t| *t) as isize;
        if let Some(id) = self.match_from(&ids, top - 1, 1) {
            self.go_to(id, true);
        }
    }

    /// The match after (`dir` 1) or before (-1) history row `from`,
    /// wrapping at the ends. A match whose row is not loaded lies past
    /// every loaded row.
    fn match_from(&self, ids: &[String], from: isize, dir: isize) -> Option<String> {
        self.with_listed_untracked(|c| {
            let rows: HashMap<&str, usize> = c.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
            if dir > 0 {
                ids.iter().find(|id| rows.get(id.as_str()).is_none_or(|&r| r as isize > from)).or(ids.first()).cloned()
            } else {
                ids.iter().rev().find(|id| rows.get(id.as_str()).is_some_and(|&r| (r as isize) < from)).or(ids.last()).cloned()
            }
        })
    }

    /// Steps to the next (`dir` 1) or previous (-1) match: ↩ ⇧↩ ⌘G ⇧⌘G and
    /// the band's arrows. From the selected match, the one beside it in
    /// the list of matches; from anywhere else, the first beyond the
    /// selected row (the top row in view with nothing selected). A held
    /// key (`instant`) never glides.
    pub fn step_match(&self, dir: isize, instant: bool) {
        let s = self.search();
        let Some((ids, set)) = s.lit.with_untracked(|l| l.as_ref().filter(|l| !l.ids.is_empty()).map(|l| (l.ids.clone(), l.set.clone())))
        else {
            return;
        };
        let now = std::time::Instant::now();
        let held = s.run.with(|r| r.stepped.replace(now)).is_some_and(|at| now.duration_since(at) < HELD_STEP);
        let instant = instant || held;
        let selected = self.selected.get_untracked().filter(|id| set.contains(id));
        let target = if let Some(p) = selected.and_then(|id| ids.iter().position(|x| *x == id)) {
            Some(ids[(p as isize + dir).rem_euclid(ids.len() as isize) as usize].clone())
        } else {
            let from = self.selected_row.get_untracked().map_or_else(
                || {
                    let top = s.top.with(|t| *t) as isize;
                    if dir > 0 { top - 1 } else { top }
                },
                |r| r as isize,
            );
            self.match_from(&ids, from, dir)
        };
        if let Some(id) = target {
            self.go_to(id, instant);
        }
    }

    /// Goes to match `id`: selected, its details shown, the history
    /// scrolled to it. A match whose row is not loaded is read for first:
    /// the history loads up to it in one read.
    fn go_to(&self, id: String, instant: bool) {
        // A search step is the user's newest ask: a key's step, a reveal or
        // a stash scroll still waiting for a page lets go, as `select` does
        // for a newer selection, so the older one cannot land over this
        // when its page comes (specs/SearchSeekOrder.tla, NoLost).
        self.marks.with(|m| {
            m.pending = None;
            m.pending_reveal = None;
            m.pending_scroll = None;
        });
        let s = self.search();
        let text = s.lit.with_untracked(|l| l.as_ref().map(|l| l.query.text().to_owned())).unwrap_or_default();
        let step = s.run.with(|r| {
            r.step += 1;
            r.target = Some(Target { id: id.clone(), step: r.step, instant, text, loading: false });
            r.step
        });
        s.loading.set(false);
        if self.row_of(&id).is_some() {
            self.land_seek(step);
        } else {
            self.read_for(id, step);
        }
    }

    /// The step's row is past the loaded history: its place in the index
    /// tells how far to read.
    fn read_for(&self, id: String, step: u64) {
        let (shas, root, branches) = (self.shas(), self.root(), self.branches());
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let at = blocking(move || shas.ensure(&root, branches, &Stop::default()).map(|ix| ix.iter().position(|x| *x == id))).await;
                let s = this.search();
                if this.is_closed() || !s.run.with(|r| r.target.as_ref().is_some_and(|t| t.step == step)) {
                    return;
                }
                let Ok(Ok(Some(at))) = at else {
                    s.run.with(|r| r.target = None);
                    return;
                };
                s.run.with(|r| {
                    if r.base_limit.is_none() {
                        r.base_limit = Some(this.loads.with(|l| l.limit));
                    }
                });
                if this.load_upto(at + FAR_MARGIN + 1) {
                    s.run.with(|r| r.target.iter_mut().for_each(|t| t.loading = true));
                    timer(Duration::from_millis(motion::REVEAL_DELAY as u64)).await;
                    if s.run.with(|r| r.target.as_ref().is_some_and(|t| t.step == step)) {
                        s.loading.set(true);
                    }
                } else {
                    s.run.with(|r| r.target = None);
                }
            })
        });
    }

    /// Puts the history's read size back to what it was before the
    /// search's first far step, so later reads do not lay out every
    /// commit read for it. Rows already loaded stay, and so do the
    /// selected commit's: the limit never drops below them.
    fn restore_limit(&self) {
        let s = self.search();
        let Some(base) = s.run.with(|r| r.base_limit.take()) else { return };
        let keep = self.selected_row.get_untracked().map_or(0, |r| r + FAR_MARGIN + 1);
        self.loads.with(|l| l.limit = l.limit.min(base.max(keep)));
    }

    /// After a read of the repository is applied: a step waiting for its
    /// row lands now it is listed, or lets go when no read is coming
    /// (specs/HistorySearch.tla, `SeekLoad`, `SeekLand`).
    pub(super) fn match_landed(&self) {
        let s = self.search();
        let Some((id, step, loading)) = s.run.with(|r| r.target.as_ref().map(|t| (t.id.clone(), t.step, t.loading))) else { return };
        if self.row_of(&id).is_some() {
            self.land_seek(step);
        } else if loading && !self.loads.with(|l| l.in_flight()) {
            s.run.with(|r| r.target = None);
            s.loading.set(false);
        }
    }

    /// A step waiting on a read lets go (and the band stops reading
    /// `Loading…`) when no read is in flight: the read it waited for
    /// failed or was dropped (specs/SearchSeek.tla, `LoadingEnds`).
    pub(super) fn let_go_if_idle(&self) {
        let s = self.search();
        let waiting = s.run.with(|r| r.target.as_ref().is_some_and(|t| t.loading));
        if waiting && !self.loads.with(|l| l.in_flight()) {
            s.run.with(|r| r.target = None);
            s.loading.set(false);
        }
    }

    /// The newest step's row is listed: selected and scrolled to, if its
    /// query is still lit and the step still the newest
    /// (specs/HistorySearch.tla, `SeekGuard`, `NoStaleSeek`).
    fn land_seek(&self, step: u64) {
        let s = self.search();
        let Some(t) = s.run.with(|r| r.target.take_if(|t| t.step == step)) else { return };
        s.loading.set(false);
        let lit = s.lit.with_untracked(|l| l.as_ref().filter(|l| l.query.text() == t.text && l.set.contains(&t.id)).map(|l| l.ids.len()));
        let Some(n) = lit else { return };
        let at = s.lit.with_untracked(|l| l.as_ref().and_then(|l| l.ids.iter().position(|x| *x == t.id))).map_or(0, |p| p + 1);
        batch(|| {
            self.select_listed(t.id.clone(), false);
            self.focus().seek.set(Some(SeekTo { id: t.id, n: step, instant: t.instant }));
        });
        announce_for_accessibility(format!("Match {at} of {n}"));
    }

    /// After a read of the repository is applied: a search open runs again
    /// as a new generation; what it lit stays until the rerun lands
    /// (specs/HistorySearch.tla, `Refresh`, `LitSurvivesRefresh`), and the
    /// selection stays where it is.
    pub(super) fn rerun_search(&self) {
        let s = self.search();
        // The ids indexed of other ref tips are dropped.
        self.shas();
        if !s.open.get_untracked() {
            return;
        }
        self.prefetch_shas();
        if s.query_now(Branches::All).has_text() {
            self.run_search_settling(false);
        }
    }

    /// The count the band reads (tracked): `4 / 343`, `343 matches`,
    /// `No matches`, `Searching…` once `slow`, `Loading…` while a far
    /// match's history is read. Empty with nothing typed.
    pub fn search_count(&self, slow: bool) -> String {
        let s = self.search();
        if s.error.with(Option::is_some) {
            return "Search failed".to_owned();
        }
        if s.query.with(|q| q.trim().is_empty()) {
            return String::new();
        }
        if s.loading.get() {
            return "Loading…".to_owned();
        }
        if slow {
            return "Searching…".to_owned();
        }
        let selected = self.selected.get();
        s.lit.with(|l| {
            let Some(l) = l else { return String::new() };
            let (n, plus) = (l.ids.len(), !l.complete);
            if n == 0 {
                return "No matches".to_owned();
            }
            let more = if plus { "+" } else { "" };
            match selected.filter(|id| l.set.contains(id)).and_then(|id| l.ids.iter().position(|x| *x == id)) {
                Some(p) => format!("{} / {}{more}", crate::stats::grouped(p + 1), crate::stats::grouped(n)),
                None => matches_text(n, plus),
            }
        })
    }
}

/// `343 matches`, `1 match`, `No matches`, `200+ matches` (`more`: the
/// walks have not ended and later commits may match).
pub fn matches_text(n: usize, more: bool) -> String {
    match (n, more) {
        (0, false) => "No matches".to_owned(),
        (n, true) => format!("{}+ matches", crate::stats::grouped(n)),
        (1, false) => "1 match".to_owned(),
        (n, false) => format!("{} matches", crate::stats::grouped(n)),
    }
}

/// Debug builds only, for tests: holds the next search's first ids after
/// it has read them, so a test can type on while it is held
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
    use super::matches_text;

    #[test]
    fn counts() {
        assert_eq!(matches_text(1, false), "1 match");
        assert_eq!(matches_text(14, false), "14 matches");
        assert_eq!(matches_text(2000, true), "2,000+ matches");
        assert_eq!(matches_text(0, false), "No matches");
        assert_eq!(matches_text(26_445, false), "26,445 matches");
    }
}
