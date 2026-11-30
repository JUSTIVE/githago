//! ⌘Z under an open dialog: with the keyboard on the dialog's buttons
//! (not in its field), Undo does not move HEAD under it; once the dialog
//! is gone, it does. Headless as macOS, so the keys go through the menu bar.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn scratch_repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-dialog-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for n in ["one", "two"] {
        std::fs::write(dir.join(format!("{n}.txt")), n).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("Commit {n}")]);
    }
    dir
}

const WAIT: Duration = Duration::from_secs(5);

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
fn undo_waits_for_an_open_dialog() -> Result<(), String> {
    let dir = scratch_repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Commit two", WAIT)?;
    app.on_dialog(|d| DialogAnswer::Press(d.buttons.iter().find(|b| b.text != "Cancel").map(|b| b.text.clone()).unwrap_or_default()));

    // A step to undo: a soft reset to the first commit.
    let first = git(&dir, &["rev-parse", "HEAD~1"]);
    open_menu(&mut app, "text:Commit one >> nth=0")?;
    app.choose_menu_item("Reset main to this commit > Soft – keep all changes")?;
    app.wait_until("the reset", WAIT, |_| git(&dir, &["rev-parse", "HEAD"]) == first)?;
    app.wait_for_within(r"label:/^Undo soft reset to [0-9a-f]{7}$/", WAIT)?;

    // A dialog, the keyboard moved off its field onto its buttons.
    open_menu(&mut app, "text:Commit one >> nth=0")?;
    app.choose_menu_item("Create branch here…")?;
    app.wait_for_within("Create branch", WAIT)?;
    app.press_key("tab")?;
    app.press_key("mod+z")?;
    app.wait(Duration::from_millis(500))?;
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), first, "HEAD stays while the dialog is open");
    assert!(app.screen().shows("Create branch"), "the dialog is still open");

    // Once it is gone, ⌘Z undoes.
    app.press("Cancel")?;
    app.wait_for_gone("Create branch", WAIT)?;
    app.press_key("mod+z")?;
    app.wait_until("the undo", WAIT, |_| git(&dir, &["rev-parse", "HEAD"]) != first)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
