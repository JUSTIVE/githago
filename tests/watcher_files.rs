//! The watcher and the work tree's files (A2), headless: saving a file
//! that is already Modified again (no status changes) shows in its open
//! diff without Refresh; files touched with their content unchanged (a
//! stale index, which makes every status hash them) are repaired once by
//! the idle watcher, not on every check.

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

const FILES: usize = 4000;

/// `a.txt` and many other files committed; `a.txt` then changed.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-watcher-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("many")).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    for n in 0..FILES {
        std::fs::write(dir.join(format!("many/f{n:04}.txt")), "x".repeat(4096)).unwrap();
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn the_open_diff_follows_the_file_and_a_stale_index_is_repaired_once() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;
    app.press("label:a.txt")?;
    app.wait_for_within("Unstaged changes", WAIT)?;
    app.wait_for_within("two", WAIT)?;

    // Saved again in an editor: still Modified, no status line changes.
    std::fs::write(dir.join("a.txt"), "three, saved again\n").unwrap();
    app.wait_for_within("three, saved again", WAIT)?;
    assert!(!app.screen().matches("label:Refreshing")?, "no Refresh pressed");

    // Every other file touched, its content the same.
    app.wait(Duration::from_secs(1))?;
    let past = std::time::SystemTime::now() - Duration::from_secs(30);
    for n in 0..FILES {
        std::fs::File::options().write(true).open(dir.join(format!("many/f{n:04}.txt"))).unwrap().set_modified(past).unwrap();
    }
    let stale = || git(&dir, &["diff-files", "--name-only"]).lines().count();
    assert!(stale() > 1);
    // On the real clock: the repair runs on a thread of its own.
    let start = Instant::now();
    while stale() != 1 {
        app.wait(Duration::from_millis(50))?;
        if start.elapsed() > WAIT {
            return Err(format!("the index was never repaired: {} stale", stale()));
        }
    }
    assert_eq!(githago::probe::repairs_of(&dir), 1);
    // Checks go on; nothing is stale now, so no repair runs again.
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        app.wait(Duration::from_millis(50))?;
    }
    assert_eq!(githago::probe::repairs_of(&dir), 1, "one repair, not one per check");
    assert!(app.screen().shows("three, saved again"));

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
