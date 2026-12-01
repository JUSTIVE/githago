//! githago's own reads never hold `.git/index.lock` (specs/IndexLock.tla),
//! headless: Stage a file, then Commit as soon as it can be pressed, while
//! Stage's own read runs, in a repository whose index is stale (every
//! file touched, its content the same): the commit lands, no "File
//! exists" in the error bar. And a terminal's `git add`, run over and
//! over while githago reads over and over, never fails on it.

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

/// 3000 committed files; `b.txt`
/// changed and staged, `c.txt` changed and not.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-index-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("many")).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for n in 0..3000 {
        std::fs::write(dir.join(format!("many/f{n:04}.txt")), format!("{n}\n").repeat(1000)).unwrap();
    }
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    std::fs::write(dir.join("c.txt"), "c\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    std::fs::write(dir.join("b.txt"), "b staged\n").unwrap();
    git(&dir, &["add", "b.txt"]);
    std::fs::write(dir.join("c.txt"), "c changed\n").unwrap();
    dir
}

/// Every file of `many/` touched, its content the same: the index's stat
/// data is stale, so refreshing it means hashing them all.
fn touch_all(dir: &Path) {
    let past = std::time::SystemTime::now() - Duration::from_secs(5);
    for n in 0..3000 {
        std::fs::File::options().write(true).open(dir.join(format!("many/f{n:04}.txt"))).unwrap().set_modified(past).unwrap();
    }
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn commit_right_after_stage_never_meets_our_lock() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;
    app.type_text("text:Commit summary", "Right after")?;
    touch_all(&dir);

    // One file: `git add c.txt` leaves the other entries stale, so a
    // refresh of the index (what a read must not do) would take a while.
    app.press("label:Stage c.txt")?;
    // Commit the moment it can be pressed: Stage's own read is running.
    let start = Instant::now();
    'press: loop {
        app.wait(Duration::from_millis(1))?;
        for label in ["Commit 1 file", "Commit 2 files"] {
            // The label can turn (1 file -> 2 files) between the look and
            // the press as Stage's read lands: then look again.
            if app.screen().enabled(label).unwrap_or(false) && app.press(label).is_ok() {
                break 'press;
            }
        }
        if start.elapsed() > WAIT {
            return Err("Commit never became enabled".into());
        }
    }
    let start = Instant::now();
    while git(&dir, &["log", "--format=%s"]).lines().next() != Some("Right after") {
        app.wait(Duration::from_millis(10))?;
        let screen = app.screen();
        assert!(!screen.shows("File exists"), "an operation met githago's own index.lock");
        assert!(!screen.matches("role:alert")?, "no error bar");
        if start.elapsed() > WAIT {
            return Err("the commit never landed".into());
        }
    }
    app.wait_for_within("Working tree clean", WAIT)?;
    assert!(!app.screen().matches("role:alert")?, "no error bar");
    assert_eq!(git(&dir, &["show", "--format=", "--name-only", "HEAD"]).lines().count(), 2, "b.txt and c.txt");

    // A terminal's `git add`, again and again, while githago reads the
    // repository again and again (Refresh): it never finds index.lock
    // taken by githago.
    let terminal = {
        let dir = dir.clone();
        std::thread::spawn(move || {
            let mut failed = Vec::new();
            for n in 0..100 {
                std::fs::write(dir.join("c.txt"), format!("terminal {n}\n")).unwrap();
                let out = Command::new("git").arg("-C").arg(&dir).args(["add", "c.txt"]).output().unwrap();
                if !out.status.success() {
                    failed.push(String::from_utf8_lossy(&out.stderr).into_owned());
                }
            }
            failed
        })
    };
    while !terminal.is_finished() {
        app.press("label:Refresh")?;
        app.wait(Duration::from_millis(2))?;
    }
    let failed = terminal.join().unwrap();
    assert!(failed.is_empty(), "{} of 100 terminal `git add` failed: {:?}", failed.len(), failed.first());
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
