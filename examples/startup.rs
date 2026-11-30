//! Startup and memory, headless (`scripts/startup.sh` runs it): opens the
//! repositories given as tabs, the first one shown, and prints how long
//! the window took to show the shown tab's newest commit, the resident
//! memory then, and the resident memory once every tab's reads are done
//! (`settle` seconds later).
//!
//!     cargo run --release --example startup -- <repository>... [--settle <seconds>]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

/// The newest commit's summary, as the history orders it.
fn newest(dir: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["log", "--branches", "--remotes", "--tags", "HEAD", "--topo-order", "-n", "1", "--format=%s"])
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// This process's resident memory, in MB (`ps`).
fn rss_mb() -> f64 {
    let out = Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok()).map_or(0.0, |kb| kb / 1024.0)
}

fn main() -> Result<(), String> {
    let mut repos = Vec::new();
    let mut settle = 5u64;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--settle" {
            settle = args.next().and_then(|s| s.parse().ok()).ok_or("--settle wants seconds")?;
        } else {
            repos.push(PathBuf::from(a));
        }
    }
    let first = repos.first().ok_or("give at least one repository")?;
    let summary = newest(first)?;
    for repo in &repos {
        githago::open_repository(repo);
    }
    let start = Instant::now();
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_until("the shown tab's newest commit", Duration::from_secs(60), |s| s.shows(&summary))?;
    let first_paint = start.elapsed();
    let rss_first = rss_mb();
    app.wait(Duration::from_secs(settle))?;
    let rss_settled = rss_mb();
    println!(
        "tabs={} first_history_ms={:.0} rss_at_first_mb={rss_first:.1} rss_settled_mb={rss_settled:.1}",
        repos.len(),
        first_paint.as_secs_f64() * 1000.0
    );
    Ok(())
}
