//! The Insights page of a repository with no commit, headless
//! (docs/design/insights.md): it says so.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const WAIT: Duration = Duration::from_secs(10);

/// A repository with no commit says so.
#[test]
fn insights_of_an_empty_repository() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("githago-insights-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("No commits yet", WAIT)?;
    app.press_key("mod+shift+i")?;
    app.wait_for_within("id:insights", WAIT)?;
    app.wait_for_within("Statistics show once the repository has a commit.", WAIT)?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
