//! Blame read before, shown again, headless (docs/design/finding-things.md,
//! A16): a blame from the view's cache replaces the one shown with no
//! loading between, and its lines are the ones shown.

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
    let dir = std::env::temp_dir().join(format!("githago-blame-cache-{}", std::process::id()));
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

/// The blame of new.txt at "four", then of old.txt at "two", then "four"
/// again, from the cache: four's lines show, not two's.
#[test]
fn a_cached_blame_shows_its_own_lines() -> Result<(), String> {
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

    let one = git(&dir, &["rev-parse", "--short=7", "HEAD~3"]).trim().to_owned();
    let two = git(&dir, &["rev-parse", "--short=7", "HEAD~2"]).trim().to_owned();
    let four = git(&dir, &["rev-parse", "--short=7", "HEAD"]).trim().to_owned();
    app.wait_for_within(&format!("label:Blame of new.txt at {four}"), WAIT)?;
    app.wait_for_within(&format!("label:/^Line 2, commit {four}, /"), WAIT)?;

    // "two": old.txt there, line 2 from "one" (read, so cached).
    app.press(&format!("label:/^two, Test, .*, commit {two}/"))?;
    app.wait_for_within(&format!("label:Blame of new.txt at {two}"), WAIT)?;
    app.wait_for_within(&format!("label:/^Line 2, commit {one}, /"), WAIT)?;

    // "four" again, from the cache: its lines, not two's.
    app.press(&format!("label:/^four, Test, .*, commit {four}/"))?;
    app.wait_for_within(&format!("label:Blame of new.txt at {four}"), WAIT)?;
    app.wait_for_within(&format!("label:/^Line 2, commit {four}, /"), WAIT)?;
    assert!(!app.screen().matches(&format!("label:/^Line 2, commit {one}, /"))?, "two's lines went");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
