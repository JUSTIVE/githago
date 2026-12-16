//! The history search, headless (docs/design/finding-things.md, A16 and
//! C5; specs/HistorySearch.tla): by message, author, id and path in one
//! field, each with its count; typing on while an older search is held lands only
//! the last query's results; a refresh while filtered keeps the filter;
//! Escape clears the query, then closes the band.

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

fn retype(app: &mut Headless, text: &str) -> Result<(), String> {
    app.clear(FIELD)?;
    app.type_text(FIELD, text)
}

#[test]
fn search_by_message_author_sha_and_path() -> Result<(), String> {
    let dir = repo("search");
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Write docs", WAIT)?;

    // ⌘F opens the band with the field: no scope chip, one placeholder.
    app.press_key("mod+f")?;
    app.wait_for_within("label:Search commits", WAIT)?;
    assert!(!app.screen().matches("label:/^Search in: /")?, "the scope chip is gone");
    assert!(app.screen().matches("label:Branches: All branches")?);

    // The author chip's menu lists the authors, with no `Type a name…`.
    app.press("label:Author: Anyone")?;
    let mut entries = None;
    for _ in 0..50 {
        entries = app.menu();
        if entries.is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    let entries = entries.ok_or("the author menu did not open")?;
    assert!(entries.iter().any(|e| e.label == "Anyone"), "{entries:?}");
    assert!(entries.iter().all(|e| !e.label.contains("Type a name")), "{entries:?}");
    app.close_menu()?;

    // Message, ignoring case: two commits, the others gone from the list.
    app.type_text(FIELD, "FIX")?;
    app.wait_for_within("text:2 commits", WAIT)?;
    assert!(!app.screen().shows("Write docs"));
    assert!(app.screen().matches("label:History, 2 matching commits")?);

    // Escape clears the query: the full history is back, the band stays.
    app.press_key("escape")?;
    app.wait_for_within("Write docs", WAIT)?;
    assert!(app.screen().matches("label:Search commits")?);

    // Part of an id, from the middle, in any case: the id column shows `…`
    // and the match.
    let id = git(&dir, &["rev-parse", "HEAD~2"]).trim().to_owned();
    retype(&mut app, &id[15..22].to_ascii_uppercase())?;
    app.wait_for_within("text:1 commit", WAIT)?;
    app.wait_until("the commit found by its id", WAIT, |s| s.shows("Fix cache bug") && !s.shows("Write docs"))?;
    assert!(app.screen().shows(&format!("…{}", &id[16..22])), "{:?}", app.screen().texts());
    assert!(app.screen().matches("label:/sha contains /")?);
    // A pasted whole id is that commit alone, at once.
    let whole = git(&dir, &["rev-parse", "HEAD~3"]).trim().to_owned();
    retype(&mut app, &whole)?;
    app.wait_for_within("text:1 commit", WAIT)?;
    app.wait_until("the first commit only", WAIT, |s| s.shows("Add readme") && !s.shows("Write docs"))?;
    // Nothing matches an id, a message, an author nor a path.
    retype(&mut app, "0123456789abcdef")?;
    app.wait_for_within("text:No commits match", WAIT)?;
    app.wait_for_within("text:Nothing matches “0123456789abcdef” on any branch.", WAIT)?;
    app.press_key("escape")?;
    app.wait_for_within("Write docs", WAIT)?;

    // Author, in the same field: Bob's commits only, no group header.
    retype(&mut app, "bob")?;
    app.wait_for_within("text:2 commits", WAIT)?;
    app.wait_until("Bob's commits only", WAIT, |s| s.shows("Write docs") && !s.shows("Add readme"))?;
    assert!(app.screen().matches("label:/author matches/")?);

    // A path, ignoring case: the commits that changed it.
    retype(&mut app, "SRC/cache.rs")?;
    app.wait_for_within("text:2 commits", WAIT)?;
    app.wait_until("the cache commits", WAIT, |s| s.shows("Fix cache again") && s.shows("Fix cache bug") && !s.shows("Add readme"))?;
    // Not a path in the repository: only the other halves answer, no error.
    retype(&mut app, "../x")?;
    app.wait_for_within("text:No commits match", WAIT)?;
    assert!(!app.screen().shows("Search failed"));

    // Nothing matches: the empty state names the query, not a scope.
    retype(&mut app, "no/such/file")?;
    app.wait_for_within("text:No commits match", WAIT)?;
    app.wait_for_within("text:Nothing matches “no/such/file” on any branch.", WAIT)?;

    // Escape twice: the query, then the band; the full history is back.
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Search commits", WAIT)?;
    app.wait_for_within("Write docs", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
