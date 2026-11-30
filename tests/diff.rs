//! The diff viewer and commit details, headless, against a scratch repository.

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

/// One commit of `a.txt`, then `a.txt` changed in the work tree.
fn scratch_repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-diff-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Add the letter file", "-m", "With a body."]);
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn diffs_of_the_work_tree_and_of_a_commit() -> Result<(), String> {
    let dir = scratch_repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;

    // A work-tree file opens its diff over the history.
    app.press("label:a.txt")?;
    app.wait_for_within("Unstaged changes", WAIT)?;
    app.wait_for_gone("Loading…", WAIT)?;
    assert!(!app.screen().shows("No changes"));

    // Staging it from the diff follows the file to the index.
    app.press("Stage file")?;
    app.wait_for_within("Staged changes", WAIT)?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]).trim(), "a.txt");

    // Escape goes back to the history.
    app.press_key("escape")?;
    app.wait_for_gone("Staged changes", WAIT)?;

    // A commit shows its details, and a file of it its diff.
    app.press("Add the letter file")?;
    app.wait_for_within("label:Changed files (1)", WAIT)?;
    app.wait_for("With a body.")?;
    app.press("label:a.txt")?;
    app.wait_for_within("text:/^Commit [0-9a-f]{7}$/", WAIT)?;
    app.wait_for_gone("Loading…", WAIT)?;
    assert!(!app.screen().shows("No changes"));

    // Back to the work in progress.
    app.press("label:Back to work in progress")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
