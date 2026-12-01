//! Local branches (A7), headless: ahead / behind in the row, the
//! upstream set and unset from its menu, a rename (the name checked as it
//! is typed, the upstream kept), a delete of an unmerged branch (two
//! alerts, the second naming the commits; a cancel keeps it), a merged
//! one (one alert), one merged into main but not pushed (one alert, where
//! `git branch -d` would refuse), and the toolbar's New branch (one undo step).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn run(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    run(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
}

/// A bare remote and the clone githago shows: `feature/x` tracks `main`,
/// two commits ahead of it and three behind.
fn repo() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-branches-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]);
    git(&base, &["clone", "--quiet", "remote.git", "work"]);
    let dir = base.join("work");
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "First"]);
    git(&dir, &["push", "--quiet", "origin", "main"]);
    git(&dir, &["switch", "--quiet", "-c", "feature/x"]);
    git(&dir, &["branch", "--quiet", "--set-upstream-to=main"]);
    for n in 0..2 {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Feature {n}")]);
    }
    git(&dir, &["switch", "--quiet", "main"]);
    for n in 0..3 {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Main {n}")]);
    }
    (base, dir)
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

#[test]
fn branches_rename_delete_and_track() -> Result<(), String> {
    let (base, dir) = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;

    // Ahead and behind, in the lane and as screen readers hear it.
    app.wait_for_within("label:feature/x, 2 ahead, 3 behind", WAIT)?;
    assert!(app.screen().shows("↑\u{2009}2 ↓\u{2009}3"));
    assert!(app.screen().matches("label:main, 3 ahead")?, "main is ahead of origin/main");

    // The upstream, set and unset from the menu.
    menu(&mut app, "label:feature/x, 2 ahead, 3 behind", "Upstream > origin/main")?;
    app.wait_until("the upstream", WAIT, |_| run(&dir, &["rev-parse", "--abbrev-ref", "feature/x@{u}"]).as_deref() == Ok("origin/main"))?;
    // origin/main is at First: two ahead of it, none behind.
    let row = "label:feature/x, 2 ahead";
    app.wait_for_within(row, WAIT)?;
    menu(&mut app, row, "Upstream > Unset upstream")?;
    app.wait_until("no upstream", WAIT, |_| run(&dir, &["rev-parse", "--abbrev-ref", "feature/x@{u}"]).is_err())?;
    app.wait_for_within("label:feature/x", WAIT)?;
    git(&dir, &["branch", "--quiet", "--set-upstream-to=origin/main", "feature/x"]);
    app.wait_for_within(row, WAIT)?;

    // Rename: a name git would refuse is caught; the upstream stays.
    menu(&mut app, row, "Rename feature/x…")?;
    app.wait_for_within("Rename feature/x", WAIT)?;
    assert!(app.screen().shows("Its upstream stays origin/main."));
    assert!(!app.screen().enabled("role:button[Rename]")?, "its own name: nothing to rename");
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "-d x")?;
    app.wait_for_within("A branch name can't start with “-”.", WAIT)?;
    assert!(!app.screen().enabled("role:button[Rename]")?);
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "feature/y")?;
    app.press("role:button[Rename]")?;
    app.wait_for_within("label:feature/y, 2 ahead", WAIT)?;
    assert_eq!(git(&dir, &["rev-parse", "--abbrev-ref", "feature/y@{u}"]), "origin/main", "the upstream is kept");
    assert!(run(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/feature/x"]).is_err());

    // Delete an unmerged branch: two alerts, the second naming the count.
    let alerts = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let anyway = Arc::new(Mutex::new(false));
    let (seen, go) = (alerts.clone(), anyway.clone());
    app.on_dialog(move |d| {
        let title = d.title.clone().unwrap_or_default();
        seen.lock().unwrap().push((title.clone(), d.message.clone().unwrap_or_default()));
        if title.starts_with("Delete branch ") {
            let buttons: Vec<String> = d.buttons.iter().map(|b| b.text.clone()).collect();
            let plain = if buttons.iter().any(|b| b == "Continue…") { "Continue…" } else { "Delete" };
            DialogAnswer::Press(plain.into())
        } else if *go.lock().unwrap() {
            DialogAnswer::Press("Delete anyway".into())
        } else {
            DialogAnswer::Press("Cancel".into())
        }
    });
    let unmerged = "label:feature/y, 2 ahead";
    menu(&mut app, unmerged, "Delete feature/y…")?;
    app.wait_until("both alerts", WAIT, |_| alerts.lock().unwrap().len() == 2)?;
    app.wait(Duration::from_millis(500))?;
    assert!(run(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/feature/y"]).is_ok(), "cancelled on the second: kept");
    {
        let a = alerts.lock().unwrap();
        assert_eq!(a[0].0, "Delete branch feature/y?");
        assert_eq!(a[0].1, "It has 2 commits that are not on origin/main. The remote branch origin/main stays.");
        assert_eq!(a[1].0, "Delete feature/y and its 2 unmerged commits?");
        assert!(a[1].1.ends_with("Undo can't bring them back."), "{}", a[1].1);
    }
    *anyway.lock().unwrap() = true;
    alerts.lock().unwrap().clear();
    menu(&mut app, unmerged, "Delete feature/y…")?;
    app.wait_until("deleted", WAIT, |_| run(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/feature/y"]).is_err())?;
    app.wait_for_gone(unmerged, WAIT)?;

    // A merged branch: one plain alert.
    git(&dir, &["branch", "merged"]);
    app.wait_for_within("label:merged", WAIT)?;
    alerts.lock().unwrap().clear();
    menu(&mut app, "label:merged", "Delete merged…")?;
    app.wait_until("deleted", WAIT, |_| run(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/merged"]).is_err())?;
    {
        let a = alerts.lock().unwrap();
        assert_eq!(a.len(), 1, "one alert: nothing is lost");
        assert_eq!(a[0], ("Delete branch merged?".to_owned(), "Its commits are all on main, so nothing is lost.".to_owned()));
    }

    // Merged into main but not pushed to its upstream: `git branch -d`
    // refuses it, yet nothing is lost, so the one alert deletes it.
    git(&dir, &["branch", "--track", "here", "origin/main"]);
    git(&dir, &["update-ref", "refs/heads/here", "main"]);
    assert!(run(&dir, &["branch", "-d", "--", "here"]).is_err_and(|e| e.contains("not yet merged")), "git's -d refuses it");
    app.wait_for_within("label:here, 3 ahead", WAIT)?;
    alerts.lock().unwrap().clear();
    menu(&mut app, "label:here, 3 ahead", "Delete here…")?;
    app.wait_until("deleted", WAIT, |_| run(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/here"]).is_err())?;
    {
        let a = alerts.lock().unwrap();
        assert_eq!(a.len(), 1, "one alert: nothing is lost");
        assert_eq!(a[0].1, "Its commits are all on main, so nothing is lost. The remote branch origin/main stays.");
    }
    assert!(!app.screen().matches("role:alert")?, "no error bar");

    // The dock's New Branch (in More): checked out, one undo step.
    menu(&mut app, "label:More actions", "New Branch…")?;
    app.wait_for_within("New branch from main", WAIT)?;
    app.type_text("id:prompt-field-0", "next")?;
    app.press("role:button[Create branch]")?;
    app.wait_until("switched", WAIT, |_| git(&dir, &["symbolic-ref", "--short", "HEAD"]) == "next")?;
    app.wait_for_within("label:Undo new branch “next”", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
