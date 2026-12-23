//! The history search's ordering, headless (specs/HistorySearch.tla):
//! typing on while an older search is held lights only the last query's
//! matches, and a refresh while the matches are lit keeps them lit.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn commit(dir: &Path, author: &str, file: &str, message: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("{message}\n")).unwrap();
    git(dir, &["add", "."]);
    git(
        dir,
        &[
            "-c",
            &format!("user.name={author}"),
            "-c",
            &format!("user.email={}@example.com", author.to_lowercase()),
            "commit",
            "--quiet",
            "-m",
            message,
        ],
    );
}

fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    commit(&dir, "Alice", "README.md", "Add readme");
    commit(&dir, "Bob", "src/cache.rs", "Fix cache bug");
    commit(&dir, "Alice", "src/cache.rs", "Fix cache again");
    commit(&dir, "Bob", "docs.md", "Write docs");
    dir
}

const WAIT: Duration = Duration::from_secs(10);
const FIELD: &str = "label:Search commits";
/// The rows the search lights.
const LIT: &str = "label:/, matches search/";

fn retype(app: &mut Headless, text: &str) -> Result<(), String> {
    app.clear(FIELD)?;
    app.type_text(FIELD, text)
}

#[test]
fn typing_on_lands_only_the_last_query_and_a_refresh_keeps_the_filter() -> Result<(), String> {
    let dir = repo("search-typing");
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Write docs", WAIT)?;
    app.press_key("mod+f")?;
    app.wait_for_within("label:Search commits", WAIT)?;

    // The first query's search is held once it has read; the user types
    // on, and the newer search lands.
    let held = githago::search_hold::hold_next();
    app.type_text(FIELD, "write")?;
    let mut read = Err(String::new());
    for _ in 0..50 {
        app.wait(Duration::from_millis(40))?;
        read = held.wait_read(Duration::from_millis(10));
        if read.is_ok() {
            break;
        }
    }
    read?;
    retype(&mut app, "again")?;
    app.wait_for_within("text:1 / 1", WAIT)?;
    app.wait_until("the newest query's match lit", WAIT, |s| s.matches("label:/^Fix cache again, .*matches search/").unwrap_or(false))?;
    assert_eq!(app.screen().count(LIT)?, 1);
    // The older search lets go: its matches never land.
    held.release();
    app.wait(Duration::from_millis(500))?;
    assert_eq!(app.screen().count(LIT)?, 1, "a stale search lit rows: {:?}", app.screen().texts());
    assert!(!app.screen().matches("label:/^Write docs, .*matches search/")?);
    assert!(app.screen().shows("Write docs"), "the history stays whole");

    // A commit made outside and a refresh: the search runs again, the
    // lit rows stay lit and the history never loses a row meanwhile.
    retype(&mut app, "fix")?;
    app.wait_for_within("text:1 / 2", WAIT)?;
    commit(&dir, "Carol", "src/more.rs", "Fix more things");
    app.press_key("mod+r")?;
    for _ in 0..100 {
        assert!(app.screen().shows("Write docs"), "the history lost a row during the refresh");
        assert!(app.screen().count(LIT)? >= 2, "the lit rows went out during the refresh");
        if app.screen().shows("Fix more things") && app.screen().count(LIT)? == 3 {
            break;
        }
        app.wait(Duration::from_millis(30))?;
    }
    // The selection stays on its match: second of three, newest first.
    app.wait_for_within("text:2 / 3", WAIT)?;
    assert!(app.screen().shows("Fix more things"));

    // Close: nothing lit, the history whole.
    app.press("label:Close search")?;
    app.wait_until("nothing lit", WAIT, |s| s.count(LIT).is_ok_and(|n| n == 0))?;
    assert!(app.screen().shows("Write docs"));

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
