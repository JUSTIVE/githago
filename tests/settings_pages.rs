//! Settings in pages, headless as macOS: a list of pages beside the one
//! shown. Opening Settings shows the page last shown; a press on Git shows
//! the pull strategy and takes Appearance away; with the keyboard on the
//! list, ↓ and ↑ move between pages, stopping at either end.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn scratch() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-settings-pages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("alpha");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), "f").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First of alpha"]);
    (base, dir)
}

const WAIT: Duration = Duration::from_secs(5);

fn selected(app: &Headless, selector: &str) -> Result<bool, String> {
    Ok(app.screen().accessibility_state(selector)?.selected)
}

#[test]
fn settings_pages_remember_the_last_and_move_by_keyboard() -> Result<(), String> {
    let (base, dir) = scratch();
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;

    // First shown: Appearance, a region named by its title, and the list.
    app.press_key("mod+,")?;
    app.wait_for_within("role:region[Appearance]", WAIT)?;
    assert!(app.screen().matches("role:tablist[Settings pages]")?);
    for page in ["Appearance", "Repositories", "Git", "GitHub", "Shortcuts"] {
        assert!(app.screen().matches(&format!("role:tab[{page}]"))?, "{page} in the list");
    }
    assert!(selected(&app, "role:tab[Appearance]")?);
    assert!(app.screen().matches("role:radiogroup[Appearance]")?);
    assert!(!app.screen().matches("role:radiogroup[Pull]")?, "one page at a time");

    // Git: the pull strategy, and Appearance gone.
    app.press("role:tab[Git]")?;
    app.wait_for_within("role:radiogroup[Pull]", WAIT)?;
    app.wait_for_within("role:region[Git]", WAIT)?;
    app.wait_for_gone("role:radiogroup[Appearance]", WAIT)?;
    assert!(app.screen().matches("role:radio[Fast-forward only]")?);
    assert!(selected(&app, "role:tab[Git]")?);
    assert!(!selected(&app, "role:tab[Appearance]")?);

    // Closed and opened again: the last page, Git.
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.wait_for_within("role:radiogroup[Pull]", WAIT)?;
    assert!(!app.screen().matches("role:radiogroup[Appearance]")?);

    // The keyboard is on the list's Git row: ↓ moves to GitHub, then to
    // Shortcuts, and stops there; ↑ goes back up.
    app.wait(Duration::from_millis(300))?;
    app.press_key("down")?;
    app.wait_for_within("role:region[GitHub]", WAIT)?;
    app.wait_for_gone("role:radiogroup[Pull]", WAIT)?;
    assert!(selected(&app, "role:tab[GitHub]")?);
    app.press_key("down")?;
    app.wait_for_within("role:region[Shortcuts]", WAIT)?;
    assert!(selected(&app, "role:tab[Shortcuts]")?);
    app.press_key("down")?;
    app.wait(Duration::from_millis(200))?;
    assert!(app.screen().matches("role:region[Shortcuts]")?, "the last page stays");
    app.press_key("up")?;
    app.wait_for_within("role:region[GitHub]", WAIT)?;
    app.press_key("up")?;
    app.wait_for_within("role:region[Git]", WAIT)?;
    app.press_key("up")?;
    app.wait_for_within("role:region[Repositories]", WAIT)?;
    assert!(app.screen().matches("label:Remove alpha")?);

    // Tab goes from the list into the page.
    app.press_key("up")?;
    app.wait_for_within("role:region[Appearance]", WAIT)?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("tab")?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("right")?;
    app.wait_until("Light chosen", WAIT, |s| {
        matches!(s.accessibility_state("role:radio[Light]").map(|a| a.checked), Ok(Some(nsh_core::Checked::True)))
    })?;
    assert!(app.screen().matches("role:region[Appearance]")?, "the arrows in the page leave the list alone");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
