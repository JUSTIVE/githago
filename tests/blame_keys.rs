//! Blame by keyboard, headless (docs/design/finding-things.md, section 6).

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

/// old.txt: "one", "two"; renamed to new.txt in "three"; changed in "four".
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-blame-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("old.txt"), "a\nb\nc\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("old.txt"), "a\nb\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "two"]);
    git(&dir, &["mv", "old.txt", "new.txt"]);
    git(&dir, &["commit", "--quiet", "-m", "three"]);
    std::fs::write(dir.join("new.txt"), "a\nB\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "four"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

/// The blame by keyboard: its list is the Tab stop after FILE HISTORY's
/// column and the diff header's buttons, before the Commit pane; the keyboard lands on the selected commit's run, ↓ moves to the
/// next run and ↩ selects its commit in the history.
#[test]
fn blame_runs_by_keyboard() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:/^four, Test, /", WAIT)?;
    app.press("label:/^four, Test, /")?;
    app.wait_for_within("label:new.txt", WAIT)?;
    app.right_click("label:new.txt")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("Blame")?;
    let two = git(&dir, &["rev-parse", "--short=7", "HEAD~2"]).trim().to_owned();
    app.wait_for_within(&format!("label:/^Line 3, commit {two}, Test, /"), WAIT)?;
    app.wait(Duration::from_millis(100))?;

    // FILE HISTORY's list (the column left of the blame) takes the
    // keyboard (its selected row pressed), then Shift-Tab on round past
    // the dock's five buttons (docs/design/dock.md) and the Commit pane's
    // to the blame list: the first Shift-Tab after the press leaves the
    // keyboard where the press put it. The sidebar's resize edge is one more
    // stop on the way, after the sidebar's sections.
    app.press("label:/^four, Test, /")?;
    for _ in 0..11 {
        app.press_key("shift+tab")?;
        app.wait(Duration::from_millis(50))?;
    }
    // The keyboard lands on four's run (line 2); ↓ to two's (line 3).
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_until("two selected", WAIT, |s| s.accessibility_state("label:/^two, Test, /").is_ok_and(|a| a.selected))?;
    assert!(!app.screen().matches("label:/^History of new.txt/")?);

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
