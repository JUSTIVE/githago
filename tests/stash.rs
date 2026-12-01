//! Stashes (A12), headless: Stash with a message from the dock's More menu, the
//! stash's pane and diff, a Pop that conflicts (the stash is kept, and the
//! in-progress banner says so), then Drop after a red confirm (a cancel
//! keeps it).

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

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-stash-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    std::fs::write(dir.join("a.txt"), "stashed\n").unwrap();
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();
    dir
}

fn stashes(dir: &Path) -> Vec<String> {
    git(dir, &["stash", "list", "--format=%s"]).lines().map(str::to_owned).collect()
}

const WAIT: Duration = Duration::from_secs(8);

/// The dock's More menu, opened: its items and whether each is enabled.
fn more(app: &mut Headless) -> Result<Vec<(String, bool)>, String> {
    app.right_click("label:More actions")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    Ok(app.menu().ok_or("More opens its menu")?.into_iter().map(|e| (e.label, !e.disabled)).collect())
}

/// Whether More's menu holds `item`, enabled or not; closes it.
fn more_has(app: &mut Headless, item: &str, enabled: bool) -> Result<bool, String> {
    let items = more(app)?;
    app.close_menu()?;
    Ok(items.iter().any(|(label, on)| label == item && *on == enabled))
}

#[test]
fn stash_pop_with_a_conflict_and_drop() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (2)", WAIT)?;
    assert!(more_has(&mut app, "No Stashes", false)?, "Pop: nothing to pop");

    // Stash, with a message: the working copy is clean.
    more(&mut app)?;
    app.choose_menu_item("Stash 2 Changes…")?;
    app.wait_for_within("Message (optional)", WAIT)?;
    assert!(app.screen().enabled("role:button[Stash]")?, "the message is optional");
    app.type_text("id:prompt-field-0", "try the cache")?;
    app.press("role:button[Stash]")?;
    app.wait_for_within("Working tree clean", WAIT)?;
    assert_eq!(stashes(&dir), ["On main: try the cache"]);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    assert!(more_has(&mut app, "Pop “try the cache”", true)?, "the dock pops the newest");
    assert!(more_has(&mut app, "Nothing to Stash", false)?);

    // The stash, selected: its pane, and its whole diff.
    app.press("label:Stashes (1)")?;
    app.press("label:/^try the cache, /")?;
    app.wait_for_within("Stash stash@{0}", WAIT)?;
    app.wait_for_within("label:Changed files (2)", WAIT)?;
    assert!(app.screen().shows("on main · just now"));

    // Another change to a.txt is committed (in a terminal): Pop conflicts.
    std::fs::write(dir.join("a.txt"), "committed\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Other"]);
    // (Pop runs on the disk as it is, read by the watcher or not.)
    app.press("label:Pop “try the cache”")?;
    // Stopped on the conflict: the banner says so (A11), not the error bar.
    app.wait_for_within("label:Applying stash “try the cache”, 1 file conflicted · the stash is kept", WAIT)?;
    assert!(!app.screen().matches("label:/^Error:/")?, "no error bar");
    assert!(git(&dir, &["status", "--porcelain"]).contains("UU a.txt"), "a.txt is in conflict");
    assert_eq!(stashes(&dir).len(), 1, "git keeps the stash");
    app.wait_for_within("label:Stashes (1)", WAIT)?;

    // Resolved by putting things back (in a terminal).
    git(&dir, &["reset", "--quiet", "--hard"]);
    git(&dir, &["clean", "--quiet", "--force"]);
    app.wait_for_within("Working tree clean", WAIT)?;

    // Drop, from the row's menu: cancelled, then confirmed.
    let alerts = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let answer = Arc::new(Mutex::new("Cancel"));
    let (seen, pick) = (alerts.clone(), answer.clone());
    app.on_dialog(move |d| {
        seen.lock().unwrap().push((d.title.clone().unwrap_or_default(), d.message.clone().unwrap_or_default()));
        DialogAnswer::Press((*pick.lock().unwrap()).into())
    });
    let drop_from_menu = |app: &mut Headless| -> Result<(), String> {
        app.right_click("label:/^try the cache, /")?;
        for _ in 0..50 {
            if app.menu().is_some() {
                break;
            }
            app.wait(Duration::from_millis(50))?;
        }
        app.choose_menu_item("Drop…")
    };
    drop_from_menu(&mut app)?;
    app.wait_until("the alert", WAIT, |_| !alerts.lock().unwrap().is_empty())?;
    app.wait(Duration::from_millis(500))?;
    assert_eq!(stashes(&dir).len(), 1, "a cancelled Drop keeps it");
    let (title, message) = alerts.lock().unwrap()[0].clone();
    assert_eq!(title, "Drop stash “try the cache”?");
    assert_eq!(message, "Its 2 changed files leave the stash list. This can't be undone.");

    *answer.lock().unwrap() = "Drop";
    drop_from_menu(&mut app)?;
    app.wait_until("the stash dropped", WAIT, |_| stashes(&dir).is_empty())?;
    app.wait_for_within("label:Stashes (0)", WAIT)?;
    assert!(!app.screen().matches("role:alert")?, "no error bar");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
