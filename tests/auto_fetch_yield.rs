//! Settings ▸ Fetch automatically gives way: a background fetch from a
//! remote that takes a minute to answer does not hold the user's
//! operations. Staging stops the fetch and runs at once; the stopped fetch
//! leaves no note.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A bare remote, the clone githago shows (`work`), and another clone.
fn remote_and_clones() -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-auto-fetch-yield-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]);
    for clone in ["work", "other"] {
        git(&base, &["clone", "--quiet", "remote.git", clone]);
        git(&base.join(clone), &["config", "user.name", "Test"]);
        git(&base.join(clone), &["config", "user.email", "test@example.com"]);
    }
    let (work, other) = (base.join("work"), base.join("other"));
    std::fs::write(work.join("a.txt"), "a").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "Initial"]);
    git(&work, &["push", "--quiet", "origin", "main"]);
    git(&other, &["pull", "--quiet", "origin", "main"]);
    (base, work, other)
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn a_user_operation_stops_the_background_fetch() -> Result<(), String> {
    let (base, work, _other) = remote_and_clones();
    // The remote answers after a minute.
    git(&work, &["config", "remote.origin.uploadpack", "sleep 60; git-upload-pack"]);
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&work);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Initial", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("role:tab[Git]")?;
    app.press("role:radio[5 minutes]")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;

    std::fs::write(work.join("b.txt"), "b").unwrap();
    app.press("label:Refresh")?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;
    app.fast_forward(Duration::from_mins(5))?;
    app.wait_for_within("· Fetching…", WAIT)?;
    // Nothing is disabled by it, and Stage runs now, not in a minute.
    let started = Instant::now();
    app.press("Stage all")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    assert!(started.elapsed() < Duration::from_secs(30), "{:?}", started.elapsed());
    app.wait_for_gone("· Fetching…", WAIT)?;
    assert!(!app.screen().shows("· Couldn't fetch"), "a stopped fetch leaves no note");
    assert!(!app.screen().matches("role:alert")?, "no error bar");
    assert_eq!(git(&work, &["diff", "--cached", "--name-only"]), "b.txt");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
