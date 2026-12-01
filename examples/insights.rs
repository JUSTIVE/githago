//! The cost of the Insights page's pass (docs/design/insights.md): times
//! `stats::read` on a repository for each range and scope, `runs` times
//! each, and prints the median and what it counted.
//!
//!     cargo run --release --example insights -- <repository> [runs]

use std::path::PathBuf;
use std::time::Instant;

use githago::stats::{self, Range, Reach};

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().ok_or("give a repository")?);
    let runs: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(7);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs() as i64;
    for reach in Reach::ALL {
        for range in Range::ALL {
            let mut times = Vec::new();
            let mut counted = (0, 0, 0);
            for _ in 0..runs {
                let start = Instant::now();
                let s = stats::read(&dir, range, reach, now, &githago::git::Stop::default())?;
                times.push(start.elapsed().as_secs_f64() * 1000.0);
                counted = (s.commits, s.authors.len(), s.buckets.len());
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{:>14} {:>8}: median {:6.1} ms (min {:6.1}, max {:6.1}) · {} commits, {} authors, {} bars",
                reach.label(),
                range.label(),
                times[times.len() / 2],
                times[0],
                times[times.len() - 1],
                counted.0,
                counted.1,
                counted.2
            );
        }
    }
    Ok(())
}
