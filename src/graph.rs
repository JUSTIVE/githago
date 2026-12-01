//! Lanes of the commit graph: which column each commit sits in, and which
//! lines pass through, end or start at its row. [`strokes`] turns a row
//! into the lines and curves one row's drawing strokes: a lane changing
//! column runs along the row's middle and turns a quarter circle into its
//! vertical, so the graph reads as curves rather than elbows.

/// The most lanes drawn; a lane past it is folded into the last.
pub const MAX_LANES: usize = 64;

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
    // Each lane holds the id of the commit it is waiting for.
    let mut lanes: Vec<Option<&str>> = Vec::new();
    let mut rows = Vec::new();
    for (id, parents) in commits {
        let top = mask(&lanes);
        let waiting: Vec<usize> = (0..lanes.len()).filter(|&i| lanes[i] == Some(id)).collect();
        let lane = match waiting.first() {
            Some(&i) => i,
            None => free_slot(&mut lanes),
        };
        // Other lanes that waited for this commit end here, merging in.
        let mut merges_in = 0u64;
        for &i in waiting.iter().skip(1) {
            lanes[i] = None;
            merges_in |= bit(i);
        }
        let count = parents.len().min(usize::from(u8::MAX)) as u8;
        let mut parents = parents.iter().map(String::as_str);
        lanes[lane] = parents.next();
        let mut forks_out = 0u64;
        for parent in parents {
            let target = if let Some(i) = lanes.iter().position(|l| *l == Some(parent)) {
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
        rows.push(Row {
            lane: lane.min(MAX_LANES - 1) as u8,
            top,
            bottom,
            merges_in: merges_in & !own,
            forks_out: forks_out & !own,
            links: (merges_in | forks_out) & !own,
            parents: count,
        });
    }
    rows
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
    /// row's middle: the gap, at most half the row.
    pub fn turn(&self, dx: f32) -> f32 {
        dx.abs().min(self.row_h / 2.0)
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
    let line = |at: usize, from: P, to: P| Stroke { lane: at, kind: Kind::Line, start: from, segs: vec![Seg::Line(to)] };
    for i in lanes_of(row.top | row.bottom).filter(|&i| row.passes(i)) {
        out.push(line(i, (g.x(i), 0.0), (g.x(i), h)));
    }
    if row.top & bit(lane) != 0 {
        out.push(line(lane, (xl, 0.0), (xl, m - g.edge)));
    }
    if row.bottom & bit(lane) != 0 {
        out.push(line(lane, (xl, m + g.edge), (xl, h)));
    }
    for j in lanes_of(row.merges_in) {
        out.push(join(g, lane, j, true));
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
        Stroke { lane: j, kind: Kind::Curve, start: (xj, 0.0), segs }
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
        Stroke { lane: j, kind: Kind::Curve, start: edge, segs }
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
        assert_eq!(fork.segs.len(), 1, "{fork:?}");
        assert!(matches!(fork.segs[0], Seg::Cubic(_, _, end) if end == (g.x(1), 32.0)));
        assert!((g.turn(g.pitch) - 16.0).abs() < f32::EPSILON);

        let (g, fork) = at(8.0);
        assert!((g.turn(g.pitch) - 8.0).abs() < f32::EPSILON);
        assert!(matches!(fork.segs[0], Seg::Cubic(_, _, end) if end == (g.x(1), 24.0)));
        assert_eq!(fork.segs.last(), Some(&Seg::Line((g.x(1), 32.0))), "then a vertical");
    }

    #[test]
    fn a_distant_merge_runs_then_turns() {
        // Lane 3 ends at a, three lanes from it: down, a quarter turn of
        // half the row, then a run along the middle to the node's edge.
        let rows = run(&[("w", &["a"]), ("x", &["p"]), ("y", &["q"]), ("z", &["a"]), ("a", &[])]);
        let a = rows[4];
        assert_eq!(a.merges_in, 0b1000);
        let g = Geometry { pitch: 16.0, row_h: 32.0, inset: 8.0, edge: 5.0 };
        let curve = strokes(&a, g).into_iter().find(|s| s.kind == Kind::Curve).unwrap();
        assert_eq!(curve.start, (g.x(3), 0.0));
        assert_eq!(curve.segs.len(), 2, "no vertical: the turn takes the whole half row");
        assert!(matches!(curve.segs[0], Seg::Cubic(_, _, end) if end == (g.x(3) - 16.0, 16.0)));
        assert_eq!(curve.segs[1], Seg::Line((g.x(0) + 5.0, 16.0)));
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
}
