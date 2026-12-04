//! Stashes in the history (docs/design/stash-graph.md), headless: each
//! stash on the list is a row of its own, off its base; a press selects it
//! (the stash pane on the right, the history staying); its menu offers Pop,
//! Apply and Drop…; the keys walk through stash and commit rows alike; a
//! stash made in a terminal comes in through the watcher and its drop
//! takes the row away.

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
    let dir = std::env::temp_dir().join(format!("githago-stash-rows-{}", std::process::id()));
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

#[test]
fn a_stash_is_a_row_of_the_history() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within(STASH_ROW, WAIT)?;
    let base = git(&dir, &["rev-parse", "--short=7", "main~1"]);
    assert!(app.screen().matches(&format!(r"label:/^Stash stash@\{{0\}}, try the cache, on main, [0-9-]+, made on {}$/", base.trim()))?);
    // One row for the stash: its index and untracked commits are not rows.
    assert!(!app.screen().matches("label:/^index on main/")?);
    assert!(!app.screen().matches("label:/^untracked files on main/")?);

    // A press: the stash pane on the right, the history still there, the
    // row selected.
    app.press(STASH_ROW)?;
    app.wait_for_within("label:Changed files (2)", WAIT)?;
    app.wait_until("the row is selected", WAIT, |s| s.accessibility_state(STASH_ROW).is_ok_and(|a| a.selected))?;
    assert!(app.screen().shows("Second"), "the history stays");

    // ↑ ↓ walk through stash and commit rows alike.
    app.press_key("down")?;
    app.wait_until("Second is selected", WAIT, |s| s.accessibility_state("label:/^Second, Test, /").is_ok_and(|a| a.selected))?;
    app.press_key("up")?;
    app.wait_until("the stash is selected again", WAIT, |s| s.accessibility_state(STASH_ROW).is_ok_and(|a| a.selected))?;

    // ↩ on the row moves into the stash pane's files: ↩ again opens the
    // focused file's diff (it would do nothing from the history's row).
    app.press_key("enter")?;
    app.wait(Duration::from_millis(200))?;
    app.press_key("enter")?;
    app.wait_for_within("label:Back to history", WAIT)?;
    app.press("label:Back to history")?;
    app.wait_for_gone("label:Back to history", WAIT)?;

    // Its menu: Pop, Apply, Drop….
    app.right_click(STASH_ROW)?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    let items: Vec<String> = app.menu().ok_or("the row opens its menu")?.into_iter().map(|e| e.label).collect();
    assert_eq!(items.iter().filter(|l| !l.is_empty()).cloned().collect::<Vec<_>>(), ["Pop", "Apply", "Drop…"]);
    app.close_menu()?;

    // Dropped in a terminal: the watcher takes the row away.
    git(&dir, &["stash", "drop", "--quiet"]);
    app.wait_until("the row is gone", WAIT, |s| !s.matches(STASH_ROW).unwrap_or(true))?;

    // Stashed in a terminal: the row comes in.
    std::fs::write(dir.join("a.txt"), "again\n").unwrap();
    git(&dir, &["stash", "push", "--quiet", "-m", "second try"]);
    app.wait_for_within(r"label:/^Stash stash@\{0\}, second try, on main, /", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
