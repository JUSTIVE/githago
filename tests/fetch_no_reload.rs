//! A background fetch that brings nothing new reads nothing again,
//! headless on a manual clock: with 5 minutes chosen, the first fetch
//! finds the remote as it was and the repository is not read after it;
//! once someone else pushes, the next fetch moves a ref and the history
//! is read again, showing the new commit; a fetch made outside githago
//! (a terminal) is shown by the next background fetch, though that fetch
//! itself moves nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use githago::probe::loads_of;
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A bare remote, the clone githago shows (`work`), and another clone.
fn remote_and_clones() -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-fetch-no-reload-{}", std::process::id()));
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
fn a_fetch_that_changed_nothing_reads_nothing() -> Result<(), String> {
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
    // Past the watcher's first status check (every 5 s in front), which
    // may repair the index left stale by the clone and read once.
    app.run_for(Duration::from_secs(6))?;
    let loads = loads_of(&work);

    // Nothing new on the remote: the fetch runs, the repository is not read.
    app.fast_forward(Duration::from_mins(5))?;
    app.wait_for_within("work · Last fetched just now", WAIT)?;
    app.run_for(Duration::from_secs(2))?;
    assert_eq!(loads_of(&work), loads, "no read after a fetch that moved no ref");

    // Someone else pushes: the next fetch moves origin/main and reads again.
    std::fs::write(other.join("b.txt"), "b").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "--quiet", "-m", "From elsewhere"]);
    git(&other, &["push", "--quiet", "origin", "main"]);
    app.fast_forward(Duration::from_mins(5))?;
    app.wait_until("a read after the fetch", WAIT, |_| loads_of(&work) > loads)?;
    app.press_key("escape")?;
    app.wait_for_within("From elsewhere", WAIT)?;
    assert!(!app.screen().matches("role:alert")?, "no error bar");

    // Someone pushes and a terminal fetches before githago does: githago's
    // fetch moves nothing itself, but the refs differ from those shown, so
    // it reads again (specs/FetchNoReload.tla, `Fresh`).
    let loads = loads_of(&work);
    std::fs::write(other.join("c.txt"), "c").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "--quiet", "-m", "Fetched in a terminal"]);
    git(&other, &["push", "--quiet", "origin", "main"]);
    git(&work, &["fetch", "--quiet", "origin"]);
    app.fast_forward(Duration::from_mins(5))?;
    app.wait_until("a read after a fetch made elsewhere", WAIT, |_| loads_of(&work) > loads)?;
    app.wait_for_within("Fetched in a terminal", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
