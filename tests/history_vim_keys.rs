//! The history's vim keys, headless: `g g` is the first commit, `G` the
//! last, `d` and `u` half a page down and up. `g` waits a second for its
//! second key, and none of them act while a field is being typed in.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// `n` commits on `main`, "Commit 1" to "Commit n".
fn long_repo(n: usize, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-vim-keys-{name}-{}", std::process::id()));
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
const TOTAL: usize = 60;

fn row(n: usize) -> String {
    format!("label:/^Commit {n}, Test, /")
}

fn start(name: &str) -> Result<(Headless, PathBuf), String> {
    let dir = long_repo(TOTAL, name);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_until("the newest commit", WAIT, |s| s.shows(&format!("Commit {TOTAL}")))?;
    // ↓ from nothing selected: the newest commit.
    app.press_key("down")?;
    selected(&mut app, TOTAL)?;
    Ok((app, dir))
}

fn selected(app: &mut Headless, n: usize) -> Result<(), String> {
    let at = row(n);
    app.wait_until(&format!("Commit {n} selected"), WAIT, |s| s.accessibility_state(&at).is_ok_and(|a| a.selected))
}

/// Which commit is selected (rows out of view have no state: skipped).
fn current(app: &mut Headless) -> Option<usize> {
    (1..=TOTAL).find(|n| app.screen().accessibility_state(&row(*n)).is_ok_and(|a| a.selected))
}

/// Moves to commit `n` and lets it settle.
fn go(app: &mut Headless, n: usize) -> Result<(), String> {
    for _ in 0..3 {
        app.press_key("end")?;
        app.wait(Duration::from_millis(100))?;
        app.press_key("home")?;
        app.wait(Duration::from_millis(100))?;
    }
    for _ in 0..(TOTAL - n) {
        app.press_key("down")?;
    }
    selected(app, n)
}

fn gg_goes_to_the_first_commit_and_shift_g_to_the_last() -> Result<(), String> {
    let (mut app, dir) = start("gg")?;
    go(&mut app, 30)?;
    app.press_key("shift+g")?;
    selected(&mut app, 1)?;
    app.press_key("g")?;
    app.press_key("g")?;
    selected(&mut app, TOTAL)?;
    // The last, then the first, again.
    app.press_key("shift+g")?;
    selected(&mut app, 1)?;
    app.press_keys(&["g", "g"])?;
    selected(&mut app, TOTAL)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn d_and_u_move_half_a_page() -> Result<(), String> {
    let (mut app, dir) = start("du")?;
    go(&mut app, 40)?;
    app.press_key("pagedown")?;
    app.wait(Duration::from_millis(300))?;
    let page = 40 - current(&mut app).ok_or("no selection after a page down")?;
    assert!(page >= 4, "a page is {page} rows");
    go(&mut app, 40)?;
    app.press_key("d")?;
    app.wait(Duration::from_millis(300))?;
    let half = 40 - current(&mut app).ok_or("no selection after d")?;
    assert!(half >= 2 && half * 2 <= page + 2 && half * 2 + 2 >= page, "half {half} of a page {page}");
    app.press_key("u")?;
    selected(&mut app, 40)?;
    app.press_key("u")?;
    app.wait(Duration::from_millis(300))?;
    assert_eq!(current(&mut app), Some(40 + half), "u goes up half a page");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn a_g_alone_waits_and_gives_up_after_a_second() -> Result<(), String> {
    let (mut app, dir) = start("gwait")?;
    go(&mut app, 30)?;
    // One g does nothing.
    app.press_key("g")?;
    app.wait(Duration::from_millis(200))?;
    selected(&mut app, 30)?;
    // Past the wait, the next g is a first again, not a second.
    app.wait(Duration::from_millis(1300))?;
    app.press_key("g")?;
    app.wait(Duration::from_millis(300))?;
    selected(&mut app, 30)?;
    // Another key between cancels it: d moves, and the g after it waits.
    app.wait(Duration::from_millis(1300))?;
    app.press_key("g")?;
    app.press_key("d")?;
    app.wait(Duration::from_millis(300))?;
    let after_d = current(&mut app).ok_or("no selection after d")?;
    assert!(after_d < 30);
    app.press_key("g")?;
    app.wait(Duration::from_millis(300))?;
    assert_eq!(current(&mut app), Some(after_d), "g after another key is a first, not a second");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A key between the two g's, bound or not, ends the wait.
fn an_unbound_key_between_two_gs_cancels_the_sequence() -> Result<(), String> {
    let (mut app, dir) = start("gjg")?;
    go(&mut app, 30)?;
    for between in ["j", "x"] {
        app.press_key("g")?;
        app.press_key(between)?;
        app.press_key("g")?;
        app.wait(Duration::from_millis(300))?;
        selected(&mut app, 30)?;
        // The second g only waits: let it lapse.
        app.wait(Duration::from_millis(1300))?;
    }
    // A file list's arrow between them is a key too.
    app.press_key("g")?;
    app.press_key("down")?;
    let moved = current(&mut app).ok_or("no selection after down")?;
    app.press_key("g")?;
    app.wait(Duration::from_millis(300))?;
    assert_eq!(current(&mut app), Some(moved), "g, down, g is not gg");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn typing_in_the_search_field_is_not_a_command() -> Result<(), String> {
    let (mut app, dir) = start("field")?;
    go(&mut app, 30)?;
    app.press_key("mod+f")?;
    app.wait(Duration::from_millis(400))?;
    for k in ["g", "g", "shift+g", "d", "u"] {
        app.press_key(k)?;
    }
    app.wait(Duration::from_millis(300))?;
    selected(&mut app, 30)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// One test, so the scenarios run one after another: they each open a
/// repository, and the app takes the last one opened.
#[test]
fn vim_keys_in_the_history() -> Result<(), String> {
    gg_goes_to_the_first_commit_and_shift_g_to_the_last()?;
    d_and_u_move_half_a_page()?;
    a_g_alone_waits_and_gives_up_after_a_second()?;
    an_unbound_key_between_two_gs_cancels_the_sequence()?;
    typing_in_the_search_field_is_not_a_command()
}
