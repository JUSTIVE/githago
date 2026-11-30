//! The history's selection is keyed by commit id (store.rs `selected`,
//! specs/SelectionById.tla): a refresh that adds rows above it leaves the
//! selection and the details on the same commit, and one that removes the
//! commit clears it.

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
    let dir = std::env::temp_dir().join(format!("githago-selection-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for n in ["First", "Second"] {
        std::fs::write(dir.join(format!("{n}.txt")), n).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", n]);
    }
    dir
}

const WAIT: Duration = Duration::from_secs(5);

/// How many times `text` is on screen.
fn count(app: &Headless, text: &str) -> usize {
    app.screen().texts().iter().filter(|t| **t == text).count()
}

#[test]
fn the_selection_follows_its_commit_across_refreshes() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Second", WAIT)?;
    let first = git(&dir, &["rev-parse", "--short=7", "HEAD~1"]).trim().to_owned();

    // Select the older commit: its id shows in its row and in the details.
    app.press(r"label:/^First, Test, /")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;
    assert_eq!(count(&app, &first), 2, "the row and the details");

    // A commit made outside githago, then a refresh: one more row above.
    std::fs::write(dir.join("Third.txt"), "Third").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Third"]);
    app.press("label:Refresh")?;
    app.wait_for_within("Third", WAIT)?;
    app.wait_for_gone("label:Refreshing", WAIT)?;
    let third = git(&dir, &["rev-parse", "--short=7", "HEAD"]).trim().to_owned();
    // The details still show the first commit, and its row is the one selected.
    assert_eq!(count(&app, &first), 2, "the details moved off the selected commit");
    assert_eq!(count(&app, &third), 1, "the details moved to the new row");
    assert!(app.screen().matches(r"label:/^First, Test, /")?);

    // The selected commit goes (a reset from outside): the selection clears.
    git(&dir, &["reset", "--quiet", "--hard", "HEAD~2"]);
    git(&dir, &["commit", "--quiet", "--amend", "-m", "First, rewritten"]);
    app.press("label:Refresh")?;
    app.wait_for_within("First, rewritten", WAIT)?;
    app.wait_for_within("Working tree clean", WAIT)?;
    assert!(!app.screen().matches("label:Copy commit sha")?, "no commit is selected");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
