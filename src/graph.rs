//! Lanes of the commit graph: which column each commit sits in, and which
//! lines pass through, end or start at its row. Drawn orthogonally: a
//! vertical segment per lane above and below the row's middle, and one
//! horizontal segment joining the commit to the lanes it merges or forks.

/// The most lanes drawn; a lane past it is folded into the last.
pub const MAX_LANES: usize = 32;

/// One row of the graph. Each field is a bitmask of lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Row {
    /// The commit's lane.
    pub lane: u8,
    /// Lanes with a line from the top edge to the middle.
    pub top: u32,
    /// Lanes with a line from the middle to the bottom edge.
    pub bottom: u32,
    /// Lanes joined to `lane` by a horizontal line at the middle.
    pub links: u32,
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
        let mut links = 0u32;
        // Other lanes that waited for this commit end here, merging in.
        for &i in waiting.iter().skip(1) {
            lanes[i] = None;
            links |= bit(i);
        }
        let mut parents = parents.iter().map(String::as_str);
        lanes[lane] = parents.next();
        for parent in parents {
            let target = match lanes.iter().position(|l| *l == Some(parent)) {
                Some(i) => i,
                None => {
                    let i = free_slot(&mut lanes);
                    lanes[i] = Some(parent);
                    i
                }
            };
            links |= bit(target);
        }
        while lanes.last() == Some(&None) {
            lanes.pop();
        }
        let bottom = mask(&lanes);
        rows.push(Row { lane: lane.min(MAX_LANES - 1) as u8, top, bottom, links: links & !bit(lane) });
    }
    rows
}

fn free_slot<'a>(lanes: &mut Vec<Option<&'a str>>) -> usize {
    match lanes.iter().position(Option::is_none) {
        Some(i) => i,
        None => {
            lanes.push(None);
            lanes.len() - 1
        }
    }
}

fn bit(i: usize) -> u32 {
    1 << i.min(MAX_LANES - 1)
}

fn mask(lanes: &[Option<&str>]) -> u32 {
    lanes.iter().enumerate().filter(|(_, l)| l.is_some()).fold(0, |m, (i, _)| m | bit(i))
}

/// How many lanes the widest row uses.
pub fn width(rows: &[Row]) -> usize {
    rows.iter().map(|r| 32 - (r.top | r.bottom | r.links | bit(r.lane as usize)).leading_zeros() as usize).max().unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(list: &[(&str, &[&str])]) -> Vec<Row> {
        let owned: Vec<(String, Vec<String>)> =
            list.iter().map(|(id, p)| ((*id).to_owned(), p.iter().map(|s| (*s).to_owned()).collect())).collect();
        layout(owned.iter().map(|(id, p)| (id.as_str(), p.as_slice())))
    }

    #[test]
    fn a_straight_line_is_one_lane() {
        let rows = run(&[("c", &["b"]), ("b", &["a"]), ("a", &[])]);
        assert!(rows.iter().all(|r| r.lane == 0 && r.links == 0));
        assert_eq!(rows[0].top, 0);
        assert_eq!(rows[1].top, 1);
        assert_eq!(rows[2].bottom, 0);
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
}
