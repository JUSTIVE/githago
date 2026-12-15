//! Lanes of the commit graph: which column each commit sits in, and which
//! lines pass through, end or start at its row. [`strokes`] turns a row
//! into the lines and curves one row's drawing strokes: a lane changing
//! column runs along the row's middle and turns a quarter circle into its
//! vertical, so the graph reads as curves rather than elbows.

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
    layout_kinds(commits.into_iter().map(|(id, parents)| (id, parents, false)))
}

/// [`layout`] with each entry's kind: `(id, parents, stash)`. A stash is
/// laid out as a commit that nothing waits for, so it opens a lane of its
/// own, which runs dashed to its base.
pub fn layout_kinds<'a>(commits: impl IntoIterator<Item = (&'a str, &'a [String], bool)>) -> Vec<Row> {
    // Each lane holds the id of the commit it is waiting for.
    let mut lanes: Vec<Option<&str>> = Vec::new();
    // The lanes that began at a stash and are still on their way down.
    let mut dashing = 0u64;
    let mut rows = Vec::new();
    for (id, parents, stash) in commits {
        let top = mask(&lanes);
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
        let bottom = mask(&lanes);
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
        });
    }
    rows
}

/// [`layout_kinds`] with worktree work in progress rows:
/// `(id, parents, stash, wip)`. Every entry but the WIP rows is laid out
/// exactly as without them, then each run of WIP rows (which sit just above
/// their HEAD commit's row) is fitted onto the lanes the history already
/// uses (docs/design/worktree-wip.md, section 2.3): the empty lane right of
/// the commit's lane, else the empty one left of it, else the commit's own
/// lane. A WIP never opens a lane, so no lane and no width moves.
pub fn layout_wips<'a>(commits: impl IntoIterator<Item = (&'a str, &'a [String], bool, bool)>) -> Vec<Row> {
    let entries: Vec<_> = commits.into_iter().collect();
    let mut rows = layout_kinds(entries.iter().filter(|e| !e.3).map(|e| (e.0, e.1, e.2)));
    if entries.iter().all(|e| !e.3) {
        return rows;
    }
    let n = width(&rows);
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
        for k in (0..run).rev() {
            let free = |c: usize| c < n && passing & bit(c) == 0 && taken & bit(c) == 0;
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

/// One stroke of a row, in lane `lane`'s colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub lane: usize,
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
    let line =
        |at: usize, from: P, to: P, dashed: bool| Stroke { lane: at, dashed, kind: Kind::Line, start: from, segs: vec![Seg::Line(to)] };
    for i in lanes_of(row.top | row.bottom).filter(|&i| row.passes(i)) {
        out.push(line(i, (g.x(i), 0.0), (g.x(i), h), dashed(i)));
    }
    if row.top & bit(lane) != 0 {
        out.push(line(lane, (xl, 0.0), (xl, m - g.edge), dashed(lane) && !row.stash));
    }
    if row.bottom & bit(lane) != 0 {
        out.push(line(lane, (xl, m + g.edge), (xl, h), row.stash || (row.wip && dashed(lane))));
    }
    for j in lanes_of(row.merges_in) {
        out.push(Stroke { dashed: dashed(j), ..join(g, lane, j, true) });
    }
    for j in lanes_of(row.forks_out) {
        out.push(join(g, lane, j, false));
    }
    out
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
        Stroke { lane: j, dashed: false, kind: Kind::Curve, start: (xj, 0.0), segs }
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
        Stroke { lane: j, dashed: false, kind: Kind::Curve, start: edge, segs }
    }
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
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 1)));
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
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)));
        assert_eq!((rows[0].top, rows[0].bottom, rows[0].dashed), (0, 0, 0));
        assert!(rows[0].stash);
    }

    #[test]
    fn two_stashes_on_one_base_take_adjacent_lanes() {
        let own = |id: &str, parents: &[&str]| (id.to_owned(), parents.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        let list = [own("s0", &["b"]), own("s1", &["b"]), own("b", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i < 2)));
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
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)));
        let (s, h) = (rows[0], rows[1]);
        assert_ne!(s.lane, h.lane);
        assert_eq!(h.lane, 0, "the branch keeps its column");
        assert_ne!(h.merges_in & bit(s.lane as usize), 0, "the stash turns in at its base");
        assert_ne!(h.dashed & bit(s.lane as usize), 0);
        assert_eq!(h.top & bit(0), 0, "nothing runs into HEAD's own lane from above");
        assert!(rows[2..].iter().all(|r| r.lane == 0 && r.dashed == 0));
        // With a newer commit above, nothing changes for the base.
        let list = [own("n", &["h"]), own("s", &["h"]), own("h", &[])];
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 1)));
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
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), i == 0)));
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
        let rows = layout_kinds(list.iter().enumerate().map(|(i, (id, p))| (id.as_str(), p.as_slice(), stash_at.contains(&i))));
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
        layout_wips(own.iter().map(|(id, p)| (id.as_str(), p.as_slice(), false, id.starts_with("wip"))))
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
}
