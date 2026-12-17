//! Debug builds only: what the rail's selection fill and a tab's first
//! read did, in order, with milliseconds since the last press
//! (docs/design/rail-first-show.md §7.1). Tests read it back
//! ([`events`]); `GITHAGO_RAIL_TRACE=1` also logs each line to stderr.
//! Time is the app's clock (a manual one in headless tests).

use std::sync::Mutex;

use nsh_core::time::{Instant, now};

/// One thing that happened.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// `press`, `target`, `mount`, `tab`, `y`, `land`, `rows`, `ready`, and the
    /// history's `prefetch` (a range) and GitHub `batch` asked.
    pub kind: &'static str,
    /// Milliseconds since the last `press`.
    pub ms: f64,
    pub detail: String,
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static PRESS: Mutex<Option<Instant>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn traced() -> bool {
    std::env::var_os("GITHAGO_RAIL_TRACE").is_some_and(|v| v == "1")
}

/// Notes `kind` with `detail`.
pub fn record(kind: &'static str, detail: impl Into<String>) {
    let at = now();
    let ms = lock(&PRESS).map_or(0.0, |p| at.saturating_duration_since(p).as_secs_f64() * 1000.0);
    let detail = detail.into();
    if traced() {
        eprintln!("rail-trace {ms:8.1} ms {kind:<6} {detail}");
    }
    lock(&EVENTS).push(Event { kind, ms, detail });
}

/// A tab is pressed: the clock restarts.
pub fn press(id: u64, read_before: bool) {
    *lock(&PRESS) = Some(now());
    record("press", format!("tab {id}, read before: {read_before}"));
}

/// Every event so far.
pub fn events() -> Vec<Event> {
    lock(&EVENTS).clone()
}

/// How many events of `kind` since the last `press`.
pub fn count_since_press(kind: &str) -> usize {
    let events = lock(&EVENTS);
    let from = events.iter().rposition(|e| e.kind == "press").unwrap_or(0);
    events[from..].iter().filter(|e| e.kind == kind).count()
}

/// Forgets everything.
pub fn clear() {
    lock(&EVENTS).clear();
    *lock(&PRESS) = None;
}

/// Whether a press is still within `ms` of now (the sampler's window).
pub fn within(ms: f64) -> bool {
    lock(&PRESS).is_some_and(|p| now().saturating_duration_since(p).as_secs_f64() * 1000.0 <= ms)
}
