//! Discard, headless: a modified file's and an untracked file's hover
//! action, each after a confirm naming it, then Discard all; each leaves a
//! copy on the stash list.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-discard-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    std::fs::write(dir.join("a.txt"), "a changed\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b changed\n").unwrap();
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();
    dir
}

fn stashes(dir: &Path) -> Vec<String> {
    git(dir, &["stash", "list", "--format=%s"]).lines().map(str::to_owned).collect()
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn discard_confirms_and_keeps_a_copy() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (3)", WAIT)?;

    // Cancel first: nothing changes.
    app.press("label:Discard changes to a.txt")?;
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a changed\n");

    let alerts = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let seen = alerts.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push((d.title.clone().unwrap_or_default(), d.message.clone().unwrap_or_default()));
        DialogAnswer::Press("Discard".into())
    });
    let last_alert = move || alerts.lock().unwrap().last().cloned().unwrap_or_default();

    // A modified file: restored, with a copy on the stash list.
    app.press("label:Discard changes to a.txt")?;
    app.wait_for_within("label:Unstaged files (2)", WAIT)?;
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
    let (title, message) = last_alert();
    assert_eq!(title, "Discard changes to a.txt?");
    assert!(message.contains("“githago discard: a.txt”"), "{message}");
    assert_eq!(stashes(&dir), ["githago discard: a.txt"]);
    assert_eq!(git(&dir, &["show", "stash@{0}:a.txt"]), "a changed\n");

    // An untracked file: removed, with a copy.
    app.press("label:Discard changes to new.txt")?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;
    assert!(!dir.join("new.txt").exists());
    assert_eq!(last_alert().1.split(" A copy").next(), Some("new.txt is deleted."));
    assert_eq!(stashes(&dir)[0], "githago discard: new.txt");
    assert_eq!(git(&dir, &["show", "stash@{0}:new.txt"]), "new\n");
    // The sidebar counts the copies under STASHES.
    app.wait_until("the stashes", WAIT, |screen| {
        let texts = screen.texts();
        texts.iter().position(|t| *t == "STASHES").and_then(|i| texts.get(i + 1)).is_some_and(|n| *n == "2")
    })?;

    // Discard all: the rest goes, with a copy.
    app.press("label:Discard all changes")?;
    app.wait_for_within("Working tree clean", WAIT)?;
    assert_eq!(last_alert().0, "Discard all changes to 1 file?");
    assert_eq!(stashes(&dir).len(), 3);
    assert_eq!(git(&dir, &["show", "stash@{0}:b.txt"]), "b changed\n");
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
