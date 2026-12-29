//! GitHub beyond its lists (docs/quality.md, B2, B3): the checks of the
//! commits in view, asked in batches and kept by id, and the pull request
//! the PR pane shows. All through `gh`, off the engine thread; when `gh`
//! is missing, signed out or the repository is not on GitHub, the checks
//! stay quiet (no mark, no error).

use std::collections::{HashMap, HashSet};

use nsh_core::prelude::*;

use super::{Load, Store};
use crate::github::{self, CHECKS_BATCH, CommitChecks, PullDetail, Slug};

/// The checks and the pull request shown.
#[derive(Clone, Copy)]
pub struct Hubbing {
    /// Each asked commit's checks by id (`None`: it has none, or GitHub
    /// does not have it), for the commits listed (and the one selected)
    /// only. A refresh keeps them shown until the new answer.
    pub checks: Signal<HashMap<String, Option<CommitChecks>>>,
    /// The repository is on GitHub (its remote names a slug), once looked
    /// up: the history's id column holds the checks' mark then.
    pub on_github: Signal<bool>,
    /// The authors' portraits by lower-case e-mail, carried by the same
    /// answers as the checks (docs/design/graph-bands.md, section 3.1):
    /// no other request, no other host.
    pub avatars: Signal<HashMap<String, String>>,
    /// The pull request the PR pane shows, by number.
    pub pull: Signal<Option<u64>>,
    /// Its detail.
    pub pull_detail: Signal<Load<PullDetail>>,
    /// The listed pull requests' checks together, by number (one without
    /// checks is not in it), asked after the list lands, so the list never
    /// waits for them. A refresh keeps them shown until the new answer.
    pub pull_checks: Signal<HashMap<u64, github::CheckState>>,
    /// The hub reads started: an answer for the pull requests' checks
    /// lands only while its read is the last one started.
    hub_reads: Stored<u64>,
    asking: Stored<Asking>,
    /// The portraits the list's prefetch has warmed or is waiting for.
    warm: Stored<Warm>,
}

/// The portraits kept before the ones nobody listed shows are let go.
const AVATARS_MAX: usize = 4096;

/// The portraits the history's prefetch (`on_prefetch`: the rows a few
/// past those rendered) warms ahead of the scroll, so a row arrives with
/// its portrait loaded and not a monogram that turns into a face
/// (docs/design/nsh-0.10.md, 4.4).
#[derive(Default)]
struct Warm {
    /// The URLs asked for ahead, once each, until the portraits are let go.
    urls: HashSet<String>,
    /// The authors (lower-case e-mails) of the rows ahead whose portrait
    /// was not known when the rows came into the lookahead: warmed when an
    /// answer brings it.
    waiting: HashSet<String>,
}

impl Warm {
    /// The rows ahead are by `emails`: the URLs to warm now (each once);
    /// the authors without a portrait yet wait for an answer.
    fn rows(&mut self, emails: &[String], avatars: &HashMap<String, String>) -> Vec<String> {
        let mut warm = Vec::new();
        for email in emails {
            match avatars.get(email) {
                Some(url) => {
                    if self.urls.insert(url.clone()) {
                        warm.push(url.clone());
                    }
                }
                None => {
                    self.waiting.insert(email.clone());
                }
            }
        }
        warm
    }

    /// An answer brought portraits: the URLs of the waiting authors that
    /// have one now.
    fn answered(&mut self, avatars: &HashMap<String, String>) -> Vec<String> {
        let mut warm = Vec::new();
        self.waiting.retain(|email| match avatars.get(email) {
            Some(url) => {
                if self.urls.insert(url.clone()) {
                    warm.push(url.clone());
                }
                false
            }
            None => true,
        });
        warm
    }

    /// Portraits were let go: those URLs may be warmed again.
    fn forget(&mut self) {
        self.urls.clear();
    }
}

/// What has been asked about checks, and what waits.
#[derive(Default)]
struct Asking {
    /// The ids answered or being asked in this generation.
    asked: HashSet<String>,
    /// The ids to ask in the next batch, in the order they came into view.
    waiting: Vec<String>,
    /// The ids of the rows a few past those in view (`want_ahead`): asked
    /// only after everything in view, in the same batches.
    ahead: Vec<String>,
    /// A batch is in flight: one at a time, so a scroll's rows gather
    /// into the next.
    running: bool,
    /// The repository on GitHub, once looked up (`looked`): `None` when
    /// it is not on GitHub.
    slug: Option<Slug>,
    looked: bool,
    /// `gh` could not answer: nothing more is asked until a refresh (a
    /// fetch, pull or push, GitHub's lists refreshed, the repository read
    /// again by the user).
    quiet: bool,
    /// Bumped by a refresh: an answer from before it is dropped.
    generation: u64,
    /// The ids in view, asked again by a refresh.
    in_view: Vec<String>,
}

/// Where the repository is on GitHub, as far as a batch knows.
#[derive(Debug, Clone, PartialEq)]
enum Lookup {
    /// Not looked up yet (the batch looks it up).
    Unknown,
    /// Looked up: `None` when it is not on GitHub.
    Known(Option<Slug>),
}

/// How a batch of checks ended.
enum Answer {
    /// GitHub answered; the slug was looked up for it.
    Answered(Option<Slug>),
    /// Not on GitHub, no `gh`, signed out, or a failed request (the slug,
    /// when it was looked up).
    Failed(Lookup),
}

impl Asking {
    /// `ids` are wanted (the rows in view, with `in_view`): those not
    /// asked yet wait. Whether a batch should start now.
    fn want(&mut self, ids: Vec<String>, in_view: bool) -> bool {
        if in_view {
            self.in_view.clone_from(&ids);
        }
        if self.quiet {
            return false;
        }
        for id in ids {
            if self.asked.insert(id.clone()) {
                self.waiting.push(id);
            } else if let Some(at) = self.ahead.iter().position(|a| *a == id) {
                // Scrolled into view before its turn: it goes first.
                self.ahead.remove(at);
                self.waiting.push(id);
            }
        }
        self.work()
    }

    /// `ids` are the rows just past those in view: those not asked yet
    /// wait behind everything in view. Whether a batch should start now.
    fn want_ahead(&mut self, ids: Vec<String>) -> bool {
        if self.quiet {
            return false;
        }
        for id in ids {
            if self.asked.insert(id.clone()) {
                self.ahead.push(id);
            }
        }
        self.work()
    }

    /// Something waits, and no batch is in flight.
    fn work(&self) -> bool {
        self.queued() && !self.running
    }

    /// Ids wait, in view or ahead.
    fn queued(&self) -> bool {
        !self.waiting.is_empty() || !self.ahead.is_empty()
    }

    /// Everything is asked again, the ids in view first; quiet no more.
    /// Whether a batch should start now.
    fn refresh(&mut self) -> bool {
        self.generation += 1;
        self.asked.clear();
        self.waiting.clear();
        self.ahead.clear();
        self.quiet = false;
        self.slug = None;
        self.looked = false;
        for id in self.in_view.clone() {
            if self.asked.insert(id.clone()) {
                self.waiting.push(id);
            }
        }
        self.work()
    }

    /// The next batch: its ids, the slug if looked up, its generation.
    fn take(&mut self) -> (Vec<String>, Lookup, u64) {
        self.running = true;
        // Those in view first, then the rows ahead, to fill the batch.
        let n = self.waiting.len().min(CHECKS_BATCH);
        let mut ids: Vec<String> = self.waiting.drain(..n).collect();
        let room = CHECKS_BATCH - ids.len();
        ids.extend(self.ahead.drain(..room.min(self.ahead.len())));
        let lookup = if self.looked { Lookup::Known(self.slug.clone()) } else { Lookup::Unknown };
        (ids, lookup, self.generation)
    }

    /// The batch of `generation` ended with `answer`: whether it counts
    /// (not from before a refresh), and whether another batch should
    /// start (what waits, unless gone quiet).
    fn finish(&mut self, generation: u64, answer: Answer) -> (bool, bool) {
        self.running = false;
        let current = self.generation == generation;
        if current {
            match answer {
                Answer::Answered(slug) => (self.slug, self.looked) = (slug, true),
                Answer::Failed(slug) => {
                    if let Lookup::Known(slug) = slug {
                        (self.slug, self.looked) = (slug, true);
                    }
                    self.quiet = true;
                    self.waiting.clear();
                    self.ahead.clear();
                }
            }
        }
        // An answer from before a refresh is dropped; what the refresh
        // queued is asked now.
        (current, !self.quiet && self.queued())
    }

    /// Only the ids in `keep` stay asked: one evicted is asked again
    /// when it is wanted.
    fn keep(&mut self, keep: &HashSet<String>) {
        self.asked.retain(|id| keep.contains(id));
    }
}

/// Once `avatars` holds more than `max` portraits, only those of the
/// authors in `keep` (lower-case e-mails of the listed rows) stay: a
/// portrait GitHub answered for a row still listed is never dropped, and
/// one let go belongs to an author no row shows, whose next commit that
/// comes into view is asked again with its checks.
fn evict_avatars(avatars: &mut HashMap<String, String>, keep: &HashSet<String>, max: usize) {
    if avatars.len() > max {
        avatars.retain(|email, _| keep.contains(email));
    }
}

/// Debug builds only: `GITHAGO_PREFETCH=off` makes the list's prefetch do
/// nothing, for measuring it against the same build with it on.
#[cfg(debug_assertions)]
fn prefetch_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var("GITHAGO_PREFETCH").is_ok_and(|v| v == "off"))
}

/// Loads the portraits at `urls` ahead of their rows (a failed one is
/// silent: the row asks for it as it shows, as without the prefetch).
fn warm_portraits(urls: Vec<String>) {
    for url in urls {
        drop(prefetch_image(url));
    }
}

/// Only the ids in `keep` stay in `checks`.
fn evict(checks: &mut HashMap<String, Option<CommitChecks>>, keep: &HashSet<String>) {
    checks.retain(|id, _| keep.contains(id));
}

impl Hubbing {
    pub(super) fn new() -> Self {
        Self {
            checks: signal(HashMap::new()),
            on_github: signal(false),
            avatars: signal(HashMap::new()),
            pull: signal(None),
            pull_detail: signal(Load::Loading),
            pull_checks: signal(HashMap::new()),
            hub_reads: stored(0),
            asking: stored(Asking::default()),
            warm: stored(Warm::default()),
        }
    }

    /// Commit `id`'s checks together, once asked (tracked).
    pub fn state_of(&self, id: &str) -> Option<github::CheckState> {
        self.checks.with(|c| c.get(id).and_then(|c| c.as_ref().map(|c| c.state)))
    }

    /// Pull request `number`'s checks together, once asked (tracked).
    pub fn pull_state_of(&self, number: u64) -> Option<github::CheckState> {
        self.pull_checks.with(|c| c.get(&number).copied())
    }

    /// A hub read starts: its number, which [`Hubbing::pull_checks_landed`]
    /// is given back.
    pub(super) fn hub_read(&self) -> u64 {
        self.hub_reads.with(|n| {
            *n += 1;
            *n
        })
    }

    /// The pull requests' checks of hub read `read` came back: kept while
    /// no later read has started (an older answer never lands over a newer
    /// one). A failure keeps what is shown, quietly, as the commits'
    /// checks do.
    pub(super) fn pull_checks_landed(&self, read: u64, checks: Result<HashMap<u64, github::CheckState>, String>) {
        if self.hub_reads.with(|n| *n) != read {
            return;
        }
        if let Ok(checks) = checks
            && self.pull_checks.with_untracked(|c| *c != checks)
        {
            self.pull_checks.set(checks);
        }
    }

    /// Commit `id`'s checks, once asked (tracked).
    pub fn checks_of(&self, id: &str) -> Option<CommitChecks> {
        self.checks.with(|c| c.get(id).cloned().flatten())
    }
}

impl Store {
    /// The checks and the PR pane's pull request.
    pub fn hubbing(&self) -> Hubbing {
        self.handles.with(|h| h.4)
    }

    /// The history's rows in view are `ids`: those not asked yet are
    /// asked, in batches of [`CHECKS_BATCH`], one batch at a time.
    pub fn want_checks(&self, ids: Vec<String>) {
        self.ask_for(ids, true, false);
    }

    /// The history's list will need the rows in `range` next (`on_prefetch`):
    /// their checks and portraits are asked for behind those in view, and
    /// the portraits already known are loaded now, so each row arrives
    /// complete. Nothing off GitHub (not looked up, signed out, offline).
    pub fn prefetch_rows(&self, range: std::ops::RangeInclusive<usize>) {
        #[cfg(debug_assertions)]
        if prefetch_off() {
            return;
        }
        let h = self.hubbing();
        if !h.on_github.get_untracked() {
            return;
        }
        // Never a stash's or the work tree's: GitHub has neither.
        let (ids, emails) = self.with_listed_untracked(|c| {
            let last = (*range.end()).min(c.len().saturating_sub(1));
            let rows = c.get(*range.start()..=last).unwrap_or_default();
            let rows = rows.iter().filter(|c| c.stash.is_none() && c.worktree.is_none());
            let ids: Vec<String> = rows.clone().map(|c| c.id.clone()).collect();
            let emails: Vec<String> = rows.map(|c| c.email.trim().to_lowercase()).filter(|e| !e.is_empty()).collect();
            (ids, emails)
        });
        #[cfg(debug_assertions)]
        crate::rail_probe::record("prefetch", format!("rows {}..={}", range.start(), range.end()));
        let warm = h.avatars.with_untracked(|a| h.warm.with(|w| w.rows(&emails, a)));
        warm_portraits(warm);
        self.ask_for(ids, false, true);
    }

    /// The selected commit's details show its checks: asked if they have
    /// not been (a commit selected from outside the rows in view).
    pub fn want_checks_of(&self, id: String) {
        self.ask_for(vec![id], false, false);
    }

    fn ask_for(&self, ids: Vec<String>, in_view: bool, ahead: bool) {
        // No repository yet: nothing is marked asked that could not be.
        if self.root().as_os_str().is_empty() {
            return;
        }
        if self.hubbing().asking.with(|a| if ahead { a.want_ahead(ids) } else { a.want(ids, in_view) }) {
            self.ask_checks();
        }
    }

    /// After a fetch or a push: the checks are asked again, those in view
    /// first; the marks shown stay until the answer.
    pub fn refresh_checks(&self) {
        if self.hubbing().asking.with(Asking::refresh) {
            self.ask_checks();
        }
    }

    /// GitHub's lists refreshed, or the repository read again by the
    /// user: checks gone quiet after a failure are asked again.
    pub(super) fn wake_checks(&self) {
        if self.hubbing().asking.with(|a| a.quiet) {
            self.refresh_checks();
        }
    }

    /// The ids whose checks are kept: those listed, and the one selected.
    fn kept_checks(&self) -> HashSet<String> {
        let mut keep: HashSet<String> = self.with_listed_untracked(|c| c.iter().map(|c| c.id.clone()).collect());
        keep.extend(self.selected.get_untracked());
        keep
    }

    /// The authors of the loaded history and of the rows listed (a search's
    /// results too), by lower-case e-mail: whose portraits are kept.
    fn listed_authors(&self) -> HashSet<String> {
        let email = |c: &crate::git::Commit| c.email.trim().to_lowercase();
        let mut authors: HashSet<String> = self.snapshot.with_untracked(|s| s.commits.iter().map(email).collect());
        authors.extend(self.with_listed_untracked(|c| c.iter().map(email).collect::<Vec<_>>()));
        authors.remove("");
        authors
    }

    /// Asks the next batch, under the store's owner (a row's callback
    /// can go with its cell before the answer comes).
    fn ask_checks(&self) {
        let h = self.hubbing();
        let root = self.root();
        if root.as_os_str().is_empty() {
            return;
        }
        let (shas, slug, generation) = h.asking.with(Asking::take);
        #[cfg(debug_assertions)]
        crate::rail_probe::record("batch", format!("{} ids", shas.len()));
        let this = *self;
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let asked = shas.clone();
                let looked = slug != Lookup::Unknown;
                let result = blocking(move || {
                    let slug = match slug {
                        Lookup::Known(slug) => slug,
                        Lookup::Unknown => Slug::of_repository(&root),
                    };
                    let answer = slug.as_ref().map(|s| github::commit_checks(&root, s, &shas));
                    (slug, answer)
                })
                .await;
                let (answer, found) = match result {
                    Ok((slug, Some(Ok(found)))) => (Answer::Answered(slug), Some(found)),
                    Ok((slug, _)) => (Answer::Failed(Lookup::Known(slug)), None),
                    Err(_) => (Answer::Failed(Lookup::Unknown), None),
                };
                let on_github = match &answer {
                    Answer::Answered(slug) | Answer::Failed(Lookup::Known(slug)) if !looked => Some(slug.is_some()),
                    _ => None,
                };
                let (current, again) = h.asking.with(|a| a.finish(generation, answer));
                if current {
                    if let Some(on) = on_github
                        && h.on_github.get_untracked() != on
                    {
                        h.on_github.set(on);
                    }
                    if let Some(github::Checked { checks: map, avatars }) = found {
                        if !avatars.is_empty() {
                            h.avatars.update(|a| a.extend(avatars));
                            // The authors of the rows ahead that this answer
                            // brought a portrait for.
                            let warm = h.avatars.with_untracked(|a| h.warm.with(|w| w.answered(a)));
                            warm_portraits(warm);
                            // The listed authors are gathered only when the
                            // map is over its bound (rarely: crepe has 58).
                            if h.avatars.with_untracked(|a| a.len() > AVATARS_MAX) {
                                let authors = this.listed_authors();
                                h.avatars.update(|a| evict_avatars(a, &authors, AVATARS_MAX));
                                // A portrait let go may be warmed again.
                                h.warm.with(Warm::forget);
                            }
                        }
                        let keep = this.kept_checks();
                        h.asking.with(|a| a.keep(&keep));
                        h.checks.update(|c| {
                            for id in asked {
                                let checks = map.get(&id).cloned().flatten();
                                c.insert(id, checks);
                            }
                            evict(c, &keep);
                        });
                    }
                }
                if again {
                    this.ask_checks();
                }
            });
        });
    }

    /// Shows pull request `number` in the PR pane (`None`: closes it). A
    /// commit or stash selection and a diff go.
    pub fn select_pull(&self, number: Option<u64>) {
        let h = self.hubbing();
        batch(|| {
            if number.is_some() {
                self.marks.with(|m| m.pending = None);
                self.selected.set(None);
                self.stash().selected.set(None);
                self.diff.set(None);
            }
            h.pull.set(number);
        });
        if let Some(n) = number {
            self.load_pull(n);
        }
    }

    /// Reads pull request `n` (the pane's Try again, too).
    pub fn load_pull(&self, n: u64) {
        let h = self.hubbing();
        h.pull_detail.set(Load::Loading);
        let dir = self.dir.with(|d| d.clone());
        let owner = self.owner.with(|o| *o);
        owner.run(|| {
            spawn(async move {
                let result = blocking(move || PullDetail::load(&dir, n)).await;
                // Another pull request shown meanwhile keeps its own.
                if h.pull.get_untracked() == Some(n) {
                    h.pull_detail.set(Load::of(result));
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_failure_goes_quiet_until_a_refresh() {
        let mut a = Asking::default();
        assert!(a.want(ids(&["c0", "c1"]), true));
        let (shas, slug, generation) = a.take();
        assert_eq!((shas, slug), (ids(&["c0", "c1"]), Lookup::Unknown));
        // `gh` fails: quiet, nothing more asked.
        assert_eq!(a.finish(generation, Answer::Failed(Lookup::Known(None))), (true, false));
        assert!(!a.want(ids(&["c2"]), true), "quiet: the rows scrolled in are not asked");
        assert_eq!(a.waiting, Vec::<String>::new());
        // The hub's refresh (or the user's) wakes it: the rows in view are
        // asked again, in a new generation.
        assert!(a.quiet);
        assert!(a.refresh());
        assert!(!a.quiet && !a.looked);
        let (shas, slug, again) = a.take();
        assert_eq!((shas, slug), (ids(&["c2"]), Lookup::Unknown));
        assert_eq!(again, generation + 1);
        assert_eq!(a.finish(again, Answer::Answered(None)), (true, false));
        assert!(a.looked);
    }

    #[test]
    fn an_answer_from_before_a_refresh_is_dropped() {
        let mut a = Asking::default();
        a.want(ids(&["c0"]), true);
        let (_, _, old) = a.take();
        // A refresh while the batch is in flight queues the rows again,
        // but waits for the batch.
        assert!(!a.refresh());
        assert_eq!(a.finish(old, Answer::Failed(Lookup::Known(None))), (false, true), "dropped; the refresh's batch goes next");
        assert!(!a.quiet, "an old failure does not quiet the new generation");
    }

    #[test]
    fn rows_ahead_are_asked_behind_those_in_view() {
        let mut a = Asking::default();
        // The rows ahead alone start a batch, when nothing is in flight.
        assert!(a.want_ahead(ids(&["c5", "c6"])));
        // In view meanwhile: asked first, in the batch before the rows
        // ahead; an id already ahead moves up to them.
        assert!(a.want(ids(&["c1", "c6"]), true));
        let (shas, _, g) = a.take();
        assert_eq!(shas, ids(&["c1", "c6", "c5"]));
        // Each id once: asking ahead again for what was asked does nothing.
        assert!(!a.want_ahead(ids(&["c5", "c1"])));
        assert_eq!(a.finish(g, Answer::Answered(None)), (true, false));
        // Quiet: nothing ahead is asked either, and a refresh forgets them.
        assert!(a.want_ahead(ids(&["c7"])));
        assert!(a.refresh(), "the rows in view are asked again");
        assert!(a.ahead.is_empty(), "those ahead are not");
        let (_, _, g) = a.take();
        a.finish(g, Answer::Failed(Lookup::Known(None)));
        assert!(!a.want_ahead(ids(&["c8"])));
    }

    #[test]
    fn rows_ahead_fill_a_batch_after_the_rows_in_view() {
        let mut a = Asking::default();
        let many: Vec<String> = (0..CHECKS_BATCH + 10).map(|i| format!("c{i}")).collect();
        a.want_ahead(many[..30].to_vec());
        a.want(many[30..].to_vec(), true);
        let (shas, _, _) = a.take();
        assert_eq!(shas.len(), CHECKS_BATCH);
        assert_eq!(&shas[..many.len() - 30], &many[30..], "those in view lead");
        assert_eq!(a.ahead.len(), 30 - (CHECKS_BATCH - (many.len() - 30)));
    }

    #[test]
    fn each_portrait_is_warmed_once() {
        let mut w = Warm::default();
        let mut avatars: HashMap<String, String> = HashMap::new();
        avatars.insert("a@x".into(), "u/a".into());
        // Known: warmed now, once, however often the row is ahead.
        assert_eq!(w.rows(&ids(&["a@x", "b@x"]), &avatars), ids(&["u/a"]));
        assert_eq!(w.rows(&ids(&["a@x"]), &avatars), Vec::<String>::new());
        // `b` waits for an answer; a second author with the same portrait
        // does not warm it twice.
        assert!(w.answered(&avatars).is_empty());
        avatars.insert("b@x".into(), "u/b".into());
        avatars.insert("c@x".into(), "u/a".into());
        assert_eq!(w.rows(&ids(&["c@x"]), &avatars), Vec::<String>::new());
        assert_eq!(w.answered(&avatars), ids(&["u/b"]));
        assert!(w.answered(&avatars).is_empty(), "no longer waiting");
        // Let go with the evicted portraits: warmed again.
        w.forget();
        assert_eq!(w.rows(&ids(&["a@x"]), &avatars), ids(&["u/a"]));
    }

    #[test]
    fn checks_are_capped_to_the_listed_ids() {
        let mut a = Asking::default();
        a.want(ids(&["c0", "c1", "c2"]), true);
        let keep: HashSet<String> = ids(&["c1"]).into_iter().collect();
        let mut checks: HashMap<String, Option<CommitChecks>> = ids(&["c0", "c1", "c2"]).into_iter().map(|id| (id, None)).collect();
        evict(&mut checks, &keep);
        a.keep(&keep);
        assert_eq!(checks.keys().collect::<Vec<_>>(), ["c1"]);
        assert_eq!(a.asked, keep);
        // One evicted is asked again when it comes back.
        let (_, _, g) = a.take();
        a.finish(g, Answer::Answered(None));
        assert!(a.want(ids(&["c0", "c1"]), true));
        assert_eq!(a.waiting, ids(&["c0"]));
    }

    #[test]
    fn portraits_of_listed_authors_survive_the_cap() {
        let mut avatars: HashMap<String, String> = (0..10).map(|i| (format!("a{i}@x"), format!("u{i}"))).collect();
        let keep: HashSet<String> = ["a3@x", "a7@x"].iter().map(|s| (*s).to_owned()).collect();
        // Within the cap nothing goes, listed or not.
        evict_avatars(&mut avatars, &keep, 10);
        assert_eq!(avatars.len(), 10);
        // Past it, the listed authors keep theirs (not the whole map cleared).
        evict_avatars(&mut avatars, &keep, 9);
        let mut left: Vec<_> = avatars.keys().cloned().collect();
        left.sort();
        assert_eq!(left, ["a3@x", "a7@x"]);
        assert_eq!(avatars["a3@x"], "u3");
        // More listed authors than the cap: all of them stay.
        let all: HashSet<String> = (0..10).map(|i| format!("a{i}@x")).collect();
        let mut full: HashMap<String, String> = all.iter().map(|e| (e.clone(), "u".to_owned())).collect();
        evict_avatars(&mut full, &all, 3);
        assert_eq!(full.len(), 10);
    }
}
