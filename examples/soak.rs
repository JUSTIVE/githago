//! Memory under use, headless: opens a repository and repeats what a user
//! does (moving the selection, opening diffs, Insights, hovering rows,
//! waiting while the watcher runs), printing the resident memory after
//! each phase, so growth shows which one leaks.
//!
//!     cargo run --release --example soak -- <repository> [rounds]

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn rss_mb() -> f64 {
    let out = Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok()).map_or(0.0, |kb| kb / 1024.0)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let repo = PathBuf::from(args.next().ok_or("give a repository")?);
    let rounds: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(3);
    let out = Command::new("git").arg("-C").arg(&repo).args(["log", "-n", "1", "--format=%s"]).output().map_err(|e| e.to_string())?;
    let newest = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    githago::open_repository(&repo);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_until("history", Duration::from_secs(60), |s| s.shows(&newest))?;
    println!("start                 {:7.1} MB", rss_mb());
    for round in 1..=rounds {
        app.press(&format!("text:{newest}"))?;
        for _ in 0..150 {
            app.press_key("down")?;
        }
        for _ in 0..150 {
            app.press_key("up")?;
        }
        println!("r{round} selection x300    {:7.1} MB", rss_mb());
        for _ in 0..40 {
            app.press_key("space")?;
            app.press_key("down")?;
        }
        println!("r{round} diff toggles x40  {:7.1} MB", rss_mb());
        for _ in 0..20 {
            app.press_key("mod+shift+i")?;
            app.wait(Duration::from_millis(150))?;
            app.press_key("escape")?;
        }
        println!("r{round} insights x20      {:7.1} MB", rss_mb());
        for _ in 0..30 {
            app.set_viewport(Size::new(Points(1200.0), Points(800.0)))?;
            app.set_viewport(Size::new(Points(1440.0), Points(900.0)))?;
        }
        println!("r{round} resize x60        {:7.1} MB", rss_mb());
        app.wait(Duration::from_secs(15))?;
        println!("r{round} idle 15 s         {:7.1} MB", rss_mb());
    }
    Ok(())
}
