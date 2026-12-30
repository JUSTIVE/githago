//! Lanes of the commit graph: which column each commit sits in, and which
//! lines pass through, end or start at its row. [`strokes`] turns a row
//! into the lines and curves one row's drawing strokes: a lane changing
//! column runs along the row's middle and turns a quarter circle into its
//! vertical, so the graph reads as curves rather than elbows.

use std::collections::{HashMap, HashSet};

/// The most lanes drawn; a lane past it is folded into the last.
pub const MAX_LANES: usize = 64;

/// A connector's quarter turn, as a share of the pitch
/// (docs/design/graph-bands.md, section 2.3).
pub const TURN: f32 = 0.5;

/// One row of the graph. Each mask is a bitmask of lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Row {
    /// The commit's lane.
    pub lane: u8,
    /// Lanes with a line from the top edge to the middle.
    pub top: u64,
    /// Lanes with a line from the middle to the bottom edge.
    pub bottom: u64,
    /// Lanes from above that end at this commit (they waited for it too).
    pub merges_in: u64,
    /// Lanes below that hold this commit's other parents.
    pub forks_out: u64,
    /// `merges_in | forks_out`, without the commit's own lane.
    pub links: u64,
    /// How many parents the commit has: 0 a root, 1 ordinary, 2+ a merge.
    pub parents: u8,
    /// The row is a stash (docs/design/stash-graph.md), whose own lane
    /// below its mark is a dashed connector.
    pub stash: bool,
    /// The row is another worktree's work in progress
    /// (docs/design/worktree-wip.md): fitted in by [`layout_wips`] on a
    /// lane beside its HEAD commit's, drawn as a hollow ring (`stash` is
    /// not set).
    pub wip: bool,
    /// Lanes whose strokes here belong to a stash's connector: lanes from
    /// above that began at a stash and have not yet reached its base, and
    /// a stash row's own lane. They are drawn dashed.
    pub dashed: u64,
    /// Lane 0 carries the lead's faint line here
    /// (docs/design/branch-lead-lane.md, section 15): the row is above the
    /// lead's tip, where lane 0 is kept empty, and the tip is listed below
    /// it. Drawn by [`ghost`]; it changes no lane, width or mask.
    pub lead_ghost: bool,
}

impl Row {
    /// Lane `i` runs straight through this row, top to bottom.
    pub fn passes(&self, i: usize) -> bool {
        let b = bit(i);
        i != self.lane as usize && self.top & b != 0 && self.bottom & b != 0 && self.merges_in & b == 0
    }

    pub fn is_merge(&self) -> bool {
        self.parents >= 2
    }

    /// A row of limited search results: the commit's mark alone on lane
    /// 0, no lines, as parentage between such rows is not real
    /// (docs/design/finding-things.md, section 2).
    pub fn mark_only(parents: usize) -> Self {
        Row { parents: parents.min(usize::from(u8::MAX)) as u8, ..Row::default() }
    }
}

/// Lays out commits given newest first, in topological order, as
/// `(id, parents)`.
pub fn layout<'a>(commits: impl IntoIterator<Item = (&'a str, &'a [String])>) -> Vec<Row> {
    layout_kinds(commits.into_iter().map(|(id, parents)| (id, parents, false)), None)
}

/// [`layout`] with each entry's kind: `(id, parents, stash)`. A stash is
/// laid out as a commit that nothing waits for, so it opens a lane of its
/// own, which runs dashed to its base.
///
/// `lead` is the commit whose line leads (docs/design/head-lane.md,
/// amended by docs/design/branch-lead-lane.md): HEAD's, or the tip of the
/// branch chosen in the sidebar. Lane 0 is kept for it and its first
/// parents, from the top of the graph down, so that branch is the leftmost
/// line. Above the lead's row lane 0 stays empty (nothing else takes it),
/// unless a merge above forks into the lead's commit, whose line then runs
/// down it. `None` lays out as before.
pub fn layout_kinds<'a>(commits: impl IntoIterator<Item = (&'a str, &'a [String], bool)>, lead: Option<&'a str>) -> Vec<Row> {
    // Each lane holds the id of the commit it is waiting for. Lane 0 waits
    // for the lead's commit from the start, and then, as each of its commits
    // takes the lane it waits in (the lowest), for the next first parent.
    let mut lanes: Vec<Option<&str>> = lead.map(|h| vec![Some(h)]).unwrap_or_default();
    // Lane 0 is reserved for the lead with no line drawn in it yet.
    let mut reserved = u64::from(lead.is_some());
    // The lanes that began at a stash and are still on their way down.
    let mut dashing = 0u64;
    let mut rows = Vec::new();
    for (id, parents, stash) in commits {
        // Lane 0 is still waiting for the lead here.
        let waiting_lead = reserved != 0;
        let top = mask(&lanes) & !reserved;
        let from_above = dashing;
        let waiting: Vec<usize> = (0..lanes.len()).filter(|&i| lanes[i] == Some(id)).collect();
        // A commit takes a lane some other commit waits in. When only
        // stashes wait for it (a stash on a branch tip), it keeps the lane
        // it would have had without them, and their lanes turn in.
        let plain = waiting.iter().copied().find(|&i| dashing & bit(i) == 0);
        let lane = match plain {
            Some(i) => i,
            None if stash && base_unwaited(&lanes, dashing, parents) => {
                // Nothing but stashes waits for its base: the base will
                // take the first free lane, so the stash opens the next.
                nth_free(&mut lanes, 1)
            }
            None => free_slot(&mut lanes),
        };
        // Other lanes that waited for this commit end here, merging in.
        let mut merges_in = 0u64;
        for &i in waiting.iter().filter(|&&i| i != lane) {
            lanes[i] = None;
            merges_in |= bit(i);
        }
        let count = parents.len().min(usize::from(u8::MAX)) as u8;
        let mut parents = parents.iter().map(String::as_str);
        lanes[lane] = parents.next();
        let mut forks_out = 0u64;
        for parent in parents {
            // A lane still carrying a stash's connector is not its base's
            // lane: forking into it would hand the stash's lane to the base.
            let target = if let Some(i) = (0..lanes.len()).find(|&i| lanes[i] == Some(parent) && dashing & bit(i) == 0) {
                i
            } else {
                let i = free_slot(&mut lanes);
                lanes[i] = Some(parent);
                i
            };
            forks_out |= bit(target);
        }
        while lanes.last() == Some(&None) {
            lanes.pop();
        }
        // The lead's commit takes its lane; a merge forking into it draws its
        // line down the lane from here.
        if lane == 0 || forks_out & 1 != 0 {
            reserved = 0;
        }
        // The faint lead line runs through a row above the lead's line, and
        // into the row where that line begins unless it is the first.
        let lead_ghost = waiting_lead && (reserved != 0 || !rows.is_empty());
        let bottom = mask(&lanes) & !reserved;
        let own = bit(lane);
        // Lanes that ended here or were taken again are no longer a
        // stash's; a stash's own lane begins one.
        dashing &= !(waiting.iter().fold(0, |m, &i| m | bit(i)) | forks_out | own);
        if stash && bottom & own != 0 {
            dashing |= own;
        }
        rows.push(Row {
            lane: lane.min(MAX_LANES - 1) as u8,
            top,
            bottom,
            merges_in: merges_in & !own,
            forks_out: forks_out & !own,
            links: (merges_in | forks_out) & !own,
            parents: count,
            stash,
            wip: false,
            dashed: (from_above & top) | if stash && bottom & own != 0 { own } else { 0 },
            lead_ghost,
        });
    }
    if reserved != 0 {
        // The lead is not listed: no line leads anywhere.
        for r in &mut rows {
            r.lead_ghost = false;
        }
    }
    rows
}

/// [`layout_kinds`] with worktree work in progress rows:
/// `(id, parents, stash, wip)`. Every entry but the WIP rows is laid out
/// exactly as without them, then each run of WIP rows (which sit just above
/// their HEAD commit's row) is fitted onto the lanes the history already
/// uses (docs/design/worktree-wip.md, section 2.3): the empty lane right of
/// the commit's lane, else the empty one left of it, else the commit's own
/// lane. A WIP never opens a lane, so no lane and no width moves. `lead`
/// keeps lane 0 for the lead's line, as in [`layout_kinds`]: a WIP above the
/// lead's row is not fitted onto lane 0 beside its commit.
pub fn layout_wips<'a>(commits: impl IntoIterator<Item = (&'a str, &'a [String], bool, bool)>, lead: Option<&'a str>) -> Vec<Row> {
    let entries: Vec<_> = commits.into_iter().collect();
    let mut rows = layout_kinds(entries.iter().filter(|e| !e.3).map(|e| (e.0, e.1, e.2)), lead);
    if entries.iter().all(|e| !e.3) {
        return rows;
    }
    let n = width(&rows);
    // Lane 0 is kept for the lead's line down to its row: no WIP above it is
    // fitted there (the lead unlisted: none at all).
    let lead_row = lead.map(|h| entries.iter().filter(|e| !e.3).position(|e| e.0 == h).unwrap_or(usize::MAX));
    let mut out = Vec::with_capacity(entries.len());
    let mut at = 0; // the next laid-out row
    let mut i = 0;
    while i < entries.len() {
        if !entries[i].3 {
            out.push(rows[at]);
            at += 1;
            i += 1;
            continue;
        }
        let run = entries[i..].iter().take_while(|e| e.3).count();
        i += run;
        let Some(&head) = rows.get(at) else {
            // No row to hang off (a WIP is only woven above a listed commit).
            out.extend(std::iter::repeat_n(Row { wip: true, parents: 1, ..Row::default() }, run));
            continue;
        };
        let base = head.lane as usize;
        let passing = head.top;
        // Nearest the commit first: the last of the run.
        let mut lane_of = vec![base; run];
        let mut taken = 0u64;
        let reserved = lead_row.is_some_and(|h| at <= h);
        for k in (0..run).rev() {
            let free = |c: usize| c < n && passing & bit(c) == 0 && taken & bit(c) == 0 && !(reserved && c == 0);
            if let Some(c) = [Some(base + 1), base.checked_sub(1)].into_iter().flatten().find(|&c| free(c)) {
                lane_of[k] = c;
                taken |= bit(c);
            }
        }
        let (mut above, mut added) = (0u64, 0u64);
        for &lane in &lane_of {
            let own = bit(lane);
            let top = passing | above;
            out.push(Row {
                lane: lane as u8,
                top,
                bottom: top | own,
                parents: 1,
                wip: true,
                dashed: (head.dashed & passing) | (above & !passing) | if passing & own == 0 { own } else { 0 },
                // Above a row the lead's faint line runs through, it runs
                // on through the WIP while lane 0 is free here.
                lead_ghost: head.lead_ghost && (top | own) & 1 == 0,
                ..Row::default()
            });
            above |= own;
            added |= own;
        }
        // The HEAD row turns each WIP's connector into its node; it is
        // pushed on the next pass, from the edited `rows`.
        let h = &mut rows[at];
        h.top |= added;
        let away = added & !bit(base);
        h.merges_in |= away;
        h.links |= away;
        h.dashed |= added & !passing;
    }
    out
}

/// Where each stash goes among `commits` (newest first, topo order, as
/// `(id, time)`): `(row to insert before, stash index)` sorted by row, and
/// by stash index (list order, `stash@{0}` first) within a row.
/// `stashes` are `(base, time)`.
///
/// A stash whose base is listed goes before the first row not newer than
/// it, but never below its base. One whose base is not listed goes by
/// time alone too, so the newest stashes show at once, wherever their
/// bases are: while older rows may follow (`more`) only when the loaded
/// rows reach back to its time (a row not newer than it is listed), else
/// it waits for the page that does. Its place does not move when its
/// base's page lands (the base is older than the stash).
pub fn weave(commits: &[(&str, i64)], stashes: &[(&str, i64)], more: bool) -> Vec<(usize, usize)> {
    let by_time = |time: i64| commits.iter().position(|&(_, t)| t <= time).unwrap_or(commits.len());
    let mut out: Vec<(usize, usize)> = stashes
        .iter()
        .enumerate()
        .filter_map(|(i, &(base, time))| {
            let at = by_time(time);
            if let Some(b) = commits.iter().position(|&(id, _)| id == base) {
                Some((b.min(at), i))
            } else {
                (!more || at < commits.len()).then_some((at, i))
            }
        })
        .collect();
    out.sort_unstable();
    out
}

/// Whether a stash's base, `parents`' first, has no lane of a commit
/// above waiting for it.
fn base_unwaited(lanes: &[Option<&str>], dashing: u64, parents: &[String]) -> bool {
    parents.first().is_some_and(|b| !(0..lanes.len()).any(|i| lanes[i] == Some(b.as_str()) && dashing & bit(i) == 0))
}

/// The `n`th (from 0) free slot, growing `lanes` to reach it.
fn nth_free(lanes: &mut Vec<Option<&str>>, n: usize) -> usize {
    let mut seen = 0;
    for i in 0.. {
        if i == lanes.len() {
            lanes.push(None);
        }
        if lanes[i].is_none() {
            if seen == n {
                return i;
            }
            seen += 1;
        }
    }
    unreachable!()
}

fn free_slot(lanes: &mut Vec<Option<&str>>) -> usize {
    if let Some(i) = lanes.iter().position(Option::is_none) {
        i
    } else {
        lanes.push(None);
        lanes.len() - 1
    }
}

fn bit(i: usize) -> u64 {
    1 << i.min(MAX_LANES - 1)
}

fn mask(lanes: &[Option<&str>]) -> u64 {
    lanes.iter().enumerate().filter(|(_, l)| l.is_some()).fold(0, |m, (i, _)| m | bit(i))
}

/// The lanes set in `mask`, lowest first.
pub fn lanes_of(mask: u64) -> impl Iterator<Item = usize> {
    (0..MAX_LANES).filter(move |&i| mask & (1 << i) != 0)
}

/// How many lanes the widest row uses.
pub fn width(rows: &[Row]) -> usize {
    rows.iter().map(Row::span).max().unwrap_or(1)
}

impl Row {
    /// How many lanes this row reaches: its last drawn lane, plus one.
    pub fn span(&self) -> usize {
        64 - (self.top | self.bottom | self.links | bit(self.lane as usize)).leading_zeros() as usize
    }
}

/// The circle's control-point factor for a quarter turn as a cubic.
pub const KAPPA: f32 = 0.552_284_8;

/// The measures one row is drawn at, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    /// The distance between lane centres.
    pub pitch: f32,
    /// The row's height.
    pub row_h: f32,
    /// Space before the first lane's column.
    pub inset: f32,
    /// How far from the node's centre lines stop: its radius (more for
    /// HEAD, whose ring sits outside it).
    pub edge: f32,
}

impl Geometry {
    /// Lane `i`'s centre.
    pub fn x(&self, i: usize) -> f32 {
        self.inset + self.pitch * (i as f32 + 0.5)
    }

    /// The row's middle.
    pub fn mid(&self) -> f32 {
        self.row_h / 2.0
    }

    /// The radius of the quarter turn joining a lane `dx` away into the
    /// row's middle: [`TURN`] of the pitch, at most the gap and half the
    /// row.
    pub fn turn(&self, dx: f32) -> f32 {
        (TURN * self.pitch).min(dx.abs()).min(self.row_h / 2.0)
    }
}

/// A point of a stroke, `(x, y)`.
pub type P = (f32, f32);

/// One piece of a stroke, from where the last one ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    Line(P),
    /// A cubic Bézier curve: two control points, then where it ends.
    Cubic(P, P, P),
}

/// What a stroke is, which sets the order they are painted in: lines
/// first, curves over them, so the lane that changes reads on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Line,
    Curve,
}

/// Whose ink a stroke is drawn in: the rule is that a line takes the
/// colour of the commit it leaves from (docs/design/graph-colors.md,
/// section 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// The ink that enters the row from its top edge in lane `i`.
    Above(usize),
    /// The ink lane `i` carries out of the row's bottom edge.
    Below(usize),
    /// This row's commit.
    Node,
}

/// One stroke of a row, in lane `lane`'s colour (or, by `flow`, another
/// one's: see [`RowInk`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub lane: usize,
    pub flow: Flow,
    /// A stash's connector: drawn dashed, in the muted ink, not the lane's.
    pub dashed: bool,
    pub kind: Kind,
    pub start: P,
    pub segs: Vec<Seg>,
}

/// The strokes of `row` at `g`: lines first, then curves. Lines stop at
/// the node's edge (`g.edge`), so the node needs no knock-out ring.
#[allow(clippy::similar_names)] // x of the lane, x of lane j: the geometry's own names
pub fn strokes(row: &Row, g: Geometry) -> Vec<Stroke> {
    let lane = row.lane as usize;
    let (h, m, xl) = (g.row_h, g.mid(), g.x(lane));
    let mut out = Vec::new();
    let dashed = |i: usize| row.dashed & bit(i) != 0;
    let line = |at: usize, flow: Flow, from: P, to: P, dashed: bool| Stroke {
        lane: at,
        flow,
        dashed,
        kind: Kind::Line,
        start: from,
        segs: vec![Seg::Line(to)],
    };
    for i in lanes_of(row.top | row.bottom).filter(|&i| row.passes(i)) {
        out.push(line(i, Flow::Above(i), (g.x(i), 0.0), (g.x(i), h), dashed(i)));
    }
    if row.top & bit(lane) != 0 {
        out.push(line(lane, Flow::Above(lane), (xl, 0.0), (xl, m - g.edge), dashed(lane) && !row.stash));
    }
    if row.bottom & bit(lane) != 0 {
        out.push(line(lane, Flow::Node, (xl, m + g.edge), (xl, h), row.stash || (row.wip && dashed(lane))));
    }
    for j in lanes_of(row.merges_in) {
        out.push(Stroke { dashed: dashed(j), ..join(g, lane, j, true) });
    }
    for j in lanes_of(row.forks_out) {
        out.push(join(g, lane, j, false));
    }
    out
}

/// The lead's faint line in `row` at `g` (docs/design/branch-lead-lane.md,
/// section 15), `(from, to)` down lane 0, or `None` where the row has
/// none: from the top edge through the row, to the node's edge on the
/// lead's tip, or, on a merge forking into the lead's line, to where its
/// curve turns down lane 0.
pub fn ghost(row: &Row, g: Geometry) -> Option<(P, P)> {
    if !row.lead_ghost {
        return None;
    }
    let (x, lane) = (g.x(0), row.lane as usize);
    let end = if lane == 0 {
        g.mid() - g.edge
    } else if row.forks_out & 1 != 0 {
        g.mid() + g.turn(g.x(lane) - x)
    } else {
        g.row_h
    };
    Some(((x, 0.0), (x, end)))
}

/// The curve joining the node in lane `lane` to lane `j`: from above
/// (`above`, a lane ending here) or to below (a parent's lane). It runs
/// along the middle from the node's edge, then turns a quarter into lane
/// `j`'s vertical. A turn too wide for the gap left by the node is
/// narrowed into an elliptical quarter, so it still starts at the edge.
#[allow(clippy::many_single_char_names)] // h, m, x, y: the drawing's coordinates
fn join(g: Geometry, lane: usize, j: usize, above: bool) -> Stroke {
    let (h, m) = (g.row_h, g.mid());
    let (xl, xj) = (g.x(lane), g.x(j));
    let dx = xj - xl;
    let side = dx.signum();
    let ry = g.turn(dx);
    let rx = ry.min(dx.abs() - g.edge).max(0.0);
    let edge = (xl + side * g.edge, m);
    // Where the run along the middle meets the turn.
    let bend = (xj - side * rx, m);
    let k = KAPPA;
    if above {
        // Down lane j, turning toward the node, then along to its edge.
        let mut segs = Vec::new();
        if m - ry > 0.0 {
            segs.push(Seg::Line((xj, m - ry)));
        }
        segs.push(Seg::Cubic((xj, m - ry + k * ry), (xj - side * rx + side * k * rx, m), bend));
        if (bend.0 - edge.0).abs() > f32::EPSILON {
            segs.push(Seg::Line(edge));
        }
        Stroke { lane: j, flow: Flow::Above(j), dashed: false, kind: Kind::Curve, start: (xj, 0.0), segs }
    } else {
        // From the node's edge along the middle, turning down lane j.
        let mut segs = Vec::new();
        if (bend.0 - edge.0).abs() > f32::EPSILON {
            segs.push(Seg::Line(bend));
        }
        segs.push(Seg::Cubic((bend.0 + side * k * rx, m), (xj, m + ry - k * ry), (xj, m + ry)));
        if m + ry < h {
            segs.push(Seg::Line((xj, h)));
        }
        Stroke { lane: j, flow: Flow::Below(j), dashed: false, kind: Kind::Curve, start: edge, segs }
    }
}

/// How many hues the palette has (`lane-0` to `lane-7`).
pub const PALETTE: usize = 8;

/// One row's ink: the palette index of its commit, and of every lane that
/// enters it from its top edge (3 bits a lane, 16 lanes to a word).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ink {
    pub node: u8,
    pub above: [u64; 4],
}

fn get3(words: &[u64; 4], lane: usize) -> usize {
    let i = lane.min(MAX_LANES - 1);
    ((words[i / 16] >> ((i % 16) * 3)) & 7) as usize
}

fn set3(words: &mut [u64; 4], lane: usize, ink: u8) {
    let i = lane.min(MAX_LANES - 1);
    let (w, sh) = (i / 16, (i % 16) * 3);
    words[w] = (words[w] & !(7 << sh)) | (u64::from(ink & 7) << sh);
}

/// The colours of every row of the history, worked out once when the
/// rows are built (docs/design/graph-colors.md, section 2.5). Depth keeps
/// nothing: its ink is the lane.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Inks {
    #[default]
    Depth,
    /// One [`Ink`] per row, then one more: the lanes below the last row.
    Colored(Vec<Ink>),
}

impl Inks {
    /// What row `index`, laid out as `row`, is drawn in.
    pub fn row_ink(&self, index: usize, row: &Row) -> RowInk {
        match self {
            Inks::Colored(v) if index < v.len().saturating_sub(1) => {
                RowInk { colored: true, node: v[index].node, above: v[index].above, below: v[index + 1].above }
            }
            _ => RowInk { colored: false, node: row.lane, ..RowInk::default() },
        }
    }
}

/// The inks one row is painted with: [`Inks::row_ink`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowInk {
    colored: bool,
    node: u8,
    above: [u64; 4],
    below: [u64; 4],
}

impl RowInk {
    /// The commit's palette index.
    pub fn node(&self) -> usize {
        usize::from(self.node)
    }

    /// The ink of `flow`'s stroke.
    pub fn of(&self, flow: Flow) -> usize {
        match flow {
            Flow::Node => self.node(),
            Flow::Above(i) if self.colored => get3(&self.above, i),
            Flow::Below(i) if self.colored => get3(&self.below, i),
            Flow::Above(i) | Flow::Below(i) => i,
        }
    }
}

/// One commit as the colour pass reads it.
pub struct Meta<'a> {
    pub id: &'a str,
    pub parents: &'a [String],
    /// The refs that point here, as git decorates them.
    pub refs: &'a [String],
    pub email: &'a str,
    pub author: &'a str,
    pub summary: &'a str,
    pub stash: bool,
    pub wip: bool,
}

/// A named line of commits carried down a lane: how it ranks (0 the
/// trunk, 1 a branch, 2 a merge's branch, 3 unnamed) and its ink.
#[derive(Clone, Copy)]
struct Strand {
    rank: u8,
    ink: u8,
}

const NO_STRAND: Strand = Strand { rank: u8::MAX, ink: 0 };
const NEUTRAL: Strand = Strand { rank: 3, ink: 0 };

/// Each distinct name, e-mail or id hashed once.
struct Hues<'a> {
    cache: HashMap<&'a str, usize>,
    hue: fn(&str) -> usize,
}

impl<'a> Hues<'a> {
    fn get(&mut self, key: &'a str) -> usize {
        let hue = self.hue;
        *self.cache.entry(key).or_insert_with(|| hue(key))
    }

    /// A name's ink among `lane-1` to `lane-7`.
    fn other(&mut self, key: &'a str) -> u8 {
        (1 + self.get(key) % (PALETTE - 1)) as u8
    }
}

struct Lanes {
    strands: [Strand; MAX_LANES],
    packed: [u64; 4],
}

impl Lanes {
    fn set(&mut self, lane: usize, s: Strand) {
        let i = lane.min(MAX_LANES - 1);
        self.strands[i] = s;
        set3(&mut self.packed, i, s.ink);
    }

    fn live(&self, lane: usize) -> bool {
        self.strands[lane.min(MAX_LANES - 1)].rank != u8::MAX
    }
}

/// The branch a ref names: a local branch, or a remote one without its
/// remote. Tags and `HEAD` name none.
fn branch_name<'a>(r: &'a str, remotes: &HashSet<&str>) -> Option<&'a str> {
    let r = r.strip_prefix("HEAD -> ").unwrap_or(r);
    if r == "HEAD" || r.ends_with("/HEAD") || r.starts_with("tag: ") {
        return None;
    }
    if remotes.contains(r) {
        return r.split_once('/').map(|(_, n)| n);
    }
    Some(r)
}

/// The branch a merge commit's subject names:
/// `Merge pull request #N from owner/<name>`, `Merge branch '<name>' …`,
/// `Merge remote-tracking branch '<remote>/<name>'`.
pub fn merge_branch(subject: &str) -> Option<&str> {
    fn quoted(rest: &str) -> Option<&str> {
        rest.split('\'').nth(1).filter(|n| !n.is_empty())
    }
    let name = if let Some(rest) = subject.strip_prefix("Merge pull request #") {
        rest.split_once(" from ")?.1.split_whitespace().next()?.split_once('/')?.1
    } else if let Some(rest) = subject.strip_prefix("Merge remote-tracking branch ") {
        quoted(rest)?.split_once('/')?.1
    } else {
        quoted(subject.strip_prefix("Merge branch ")?)?
    };
    (!name.is_empty()).then_some(name)
}

/// Colours the rows by `mode` (docs/design/graph-colors.md, section 2.3).
/// `rows` and `metas` are the history's, newest first, in step; `trunk` is
/// the default branch, `remotes` the remote branches' names (`origin/x`),
/// and `hue` the stable hash a name or e-mail takes its colour from. One
/// pass, with each distinct name hashed once.
pub fn inks<'a>(
    mode: crate::settings::GraphColors,
    rows: &[Row],
    metas: &'a [Meta<'a>],
    trunk: Option<&str>,
    remotes: &[String],
    hue: fn(&str) -> usize,
) -> Inks {
    use crate::settings::GraphColors;
    if mode == GraphColors::Depth || rows.len() != metas.len() {
        return Inks::Depth;
    }
    let branch = mode == GraphColors::Branch;
    let remote_set: HashSet<&str> = if branch { remotes.iter().map(String::as_str).collect() } else { HashSet::new() };
    let by_id: HashMap<&str, usize> = if branch { metas.iter().enumerate().map(|(i, m)| (m.id, i)).collect() } else { HashMap::new() };
    let mut hues = Hues { cache: HashMap::new(), hue };
    // The highest-ranking branch at a commit: the trunk, else the first by name.
    let best = |refs: &'a [String]| -> Option<(u8, &'a str)> {
        let mut best: Option<(u8, &str)> = None;
        for n in refs.iter().filter_map(|r| branch_name(r, &remote_set)) {
            let cand = (u8::from(trunk != Some(n)), n);
            if best.is_none_or(|b| cand < b) {
                best = Some(cand);
            }
        }
        best
    };
    // The colour of a branch: the trunk's is lane-0, the others' 1 to 7.
    let named = |hues: &mut Hues<'a>, name: &'a str| -> u8 { if trunk == Some(name) { 0 } else { hues.other(name) } };
    let mut state = Lanes { strands: [NO_STRAND; MAX_LANES], packed: [0; 4] };
    let mut want: [Option<&str>; MAX_LANES] = [None; MAX_LANES];
    let mut out = Vec::with_capacity(rows.len() + 1);
    for (row, m) in rows.iter().zip(metas) {
        let above = state.packed;
        if m.wip {
            out.push(Ink { node: 0, above });
            continue;
        }
        let lane = (row.lane as usize).min(MAX_LANES - 1);
        let (node, carried) = if m.stash {
            (0, NEUTRAL)
        } else if branch {
            let mut strand = if state.live(lane) {
                // Several lanes may wait for this commit: the best-ranking
                // strand goes on, the lane taken winning a tie.
                let mut best_strand = state.strands[lane];
                for j in lanes_of(row.merges_in & !row.dashed).filter(|&j| state.live(j)) {
                    if state.strands[j.min(MAX_LANES - 1)].rank < best_strand.rank {
                        best_strand = state.strands[j.min(MAX_LANES - 1)];
                    }
                }
                best_strand
            } else if let Some((rank, name)) = best(m.refs) {
                Strand { rank, ink: named(&mut hues, name) }
            } else {
                Strand { rank: 3, ink: hues.other(m.id) }
            };
            if let Some((rank, name)) = best(m.refs).filter(|b| b.0 < strand.rank) {
                strand = Strand { rank, ink: named(&mut hues, name) };
            }
            (strand.ink, strand)
        } else {
            let key = if m.email.trim().is_empty() { m.author.trim() } else { m.email.trim() };
            let ink = (hues.get(key) % PALETTE) as u8;
            (ink, Strand { rank: 0, ink })
        };
        out.push(Ink { node, above });
        for j in lanes_of(row.merges_in) {
            state.set(j, NO_STRAND);
            want[j] = None;
        }
        let continues = row.bottom & bit(lane) != 0;
        state.set(lane, if continues { carried } else { NO_STRAND });
        want[lane] = if continues { m.parents.first().map(String::as_str) } else { None };
        // Each other parent's lane: one a lane already waits in, else the
        // lowest empty one, as `layout` took them.
        let mut assigned = 0u64;
        for p in m.parents.iter().skip(1) {
            let free = row.forks_out & !assigned;
            let target = lanes_of(free).find(|&j| want[j] == Some(p.as_str())).or_else(|| lanes_of(free).find(|&j| want[j].is_none()));
            let Some(j) = target else { continue };
            assigned |= bit(j);
            let waiting = want[j] == Some(p.as_str());
            want[j] = Some(p.as_str());
            if m.stash {
                continue;
            }
            if !branch {
                state.set(j, carried);
            } else if !waiting || !state.live(j) {
                let on_parent = by_id.get(p.as_str()).and_then(|&k| best(metas[k].refs));
                let strand = if let Some((rank, name)) = on_parent {
                    Strand { rank, ink: named(&mut hues, name) }
                } else if let Some(name) = merge_branch(m.summary) {
                    // A subject naming the trunk (`git pull` on develop)
                    // ranks as the trunk, so no branch ref lower on the
                    // strand takes it over.
                    Strand { rank: if trunk == Some(name) { 0 } else { 2 }, ink: named(&mut hues, name) }
                } else {
                    Strand { rank: 3, ink: hues.other(p) }
                };
                state.set(j, strand);
            }
        }
    }
    out.push(Ink { node: 0, above: state.packed });
    // The lead's faint line takes the ink of the line it leads to: the
    // tip's, or that of the merge's curve forking into it. Lane 0 enters
    // no row it runs through, so nothing else reads that ink there.
    if let Some(last) = rows.iter().rposition(|r| r.lead_ghost) {
        let lead = if rows[last].lane == 0 { out[last].node } else { get3(&out[last + 1].above, 0) as u8 };
        for (ink, _) in out.iter_mut().zip(rows).filter(|(_, r)| r.lead_ghost) {
            set3(&mut ink.above, 0, lead);
        }
    }
    Inks::Colored(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(list: &[(&str, &[&str])]) -> Vec<Row> {
        let owned: Vec<(String, Vec<String>)> =
            list.iter().map(|(id, p)| ((*id).to_owned(), p.iter().map(|s| (*s).to_owned()).collect())).collect();
        layout(owned.iter().map(|(id, p)| (id.as_str(), p.as_slice())))
    }

    fn owned(list: &[(String, Vec<String>)]) -> Vec<Row> {
        layout(list.iter().map(|(id, p)| (id.as_str(), p.as_slice())))
    }

    #[test]
    fn packed_inks_hold_every_lane() {
        let mut w = [0u64; 4];
        for i in 0..MAX_LANES {
            set3(&mut w, i, (i % 8) as u8);
        }
        for i in 0..MAX_LANES {
            assert_eq!(get3(&w, i), i % 8);
        }
        assert_eq!(get3(&w, 200), 63 % 8);
    }

    #[test]
    fn a_straight_line_is_one_lane() {
        let rows = run(&[("c", &["b"]), ("b", &["a"]), ("a", &[])]);
        assert!(rows.iter().all(|r| r.lane == 0 && r.links == 0));
        assert_eq!(rows[0].top, 0);
        assert_eq!(rows[1].top, 1);
        assert_eq!(rows[2].bottom, 0);
        assert_eq!(rows[2].parents, 0);
    }

    #[test]
    fn a_merge_forks_then_joins() {
        // m merges a feature (f) into main (b); both come from a.
        let rows = run(&[("m", &["b", "f"]), ("f", &["a"]), ("b", &["a"]), ("a", &[])]);
        assert_eq!(rows[0].links, 0b10, "the merge opens lane 1");
        assert_eq!(rows[1].lane, 1);
        assert_eq!(rows[2].lane, 0);
        assert_eq!(rows[3].links, 0b10, "lane 1 joins back at a");
        assert_eq!(width(&rows), 2);
    }

    #[test]
    fn an_octopus_merge_forks_into_each_parent() {
        let rows = run(&[("o", &["a", "b", "c"]), ("b", &["a"]), ("c", &["a"]), ("a", &[])]);
        assert_eq!(rows[0].parents, 3);
        assert!(rows[0].is_merge());
        assert_eq!(rows[0].forks_out, 0b110);
        assert_eq!(rows[0].merges_in, 0);
        assert_eq!(rows[3].merges_in, 0b110);
        assert!(!rows[3].is_merge());
        assert_eq!(width(&rows), 3);
    }

    #[test]
    fn many_branches_each_keep_a_lane() {
        let tips = |n: usize| {
            let mut list: Vec<(String, Vec<String>)> = (0..n).map(|i| (format!("t{i}"), vec!["base".to_owned()])).collect();
            list.push(("base".to_owned(), Vec::new()));
            list
        };
        let rows = owned(&tips(40));
        for (i, row) in rows.iter().take(40).enumerate() {
            assert_eq!(row.lane as usize, i, "tip {i}");
        }
        assert_eq!(rows[40].lane, 0);
        assert_eq!(rows[40].merges_in.count_ones(), 39);
        assert_eq!(width(&rows), 40);

        // Past the last lane, tips fold into it.
        let rows = owned(&tips(70));
        assert_eq!(rows[63].lane, 63);
        assert!(rows[64..70].iter().all(|r| r.lane as usize == MAX_LANES - 1));
        assert_eq!(width(&rows), MAX_LANES);
    }

    #[test]
    fn a_link_crosses_a_passing_lane() {
        let rows = run(&[("c1", &["base"]), ("c2", &["q"]), ("m", &["r", "base"])]);
        let m = rows[2];
        assert_eq!(m.lane, 2);
        assert_eq!(m.forks_out, 0b001);
        assert!(m.passes(1));
        assert_eq!((m.merges_in | m.forks_out) & 0b010, 0);
    }

    #[test]
    fn a_lane_ends_and_is_taken_again_in_one_row() {
        // a waits in lanes 0 and 1; at a, lane 1 ends and a's second
        // parent takes it again.
        let rows = run(&[("x", &["a"]), ("y", &["a"]), ("a", &["p", "q"])]);
        let a = rows[2];
        assert_eq!(a.lane, 0);
        assert_ne!(a.merges_in & 0b10, 0);
        assert_ne!(a.forks_out & 0b10, 0);
        assert!(!a.passes(1));
    }

    #[test]
    fn a_merge_into_a_lane_already_waiting() {
        // b waits in lane 1 (from y); m's second parent is b too.
        let rows = run(&[("x", &["a"]), ("y", &["b"]), ("m", &["a", "b"])]);
        let m = rows[2];
        assert_eq!(m.lane, 2);
        assert_ne!(m.forks_out & 0b10, 0);
        assert!(m.passes(1), "the vertical is drawn and the curve joins it");
    }

    #[test]
    fn an_adjacent_fork_is_one_quarter_turn() {
        let rows = run(&[("m", &["a", "b"]), ("b", &["a"]), ("a", &[])]);
        let r = 5.0;
        let at = |pitch: f32| {
            let g = Geometry { pitch, row_h: 32.0, inset: 8.0, edge: r };
            let s = strokes(&rows[0], g);
            let fork = s.into_iter().find(|s| s.kind == Kind::Curve).unwrap();
            (g, fork)
        };
        let (g, fork) = at(16.0);
        assert_eq!(fork.lane, 1);
        assert_eq!(fork.start, (g.x(0) + r, 16.0));
        assert_eq!(fork.segs.len(), 3, "run, turn, vertical: {fork:?}");
        assert!(matches!(fork.segs[1], Seg::Cubic(_, _, end) if end == (g.x(1), 24.0)));
        assert!((g.turn(g.pitch) - 8.0).abs() < f32::EPSILON, "half a pitch");
        assert_eq!(fork.segs.last(), Some(&Seg::Line((g.x(1), 32.0))), "then a vertical");

        let (g, fork) = at(8.0);
        assert!((g.turn(g.pitch) - 4.0).abs() < f32::EPSILON);
        assert!(matches!(fork.segs[0], Seg::Cubic(_, _, end) if end == (g.x(1), 20.0)));
        assert_eq!(fork.segs.last(), Some(&Seg::Line((g.x(1), 32.0))), "then a vertical");
    }

    #[test]
    fn a_distant_merge_runs_then_turns() {
        // Lane 3 ends at a, three lanes from it: down, a quarter turn of
        // half a pitch, then a run along the middle to the node's edge.
        let rows = run(&[("w", &["a"]), ("x", &["p"]), ("y", &["q"]), ("z", &["a"]), ("a", &[])]);
        let a = rows[4];
        assert_eq!(a.merges_in, 0b1000);
        let g = Geometry { pitch: 16.0, row_h: 32.0, inset: 8.0, edge: 5.0 };
        let curve = strokes(&a, g).into_iter().find(|s| s.kind == Kind::Curve).unwrap();
        assert_eq!(curve.start, (g.x(3), 0.0));
        assert_eq!(curve.segs.len(), 3, "a vertical, the turn, the run");
        assert_eq!(curve.segs[0], Seg::Line((g.x(3), 8.0)));
        assert!(matches!(curve.segs[1], Seg::Cubic(_, _, end) if end == (g.x(3) - 8.0, 16.0)));
        assert_eq!(curve.segs[2], Seg::Line((g.x(0) + 5.0, 16.0)));
    }

    #[test]
    fn lines_stop_at_the_node() {
        let rows = run(&[("c", &["b"]), ("b", &["a"]), ("a", &[])]);
        let g = Geometry { pitch: 16.0, row_h: 32.0, inset: 8.0, edge: 5.0 };
        let s = strokes(&rows[1], g);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].segs, [Seg::Line((g.x(0), 11.0))]);
        assert_eq!(s[1].start, (g.x(0), 21.0));
    }

    #[test]
    fn a_stash_opens_a_lane_and_runs_dashed_to_its_base() {
        // s hangs off b on its own lane; main (c, b, a) is lane 0.
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("c", &["b"]), own("s", &["b"]), own("b", &["a"]), own("a", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 1)), None);
        let s = rows[1];
        assert!(s.stash);
        assert_eq!(s.lane, 1, "its own lane, beside main's");
        assert_eq!(s.top, 0b01, "nothing waits for a stash");
        assert_eq!(s.bottom, 0b11);
        assert_eq!(s.dashed, 0b10, "its own stub is a connector");
        // Main's lane passing the stash is not dashed.
        assert!(s.passes(0));
        let g = Geometry { pitch: 24.0, row_h: 34.0, inset: 12.0, edge: 6.0 };
        let lines = strokes(&s, g);
        assert!(lines.iter().any(|k| k.lane == 0 && !k.dashed));
        assert!(lines.iter().any(|k| k.lane == 1 && k.dashed));
        // At the base the stash's lane turns in, dashed.
        let b = rows[2];
        assert_eq!(b.merges_in, 0b10);
        assert_eq!(b.dashed, 0b10);
        let curve = strokes(&b, g).into_iter().find(|k| k.kind == Kind::Curve).unwrap();
        assert!(curve.dashed && curve.lane == 1);
        // Below it, nothing is dashed any more.
        assert_eq!(rows[3].dashed, 0);
        // Plain commits are never stash rows.
        assert!(!rows[0].stash && rows[0].dashed == 0);
    }

    #[test]
    fn a_stash_without_its_base_stands_alone() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s", &[]), own("a", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)), None);
        assert_eq!((rows[0].top, rows[0].bottom, rows[0].dashed), (0, 0, 0));
        assert!(rows[0].stash);
    }

    #[test]
    fn two_stashes_on_one_base_take_adjacent_lanes() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s0", &["b"]), own("s1", &["b"]), own("b", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i < 2)), None);
        assert_eq!((rows[0].lane, rows[1].lane), (1, 2));
        assert_eq!(rows[1].dashed, 0b110, "the first stash's lane passes, dashed, and its own begins");
        assert_eq!(rows[2].lane, 0, "the base keeps its own lane");
        assert_eq!(rows[2].merges_in, 0b110);
    }

    #[test]
    fn a_stash_on_a_tip_branches_off_on_its_own_lane() {
        // h (HEAD), b, a with a stash newer than all of them, on h.
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s", &["h"]), own("h", &["b"]), own("b", &["a"]), own("a", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)), None);
        let (s, h) = (rows[0], rows[1]);
        assert_ne!(s.lane, h.lane);
        assert_eq!(h.lane, 0, "the branch keeps its column");
        assert_ne!(h.merges_in & bit(s.lane as usize), 0, "the stash turns in at its base");
        assert_ne!(h.dashed & bit(s.lane as usize), 0);
        assert_eq!(h.top & bit(0), 0, "nothing runs into HEAD's own lane from above");
        assert!(rows[2..].iter().all(|r| r.lane == 0 && r.dashed == 0));
        // With a newer commit above, nothing changes for the base.
        let list = [own("n", &["h"]), own("s", &["h"]), own("h", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 1)), None);
        assert_ne!(rows[1].lane, rows[2].lane);
        assert_eq!(rows[2].lane, 0);
    }

    #[test]
    fn stashes_are_placed_by_time_and_never_below_their_base() {
        let commits = [("c", 30), ("b", 20), ("a", 10)];
        // Newer than c: above it; between: before the older; and by list order.
        assert_eq!(weave(&commits, &[("b", 40), ("b", 25), ("b", 15)], false), [(0, 0), (1, 1), (1, 2)]);
        // Older base but a newer time than a row above it: kept above the base.
        let skewed = [("b", 30), ("c", 10)];
        assert_eq!(weave(&skewed, &[("b", 5)], false), [(0, 0)]);
        // A base on a later page: by time at once; with none to follow, by time.
        assert_eq!(weave(&commits, &[("zz", 25)], true), [(1, 0)], "an unlisted base: by time at once");
        assert_eq!(weave(&commits, &[("zz", 5)], true), [], "older than every loaded row: waits");
        assert_eq!(weave(&commits, &[("zz", 25)], false), [(1, 0)]);
        assert_eq!(weave(&commits, &[("zz", 1)], false), [(3, 0)]);
    }

    #[test]
    fn a_rows_span_is_its_last_lane() {
        // a merges b; b and c are on lanes 1 and 2 at a's row.
        let rows = run(&[("a", &["b", "c"]), ("c", &["d"]), ("b", &["d"]), ("d", &["e"]), ("e", &[])]);
        assert_eq!(rows[0].span(), 2);
        assert_eq!(width(&rows), 2);
        // d is where lane 1 merges back: it still reaches it.
        assert_eq!(rows[3].span(), 2);
        // The narrow tail of a wide graph spans only its own lanes.
        assert_eq!(rows[4].span(), 1);
        assert_eq!(width(&rows[4..]), 1);
    }

    #[test]
    fn a_merge_below_a_stash_does_not_take_the_stashs_lane() {
        // s: a stash on feature's tip b; m: main (x) merging feature (b).
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s", &["b"]), own("m", &["x", "b"]), own("b", &["x"]), own("x", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)), None);
        let stash = rows[0].lane as usize;
        assert_ne!(rows[0].lane, rows[2].lane, "the stash is on its base's lane");
        assert_ne!(rows[2].merges_in & bit(stash), 0, "the stash's connector turns in at its base");
        assert_ne!(rows[2].dashed & bit(stash), 0, "the stash's connector is dashed down to its base");
    }

    #[test]
    fn pass_through_lanes_are_stroked_on_a_stash_row_like_on_a_commit_row() {
        // 20 branch tips open 20 lanes onto one base, then a stash with its
        // base not loaded (no parents) and one on the base, then the base.
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let mut list: Vec<(String, Vec<String>)> = (0..20).map(|i| own(&format!("t{i}"), &["base"])).collect();
        list.push(own("alone", &[]));
        list.push(own("on-base", &["base"]));
        list.push(own("c", &["base"]));
        list.push(own("base", &[]));
        let stash_at = [20, 21];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), stash_at.contains(&i))), None);
        let g = Geometry { pitch: 30.0, row_h: 34.0, inset: 12.0, edge: 10.0 };
        for at in stash_at {
            let row = rows[at];
            assert!(row.stash);
            let drawn: Vec<usize> = strokes(&row, g)
                .iter()
                .filter(|s| s.kind == Kind::Line && s.start == (g.x(s.lane), 0.0) && s.segs == [Seg::Line((g.x(s.lane), 34.0))])
                .map(|s| s.lane)
                .collect();
            let want: Vec<usize> =
                lanes_of(row.top & row.bottom).filter(|&i| i != row.lane as usize && row.merges_in & bit(i) == 0).collect();
            assert!(want.len() >= 19, "the lanes of the tips run through it: {want:?}");
            assert_eq!(drawn, want, "row {at}: every lane that runs top to bottom is stroked in full, top to bottom");
        }
    }

    /// `(id, parents)` entries; the ones named `wip*` are WIP rows.
    fn wip_rows(list: &[(&str, &[&str])]) -> Vec<Row> {
        let own: Vec<(String, Vec<String>)> =
            list.iter().map(|(id, p)| ((*id).to_owned(), p.iter().map(|p| (*p).to_owned()).collect())).collect();
        layout_wips(own.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false, id.starts_with("wip"))), None)
    }

    #[test]
    fn a_wip_takes_the_empty_lane_right_of_its_head() {
        let rows = wip_rows(&[("t0", &["h"]), ("t1", &["z"]), ("t2", &["y"]), ("z", &[]), ("wip", &["h"]), ("h", &[]), ("y", &[])]);
        let (w, h) = (rows[4], rows[5]);
        assert!(w.wip && !w.stash);
        assert_eq!((rows[5].lane, w.lane), (0, 1));
        assert_eq!(w.top, 0b101, "the lines passing into the head's row");
        assert_eq!(w.bottom, 0b111);
        assert_eq!(w.dashed, 0b010, "its connector is dashed, the commit line is not");
        assert_eq!(h.merges_in & 0b010, 0b010, "the head's node takes the connector's turn");
        assert_eq!(h.dashed & 0b010, 0b010);
        assert_eq!(width(&rows), 3);
    }

    #[test]
    fn a_wip_takes_the_left_lane_when_the_right_one_is_taken() {
        let rows = wip_rows(&[("t0", &["z"]), ("t1", &["h"]), ("t2", &["y"]), ("z", &[]), ("wip", &["h"]), ("h", &[]), ("y", &[])]);
        assert_eq!((rows[5].lane, rows[4].lane), (1, 0));
    }

    #[test]
    fn a_wip_on_the_rightmost_lane_stays_on_the_heads_lane() {
        let rows = wip_rows(&[("t0", &["a"]), ("t1", &["y"]), ("t2", &["h"]), ("a", &[]), ("wip", &["h"]), ("h", &[]), ("y", &[])]);
        let (w, h) = (rows[4], rows[5]);
        assert_eq!((h.lane, w.lane), (2, 2), "3 is past the lanes in use, 1 carries a line");
        assert_eq!(width(&rows), 3, "no lane is added");
        // A commit line runs there: it is solid through the ring.
        assert_eq!(w.dashed & 0b100, 0);
        assert_eq!(h.dashed & 0b100, 0);
        let g = Geometry { pitch: 24.0, row_h: 34.0, inset: 12.0, edge: 13.0 };
        assert!(strokes(&w, g).iter().all(|s| s.lane != 2 || !s.dashed));
    }

    #[test]
    fn a_lone_tip_gets_a_dashed_connector_on_its_own_lane() {
        let rows = wip_rows(&[("wip", &["h"]), ("h", &[])]);
        let (w, h) = (rows[0], rows[1]);
        assert_eq!((w.lane, h.lane), (0, 0));
        assert_eq!((w.top, w.bottom, w.dashed), (0, 0b1, 0b1));
        assert_eq!((h.top, h.dashed, h.merges_in), (0b1, 0b1, 0));
        let g = Geometry { pitch: 24.0, row_h: 34.0, inset: 12.0, edge: 13.0 };
        assert!(strokes(&w, g).iter().all(|s| s.dashed), "below the ring: dashed");
        assert!(strokes(&h, g).iter().any(|s| s.dashed), "into the node: dashed");
        assert_eq!(width(&rows), 1);
    }

    #[test]
    fn three_wips_on_one_commit_fill_both_neighbours_then_its_lane() {
        let rows = wip_rows(&[
            ("t0", &["a"]),
            ("t1", &["h"]),
            ("t2", &["c"]),
            ("a", &[]),
            ("c", &[]),
            ("wip1", &["h"]),
            ("wip2", &["h"]),
            ("wip3", &["h"]),
            ("h", &[]),
        ]);
        assert_eq!(rows[8].lane, 1);
        assert_eq!((rows[5].lane, rows[6].lane, rows[7].lane), (1, 0, 2), "top to bottom: the head's lane, left, right");
        assert_eq!(width(&rows), 3, "no lane is added");
        // The connectors above pass the rows below.
        assert_eq!(rows[6].dashed & 0b010, 0, "base is a commit line here");
        assert_eq!(rows[7].top & 0b001, 0b001);
        assert_eq!(rows[7].dashed & 0b001, 0b001);
    }

    #[test]
    fn two_wips_on_a_lone_tip_stack_on_its_lane() {
        let rows = wip_rows(&[("wip1", &["h"]), ("wip2", &["h"]), ("h", &[])]);
        assert_eq!((rows[0].lane, rows[1].lane), (0, 0));
        assert_eq!(rows[1].top, 0b1, "the upper connector runs into the lower ring");
        assert_eq!(width(&rows), 1);
    }

    #[test]
    fn wip_entries_do_not_move_the_other_rows() {
        let list: &[(&str, &[&str])] = &[("t0", &["a"]), ("t1", &["h"]), ("t2", &["c"]), ("a", &[]), ("c", &[]), ("h", &["m"]), ("m", &[])];
        let without = wip_rows(list);
        let mut with_list = list.to_vec();
        with_list.insert(5, ("wip1", &["h"]));
        with_list.insert(5, ("wip0", &["h"]));
        let with = wip_rows(&with_list);
        let rest: Vec<Row> = with.iter().filter(|r| !r.wip).copied().collect();
        assert_eq!(rest.len(), without.len());
        for (i, (a, b)) in rest.iter().zip(&without).enumerate() {
            assert_eq!(a.lane, b.lane, "row {i}");
            if i != 5 {
                assert_eq!(a, b, "row {i}");
            }
        }
        assert_eq!(width(&with), width(&without));
    }

    // ---- HEAD's lane (docs/design/head-lane.md) ----

    fn with_head(list: &[(&str, &[&str])], head: &str) -> Vec<Row> {
        let owned: Vec<(String, Vec<String>)> =
            list.iter().map(|(id, p)| ((*id).to_owned(), p.iter().map(|s| (*s).to_owned()).collect())).collect();
        layout_kinds(owned.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false)), Some(head))
    }

    /// No row above `at` draws in lane 0 or sits on it.
    fn lane_0_clear_above(rows: &[Row], at: usize) -> bool {
        rows[..at].iter().all(|r| r.lane != 0 && (r.top | r.bottom | r.links) & 1 == 0) && rows[at].top & 1 == 0
    }

    #[test]
    fn head_on_a_side_branch_is_lane_0_with_main_to_its_right() {
        // main (m2, m1) is newer than the feature HEAD is on (f2, f1); both
        // come from b.
        let list: &[(&str, &[&str])] = &[("m2", &["m1"]), ("m1", &["b"]), ("f2", &["f1"]), ("f1", &["b"]), ("b", &["a"]), ("a", &[])];
        assert_eq!(run(list)[2].lane, 1, "without HEAD, the newest line takes lane 0");
        let rows = with_head(list, "f2");
        let lanes: Vec<u8> = rows.iter().map(|r| r.lane).collect();
        assert_eq!(lanes, [1, 1, 0, 0, 0, 0], "HEAD's first parents down to the root are lane 0");
        assert!(lane_0_clear_above(&rows, 2), "nothing above HEAD's tip takes lane 0: {rows:?}");
        assert_eq!(rows[4].merges_in, 0b10, "main joins HEAD's line at the base");
        assert_eq!(width(&rows), 2, "no lane is added");
    }

    // ---- The lead lane (docs/design/branch-lead-lane.md) ----

    /// `main` (HEAD, newest first) and `topic`, diverging after `base`.
    const DIVERGED: &[(&str, &[&str])] =
        &[("m2", &["m1"]), ("m1", &["base"]), ("t2", &["t1"]), ("t1", &["base"]), ("base", &["a"]), ("a", &[])];

    #[test]
    fn a_pinned_branch_leads_lane_0_with_head_to_its_right() {
        let rows = with_head(DIVERGED, "t2");
        let lanes: Vec<u8> = rows.iter().map(|r| r.lane).collect();
        assert_eq!(lanes, [1, 1, 0, 0, 0, 0], "topic's first parents are lane 0, main's tip is right of it");
        assert!(lane_0_clear_above(&rows, 2), "lane 0 is empty above topic's tip: {rows:?}");
        assert_eq!(width(&rows), 2, "no lane is added");
    }

    #[test]
    fn unpinned_the_lead_is_head_again() {
        let rows = with_head(DIVERGED, "m2");
        let lanes: Vec<u8> = rows.iter().map(|r| r.lane).collect();
        assert_eq!(lanes, [0, 0, 1, 1, 0, 0], "main leads lane 0, topic's line is right of it");
        assert!(lane_0_clear_above(&rows, 0));
    }

    #[test]
    fn a_wip_above_the_lead_is_not_fitted_onto_lane_0() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        // The lead is topic (t), not HEAD's main: main's x on m and y beside
        // it, a WIP on m whose left lane is the lead's.
        let list = [own("x", &["m"]), own("y", &["b"]), own("wip", &["m"]), own("m", &["b"]), own("t", &["b"]), own("b", &[])];
        let rows = layout_wips(list.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false, id == "wip")), Some("t"));
        assert_eq!((rows[4].lane, rows[5].lane), (0, 0), "the lead and its parent: {rows:?}");
        assert!(rows[..4].iter().all(|r| r.lane != 0 && (r.top | r.bottom | r.links) & 1 == 0), "{rows:?}");
        assert_eq!(rows[2].lane, rows[3].lane, "the WIP stays on its commit's lane, not the lead's");
    }

    #[test]
    fn head_on_a_merge_keeps_its_first_parents_on_lane_0() {
        // HEAD is a merge of x into its own line (a); x's line forks right.
        let list: &[(&str, &[&str])] = &[("n", &["a"]), ("h", &["a", "x"]), ("x", &["a"]), ("a", &["r"]), ("r", &[])];
        let rows = with_head(list, "h");
        assert_eq!(rows[0].lane, 1, "a newer commit on another line");
        assert_eq!((rows[1].lane, rows[3].lane, rows[4].lane), (0, 0, 0));
        assert_ne!(rows[1].forks_out, 0, "HEAD forks to its second parent");
        assert_eq!(rows[1].forks_out & 1, 0);
        assert_ne!(rows[2].lane, 0);
        assert!(lane_0_clear_above(&rows, 1));
        assert_eq!(rows[3].merges_in.count_ones(), 2, "both lines join at a");
    }

    #[test]
    fn a_merge_above_head_runs_its_line_down_lane_0_into_head() {
        // main merged the feature HEAD is on (M's second parent), then went on.
        let list: &[(&str, &[&str])] = &[("m", &["d", "f"]), ("d", &["b"]), ("f", &["b"]), ("b", &[])];
        let rows = with_head(list, "f");
        assert_eq!(rows[0].lane, 1, "main's merge is right of HEAD");
        assert_eq!(rows[0].forks_out, 0b01, "it forks into HEAD's lane");
        assert_eq!(rows[0].bottom & 1, 1, "and its line runs down it");
        assert_eq!(rows[1].top & rows[1].bottom & 1, 1, "past main's next commit");
        assert_eq!((rows[2].lane, rows[2].top & 1), (0, 1), "to HEAD's node");
        assert_eq!(rows[3].lane, 0);
    }

    #[test]
    fn detached_head_below_newer_commits_is_lane_0() {
        // HEAD detached at h, three commits behind origin/main (o3..o1),
        // with a feature (t) newer still.
        let list: &[(&str, &[&str])] = &[("t", &["a"]), ("o3", &["o2"]), ("o2", &["o1"]), ("o1", &["h"]), ("h", &["a"]), ("a", &[])];
        let rows = with_head(list, "h");
        assert!(lane_0_clear_above(&rows, 4), "{rows:?}");
        assert_eq!((rows[4].lane, rows[5].lane), (0, 0));
        assert_ne!(rows[4].merges_in, 0, "main's newer commits join HEAD from the right");
        assert!(rows[..4].iter().all(|r| r.lane >= 1));
    }

    #[test]
    fn head_on_a_page_not_yet_loaded_keeps_lane_0_free() {
        let list: &[(&str, &[&str])] = &[("m2", &["m1"]), ("m1", &["m0"])];
        let rows = with_head(list, "h");
        assert!(rows.iter().all(|r| r.lane == 1 && r.top & 1 == 0 && r.bottom & 1 == 0));
        // The page with HEAD lands: the rows above keep their lanes.
        let more: &[(&str, &[&str])] = &[("m2", &["m1"]), ("m1", &["m0"]), ("h", &["m0"]), ("m0", &[])];
        let next = with_head(more, "h");
        // Only the lead's faint line appears above it (section 15): no lane,
        // mask or width moves.
        let lanes_only: Vec<Row> = next[..2].iter().map(|r| Row { lead_ghost: false, ..*r }).collect();
        assert_eq!(&lanes_only[..], &rows[..], "loading on moves no row above");
        assert!(rows.iter().all(|r| !r.lead_ghost), "no faint line toward an unlisted lead");
        assert!(next[..2].iter().all(|r| r.lead_ghost), "the faint line once it is listed");
        assert_eq!((next[2].lane, next[3].lane), (0, 0));
    }

    // ---- The lead's faint line (docs/design/branch-lead-lane.md, 15) ----

    #[test]
    fn the_faint_line_runs_down_lane_0_above_the_leads_tip_only() {
        let rows = with_head(DIVERGED, "t2");
        let ghosts: Vec<bool> = rows.iter().map(|r| r.lead_ghost).collect();
        assert_eq!(ghosts, [true, true, true, false, false, false], "the rows above topic's tip, and the tip's top half");
        let g = Geometry { pitch: 22.0, row_h: 32.0, inset: 10.0, edge: 10.0 };
        let x = g.x(0);
        assert_eq!(ghost(&rows[0], g), Some(((x, 0.0), (x, 32.0))), "through a row above, off its top edge");
        assert_eq!(ghost(&rows[2], g), Some(((x, 0.0), (x, 16.0 - 10.0))), "to the tip's node edge");
        assert_eq!(ghost(&rows[3], g), None);
        // It changes no lane, mask or width.
        let plain: Vec<Row> = rows.iter().map(|r| Row { lead_ghost: false, ..*r }).collect();
        let lanes: Vec<u8> = plain.iter().map(|r| r.lane).collect();
        assert_eq!(lanes, [1, 1, 0, 0, 0, 0]);
        assert!(lane_0_clear_above(&plain, 2));
        assert_eq!(width(&rows), 2);
    }

    #[test]
    fn no_faint_line_when_the_lead_is_the_top_row() {
        assert!(with_head(DIVERGED, "m2").iter().all(|r| !r.lead_ghost));
        assert!(run(DIVERGED).iter().all(|r| !r.lead_ghost), "no lead");
        let unlisted = with_head(DIVERGED, "nowhere");
        assert!(unlisted.iter().all(|r| !r.lead_ghost), "the lead not listed: none");
    }

    #[test]
    fn no_faint_line_where_a_merge_runs_the_real_line_down_lane_0() {
        // n above; main's merge m forks into HEAD's f, whose line then runs
        // down lane 0 from m's middle.
        let list: &[(&str, &[&str])] = &[("n", &["b"]), ("m", &["d", "f"]), ("d", &["b"]), ("f", &["b"]), ("b", &[])];
        let rows = with_head(list, "f");
        assert_eq!(rows[1].forks_out & 1, 1, "m forks into lane 0: {rows:?}");
        let ghosts: Vec<bool> = rows.iter().map(|r| r.lead_ghost).collect();
        assert_eq!(ghosts, [true, true, false, false, false], "down to the merge, none on the real line");
        let g = Geometry { pitch: 22.0, row_h: 32.0, inset: 10.0, edge: 10.0 };
        let (_, to) = ghost(&rows[1], g).unwrap();
        assert!(to.1 > g.mid() && to.1 < g.row_h, "it stops where the merge's curve turns down lane 0: {to:?}");
        // A merge forking into the lead on the first row: nothing above it.
        let top: &[(&str, &[&str])] = &[("m", &["d", "f"]), ("d", &["b"]), ("f", &["b"]), ("b", &[])];
        assert!(with_head(top, "f").iter().all(|r| !r.lead_ghost));
    }

    #[test]
    fn the_faint_line_runs_through_a_wip_above_the_lead_beside_lane_0() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("x", &["m"]), own("y", &["b"]), own("wip", &["m"]), own("m", &["b"]), own("t", &["b"]), own("b", &[])];
        let rows = layout_wips(list.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false, id == "wip")), Some("t"));
        let ghosts: Vec<bool> = rows.iter().map(|r| r.lead_ghost).collect();
        assert_eq!(ghosts, [true, true, true, true, true, false], "{rows:?}");
        // The WIP of the lead's own tip, on the first row: none.
        let list = [own("wip", &["t"]), own("t", &["b"]), own("m", &["b"]), own("b", &[])];
        let rows = layout_wips(list.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false, id == "wip")), Some("t"));
        assert!(rows.iter().all(|r| !r.lead_ghost), "{rows:?}");
    }

    #[test]
    fn the_faint_line_takes_the_leads_ink() {
        use crate::settings::GraphColors;
        let rows = with_head(DIVERGED, "t2");
        let refs: Vec<Vec<String>> =
            DIVERGED.iter().map(|(id, _)| if *id == "t2" { vec!["topic".to_owned()] } else if *id == "m2" { vec!["main".to_owned()] } else { vec![] }).collect();
        let parents: Vec<Vec<String>> = DIVERGED.iter().map(|(_, p)| p.iter().map(|s| (*s).to_owned()).collect()).collect();
        let metas: Vec<Meta<'_>> = DIVERGED
            .iter()
            .enumerate()
            .map(|(i, (id, _))| Meta { id, parents: &parents[i], refs: &refs[i], email: "", author: "", summary: "", stash: false, wip: false })
            .collect();
        let inks = inks(GraphColors::Branch, &rows, &metas, Some("main"), &[], str::len);
        let tip = inks.row_ink(2, &rows[2]).node();
        for (i, r) in rows.iter().enumerate().take(3) {
            assert_eq!(inks.row_ink(i, r).of(Flow::Above(0)), tip, "row {i}");
        }
        assert_eq!(inks.row_ink(0, &rows[0]).node(), inks.row_ink(1, &rows[1]).node(), "main keeps its own ink");
    }

    #[test]
    fn a_wip_above_head_is_not_fitted_onto_heads_lane() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        // main's x on m and y beside it; another worktree's WIP on m, whose
        // right lane carries y's line and whose left one is HEAD's (h).
        let list = [own("x", &["m"]), own("y", &["b"]), own("wip", &["m"]), own("m", &["b"]), own("h", &["b"]), own("b", &[])];
        let rows = layout_wips(list.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false, id == "wip")), Some("h"));
        assert_eq!((rows[4].lane, rows[5].lane), (0, 0), "HEAD and its parent: {rows:?}");
        assert!(rows[..4].iter().all(|r| r.lane != 0 && (r.top | r.bottom | r.links) & 1 == 0), "{rows:?}");
        assert_eq!(rows[2].lane, rows[3].lane, "the WIP stays on its commit's lane, not HEAD's");
    }

    #[test]
    fn a_stash_on_head_turns_in_at_lane_0() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s", &["h"]), own("m", &["b"]), own("h", &["b"]), own("b", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)), Some("h"));
        assert_eq!((rows[2].lane, rows[3].lane), (0, 0));
        assert!(lane_0_clear_above(&rows, 2), "{rows:?}");
        assert_ne!(rows[2].merges_in & bit(rows[0].lane as usize), 0, "the stash's connector turns in at HEAD");
        assert_ne!(rows[2].dashed & bit(rows[0].lane as usize), 0);
    }

    #[test]
    fn branch_colors_follow_head_onto_lane_0() {
        let list = [
            c("d2", &["d1"], &["develop"], "a", ""),
            c("d1", &["base"], &[], "a", ""),
            c("f1", &["base"], &["HEAD -> feature/x"], "a", ""),
            c("base", &[], &[], "a", ""),
        ];
        let rows = layout_kinds(list.iter().map(|x| (x.id, x.parents.as_slice(), false)), Some("f1"));
        assert_eq!((rows[0].lane, rows[2].lane), (1, 0));
        let metas: Vec<Meta<'_>> = list
            .iter()
            .map(|x| Meta {
                id: x.id,
                parents: &x.parents,
                refs: &x.refs,
                email: x.email,
                author: "n",
                summary: "",
                stash: false,
                wip: false,
            })
            .collect();
        let inks = inks(GraphColors::Branch, &rows, &metas, Some("develop"), &[], fake_hue);
        let node = |i: usize| inks.row_ink(i, &rows[i]).node();
        assert_eq!(node(2), 1 + fake_hue("feature/x") % 7, "HEAD's lane is its branch's colour");
        assert_eq!((node(0), node(1)), (0, 0), "develop keeps the trunk's, right of it");
        assert_eq!(node(3), 0, "below the fork, the trunk's line carries on in lane 0");
    }

    // ---- Graph colors (docs/design/graph-colors.md) ----

    use crate::settings::GraphColors;

    /// A stable stand-in for `controls::hue_of`.
    fn fake_hue(s: &str) -> usize {
        s.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(usize::from(b)))
    }

    struct C {
        id: &'static str,
        parents: Vec<String>,
        refs: Vec<String>,
        email: &'static str,
        summary: &'static str,
    }

    fn c(id: &'static str, parents: &[&str], refs: &[&str], email: &'static str, summary: &'static str) -> C {
        C {
            id,
            parents: parents.iter().map(|s| (*s).to_owned()).collect(),
            refs: refs.iter().map(|s| (*s).to_owned()).collect(),
            email,
            summary,
        }
    }

    fn colored(mode: GraphColors, list: &[C], trunk: Option<&str>) -> (Vec<Row>, Inks) {
        let rows = layout(list.iter().map(|x| (x.id, x.parents.as_slice())));
        let metas: Vec<Meta<'_>> = list
            .iter()
            .map(|x| Meta {
                id: x.id,
                parents: &x.parents,
                refs: &x.refs,
                email: x.email,
                author: "n",
                summary: x.summary,
                stash: false,
                wip: false,
            })
            .collect();
        let remotes = vec!["origin/develop".to_owned(), "origin/feature/x".to_owned()];
        let inks = inks(mode, &rows, &metas, trunk, &remotes, fake_hue);
        (rows, inks)
    }

    fn node(rows: &[Row], inks: &Inks, i: usize) -> usize {
        inks.row_ink(i, &rows[i]).node()
    }

    #[test]
    fn depth_colors_by_lane() {
        let list =
            [c("m", &["b", "f"], &[], "a", ""), c("f", &["a"], &[], "a", ""), c("b", &["a"], &[], "a", ""), c("a", &[], &[], "a", "")];
        let (rows, inks) = colored(GraphColors::Depth, &list, Some("develop"));
        assert_eq!(inks, Inks::Depth);
        for (i, r) in rows.iter().enumerate() {
            let ink = inks.row_ink(i, r);
            assert_eq!(ink.node(), r.lane as usize);
            assert_eq!(ink.of(Flow::Above(1)), 1);
            assert_eq!(ink.of(Flow::Below(1)), 1);
        }
    }

    /// develop's tip, a feature merged into it, and a second feature on top.
    fn history() -> Vec<C> {
        vec![
            c("top", &["m"], &["feature/y"], "bob", "wip"),
            c("m", &["d1", "f1"], &["develop", "origin/develop"], "ann", "Merge pull request #7 from ann/feature/x"),
            c("f1", &["base"], &["origin/feature/x"], "bob", "feature work"),
            c("d1", &["base"], &[], "ann", "develop work"),
            c("base", &[], &[], "ann", "root"),
        ]
    }

    #[test]
    fn branch_keeps_the_trunk_blue_and_a_feature_one_hue() {
        let (rows, inks) = colored(GraphColors::Branch, &history(), Some("develop"));
        // The top commit carries feature/y, on its own rows only.
        let y = node(&rows, &inks, 0);
        assert_ne!(y, 0);
        for i in 1..=1 {
            assert_eq!(node(&rows, &inks, i), 0, "develop's tip is lane-0");
        }
        assert_eq!(node(&rows, &inks, 3), 0);
        assert_eq!(node(&rows, &inks, 4), 0);
        // The feature: its node, and the fork curve from the merge into it.
        let x = node(&rows, &inks, 2);
        assert_ne!(x, 0);
        assert_eq!(x, 1 + fake_hue("feature/x") % 7);
        assert_eq!(inks.row_ink(1, &rows[1]).of(Flow::Below(rows[2].lane as usize)), x, "the fork curve");
        assert_eq!(inks.row_ink(2, &rows[2]).of(Flow::Above(rows[2].lane as usize)), x, "the line down to its first commit");
    }

    #[test]
    fn branch_hue_does_not_depend_on_the_lane() {
        // The same feature, alone and under a busier history.
        let alone = [c("f1", &["base"], &["feature/x"], "a", ""), c("base", &[], &[], "a", "")];
        let busy = [
            c("o1", &["base"], &["other"], "a", ""),
            c("o2", &["base"], &["other2"], "a", ""),
            c("f1", &["base"], &["origin/feature/x"], "a", ""),
            c("base", &[], &[], "a", ""),
        ];
        let (r1, i1) = colored(GraphColors::Branch, &alone, Some("develop"));
        let (r2, i2) = colored(GraphColors::Branch, &busy, Some("develop"));
        assert_ne!(r1[0].lane, r2[2].lane, "the feature moved lanes");
        assert_eq!(node(&r1, &i1, 0), node(&r2, &i2, 2));
    }

    #[test]
    fn the_trunk_survives_a_join_under_a_newer_feature() {
        let list = [
            c("z", &["x"], &["feature/z"], "a", ""),
            c("d", &["x"], &["develop"], "a", ""),
            c("x", &["base"], &[], "a", ""),
            c("base", &[], &[], "a", ""),
        ];
        let (rows, inks) = colored(GraphColors::Branch, &list, Some("develop"));
        assert_eq!(node(&rows, &inks, 1), 0);
        assert_eq!(node(&rows, &inks, 2), 0);
        assert_eq!(node(&rows, &inks, 3), 0);
        assert_ne!(node(&rows, &inks, 0), 0);
    }

    #[test]
    fn a_lower_ranking_ref_does_not_recolor_the_trunk() {
        let list = [c("d2", &["d1"], &["develop"], "a", ""), c("d1", &["d0"], &["backup/old"], "a", ""), c("d0", &[], &[], "a", "")];
        let (rows, inks) = colored(GraphColors::Branch, &list, Some("develop"));
        assert!((0..3).all(|i| node(&rows, &inks, i) == 0));
    }

    #[test]
    fn a_pull_merge_keeps_its_second_parent_on_the_trunk() {
        // `git pull` on develop: the merge's second parent is develop's
        // own work, and a release branch cut lower on it does not take the
        // strand's colour.
        let list = [
            c("m", &["d1", "r2"], &["develop"], "a", "Merge branch 'develop' of github.com:o/r into develop"),
            c("d1", &["base"], &[], "a", ""),
            c("r2", &["r1"], &[], "a", ""),
            c("r1", &["base"], &["release/1"], "a", ""),
            c("base", &[], &[], "a", ""),
        ];
        let (rows, inks) = colored(GraphColors::Branch, &list, Some("develop"));
        assert!(
            (0..5).all(|i| node(&rows, &inks, i) == 0),
            "every develop commit is lane-0: {:?}",
            (0..5).map(|i| node(&rows, &inks, i)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_merge_subject_names_a_strand_with_no_ref() {
        let list = [
            c("m", &["d1", "f1"], &["develop"], "a", "Merge branch 'feature/gone' into develop"),
            c("f1", &["base"], &[], "a", ""),
            c("d1", &["base"], &[], "a", ""),
            c("base", &[], &[], "a", ""),
        ];
        let (rows, inks) = colored(GraphColors::Branch, &list, Some("develop"));
        assert_eq!(node(&rows, &inks, 1), 1 + fake_hue("feature/gone") % 7);
        assert_eq!(node(&rows, &inks, 2), 0);
    }

    #[test]
    fn an_unnamed_strand_takes_its_first_commit_id() {
        let list = [c("t", &["base"], &[], "a", ""), c("base", &[], &[], "a", "")];
        let (rows, inks) = colored(GraphColors::Branch, &list, None);
        assert_eq!(node(&rows, &inks, 0), 1 + fake_hue("t") % 7);
        assert_eq!(node(&rows, &inks, 1), node(&rows, &inks, 0), "the lane carries the strand down");
    }

    #[test]
    fn merge_subjects_parse() {
        assert_eq!(merge_branch("Merge pull request #12 from owner/feature/x"), Some("feature/x"));
        assert_eq!(merge_branch("Merge branch 'fix-1' of github.com:o/r into develop"), Some("fix-1"));
        assert_eq!(merge_branch("Merge remote-tracking branch 'origin/topic'"), Some("topic"));
        assert_eq!(merge_branch("Fix the merge"), None);
    }

    #[test]
    fn author_colors_by_email_and_lines_leave_in_the_author_ink() {
        let list = [
            c("m", &["d1", "f1"], &[], " Ann@X.io ", ""),
            c("f1", &["base"], &[], "bob@x.io", ""),
            c("d1", &["base"], &[], "ann@x.io", ""),
            c("base", &[], &[], "bob@x.io", ""),
        ];
        let rows = layout(list.iter().map(|x| (x.id, x.parents.as_slice())));
        let metas: Vec<Meta<'_>> = list
            .iter()
            .map(|x| Meta {
                id: x.id,
                parents: &x.parents,
                refs: &x.refs,
                email: x.email,
                author: "n",
                summary: "",
                stash: false,
                wip: false,
            })
            .collect();
        let inks = inks(GraphColors::Author, &rows, &metas, None, &[], str::len);
        // Equal-length e-mails would collide under `len`, so test the rule on the lines.
        let m = inks.row_ink(0, &rows[0]);
        let f = rows[1].lane as usize;
        assert_eq!(m.of(Flow::Below(f)), m.node(), "the fork curve is the merge's author's");
        assert_eq!(inks.row_ink(1, &rows[1]).of(Flow::Above(f)), m.node(), "and the line down stays in it");
        assert_eq!(inks.row_ink(0, &rows[0]).node(), (" Ann@X.io ".trim().len()) % PALETTE);
    }

    #[test]
    fn a_fork_out_is_the_next_rows_above() {
        let list = history();
        for mode in [GraphColors::Branch, GraphColors::Author] {
            let (rows, inks) = colored(mode, &list, Some("develop"));
            for i in 0..rows.len() - 1 {
                let (a, b) = (inks.row_ink(i, &rows[i]), inks.row_ink(i + 1, &rows[i + 1]));
                for l in 0..4 {
                    assert_eq!(a.of(Flow::Below(l)), b.of(Flow::Above(l)));
                }
            }
        }
    }

    #[test]
    fn colors_are_in_the_palette_and_a_row_count_mismatch_is_depth() {
        let (rows, inks) = colored(GraphColors::Author, &history(), None);
        assert!((0..rows.len()).all(|i| node(&rows, &inks, i) < PALETTE));
        let metas: Vec<Meta<'_>> = Vec::new();
        assert_eq!(super::inks(GraphColors::Branch, &rows, &metas, None, &[], fake_hue), Inks::Depth);
    }

    /// Measures a lead change on a real repository
    /// (docs/design/branch-lead-lane.md, section 9):
    /// `GITHAGO_BENCH_REPO=<dir> cargo test --release --lib lead_change_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, on the repository GITHAGO_BENCH_REPO names"]
    fn lead_change_cost() {
        use crate::settings::GraphColors;
        use std::time::Instant;
        fn best(mut f: impl FnMut()) -> f64 {
            (0..40)
                .map(|_| {
                    let t = Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1000.0
                })
                .fold(f64::MAX, f64::min)
        }
        let Ok(dir) = std::env::var("GITHAGO_BENCH_REPO") else { return };
        for limit in [2_000usize, 100_000] {
            let snap = crate::git::Snapshot::load_signed(std::path::Path::new(&dir), limit).0.unwrap();
            let commits = &snap.commits;
            let pin = snap.local.iter().find(|r| r.name.starts_with("backup/") && commits.iter().any(|c| c.id == r.target));
            let tip = pin.map_or_else(|| commits[commits.len() / 2].id.clone(), |r| r.target.clone());
            let last = commits.last().unwrap().id.clone();
            let remotes: Vec<String> = snap.remote.iter().map(|r| r.name.clone()).collect();
            let resolve = best(|| {
                let t = snap.local.iter().find(|r| r.target == tip).map(|r| r.target.clone());
                std::hint::black_box(commits.iter().any(|c| Some(&c.id) == t.as_ref()));
                std::hint::black_box(commits.iter().any(|c| c.id == last));
            });
            let entries = || commits.iter().map(|c| (c.id.as_str(), c.parents.as_slice(), c.stash.is_some(), false));
            let rows = layout_wips(entries(), Some(tip.as_str()));
            let head = snap.head_id.as_deref();
            let lay = best(|| {
                std::hint::black_box(layout_wips(entries(), Some(tip.as_str())));
            });
            let lay_head = best(|| {
                std::hint::black_box(layout_wips(entries(), head));
            });
            let metas: Vec<Meta<'_>> = commits
                .iter()
                .map(|c| Meta {
                    id: &c.id,
                    parents: &c.parents,
                    refs: &c.refs,
                    email: &c.email,
                    author: &c.author,
                    summary: &c.summary,
                    stash: c.stash.is_some(),
                    wip: false,
                })
                .collect();
            let ink = |mode| {
                best(|| {
                    std::hint::black_box(inks(mode, &rows, &metas, snap.trunk.as_deref(), &remotes, crate::ui::controls::hue_of));
                })
            };
            println!(
                "commits {:>6}: lead resolve {resolve:.3} ms, rows {lay:.3} ms (HEAD lead {lay_head:.3} ms), inks Depth {:.3} ms, Branch {:.3} ms, tip row {:?}",
                commits.len(),
                ink(GraphColors::Depth),
                ink(GraphColors::Branch),
                commits.iter().position(|c| c.id == tip),
            );
        }
    }
}
