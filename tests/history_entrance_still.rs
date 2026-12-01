//! The history's entrance under reduced motion, headless on a manual
//! clock (docs/design/redesign.md §7, #28): nothing moves, every row shows
//! at once.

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
fn reduced_motion_shows_everything_at_once() -> Result<(), String> {
    let base = base("still");
    let dir = repo(&base, "still", 5);
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&dir);
    let mut app = start(true)?;
    app.wait_for_within("Commit 5", WAIT)?;
    let plays = githago::entrance_probe::plays_of(&dir);
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert_eq!(plays[0].rows, 0, "nothing moves: {plays:?}");
    assert!(app.shows("Commit 1"));

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
