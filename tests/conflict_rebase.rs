//! A rebase that stops on a conflict (A11), headless: started in a
//! terminal before the repository is opened, so its first read shows the
//! banner (`Rebasing main onto base`, Commit 1 of 2), with Skip commit;
//! Skip goes on to the second commit, which applies, and the rebase ends.
//! A second conflicting rebase, started in a terminal while the window is
//! open (the watcher shows it), is aborted: the branch is back at its old
//! tip.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn run(dir: &Path, args: &[&str]) -> bool {
    Command::new("git").arg("-C").arg(dir).args(args).env("GIT_EDITOR", "true").output().unwrap().status.success()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `base` changes a.txt; `main` has two commits: one changing a.txt
/// (which conflicts) and one adding b.txt (which doesn't).
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-conflict-rebase-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "start\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    git(&dir, &["switch", "--quiet", "-c", "base"]);
    std::fs::write(dir.join("a.txt"), "base\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Base"]);
    git(&dir, &["switch", "--quiet", "main"]);
    std::fs::write(dir.join("a.txt"), "mine\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Mine"]);
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Add b"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn rebase_conflict_skip_and_abort() -> Result<(), String> {
    let dir = repo();
    assert!(!run(&dir, &["rebase", "base"]), "the rebase stops");
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.on_dialog(|d| {
        let title = d.title.clone().unwrap_or_default();
        DialogAnswer::Press(if title.starts_with("Skip") { "Skip commit".into() } else { "Abort rebase".into() })
    });

    // Opened mid-rebase: the banner from the first read.
    app.wait_for_within("label:Rebasing main onto base, Commit 1 of 2 · 1 file conflicted", WAIT)?;
    app.press("label:/^Skip commit/")?;
    app.wait_for_gone("label:/^Rebasing main/", WAIT)?;
    let subjects = git(&dir, &["log", "--format=%s"]);
    assert_eq!(subjects.lines().collect::<Vec<_>>(), ["Add b", "Base", "First"], "Mine skipped, Add b applied");

    // Another conflicting rebase, started in a terminal: the watcher
    // shows it; Abort takes main back to its tip.
    git(&dir, &["switch", "--quiet", "-c", "other", "HEAD~2"]);
    std::fs::write(dir.join("a.txt"), "other\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Other"]);
    git(&dir, &["switch", "--quiet", "main"]);
    let tip = git(&dir, &["rev-parse", "HEAD"]);
    std::fs::write(dir.join("a.txt"), "again\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Again"]);
    let tip_again = git(&dir, &["rev-parse", "HEAD"]);
    assert_ne!(tip, tip_again);
    assert!(!run(&dir, &["rebase", "other"]), "the second rebase stops");
    app.wait_for_within("label:/^Rebasing main onto other/", WAIT)?;
    app.press("label:Abort rebase")?;
    app.wait_for_gone("label:/^Rebasing main/", WAIT)?;
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), tip_again, "back at its old tip");
    assert_eq!(git(&dir, &["symbolic-ref", "--short", "HEAD"]), "main");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
