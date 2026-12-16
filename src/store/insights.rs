//! The Insights page's state (docs/design/insights.md): whether it shows,
//! its range and scope, and the statistics read for them. One pass of
//! `git log` per (tip, range, scope), off the engine thread; a newer read
//! stops the older one's git, and only the newest lands, as the history
//! search's runs do (`store/search.rs`). What was read is kept for the
//! session.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_core::prelude::*;

use super::{Load, Store};
use crate::git::{Snapshot, Stop};
use crate::lines::{self, LineCache, Lines};
use crate::stats::{self, Group, Measure, Range, Reach, RefTip, Refs, Stats};
use crate::ui::controls::glide;
use crate::ui::theme::motion;

/// What a read is of: the commit(s) it counts from, and the choosers.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Key {
    /// HEAD's commit (Current branch), or every ref's target (All
    /// branches): a commit made, a fetch or a checkout makes another key.
    pub tip: String,
    pub range: Range,
    pub reach: Reach,
}

/// The reads' bookkeeping.
#[derive(Default)]
struct Run {
    /// The generation the newest read took.
    generation: u64,
    /// Stops the newest read's git.
    stop: Option<Stop>,
    /// The key last asked: the same key again reads nothing.
    asked: Option<Key>,
}

/// The lines pass's bookkeeping: the generation and stop of the newest.
#[derive(Default)]
struct LinesRun {
    generation: u64,
    stop: Option<Stop>,
}

/// Where the lines pass is, for the stats shown (docs/design/insights-2.md,
/// §5.2).
#[derive(Clone)]
pub enum LinesState {
    /// Under way (how far is `Insights::lines_percent`, which only the
    /// lines that say it read: a part that reads this state does not
    /// rebuild with every tick).
    Counting,
    Ready(Rc<Lines>),
    Failed(SharedString),
}

impl PartialEq for LinesState {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Counting, Self::Counting) => true,
            (Self::Ready(a), Self::Ready(b)) => Rc::ptr_eq(a, b),
            (Self::Failed(a), Self::Failed(b)) => a == b,
            _ => false,
        }
    }
}

/// The Insights page's state.
#[derive(Clone, Copy)]
pub struct Insights {
    /// The page shows in place of the history.
    pub open: Signal<bool>,
    pub range: Signal<Range>,
    pub reach: Signal<Reach>,
    /// The statistics shown: `Loading` before the first read lands; a read
    /// for another key keeps the last ones shown until it lands.
    pub stats: Signal<Load<Rc<Stats>>>,
    /// A read is under way (the shown statistics may be another key's).
    pub reading: Signal<bool>,
    /// Bumped as the page opens: its close button takes the keyboard.
    pub focus: Signal<u64>,
    /// What Over time measures, and how Most changed groups.
    pub measure: Signal<Measure>,
    pub group: Signal<Group>,
    /// The contributors list shows every author (Show all).
    pub all_authors: Signal<bool>,
    /// How many of Most changed's rows show.
    pub changed_shown: Signal<usize>,
    /// The lines of the stats shown.
    pub lines: Signal<LinesState>,
    /// How much of the lines pass has read, while it counts.
    pub lines_percent: Signal<u8>,
    /// The branches and tags as the snapshot has them now, with their
    /// tips read (`None` until the first read).
    pub refs: Signal<Option<Rc<Refs>>>,
    /// The bar and the heatmap cell under the pointer or the keyboard (a
    /// scene can set them for a shot).
    pub bar_datum: Signal<Option<usize>>,
    pub cell_datum: Signal<Option<(usize, usize)>>,
    run: Stored<Run>,
    cache: Stored<HashMap<Key, Rc<Stats>>>,
    lines_run: Stored<LinesRun>,
    /// The key the statistics shown were read for (the lines Try again
    /// counts for these, not for the range chosen since).
    shown_key: Stored<Option<Key>>,
    /// Each local branch's and tag's tip, by sha (immutable, kept for the
    /// session); `None` for an object no read found.
    tips: Stored<HashMap<String, Option<RefTip>>>,
    tips_busy: Stored<bool>,
    lines_done: Stored<HashMap<Key, Rc<Lines>>>,
    /// Each commit's numbers, kept for the session.
    line_cache: Stored<Arc<Mutex<LineCache>>>,
}

/// The first rows of Most changed, and how many each Show 10 more adds.
pub const CHANGED_STEP: usize = 10;
pub const CHANGED_MAX: usize = 50;

impl Insights {
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            range: signal(Range::All),
            reach: signal(Reach::Current),
            stats: signal(Load::Loading),
            reading: signal(false),
            focus: signal(0),
            measure: signal(Measure::Commits),
            group: signal(Group::Files),
            all_authors: signal(false),
            changed_shown: signal(CHANGED_STEP),
            lines: signal(LinesState::Counting),
            lines_percent: signal(0),
            refs: signal(None),
            bar_datum: signal(None),
            cell_datum: signal(None),
            run: stored(Run::default()),
            cache: stored(HashMap::new()),
            lines_run: stored(LinesRun::default()),
            shown_key: stored(None),
            tips: stored(HashMap::new()),
            tips_busy: stored(false),
            lines_done: stored(HashMap::new()),
            line_cache: stored(Arc::new(Mutex::new(LineCache::default()))),
        }
    }

    /// A new lines generation, the older pass's git stopped.
    fn next_lines(&self) -> (u64, Stop) {
        let stop = Stop::default();
        self.lines_run.with(|r| {
            r.generation += 1;
            if let Some(old) = r.stop.replace(stop.clone()) {
                old.stop();
            }
            (r.generation, stop)
        })
    }

    fn lines_is_newest(&self, generation: u64) -> bool {
        self.lines_run.with(|r| r.generation == generation)
    }

    /// Ends the lines pass under way (what it parsed stays cached).
    fn stop_lines(&self) {
        let (_, stop) = self.next_lines();
        stop.stop();
    }

    /// A new generation, the older read's git stopped.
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

    fn is_newest(&self, generation: u64) -> bool {
        self.run.with(|r| r.generation == generation)
    }
}

/// What `reach` counts from in `s`.
pub fn tip(s: &Snapshot, reach: Reach) -> String {
    let head = s
        .local
        .iter()
        .find(|r| r.is_head)
        .map(|r| r.target.clone())
        .or_else(|| s.commits.iter().find(|c| c.is_head()).map(|c| c.id.clone()))
        .unwrap_or_default();
    match reach {
        Reach::Current => head,
        Reach::All => {
            let mut tip = head;
            for r in s.local.iter().chain(&s.remote).chain(&s.tags) {
                tip.push(' ');
                tip.push_str(&r.target);
            }
            tip
        }
    }
}

impl Store {
    /// Opens the Insights page (the dock's More, View ▸ Insights ⇧⌘I, the
    /// palette): it takes the history's place; a diff or the file view
    /// shown there closes.
    pub fn open_insights(&self) {
        let insights = self.insights();
        if !insights.open.get_untracked() {
            glide(motion::BASE);
            self.leave_file();
            batch(|| {
                self.diff.set(None);
                insights.open.set(true);
            });
        }
        insights.focus.update(|n| *n += 1);
    }

    /// Closes it: the history is back, with the keyboard.
    pub fn close_insights(&self) {
        let insights = self.insights();
        if !insights.open.get_untracked() {
            return;
        }
        let (_, stop) = insights.next();
        stop.stop();
        insights.stop_lines();
        insights.run.with(|r| r.asked = None);
        batch(|| {
            insights.open.set(false);
            insights.reading.set(false);
        });
        self.focus().history.set(true);
    }

    pub fn set_insights_range(&self, range: Range) {
        self.insights().range.set(range);
    }

    pub fn set_insights_reach(&self, reach: Reach) {
        self.insights().reach.set(reach);
    }

    /// An author pressed on the page: the page closes and the history's
    /// search lists their commits, on the page's branches: every commit
    /// by their e-mail, the identity the page merged them by.
    pub fn show_author(&self, name: String, email: &str) {
        let branches = match self.insights().reach.get_untracked() {
            Reach::Current => crate::find::Branches::Current,
            Reach::All => crate::find::Branches::All,
        };
        self.close_insights();
        self.search_by_author(crate::find::Author::by_email(name, email), branches);
    }

    /// The page follows what it is of: while it shows, a change of range,
    /// scope or the repository's tip reads the statistics for it (from the
    /// session's cache when read before).
    pub(super) fn follow_insights(&self) {
        let this = *self;
        let key = computed(move || {
            let insights = this.insights();
            if !insights.open.get() || !this.loaded.get() {
                return None;
            }
            let (range, reach) = (insights.range.get(), insights.reach.get());
            Some(Key { tip: this.snapshot.with(|s| tip(s, reach)), range, reach })
        });
        effect(move || {
            if let Some(key) = key.get() {
                untracked(|| this.read_insights(key));
            }
        });
        // Branches and tags are the snapshot's, whatever key the commit
        // statistics were read for.
        effect(move || {
            if this.insights().open.get() && this.loaded.get() {
                this.snapshot.with(|_| ());
                untracked(|| this.update_refs());
            }
        });
    }

    /// The Branches and tags section from the snapshot's refs as they are
    /// now; the tips of refs it has not read are read by sha, once.
    fn update_refs(&self) {
        let insights = self.insights();
        let (built, missing) = self.snapshot.with_untracked(|s| {
            insights
                .tips
                .with(|tips| (stats::refs_of(&s.local, s.remote.len(), &s.tags, tips), stats::missing_tips(&s.local, &s.tags, tips)))
        });
        insights.refs.set(Some(Rc::new(built)));
        if missing.is_empty() || insights.tips_busy.with(|b| std::mem::replace(b, true)) {
            return;
        }
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let result = blocking(move || stats::read_tips(&root, &Stop::default())).await.unwrap_or_else(|e| Err(e.to_string()));
                if this.is_closed() {
                    return;
                }
                let insights = this.insights();
                // Failed or not, these are asked for: what no read found
                // is an object the snapshot has since moved from.
                let read = result.unwrap_or_default();
                insights.tips.with(|tips| {
                    for sha in &missing {
                        tips.insert(sha.clone(), read.get(sha).cloned());
                    }
                    for (sha, tip) in read {
                        tips.insert(sha, Some(tip));
                    }
                });
                insights.tips_busy.with(|b| *b = false);
                if insights.open.get_untracked() {
                    this.update_refs();
                }
            });
        });
    }

    fn read_insights(&self, key: Key) {
        let insights = self.insights();
        if insights.run.with(|r| r.asked.as_ref() == Some(&key)) {
            return;
        }
        insights.run.with(|r| r.asked = Some(key.clone()));
        // The lines of the stats shown wait for the new ones.
        insights.stop_lines();
        if let Some(cached) = insights.cache.with(|c| c.get(&key).cloned()) {
            let (_, stop) = insights.next();
            stop.stop();
            batch(|| {
                insights.shown_key.with(|k| *k = Some(key.clone()));
                insights.stats.set(Load::Ready(cached.clone()));
                insights.reading.set(false);
                self.start_lines(key, cached);
            });
            return;
        }
        let (generation, stop) = insights.next();
        insights.reading.set(true);
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        let now = (nsh_core::time::unix_ms() / 1000.0) as i64;
        owner.run(|| {
            spawn(async move {
                let read_stop = stop.clone();
                let (range, reach) = (key.range, key.reach);
                let result = blocking(move || {
                    let read = stats::read(&root, range, reach, now, &read_stop);
                    #[cfg(debug_assertions)]
                    insights_hold::after_read();
                    read
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let insights = this.insights();
                if this.is_closed() || stop.is_stopped() || !insights.is_newest(generation) {
                    return;
                }
                let load = match result {
                    Ok(s) => {
                        let s = Rc::new(s);
                        insights.cache.with(|c| c.insert(key.clone(), s.clone()));
                        Load::Ready(s)
                    }
                    Err(e) => {
                        // Read again when asked again (Try again, reopening).
                        insights.run.with(|r| r.asked = None);
                        Load::Failed(e.lines().find(|l| !l.trim().is_empty()).unwrap_or("The read failed").trim().to_owned().into())
                    }
                };
                batch(|| {
                    insights.shown_key.with(|k| *k = matches!(load, Load::Ready(_)).then(|| key.clone()));
                    if let Load::Ready(s) = &load {
                        this.start_lines(key.clone(), s.clone());
                    }
                    insights.stats.set(load);
                    insights.reading.set(false);
                });
            });
        });
    }

    /// The lines pass for `stats` (read for `key`): from what an earlier
    /// range counted, or the numbers git reads for the commits the session
    /// has none of, off the engine thread; its progress shows every
    /// 250 ms, and only the newest pass lands (docs/design/insights-2.md,
    /// §8).
    fn start_lines(&self, key: Key, stats: Rc<Stats>) {
        let insights = self.insights();
        if let Some(done) = insights.lines_done.with(|d| d.get(&key).cloned()) {
            insights.stop_lines();
            insights.lines.set(LinesState::Ready(done));
            return;
        }
        let (generation, stop) = insights.next_lines();
        batch(|| {
            insights.lines_percent.set(0);
            insights.lines.set(LinesState::Counting);
        });
        let root = self.root();
        let this = *self;
        let owner = self.owner.with(|o| *o);
        let cache = insights.line_cache.with(|c| c.clone());
        let (counted, total) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let commits = stats.commit_refs.clone();
        let (buckets, authors) = (stats.buckets.len(), stats.authors.len());
        owner.run(|| {
            tick_lines(this, generation, counted.clone(), total.clone());
            spawn(async move {
                let read_stop = stop.clone();
                let result = blocking(move || {
                    let needed: Vec<String> = {
                        let c = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        commits.iter().filter(|c2| !c.has(&c2.sha)).map(|c2| c2.sha.clone()).collect()
                    };
                    total.store(needed.len(), Ordering::Relaxed);
                    lines::read_into(&root, &needed, &cache, &counted, &read_stop)?;
                    let head = lines::head_paths(&root);
                    let c = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    Ok::<_, String>(lines::aggregate(&commits, buckets, authors, &c, |p| head.as_ref().is_none_or(|h| h.contains(p))))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let insights = this.insights();
                if this.is_closed() || stop.is_stopped() || !insights.lines_is_newest(generation) {
                    return;
                }
                match result {
                    Ok(l) => {
                        let l = Rc::new(l);
                        insights.lines_done.with(|d| d.insert(key, l.clone()));
                        insights.lines.set(LinesState::Ready(l));
                    }
                    Err(e) => {
                        let why = e.lines().find(|l| !l.trim().is_empty()).unwrap_or("The count failed").trim().to_owned();
                        insights.lines.set(LinesState::Failed(why.into()));
                    }
                }
            });
        });
    }

    /// Try again, after the lines pass failed.
    pub fn retry_lines(&self) {
        let insights = self.insights();
        let Load::Ready(stats) = insights.stats.get_untracked() else { return };
        // The key the statistics shown were read for: the range or the tip
        // may have changed since, with their read still under way.
        let Some(key) = insights.shown_key.with(|k| k.clone()) else { return };
        self.start_lines(key, stats);
    }

    /// Show all / Show top 10 of the contributors.
    pub fn toggle_all_authors(&self) {
        glide(motion::BASE);
        self.insights().all_authors.update(|a| *a = !*a);
    }

    /// Show 10 more of Most changed, up to 50.
    pub fn show_more_changed(&self) {
        glide(motion::BASE);
        self.insights().changed_shown.update(|n| *n = (*n + CHANGED_STEP).min(CHANGED_MAX));
    }

    /// Files or Folders: Most changed starts from its first rows again.
    pub fn set_changed_group(&self, group: Group) {
        let insights = self.insights();
        batch(|| {
            insights.group.set(group);
            insights.changed_shown.set(CHANGED_STEP);
        });
    }

    /// Try again, after a read failed.
    pub fn retry_insights(&self) {
        let insights = self.insights();
        insights.run.with(|r| r.asked = None);
        let key = {
            let (range, reach) = (insights.range.get_untracked(), insights.reach.get_untracked());
            Key { tip: self.snapshot.with_untracked(|s| tip(s, reach)), range, reach }
        };
        batch(|| {
            insights.shown_key.with(|k| *k = None);
            insights.stats.set(Load::Loading);
        });
        self.read_insights(key);
    }
}

/// Publishes the lines pass's progress every 250 ms while it counts.
fn tick_lines(this: Store, generation: u64, counted: Arc<AtomicUsize>, total: Arc<AtomicUsize>) {
    set_timeout(Duration::from_millis(250), move || {
        let insights = this.insights();
        if this.is_closed() || !insights.lines_is_newest(generation) {
            return;
        }
        if !insights.lines.with_untracked(|l| matches!(l, LinesState::Counting)) {
            return;
        }
        let shown = insights.lines_percent.get_untracked();
        let t = total.load(Ordering::Relaxed);
        if t > 0 {
            let percent = ((counted.load(Ordering::Relaxed) * 100) / t).min(99) as u8;
            if percent != shown {
                insights.lines_percent.set(percent);
            }
        }
        tick_lines(this, generation, counted, total);
    });
}

/// Debug builds only, for tests: holds the next Insights read after it
/// has read, so a test can switch the range while it is held
/// (`tests/insights.rs`). Release builds have no such hook.
#[cfg(debug_assertions)]
pub mod insights_hold {
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    type Gate = (mpsc::Sender<()>, mpsc::Receiver<()>);

    static NEXT: Mutex<Option<Gate>> = Mutex::new(None);

    /// A read held by [`hold_next`].
    pub struct Held {
        read: mpsc::Receiver<()>,
        release: mpsc::Sender<()>,
    }

    /// The next read waits, once it has read, until the returned [`Held`]
    /// is released (or dropped).
    pub fn hold_next() -> Held {
        let (read_tx, read) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        *NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((read_tx, release_rx));
        Held { read, release }
    }

    impl Held {
        /// Waits until the held read has read.
        ///
        /// # Errors
        ///
        /// When none has within `timeout`.
        pub fn wait_read(&self, timeout: Duration) -> Result<(), String> {
            self.read.recv_timeout(timeout).map_err(|e| format!("the held read did not read: {e}"))
        }

        /// Lets the held read land.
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
