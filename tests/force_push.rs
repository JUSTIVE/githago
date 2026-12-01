//! Force push with lease (A14), headless, from the Push button's menu: the
//! remote moved since the last fetch (another clone pushed), so after the
//! red confirm naming the branch, its upstream and the counts, git
//! refuses, the remote's tip is unchanged and the error bar says why.
//! Remotes: one added (its URL checked; `ext::` refused before git) and
//! removed again.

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

/// A bare remote at Base, R1; `mine` pulled R1, then rewrote main to
/// Base, X (so origin/main has 1 commit main lacks); then `theirs`
/// pushed R2 on R1, which `mine` has not fetched.
fn repo() -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-force-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]);
    for clone in ["mine", "theirs"] {
        git(&base, &["clone", "--quiet", "remote.git", clone]);
        let dir = base.join(clone);
        git(&dir, &["config", "user.name", "Test"]);
        git(&dir, &["config", "user.email", "test@example.com"]);
    }
    let (mine, theirs) = (base.join("mine"), base.join("theirs"));
    git(&mine, &["commit", "--quiet", "--allow-empty", "-m", "Base"]);
    git(&mine, &["push", "--quiet", "origin", "main"]);
    git(&theirs, &["pull", "--quiet", "origin", "main"]);
    git(&theirs, &["commit", "--quiet", "--allow-empty", "-m", "R1"]);
    git(&theirs, &["push", "--quiet", "origin", "main"]);
    git(&mine, &["pull", "--quiet", "--ff-only"]);
    git(&mine, &["reset", "--quiet", "--hard", "HEAD~1"]);
    git(&mine, &["commit", "--quiet", "--allow-empty", "-m", "X"]);
    git(&theirs, &["commit", "--quiet", "--allow-empty", "-m", "R2"]);
    git(&theirs, &["push", "--quiet", "origin", "main"]);
    (base.clone(), mine, base.join("remote.git"))
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn force_with_lease_refuses_when_remote_moved() -> Result<(), String> {
    let (base, mine, remote) = repo();
    let remote_tip = git(&remote, &["rev-parse", "main"]);
    githago::open_repository(&mine);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    let alerts = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen = alerts.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push((d.title.clone().unwrap_or_default(), d.message.clone().unwrap_or_default()));
        DialogAnswer::Press(if d.title.as_deref().is_some_and(|t| t.starts_with("Remove")) { "Remove".into() } else { "Force push".into() })
    });
    app.wait_for_within("text:X", WAIT)?;

    // One commit ahead (and one behind): the dock's Push counts it.
    app.right_click("label:Push, 1 commit ahead")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("Force push with lease…")?;
    // The confirm comes after the counts are read on a blocking thread. A
    // step answers the dialogs it shows only while it settles; one that
    // comes later (a slow `rev-list` under load) waits for the test to
    // answer it, as here: `wait_for_within` never answers dialogs.
    for _ in 0..200 {
        if !alerts.lock().unwrap().is_empty() {
            break;
        }
        if let Some(d) = app.pending_dialog().cloned() {
            alerts.lock().unwrap().push((d.title.clone().unwrap_or_default(), d.message.clone().unwrap_or_default()));
            app.answer_dialog(DialogAnswer::Press("Force push".into()))?;
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    assert!(!alerts.lock().unwrap().is_empty(), "the force push confirm was shown");
    app.wait_for_within("label:/^Error: origin/main has moved since your last fetch, so nothing was pushed/", WAIT)?;
    let (title, message) = alerts.lock().unwrap().last().cloned().unwrap_or_default();
    assert_eq!(title, "Force push main to origin/main?");
    assert!(message.starts_with("origin/main has 1 commit that main doesn't. They are replaced by main's 1."), "{message}");
    assert_eq!(git(&remote, &["rev-parse", "main"]), remote_tip, "the remote's tip is unchanged");

    // Remotes: added (its URL checked first), then removed.
    assert!(githago::operation::add_remote(&mine, "evil", "ext::sh -c touch% x").is_err(), "ext:: is refused");
    assert!(!git(&mine, &["remote"]).contains("evil"));
    let other = base.join("remote.git");
    githago::operation::add_remote(&mine, "upstream", &other.to_string_lossy())?;
    assert!(git(&mine, &["remote"]).lines().any(|r| r == "upstream"));
    githago::operation::remove_remote(&mine, "upstream")?;
    assert!(!git(&mine, &["remote"]).lines().any(|r| r == "upstream"));

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
