//! The middle pane: the history, one row per commit (its refs, graph,
//! summary, author, date and id), with the work in progress on top while
//! the tree has changes. Each row's graph is one canvas.

use std::f32::consts::TAU;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::canvas::{LineCap, LineJoin};
use nsh_core::prelude::*;

use crate::actions::CommitAction;
use crate::entrance;
use crate::find;
use crate::git::{Change, DiffSource, RefKind};
use crate::graph::{self, Row, Seg};
use crate::keymap::CommandId;
use crate::prefs::Prefs;
use crate::settings::{AuthorDisplay, HistoryColumns, history_cols};
use crate::store::{Store, store};
use crate::ui::controls::{
    self, RefKind as ChipKind, RefLabel, Size, Tone, Variant, avatar_bound, empty_state, field_error, hint, hint_bound, icon_button,
    matched_text, ref_chip_interactive, ref_chip_menu, ref_stack_with_menu, row_button, search_field_hinted, skeleton, skeleton_bar,
};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::row_fit::{GAP, MARK_GAP};
use crate::ui::theme::{self as t, graph as g, motion, row_fit, size, typography::Type};
use crate::ui::theme::{zpx, zpx_text};
use crate::workspace::workspace;

const AVATAR: f32 = 20.0;
/// Before the chips in the refs column; they run up to the graph.
const REFS_INSET: f32 = 4.0;
/// The summary's least room (points at 100 %) before the refs column gives way.
const SUMMARY_MIN: f32 = 120.0;
/// Narrower than this the refs column shows no chip worth reading: it is hidden.
const REFS_KEEP: f32 = 40.0;
/// The least the graph narrows to in a very narrow history (points at 100 %):
/// lane 0's node with HEAD's ring and the bar
/// (`INSET + PITCH / 2 + NODE / 2 + HEAD_GAP + HEAD_RING + BAR`, 37.5) whole.
const GRAPH_KEEP: f32 = 40.0;
/// The graph column's least width (points at 100 %) that shows its header label.
const GRAPH_LABEL_MIN: f32 = 56.0;
/// The author column's least width (points at 100 %) that shows its header's
/// word beside the count of highlighted authors.
const AUTHOR_WORD_MIN: f32 = 72.0;
/// Height of the resizable column header bar above the commit list.
const HEADER_H: f32 = 28.0;
/// How long after its last move the list counts as at rest (ms), when a
/// ref stack's popover may open again.
const SCROLL_REST: u64 = 120;

/// What a row needs of its list: its element (the viewport a ref stack's
/// popover stays in) and whether it is at rest.
#[derive(Clone, Copy)]
struct ListView {
    area: ElementRef,
    rest: Signal<bool>,
}

/// Resolved column widths for every history row (refs is always fixed,
/// others respect user resize overrides).
#[derive(Clone, Copy, PartialEq, Debug)]
struct RowCols {
    refs: f32,
    graph: f32,
    author_w: f32,
    author: bool,
    date_w: f32,
    date: bool,
    id_w: f32,
    id: bool,
    mark: f32,
}

fn resolve_cols(width: Option<f32>, cols: HistoryColumns, lanes: usize, author_display: AuthorDisplay, on_github: bool) -> RowCols {
    let mark = if on_github { row_fit::MARK_W } else { 0.0 };
    let refs = cols.refs;
    let graph = cols.graph.unwrap_or_else(|| g::width(lanes));
    let author_w = cols.author.unwrap_or_else(|| author_display.default_width());
    let date_w = cols.date;
    let id_w = cols.id + mark;
    let mut out = RowCols { refs, graph, author_w, author: true, date_w, date: true, id_w, id: true, mark };
    let Some(w) = width else { return out };
    // The summary starts `GAP` after the graph's bar and ends `GAP` before
    // the row's edge.
    let summary_room = |c: &RowCols| {
        w - 2.0 * GAP
            - c.refs
            - c.graph
            - if c.author { GAP + c.author_w } else { 0.0 }
            - if c.date { GAP + c.date_w } else { 0.0 }
            - if c.id { GAP + c.id_w } else { 0.0 }
    };
    if cols.graph.is_none() {
        // docs/design/history-rows.md's order, until the summary has
        // `SUMMARY_MIN`: the date drops, the id drops, the refs shrink
        // toward `REFS_MIN` (a chip keeps its whole name while it can),
        // the author drops, then the graph caps toward `GRAPH_MIN` (its
        // lanes clip at the bar). A shrinking step takes only the
        // deficit. A width the user dragged is honoured.
        let steps: [fn(&mut RowCols, f32); 5] = [
            |c, _| c.date = false,
            |c, _| c.id = false,
            |c, d| c.refs = (c.refs - d).max(row_fit::REFS_MIN.min(c.refs)),
            |c, _| c.author = false,
            |c, d| c.graph = (c.graph - d).max(row_fit::GRAPH_MIN.min(c.graph)),
        ];
        for step in steps {
            let short = row_fit::SUMMARY_MIN - summary_room(&out);
            if short <= 0.0 {
                break;
            }
            step(&mut out, short);
        }
        // Still short (a very narrow history): the last-resort rules below.
    }
    // Keep refs fixed; only drop trailing meta columns if the viewport is very narrow.
    if summary_room(&out) < 160.0 {
        out.date = false;
    }
    if summary_room(&out) < 140.0 {
        out.id = false;
    }
    if summary_room(&out) < 120.0 {
        out.author = false;
    }
    // Then the refs column gives way (its chips ellipsize, and under
    // `REFS_KEEP` it is hidden), so the graph and the summary keep the room.
    let short = SUMMARY_MIN - summary_room(&out);
    if short > 0.0 {
        out.refs = (out.refs - short).max(0.0);
        if out.refs < REFS_KEEP {
            out.refs = 0.0;
        }
    }
    // Last, the graph itself narrows (its far lanes clip) to a lane or two,
    // so the summary is never left a sliver.
    let short = SUMMARY_MIN - summary_room(&out);
    if short > 0.0 {
        out.graph = (out.graph - short).max(out.graph.min(GRAPH_KEEP));
    }
    out
}

impl RowCols {
    /// These widths (points at 100 %) at the window's zoom `z`.
    fn zoomed(self, z: f32) -> Self {
        let zf = |w: f32| crate::ui::theme::zoom::scaled(w, z);
        Self {
            refs: zf(self.refs),
            graph: zf(self.graph),
            author_w: zf(self.author_w),
            date_w: zf(self.date_w),
            id_w: zf(self.id_w),
            mark: zf(self.mark),
            ..self
        }
    }
}

/// The columns for a history `width` points wide at the window's zoom: the
/// rule runs in points at 100 % (so the columns give way in their usual
/// order at every zoom), and its widths are shown at the zoom.
fn fitted(width: Option<f32>, cols: HistoryColumns, lanes: usize, author_display: AuthorDisplay, on_github: bool) -> RowCols {
    let z = t::z();
    resolve_cols(width.map(|w| w / z), cols, lanes, author_display, on_github).zoomed(z)
}

type Fit = Memo<RowCols>;

/// The rows the entrance covers when neither the history nor the window
/// has a height yet.
const ENTRANCE_ROWS: usize = 32;
/// Past a canvas's edges, for the entrance's clip.
const FAR: f32 = 4096.0;

/// The history's entrance on the first read (`crate::entrance`): one
/// progress `t`, 0 → 1 over `motion::ENTRANCE`, that the rows in view
/// (the work in progress first, when it shows) read their parts off.
/// Rows made after it ended, or below the fold, have none.
#[derive(Clone, Copy)]
struct Entrance {
    t: AnimatedValue,
    /// The rows it covers, the work in progress among them as `lead`;
    /// settled by whichever row asks first ([`Entrance::begin`]).
    rows: Stored<Option<(usize, usize)>>,
    /// The history's height, for the rows in view.
    height: Signal<Option<f32>>,
}

/// What one row of the entrance binds: the height of its line shown, its
/// node's scale and opacity, its text's opacity.
#[derive(Clone, Copy)]
struct Parts {
    line: AnimatedNode,
    scale: AnimatedNode,
    alpha: AnimatedNode,
    text: AnimatedNode,
}

impl Entrance {
    fn new() -> Self {
        Self { t: animated_value(0.0), rows: stored(None), height: signal(None) }
    }

    /// The rows it covers and the lead: as many as fit the history, at
    /// most as many as there are; none once the first read's wave is over
    /// or under reduced motion.
    fn begin(self, store: Store) -> (usize, usize) {
        if let Some(r) = self.rows.get() {
            return r;
        }
        let r = untracked(|| {
            if !store.wave() || reduce_motion() {
                return (0, 0);
            }
            let lead = usize::from(store.wip_shows());
            let listed = store.with_listed(<[crate::git::Commit]>::len);
            // Before the history is measured, the window's height: no
            // row in view is left out.
            let height = entrance::counted_height(self.height.get(), window().height.0);
            (entrance::rows_in_view(height, t::row_h(), ENTRANCE_ROWS, listed, lead), lead)
        });
        self.rows.replace(Some(r));
        r
    }

    /// The parts of the row at `slot` (the work in progress is slot 0
    /// when it leads), while the entrance covers it. With `dropped`, they
    /// read the entrance's progress until it is set to 1 (the row's cell
    /// came to show another row), then show the row whole.
    fn parts(self, store: Store, slot: usize, dropped: Option<AnimatedValue>) -> Option<Parts> {
        let (rows, _) = self.begin(store);
        if slot >= rows || !store.wave() {
            return None;
        }
        let s = entrance::steps(slot, rows);
        // t, or 1 once dropped: t · (1 − d) + d.
        let progress = match dropped {
            Some(d) => self.t.node().mul(&d.interpolate(&[0.0, 1.0], &[1.0, 0.0])).add(&d),
            None => *self.t.node(),
        };
        let out = Interpolation { easing: Easing::EaseOut, ..Interpolation::default() };
        let ramp =
            |[a, b]: [f32; 2], from: f32| progress.interpolate_with(&[a, b], nsh_core::animation::Output::Numbers(vec![from, 1.0]), out);
        Some(Parts {
            line: progress.interpolate(&s.line, &[0.0, t::ROW_H]),
            scale: ramp(s.node, entrance::NODE_FROM),
            alpha: ramp(s.node, 0.0),
            text: ramp(s.text, 0.0),
        })
    }

    /// A commit row's parts, by the index its cell shows first: once the
    /// cell shows another (the list recycled it, or rows came in above),
    /// it has none, its row drawn whole.
    fn row(self, store: Store, at: Position) -> Option<Parts> {
        let (_, lead) = self.begin(store);
        let first = untracked(|| at.index());
        let dropped = animated_value(0.0);
        let parts = self.parts(store, first + lead, Some(dropped))?;
        effect(move || {
            if entrance::drops(first, at.index()) {
                dropped.set(1.0);
            }
        });
        Some(parts)
    }
}

/// `p` with what follows shown only above the entrance's line.
fn clip_to_line(p: Painter, enter: Option<&Parts>) -> Painter {
    let Some(e) = enter else { return p };
    p.save().begin_path().move_to(-FAR, -FAR).line_to(FAR, -FAR).line_to(FAR, &e.line).line_to(-FAR, &e.line).close_path().clip()
}

/// `p` with what follows popping in around (`x`, `y`): the entrance's
/// node.
fn pop_at(p: Painter, enter: Option<&Parts>, x: f32, y: f32) -> Painter {
    let Some(e) = enter else { return p };
    p.save().global_alpha(&e.alpha).translate(x, y).scale(&e.scale, &e.scale).translate(-x, -y)
}

/// Ends [`clip_to_line`] or [`pop_at`].
fn end_part(p: Painter, enter: Option<&Parts>) -> Painter {
    if enter.is_some() { p.restore() } else { p }
}

/// `v` fading in with the entrance's text.
fn text_part<V: nsh_core::element::Element>(v: V, enter: Option<Parts>) -> V {
    match enter {
        Some(e) => v.bind_opacity(&e.text),
        None => v,
    }
}

/// `YYYY-MM-DD` of a Unix time, in the local time zone.
pub fn format_date(secs: i64) -> String {
    format_date_at(secs, local_offset(secs))
}

/// `YYYY-MM-DD HH:MM` (24 h) of a Unix time, in the local time zone.
pub fn format_date_time(secs: i64) -> String {
    format_date_time_at(secs, local_offset(secs))
}

/// The local time zone's offset from UTC at `secs`, in seconds (daylight
/// saving included); 0 when it can't be told.
fn local_offset(secs: i64) -> i64 {
    use chrono::{Offset, TimeZone};
    chrono::Local
        .timestamp_opt(secs, 0)
        .earliest()
        .map_or(0, |t| i64::from(t.offset().fix().local_minus_utc()))
}

/// `YYYY-MM-DD` of `secs` shifted by `offset` seconds.
fn format_date_at(secs: i64, offset: i64) -> String {
    let (y, m, d) = civil(secs + offset);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM-DD HH:MM` of `secs` shifted by `offset` seconds.
fn format_date_time_at(secs: i64, offset: i64) -> String {
    let local = secs + offset;
    let of_day = local.rem_euclid(86_400);
    format!("{} {:02}:{:02}", format_date_at(secs, offset), of_day / 3600, of_day % 3600 / 60)
}

/// The year, month and day of a Unix time read as UTC.
fn civil(secs: i64) -> (i64, i64, i64) {
    // Howard Hinnant's days-to-civil.
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// What one history row shows, computed once per row (a memo): its
/// bindings read fields of it.
#[derive(Clone, PartialEq, Default)]
struct RowInfo {
    id: SharedString,
    row: Row,
    /// What the row's graph is colored by (Settings ▸ Graph colors).
    ink: graph::RowInk,
    summary: SharedString,
    author: SharedString,
    initials: SharedString,
    first_letter: SharedString,
    /// The author's e-mail, lower case: the key of their portrait.
    email: SharedString,
    hue: usize,
    date: SharedString,
    short: SharedString,
    chips: Vec<crate::git::Decoration>,
    head: bool,
    label: SharedString,
    /// The row is a stash (docs/design/stash-graph.md): `summary` is its
    /// message, `branch` the branch it was made on (empty for none), `tip`
    /// git's whole subject.
    stash: bool,
    branch: SharedString,
    tip: SharedString,
    /// The row is another worktree's work in progress
    /// (docs/design/worktree-wip.md); `stash` is set too, for the graph.
    /// `band_lane` is its HEAD commit's ink, which colours its band, bar
    /// and chip; `name` is the folder, `path` the worktree, `on` the short
    /// sha it is on and `changed` the count `git status` printed.
    wip: bool,
    band_lane: Option<usize>,
    name: SharedString,
    path: SharedString,
    on: SharedString,
    changed: usize,
}

fn row_info(store: Store, index: usize) -> Option<RowInfo> {
    let row = store.rows.with(|r| r.get(index).copied())?;
    let ink = store.inks().with(|i| i.row_ink(index, &row));
    // Narrowed, so a refresh that changes neither does not make every row
    // build again, and no row clones the remote branches.
    let more = store.narrow().more.get();
    let remote = store.narrow().remote_names.get();
    let sha = lit_sha(store);
    let author_q = lit(store).map(|q| q.to_lowercase());
    let matches = store.search().lit.with(|l| l.as_ref().map(|l| l.set.clone()));
    store.with_listed(|commits| {
        let c = commits.get(index)?;
        if let Some(s) = &c.stash {
            return Some(stash_info(commits, c, s, row, ink, more));
        }
        if let Some(w) = &c.worktree {
            let below = commits.iter().skip(index + 1).position(|x| x.id == w.head).map(|j| index + 1 + j);
            let band_lane = below
                .and_then(|j| store.rows.with(|r| r.get(j).map(|r| store.inks().with(|i| i.row_ink(j, r).node()))))
                .unwrap_or_else(|| ink.node());
            return Some(worktree_info(c, w, row, ink, band_lane));
        }
        let chips = c.decorations_in(|name| remote.contains(name));
        let head = c.is_head();
        let date = format_date(c.time);
        // Every name at the commit, as git spells them.
        let names = c
            .refs
            .iter()
            .filter(|r| *r != "HEAD" && !r.ends_with("/HEAD"))
            .map(|r| r.strip_prefix("HEAD -> ").or_else(|| r.strip_prefix("tag: ")).unwrap_or(r))
            .collect::<Vec<_>>();
        let mut label = format!("{}, {}, {date}, commit {}", c.summary, c.author, c.short_id());
        if let Some(q) = sha.as_ref().filter(|q| find::id_window(&c.id, q).is_some()) {
            label.push_str(&format!(", sha contains {q}"));
        }
        if author_q.as_ref().is_some_and(|q| format!("{} <{}>", c.author, c.email).to_lowercase().contains(q.as_str())) {
            label.push_str(", author matches");
        }
        if matches.as_ref().is_some_and(|m| m.contains(&c.id)) {
            label.push_str(", matches search");
        }
        if row.is_merge() {
            label.push_str(", merge");
        }
        if head {
            label.push_str(", HEAD");
        }
        for n in names {
            label.push_str(", ");
            label.push_str(n);
        }
        let hue_key = if c.author.trim().is_empty() { &c.email } else { &c.author };
        Some(RowInfo {
            id: c.id.clone().into(),
            row,
            ink,
            summary: c.summary.clone().into(),
            author: c.author.clone().into(),
            initials: controls::initials(&c.author).into(),
            first_letter: controls::first_letter(&c.author).into(),
            email: c.email.trim().to_lowercase().into(),
            hue: controls::hue_of(hue_key),
            date: date.into(),
            short: c.short_id().to_owned().into(),
            chips,
            head,
            label: label.into(),
            stash: false,
            branch: SharedString::default(),
            tip: SharedString::default(),
            ..RowInfo::default()
        })
    })
}

/// What a stash's row shows: no author, its message for the summary and
/// the branch it was made on after it, and for the screen reader where it was
/// made (`Stash stash@{0}, try it, on main, 2026-03-04, made on 1a2b3c4`).
fn stash_info(
    commits: &[crate::git::Commit],
    c: &crate::git::Commit,
    s: &crate::git::Stash,
    row: Row,
    ink: graph::RowInk,
    more: bool,
) -> RowInfo {
    let date = format_date(c.time);
    let branch = s.branch().filter(|b| !b.starts_with('(')).unwrap_or_default();
    // The base's id is known even when its page is not loaded (or it is
    // far below, its connector left out).
    let listed = commits.iter().find(|x| x.id == s.base);
    let short = listed.map_or(&s.base[..s.base.len().min(7)], crate::git::Commit::short_id);
    let on = if branch.is_empty() { String::new() } else { format!(", on {branch}") };
    let made = match (s.base.is_empty(), listed, more) {
        (true, _, _) => "base commit not in the history".to_owned(),
        (false, None, false) => format!("made on {short}, base commit not in the history"),
        _ => format!("made on {short}"),
    };
    let label = format!("Stash {}, {}{on}, {date}, {made}", s.name, s.label());
    RowInfo {
        id: c.id.clone().into(),
        row,
        ink,
        summary: s.label().into(),
        date: date.into(),
        short: c.short_id().to_owned().into(),
        chips: c.decorations(&[]),
        label: label.into(),
        stash: true,
        branch: branch.into(),
        tip: format!("{} · {}", s.name, s.message).into(),
        ..RowInfo::default()
    }
}

/// What another worktree's work in progress row shows, and for the screen
/// reader (`Work in progress in worktree app, 3 changed files, on 1a2b3c4,
/// branch main`).
fn worktree_info(c: &crate::git::Commit, w: &crate::git::WorktreeWip, row: Row, ink: graph::RowInk, band_lane: usize) -> RowInfo {
    let on: String = w.head.chars().take(7).collect();
    let branch = w.branch.clone().unwrap_or_default();
    let files = if w.changed == 1 { "1 changed file".to_owned() } else { format!("{} changed files", w.changed) };
    let at = if branch.is_empty() { "detached".to_owned() } else { format!("branch {branch}") };
    let label = format!("Work in progress in worktree {}, {files}, on {on}, {at}", w.name);
    let tip = format!("{} · {} · {}", w.name, tilde(&w.path), if branch.is_empty() { "detached" } else { &branch });
    RowInfo {
        id: c.id.clone().into(),
        row,
        ink,
        summary: "// WIP".into(),
        chips: c.decorations(&[]),
        label: label.into(),
        stash: true,
        wip: true,
        band_lane: Some(band_lane),
        branch: branch.into(),
        tip: tip.into(),
        name: w.name.clone().into(),
        path: w.path.clone().into(),
        on: on.into(),
        changed: w.changed,
        ..RowInfo::default()
    }
}

/// `path` with the home folder as `~`.
fn tilde(path: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && path.strip_prefix(home.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('/')) => {
            format!("~{}", &path[home.len()..])
        }
        _ => path.to_owned(),
    }
}

/// The row of the commit HEAD is at, and its lane.
/// How the work in progress's dashed line meets a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WipLine {
    None,
    /// A row above HEAD (a stash newer than it): the line passes through.
    Through(usize),
    /// HEAD's row: the line ends at its node.
    End,
}

/// The work in progress's line at row `index`: it runs down HEAD's lane
/// from the work in progress to HEAD, through the stash rows newer than
/// HEAD, when no row between uses that lane.
fn wip_line(store: Store, head: Memo<Option<(usize, usize, bool)>>, index: usize) -> WipLine {
    if !store.wip_shows() {
        return WipLine::None;
    }
    match head.get() {
        Some((at, _, true)) if index == at => WipLine::End,
        Some((at, lane, true)) if index < at => WipLine::Through(lane),
        _ => WipLine::None,
    }
}

/// HEAD's row and lane, and whether the work in progress's line can reach
/// it: no row above it uses its lane.
fn wip_head(store: Store) -> Option<(usize, usize, bool)> {
    let (at, lane) = head_at(store)?;
    Some((at, lane, store.rows.with(|r| wip_clear(r, at, lane))))
}

/// No row of `rows` above `at` uses `lane`.
fn wip_clear(rows: &[graph::Row], at: usize, lane: usize) -> bool {
    let bit = 1u64 << lane.min(graph::MAX_LANES - 1);
    rows.iter().take(at).all(|r| r.lane as usize != lane && (r.top | r.bottom | r.links) & bit == 0)
}

fn head_at(store: Store) -> Option<(usize, usize)> {
    let at = store.with_listed(|c| c.iter().position(crate::git::Commit::is_head))?;
    store.rows.with(|r| r.get(at).map(|r| (at, r.lane as usize)))
}

fn stroke_path(mut p: Painter, start: graph::P, segs: &[Seg]) -> Painter {
    let pt = |(x, y): graph::P| Point::new(px(x), px(y));
    p = p.begin_path().move_to(start.0, start.1);
    for seg in segs {
        p = match *seg {
            Seg::Line((x, y)) => p.line_to(x, y),
            Seg::Cubic(a, b, to) => p.bezier_curve_to(pt(a), pt(b), pt(to)),
        };
    }
    p.stroke()
}

/// One row's graph: the ref line, the lanes, the curves, then the node;
/// while the entrance plays (`enter`), the lanes drawn down to its line
/// and the node and ref line popping in.
fn paint(info: &RowInfo, wip_above: WipLine, selected: bool, refs_shown: bool, faded: bool, enter: Option<&Parts>) -> Painter {
    let merge = info.row.is_merge();
    let mut geo = g::geometry(info.head, merge);
    let wip = info.wip;
    let stash = info.row.stash || wip;
    if stash {
        geo.edge = if wip { g::NODE / 2.0 } else { g::STASH_MARK / 2.0 };
    }
    let lane = info.row.lane as usize;
    let (x, m) = (geo.x(lane), geo.mid());
    let ink = move |i: usize| color(t::lane(i));
    let node_ink = info.ink.node();
    // A stash is neutral: its mark, its connector and its ref line.
    let muted = color(if selected { theme().foreground } else { theme().muted_foreground });
    let quiet = color(theme().muted_foreground);
    // Drawn in points at 100 % under the zoom's scale, so a lane, a node
    // and a ring keep their proportions at every step.
    let s = t::graph_scale();
    let mut p = Painter::new().scale(s, s).line_cap(LineCap::Round).line_join(LineJoin::Round);
    if !info.chips.is_empty() && refs_shown {
        // Under everything, so the lanes it passes cross it: from the
        // canvas's leading edge, where the refs column's chips end, to the
        // node, so the names point at their commit.
        p = end_part(
            pop_at(p, enter, x, m)
                .begin_path()
                .move_to(0.0, m)
                .line_to(x - geo.edge, m)
                .stroke_color(if stash { quiet } else { ink(node_ink) })
                .line_width(g::REF_LINE)
                .stroke(),
            enter,
        );
    }
    p = clip_to_line(p, enter).line_width(g::LINE);
    // The lead's faint line, unless the work in progress's dashed line
    // already runs down lane 0 to it.
    let wip_lane = match wip_above {
        WipLine::Through(through) => Some(through),
        WipLine::End => Some(lane),
        WipLine::None => None,
    };
    if let Some((from, to)) = graph::ghost(&info.row, geo).filter(|_| wip_lane != Some(0)) {
        p = stroke_path(p.stroke_color(color(t::lane_ghost(info.ink.of(graph::Flow::Above(0))))), from, &[Seg::Line(to)]);
    }
    for s in graph::strokes(&info.row, geo) {
        p = if s.dashed {
            stroke_path(p.line_dash(&[px(g::DASH), px(g::DASH)]).stroke_color(quiet), s.start, &s.segs).line_dash(&[])
        } else {
            stroke_path(p.stroke_color(ink(info.ink.of(s.flow))), s.start, &s.segs)
        };
    }
    if wip_above != WipLine::None {
        // The work in progress hangs off HEAD: dashed, in the muted ink.
        let (x, end) = match wip_above {
            WipLine::Through(lane) => (geo.x(lane), t::ROW_H),
            _ => (x, m - geo.edge),
        };
        p = p
            .line_dash(&[px(g::DASH), px(g::DASH)])
            .stroke_color(color(theme().muted_foreground))
            .begin_path()
            .move_to(x, 0.0)
            .line_to(x, end)
            .stroke()
            .line_dash(&[]);
    }
    p = pop_at(end_part(p, enter), enter, x, m);
    // A row whose author is not highlighted: its marks fade, its lanes
    // (every row's they cross) do not (docs/design/author-highlight.md §3).
    if faded {
        p = p.save().global_alpha(t::FADED);
    }
    if wip {
        // The work in progress's own node: a hollow ring, the page
        // showing through it.
        let r = g::NODE / 2.0 - g::LINE / 2.0;
        p = p
            .begin_path()
            .arc(x, m, r, 0.0, TAU)
            .fill_color(color(theme().background))
            .fill()
            .line_width(g::LINE)
            .stroke_color(quiet)
            .begin_path()
            .arc(x, m, r, 0.0, TAU)
            .stroke();
    } else if stash {
        // A dashed hollow circle, the page showing through its lines.
        let r = (g::STASH_MARK - g::STASH_LINE) / 2.0;
        p = p
            .begin_path()
            .arc(x, m, r, 0.0, TAU)
            .fill_color(color(theme().background))
            .fill()
            .line_width(g::STASH_LINE)
            .stroke_color(muted)
            .line_dash(&[px(g::DASH), px(g::DASH)])
            .begin_path()
            .arc(x, m, r, 0.0, TAU)
            .stroke()
            .line_dash(&[]);
    } else if merge {
        // A merge is a small solid dot in its lane's colour.
        p = p.fill_color(ink(node_ink)).begin_path().arc(x, m, g::MERGE_DOT / 2.0, 0.0, TAU).fill();
    }
    if info.head {
        p = p
            .begin_path()
            .arc(x, m, g::head_ring(merge), 0.0, TAU)
            .line_width(g::HEAD_RING)
            .stroke_color(color(theme().foreground))
            .stroke();
    }
    if faded {
        p = p.restore();
    }
    end_part(p, enter)
}

/// A commit's node, over the canvas: the author's portrait (GitHub's, from
/// the checks' answers) clipped round, or their initials on a disc of their
/// colour, inside a ring in the lane's colour. A merge, a stash and the
/// work in progress have none (the canvas draws their marks).
fn graph_avatar_dot(store: Store, info: Memo<Option<RowInfo>>, enter: Option<Parts>) -> View {
    #[derive(PartialEq)]
    struct Node {
        x: f32,
        y: f32,
        d: f32,
        lane: usize,
        hue: usize,
        letters: SharedString,
    }
    let geom = computed(move || {
        info.with(|i| {
            let i = i.as_ref().filter(|i| !i.stash && !i.row.is_merge())?;
            let geo = g::geometry(i.head, false);
            let lane = i.row.lane as usize;
            let d = g::mark(false);
            Some((geo.x(lane) - d / 2.0, geo.mid() - d / 2.0, d, i.ink.node(), i.hue, i.initials.clone()))
        })
        .map(|(x, y, d, lane, hue, letters)| Node { x, y, d, lane, hue, letters })
    });
    // Their portrait, once GitHub has answered for any commit of theirs.
    let url = computed(move || {
        let email = info.with(|i| i.as_ref().map(|i| i.email.clone()))?;
        if email.is_empty() {
            return None;
        }
        store.hubbing().avatars.with(|a| a.get(email.as_str()).map(|u| SharedString::from(u.clone())))
    });
    let fade = || if reduce_motion() { 0.0 } else { motion::FAST };
    let side = move || geom.with(|n| n.as_ref().map_or(0.0, |n| n.d));
    let dot = view()
        .absolute()
        .left(move || px(geom.with(|n| n.as_ref().map_or(0.0, |n| n.x)) * t::graph_scale()))
        .top(move || px(geom.with(|n| n.as_ref().map_or(0.0, |n| n.y)) * t::graph_scale()))
        .w(move || px(side() * t::graph_scale()))
        .h(move || px(side() * t::graph_scale()))
        .p(move || px(g::RING * t::graph_scale()))
        .rounded_full()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_when(move || geom.with(Option::is_none), Styled::hidden)
        .bg(move || t::lane(geom.with(|n| n.as_ref().map_or(0, |n| n.lane))))
        .child(
            view()
                .relative()
                .flex_1()
                .rounded_full()
                .overflow_hidden()
                .items_center()
                .justify_center()
                .bg(move || geom.with(|n| n.as_ref().map_or_else(|| theme().background, |n| t::avatar_color(n.hue))))
                .child(
                    // 9 pt: two wide letters ("MW") fit the 16 pt disc
                    // inside the 20 pt node's ring (12 pt before 0.1.53).
                    text(move || geom.with(|n| n.as_ref().map(|n| n.letters.clone()).unwrap_or_default()))
                        .text_size(zpx_text(9.0))
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(move || theme().primary_foreground),
                )
                // Made only while there is a portrait: an empty source is
                // a load the platform tries, and logs, for every row.
                .child(when(
                    move || url.with(Option::is_some),
                    move || {
                        image(move || nsh_core::element::ImageSrc::from(url.get().unwrap_or_default()))
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .w(percentage(1.0))
                            .h(percentage(1.0))
                            .object_fit(ResizeMode::Cover)
                            .fade_duration(fade)
                            .on_error(|_: &str| {})
                    },
                )),
        );
    match enter {
        Some(e) => dot.bind_opacity(&e.alpha),
        None => dot,
    }
}

/// The work in progress's graph: a hollow muted ring in HEAD's column,
/// and, when nothing is in its way, a dashed line down to HEAD.
fn paint_wip(head: Option<(usize, usize, bool)>, ghost: Option<usize>, enter: Option<&Parts>) -> Painter {
    let geo = g::geometry(false, false);
    let lane = head.map_or(0, |(_, l, _)| l);
    let (x, m) = (geo.x(lane), geo.mid());
    let r = g::NODE / 2.0;
    let muted = color(theme().muted_foreground);
    let scale = t::graph_scale();
    let mut p = Painter::new().scale(scale, scale).line_cap(LineCap::Round).line_width(g::LINE);
    // The lead's faint line runs on up through the work in progress to the
    // top, beside its ring (HEAD's own line is dashed to it instead).
    if let Some(ink) = ghost.filter(|_| lane != 0) {
        let x0 = geo.x(0);
        p = end_part(
            clip_to_line(p, enter).stroke_color(color(t::lane_ghost(ink))).begin_path().move_to(x0, 0.0).line_to(x0, t::ROW_H).stroke(),
            enter,
        );
    }
    p = p.stroke_color(muted);
    p = end_part(pop_at(p, enter, x, m).begin_path().arc(x, m, r - g::LINE / 2.0, 0.0, TAU).stroke(), enter);
    if head.is_some_and(|(_, _, joined)| joined) {
        p = end_part(
            clip_to_line(p, enter).line_dash(&[px(g::DASH), px(g::DASH)]).begin_path().move_to(x, m + r).line_to(x, t::ROW_H).stroke(),
            enter,
        );
    }
    p
}

/// The first row: the work in progress, with how many files changed how.
fn wip_row(store: Store, head: Memo<Option<(usize, usize, bool)>>, fit: Fit, entrance: Entrance) -> impl IntoElement {
    // The entrance's first row when it shows as the first read lands.
    let enter = entrance.parts(store, 0, None).filter(|_| entrance.begin(store).1 == 1);
    let counts = computed(move || {
        store.snapshot.with(|s| {
            let mut c = (0usize, 0usize, 0usize);
            for f in s.unstaged.iter().chain(&s.staged) {
                match f.change {
                    Change::Added | Change::Untracked => c.1 += 1,
                    Change::Deleted => c.2 += 1,
                    _ => c.0 += 1,
                }
            }
            c
        })
    });
    // The lead's faint line's ink, when it runs through the first row.
    let lead_ghost = computed(move || {
        store.rows.with(|r| r.first().copied()).filter(|r| r.lead_ghost).map(|r| store.inks().with(|i| i.row_ink(0, &r).of(graph::Flow::Above(0))))
    });
    let selected = move || store.selected.get().is_none() && store.stash().selected.get().is_none() && store.hubbing().pull.get().is_none();
    let label = move || {
        let (m, a, d) = counts.get();
        let mut parts = vec!["Work in progress".to_owned()];
        for (n, what) in [(m, "modified"), (a, "added"), (d, "deleted")] {
            if n > 0 {
                parts.push(format!("{n} {what}"));
            }
        }
        SharedString::from(parts.join(", "))
    };
    let count = move |glyph: Icon, tone: fn() -> AdaptiveColor, n: fn((usize, usize, usize)) -> usize| {
        view()
            .flex_row()
            .items_center()
            .h(zpx(16.0))
            .flex_shrink_0()
            .ml(zpx(4.0))
            .gap(zpx(4.0))
            .style_when(move || n(counts.get()) == 0, Styled::hidden)
            .child(icon(glyph, 12.0).text_color(tone))
            .child(Type::Meta.apply(text(move || n(counts.get()).to_string())).tabular_nums())
    };
    view()
        .h(zpx(t::ROW_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .role(AccessibilityRole::Button)
        .label(label)
        .accessibility_state(move || AccessibilityState { selected: selected(), ..AccessibilityState::default() })
        .focusable(false)
        .cursor_pointer()
        .on_press(move || store.select(None))
        .transition_colors()
        .duration(motion::FAST)
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().secondary))
        .relative()
        // The selection washes the row from the graph's edge on, so the
        // chips and the graph keep their own ground (the band deepens).
        .child(controls::selection_fill(selected, || false).left(move || px(fit.get().refs + fit.get().graph)))
        .child(refs_column(fit))
        .child(
            canvas(move || paint_wip(head.get(), lead_ghost.get(), enter.as_ref().filter(|_| untracked(|| store.wave()))))
                .w(move || px(fit.get().graph))
                .h(zpx(t::ROW_H))
                .flex_shrink_0()
                .overflow_hidden()
                .accessibility_elements_hidden(true),
        )
        .child(graph_edge_shadow(fit))
        .child(
            text_part(view(), enter)
                .flex_1()
                .min_w(px(0.0))
                .pl(zpx(GAP))
                .flex_row()
                .items_center()
                .gap(zpx(8.0))
                // The label gives way first, down to its ellipsis; then the
                // counts wrap onto a second line the box clips, so a count
                // that does not fit drops whole instead of being cut.
                .child(Type::Body.apply(text("Work in progress")).truncate().flex_shrink(100.0).min_w(zpx(28.0)))
                .child(
                    view()
                        .flex_shrink(1.0)
                        .min_w(px(0.0))
                        .h(zpx(16.0))
                        .overflow_hidden()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        // A zero-width first item, so even the first count
                        // can wrap away rather than sit cut on line one.
                        .child(view().w(px(0.0)).h(zpx(16.0)))
                        .child(count(Icon::Pencil, t::modified, |c| c.0))
                        .child(count(Icon::Plus, t::added, |c| c.1))
                        .child(count(Icon::Minus, t::deleted, |c| c.2)),
                ),
        )
}

/// The refs column at a row's leading edge, before the graph: the fit's
/// width on every row (the work in progress, skeletons), chips or not, its
/// content right-aligned toward the graph; nothing when the listing has no
/// refs.
fn refs_column(fit: Fit) -> View {
    view()
        .w(move || px(fit.get().refs))
        .h(zpx(t::ROW_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_end()
        .pl(zpx(REFS_INSET))
        .style_when(move || fit.get().refs <= 0.0, Styled::hidden)
}

/// Checks out a branch chip on `commit_id` when double-clicked.
fn checkout_chip(store: Store, commit_id: String, kind: ChipKind, name: String) {
    if store.busy.get_untracked() {
        return;
    }
    match kind {
        ChipKind::Local => {
            super::commit_menu::checkout(store, commit_id, name.clone(), CommitAction::CheckoutBranch(name));
        }
        ChipKind::Remote => {
            super::sidebar::checkout_remote(store, commit_id, name);
        }
        ChipKind::Tag | ChipKind::Stash | ChipKind::Worktree => {}
    }
}

/// Whether a chip of this kind has a menu of its own.
fn has_menu(kind: ChipKind) -> bool {
    matches!(kind, ChipKind::Local | ChipKind::Remote | ChipKind::Tag)
}

/// Opens the menu of the ref a chip stands for; the chip stays held until
/// it closes.
fn open_chip_menu(store: Store, m: controls::ChipMenu) {
    let done = Some(m.done);
    match m.kind {
        ChipKind::Local => super::branch_menu::open(store, &m.name, m.at, done),
        ChipKind::Remote => super::branch_menu::open_remote(store, &m.name, m.at, done),
        ChipKind::Tag => super::tag_menu::open(store, &m.name, m.at, done),
        ChipKind::Stash | ChipKind::Worktree => {
            if let Some(done) = done {
                done();
            }
        }
    }
}

/// The refs of a row: one chip alone (with full-name tooltip and ellipsis);
/// two or more as a compact stack with a clean popover listing all refs.
/// Double-clicking a branch chip checks it out.
#[allow(clippy::too_many_arguments)]
fn chips_view(
    store: Store,
    commit_id: &str,
    chips: &[crate::git::Decoration],
    lane: usize,
    open: impl Fn() -> bool + 'static,
    rest: impl Fn() -> bool + 'static,
    room: impl Fn() -> f32 + 'static,
    area: ElementRef,
) -> View {
    let kind = |k: RefKind| match k {
        RefKind::Local => ChipKind::Local,
        RefKind::Remote => ChipKind::Remote,
        RefKind::Tag => ChipKind::Tag,
        RefKind::Stash => ChipKind::Stash,
        RefKind::Worktree => ChipKind::Worktree,
    };
    let cid = commit_id.to_owned();
    match chips {
        [] => view().hidden(),
        [d] => {
            let k = kind(d.kind);
            let name = d.name.clone();
            let head = d.head;
            let on_double_click = {
                let name = name.clone();
                move || {
                    if !head && matches!(k, ChipKind::Local | ChipKind::Remote) {
                        checkout_chip(store, cid.clone(), k, name.clone());
                    }
                }
            };
            // A branch's or tag's chip opens its own ref's menu (Solo,
            // Merge, Delete…), not the commit's, and stays deepened while
            // it is open (docs/design/tag-menu.md).
            let chip = if has_menu(k) {
                ref_chip_menu(k, &d.name, lane, head, d.remote_too, on_double_click, move |m| open_chip_menu(store, m))
            } else {
                ref_chip_interactive(k, &d.name, lane, head, d.remote_too, on_double_click)
            };
            // A worktree's chip tells where it is and what it is on.
            let chip = if k == ChipKind::Worktree {
                let tip = store.with_listed_untracked(|c| {
                    c.iter()
                        .find(|c| c.id == commit_id)
                        .and_then(|c| c.worktree.as_ref())
                        .map(|w| format!("{} · {} · {}", w.name, tilde(&w.path), w.branch.as_deref().unwrap_or("detached")))
                });
                match tip {
                    Some(tip) => chip.tooltip(hint(tip)),
                    None => chip,
                }
            } else {
                chip
            };
            view()
                .flex_row()
                .items_center()
                .justify_end()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .max_w(percentage(1.0))
                .overflow_hidden()
                .child(chip)
        }
        _ => {
            let labels = chips
                .iter()
                .map(|d| RefLabel { kind: kind(d.kind), name: d.name.clone(), head: d.head, remote_too: d.remote_too })
                .collect::<Vec<_>>();
            ref_stack_with_menu(
                &labels,
                lane,
                open,
                rest,
                room,
                area,
                move |k, name| {
                    checkout_chip(store, cid.clone(), k, name);
                },
                has_menu,
                move |m| open_chip_menu(store, m),
            )
        }
    }
}

/// Author cell in the history row, honoring the 3-level `AuthorDisplay`
/// preference (Avatar / First letter / Avatar + letter) with full-name tooltip.
fn author_cell(store: Store, info: Memo<Option<RowInfo>>, prefs: Prefs, fit: Fit) -> View {
    let field = move |f: fn(&RowInfo) -> SharedString| move || info.with(|i| i.as_ref().map(f).unwrap_or_default());
    // Their GitHub portrait over the initials, once GitHub has answered
    // for any commit of theirs (as the graph's node shows it).
    let url = computed(move || {
        let email = info.with(|i| i.as_ref().map(|i| i.email.clone()))?;
        if email.is_empty() {
            return None;
        }
        store.hubbing().avatars.with(|a| a.get(email.as_str()).map(|u| SharedString::from(u.clone())))
    });
    let fade = || if reduce_motion() { 0.0 } else { motion::FAST };
    let hue = move || info.with(|i| i.as_ref().map_or(0, |i| i.hue));
    let mode = move || prefs.get(|s| s.author_display);
    // A stash is the user's own work: its cell stays, empty.
    let stash = move || info.with(|i| i.as_ref().is_some_and(|i| i.stash));
    view()
        .w(move || px(fit.get().author_w))
        .ml(zpx(GAP))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(zpx(4.0))
        .overflow_hidden()
        .tooltip(hint_bound(field(|i| i.author.clone())))
        .style_when(move || !fit.get().author, Styled::hidden)
        .child(
            avatar_bound(field(|i| i.initials.clone()), hue, AVATAR, Tone::Tint)
                .relative()
                .overflow_hidden()
                // Made only while there is a portrait, as the details' one:
                // an empty source is a load the platform tries, and logs.
                .child(when(
                    move || url.with(Option::is_some),
                    move || {
                        image(move || nsh_core::element::ImageSrc::from(url.get().unwrap_or_default()))
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .w(percentage(1.0))
                            .h(percentage(1.0))
                            .object_fit(ResizeMode::Cover)
                            .fade_duration(fade)
                            .on_error(|_: &str| {})
                    },
                ))
                .style_when(move || stash() || mode() == AuthorDisplay::Initial, Styled::hidden),
        )
        .child(
            Type::Body
                .apply(text(field(|i| i.first_letter.clone())))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || t::avatar_color(hue()))
                .number_of_lines(1)
                .flex_shrink_0()
                .style_when(move || stash() || mode() == AuthorDisplay::Avatar, Styled::hidden),
        )
}

fn commit_row(
    store: Store,
    head: Memo<Option<(usize, usize, bool)>>,
    at: Position,
    list_focused: Signal<bool>,
    fit: Fit,
    entrance: Entrance,
    list: ListView,
) -> impl IntoElement {
    let prefs = crate::prefs::prefs();
    let info = computed(move || row_info(store, at.index()));
    let field = move |f: fn(&RowInfo) -> SharedString| move || info.with(|i| i.as_ref().map(f).unwrap_or_default());
    let chips = computed(move || {
        info.with(|i| i.as_ref().map(|i| (i.id.clone(), i.chips.clone(), i.band_lane.unwrap_or_else(|| i.ink.node()))).unwrap_or_default())
    });
    let wip_above = computed(move || wip_line(store, head, at.index()));
    // One memo per row: a new selection reruns the bindings of the row it
    // leaves and the row it lands on, not every binding of every row.
    let is_selected = computed(move || store.selected_row.get() == Some(at.index()));
    let selected = move || is_selected.get();
    let is_stash = computed(move || info.with(|i| i.as_ref().is_some_and(|i| i.stash && !i.wip)));
    // Another worktree's work in progress: no selection, no wash, no press.
    let is_wip = computed(move || info.with(|i| i.as_ref().is_some_and(|i| i.wip)));
    let wip_row = untracked(|| is_wip.get());

    // The first read's rows in view come in with the entrance (a row
    // made later, or below the fold, has no part in it); a commit the
    // user just made drops out of the work in progress. Nothing else
    // moves.
    let enter = entrance.row(store, at);
    let arrive = motion();
    effect(move || {
        let Some(id) = info.with(|i| i.as_ref().map(|i| i.id.clone())) else { return };
        let landed = if untracked(|| is_wip.get()) {
            untracked(|| store.wip_landed(&id))
        } else if untracked(|| info.with(|i| i.as_ref().is_some_and(|i| i.stash))) {
            untracked(|| store.stash_landed(&id))
        } else {
            untracked(|| at.index()) == 0 && untracked(|| store.landed(&id))
        };
        if landed && untracked(|| is_wip.get()) {
            arrive.play(motion::fade());
        } else if landed {
            arrive.play(motion::enter(
                motion::BASE,
                Easing::EaseOut,
                &[(MotionChannel::Opacity, 0.0), (MotionChannel::TranslateY, -motion::slide())],
            ));
        }
    });

    // The commit's checks, once GitHub has answered for it (B3).
    let checks = computed(move || {
        let id = info.with(|i| i.as_ref().map(|i| i.id.clone()))?;
        store.hubbing().state_of(&id)
    });
    // The author highlight (docs/design/author-highlight.md §3): the
    // row's opacity, and how long it takes to get there: a fade only when
    // the picks change, never as the cell comes to show another row.
    let shown = stored(None::<(SharedString, bool)>);
    let fade = computed(move || {
        let (id, email) =
            info.with(|i| i.as_ref().map(|i| (i.id.clone(), (!i.stash && !i.wip).then(|| i.email.clone()))).unwrap_or_default());
        let faded = email.is_some_and(|e| store.author_faded(&e));
        let was = shown.replace(Some((id.clone(), faded)));
        let glide = was.is_some_and(|(w, f)| w == id && f != faded) && !reduce_motion();
        (if faded { t::FADED } else { 1.0 }, if glide { motion::FAST } else { 0.0 })
    });
    let faded = move |v: View| v.opacity(move || fade.get().0).transition_opacity().duration(move || fade.get().1).ease_out();
    // The row's search fill (docs/design/search-highlight.md, section 3):
    // one set lookup, whatever the match count. `Current` is the selected
    // match. It washes only when this row's own state changes, never as the
    // cell comes to show another row.
    let found_was = stored(None::<(SharedString, controls::Found)>);
    let found = computed(move || {
        let (id, plain) = info.with(|i| i.as_ref().map(|i| (i.id.clone(), !i.stash && !i.wip)).unwrap_or_default());
        let hit = plain && store.search().lit.with(|l| l.as_ref().is_some_and(|l| l.set.contains(id.as_str())));
        let now = match (hit, hit && is_selected.get()) {
            (false, _) => controls::Found::No,
            (true, false) => controls::Found::Match,
            (true, true) => controls::Found::Current,
        };
        let was = found_was.replace(Some((id.clone(), now)));
        (now, was.is_some_and(|(w, f)| w == id && f != now))
    });
    let label = move || {
        let label = info.with(|i| i.as_ref().map(|i| i.label.clone()).unwrap_or_default());
        let label = match checks.get() {
            Some(c) => SharedString::from(format!("{label}, {}", c.spoken())),
            None => label,
        };
        if fade.get().0 < 1.0 { SharedString::from(format!("{label}, faded")) } else { label }
    };

    view()
        .h(zpx(t::ROW_H))
        .flex_row()
        .items_center()
        .pr(zpx(GAP))
        .bind_motion(&arrive)
        .role(if wip_row { AccessibilityRole::Group } else { AccessibilityRole::Button })
        .label(label)
        .accessibility_state(move || AccessibilityState { selected: selected(), ..AccessibilityState::default() })
        .focusable(false)
        .cursor_pointer()
        .on_press(move || {
            if is_wip.get_untracked() {
                return;
            }
            store.select_row(Some(at.index()));
            // A pressed row gives the list the keyboard: its keys follow.
            store.focus().history.set(true);
        })
        .on_context_menu(move |e: &ContextMenuEvent| {
            if let Some(commit) = store.commit_at(at.index()) {
                if let Some(w) = &commit.worktree {
                    worktree_menu(&w.path, e.page_position);
                    return;
                }
                if commit.stash.is_some() {
                    // A stash's row: the pane's actions (Pop, Apply, Drop…).
                    store.select_stash_row(commit.id.clone());
                    let menu =
                        nsh_core::element::desktop::popup_menu_at(super::stash::history_menu_items(store, &commit.id), e.page_position);
                    spawn(async move {
                        menu.await;
                    });
                    return;
                }
                store.select(Some(commit.id.clone()));
                super::commit_menu::open(store, commit, e.page_position);
            }
        })
        .transition_colors()
        .duration(motion::FAST)
        // No wash on a worktree's row: only its button reacts.
        .hover(move |s| s.bg(move || if is_wip.get() { theme().muted.opacity(0.0) } else { theme().muted }))
        .active(move |s| s.bg(move || if is_wip.get() { theme().secondary.opacity(0.0) } else { theme().secondary }))
        .relative()
        // No inset ring on the selected row: the wash and the deepened band
        // mark it, with or without the keyboard.
        .child(controls::selection_fill(selected, || false).left(move || px(fit.get().refs + fit.get().graph)))
        .child(controls::find_fill(move || found.get().0, move || found.get().1).left(move || px(fit.get().refs + fit.get().graph)))
        // The refs column, its chips against the graph; the graph, the
        // column's full width, its line running from the chips to the
        // node; then the summary.
        .child(text_part(refs_column(fit), enter).child(dynamic(move || {
            chips
                .with(|(id, c, lane)| {
                    chips_view(
                        store,
                        id,
                        c,
                        *lane,
                        move || selected() && list_focused.get(),
                        move || list.rest.get(),
                        move || fit.get().refs + fit.get().graph,
                        list.area,
                    )
                })
                .into_element()
        })))
        .child(
            view()
                .relative()
                .w(move || px(fit.get().graph))
                .h(zpx(t::ROW_H))
                .flex_shrink_0()
                .overflow_hidden()
                .accessibility_elements_hidden(true)
                // Behind the lines: the row's band, from the node to the
                // bar, and the bar at the column's edge
                // (docs/design/graph-bands.md, section 2.4).
                .child(
                    faded(view())
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .w(percentage(1.0))
                        .h(percentage(1.0))
                        .pointer_events(PointerEvents::None)
                        .child(row_band(info, fit, is_selected, enter))
                        .child(row_bar(info, fit, enter)),
                )
                .child(
                    canvas(move || {
                        let wip = wip_above.get();
                        // Drawn plainly once the entrance is over.
                        let enter = enter.as_ref().filter(|_| untracked(|| store.wave()));
                        let selected = is_selected.get();
                        // No chips beside the graph, nothing to lead from.
                        let refs_shown = fit.get().refs > 0.0;
                        let faded = fade.get().0 < 1.0;
                        info.with(|i| i.as_ref().map_or_else(Painter::new, |i| paint(i, wip, selected, refs_shown, faded, enter)))
                    })
                    .w(move || px((fit.get().graph - g::BAR * t::graph_scale()).max(0.0)))
                    .h(percentage(1.0))
                    .overflow_hidden(),
                )
                .child(
                    // The nodes clip where the lines do, so none paints
                    // over the bar (section 2.4).
                    faded(view())
                        .absolute()
                        .left(px(0.0))
                        .top(px(0.0))
                        .w(move || px((fit.get().graph - g::BAR * t::graph_scale()).max(0.0)))
                        .h(percentage(1.0))
                        .overflow_hidden()
                        .pointer_events(PointerEvents::None)
                        .child(graph_avatar_dot(store, info, enter)),
                ),
        )
        .child(graph_edge_shadow(fit))
        // The author, date and id give way to the summary as the history
        // narrows; the row's label still says them.
        .child(
            faded(view())
                .flex_1()
                .min_w(px(0.0))
                .h(percentage(1.0))
                .flex_row()
                .items_center()
                .child(text_part(view(), enter).flex_1().min_w(px(0.0)).pl(zpx(GAP)).flex_row().items_center().child(dynamic(move || {
                    if is_wip.get() {
                        untracked(|| wip_summary(info)).into_element()
                    } else if is_stash.get() {
                        untracked(|| stash_summary(info, selected)).into_element()
                    } else {
                        untracked(|| summary_view(store, info)).into_element()
                    }
                })))
                .child(text_part(author_cell(store, info, prefs, fit), enter))
                .child(text_part(
                    Type::Meta
                        .apply(text(field(|i| i.date.clone())))
                        .tabular_nums()
                        .text_right()
                        .w(move || px(fit.get().date_w))
                        .ml(zpx(GAP))
                        .flex_shrink_0()
                        .style_when(move || !fit.get().date, Styled::hidden),
                    enter,
                ))
                .child(
                    text_part(view(), enter)
                        .style_when(move || !fit.get().id, Styled::hidden)
                        .w(move || px(fit.get().id_w))
                        .ml(zpx(GAP))
                        .flex_shrink_0()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(zpx(MARK_GAP))
                        // The mark's slot, once the repository is on GitHub (B3).
                        .child(
                            controls::status_mark_bound(move || checks.get().map(super::github::status_of))
                                .style_when(move || fit.get().mark == 0.0, Styled::hidden),
                        )
                        .child(short_view(store, info)),
                ),
        )
}

/// A commit row's band: in its lane's hue (a stash's, neutral), a pill 4 pt
/// in from the row's top and bottom so neighbours read apart. Its round
/// end (the band's half height across) is centred on the row's mark, so a
/// small mark (a merge's dot) sits inside the cap and nothing squared-off
/// shows above or below it; a node as big as the cap hides it. Square at
/// the bar; deeper on the selected row. A mark clipped away by the graph's
/// width (its lane past the column's edge) leaves the band running in from
/// the column's leading edge, square, so the row keeps its lane's tint
/// (docs/design/graph-bands.md, section 2.4).
fn row_band(info: Memo<Option<RowInfo>>, fit: Fit, selected: Memo<bool>, enter: Option<Parts>) -> View {
    let store = crate::store::store();
    let at = computed(move || {
        info.with(|i| {
            i.as_ref().map(|i| {
                let geo = g::geometry(false, false);
                match i.band_lane {
                    Some(band) => (geo.x(i.row.lane as usize), band, false),
                    None => (geo.x(i.row.lane as usize), i.ink.node(), i.stash),
                }
            })
        })
    });
    // The layout count and the `at` of the style's last run: a colour jumps
    // only in a run where `at` itself changed and the layout moved since.
    let seen = stored((store.layouts(), at.get_untracked()));
    let half = (t::ROW_H - 2.0 * g::BAND_INSET) / 2.0;
    // Where the cap starts (in points at 100 %), and whether it is in view at all.
    let cap = move || at.with(|a| a.map(|a| a.0 - half));
    // A node not wholly before the bar sinks under the edge: its row
    // reads as clipped. `fit` is at the zoom, the cap at 100 %.
    let clipped = move || cap().is_some_and(|c| (c + 2.0 * half) * t::graph_scale() > fit.get().graph - g::BAR * t::graph_scale());
    let start = move || if clipped() { 0.0 } else { cap().unwrap_or(0.0).max(0.0) * t::graph_scale() };
    let radius = move || px(if clipped() || cap().is_some_and(|c| c < 0.0) { 0.0 } else { half * t::graph_scale() });
    text_part(view(), enter)
        .absolute()
        .top(move || px(g::BAND_INSET * t::graph_scale()))
        .h(move || px((t::ROW_H - 2.0 * g::BAND_INSET) * t::graph_scale()))
        .left(move || px(start()))
        .w(move || px((fit.get().graph - g::BAR * t::graph_scale() - start()).max(0.0)))
        .rounded_tl(radius)
        .rounded_bl(radius)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_when(move || at.with(Option::is_none), Styled::hidden)
        .transition_colors()
        // A colour the layout changed (a lead change, docs/design/branch-lead-lane.md,
        // section 10) does not ease: the strokes jump, so the band does with
        // them, in one frame. One that the selection changed eases as ever.
        .duration(move || {
            let now = at.get();
            let laid = store.layouts();
            let (was_laid, was_at) = seen.replace((laid, now));
            if was_at != now && was_laid != laid { 0.0 } else { motion::FAST }
        })
        .ease_out()
        .bg(move || match at.get() {
            Some((_, _, true)) => t::stash_band(selected.get()),
            Some((_, lane, false)) => t::lane_band(lane, selected.get()),
            None => theme().background.opacity(0.0),
        })
}

/// The message column's soft shadow over the graph's trailing end: this
/// row's slice of one continuous strip beside the bar, full row height so
/// the slices join across the gaps between bands. It darkens toward the
/// bar, so lanes clipped under the message column sink into it.
fn graph_edge_shadow(fit: Fit) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .h(zpx(t::ROW_H))
        .w(move || px((t::SHADOW_W * t::z()).min((fit.get().graph - g::BAR * t::graph_scale()).max(0.0))))
        .left(move || px(fit.get().refs + (fit.get().graph - g::BAR * t::graph_scale() - t::SHADOW_W * t::z()).max(0.0)))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg_linear_to_r()
        .gradient_from(t::edge_shadow(false))
        .gradient_to(t::edge_shadow(true))
}

/// A commit row's bar: 3 pt, in its lane's colour (a stash's, muted), as
/// tall as the band, at the graph column's trailing edge.
fn row_bar(info: Memo<Option<RowInfo>>, fit: Fit, enter: Option<Parts>) -> View {
    text_part(view(), enter)
        .absolute()
        .top(move || px(g::BAND_INSET * t::graph_scale()))
        .h(move || px((t::ROW_H - 2.0 * g::BAND_INSET) * t::graph_scale()))
        .w(move || px(g::BAR * t::graph_scale()))
        .left(move || px((fit.get().graph - g::BAR * t::graph_scale()).max(0.0)))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_when(move || info.with(Option::is_none), Styled::hidden)
        .bg(move || {
            info.with(|i| {
                i.as_ref().map_or_else(
                    || theme().background.opacity(0.0),
                    |i| match (i.band_lane, i.stash) {
                        (Some(band), _) => t::lane(band),
                        (None, true) => theme().muted_foreground,
                        (None, false) => t::lane(i.ink.node()),
                    },
                )
            })
        })
}

/// A worktree row's menu: Open worktree and Reveal in Finder, the sidebar's.
fn worktree_menu(path: &str, at: Point<Points>) {
    use nsh_core::element::desktop::{MenuItem, popup_menu_at};
    let (open, reveal) = (std::path::PathBuf::from(path), std::path::PathBuf::from(path));
    let items = vec![
        MenuItem::new("Open worktree").on_select(move || workspace().open(open.clone())),
        MenuItem::new("Reveal in Finder").on_select(move || {
            drop(reveal_path(reveal.clone()));
        }),
    ];
    let menu = popup_menu_at(items, at);
    spawn(async move {
        menu.await;
    });
}

/// A worktree row's summary: `// WIP`, a pencil with how many files
/// changed, `on <sha>`, then the Open worktree button, 12 pt after the last
/// piece that stays. The count and the sha sit in a box that wraps what
/// does not fit onto a clipped second line; the box is sized to what stays
/// on its first line (from the pieces' own measured widths), so the sha
/// drops first, then the count, never the button.
fn wip_summary(info: Memo<Option<RowInfo>>) -> impl IntoElement {
    // The widths of the row, `// WIP`, the count, the sha and the button
    // as laid out (0: not yet).
    let (row_w, label_w, count_w, sha_w, button_w) = (signal(0.0_f32), signal(0.0_f32), signal(0.0_f32), signal(0.0_f32), signal(0.0_f32));
    let measure = |w: Signal<f32>| {
        move |b: &Bounds<Points>| {
            let now = b.size.width.0;
            if (w.get_untracked() - now).abs() >= 0.5 {
                w.set(now);
            }
        }
    };
    // What the box holds: all, the count alone, or nothing; `None` until
    // every piece is measured.
    let kept = computed(move || {
        let (row, label, count, sha, button) = (row_w.get(), label_w.get(), count_w.get(), sha_w.get(), button_w.get());
        if row <= 0.0 || label <= 0.0 || count <= 0.0 || sha <= 0.0 || button <= 0.0 {
            return None;
        }
        // Two 8 pt gaps and the button's 4 pt margin sit around the box.
        let room = row - label - button - 20.0;
        let all = count + 8.0 + sha;
        Some(if all <= room + 0.5 {
            all
        } else if count <= room + 0.5 {
            count
        } else {
            0.0
        })
    });
    let field = move |f: fn(&RowInfo) -> SharedString| move || info.with(|i| i.as_ref().map(f).unwrap_or_default());
    let count = computed(move || {
        let n = info.with(|i| i.as_ref().map_or(0, |i| i.changed));
        if n >= 1000 { "999+".to_owned() } else { n.to_string() }
    });
    let path = field(|i| i.path.clone());
    let name = field(|i| i.name.clone());
    // Not a Tab stop of its own: the list is one stop, and the row's menu
    // and the sidebar open the worktree by keyboard; VoiceOver presses it.
    let button = row_button(
        "Open worktree",
        move || SharedString::from(format!("Open worktree {}", name())),
        move || {
            let path = path();
            if !path.is_empty() {
                workspace().open(std::path::PathBuf::from(path.to_string()));
            }
        },
    )
    .on_layout(measure(button_w));
    view()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .flex_1()
        .min_w(px(0.0))
        .on_layout(measure(row_w))
        .child(
            Type::Body
                .apply(text("// WIP"))
                .italic()
                .text_color(move || theme().muted_foreground)
                .flex_shrink_0()
                .on_layout(measure(label_w)),
        )
        .child(
            view()
                .flex_shrink_0()
                // Nothing measured yet: nothing shows for the one layout
                // that measures it.
                .w(move || px(kept.get().unwrap_or(0.0)))
                .h(zpx(16.0))
                .overflow_hidden()
                .flex_row()
                .flex_wrap()
                .items_center()
                .child(view().w(px(0.0)).h(zpx(16.0)))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .h(zpx(16.0))
                        .flex_shrink_0()
                        .gap(zpx(4.0))
                        .on_layout(measure(count_w))
                        .child(icon(Icon::Pencil, 12.0).text_color(t::modified))
                        .child(Type::Meta.apply(text(move || SharedString::from(count.get()))).tabular_nums()),
                )
                .child(
                    Type::Meta
                        .apply(text(move || {
                            SharedString::from(format!("on {}", info.with(|i| i.as_ref().map(|i| i.on.clone()).unwrap_or_default())))
                        }))
                        .italic()
                        .tabular_nums()
                        .ml(zpx(8.0))
                        .flex_shrink_0()
                        .on_layout(measure(sha_w)),
                ),
        )
        .child(button.ml(zpx(4.0)))
}

/// A stash row's summary: its message in the muted ink (the colour says it
/// is set aside), then `on <branch>` in Meta. The branch gives way first.
fn stash_summary(info: Memo<Option<RowInfo>>, selected: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    let branch = computed(move || info.with(|i| i.as_ref().map(|i| i.branch.clone()).unwrap_or_default()));
    view()
        .flex_row()
        .items_center()
        .gap(zpx(8.0))
        .flex_1()
        .min_w(px(0.0))
        .tooltip(hint_bound(move || info.with(|i| i.as_ref().map(|i| i.tip.clone()).unwrap_or_default())))
        .child(
            Type::Body
                .apply(text(move || info.with(|i| i.as_ref().map(|i| i.summary.clone()).unwrap_or_default())))
                .text_color(move || if selected() { theme().foreground } else { theme().muted_foreground })
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .truncate(),
        )
        .child(
            Type::Meta
                .apply(text(move || SharedString::from(format!("on {}", branch.get()))))
                .flex_shrink(8.0)
                .min_w(px(0.0))
                .truncate()
                .style_when(move || branch.with(|b| b.is_empty()), Styled::hidden),
        )
}

/// What a search lights in a summary: the query's text.
fn lit(store: Store) -> Option<String> {
    store.search().lit.with(|r| r.as_ref().filter(|r| !r.query.text().is_empty()).map(|r| r.query.text().to_owned()))
}

/// What the lit query's sha query looks for in an id (lower case).
fn lit_sha(store: Store) -> Option<String> {
    store.search().lit.with(|r| r.as_ref().filter(|r| r.query.sha_query()).map(|r| r.query.text().to_ascii_lowercase()))
}

/// The row's summary: with its first match lit while a search
/// is lit (same weight, so nothing reflows).
fn summary_view(store: Store, info: Memo<Option<RowInfo>>) -> impl IntoElement {
    let query = computed(move || lit(store));
    dynamic(move || match query.get() {
        None => untracked(|| {
            Type::Body
                .apply(text(move || info.with(|i| i.as_ref().map(|i| i.summary.clone()).unwrap_or_default())))
                .flex_1()
                .min_w(px(0.0))
                .truncate()
        })
        .into_element(),
        Some(q) => dynamic(move || {
            let summary = info.with(|i| i.as_ref().map(|i| i.summary.to_string()).unwrap_or_default());
            let ranges: Vec<_> = find::first_match(&summary, &q).into_iter().collect();
            matched_text(&summary, &ranges, Type::Body).flex_1().min_w(px(0.0)).truncate().into_element()
        }),
    })
}

/// The row's short id: while a sha query is lit, the part of the id that
/// matched in `foreground` (see [`find::id_window`]), still seven cells.
fn short_view(store: Store, info: Memo<Option<RowInfo>>) -> impl IntoElement {
    let needle = computed(move || lit_sha(store));
    dynamic(move || match needle.get() {
        None => untracked(|| {
            Type::Mono.apply(text(move || info.with(|i| i.as_ref().map(|i| i.short.clone()).unwrap_or_default()))).text_right()
        })
        .into_element(),
        Some(q) => dynamic(move || {
            let (id, short) = info.with(|i| i.as_ref().map(|i| (i.id.to_string(), i.short.to_string())).unwrap_or_default());
            let (shown, ranges) = match find::id_window(&id, &q) {
                Some((shown, range)) => (shown, vec![range]),
                None => (short, Vec::new()),
            };
            matched_text(&shown, &ranges, Type::Mono).text_right().into_element()
        }),
    })
}

/// Twelve rows of bars while the first read runs: a disc and a line on
/// lane 0, a summary bar of varying length and a date, in the columns
/// `fit` gives one lane and the refs' floor.
fn skeleton_rows(fit: Fit) -> impl IntoElement {
    skeleton(view().children((0..12).map(|i| {
        let width = [0.55, 0.4, 0.7, 0.5, 0.62, 0.45][i % 6];
        let geo = g::geometry(false, false);
        view()
            .h(zpx(t::ROW_H))
            .flex_row()
            .items_center()
            .pr(zpx(GAP))
            .child(refs_column(fit))
            .child(
                canvas(move || {
                    let (x, m) = (geo.x(0), geo.mid());
                    let ink = color(t::skeleton());
                    let s = t::graph_scale();
                    Painter::new()
                        .scale(s, s)
                        .line_width(g::LINE)
                        .stroke_color(ink)
                        .begin_path()
                        .move_to(x, 0.0)
                        .line_to(x, t::ROW_H)
                        .stroke()
                        .fill_color(ink)
                        .begin_path()
                        .arc(x, m, g::NODE / 2.0, 0.0, TAU)
                        .fill()
                })
                .w(move || px(fit.get().graph))
                .h(zpx(t::ROW_H))
                .flex_shrink_0()
                .overflow_hidden(),
            )
            .child(view().flex_1().min_w(px(0.0)).pl(zpx(GAP)).child(skeleton_bar(percentage(width))))
            .child(
                view().w(move || px(fit.get().author_w)).ml(zpx(GAP)).flex_shrink_0().style_when(move || !fit.get().author, Styled::hidden),
            )
            .child(
                view()
                    .w(move || px(fit.get().date_w))
                    .ml(zpx(GAP))
                    .flex_shrink_0()
                    .items_end()
                    .style_when(move || !fit.get().date, Styled::hidden)
                    .child(skeleton_bar(zpx(64.0))),
            )
            .child(view().w(move || px(fit.get().id_w)).ml(zpx(GAP)).flex_shrink_0().style_when(move || !fit.get().id, Styled::hidden))
    })))
}

/// The list of commits: one stop of Tab; ↑ ↓, ⇞ ⇟, Home, End and ⌘↑ ⌘↓
/// move the selection (revealed at once, so a held key never trails, and
/// on across the page boundary), ↩ moves the keyboard into the details'
/// files, Space opens and closes the commit's diff
/// (docs/design/finding-things.md, C4). The selected row shows a ring
/// while the list has the keyboard.
fn commit_list(
    store: Store,
    head: Memo<Option<(usize, usize, bool)>>,
    fit: Fit,
    entrance: Entrance,
    list: ElementRef,
    scrolled: Stored<ListScroll>,
) -> impl IntoElement {
    let focused = signal(false);
    // A new list starts at the top and reports nothing until it moves. The
    // wheel count carries on, so an old list's hold timer never matches.
    let wheels = scrolled.with(|s| s.wheels);
    scrolled.replace(ListScroll { wheels, ..ListScroll::default() });
    // Whether the list is at rest (no scroll for `SCROLL_REST`), and how
    // many moves it has had, so only the last one's timer acts.
    let rest = signal(true);
    let scrolls = stored(0_u64);
    let view_of = ListView { area: list, rest };
    // Asked for when the in-progress banner went with the focus in it, a
    // row was pressed, a search closed, or Escape came back from the
    // details or a diff.
    let me = element_ref();
    super::palette::remember_focus(me);
    effect(move || {
        if store.focus().history.get() {
            store.focus().in_details.replace(false);
            set_timeout(Duration::ZERO, move || me.focus());
        }
    });
    // The rows in full view, to scroll only when the selection leaves them.
    let visible = stored(None::<(usize, usize)>);
    // A zoom step changes every row's height: the commit at the top stays
    // at the top, as it was when the step came (no reload, no scroll to
    // the top).
    let zoomed_from = stored(untracked(t::z));
    effect(move || {
        let zoom = t::z();
        if (zoomed_from.replace(zoom) - zoom).abs() <= f32::EPSILON {
            return;
        }
        let Some((top, _)) = visible.with(|v| *v) else { return };
        set_timeout(Duration::ZERO, move || list.scroll_to_index(top as u32, percentage(0.0), px(0.0), false));
    });
    // Rows a status pass weaves in above the first one in view push it
    // down: the list scrolls by as many rows, so what is read stays put
    // (docs/design/worktree-wip.md, section 7).
    let top_id = stored(None::<String>);
    effect(move || {
        store.worktree_wips().with(|_| ());
        untracked(|| {
            let Some((top, _)) = visible.with(|v| *v) else { return };
            let Some(id) = top_id.with(|t| t.clone()) else { return };
            if top == 0 {
                return;
            }
            if let Some(now) = store.row_of(&id).filter(|&now| now != top) {
                set_timeout(Duration::ZERO, move || {
                    let_go(scrolled);
                    list.scroll_to_index(now as u32, percentage(0.0), px(0.0), false);
                });
            }
        });
    });
    effect(move || {
        let Some(id) = store.focus().reveal.get() else { return };
        // A key's step scrolls at once; a reveal from outside (branch/tag click)
        // scrolls smoothly to the center of the viewport.
        let instant = store.focus().instant.replace(false);
        let Some(row) = store.row_of(&id) else { return };
        // The list moves on its own now: a strip wheel's hold must not
        // roll it back (its report may never name the strip's target).
        let_go(scrolled);
        if !instant {
            list.scroll_to_index(row as u32, percentage(0.5), px(0.0), !reduce_motion());
            return;
        }
        let shown = visible.with(|v| v.is_some_and(|(a, b)| (a..=b).contains(&row)));
        if !shown {
            let above = visible.with(|v| v.is_some_and(|(a, _)| row < a));
            list.scroll_to_index(row as u32, percentage(if above { 0.0 } else { 1.0 }), px(0.0), false);
        }
    });
    // The search's step to a match scrolls to its row, quickly and smoothly
    // (docs/design/search-highlight.md, section 7).
    let glide = stored(Glide::default());
    let seen = stored(store.focus().seek.with_untracked(|g| g.as_ref().map(|g| g.n)));
    effect(move || {
        let Some(go) = store.focus().seek.get() else { return };
        if seen.replace(Some(go.n)) == Some(go.n) {
            return;
        }
        untracked(|| seek_to(store, list, scrolled, visible, glide, &go));
    });
    let keys = KeyOptions { when: nsh_core::keymap::When::NotEditing, ..KeyOptions::default() };
    let prefs = crate::prefs::prefs();
    // Not while Settings covers the repository, a dialog, the palette, a
    // diff or a file view.
    let browsing = move || {
        !prefs.shown.get_untracked()
            && store.prompt.with_untracked(Option::is_none)
            && store.diff.with_untracked(Option::is_none)
            && store.inspect().open.with_untracked(Option::is_none)
            && !untracked(super::palette::is_open)
    };
    // A page: the rows wholly in view, less one kept for context.
    let page = move || visible.with(|v| v.map_or(10, |(a, b)| (b - a).max(1))) as isize;
    // A selection that moved any way but a chord's (a click, a search) ends
    // a waiting `g`.
    effect(move || {
        store.selected_commit.with(|_| ());
        super::keys::cancel();
    });
    // A half page (d, u): half the rows in view, at least one.
    let half = move || visible.with(|v| v.map_or(5, |(a, b)| (b - a).div_ceil(2).max(1))) as isize;
    // The same, tracked: the history binds its keys only while it is
    // browsing, so the file view's and the diff's keys on the same
    // combinations are never under a newer binding of the history's
    // (see keys::bind_while).
    let live = move || {
        !prefs.shown.get()
            && store.prompt.with(Option::is_none)
            && store.diff.with(Option::is_none)
            && store.inspect().open.with(Option::is_none)
            && !super::palette::is_open()
    };
    // A file list with the keyboard has its own ↑ / ↓: only the history's
    // single steps give way to it; a page, the first and the last row
    // still move the history's selection, as before the keymap.
    let stepping = move || live() && store.focus().lists.get() == 0;
    let bind_step = move |id: CommandId, f: std::rc::Rc<dyn Fn()>| {
        super::keys::bind_while(id, keys, stepping, move || {
            if browsing() {
                f();
            }
        });
    };
    let bind = move |id: CommandId, f: std::rc::Rc<dyn Fn()>| {
        super::keys::bind_while(id, keys, live, move || {
            if browsing() {
                f();
            }
        });
    };
    bind_step(CommandId::HistoryNext, std::rc::Rc::new(move || store.step_selection(1)));
    bind_step(CommandId::HistoryPrevious, std::rc::Rc::new(move || store.step_selection(-1)));
    bind(CommandId::HistoryPageDown, std::rc::Rc::new(move || store.step_selection(page())));
    bind(CommandId::HistoryPageUp, std::rc::Rc::new(move || store.step_selection(-page())));
    // d and u held step on each auto-repeat, as vim's do.
    let held = KeyOptions { repeat: true, ..keys };
    let bind_held = move |id: CommandId, f: std::rc::Rc<dyn Fn()>| {
        super::keys::bind_while(id, held, live, move || {
            if browsing() {
                f();
            }
        });
    };
    bind_held(CommandId::HistoryHalfPageDown, std::rc::Rc::new(move || store.step_selection(half())));
    bind_held(CommandId::HistoryHalfPageUp, std::rc::Rc::new(move || store.step_selection(-half())));
    bind(CommandId::HistoryLast, std::rc::Rc::new(move || store.select_end(true)));
    let first = move || {
        store.select_end(false);
        if store.selected.with_untracked(Option::is_none) {
            list.scroll_to_index(0, percentage(0.0), px(0.0), false);
        }
    };
    bind(CommandId::HistoryFirst, std::rc::Rc::new(first));
    super::keys::bind_while(CommandId::HistoryOpenDetails, keys, live, move || {
        // Only while the history has the keyboard: elsewhere Return is
        // the focused control's. Into the details' files (a stash's, on its
        // row).
        if focused.get_untracked()
            && browsing()
            && (store.selected.with_untracked(Option::is_some) || store.stash().selected.with_untracked(Option::is_some))
        {
            store.focus().in_details.replace(true);
            store.focus().details.update(|n| *n += 1);
        }
    });
    // ⌘⌫ drops the selected stash, as on the sidebar's row.
    super::keys::bind_while(CommandId::HistoryDropStash, keys, live, move || {
        if !(focused.get_untracked() && browsing()) {
            return;
        }
        if let Some(id) = store.stash().selected.get_untracked() {
            super::stash::confirm_drop_in(store, id, true);
        }
    });
    super::keys::bind_while(CommandId::HistoryWholeDiff, keys, live, move || {
        if !(focused.get_untracked() && browsing()) {
            return;
        }
        // The commit's whole diff (the work in progress: all changes), its
        // Back taking the keyboard; Space there closes it.
        let stash = store.stash().selected.get_untracked();
        let source = match store.selected_commit.get_untracked() {
            _ if stash.is_some() => DiffSource::Stash { id: stash.unwrap_or_default(), path: None },
            Some(c) => DiffSource::Commit { id: c.id, parent: c.parents.first().cloned(), path: None },
            None if store.selected.with_untracked(Option::is_none) && store.change_count_now() > 0 => {
                DiffSource::AgainstWorkTree("HEAD".to_owned())
            }
            None => return,
        };
        store.focus().from_history.replace(true);
        store.open_diff(source);
    });
    // The rows in view ask GitHub for their checks (B3): as they scroll in
    // and as the rows under them change; the store asks each id once.
    let in_view = signal(None::<(usize, usize)>);
    effect(move || {
        let Some((a, b)) = in_view.get() else { return };
        // Never a stash's: GitHub has no checks for it.
        let ids = store.with_listed(|c| {
            c.get(a..=b.min(c.len().saturating_sub(1)))
                .map(|c| c.iter().filter(|c| c.stash.is_none() && c.worktree.is_none()).map(|c| c.id.clone()).collect::<Vec<_>>())
        });
        if let Some(ids) = ids.filter(|ids| !ids.is_empty()) {
            untracked(|| store.want_checks(ids));
        }
    });
    let viewability = Viewability { item_visible_threshold: Some(Percentage(1.0)), ..Viewability::default() };
    // The listed commits' ids, which change only when the listed commits do.
    #[cfg(debug_assertions)]
    super::scene::perf_scroll(list);
    let ids = computed(move || store.with_listed(|c| c.iter().map(|c| c.id.clone()).collect::<Vec<_>>()));
    view()
        .flex_1()
        .min_h(px(0.0))
        .focusable(true)
        .element_ref(&me)
        .role(AccessibilityRole::List)
        .label("History")
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        // The list's height, for the strips to find its bottom before it
        // has scrolled.
        .on_layout(move |b: &Bounds<Points>| {
            scrolled.try_with(|s| s.viewport = b.size.height.0);
        })
        .child(
            nsh_core::element::list(
                move || store.with_listed(<[crate::git::Commit]>::len),
                move |at| commit_row(store, head, at, focused, fit, entrance, view_of),
            )
            .keys(move || ids.get())
            .estimated_item_size(zpx(t::ROW_H))
            .viewability(viewability)
            .on_viewable_items_change(move |v: &ViewableItems| {
                visible.replace(v.viewable);
                if let Some((a, _)) = v.viewable {
                    store.search().top.replace(a);
                }
                top_id.replace(v.viewable.and_then(|(a, _)| store.with_listed_untracked(|c| c.get(a).map(|c| c.id.clone()))));
                if in_view.get_untracked() != v.viewable {
                    in_view.set(v.viewable);
                }
            })
            // The list's content size, as it lays out (a page loading in
            // makes it taller) and not only as it scrolls, so a strip's
            // wheel always clamps to the true bottom.
            .on_content_size_change(move |size: &nsh_core::Size<Points>| {
                scrolled.try_with(|s| s.content = size.height.0);
            })
            // The rows just past those rendered: their checks and portraits
            // are asked for behind those in view, and the portraits known
            // loaded, so the rows arrive complete.
            .on_prefetch(move |range: &std::ops::RangeInclusive<usize>| {
                store.prefetch_rows(range.clone());
            })
            // Near the end of a history (or results) cut at its page:
            // the next page.
            .on_load_more(move || store.load_more())
            // A wheel the list takes itself while a strip's target is in
            // flight moves that target along, before any report: in one
            // frame the two would otherwise coalesce and lose a step. A
            // scroll view listening only observes the wheel.
            .on_wheel(move |e: &WheelEvent| {
                // The user wins over a glide to a match.
                glide.with(Glide::stop);
                let by = e.delta.points(px(untracked(|| t::zf(t::ROW_H)))).y.0;
                scrolled.try_with(|s| {
                    if s.holding {
                        let top = if s.content > 0.0 { (s.content - s.viewport).max(0.0) } else { f32::MAX };
                        s.offset = (s.offset + by).clamp(0.0, top);
                    }
                });
            })
            // A ref stack's column folds while the list moves, so it
            // never rides its row out of the list, and opens again
            // `SCROLL_REST` after the last move.
            .on_scroll(move |e: &ScrollEvent| {
                scrolled.try_with(|s| {
                    // While a strip's wheel is in flight its target stands,
                    // until the list reports having reached it.
                    // A report off the way from where the hold began to its
                    // target is another scroll (a trackpad, momentum, a
                    // key): it is the truth, and ends the hold.
                    let reported = e.offset.y.0;
                    // A report off the glide's own way is the user's.
                    glide.with(|g| {
                        if g.path.is_some_and(|(lo, hi)| !(lo - 2.0..=hi + 2.0).contains(&reported)) {
                            g.stop();
                        }
                    });
                    let landed = s.holding && (reported - s.offset).abs() < 0.5;
                    let (lo, hi) = (s.start.min(s.offset) - 0.5, s.start.max(s.offset) + 0.5);
                    let foreign = s.holding && !(lo..=hi).contains(&reported);
                    let holding = s.holding && !landed && !foreign;
                    let offset = if holding { s.offset } else { reported };
                    *s = ListScroll {
                        offset,
                        reported,
                        holding,
                        // A pending hold timer must not act on a later hold.
                        wheels: s.wheels + u64::from(foreign),
                        content: e.content_size.height.0,
                        viewport: e.size.height.0,
                        ..*s
                    };
                });
                let mine = scrolls.with(|n| *n) + 1;
                scrolls.replace(mine);
                if rest.get_untracked() {
                    rest.set(false);
                }
                set_timeout(Duration::from_millis(SCROLL_REST), move || {
                    if scrolls.try_with(|n| *n == mine).unwrap_or(false) {
                        rest.set(true);
                    }
                });
            })
            // Then room for the floating dock, so the last row can
            // scroll above it.
            .footer(view().child(older_commits(store, fit)).child(view().h(zpx(t::dock::CLEARANCE)).test_id("history-end")))
            .element_ref(&list)
            .flex_1(),
        )
}

/// A glide to a match in flight: which one is the newest (a newer step, or
/// the user, makes the older's frames stop), and the offsets it moves the
/// list over (a report from outside them is the user's scroll).
#[derive(Default)]
struct Glide {
    flight: u64,
    path: Option<(f32, f32)>,
}

impl Glide {
    fn stop(&mut self) {
        self.flight += 1;
        self.path = None;
    }
}

/// How far into the list a step's target row stands clear of its edges.
const SEEK_CLEAR: usize = 2;

/// Scrolls the history to the match `go` names. A row already in full view
/// and [`SEEK_CLEAR`] rows from an edge is left where it is; else the row
/// lands at the centre: at once for a held key and under reduced motion,
/// else by an ease-out glide of `SEEK_NEAR` within half a viewport and
/// `SEEK` beyond it, a far one jumping to a viewport short of it first so
/// it is never longer.
fn seek_to(
    store: Store,
    list: ElementRef,
    scrolled: Stored<ListScroll>,
    visible: Stored<Option<(usize, usize)>>,
    glide: Stored<Glide>,
    go: &crate::store::SeekTo,
) {
    let Some(row) = store.row_of(&go.id) else { return };
    let flight = glide.with(|g| {
        g.stop();
        g.flight
    });
    let rows = store.with_listed_untracked(<[crate::git::Commit]>::len);
    if let Some((a, b)) = visible.with(|v| *v)
        && (a..=b).contains(&row)
        && (a == 0 || row >= a + SEEK_CLEAR)
        && (b + 1 >= rows || row + SEEK_CLEAR <= b)
    {
        return;
    }
    // The list moves on its own now: a strip wheel's hold must not roll it back.
    let_go(scrolled);
    let s = scrolled.with(|s| *s);
    let (row_h, view_h) = (t::zf(t::ROW_H), s.viewport);
    if go.instant || reduce_motion() || view_h <= 0.0 {
        list.scroll_to_index(row as u32, percentage(0.5), px(0.0), false);
        return;
    }
    let top = if s.content > 0.0 { (s.content - view_h).max(0.0) } else { f32::MAX };
    let target = (row as f32 * row_h - (view_h - row_h) / 2.0).clamp(0.0, top);
    let from = s.reported;
    let dist = (target - from).abs();
    if dist < 0.5 {
        return;
    }
    let ms = if dist <= view_h / 2.0 { motion::SEEK_NEAR } else { motion::SEEK };
    let start = if dist > view_h * motion::SEEK_REACH {
        let jump = if target > from { target - view_h } else { target + view_h };
        list.scroll_to_offset(px(jump), false);
        jump
    } else {
        from
    };
    glide.with(|g| g.path = Some((start.min(target).min(from), start.max(target).max(from))));
    glide_frames(list, glide, flight, (row, start, target, ms), nsh_core::time::now());
}

/// One frame of a glide: the offset at `at`, then the next frame; the
/// last settles on the row itself.
fn glide_frames(
    list: ElementRef,
    glide: Stored<Glide>,
    flight: u64,
    (row, start, target, ms): (usize, f32, f32, f32),
    began: std::time::Instant,
) {
    request_animation_frame(move |at| {
        if glide.with(|g| g.flight) != flight {
            return;
        }
        let p = (at.saturating_duration_since(began).as_secs_f32() * 1000.0 / ms).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - p).powi(3);
        list.scroll_to_offset(px(start + (target - start) * eased), false);
        if p < 1.0 {
            glide_frames(list, glide, flight, (row, start, target, ms), began);
        } else {
            list.scroll_to_index(row as u32, percentage(0.5), px(0.0), false);
            glide.with(|g| g.path = None);
        }
    });
}

/// Under the last row while older commits may follow: a quiet line that
/// the next page is coming (it loads as the list nears its end).
fn older_commits(store: Store, fit: Fit) -> impl IntoElement {
    let more = computed(move || store.listed_more());
    view()
        .h(zpx(t::ROW_H))
        .flex_row()
        .items_center()
        .pl(move || px(fit.get().refs + fit.get().graph))
        .style_when(move || !more.get(), Styled::hidden)
        .child(Type::Meta.apply(text("Loading older commits…")))
}

/// What the history pane shows.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Loading,
    Failed,
    Empty,
    Commits,
}

/// A column boundary of the history that can be dragged: in the header
/// (`col_resize_handle`) and anywhere down the body (`col_resize_strip`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Edge {
    Refs,
    Graph,
    Author,
    Date,
    Id,
}

impl Edge {
    /// The edge is on the trailing side of its column (the refs and the
    /// graph's, widened by dragging right) rather than its leading side
    /// (the author's, date's and id's, widened by dragging left).
    fn trailing(self) -> bool {
        matches!(self, Edge::Refs | Edge::Graph)
    }

    fn header_id(self) -> &'static str {
        match self {
            Edge::Refs => "col-edge-refs",
            Edge::Graph => "col-edge-graph",
            Edge::Author => "col-edge-author",
            Edge::Date => "col-edge-date",
            Edge::Id => "col-edge-id",
        }
    }

    fn pill_id(self) -> &'static str {
        match self {
            Edge::Refs => "col-edge-refs-line",
            Edge::Graph => "col-edge-graph-line",
            Edge::Author => "col-edge-author-line",
            Edge::Date => "col-edge-date-line",
            Edge::Id => "col-edge-id-line",
        }
    }

    fn body_id(self) -> &'static str {
        match self {
            Edge::Refs => "col-body-edge-refs",
            Edge::Graph => "col-body-edge-graph",
            Edge::Author => "col-body-edge-author",
            Edge::Date => "col-body-edge-date",
            Edge::Id => "col-body-edge-id",
        }
    }
}

/// The five edges' one shared state, so a drag from the body works as one
/// from the header, and the header's grip lights for either.
#[derive(Clone, Copy)]
struct ColumnEdges {
    /// The graph's lanes, for its width while it is auto.
    lanes: Memo<usize>,
    prefs: Prefs,
    cols: Signal<HistoryColumns>,
    /// The pointer is over this edge's header grip or body strip.
    hovered: Signal<Option<Edge>>,
    dragging: Signal<Option<Edge>>,
    /// The width the drag began at (one drag at a time).
    start: Stored<f32>,
    /// Whether the hot edge's hover, and the drag in progress, began on a
    /// body strip (not a header grip), so a strip unmounting under them
    /// can end them (the header's grips outlive the body).
    hover_strip: Stored<bool>,
    drag_strip: Stored<bool>,
}

impl ColumnEdges {
    fn new(store: Store, prefs: Prefs, cols: Signal<HistoryColumns>) -> Self {
        // `history-col-hot` holds the graph's edge as hot, as if the
        // pointer rested on it in the body.
        #[cfg(debug_assertions)]
        let held = super::scene::col_hot().then_some(Edge::Graph);
        #[cfg(not(debug_assertions))]
        let held = None;
        Self {
            lanes: store.lanes,
            prefs,
            cols,
            hovered: signal(held),
            dragging: signal(None),
            start: stored(0.0),
            hover_strip: stored(false),
            drag_strip: stored(false),
        }
    }

    fn hot(self, edge: Edge) -> bool {
        self.hovered.get() == Some(edge) || self.dragging.get() == Some(edge)
    }

    fn save(self) {
        let next = self.cols.get_untracked();
        self.prefs.update(|s| s.history_columns = next);
    }

    fn author_default(self) -> f32 {
        self.prefs.get(|s| s.author_display).default_width()
    }

    fn grab(self, edge: Edge, strip: bool) {
        self.drag_strip.replace(strip);
        let cols = self.cols.get_untracked();
        let from = match edge {
            Edge::Refs => cols.refs,
            Edge::Graph => cols.graph.unwrap_or_else(|| g::width(self.lanes.get_untracked())),
            Edge::Author => cols.author.unwrap_or_else(|| self.author_default()),
            Edge::Date => cols.date,
            Edge::Id => cols.id,
        };
        self.dragging.set(Some(edge));
        self.start.replace(from);
    }

    /// `dx`: how far the pointer has moved since the grab, in points at 100 %.
    fn drag(self, edge: Edge, dx: f32) {
        let from = self.start.get();
        let author_default = self.author_default();
        self.cols.update(|c| match edge {
            Edge::Refs => {
                c.refs = history_cols::clamp(from + dx, history_cols::REFS_MIN, history_cols::REFS_MAX, history_cols::REFS_DEFAULT)
            }
            Edge::Graph => {
                c.graph = Some(history_cols::clamp(from + dx, history_cols::GRAPH_MIN, history_cols::GRAPH_MAX, history_cols::GRAPH_MIN));
            }
            Edge::Author => {
                c.author = Some(history_cols::clamp(from - dx, history_cols::AUTHOR_MIN, history_cols::AUTHOR_MAX, author_default));
            }
            Edge::Date => {
                c.date = history_cols::clamp(from - dx, history_cols::DATE_MIN, history_cols::DATE_MAX, history_cols::DATE_DEFAULT)
            }
            Edge::Id => c.id = history_cols::clamp(from - dx, history_cols::ID_MIN, history_cols::ID_MAX, history_cols::ID_DEFAULT),
        });
    }

    /// Saved once, on drop.
    fn drop(self, edge: Edge) {
        if self.dragging.get_untracked() == Some(edge) {
            self.dragging.set(None);
            self.save();
        }
    }

    /// The body's strips went (the commits left the screen): a hover that
    /// came from one ends, and a drag that began on one is dropped (saved),
    /// as no release or terminate reaches a node that is gone.
    fn strips_gone(self) {
        let Some(strip_hover) = self.hover_strip.try_with(|b| *b) else { return };
        let strip_drag = self.drag_strip.get();
        if strip_hover && self.hovered.get_untracked().is_some() {
            self.hovered.set(None);
        }
        if strip_drag && let Some(edge) = self.dragging.get_untracked() {
            self.drop(edge);
        }
    }

    /// The column's default width, gliding to it.
    fn reset(self, edge: Edge) {
        controls::glide(motion::BASE);
        self.cols.update(|c| match edge {
            Edge::Refs => c.refs = history_cols::REFS_DEFAULT,
            Edge::Graph => c.graph = None,
            Edge::Author => c.author = None,
            Edge::Date => c.date = history_cols::DATE_DEFAULT,
            Edge::Id => c.id = history_cols::ID_DEFAULT,
        });
        self.save();
    }

    /// Wires `v` as the drag target of `edge`: the resize cursor, hover,
    /// the drag and the double-click reset.
    fn wire(self, v: View, edge: Edge, strip: bool) -> View {
        v.on_mouse_enter(move |_: &MouseEvent| {
            self.hover_strip.replace(strip);
            self.hovered.set(Some(edge));
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            if self.hovered.get_untracked() == Some(edge) {
                self.hovered.set(None);
            }
        })
        .on_press(move |e: &PressEvent| {
            if e.clicks == 2 {
                self.reset(edge);
            }
        })
        .claim_touches(TouchClaim::on_start())
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| self.grab(edge, strip))
        .on_responder_move(move |e: &ResponderEvent| self.drag(edge, e.gesture.delta.x.0 / untracked(t::z)))
        .on_responder_release(move |_: &ResponderEvent| self.drop(edge))
        .on_responder_terminate(move |_: &ResponderEvent| self.drop(edge))
    }
}

/// Where the history's list has scrolled to, for a wheel over a body strip
/// to carry on from.
#[derive(Clone, Copy, Default)]
struct ListScroll {
    /// Where the list is, or, while `holding`, where the last strip wheel
    /// sent it (the engine reports that a frame or more later).
    offset: f32,
    content: f32,
    viewport: f32,
    /// A strip wheel's target is in flight: the list's own reports do not
    /// move `offset`, which would roll the target back.
    holding: bool,
    /// Where the list was when the hold began: reports between it and the
    /// target are the strip's own scrolls on their way.
    start: f32,
    /// The last offset the list reported, held or not: where the list is
    /// when the hold lets go (something else may have moved it meanwhile).
    reported: f32,
    /// Counts the strip wheels, so only the last one's timer lets go.
    wheels: u64,
}

/// Ends a strip wheel's hold before the list is moved some other way, so
/// the next strip wheel starts from where that leaves it.
fn let_go(scrolled: Stored<ListScroll>) {
    scrolled.try_with(|s| {
        if s.holding {
            s.holding = false;
            s.wheels += 1;
            s.offset = s.reported;
        }
    });
}

/// How long after a strip's last wheel the list's reports are not trusted
/// for `offset`: more than the round trip to the platform and back.
const WHEEL_HOLD: Duration = Duration::from_millis(250);

/// The 8 pt hit area of `edge`, for a cell's side, with the resize cursor
/// (a resize grip never shows the pointing hand).
fn grip_frame(edge: Edge) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .when(!edge.trailing(), |v| v.left(zpx(-4.0)))
        .when(edge.trailing(), |v| v.right(zpx(-4.0)))
        .w(zpx(8.0))
        .cursor(Cursor::ColResize)
}

/// A draggable vertical resize handle at a column boundary in the history
/// header: a grip that lights while its edge is hot, in the header or in
/// the body. Double-clicking resets the column to its default width.
fn col_resize_handle(edges: ColumnEdges, edge: Edge) -> View {
    let reduced = reduce_motion();
    edges.wire(grip_frame(edge).items_center().justify_center().test_id(edge.header_id()), edge, false).child(
        view()
            .w(zpx(2.0))
            .h(zpx(14.0))
            .rounded_full()
            .test_id(edge.pill_id())
            .transition_colors()
            .duration(if reduced { 0.0 } else { motion::INSTANT })
            .bg(move || if edges.hot(edge) { theme().primary } else { theme().border }),
    )
}

/// The invisible twin of a header grip down the body: the same 8 pt strip
/// at the same boundary, the whole height of the list. It draws nothing;
/// its edge's header grip lights while the pointer is on it. A wheel over
/// it scrolls the list, which is not under it in the view tree.
fn col_resize_strip(edges: ColumnEdges, edge: Edge, list: ElementRef, scrolled: Stored<ListScroll>) -> View {
    edges.wire(grip_frame(edge).test_id(edge.body_id()).focusable(false).accessibility_elements_hidden(true), edge, true).on_wheel(
        move |e: &WheelEvent| {
            let by = e.delta.points(px(untracked(|| t::zf(t::ROW_H)))).y.0;
            let s = scrolled.get();
            // The bottom is known once the list has laid out (its content
            // size, kept current as a page loads in, and its height).
            let top = if s.content > 0.0 && s.viewport > 0.0 { (s.content - s.viewport).max(0.0) } else { f32::MAX };
            let to = (s.offset + by).clamp(0.0, top);
            if (to - s.offset).abs() >= 0.01 {
                list.scroll_to_offset(px(to), false);
                // The next wheel starts from this target, and the list's
                // reports hold off until the last one has landed.
                let wheels = s.wheels + 1;
                let start = if s.holding { s.start } else { s.reported };
                scrolled.replace(ListScroll { offset: to, holding: true, start, wheels, ..s });
                set_timeout(WHEEL_HOLD, move || {
                    scrolled.try_with(|s| {
                        if s.wheels == wheels {
                            s.holding = false;
                            s.offset = s.reported;
                        }
                    });
                });
            }
        },
    )
}

/// A column of the header and of the body's strips: one place for the
/// widths and margins, so a strip is at its grip's x.
#[derive(Clone, Copy)]
enum Col {
    Refs,
    Graph,
    Description,
    Author,
    Date,
    Id,
}

/// The cell of `col`: its box, gone with its column.
fn column_cell(col: Col, fit: Fit) -> View {
    let cell = view().relative().h(percentage(1.0));
    match col {
        Col::Refs => cell.w(move || px(fit.get().refs)).flex_shrink_0().style_when(move || fit.get().refs <= 0.0, Styled::hidden),
        Col::Graph => cell.w(move || px(fit.get().graph)).flex_shrink_0(),
        Col::Description => cell.flex_1().min_w(px(0.0)),
        Col::Author => {
            cell.w(move || px(fit.get().author_w)).ml(zpx(GAP)).flex_shrink_0().style_when(move || !fit.get().author, Styled::hidden)
        }
        Col::Date => cell.w(move || px(fit.get().date_w)).ml(zpx(GAP)).flex_shrink_0().style_when(move || !fit.get().date, Styled::hidden),
        Col::Id => cell.w(move || px(fit.get().id_w)).ml(zpx(GAP)).flex_shrink_0().style_when(move || !fit.get().id, Styled::hidden),
    }
}

/// Over the body, under the dock: a strip at each shown boundary, laid out
/// as the header's cells are. Only the strips take the pointer.
fn column_edges(edges: ColumnEdges, fit: Fit, list: ElementRef, scrolled: Stored<ListScroll>) -> View {
    cleanup(move || edges.strips_gone());
    let none = |c: View| c.pointer_events(PointerEvents::BoxNone);
    let strip = move |edge| col_resize_strip(edges, edge, list, scrolled);
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .flex_row()
        .pr(zpx(GAP))
        .pointer_events(PointerEvents::BoxNone)
        .accessibility_elements_hidden(true)
        .child(none(column_cell(Col::Refs, fit)).child(strip(Edge::Refs)))
        .child(none(column_cell(Col::Graph, fit)).child(strip(Edge::Graph)))
        .child(none(column_cell(Col::Description, fit)))
        .child(none(column_cell(Col::Author, fit)).child(strip(Edge::Author)))
        .child(none(column_cell(Col::Date, fit)).child(strip(Edge::Date)))
        .child(none(column_cell(Col::Id, fit)).child(strip(Edge::Id)))
}

/// Resizable column header bar at the top of the commit history.
fn column_header(store: Store, edges: ColumnEdges, fit: Fit) -> View {
    view()
        .h(zpx(HEADER_H))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .pr(zpx(GAP))
        .bg(move || theme().background)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            column_cell(Col::Refs, fit)
                .flex_row()
                .items_center()
                .justify_end()
                .pl(zpx(REFS_INSET))
                .pr(zpx(8.0))
                .child(Type::Eyebrow.apply(text("REFS")).truncate())
                .child(col_resize_handle(edges, Edge::Refs)),
        )
        .child(
            // Its grip and the next cell's overlap by 4 pt: the cells
            // (which take no press) leave the grips theirs.
            column_cell(Col::Graph, fit)
                .pointer_events(PointerEvents::BoxNone)
                .flex_row()
                .items_center()
                .justify_center()
                .px(zpx(4.0))
                .child(
                    Type::Eyebrow
                        .apply(text("GRAPH"))
                        .truncate()
                        .style_when(move || fit.get().graph < t::zf(GRAPH_LABEL_MIN), Styled::hidden),
                )
                .child(col_resize_handle(edges, Edge::Graph)),
        )
        .child(
            column_cell(Col::Description, fit)
                .pointer_events(PointerEvents::BoxNone)
                .pl(zpx(GAP))
                .flex_row()
                .items_center()
                .child(Type::Eyebrow.apply(text("DESCRIPTION")).truncate()),
        )
        .child(
            column_cell(Col::Author, fit)
                .flex_row()
                .items_center()
                .justify_center()
                .child(author_picker(store, fit))
                .child(col_resize_handle(edges, Edge::Author)),
        )
        .child(
            column_cell(Col::Date, fit)
                .flex_row()
                .items_center()
                .justify_end()
                .child(Type::Eyebrow.apply(text("DATE")).truncate())
                .child(col_resize_handle(edges, Edge::Date)),
        )
        .child(
            column_cell(Col::Id, fit)
                .flex_row()
                .items_center()
                .justify_end()
                .child(Type::Eyebrow.apply(text("COMMIT")).truncate())
                .child(col_resize_handle(edges, Edge::Id)),
        )
}

/// The AUTHOR header's picker (docs/design/author-highlight.md): the
/// people of the loaded history, each ticked or not; rows by anyone not
/// ticked fade while someone is.
fn author_picker(store: Store, fit: Fit) -> impl IntoElement {
    let open = signal(false);
    let command = component_ref::<nsh_base::Command>();
    // A scene's shot of the list open (debug builds only).
    #[cfg(debug_assertions)]
    if super::scene::opens_author_picker() {
        set_timeout(Duration::from_secs(6), move || open.set(true));
    }
    controls::header_picker(
        "AUTHOR",
        "Highlight authors",
        // Too narrow for the word and the badge (the avatar column's 32,
        // or 52 with the letter).
        move || fit.get().author_w < t::zf(AUTHOR_WORD_MIN),
        move || store.picked_count(),
        open,
        move || {
            if let Some(api) = command.api::<nsh_base::CommandApi>() {
                api.focus();
            }
        },
        move || author_card(store, command, open),
    )
}

/// The picker's card: the authors, most commits first, with Only me and
/// Clear under them.
fn author_card(store: Store, command: ComponentRef<nsh_base::Command>, open: Signal<bool>) -> View {
    store.read_me();
    let authors = computed(move || store.history_authors());
    let items = computed(move || {
        authors.with(|a| {
            a.iter()
                .map(|a| {
                    let name = if a.name.is_empty() { a.email.clone() } else { a.name.clone() };
                    nsh_base::CommandItem::new(a.email.clone(), name).keywords([a.email.clone()]).checked(store.author_picked(&a.email))
                })
                .collect::<Vec<_>>()
        })
    });
    let rows = computed(move || {
        controls::PickRows(std::rc::Rc::new(authors.with(|a| {
            a.iter()
                .map(|a| {
                    let key = if a.name.is_empty() { &a.email } else { &a.name };
                    let row = controls::PickRow {
                        email: a.email.clone().into(),
                        commits: a.commits,
                        hue: controls::hue_of(key),
                        initials: controls::initials(if a.name.is_empty() { &a.email } else { &a.name }).into(),
                    };
                    (SharedString::from(a.email.clone()), row)
                })
                .collect()
        })))
    });
    let many = move || authors.with(Vec::len) > t::PICK_FIELD_AT;
    let me_known = move || store.picks().me.with(|m| matches!(m, crate::store::Load::Ready(Some(_))));
    let footer = view()
        .flex_row()
        .items_center()
        .gap(zpx(4.0))
        .child(controls::button("Only me", Variant::Ghost, Size::Sm, move || store.pick_me()).disabled(move || !me_known()))
        .child(
            controls::button("Clear", Variant::Ghost, Size::Sm, move || store.clear_authors()).disabled(move || store.picked_count() == 0),
        );
    controls::pick_card(
        "HIGHLIGHT AUTHORS",
        "Highlight authors",
        items,
        rows,
        move |email| store.author_picked(email),
        many,
        footer,
        move |email| store.toggle_author(&email),
        move || open.set(false),
        command,
    )
}

pub fn history() -> impl IntoElement {
    let store = store();
    // HEAD's row and the work in progress's line to it, once for every row
    // that draws a piece of that line.
    let head = computed(move || wip_head(store));
    let prefs = crate::prefs::prefs();
    let entrance = Entrance::new();
    // The entrance belongs to the first read only: it starts as the read
    // lands (with the rows, which settle what it covers if they come
    // first) and the wave ends with it, so nothing made later plays it.
    // Under reduced motion it ends at once, everything shown.
    effect(move || {
        if !store.loaded.get() || !untracked(|| store.wave()) {
            return;
        }
        let (rows, _) = entrance.begin(store);
        #[cfg(debug_assertions)]
        let dir = store.dir.with(|d| d.clone());
        #[cfg(debug_assertions)]
        entrance::probe::started(&dir, rows);
        #[cfg(debug_assertions)]
        crate::rail_probe::record("rows", format!("{rows} rows"));
        if rows == 0 {
            entrance.t.set(1.0);
            store.end_wave();
            return;
        }
        // A scene's shot holds the entrance part-way (debug builds only).
        #[cfg(debug_assertions)]
        let held = super::scene::entrance_at();
        #[cfg(not(debug_assertions))]
        let held: Option<f32> = None;
        if let Some(at) = held {
            entrance.t.set(at);
            return;
        }
        let end = entrance.t.timing(1.0, motion::ENTRANCE, Easing::Linear);
        spawn(async move {
            // Timed from the first frame it draws, not from the ask: that
            // frame comes a little after it, while the window first shows.
            let first = entrance.t.value().await;
            let began = nsh_core::time::now();
            #[cfg(debug_assertions)]
            entrance::probe::read_start(&dir, first);
            #[cfg(not(debug_assertions))]
            let _ = first;
            let _ = end.await;
            store.end_wave();
            let ran = nsh_core::time::now() - began;
            #[cfg(debug_assertions)]
            entrance::probe::ended(&dir, entrance.t.value().await, ran.as_secs_f64() * 1000.0);
            #[cfg(not(debug_assertions))]
            let _ = ran;
        });
    });
    let search = store.search();
    // User-resizable columns, kept live while dragging and persisted on drop.
    let cols = signal(prefs.values.with_untracked(|s| s.history_columns));
    effect(move || {
        let saved = prefs.get(|s| s.history_columns);
        if cols.get_untracked() != saved {
            cols.set(saved);
        }
    });
    let edges = ColumnEdges::new(store, prefs, cols);
    // The list's element and where it has scrolled to, for a wheel over a
    // strip of the body to scroll it.
    let list = element_ref();
    let scrolled = stored(ListScroll::default());
    let width = signal(None::<f32>);
    // The zoom stepped, and the columns settle at their new widths.
    let settling = stored(false);
    effect(move || {
        t::z();
        settling.replace(true);
        set_timeout(Duration::from_millis(150), move || {
            settling.replace(false);
        });
    });
    let mark = move || store.hubbing().on_github.get();
    let author_display = move || prefs.get(|s| s.author_display);
    let fit = computed(move || fitted(width.get(), cols.get(), store.lanes.get(), author_display(), mark()));
    let skeleton_fit = computed(move || fitted(width.get(), cols.get(), 1, author_display(), mark()));
    let shows = computed(move || match (store.loaded.get(), store.load_error.with(Option::is_some)) {
        (false, false) => Shows::Loading,
        (false, true) => Shows::Failed,
        (true, _) if store.narrow().commits.with(|c| c.is_empty()) => Shows::Empty,
        _ => Shows::Commits,
    });
    // The skeleton stays over the rows as they come in and fades out
    // (redesign §7, #27): one instance from loading to the hand-off, so
    // its breath never restarts; gone at once when it never showed.
    let veil = motion();
    let veiled = signal(untracked(|| shows.get() == Shows::Loading));
    let loading_since = stored(nsh_core::time::now());
    // A read that finished while the rail slid, before the skeleton would
    // show: it never showed, so there is nothing to fade out.
    let hushed = stored(false);
    effect(move || {
        if store.quiet().get() {
            hushed.replace(true);
        }
    });
    effect(move || {
        if shows.get() == Shows::Loading {
            hushed.replace(false);
            loading_since.replace(nsh_core::time::now());
            veil.reset();
            veiled.set(true);
            return;
        }
        if !untracked(|| veiled.get()) {
            return;
        }
        let revealed = !hushed.get() && nsh_core::time::now() - loading_since.get() >= Duration::from_millis(motion::REVEAL_DELAY as u64);
        if !revealed || reduce_motion() {
            veiled.set(false);
            return;
        }
        let end = veil.play(motion::exit(motion::FAST, Easing::EaseOut, &[(MotionChannel::Opacity, 0.0)]));
        spawn(async move {
            let _ = end.await;
            veiled.set(false);
        });
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(move || theme().background)
        .child(when(move || search.open.get(), move || search_band(store)))
        .child(when(move || search.solo.with(|s| s.as_ref().is_some_and(|s| !s.tag)), move || solo_band(store, false)))
        .child(when(move || search.solo.with(|s| s.as_ref().is_some_and(|s| s.tag)), move || solo_band(store, true)))
        .child(column_header(store, edges, fit))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .relative()
                .on_layout(move |b: &Bounds<Points>| {
                    let h = b.size.height.0;
                    if entrance.height.get_untracked().is_none_or(|was| (was - h).abs() >= 0.5) {
                        entrance.height.set(Some(h));
                    }
                })
                .child(when(move || store.loaded.get() && store.wip_shows(), move || wip_row(store, head, fit, entrance)))
                .child(dynamic(move || {
                    let shows = shows.get();
                    untracked(|| match shows {
                        Shows::Loading => view().flex_1().label("Loading history").into_element(),
                        Shows::Failed => empty_state(
                            "Couldn't read this repository",
                            Type::Title,
                            "Git's message is in the bar above.",
                            Some(controls::button("Try again", Variant::Default, Size::Md, move || store.dismiss_error()).into_element()),
                        )
                        .into_element(),
                        Shows::Empty => {
                            empty_state("No commits yet", Type::Title, "Stage files and write a summary to make the first commit.", None)
                                .into_element()
                        }
                        Shows::Commits => commit_list(store, head, fit, entrance, list, scrolled).into_element(),
                    })
                }))
                // The column edges, over the rows (and the dock's place),
                // for the commits only (a failed first read leaves none; a later
                // failed one leaves the commits, and the strips).
                .child(when(move || shows.get() == Shows::Commits, move || column_edges(edges, fit, list, scrolled)))
                // Over the rows while it hands off to them.
                .child(when(
                    move || veiled.get() && !store.quiet().get(),
                    move || {
                        view()
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .right(px(0.0))
                            .bottom(px(0.0))
                            .overflow_hidden()
                            .pointer_events(PointerEvents::None)
                            .accessibility_elements_hidden(true)
                            .bind_motion(&veil)
                            .child(skeleton_rows(skeleton_fit))
                    },
                )),
        )
        .min_h(zpx(size::LIST_ROW))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let Some(was) = width.get_untracked() else { return width.set(Some(w)) };
            if (w - was).abs() < 0.5 {
                return;
            }
            // A jump (the side pane opening or closing, a zoom) glides
            // the columns; a drag follows the pointer.
            // A zoom step moves them with the window, not along a glide.
            if (w - was).abs() >= t::zf(row_fit::JUMP) && !settling.with(|s| *s) {
                controls::glide(motion::BASE);
            }
            width.set(Some(w));
        })
}

/// The search band at the top of the history (docs/design/search-highlight.md,
/// section 2): one row of 44 pt, the field from the 12 pt spine, the count
/// `n / N`, Previous, Next and Close; no rule, the list's own fill. It
/// glides the history down as it opens, its content fading in.
fn search_band(store: Store) -> impl IntoElement {
    let search = store.search();
    let field = element_ref();
    super::palette::remember_focus(field);
    field.on_focus_in(move || {
        search.field_focused.replace(true);
    });
    field.on_focus_out(move || {
        search.field_focused.replace(false);
    });
    // The field takes the keyboard as the band opens (`auto_focus`, since
    // it is not on screen yet when the band is made), and when asked again
    // while it shows (⌘F with the list's keyboard): once it is laid out.
    let asked = stored(untracked(|| search.focus.get()));
    effect(move || {
        let n = search.focus.get();
        if asked.replace(n) == n {
            return;
        }
        spawn(async move {
            if field.measure().await.is_some() {
                field.focus();
            }
        });
    });
    // ↓ in the field: into the list, the first row selected when none is.
    let into_results = move || {
        if store.selected_row.get_untracked().is_none() {
            store.step_selection(1);
        }
        store.focus().history.set(true);
    };
    let field_has_keys = signal(false);
    field.on_focus_in(move || field_has_keys.set(true));
    field.on_focus_out(move || field_has_keys.set(false));
    effect(move || {
        if field_has_keys.get() {
            let keys = KeyOptions { for_focus: true, when: nsh_core::keymap::When::Always, ..KeyOptions::default() };
            on_key_with("down", keys, move |_| into_results());
            // ↩ and ⇧↩: the next and the previous match, the keyboard
            // staying in the field. Held, they step on each auto-repeat,
            // and `step_match` lands a quick step at once.
            let held = KeyOptions { repeat: true, ..keys };
            on_key_with("enter", held, move |_| store.step_match(1, false));
            on_key_with("shift+enter", held, move |_| store.step_match(-1, false));
            // Escape in the field (the window's Escape is the field's to
            // leave): the query, then the band.
            on_key_with("escape", keys, move |_| {
                super::keys::cancel();
                if search.query.with_untracked(String::is_empty) {
                    store.close_search();
                } else {
                    store.set_search_text(String::new());
                }
            });
        }
    });
    // `Searching…` only once a run has gone on for 150 ms.
    let slow = signal(false);
    effect(move || {
        let on = search.searching.get();
        slow.set(false);
        if on {
            set_timeout(SEARCH_SLOW, move || {
                if search.searching.get_untracked() {
                    slow.set(true);
                }
            });
        }
    });
    let count = move || SharedString::from(store.search_count(slow.get()));
    // The count's box is at least as wide as `N / N` for the digits the
    // total has (tabular figures are all one width), so stepping from
    // `9 /` to `10 /` never moves the field.
    let room = move || {
        let n = crate::stats::grouped(search.lit.with(|l| l.as_ref().map_or(0, |l| l.ids.len())));
        let digits = n.chars().filter(char::is_ascii_digit).count() as f32;
        let commas = (n.len() as f32) - digits;
        px(t::zf(2.0 * (digits * COUNT_DIGIT + commas * COUNT_COMMA) + COUNT_SLASH))
    };
    let failure = move || search.error.get().map(|e| e.to_string());
    let arrive = motion().entering(motion::fade());
    let step = move |glyph: Icon, label: &'static str, id: CommandId, dir: isize| {
        controls::with_hint_bound(
            icon_button(glyph, label, move || store.step_match(dir, false)).disabled(move || !search.can_step()),
            move || SharedString::from(crate::prefs::hinted(label, id)),
        )
    };
    view()
        .px(zpx(12.0))
        .py(zpx(8.0))
        .flex_shrink_0()
        .bg(move || theme().background)
        .role(AccessibilityRole::Group)
        .label("Search history")
        .bind_motion(&arrive)
        .child(
            view()
                .flex_row()
                .items_center()
                .child(
                    search_field_hinted(
                        || SharedString::from("Search commits"),
                        || SharedString::from("Search commits"),
                        || Some(SharedString::from("Highlights commits by message, sha, author or path. Return goes to the next.")),
                        move || search.query.get(),
                        move |t| store.set_search_text(t),
                        field,
                    )
                    .flex_1()
                    .min_w(zpx(120.0)),
                )
                .child(
                    Type::Meta
                        .apply(text(count))
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_right()
                        .min_w(room)
                        .flex_shrink_0()
                        .ml(zpx(8.0))
                        .style_when(move || count().is_empty(), Styled::hidden),
                )
                .child(step(Icon::ChevronUp, "Previous match", CommandId::FindPrevious, -1).ml(zpx(8.0)))
                .child(step(Icon::ChevronDown, "Next match", CommandId::FindNext, 1).ml(zpx(2.0)))
                .child(icon_button(Icon::Close, "Close search", move || store.close_search()).ml(zpx(8.0))),
        )
        .child(field_error(failure))
}

/// The soloed branch's band over the history (docs/design/branch-solo.md):
/// `Solo: <branch>` in a removable chip, its ✕ leaving it. Under the
/// search band when that is open (its own bottom is the gap); 12 pt spine,
/// the list's own fill.
fn solo_band(store: Store, tag: bool) -> impl IntoElement {
    let search = store.search();
    let name = move || search.solo.with(|s| s.as_ref().map(|s| s.name.clone()).unwrap_or_default());
    let arrive = motion().entering(motion::fade());
    view()
        .flex_row()
        .items_center()
        .px(zpx(12.0))
        .pt(zpx(8.0))
        .style_when(move || search.open.get(), |s| s.pt(px(0.0)))
        .pb(zpx(8.0))
        .flex_shrink_0()
        .bg(move || theme().background)
        .bind_motion(&arrive)
        .child(controls::removable_chip(
            if tag { Icon::Tag } else { Icon::Branch },
            move || SharedString::from(format!("Solo: {}", name())),
            move || SharedString::from(format!("Solo {}: {}", if tag { "tag" } else { "branch" }, name())),
            move || SharedString::from(format!("Leave solo {}", name())),
            move || store.leave_solo(),
        ))
}

/// What the count's room reserves per figure (points at 100 %, Meta's
/// tabular digits with a little to spare), per thousands comma, and for the
/// ` / ` between the two numbers.
const COUNT_DIGIT: f32 = 7.6;
const COUNT_COMMA: f32 = 3.6;
const COUNT_SLASH: f32 = 11.0;

/// How long a search runs before the count says `Searching…`.
const SEARCH_SLOW: Duration = Duration::from_millis(motion::REVEAL_DELAY as u64);

#[cfg(test)]
mod tests {
    use super::{Edge, SUMMARY_MIN, Styled, format_date_at, format_date_time_at, grip_frame, resolve_cols, wip_clear};
    use crate::graph::layout_kinds;
    use crate::settings::{AuthorDisplay, HistoryColumns};

    #[test]
    fn a_narrow_history_gives_the_summary_its_room_before_the_refs() {
        let cols = HistoryColumns::default();
        let d = AuthorDisplay::default();
        for w in [150.0, 200.0, 270.0, 330.0, 420.0, 700.0] {
            let c = resolve_cols(Some(w), cols, 3, d, false);
            let room = w - super::GAP - c.refs - c.graph;
            assert!(!c.author && !c.date && !c.id || w > 400.0, "meta columns go first at {w}");
            if c.refs > 0.0 {
                assert!(c.refs >= super::REFS_KEEP, "no sliver of refs at {w}");
            }
            if w >= 270.0 {
                assert!(c.graph > 8.0 && room >= SUMMARY_MIN - 1.0, "graph and summary stay at {w}: {c:?}");
            }
        }
        let tiny = resolve_cols(Some(125.0), cols, 3, d, false);
        assert!(tiny.refs == 0.0 && tiny.graph >= super::GRAPH_KEEP, "a lane stays: {tiny:?}");
        assert!(125.0 - super::GAP - tiny.graph >= 60.0, "and some summary: {tiny:?}");
        let wide = resolve_cols(Some(1200.0), cols, 3, d, false);
        assert_eq!(wide.refs, cols.refs, "a wide history keeps its refs width");
    }

    #[test]
    fn the_work_in_progress_line_reaches_head_through_a_newer_stash() {
        // stash@{0} (newer than HEAD, on it), HEAD, then its parent.
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s", &["h"]), own("h", &["a"]), own("a", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)), None);
        let head = 1;
        assert!(wip_clear(&rows, head, rows[head].lane as usize), "HEAD's lane is free above it");
        // A lane in use above HEAD's own is no obstacle; HEAD's own is.
        assert!(!wip_clear(&rows, head, rows[0].lane as usize));
    }

    #[test]
    fn the_work_in_progress_line_runs_down_lane_0_past_newer_branches() {
        // main (m) is newer than HEAD (h, on a feature off b): HEAD keeps
        // lane 0 (docs/design/head-lane.md), so the line from the work in
        // progress reaches it.
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("m", &["b"]), own("h", &["b"]), own("b", &[])];
        let rows = layout_kinds(list.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false)), Some("h"));
        assert_eq!(rows[1].lane, 0);
        assert!(wip_clear(&rows, 1, 0));
    }

    #[test]
    fn dates() {
        assert_eq!(format_date_at(0, 0), "1970-01-01");
        assert_eq!(format_date_at(951_782_400, 0), "2000-02-29");
        assert_eq!(format_date_at(1_796_049_487, 0), "2026-11-30");
    }

    /// The date and time follow the local offset: a commit at 23:30 UTC is
    /// the next morning in Seoul (+9) and still that evening in New York (-5).
    #[test]
    fn dates_in_a_time_zone() {
        let late = 1_798_414_200; // 2026-12-27 23:30 UTC
        assert_eq!(format_date_time_at(late, 0), "2026-12-27 23:30");
        assert_eq!(format_date_time_at(late, 9 * 3600), "2026-12-28 08:30");
        assert_eq!(format_date_at(late, 9 * 3600), "2026-12-28");
        assert_eq!(format_date_time_at(late, -5 * 3600), "2026-12-27 18:30");
        assert_eq!(format_date_time_at(-60, 0), "1969-12-31 23:59");
    }

    /// A12: the grips (header and body) show the column-resize cursor, not
    /// the pointing hand.
    #[test]
    fn a_grip_shows_the_resize_cursor() {
        for edge in [Edge::Refs, Edge::Graph, Edge::Author, Edge::Date, Edge::Id] {
            let mut grip = grip_frame(edge);
            let style = format!("{:?}", grip.style());
            assert!(style.contains("ColResize"), "{edge:?}: {style}");
            assert!(!style.contains("Pointer"), "{edge:?}: {style}");
        }
    }
}
