//! Hunk staging (A4, docs/design/everyday-git-2.md), headless: one hunk of
//! two staged from its header; a file changed on disk after its diff was
//! read stages nothing; a hunk discarded after a confirm, with a copy of
//! the file on the stash list; a hunk of a staged file unstaged.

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

/// Twenty lines, `l1` to `l20`, with `change` applied to each.
fn lines(change: impl Fn(usize) -> String) -> String {
    (1..=20).map(|n| change(n) + "\n").collect()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-hunks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for f in ["a.txt", "b.txt"] {
        std::fs::write(dir.join(f), lines(|n| format!("l{n}"))).unwrap();
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    // Two changes far apart: two hunks, lines 1–5 and 16–20.
    let two = lines(|n| if n == 2 || n == 19 { format!("L{n}") } else { format!("l{n}") });
    std::fs::write(dir.join("a.txt"), &two).unwrap();
    std::fs::write(dir.join("b.txt"), &two).unwrap();
    // b.txt is staged whole.
    git(&dir, &["add", "b.txt"]);
    dir
}

const WAIT: Duration = Duration::from_secs(8);

fn until(app: &mut Headless, what: &str, mut f: impl FnMut() -> bool) -> Result<(), String> {
    for _ in 0..160 {
        if f() {
            return Ok(());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err(format!("timed out: {what}"))
}

#[test]
fn hunks_stage_unstage_and_discard() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;

    // a.txt's diff: two hunk headers, each with its actions.
    app.press("label:a.txt")?;
    app.wait_for_within("text:Lines 1–5", WAIT)?;
    assert!(app.screen().shows("Lines 16–20"));
    assert!(app.screen().matches("label:/^Hunk 1 of 2, lines 1 to 5/")?, "the header's group label");

    // Stage the second hunk alone.
    app.press("label:Stage lines 16 to 20")?;
    let d = dir.clone();
    until(&mut app, "the hunk staged", || git(&d, &["diff", "--cached", "--", "a.txt"]).contains("+L19"))?;
    let cached = git(&dir, &["diff", "--cached", "--", "a.txt"]);
    let work = git(&dir, &["diff", "--", "a.txt"]);
    assert!(cached.contains("+L19") && !cached.contains("+L2\n"), "{cached}");
    assert!(work.contains("+L2\n") && !work.contains("+L19"), "{work}");

    // The file changed on disk after its diff was read: nothing staged.
    app.wait_for_within("text:Lines 1–5", WAIT)?;
    std::fs::write(
        dir.join("a.txt"),
        lines(|n| match n {
            2 => "L2".to_owned(),
            3 => "outside".to_owned(),
            19 => "L19".to_owned(),
            _ => format!("l{n}"),
        }),
    )
    .unwrap();
    app.press("label:Stage lines 1 to 5")?;
    app.wait_for_within("label:/^Error: a.txt changed since its diff was read, so nothing was staged/", WAIT)?;
    assert!(!git(&dir, &["diff", "--cached", "--", "a.txt"]).contains("+L2\n"), "nothing was staged");
    // Put it back as the diff showed it, and wait for the diff to read again.
    std::fs::write(dir.join("a.txt"), lines(|n| if n == 2 || n == 19 { format!("L{n}") } else { format!("l{n}") })).unwrap();
    app.press("label:Dismiss")?;
    app.wait_for_gone("text:outside", WAIT)?;

    // Discard the first hunk after a red confirm: a copy goes on the
    // stash list first, holding both hunks.
    let alerts = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = alerts.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push(d.title.clone().unwrap_or_default());
        DialogAnswer::Press("Discard".into())
    });
    app.wait_for_within("label:Discard lines 1 to 5", WAIT)?;
    app.press("label:Discard lines 1 to 5")?;
    let d = dir.clone();
    until(&mut app, "the hunk discarded", || std::fs::read_to_string(d.join("a.txt")).unwrap().contains("\nl2\n"))?;
    assert_eq!(alerts.lock().unwrap().last().map(String::as_str), Some("Discard lines 1–5 of a.txt?"));
    let newest = git(&dir, &["stash", "list", "--format=%s"]).lines().next().unwrap_or_default().to_owned();
    assert_eq!(newest, "githago discard: a.txt (lines 1–5)");
    let copy = git(&dir, &["show", "stash@{0}:a.txt"]);
    assert!(copy.contains("L2\n") && copy.contains("L19\n"), "the copy holds both hunks: {copy}");
    assert!(std::fs::read_to_string(dir.join("a.txt")).unwrap().contains("L19"), "the staged hunk stays in the work tree");

    // b.txt, staged whole: unstage its second hunk; the index keeps the first.
    app.press("label:b.txt")?;
    app.wait_for_within("label:Unstage lines 16 to 20", WAIT)?;
    app.press("label:Unstage lines 16 to 20")?;
    let d = dir.clone();
    until(&mut app, "the hunk unstaged", || !git(&d, &["diff", "--cached", "--", "b.txt"]).contains("+L19"))?;
    let cached = git(&dir, &["diff", "--cached", "--", "b.txt"]);
    assert!(cached.contains("+L2\n"), "the first hunk stays staged: {cached}");
    assert!(git(&dir, &["diff", "--", "b.txt"]).contains("+L19"));

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
