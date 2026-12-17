//! ⌘↩ commits from the composer: with the caret in the summary or in the
//! description, as it does elsewhere in the window.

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
    let dir = std::env::temp_dir().join(format!("githago-commit-key-{}", std::process::id()));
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
fn command_return_commits_from_the_summary_and_the_description() -> Result<(), String> {
    let dir = scratch_repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (2)", WAIT)?;

    // The caret in the summary.
    app.press("label:Stage a.txt")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.type_text("text:Commit summary", "From the summary")?;
    app.press_key("mod+enter")?;
    app.wait_for_within("label:Staged files (0)", WAIT)?;
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), "From the summary");

    // The caret in the description, after a line of its own.
    app.press("label:Stage b.txt")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.type_text("text:Commit summary", "From the description")?;
    app.type_text("text:Description", "Why it changed")?;
    app.press_key("mod+enter")?;
    app.wait_for_within("Working tree clean", WAIT)?;
    assert_eq!(git(&dir, &["log", "-1", "--format=%s%n%b"]).trim(), "From the description\nWhy it changed");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
