//! Tabs reopened at launch read nothing until shown, headless: three
//! repositories open, the first shown. The other two run no git (nor gh)
//! until each is shown, by a press or as the tab shown after a close
//! (specs/LazyTabs.tla).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use githago::probe::runs_in;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository named `name` with one commit, `subject`.
fn repo(name: &str, subject: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-lazy-{}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), name).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", subject]);
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn hidden_tabs_run_no_git_until_shown() -> Result<(), String> {
    let alpha = repo("alpha", "First of alpha");
    let beta = repo("beta", "First of beta");
    let gamma = repo("gamma", "First of gamma");
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    githago::open_repository(&gamma);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;

    // The shown tab reads; the others are listed by name, and run nothing.
    app.wait_for_within("First of alpha", WAIT)?;
    app.wait(Duration::from_secs(1))?;
    assert!(runs_in(&alpha) > 0, "the shown tab read its repository");
    assert!(app.screen().matches("label:beta")?);
    assert!(app.screen().matches("label:gamma")?);
    assert_eq!(runs_in(&beta), 0, "a hidden tab runs no git");
    assert_eq!(runs_in(&gamma), 0, "a hidden tab runs no git");

    // Shown by a press, it reads.
    app.press("label:beta")?;
    app.wait_for_within("First of beta", WAIT)?;
    assert!(runs_in(&beta) > 0);
    assert_eq!(runs_in(&gamma), 0, "still hidden");

    // Closing the shown tab shows the next one, never shown before: it reads.
    app.press("label:Close repository >> nth=1")?;
    app.wait_for_within("First of gamma", WAIT)?;
    assert!(runs_in(&gamma) > 0);

    drop(app);
    let _ = std::fs::remove_dir_all(alpha.parent().unwrap());
    Ok(())
}
