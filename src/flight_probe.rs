//! Debug builds only: what the shared elements' flights did, one line per
//! move (docs/design/shared-element-transitions.md, section 9). nsh moves
//! the view natively and tells the app nothing, and `app.press` waits for
//! quiet, so a move's middle is not on any screenshot: this is the record.
//!
//! The app notes where each keyed view *rests* (its frame in the window,
//! kept while it is keyed and laid out, so only a view nsh could pair
//! with) and, as a keyed view is made, the frame it starts from (the
//! resting frame of another view with its key) and the frame it moves to
//! (measured after the commit's layout). That is the pairing nsh makes in
//! the same commit, read from the app's side. `GITHAGO_PROBE=flight` also
//! logs each line to stderr. Time is the app's clock.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nsh_core::time::{Instant, now};

/// A frame in the window, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl std::fmt::Display for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.1},{:.1} {:.1}x{:.1}", self.x, self.y, self.w, self.h)
    }
}

/// One move.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub key: String,
    /// Which view arrived: `lead` or `name`.
    pub kind: &'static str,
    pub start: Frame,
    pub target: Frame,
    /// Milliseconds since the first line of the run.
    pub t0: f64,
    /// How long it is lifted (the flight's duration), in milliseconds.
    pub settle_ms: f32,
    /// Each ancestor's motion at t0: `pane opacity=1.00 translate=0.0`.
    pub ancestors: String,
}

static MOVES: Mutex<Vec<Move>> = Mutex::new(Vec::new());
/// A view at rest: its id, key, frame and, once gone, when it went.
type Rest = (u64, Arc<str>, Frame, Option<Instant>);
static RESTS: Mutex<Vec<Rest>> = Mutex::new(Vec::new());
static START: Mutex<Option<Instant>> = Mutex::new(None);
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn traced() -> bool {
    std::env::var("GITHAGO_PROBE").is_ok_and(|v| v == "flight")
}

/// Milliseconds on the app's clock since the first call.
pub fn ms() -> f64 {
    let at = now();
    let start = *lock(&START).get_or_insert(at);
    at.saturating_duration_since(start).as_secs_f64() * 1000.0
}

/// Notes a line (any event worth reading back in order).
pub fn note(line: impl Into<String>) {
    let line = format!("flight-probe {:9.1} {}", ms(), line.into());
    if traced() {
        eprintln!("{line}");
    }
    lock(&LOG).push(line);
}

/// Every move so far.
pub fn moves() -> Vec<Move> {
    lock(&MOVES).clone()
}

/// Every line so far.
pub fn lines() -> Vec<String> {
    lock(&LOG).clone()
}

/// Forgets everything.
pub fn clear() {
    lock(&MOVES).clear();
    lock(&RESTS).clear();
    lock(&LOG).clear();
}

/// View `site` rests at `frame` with `key`: it may be paired with.
pub(crate) fn rest(site: u64, key: Arc<str>, frame: Frame) {
    let mut rests = lock(&RESTS);
    rests.retain(|e| e.0 != site);
    rests.push((site, key, frame, None));
}

/// View `site` no longer rests (unkeyed while it flies, or gone).
pub(crate) fn unrest(site: u64) {
    lock(&RESTS).retain(|e| e.0 != site);
}

/// View `site` is released: it is still a source for a view made in the
/// same flush ([`crate::shell::flight::GRACE_MS`]).
pub(crate) fn gone(site: u64) {
    for e in lock(&RESTS).iter_mut().filter(|e| e.0 == site) {
        e.3.get_or_insert_with(now);
    }
}

/// Where another view keyed `key` rests, for the view `site` made now.
pub(crate) fn source(site: u64, key: &str) -> Option<Frame> {
    let at = now();
    let mut rests = lock(&RESTS);
    rests.retain(|e| e.3.is_none_or(|gone| at.saturating_duration_since(gone).as_secs_f64() * 1000.0 <= 100.0));
    rests.iter().find(|e| e.0 != site && &*e.1 == key).map(|e| e.2)
}

/// A keyed view was made and moves from `start` to `target`.
pub(crate) fn moved(m: Move) {
    note(format!(
        "move {} key={} start=[{}] target=[{}] dx={:.1} dy={:.1} settle={:.0}ms ancestors=[{}]",
        m.kind,
        m.key,
        m.start,
        m.target,
        m.target.x - m.start.x,
        m.target.y - m.start.y,
        m.settle_ms,
        m.ancestors
    ));
    lock(&MOVES).push(m);
}

/// How many of the moves so far still lift views `after` milliseconds
/// after the last one began (each lifts for its `settle_ms`): what the
/// storm scene reads at 300 ms. Zero is nothing raised.
pub fn raised_at(at: f64) -> usize {
    lock(&MOVES).iter().filter(|m| m.t0 <= at && at < m.t0 + f64::from(m.settle_ms) + 50.0).count()
}

/// The last move's start, 0 when none.
pub fn last_t0() -> f64 {
    lock(&MOVES).iter().map(|m| m.t0).fold(0.0, f64::max)
}

/// The rests, for a test: key and frame.
pub fn rests() -> HashMap<String, Frame> {
    let at = now();
    let mut rests = lock(&RESTS);
    rests.retain(|e| e.3.is_none_or(|gone| at.saturating_duration_since(gone).as_secs_f64() * 1000.0 <= 100.0));
    rests.iter().map(|e| (e.1.to_string(), e.2)).collect()
}

/// Samples the frames for `window_ms` after an event: the time to the first
/// one, then each frame's interval, and says the worst and how many ran over
/// `budget_ms`. The scenes call it as they press, flights on and off, so
/// `docs/design/shared-element-transitions.md` section 9's numbers come from
/// the app's own clock (`GITHAGO_PROBE=flight` shows the lines).
pub fn watch(label: &'static str, window_ms: f64, budget_ms: f64) {
    let t0 = ms();
    nsh_core::prelude::spawn(async move {
        let mut last = t0;
        let mut first = None;
        let (mut frames, mut over, mut worst) = (0usize, 0usize, 0.0_f64);
        loop {
            nsh_core::prelude::next_frame().await;
            let at = ms();
            first.get_or_insert(at - t0);
            if frames > 0 {
                let gap = at - last;
                worst = worst.max(gap);
                over += usize::from(gap > budget_ms);
            }
            frames += 1;
            last = at;
            if at - t0 > window_ms {
                break;
            }
        }
        note(format!(
            "frames {label}: first {:.1} ms after the event, {frames} frames in {window_ms:.0} ms, worst gap {worst:.1} ms, {over} over {budget_ms:.1} ms",
            first.unwrap_or(0.0)
        ));
    });
}
