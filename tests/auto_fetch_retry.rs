//! Settings ▸ Fetch automatically against a remote that fails: it is
//! tried once per interval, not on every 30 s check, and says so quietly.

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
    let base = std::env::temp_dir().join(format!("githago-auto-fetch-retry-{}", std::process::id()));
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
fn a_failing_remote_is_tried_once_per_interval() -> Result<(), String> {
    let (base, work, _other) = remote_and_clones();
    // The remote refuses, and counts each time it is asked.
    let tries = base.join("tries");
    git(&work, &["config", "remote.origin.uploadpack", &format!("echo x >> '{}'; exit 1", tries.display())]);
    let count = || std::fs::read_to_string(&tries).map_or(0, |s| s.lines().count());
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

    app.fast_forward(Duration::from_mins(5))?;
    app.wait_for_within("· Couldn't fetch", WAIT)?;
    assert_eq!(count(), 1);
    // Four more checks inside the interval: none fetches.
    for _ in 0..4 {
        app.fast_forward(Duration::from_secs(30))?;
        // The clock is manual: git gets real time to be asked, if it were.
        std::thread::sleep(Duration::from_millis(300));
        app.wait(Duration::from_millis(50))?;
    }
    assert_eq!(count(), 1, "not tried again within five minutes");
    app.fast_forward(Duration::from_mins(3))?;
    app.wait_until("the next try", WAIT, |_| count() == 2)?;
    assert!(!app.screen().matches("role:alert")?, "no error bar");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
