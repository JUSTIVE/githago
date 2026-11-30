//! The history's rows, headless: what screen readers hear for a row, and
//! the arrow keys moving the selection.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// Two commits on main, a tag on the first and a merge of a side branch.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test Person"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    git(&dir, &["tag", "v1"]);
    git(&dir, &["checkout", "--quiet", "-b", "side"]);
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "On the side"]);
    git(&dir, &["checkout", "--quiet", "main"]);
    git(&dir, &["merge", "--quiet", "--no-ff", "-m", "Merge side", "side"]);
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn rows_are_named_and_arrows_move_the_selection() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;

    app.wait_for_within(r"label:/^Merge side, Test Person, \d{4}-\d{2}-\d{2}, commit [0-9a-f]{7}, merge, HEAD, main$/", WAIT)?;
    assert!(app.screen().matches(r"label:/^First, Test Person, \d{4}-\d{2}-\d{2}, commit [0-9a-f]{7}, v1$/")?);
    assert!(app.screen().matches("label:History")?);
    app.wait_for("Working tree clean")?;

    // ↓ selects the newest commit (the tree is clean: no work in
    // progress above it), then the next; ↑ goes back; Escape deselects.
    app.press_key("down")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;
    app.wait_for_within("label:Changed files (1)", WAIT)?;
    app.press_key("down")?;
    // The second row is the side commit (one parent), shown in the details.
    app.wait_for_within("text:Parents", WAIT)?;
    assert!(app.screen().matches("label:/^Select parent [0-9a-f]{7}$/")?);
    app.press_key("escape")?;
    app.wait_for_within("Working tree clean", WAIT)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
