//! Settings ▸ Repositories ▸ Remove keeps the keyboard's place: it moves
//! to the next row's Remove, else the previous row's (headless as macOS;
//! Space presses whatever has the keyboard).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn repo(base: &Path, name: &str) -> PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), name).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", &format!("First of {name}")]);
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn remove_moves_the_keyboard_to_the_next_row() -> Result<(), String> {
    let base = std::env::temp_dir().join(format!("githago-settings-remove-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    githago::use_settings_file(base.join("support/settings.json"));
    for name in ["alpha", "beta", "gamma", "delta"] {
        githago::open_repository(repo(&base, name));
    }
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("role:tab[Repositories]")?;
    app.wait_for_within("label:Remove delta", WAIT)?;

    // Remove alpha: the keyboard goes to beta's Remove, so Space removes beta.
    app.press("label:Remove alpha")?;
    app.wait_for_gone("label:Remove alpha", WAIT)?;
    app.press_key("space")?;
    app.wait_for_gone("label:Remove beta", WAIT)?;
    // The keyboard is on gamma's Remove now; from the last row (delta) it
    // goes to the previous one.
    app.press("label:Remove delta")?;
    app.wait_for_gone("label:Remove delta", WAIT)?;
    app.press_key("space")?;
    app.wait_for_gone("label:Remove gamma", WAIT)?;
    app.wait_for_within("No repositories open.", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
