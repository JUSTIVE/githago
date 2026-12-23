//! Settings ▸ Fetch automatically per repository, not per tab
//! (specs/AutoFetchReopen.tla): a tab closed while its Pull runs leaves
//! git running; the folder opened again is a new tab, and its background
//! fetch waits for that Pull to end rather than run beside it.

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

/// A bare remote, its clone githago shows (`work`), and a second
/// repository (`plain`) to keep a tab open while `work`'s is closed.
fn repositories() -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-auto-fetch-reopen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]);
    git(&base, &["clone", "--quiet", "remote.git", "work"]);
    let (work, plain) = (base.join("work"), base.join("plain"));
    std::fs::create_dir_all(&plain).unwrap();
    git(&plain, &["init", "--quiet", "-b", "main"]);
    for dir in [&work, &plain] {
        git(dir, &["config", "user.name", "Test"]);
        git(dir, &["config", "user.email", "test@example.com"]);
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        git(dir, &["add", "."]);
    }
    git(&work, &["commit", "--quiet", "-m", "Initial of work"]);
    git(&work, &["push", "--quiet", "-u", "origin", "main"]);
    git(&plain, &["commit", "--quiet", "-m", "Initial of plain"]);
    (base, work, plain)
}

const WAIT: Duration = Duration::from_secs(10);
/// How long the remote takes to answer while `slow` exists.
const SLOW: Duration = Duration::from_secs(6);

#[test]
fn a_reopened_tab_waits_for_the_closed_tabs_git() -> Result<(), String> {
    let (base, work, plain) = repositories();
    let slow = base.join("slow");
    git(
        &work,
        &["config", "remote.origin.uploadpack", &format!("test -f '{}' && sleep {}; git-upload-pack", slow.display(), SLOW.as_secs())],
    );
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&work);
    githago::open_repository(&plain);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.on_open_dialog(vec![work.clone()])?;
    app.wait_for_within("Initial of work", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("role:tab[Git]")?;
    app.press("role:radio[5 minutes]")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;

    // work's Pull runs against the slow remote; its tab is closed and the
    // folder opened again while git still runs.
    std::fs::write(&slow, "").unwrap();
    let pulled = Instant::now();
    app.press("label:Pull")?;
    app.press_key("mod+w")?;
    app.wait_for_within("Initial of plain", WAIT)?;
    // Open repository lists the recent ones first; the folder picker is
    // its Choose folder….
    app.press("role:button[Open repository]")?;
    app.wait_for_within("label:Choose folder…", WAIT)?;
    app.press("label:Choose folder…")?;
    app.wait_for_within("Initial of work", WAIT)?;

    // The new tab's fetch is due, but the closed tab's Pull still runs:
    // no background fetch starts.
    app.fast_forward(Duration::from_mins(5))?;
    app.run_for(Duration::from_millis(300))?;
    assert!(pulled.elapsed() < SLOW, "the Pull ended before the check ({:?}): nothing was checked", pulled.elapsed());
    assert!(!app.screen().shows("· Fetching…"), "a background fetch started beside the closed tab's Pull");

    // Once the Pull has ended, the next check fetches.
    std::fs::remove_file(&slow).unwrap();
    std::thread::sleep(SLOW.saturating_sub(pulled.elapsed()) + Duration::from_secs(1));
    app.run_for(Duration::from_millis(300))?;
    let fetched = || std::fs::metadata(work.join(".git/FETCH_HEAD")).and_then(|m| m.modified()).ok();
    let before = fetched();
    app.fast_forward(Duration::from_mins(5))?;
    app.wait_until("the background fetch", WAIT, move |_| fetched() != before)?;
    app.wait_for_gone("· Fetching…", WAIT)?;
    assert!(!app.screen().matches("role:alert")?, "no error bar");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
