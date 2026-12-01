//! The history's entrance on the first read (docs/design/redesign.md §7,
//! #28), as plain numbers: one progress `t` runs 0 → 1 over
//! `motion::ENTRANCE`, and every row in view reads its parts off it. The
//! graph's line runs down all of them as one drawing (row `i` shows its
//! stretch of the line while the line crosses it), each node pops as the
//! line reaches it, and each row's text fades in as the line reaches the
//! row's top, in place. Rows below the fold have no part in it.

/// The share of `t` the line takes to run down every row in view.
pub const LINE: f32 = 0.6;
/// The share of `t` a node takes to pop once the line reaches it.
pub const POP: f32 = 0.2;
/// The share of `t` a row's text takes to fade in once the line reaches
/// the row's top.
pub const FADE: f32 = 0.4;
/// A node's scale as it starts to pop.
pub const NODE_FROM: f32 = 0.6;

/// When (in `t`) the line reaches `y` rows down the `rows` in view: it
/// starts quick and settles at the last row (an ease-out, `1 − (1 − τ)²`
/// inverted), so it is continuous across rows, each row a straight piece.
pub fn line_at(y: f32, rows: usize) -> f32 {
    let p = (y / rows.max(1) as f32).clamp(0.0, 1.0);
    LINE * (1.0 - (1.0 - p).sqrt())
}

/// Where in `t` row `slot` of `rows` moves: each a pair `[from, to]`,
/// ascending.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steps {
    /// The line crosses the row, top to bottom.
    pub line: [f32; 2],
    /// The node pops (scale `NODE_FROM` → 1, opacity 0 → 1).
    pub node: [f32; 2],
    /// The text fades in (opacity 0 → 1).
    pub text: [f32; 2],
}

pub fn steps(slot: usize, rows: usize) -> Steps {
    let i = slot as f32;
    let top = line_at(i, rows);
    let mid = line_at(i + 0.5, rows);
    Steps { line: [top, line_at(i + 1.0, rows)], node: [mid, mid + POP], text: [top, top + FADE] }
}

/// The rows the entrance covers: as many as fit `height` (the history's,
/// `row_h` each; `fallback` before it is measured), and no more than there
/// are (`listed` commits, the work in progress above them as `lead`).
pub fn rows_in_view(height: Option<f32>, row_h: f32, fallback: usize, listed: usize, lead: usize) -> usize {
    let fit = height.map_or(fallback, |h| (h / row_h).ceil().max(0.0) as usize);
    fit.min(listed + lead)
}

/// The height the rows in view are counted in: the history's, once
/// measured; before that the window's (`window`, 0 while it has none),
/// which is taller than the history, so no row in view is left out.
pub fn counted_height(measured: Option<f32>, window: f32) -> Option<f32> {
    measured.or((window > 0.0).then_some(window))
}

/// Whether a row's cell, made for row `first`, drops its part in the
/// entrance now that it shows row `now`: its steps are `first`'s, so a
/// cell the list recycled (or that rows coming in above moved) shows its
/// row whole.
pub fn drops(first: usize, now: usize) -> bool {
    first != now
}

/// Debug builds only, for tests: the entrances played, by repository.
#[cfg(debug_assertions)]
pub mod probe {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// One entrance.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub struct Play {
        /// The rows it covers (0 when it shows everything at once: reduced
        /// motion).
        pub rows: usize,
        /// `t` as it started, read back from where it moves.
        pub start: Option<f32>,
        /// `t` as the entrance ended.
        pub end: Option<f32>,
        /// How long it ran, in the app's milliseconds.
        pub ran_ms: Option<f64>,
    }

    static PLAYS: Mutex<BTreeMap<PathBuf, Vec<Play>>> = Mutex::new(BTreeMap::new());

    fn key(dir: &Path) -> PathBuf {
        std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
    }

    fn last(dir: &Path, f: impl FnOnce(&mut Play)) {
        let mut plays = PLAYS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(p) = plays.entry(key(dir)).or_default().last_mut() {
            f(p);
        }
    }

    pub(crate) fn started(dir: &Path, rows: usize) {
        PLAYS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(key(dir)).or_default().push(Play { rows, ..Play::default() });
    }

    pub(crate) fn read_start(dir: &Path, t: f32) {
        last(dir, |p| p.start = Some(t));
    }

    pub(crate) fn ended(dir: &Path, t: f32, ran_ms: f64) {
        last(dir, |p| {
            p.end = Some(t);
            p.ran_ms = Some(ran_ms);
        });
    }

    /// The entrances the history of the repository at `dir` played so far.
    pub fn plays_of(dir: &Path) -> Vec<Play> {
        PLAYS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key(dir)).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linear `[from, to]` → 0..1, clamped: what a part shows at `t`, as
    /// the interpolations bound to it do.
    fn share(t: f32, [from, to]: [f32; 2]) -> f32 {
        ((t - from) / (to - from)).clamp(0.0, 1.0)
    }

    #[test]
    fn the_line_is_one_stroke_down_the_rows() {
        let rows = 26;
        assert_eq!(line_at(0.0, rows), 0.0);
        assert!((line_at(rows as f32, rows) - LINE).abs() < 1e-6);
        for i in 0..rows - 1 {
            let (a, b) = (steps(i, rows), steps(i + 1, rows));
            // Where one row's piece ends the next one's starts.
            assert_eq!(a.line[1], b.line[0]);
            assert!(a.line[0] < a.line[1], "row {i} ascends");
            // The node pops as the line reaches it, the text with the row.
            assert!(a.node[0] > a.line[0] && a.node[0] < a.line[1]);
            assert_eq!(a.text[0], a.line[0]);
        }
    }

    #[test]
    fn at_zero_nothing_shows_and_at_one_everything_rests() {
        for rows in [1, 3, 26, 60] {
            for i in 0..rows {
                let s = steps(i, rows);
                for part in [s.line, s.node, s.text] {
                    assert_eq!(share(0.0, part), 0.0, "row {i} of {rows} at 0");
                    assert_eq!(share(1.0, part), 1.0, "row {i} of {rows} at 1");
                }
            }
        }
    }

    #[test]
    fn the_text_fades_in_row_order() {
        let rows = 20;
        let t = 0.3;
        let shown = (0..rows).map(|i| share(t, steps(i, rows).text)).collect::<Vec<_>>();
        assert!(shown.windows(2).all(|w| w[0] >= w[1]), "{shown:?}");
        assert!(shown[0] > 0.0 && shown[rows - 1] < 1.0);
    }

    #[test]
    fn it_covers_the_rows_in_view_and_no_more_than_there_are() {
        assert_eq!(rows_in_view(Some(800.0), 32.0, 30, 500, 0), 25);
        assert_eq!(rows_in_view(Some(810.0), 32.0, 30, 500, 1), 26);
        assert_eq!(rows_in_view(Some(800.0), 32.0, 30, 3, 1), 4);
        assert_eq!(rows_in_view(None, 32.0, 30, 500, 0), 30);
    }

    #[test]
    fn before_the_history_is_measured_the_window_counts() {
        assert_eq!(counted_height(Some(700.0), 900.0), Some(700.0), "the history's, once measured");
        assert_eq!(counted_height(None, 900.0), Some(900.0), "the window's before");
        assert_eq!(counted_height(None, 0.0), None, "the fallback with neither");
        // The window's covers at least the rows the history shows.
        let window = rows_in_view(counted_height(None, 900.0), 32.0, 30, 500, 1);
        let history = rows_in_view(counted_height(Some(760.0), 900.0), 32.0, 30, 500, 1);
        assert!(window >= history, "{window} < {history}");
        assert_ne!(window, 30, "not the fallback");
    }

    #[test]
    fn a_recycled_cell_drops_its_part() {
        assert!(!drops(3, 3), "the row it was made for");
        assert!(drops(3, 40), "recycled for another row");
        assert!(drops(0, 1), "moved by a row coming in above");
    }
}
