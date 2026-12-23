//! The history search, headless (docs/design/search-highlight.md;
//! specs/HistorySearch.tla): by message, author, id and path in one field,
//! lighting the matches in a history that keeps every row; the selection
//! on the first match; ↩, ⇧↩, ⌘G and ⇧⌘G stepping and wrapping, the count
//! `n / N`; Escape clears the highlights, then closes the band.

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
/// Every commit row of the history.
const ROWS: &str = "label:/, commit [0-9a-f]{7}/";
/// The rows the search lights.
const LIT: &str = "label:/, matches search/";

fn retype(app: &mut Headless, text: &str) -> Result<(), String> {
    app.clear(FIELD)?;
    app.type_text(FIELD, text)
}

fn row(summary: &str) -> String {
    format!("label:/^{summary}, /")
}

/// Waits until `summary`'s row is the selected one.
fn selected(app: &mut Headless, summary: &str) -> Result<(), String> {
    let at = row(summary);
    app.wait_until(&format!("{summary} selected"), WAIT, |s| s.accessibility_state(&at).is_ok_and(|a| a.selected))
}

/// Waits until the lit rows are exactly `summaries`, with every row of the
/// history still listed.
fn lit(app: &mut Headless, summaries: &[&str]) -> Result<(), String> {
    app.wait_until(&format!("lit {summaries:?}"), WAIT, |s| {
        s.count(LIT).is_ok_and(|n| n == summaries.len())
            && summaries.iter().all(|m| s.matches(&format!("label:/^{m}, .*matches search/")).unwrap_or(false))
    })?;
    assert_eq!(app.screen().count(ROWS)?, 4, "the history lost rows: {:?}", app.screen().texts());
    Ok(())
}

#[test]
fn search_lights_by_message_author_sha_and_path_and_keeps_every_row() -> Result<(), String> {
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
    assert_eq!(app.screen().count(ROWS)?, 4);

    // ⌘F opens the band: one field and no chips, the count absent, the
    // arrows dimmed.
    app.press_key("mod+f")?;
    app.wait_for_within(FIELD, WAIT)?;
    assert!(!app.screen().matches("label:/^Branches: /")?, "the branch chip is gone");
    assert!(!app.screen().matches("label:/^Author: /")?, "the author chip is gone");
    assert!(!app.screen().enabled("label:Next match")? && !app.screen().enabled("label:Previous match")?);
    assert_eq!(app.screen().count(LIT)?, 0);

    // Message, ignoring case: two commits lit, all four rows kept, the
    // selection on the first match below the top.
    app.type_text(FIELD, "FIX")?;
    app.wait_for_within("text:1 / 2", WAIT)?;
    lit(&mut app, &["Fix cache again", "Fix cache bug"])?;
    assert!(app.screen().shows("Write docs"));
    selected(&mut app, "Fix cache again")?;
    assert!(app.screen().enabled("label:Next match")?);

    // ↩ goes to the next, with the keyboard staying in the field; after the
    // last it wraps; ⇧↩ goes back and wraps the other way.
    app.press_key("enter")?;
    app.wait_for_within("text:2 / 2", WAIT)?;
    selected(&mut app, "Fix cache bug")?;
    app.press_key("enter")?;
    app.wait_for_within("text:1 / 2", WAIT)?;
    selected(&mut app, "Fix cache again")?;
    app.press_key("shift+enter")?;
    app.wait_for_within("text:2 / 2", WAIT)?;
    selected(&mut app, "Fix cache bug")?;
    app.press_key("shift+enter")?;
    app.wait_for_within("text:1 / 2", WAIT)?;
    // The arrows do the same.
    app.press("label:Next match")?;
    app.wait_for_within("text:2 / 2", WAIT)?;
    app.press("label:Previous match")?;
    app.wait_for_within("text:1 / 2", WAIT)?;

    // ⌘G and ⇧⌘G from the list: from a row that is no match, the next one
    // below it and the previous one above it.
    app.press(&row("Write docs"))?;
    assert_eq!(app.screen().count("text:/ \\/ 2$/")?, 0, "a non-match is no current match");
    app.wait_for_within("text:2 matches", WAIT)?;
    app.press_key("mod+g")?;
    selected(&mut app, "Fix cache again")?;
    app.press_key("mod+g")?;
    selected(&mut app, "Fix cache bug")?;
    app.press_key("shift+mod+g")?;
    selected(&mut app, "Fix cache again")?;

    // Escape clears the highlights and keeps the band and the selection;
    // the history is whole.
    app.press_key("escape")?;
    lit(&mut app, &[])?;
    assert!(app.screen().matches(FIELD)?);
    selected(&mut app, "Fix cache again")?;

    // Part of an id, from the middle, in any case: the id column shows `…`
    // and the match, and the commit is the only match.
    let id = git(&dir, &["rev-parse", "HEAD~2"]).trim().to_owned();
    retype(&mut app, &id[15..22].to_ascii_uppercase())?;
    app.wait_for_within("text:1 / 1", WAIT)?;
    lit(&mut app, &["Fix cache bug"])?;
    assert!(app.screen().shows("Write docs"));
    assert!(app.screen().shows(&format!("…{}", &id[16..22])), "{:?}", app.screen().texts());
    assert!(app.screen().matches("label:/sha contains /")?);
    // A pasted whole id is that commit alone, at once.
    let whole = git(&dir, &["rev-parse", "HEAD~3"]).trim().to_owned();
    retype(&mut app, &whole)?;
    app.wait_for_within("text:1 / 1", WAIT)?;
    lit(&mut app, &["Add readme"])?;
    selected(&mut app, "Add readme")?;
    // Nothing matches an id, a message, an author nor a path: nothing lit,
    // the history unchanged, the arrows dimmed.
    retype(&mut app, "0123456789abcdef")?;
    app.wait_for_within("text:No matches", WAIT)?;
    lit(&mut app, &[])?;
    assert!(!app.screen().enabled("label:Next match")?);
    app.press_key("escape")?;

    // Author, in the same field: Bob's commits lit, the others kept.
    retype(&mut app, "bob")?;
    app.wait_for_within("text:/ \\/ 2$/", WAIT)?;
    lit(&mut app, &["Write docs", "Fix cache bug"])?;
    assert!(app.screen().matches("label:/author matches/")?);
    assert!(app.screen().shows("Add readme"));

    // A path, ignoring case: the commits that changed it.
    retype(&mut app, "SRC/cache.rs")?;
    app.wait_for_within("text:/ \\/ 2$/", WAIT)?;
    lit(&mut app, &["Fix cache again", "Fix cache bug"])?;
    // Not a path in the repository: only the other halves answer, no error.
    retype(&mut app, "../x")?;
    app.wait_for_within("text:No matches", WAIT)?;
    assert!(!app.screen().shows("Search failed"));
    lit(&mut app, &[])?;

    // Escape twice: the query, then the band; the last current match stays
    // selected, with nothing lit.
    retype(&mut app, "fix")?;
    app.wait_for_within("text:1 / 2", WAIT)?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone(FIELD, WAIT)?;
    app.wait_for_within("Write docs", WAIT)?;
    lit(&mut app, &[])?;
    selected(&mut app, "Fix cache again")?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
