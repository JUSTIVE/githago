//! The history's context menu, headless as macOS (so the native menu is
//! shown and can be chosen from), against a scratch repository.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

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
    // Every rewrite confirms first: the alerts are answered with their
    // action, and kept to check what they named.
    let alerts = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen = alerts.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push((d.title.clone().unwrap_or_default(), d.message.clone().unwrap_or_default()));
        let ok = d.buttons.iter().find(|b| b.text != "Cancel").map(|b| b.text.clone()).unwrap_or_default();
        DialogAnswer::Press(ok)
    });
    let last_alert = move || alerts.lock().unwrap().last().cloned().unwrap_or_default();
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
    // The dialog is the confirm, and says what saving rewrites.
    assert!(app.screen().shows("Saving rewrites this commit: it and the 1 commit after it get new ids."));
    assert_eq!(app.screen().input_text("id:prompt-field-0")?, Some("Commit two"));
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "Commit TWO")?;
    app.press("Save")?;
    // The history's row, not the closing dialog's field (which also says
    // it): once the dialog has gone.
    app.wait_for_gone("id:prompt-field-0", WAIT)?;
    app.wait_for_within("Commit TWO", WAIT)?;
    assert_eq!(subjects(&dir), ["Commit three", "Commit TWO", "Commit one"]);

    // Moving it down, then a soft reset to the first.
    open_menu(&mut app, "text:Commit TWO >> nth=0")?;
    app.choose_menu_item("Move commit down")?;
    app.wait_until("the move", WAIT, |_| subjects(&dir) == ["Commit three", "Commit one", "Commit TWO"])?;
    let (title, message) = last_alert();
    assert!(title.starts_with("Move commit ") && title.ends_with(" down?"), "{title}");
    assert!(message.contains("both and the 1 commit after it get new ids"), "{message}");
    // The history shows the new order before the next right click.
    app.wait_until("the history to follow", WAIT, |screen| {
        let texts = screen.texts();
        let at = |t: &str| texts.iter().position(|x| *x == t);
        matches!((at("Commit one"), at("Commit TWO")), (Some(one), Some(two)) if one < two)
    })?;
    open_menu(&mut app, "text:Commit TWO >> nth=0")?;
    app.choose_menu_item("Reset main to this commit > Soft – keep all changes")?;
    app.wait_until("the reset", WAIT, |_| subjects(&dir) == ["Commit TWO"])?;
    // The selection stays on the commit (it is still there), so its
    // details stay; back to the work in progress.
    app.wait_for_within("label:Back to work in progress", WAIT)?;
    app.press("label:Back to work in progress")?;
    app.wait_for_within("label:Staged files (2)", WAIT)?;
    let (title, message) = last_alert();
    assert!(title.starts_with("Reset main to ") && title.ends_with(", keeping all changes?"), "{title}");
    assert!(message.starts_with("The 2 commits after it leave main; their changes stay staged."), "{message}");

    // Undo puts the commits back, its tooltip saying what it undoes.
    app.wait_for_within(r"label:/^Undo soft reset to [0-9a-f]{7}$/", WAIT)?;
    app.press(r"label:/^Undo soft reset to [0-9a-f]{7}$/")?;
    app.wait_until("the undo", WAIT, |_| subjects(&dir) == ["Commit three", "Commit one", "Commit TWO"])?;
    app.wait_for_within("Working tree clean", WAIT)?;
    app.wait_for_within(r"label:/^Redo soft reset to [0-9a-f]{7}$/", WAIT)?;

    // A checkout with changes in the tree says what happens to them.
    std::fs::write(dir.join("wip.txt"), "wip").unwrap();
    app.press("label:Refresh")?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;
    open_menu(&mut app, "text:Commit one >> nth=0")?;
    app.choose_menu_item("Checkout this commit")?;
    app.wait_until("the checkout", WAIT, |_| git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).trim() == "HEAD")?;
    let (title, message) = last_alert();
    assert!(title.starts_with("Check out ") && title.ends_with(" with uncommitted changes?"), "{title}");
    assert!(message.contains("git refuses the checkout"), "{message}");
    assert!(dir.join("wip.txt").exists(), "the change came along");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
