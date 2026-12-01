//! A repository opened while a merge is stopped on a conflict (started in
//! a terminal) shows the banner from its first read (A11): the marker
//! files are read with the repository.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-reopen-merge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "base\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    git(&dir, &["switch", "--quiet", "-c", "feature/x"]);
    std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Theirs"]);
    git(&dir, &["switch", "--quiet", "main"]);
    std::fs::write(dir.join("a.txt"), "ours\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Ours"]);
    let merged = Command::new("git").arg("-C").arg(&dir).args(["merge", "--no-edit", "feature/x"]).output().unwrap();
    assert!(!merged.status.success(), "the merge stops on the conflict");
    dir
}

#[test]
fn reopen_mid_merge_shows_banner() -> Result<(), String> {
    let dir = repo();
    let snapshot = githago::git::Snapshot::load(&dir)?;
    assert_eq!(snapshot.operation.as_ref().map(|o| o.kind), Some(githago::operation::Kind::Merge));
    assert_eq!(snapshot.conflicted(), 1);
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Merging feature/x into main, 1 file conflicted", Duration::from_secs(8))?;
    assert!(app.screen().matches("label:/^Continue merge, resolve 1 file first/")?, "Continue waits for the conflict");
    assert!(app.screen().matches("label:Abort merge")?);
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
