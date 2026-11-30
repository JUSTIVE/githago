//! A tab whose folder could not be read has no root yet. Push from the
//! menu bar's shortcut must not run: `git -C ""` would push whatever
//! repository githago's own working directory is in.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git").arg("-C").arg(dir).args(args).output().unwrap()
}

#[test]
fn an_unread_repository_runs_nothing_in_the_working_directory() -> Result<(), String> {
    let base = std::env::temp_dir().join(format!("githago-unread-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("not-a-repository")).unwrap();
    // The process's working directory: a repository with a commit to push.
    assert!(git(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]).status.success());
    assert!(git(&base, &["clone", "--quiet", "remote.git", "decoy"]).status.success());
    let decoy = base.join("decoy");
    std::fs::write(decoy.join("a.txt"), "a").unwrap();
    for args in [&["add", "."][..], &["-c", "user.name=T", "-c", "user.email=t@example.com", "commit", "--quiet", "-m", "Decoy"]] {
        assert!(git(&decoy, args).status.success());
    }
    std::env::set_current_dir(&decoy).unwrap();

    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(base.join("not-a-repository"));
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Couldn't read this repository", Duration::from_secs(10))?;

    app.press_key("mod+p")?;
    for _ in 0..40 {
        app.wait(Duration::from_millis(50))?;
    }

    let pushed = git(&base.join("remote.git"), &["rev-parse", "--verify", "--quiet", "refs/heads/main"]);
    assert!(!pushed.status.success(), "Push ran in the working directory");
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
