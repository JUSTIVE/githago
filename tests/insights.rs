//! The Insights page, headless (docs/design/insights.md): opened from the
//! dock's More menu, it shows the totals of a scratch repository of known
//! commits and authors; the range and scope switch them (from the
//! session's cache the second time); a read held while a newer choice is
//! made never lands over it; an author pressed opens the history's search
//! filtered to them; ⇧⌘I and Escape open and close it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str], env: &[(&str, String)]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).envs(env.iter().map(|(k, v)| (*k, v.as_str()))).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A commit by `author`, `days` ago.
fn commit(dir: &Path, author: &str, days: i64, message: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let when = format!("{} +0000", now - days * 86_400);
    std::fs::write(dir.join(format!("{message}.txt")), message).unwrap();
    git(dir, &["add", "."], &[]);
    let email = format!("{}@example.com", author.to_lowercase());
    let env = [
        ("GIT_AUTHOR_NAME", author.to_owned()),
        ("GIT_AUTHOR_EMAIL", email.clone()),
        ("GIT_COMMITTER_NAME", author.to_owned()),
        ("GIT_COMMITTER_EMAIL", email),
        ("GIT_AUTHOR_DATE", when.clone()),
        ("GIT_COMMITTER_DATE", when),
    ];
    git(dir, &["commit", "--quiet", "-m", message], &env);
}

/// On main, oldest first: Alice 400 days ago, Bob 100, then Alice 20,
/// Bob 10 and Alice 2 days ago (5 commits, 3 in 30 days, 4 in a year).
/// On `side`, one more by Carol.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-insights-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"], &[]);
    commit(&dir, "Alice", 400, "Start");
    commit(&dir, "Bob", 100, "Add parser");
    commit(&dir, "Alice", 20, "Fix parser");
    git(&dir, &["branch", "side"], &[]);
    commit(&dir, "Bob", 10, "Write docs");
    commit(&dir, "Alice", 2, "Ship it");
    git(&dir, &["checkout", "--quiet", "side"], &[]);
    commit(&dir, "Carol", 5, "Try a side idea");
    git(&dir, &["checkout", "--quiet", "main"], &[]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

fn totals(app: &mut Headless, commits: usize, people: usize) -> Result<(), String> {
    app.wait_until(&format!("{commits} commits by {people}"), WAIT, |s| {
        s.matches(&format!("label:Commits, {commits}")).unwrap_or(false)
            && s.matches(&format!("label:Contributors, {people}")).unwrap_or(false)
    })
}

fn choose_more(app: &mut Headless, item: &str) -> Result<(), String> {
    app.press("label:More actions")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            return app.choose_menu_item(item);
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err("More did not open its menu".into())
}

#[test]
fn insights_totals_ranges_and_authors() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Ship it", WAIT)?;

    // The dock's More ▸ Insights: the page in the history's place.
    choose_more(&mut app, "Insights")?;
    app.wait_for_within("id:insights", WAIT)?;
    totals(&mut app, 5, 2)?;
    // The repository's branches and tags are a section of their own now.
    assert!(app.screen().matches("label:Local branches, 2")?);
    assert!(app.screen().matches("label:Tags, 0")?);
    assert!(!app.screen().matches("label:Branches, 2")?, "no longer among the totals");
    // A tag at HEAD changes no commit key, and the page still shows it:
    // the section is of the refs as they are now.
    git(&dir, &["tag", "v1"], &[]);
    app.wait_for_within("label:Tags, 1", WAIT)?;
    git(&dir, &["branch", "-m", "side", "wing"], &[]);
    app.wait_for_within("label:/^wing, last commit /", WAIT)?;
    assert!(!app.screen().matches("label:/^side, last commit /")?);
    assert!(app.screen().selected("label:Insights")?, "the toolbar's toggle is selected while the page shows");
    assert!(app.screen().matches("label:Merges, 0, 0 percent")?);
    // The lines are counted after the commit numbers, and land together:
    // one line each in five files, none removed.
    app.wait_until("lines counted", WAIT, |s| {
        s.matches("label:Lines added, 5").unwrap_or(false)
            && s.matches("label:Lines removed, 0").unwrap_or(false)
            && s.matches("label:Files changed, 5").unwrap_or(false)
    })?;
    assert!(app.screen().matches("label:/^Most changed/")?);
    assert!(app.screen().matches("label:/^Ship it\\.txt, 1 commit, plus 1 minus 0 lines\\. Show its history/")?);
    assert!(app.screen().matches("label:/^Alice, 3 commits, 60 percent, plus 3 minus 0 lines, from /")?);
    assert!(app.screen().selected("label:All time")?, "All time is chosen");
    assert!(app.screen().selected("label:Current branch")?);
    assert!(!app.screen().selected("label:30 days")?);
    assert!(app.screen().matches("label:Range")?, "the range is one radio group");
    // The charts say what they show.
    assert!(app.screen().matches("label:/^Commits over time\\. 5 commits over \\d+ months/")?);
    assert!(app.screen().matches("label:/^Activity by weekday and hour\\. Most commits are made on /")?);
    assert!(app.screen().matches("label:/^Alice, 3 commits, 60 percent/")?);
    assert!(app.screen().matches("label:/^Bob, 2 commits, 40 percent/")?);
    assert!(!app.screen().shows("Ship it"), "the history is hidden under the page");

    // The range: 30 days, then a year, then all time again (cached).
    app.press("label:30 days")?;
    totals(&mut app, 3, 2)?;
    assert!(app.screen().selected("label:30 days")?);
    assert!(!app.screen().selected("label:All time")?);
    assert!(app.screen().matches("label:/^Commits over time\\. 3 commits over \\d+ weeks/")?);
    app.press("label:1 year")?;
    totals(&mut app, 4, 2)?;
    app.press("label:All time")?;
    totals(&mut app, 5, 2)?;

    // A read held while the scope changes back: only the newest lands.
    let held = githago::insights_hold::hold_next();
    app.press("label:All branches")?;
    held.wait_read(WAIT)?;
    app.press("label:Current branch")?;
    totals(&mut app, 5, 2)?;
    held.release();
    app.wait(Duration::from_millis(400))?;
    totals(&mut app, 5, 2)?;
    assert!(app.screen().selected("label:Current branch")?);

    // All branches counts Carol's commit on `side`.
    app.press("label:All branches")?;
    totals(&mut app, 6, 3)?;

    // An author pressed: the history's search lights their commits, in the
    // whole history.
    app.press("label:/^Alice, 3 commits/")?;
    app.wait_for_gone("id:insights", WAIT)?;
    app.wait_for_within("label:Search commits", WAIT)?;
    app.wait_for_within("text:/ \\/ 3$/", WAIT)?;
    app.wait_until("Alice's commits lit", WAIT, |s| {
        s.shows("Ship it")
            && s.shows("Start")
            && s.shows("Write docs")
            && s.count("label:/, matches search/").is_ok_and(|n| n == 3)
            && !s.matches("label:/^Write docs, .*matches search/").unwrap_or(true)
    })?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Search commits", WAIT)?;

    // ⇧⌘I opens it again (as it was left), Escape closes it.
    app.press_key("mod+shift+i")?;
    app.wait_for_within("id:insights", WAIT)?;
    totals(&mut app, 6, 3)?;
    app.press_key("escape")?;
    app.wait_for_gone("id:insights", WAIT)?;
    app.wait_for_within("Write docs", WAIT)?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
