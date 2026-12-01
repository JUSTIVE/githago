//! Settings ▸ Fetch automatically, headless on a manual clock: with 5
//! minutes chosen, once five minutes pass the shown repository is fetched
//! in the background from its (local, bare) remote, with no error bar.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A bare remote, the clone githago shows (`work`), and another clone.
fn remote_and_clones() -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-auto-fetch-{}", std::process::id()));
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
fn auto_fetch_fetches_the_shown_repository_when_due() -> Result<(), String> {
    let (base, work, other) = remote_and_clones();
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
    app.wait_for_within("work · Not fetched yet", WAIT)?;

    // Someone else pushes; nothing has fetched it yet.
    std::fs::write(other.join("b.txt"), "b").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "--quiet", "-m", "From elsewhere"]);
    git(&other, &["push", "--quiet", "origin", "main"]);
    let pushed = git(&other, &["rev-parse", "HEAD"]);
    let tracking = || git(&work, &["rev-parse", "refs/remotes/origin/main"]);
    app.run_for(Duration::from_secs(60))?;
    assert_ne!(tracking(), pushed, "not due before five minutes");

    // Five minutes after the tab opened, the next check fetches.
    app.fast_forward(Duration::from_mins(5))?;
    app.wait_until("the background fetch", WAIT, |_| tracking() == pushed)?;
    app.wait_for_within("work · Last fetched just now", WAIT)?;
    assert!(!app.screen().matches("role:alert")?, "no error bar");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
