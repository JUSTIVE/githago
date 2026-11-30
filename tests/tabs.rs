//! The repository tabs, headless: two repositories open, switched by a
//! press and by ⌘1 / ⌘2, then closed down to the empty window.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository named `name` with one commit, `subject`.
fn repo(name: &str, subject: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-tabs-{}", std::process::id())).join(name);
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
fn tabs_switch_and_close() -> Result<(), String> {
    let alpha = repo("alpha", "First of alpha");
    let beta = repo("beta", "First of beta");
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;

    // The first tab is shown; both are listed.
    app.wait_for_within("First of alpha", WAIT)?;
    assert!(app.screen().matches("label:beta")?);
    assert!(!app.screen().shows("First of beta"));

    app.press("label:beta")?;
    app.wait_for_within("First of beta", WAIT)?;
    app.wait_for_gone("First of alpha", WAIT)?;

    app.press_key("mod+1")?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.press_key("mod+2")?;
    app.wait_for_within("First of beta", WAIT)?;

    // Closing the shown tab shows the one before it.
    app.press("label:Close repository >> nth=1")?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.wait_for_gone("label:beta", WAIT)?;

    app.press("label:Close repository")?;
    app.wait_for_within("No repository open", WAIT)?;

    let _ = std::fs::remove_dir_all(alpha.parent().unwrap());
    Ok(())
}
