//! The changes panel's flows, headless, against a scratch repository.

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

fn scratch_repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn stage_unstage_commit_and_amend() -> Result<(), String> {
    let dir = scratch_repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;

    app.wait_for_within("label:Unstaged files (2)", WAIT)?;

    // Everything, both ways.
    app.press("Stage all")?;
    app.wait_for_within("label:Staged files (2)", WAIT)?;
    app.press("Unstage all")?;
    app.wait_for_within("label:Unstaged files (2)", WAIT)?;

    // One file.
    app.press("label:Stage a.txt")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.wait_for("label:Unstaged files (1)")?;

    // Commit it.
    assert!(!app.screen().enabled("Write a summary to commit")?, "no summary yet");
    app.type_text("text:Commit summary", "First commit")?;
    app.press("Commit 1 file")?;
    app.wait_for_within("label:Staged files (0)", WAIT)?;
    app.wait_for_within("First commit", WAIT)?;
    assert_eq!(git(&dir, &["log", "--format=%s"]).trim(), "First commit");

    // Amend it with the other file: the composer takes the last message.
    app.press("Stage all")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.press("label:Amend previous commit")?;
    app.wait_for_within("Amend last commit", WAIT)?;
    app.wait_for_within("text:First commit >> nth=1", WAIT)?;
    app.clear("text:First commit >> nth=1")?;
    app.type_text("text:Commit summary", "First commit, amended")?;
    app.press("Amend last commit")?;
    app.wait_for_within("First commit, amended", WAIT)?;
    app.wait_for_within("Working tree clean", WAIT)?;
    assert_eq!(git(&dir, &["log", "--format=%s"]).trim(), "First commit, amended");
    assert_eq!(git(&dir, &["show", "--name-only", "--format="]).split_whitespace().count(), 2);

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
