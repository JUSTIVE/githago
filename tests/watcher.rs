//! The file-system watcher (A2), headless: a `git commit` made in a
//! terminal shows in the history without Refresh, and without the Refresh
//! glyph turning; a burst of 500 file writes is read once.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-watcher-{}", std::process::id()));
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

const WAIT: Duration = Duration::from_secs(8);

#[test]
fn the_window_follows_the_disk() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First", WAIT)?;
    app.wait_for_within("label:Refresh", WAIT)?;
    // Settled: nothing changed, so the watcher read nothing.
    app.wait(Duration::from_millis(800))?;
    assert_eq!(githago::probe::watcher_loads_of(&dir), 0, "no change, no read");

    // A commit in a terminal: no Refresh pressed, and the glyph stays still.
    std::fs::write(dir.join("a.txt"), "from the terminal\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "From the terminal"]);
    let start = Instant::now();
    let mut turned = false;
    loop {
        app.wait(Duration::from_millis(25))?;
        let screen = app.screen();
        turned |= screen.matches("label:Refreshing")?;
        if screen.shows("From the terminal") {
            break;
        }
        if start.elapsed() > WAIT {
            return Err("the terminal's commit never showed".into());
        }
    }
    assert!(!turned, "a watcher read does not turn the Refresh glyph");
    assert!(githago::probe::watcher_loads_of(&dir) >= 1);

    // A burst of 500 new files: one read once it is quiet.
    app.wait(Duration::from_secs(1))?;
    let before = githago::probe::watcher_loads_of(&dir);
    for n in 0..500 {
        std::fs::write(dir.join(format!("new-{n:03}.txt")), "new\n").unwrap();
    }
    app.wait_for_within("label:Unstaged files (500)", WAIT)?;
    // Past the next status check: nothing more to read.
    app.wait(Duration::from_secs(3))?;
    assert_eq!(githago::probe::watcher_loads_of(&dir) - before, 1, "one read for the burst");

    // A stash in the terminal: its row just appears.
    git(&dir, &["stash", "push", "--quiet", "--include-untracked", "-m", "from the terminal"]);
    app.wait_for_within("Working tree clean", WAIT)?;
    app.wait_until("the stash counted", WAIT, |screen| {
        let texts = screen.texts();
        texts.iter().position(|t| *t == "STASHES").and_then(|i| texts.get(i + 1)).is_some_and(|n| *n == "1")
    })?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
