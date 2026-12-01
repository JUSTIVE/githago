//! File history while the work in progress is committed outside githago,
//! headless (docs/design/finding-things.md, section 5;
//! specs/FileViewRefresh.tla).


use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// old.txt: "one", "two"; renamed to new.txt in "three"; changed in "four".
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-file-history-commit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("old.txt"), "a\nb\nc\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("old.txt"), "a\nb\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "two"]);
    git(&dir, &["mv", "old.txt", "new.txt"]);
    git(&dir, &["commit", "--quiet", "-m", "three"]);
    std::fs::write(dir.join("new.txt"), "a\nB\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "four"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

/// The work in progress selected in FILE HISTORY, then committed in a
/// terminal: once the watcher has read it, the new commit is listed and
/// selected, with its diff of the file (not the commit before it).
#[test]
fn a_commit_made_outside_is_listed_and_selected() -> Result<(), String> {
    let dir = repo();
    std::fs::write(dir.join("new.txt"), "a\nB\nC\nd\n").unwrap();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:/^four, Test, /", WAIT)?;
    app.press("label:/^four, Test, /")?;
    app.wait_for_within("label:new.txt", WAIT)?;
    app.right_click("label:new.txt")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("File History")?;
    app.wait_for_within("label:History of new.txt, 4 commits", WAIT)?;
    app.wait_until("the work in progress selected", WAIT, |s| {
        s.accessibility_state("label:Work in progress, not committed yet").is_ok_and(|a| a.selected)
    })?;

    // Committed in a terminal: the watcher sees it.
    git(&dir, &["commit", "--quiet", "-am", "five"]);
    let five = git(&dir, &["rev-parse", "--short=7", "HEAD"]).trim().to_owned();
    app.wait_for_within("label:History of new.txt, 5 commits", WAIT)?;
    app.wait_until("the new commit selected", WAIT, |s| {
        s.accessibility_state("label:/^five, Test, .*, commit [0-9a-f]{7}$/").is_ok_and(|a| a.selected)
    })?;
    assert!(!app.screen().matches("label:Work in progress, not committed yet")?, "the work in progress row went");
    app.wait_for_within(&format!("text:Commit {five}"), WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
