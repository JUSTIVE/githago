//! Other worktrees' uncommitted work in the history
//! (docs/design/worktree-wip.md), headless: a worktree with changes is a
//! row above the commit it is on, with an Open worktree button; a clean one
//! has none; ↑ ↓ pass the row over; the setting takes every row away.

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

fn repo() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-wt-rows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("main-repo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for (i, name) in ["First", "Second", "Third"].iter().enumerate() {
        std::fs::write(dir.join("a.txt"), format!("{i}\n")).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", name]);
    }
    git(&dir, &["tag", "v1", "HEAD~2"]);
    let dirty = base.join("wt-dirty");
    let clean = base.join("wt-clean");
    git(&dir, &["worktree", "add", "--quiet", "-b", "dirty", dirty.to_str().unwrap(), "HEAD~1"]);
    git(&dir, &["worktree", "add", "--quiet", "-b", "clean", clean.to_str().unwrap(), "HEAD~1"]);
    std::fs::write(dirty.join("a.txt"), "edited\n").unwrap();
    std::fs::write(dirty.join("new.txt"), "new\n").unwrap();
    (dir, dirty)
}

const WAIT: Duration = Duration::from_secs(10);
const ROW: &str = r"label:/^Work in progress in worktree wt-dirty, 2 changed files, on [0-9a-f]{7}, branch dirty$/";

#[test]
fn a_dirty_worktree_is_a_row_above_its_commit() -> Result<(), String> {
    let (dir, _dirty) = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Third", WAIT)?;
    app.wait_for_within(ROW, WAIT)?;
    assert!(app.screen().matches("label:Open worktree wt-dirty")?, "the row's button");
    assert!(!app.screen().matches("label:/^Work in progress in worktree wt-clean/")?, "a clean worktree has no row");
    assert!(!app.screen().matches("label:/^Work in progress in worktree main-repo/")?, "the current worktree has none");

    // A worktree's chip is outlined, not filled, so it does not read as a
    // tag's; a tag's keeps its fill (0.1.54).
    let fill = |app: &Headless, id: &str| app.screen().view_style(&format!("id:{id} >> nth=0")).ok().flatten().map(|s| s.background_color);
    app.wait_for_within("id:chip-v1", WAIT)?;
    assert_eq!(fill(&app, "chip-wt-dirty"), Some(None), "a worktree chip has no fill at rest");
    assert!(matches!(fill(&app, "chip-v1"), Some(Some(_))), "a tag chip keeps its fill");

    // The row cannot be selected; the keys pass it over.
    app.press(ROW)?;
    app.wait(Duration::from_millis(200))?;
    assert!(!app.screen().accessibility_state(ROW).is_ok_and(|a| a.selected));
    Ok(())
}
