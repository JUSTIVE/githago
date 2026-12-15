//! The Insights toggle in the toolbar and the charts' datum tips, headless
//! (docs/design/insights-2.md).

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

fn start(dir: &Path) -> Result<Headless, String> {
    githago::open_repository(dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Ship it", WAIT)?;
    Ok(app)
}

/// The toolbar's Insights toggle opens and closes the page and shows it
/// selected; a bar or a heatmap cell under the pointer shows its tip (the
/// keyboard's steps are unit tests in `ui::charts`).
#[test]
fn the_toolbar_toggle_and_the_datum_tips() -> Result<(), String> {
    let dir = repo();
    let mut app = start(&dir)?;
    assert!(!app.screen().selected("label:Insights")?, "at rest");
    app.press("label:Insights")?;
    app.wait_for_within("id:insights", WAIT)?;
    assert!(app.screen().selected("label:Insights")?, "selected while the page shows");
    app.wait_until("the numbers", WAIT, |s| s.matches("label:Commits, 5").unwrap_or(false))?;

    // A bar under the pointer: its tip, with its week and commits.
    app.hover("label:/^Commits over time\\./")?;
    app.wait_for_within("id:datum-tip", WAIT)?;
    assert!(app.screen().matches("text:/^(Week of \\d|[A-Z][a-z]+ \\d{4})/")?, "the tip says its week or month");
    assert!(app.screen().matches("text:/^(\\d+ commits?|No commits)$/")?, "and its commits");
    // A heatmap cell: its weekday and hour.
    app.hover("label:Activity by weekday and hour")?;
    app.wait_for_within("text:/^[A-Z][a-z]+days, \\d+:00–\\d+:00$/", WAIT)?;
    app.hover("label:Insights")?;
    app.wait_for_gone("id:datum-tip", WAIT)?;

    // Pressing the toggle again closes the page and it returns to rest.
    app.press("label:Insights")?;
    app.wait_for_gone("id:insights", WAIT)?;
    assert!(!app.screen().selected("label:Insights")?);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
