//! Closing the dialog and the diff while their exits play, headless as
//! macOS, against a scratch repository: a confirmed dialog acts once and
//! stays gone; a diff asked for during the diff's exit stays open.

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

/// One commit of `a.txt` and `b.txt`, then both changed in the work tree.
fn scratch_repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-dismiss-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    std::fs::write(dir.join("b.txt"), "one\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Add the letter files"]);
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    std::fs::write(dir.join("b.txt"), "two\n").unwrap();
    dir
}

const WAIT: Duration = Duration::from_secs(5);
/// Longer than any exit.
const SETTLE: Duration = Duration::from_millis(600);

fn open_menu(app: &mut Headless, row: &str) -> Result<(), String> {
    app.right_click(row)?;
    for _ in 0..50 {
        if app.menu().is_some() {
            return Ok(());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err("no menu opened".into())
}

#[test]
fn exits_that_are_interrupted() -> Result<(), String> {
    let dir = scratch_repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (2)", WAIT)?;

    // Return twice in the name field: one branch, no error, no dialog.
    open_menu(&mut app, "text:Add the letter files >> nth=0")?;
    app.choose_menu_item("Create branch here…")?;
    app.wait_for_within("Create branch", WAIT)?;
    app.type_text("text:Branch name", "feature")?;
    app.press_key("return")?;
    app.press_key("return")?;
    app.wait_until("the branch", WAIT, |_| git(&dir, &["branch", "--list", "feature"]).contains("feature"))?;
    app.wait(SETTLE)?;
    assert!(!app.screen().shows("Create branch"), "the dialog came back");
    assert!(!app.screen().matches("label:/^Error: /")?, "a second create ran: {:?}", app.screen().texts());

    // Escape, then the same file again during the exit: it stays open.
    app.press("label:a.txt")?;
    app.wait_for_within("label:Back to history", WAIT)?;
    app.press_key("escape")?;
    app.press("label:a.txt")?;
    app.wait(SETTLE)?;
    assert!(app.screen().matches("label:Back to history")?, "the diff closed under the ask");

    // Escape, then another file during the exit: that one is open.
    app.press_key("escape")?;
    app.press("label:b.txt")?;
    app.wait(SETTLE)?;
    assert!(app.screen().matches("label:Back to history")?, "the diff closed under the ask");

    // And Escape alone still closes it.
    app.press_key("escape")?;
    app.wait_for_gone("label:Back to history", WAIT)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
