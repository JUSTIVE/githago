//! `Store::refresh`, headless: two refreshes overlap, a commit lands
//! between their reads, and they finish in reverse order. The window must
//! end up showing the commit (specs/StoreRefresh.tla), and Refresh must say
//! "Refreshing" exactly while a load is in flight.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-refresh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), "one").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Before the race"]);
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn an_older_load_finishing_last_does_not_hide_a_commit() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Before the race", WAIT)?;
    app.wait_for_within("label:Refresh", WAIT)?;

    // Load A reads the repository before the commit, and is held.
    let a = githago::load_hold::hold_next();
    app.press("label:Refresh")?;
    a.wait_read(WAIT)?;
    app.wait_for_within("label:Refreshing", WAIT)?;

    // The commit lands; load B reads it and finishes while A is held.
    std::fs::write(dir.join("f.txt"), "two").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Landed between the reads"]);
    app.press("label:Refreshing")?;
    app.wait_for_within("Landed between the reads", WAIT)?;
    // A is still in flight.
    assert!(app.screen().matches("label:Refreshing")?, "a load is still in flight");

    // A finishes last, with its older read: it is dropped.
    a.release();
    app.wait_for_gone("label:Refreshing", WAIT)?;
    assert!(app.screen().matches("label:Refresh")?);
    assert!(app.screen().shows("Landed between the reads"), "the older load hid the commit");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
