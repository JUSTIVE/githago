//! The history's entrance on the first read, headless on a manual clock
//! (docs/design/redesign.md §7, #28): it covers the rows in view (not the
//! ones below the fold), starts at 0 and is at rest within 500 ms; a
//! refresh or a tab switch does not play it again
//! (`history_entrance_still.rs`: reduced motion).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository `name` with `n` commits, `Commit 1` to `Commit n`, and a
/// change in the work tree (so the work in progress leads).
fn repo(base: &Path, name: &str, n: usize) -> PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for i in 1..=n {
        std::fs::write(dir.join("f.txt"), i.to_string()).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("Commit {i}")]);
    }
    std::fs::write(dir.join("f.txt"), "changed").unwrap();
    dir
}

fn base(test: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("githago-entrance-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn start(reduce_motion: bool) -> Result<Headless, String> {
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { reduce_motion, ..Environment::default() },
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn the_first_read_draws_in_once() -> Result<(), String> {
    let base = base("once");
    let alpha = repo(&base, "alpha", 60);
    let beta = repo(&base, "beta", 3);
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    let mut app = start(false)?;
    app.wait_for_within("Commit 60", WAIT)?;

    // One entrance, over the rows in view: more than the old wave's ten,
    // fewer than the 61 rows (the work in progress and 60 commits).
    let plays = githago::entrance_probe::plays_of(&alpha);
    assert_eq!(plays.len(), 1, "{plays:?}");
    let play = plays[0];
    assert!(play.rows > 10 && play.rows < 61, "the rows in view: {play:?}");
    app.run_for(Duration::from_millis(500))?;
    let play = githago::entrance_probe::plays_of(&alpha)[0];
    assert!(play.start.is_some_and(|t| t < 0.1), "it starts with nothing drawn: {play:?}");
    assert_eq!(play.end, Some(1.0), "at rest: {play:?}");
    assert!(play.ran_ms.is_some_and(|ms| ms <= 500.0), "within 500 ms: {play:?}");

    // A refresh reads again and plays nothing.
    app.press("label:Refresh")?;
    app.run_for(Duration::from_millis(500))?;
    app.wait_for_within("Commit 60", WAIT)?;
    assert_eq!(githago::entrance_probe::plays_of(&alpha).len(), 1, "a refresh plays nothing");

    // Another tab's first read is its own; coming back plays nothing.
    app.press("label:beta")?;
    app.wait_for_within("Commit 3", WAIT)?;
    app.run_for(Duration::from_millis(500))?;
    let plays = githago::entrance_probe::plays_of(&beta);
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert_eq!(plays[0].rows, 4, "no more rows than there are: {plays:?}");
    app.press_key("mod+1")?;
    app.wait_for_within("Commit 60", WAIT)?;
    app.run_for(Duration::from_millis(500))?;
    assert_eq!(githago::entrance_probe::plays_of(&alpha).len(), 1, "a tab switch plays nothing");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
