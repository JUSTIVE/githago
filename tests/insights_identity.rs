//! The Insights page merges an author's names by e-mail, and pressing
//! their row lists every one of those commits, headless: one e-mail under
//! two names (and two cases) counts as one contributor, the history's
//! search then counts as many commits as the row, and an author whose
//! name only starts the same is left out.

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

/// A commit by `name <email>`, `days` ago.
fn commit(dir: &Path, name: &str, email: &str, days: i64, message: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let when = format!("{} +0000", now - days * 86_400);
    std::fs::write(dir.join(format!("{message}.txt")), message).unwrap();
    git(dir, &["add", "."], &[]);
    let env = [
        ("GIT_AUTHOR_NAME", name.to_owned()),
        ("GIT_AUTHOR_EMAIL", email.to_owned()),
        ("GIT_COMMITTER_NAME", name.to_owned()),
        ("GIT_COMMITTER_EMAIL", email.to_owned()),
        ("GIT_AUTHOR_DATE", when.clone()),
        ("GIT_COMMITTER_DATE", when),
    ];
    git(dir, &["commit", "--quiet", "-m", message], &env);
}

/// Oldest first: Ann (ann@example.com), Annabel, then Ann Lee twice
/// (once as ANN@example.com): 4 commits, Ann Lee's row 3 of them.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-insights-identity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"], &[]);
    commit(&dir, "Ann", "ann@example.com", 40, "Early work");
    commit(&dir, "Annabel", "annabel@example.com", 30, "Another idea");
    commit(&dir, "Ann Lee", "ANN@example.com", 20, "Polish it");
    commit(&dir, "Ann Lee", "ann@example.com", 10, "Ship it");
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn an_authors_row_lists_every_commit_under_their_email() -> Result<(), String> {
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

    app.press_key("mod+shift+i")?;
    app.wait_for_within("id:insights", WAIT)?;
    app.wait_for_within("label:Contributors, 2", WAIT)?;
    assert!(app.screen().matches("label:/^Ann Lee, 3 commits, 75 percent/")?, "the two names are one row, named by the newest");
    assert!(app.screen().matches("label:/^Annabel, 1 commit, 25 percent/")?);

    app.press("label:/^Ann Lee, 3 commits/")?;
    app.wait_for_gone("id:insights", WAIT)?;
    app.wait_for_within("label:Search commits", WAIT)?;
    app.wait_for_within("text:/ \\/ 3$/", WAIT)?;
    app.wait_until("every commit under the e-mail lit, Annabel's left out", WAIT, |s| {
        s.count("label:/, matches search/").is_ok_and(|n| n == 3)
            && s.shows("Another idea")
            && !s.matches("label:/^Another idea, .*matches search/").unwrap_or(true)
    })?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
