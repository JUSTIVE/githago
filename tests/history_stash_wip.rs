//! One selected row (docs/design/stash-graph.md): a stash row pressed with
//! changes in the work tree leaves the work-in-progress row unselected.
//! (Its own file: a headless app opens one repository per process.)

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

/// `git`, committing at `date`.
fn git_at(dir: &Path, args: &[&str], date: &str) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_COMMITTER_DATE", date).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-stash-wip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    std::fs::write(dir.join("a.txt"), "stashed\n").unwrap();
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();
    // Newer than every commit made after it, whatever second they land in.
    git_at(&dir, &["stash", "push", "--quiet", "--include-untracked", "-m", "try the cache"], "3786926167 +0000");
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Second"]);
    dir
}

const WAIT: Duration = Duration::from_secs(8);
const STASH_ROW: &str = r"label:/^Stash stash@\{0\}, try the cache, on main, /";

/// Pressing a stash row leaves the work-in-progress row unselected, even
/// with changes in the work tree, and the stash row shows.
#[test]
fn a_stash_row_is_the_only_selected_row() -> Result<(), String> {
    let dir = repo();
    std::fs::write(dir.join("a.txt"), "edited\n").unwrap();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    let wip = "label:/^Work in progress/";
    app.wait_for_within(STASH_ROW, WAIT)?;
    app.wait_for_within(wip, WAIT)?;
    app.press(STASH_ROW)?;
    app.wait_until("the stash row is selected", WAIT, |s| s.accessibility_state(STASH_ROW).is_ok_and(|a| a.selected))?;
    assert!(!app.screen().accessibility_state(wip)?.selected, "the work in progress is not also selected");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
