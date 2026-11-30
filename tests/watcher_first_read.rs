//! The watcher's first baseline (A2, specs/WatcherFirstRead.tla): a
//! refs-only change made in a terminal while the tab's first read runs
//! shows without Refresh. The first load signs before it reads, so the
//! change is not taken into the baseline without being in the view.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-firstread-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    dir
}

#[test]
fn a_branch_made_during_the_first_read_shows() -> Result<(), String> {
    let dir = repo();
    let held = githago::load_hold::hold_next();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    held.wait_read(Duration::from_secs(8))?;
    git(&dir, &["branch", "zz-from-terminal"]);
    held.release();
    app.wait_for_within("First", Duration::from_secs(8))?;
    // Many watcher checks and a status compare.
    app.wait(Duration::from_secs(4))?;
    let shows = app.screen().shows("zz-from-terminal");
    let watched = githago::probe::watcher_loads_of(&dir);
    assert!(shows, "the terminal's branch never showed (watcher loads: {watched})");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
