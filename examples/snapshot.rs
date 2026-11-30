//! The cost of one refresh (`scripts/startup.sh` prints it too): times
//! `Snapshot::load` on a repository `runs` times and prints the median,
//! the range and how many commits it read.
//!
//!     cargo run --release --example snapshot -- <repository> [runs]

use std::path::PathBuf;
use std::time::Instant;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().ok_or("give a repository")?);
    let runs: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(15);
    let mut times = Vec::new();
    let mut commits = 0;
    for _ in 0..runs {
        let start = Instant::now();
        let snapshot = githago::git::Snapshot::load(&dir)?;
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        commits = snapshot.commits.len();
    }
    times.sort_by(f64::total_cmp);
    println!(
        "snapshot_median_ms={:.0} min_ms={:.0} max_ms={:.0} runs={runs} commits={commits}",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1]
    );
    Ok(())
}
