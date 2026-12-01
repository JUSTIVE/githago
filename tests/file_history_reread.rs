//! File history when git fails to read it again, headless
//! (docs/design/finding-things.md, section 5; specs/FileViewReread.tla).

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
    let dir = std::env::temp_dir().join(format!("githago-file-history-reread-{}", std::process::id()));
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

/// The work in progress selected in FILE HISTORY, committed in a terminal,
/// and git failing to read the list again: the list shown stays with a
/// row selected (not nothing), git's line and Try again show, and Try again
/// lists the new commit.
#[test]
fn a_failed_reread_keeps_the_list_with_a_row_selected() -> Result<(), String> {
    let dir = repo();
    std::fs::write(dir.join("new.txt"), "a\nB\nC\nd\n").unwrap();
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
    app.choose_menu_item("File History")?;
    app.wait_for_within("label:History of new.txt, 4 commits", WAIT)?;
    app.wait_until("the work in progress selected", WAIT, |s| {
        s.accessibility_state("label:Work in progress, not committed yet").is_ok_and(|a| a.selected)
    })?;

    // The next read of the list fails; the work in progress is committed
    // in a terminal, so the watcher's read goes and asks for it again.
    githago::fault::fail_file_history(&dir, 0, 1);
    git(&dir, &["commit", "--quiet", "-am", "five"]);
    app.wait_for_within("text:fatal: a test failed this read", WAIT)?;
    app.wait_for_within("text:Try again", WAIT)?;
    app.wait_until("the first row selected", WAIT, |s| {
        s.accessibility_state("label:/^four, Test, .*, commit [0-9a-f]{7}$/").is_ok_and(|a| a.selected)
    })?;
    assert!(app.screen().matches("label:History of new.txt, 4 commits")?, "the list shown stays");
    assert!(!app.screen().matches("label:Work in progress, not committed yet")?, "the work in progress row went");

    // Try again: the commit made is listed, the note gone.
    app.press("text:Try again")?;
    app.wait_for_within("label:History of new.txt, 5 commits", WAIT)?;
    app.wait_for_gone("text:fatal: a test failed this read", WAIT)?;
    assert!(app.screen().matches("label:/^five, Test, .*, commit [0-9a-f]{7}$/")?);

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
