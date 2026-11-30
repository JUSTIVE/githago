//! A history longer than a page, headless: the first read takes
//! `HISTORY_PAGE` commits; scrolled to its end, the history loads the next
//! page, so the 2001st commit shows (specs/HistoryPage.tla).

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use githago::git::HISTORY_PAGE;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository of `n` commits on `main`, "Commit 1" to "Commit n", made
/// at once with `git fast-import`.
fn long_repo(n: usize) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-pages-{}", std::process::id()));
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
    let mut child = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stream.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    git(&dir, &["reset", "--quiet", "--hard", "main"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn scrolling_to_the_end_loads_the_next_page() -> Result<(), String> {
    let total = HISTORY_PAGE + 50;
    let dir = long_repo(total);
    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    let newest = format!("Commit {total}");
    // Newest first: the 2001st row is the commit after the first page.
    let first_past = format!("Commit {}", total - HISTORY_PAGE);
    let last_of_page = format!("Commit {}", total - HISTORY_PAGE + 1);
    app.wait_until("the newest commit", WAIT, |s| s.shows(&newest))?;

    // The page's last row (⌘↓), with the next page loading under it.
    app.press_key("mod+down")?;
    app.wait_until("the page's last commit", WAIT, |s| s.shows(&last_of_page))?;
    // The list near its end loads the rest; the next row is the 2001st.
    app.wait_until("the older commits", WAIT, |s| !s.shows("Loading older commits…"))?;
    app.press_key("down")?;
    app.wait_until("the 2001st commit", WAIT, |s| s.shows(&first_past))?;
    app.press_key("mod+down")?;
    app.wait_until("the oldest commit", WAIT, |s| s.shows("Commit 1"))?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
