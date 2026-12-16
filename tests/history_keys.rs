//! The keyboard in the history, headless (docs/design/finding-things.md,
//! C4): ↓ at the last loaded row loads the next page and lands on its
//! first commit; ⇞, Home and End move as specified; Space opens the
//! selected commit's diff and Space on its Back closes it.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use githago::git::HISTORY_PAGE;
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// `n` commits on `main`, "Commit 1" to "Commit n".
fn long_repo(n: usize) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    let mut stream = String::new();
    for i in 1..=n {
        let message = format!("Commit {i}");
        let _ = write!(
            stream,
            "commit refs/heads/main\nmark :{i}\ncommitter Test <test@example.com> {} +0000\ndata {}\n{message}\n",
            1_700_000_000 + i,
            message.len()
        );
        if i > 1 {
            let _ = writeln!(stream, "from :{}", i - 1);
        }
        stream.push('\n');
    }
    let mut child = Command::new("git").arg("-C").arg(&dir).args(["fast-import", "--quiet"]).stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(stream.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    git(&dir, &["reset", "--quiet", "--hard", "main"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

fn row(n: usize) -> String {
    format!("label:/^Commit {n}, Test, /")
}

/// Waits until commit `n`'s row is the selected one.
fn selected(app: &mut Headless, n: usize) -> Result<(), String> {
    let at = row(n);
    app.wait_until(&format!("Commit {n} selected"), WAIT, |s| s.accessibility_state(&at).is_ok_and(|a| a.selected))
}

#[test]
fn keys_move_the_selection_across_a_page() -> Result<(), String> {
    let total = HISTORY_PAGE + 5;
    let dir = long_repo(total);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    let newest = format!("Commit {total}");
    app.wait_until("the newest commit", WAIT, |s| s.shows(&newest))?;

    // ↓ from nothing selected (a clean tree): the newest commit.
    app.press_key("down")?;
    selected(&mut app, total)?;
    // End: the last loaded row, the page's last.
    let last_loaded = total - HISTORY_PAGE + 1;
    app.press_key("end")?;
    selected(&mut app, last_loaded)?;
    // ↓ there: the next page loads and the step lands on its first commit.
    app.press_key("down")?;
    selected(&mut app, last_loaded - 1)?;
    // ⇞: a page up, kept in view.
    app.press_key("pageup")?;
    app.wait_until("a page up", WAIT, |s| s.accessibility_state(&row(last_loaded - 1)).is_ok_and(|a| !a.selected))?;
    // Home: the newest commit; End: now the oldest, all loaded.
    app.press_key("home")?;
    selected(&mut app, total)?;
    app.press_key("end")?;
    selected(&mut app, 1)?;

    // A pressed row gives the list the keyboard: Space opens its diff,
    // Space on Back (which has the keyboard) closes it.
    app.press_key("home")?;
    selected(&mut app, total)?;
    app.press(&row(total))?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("space")?;
    app.wait_for_within("label:Back to history", WAIT)?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("space")?;
    app.wait_for_gone("label:Back to history", WAIT)?;
    // The keyboard is back in the history: Space opens it again.
    app.wait(Duration::from_millis(400))?;
    app.press_key("space")?;
    app.wait_for_within("label:Back to history", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A commit's file list with the keyboard keeps ↑ / ↓ for its own rows,
/// but ⇟, ⇞, Home and End still move the history's selection
/// (docs/design/shortcuts.md: only the single steps give way to the list).
#[test]
fn a_file_list_with_the_keyboard_leaves_pages_and_ends_to_the_history() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("githago-keys-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    for i in 1..=6 {
        for f in ["a.txt", "b.txt"] {
            std::fs::write(dir.join(f), format!("{i}\n")).unwrap();
        }
        git(&dir, &["add", "."]);
        git(&dir, &["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "--quiet", "-m", &format!("Commit {i}")]);
    }
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_until("the newest commit", WAIT, |s| s.shows("Commit 6"))?;
    app.press_key("down")?;
    selected(&mut app, 6)?;
    app.press_key("down")?;
    selected(&mut app, 5)?;
    // Return: the keyboard goes into the commit's files.
    app.press(&row(5))?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("return")?;
    app.wait(Duration::from_millis(400))?;
    // ↓ is the list's: the history's selection stays.
    app.press_key("down")?;
    app.wait(Duration::from_millis(300))?;
    selected(&mut app, 5)?;
    // End and Home are the history's.
    app.press_key("end")?;
    selected(&mut app, 1)?;
    app.press_key("home")?;
    selected(&mut app, 6)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
