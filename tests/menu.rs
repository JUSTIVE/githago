//! The history's context menu, headless as macOS (so the native menu is
//! shown and can be chosen from), against a scratch repository.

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

fn scratch_repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-menu-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for n in ["one", "two", "three"] {
        std::fs::write(dir.join(format!("{n}.txt")), n).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("Commit {n}")]);
    }
    dir
}

fn subjects(dir: &Path) -> Vec<String> {
    git(dir, &["log", "--format=%s"]).lines().map(str::to_owned).collect()
}

const WAIT: Duration = Duration::from_secs(5);

/// Waits until the menu is open, and lists its entries.
fn open_menu(app: &mut Headless, row: &str) -> Result<Vec<(String, bool)>, String> {
    app.right_click(row)?;
    app.wait_until("the context menu", WAIT, |_| true)?;
    for _ in 0..50 {
        if let Some(menu) = app.menu() {
            return Ok(menu.into_iter().map(|e| (e.label, e.disabled)).collect());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err("no menu opened".into())
}

#[test]
fn context_menu_actions() -> Result<(), String> {
    let dir = scratch_repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Commit three", WAIT)?;
    let head = git(&dir, &["rev-parse", "HEAD"]).trim().to_owned();

    // The newest commit: everything but moving it up.
    let menu = open_menu(&mut app, "text:Commit three >> nth=0")?;
    let disabled = |label: &str| menu.iter().find(|(l, _)| l == label).map(|(_, d)| *d);
    assert_eq!(disabled("Move commit up"), Some(true), "{menu:?}");
    assert_eq!(disabled("Move commit down"), Some(false));
    assert_eq!(disabled("Copy commit sha"), Some(false));
    assert!(menu.iter().any(|(l, _)| l == "Reset main to this commit > Hard – discard all changes…"), "{menu:?}");

    app.choose_menu_item("Copy commit sha")?;
    assert_eq!(app.screen().clipboard(), Some(head.as_str()));

    // A branch, through the name dialog.
    open_menu(&mut app, "text:Commit three >> nth=0")?;
    app.choose_menu_item("Create branch here…")?;
    app.wait_for_within("Create branch", WAIT)?;
    app.type_text("text:Branch name", "feature")?;
    app.press("Create branch")?;
    app.wait_for_gone("Create branch", WAIT)?;
    app.wait_until("the branch", WAIT, |_| git(&dir, &["branch", "--list", "feature"]).contains("feature"))?;
    assert_eq!(git(&dir, &["rev-parse", "feature"]).trim(), head);

    // A new message for an older commit: the dialog starts with the old one.
    open_menu(&mut app, "text:Commit two >> nth=0")?;
    app.choose_menu_item("Edit commit message…")?;
    app.wait_for_within("Save", WAIT)?;
    assert_eq!(app.screen().input_text("id:prompt-field-0")?.as_deref(), Some("Commit two"));
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "Commit TWO")?;
    app.press("Save")?;
    app.wait_for_within("Commit TWO", WAIT)?;
    assert_eq!(subjects(&dir), ["Commit three", "Commit TWO", "Commit one"]);

    // Moving it down, then a soft reset to the first.
    open_menu(&mut app, "text:Commit TWO >> nth=0")?;
    app.choose_menu_item("Move commit down")?;
    app.wait_until("the move", WAIT, |_| subjects(&dir) == ["Commit three", "Commit one", "Commit TWO"])?;
    // The history shows the new order before the next right click.
    app.wait_until("the history to follow", WAIT, |screen| {
        let texts = screen.texts();
        let at = |t: &str| texts.iter().position(|x| *x == t);
        matches!((at("Commit one"), at("Commit TWO")), (Some(one), Some(two)) if one < two)
    })?;
    open_menu(&mut app, "text:Commit TWO >> nth=0")?;
    app.choose_menu_item("Reset main to this commit > Soft – keep all changes")?;
    app.wait_until("the reset", WAIT, |_| subjects(&dir) == ["Commit TWO"])?;
    app.wait_for_within("label:Staged files (2)", WAIT)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
