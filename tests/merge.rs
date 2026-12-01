//! Merge (A8, docs/design/everyday-git-2.md), headless, from LOCAL rows'
//! menus: a fast-forward, then Undo; a merge commit (two parents), then
//! Undo. Each confirm names what happens and counts the commits.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `main` at First; `ahead` two commits past it; `side` with a commit of
/// its own beside one more on `main` (once `ahead` is merged).
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-merge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    git(&dir, &["switch", "--quiet", "-c", "ahead"]);
    for n in 0..2 {
        std::fs::write(dir.join(format!("ahead{n}.txt")), "x\n").unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("Ahead {n}")]);
    }
    git(&dir, &["switch", "--quiet", "-c", "side", "main"]);
    std::fs::write(dir.join("side.txt"), "s\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Side"]);
    git(&dir, &["switch", "--quiet", "main"]);
    dir
}

const WAIT: Duration = Duration::from_secs(8);

fn menu(app: &mut Headless, row: &str, item: &str) -> Result<(), String> {
    app.right_click(row)?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item(item)
}

type Alerts = Arc<Mutex<Vec<(String, String)>>>;

/// The confirm's button: Fast-forward when it says no merge commit is
/// made, else Merge.
fn answer(message: &str) -> DialogAnswer {
    DialogAnswer::Press(if message.contains("no merge commit") { "Fast-forward" } else { "Merge" }.into())
}

/// Waits until `f` holds. The confirm comes after the counts are read on a
/// blocking thread: a step answers only the dialogs shown while it
/// settles, so one shown later (under load) is answered here.
fn until(app: &mut Headless, alerts: &Alerts, what: &str, mut f: impl FnMut() -> bool) -> Result<(), String> {
    for _ in 0..160 {
        if let Some(d) = app.pending_dialog().cloned() {
            let (title, message) = (d.title.unwrap_or_default(), d.message.unwrap_or_default());
            let press = answer(&message);
            alerts.lock().unwrap().push((title, message));
            app.answer_dialog(press)?;
        }
        if f() {
            return Ok(());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err(format!("timed out: {what}"))
}

#[test]
fn merge_fast_forward_and_merge_commit_then_undo() -> Result<(), String> {
    let dir = repo();
    let first = git(&dir, &["rev-parse", "HEAD"]);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    let alerts: Alerts = Arc::new(Mutex::new(Vec::new()));
    let seen = alerts.clone();
    app.on_dialog(move |d| {
        let (title, message) = (d.title.clone().unwrap_or_default(), d.message.clone().unwrap_or_default());
        let press = answer(&message);
        seen.lock().unwrap().push((title, message));
        press
    });
    app.wait_for_within("label:ahead", WAIT)?;

    // A fast-forward: main moves to ahead's tip, no merge commit.
    menu(&mut app, "label:ahead", "Merge ahead into main…")?;
    let d = dir.clone();
    let tip = git(&dir, &["rev-parse", "ahead"]);
    until(&mut app, &alerts, "the fast-forward", || git(&d, &["rev-parse", "HEAD"]) == tip)?;
    let (title, message) = alerts.lock().unwrap().last().cloned().unwrap_or_default();
    assert_eq!(title, "Merge ahead into main?");
    assert_eq!(message, "main moves forward to ahead: 2 commits, no merge commit. Undo moves it back.");
    app.wait_for_within("label:Undo merge of ahead", WAIT)?;
    app.press("label:Undo merge of ahead")?;
    let d = dir.clone();
    until(&mut app, &alerts, "the undo", || git(&d, &["rev-parse", "HEAD"]) == first)?;
    assert_eq!(git(&dir, &["symbolic-ref", "--short", "HEAD"]), "main");

    // A merge commit: side has a commit main lacks, and main (after the
    // fast-forward again) has commits side lacks.
    git(&dir, &["merge", "--quiet", "--ff-only", "ahead"]);
    app.wait_for_within("text:Ahead 1", WAIT)?;
    let before = git(&dir, &["rev-parse", "HEAD"]);
    menu(&mut app, "label:side", "Merge side into main…")?;
    let d = dir.clone();
    until(&mut app, &alerts, "the merge commit", || git(&d, &["log", "-1", "--format=%P"]).split_whitespace().count() == 2)?;
    let (title, message) = alerts.lock().unwrap().last().cloned().unwrap_or_default();
    assert_eq!(title, "Merge side into main?");
    assert!(message.starts_with("A merge commit joins side's 1 commit into main, with the message “Merge branch 'side'”."), "{message}");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]), "Merge branch 'side'");
    app.wait_for_within("label:Undo merge of side", WAIT)?;
    app.press("label:Undo merge of side")?;
    let d = dir.clone();
    until(&mut app, &alerts, "the undo", || git(&d, &["rev-parse", "HEAD"]) == before)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
