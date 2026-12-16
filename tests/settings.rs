//! Settings, headless as macOS (so the menu bar is set and its shortcuts
//! choose its items): ⌘, (the githago ▸ Settings… item's shortcut, which
//! nothing else binds) opens it with the keyboard on its list of pages,
//! and Tab goes into the Appearance choice; Dark and Light switch the window live; the pull strategy is
//! saved to a temporary settings file and read back by the next launch;
//! Escape, ⌘W, Close settings and a tab press leave, and the hidden
//! repository's Escape does nothing meanwhile.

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
    let base = std::env::temp_dir().join(format!("githago-settings-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("alpha");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), "f").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First of alpha"]);
    (base.clone(), dir)
}

const WAIT: Duration = Duration::from_secs(5);
const DARK: u32 = 0x1616_18ff;

fn start() -> Result<Headless, String> {
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

fn checked(app: &Headless, selector: &str) -> Result<bool, String> {
    Ok(matches!(app.screen().accessibility_state(selector)?.checked, Some(nsh_core::Checked::True)))
}

fn page_background(app: &Headless) -> Result<Option<u32>, String> {
    Ok(app.screen().view_style("role:group[Settings]")?.and_then(|s| s.background_color))
}

fn wait_for_file(app: &mut Headless, file: &Path, has: &str) -> Result<(), String> {
    let want = has.to_owned();
    let file = file.to_owned();
    app.wait_until(&format!("settings.json with {has}"), WAIT, move |_| std::fs::read_to_string(&file).is_ok_and(|t| t.contains(&want)))
}

#[test]
fn settings_open_switch_save_and_close() -> Result<(), String> {
    let (base, dir) = scratch();
    let file = base.join("support/settings.json");
    githago::use_settings_file(&file);
    githago::open_repository(&dir);
    let mut app = start()?;
    app.wait_for_within("First of alpha", WAIT)?;
    // A commit selected, to see that the hidden repository keeps it.
    app.press("text:First of alpha >> nth=0")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;

    // ⌘, opens Settings over the repository, which is hidden under it.
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.wait_for_gone("label:Copy commit sha", WAIT)?;
    for selector in ["role:radiogroup[Appearance]", "role:radio[Light]", "role:radio[Dark]", "role:radio[System]"] {
        assert!(app.screen().matches(selector)?, "{selector}");
    }
    // The global accent is gone: each repository has its own, under
    // Repositories (docs/design/repo-accent-and-sidebar-width.md).
    assert!(!app.screen().matches("role:radiogroup[Accent]")? && !app.screen().matches("role:radio[Teal]")?, "no Accent setting");
    assert!(checked(&app, "role:radio[System]")?, "System is the default");
    app.press("role:tab[Repositories]")?;
    app.wait_for_within("label:Remove alpha", WAIT)?;
    assert!(app.screen().matches("role:switch[Reopen repositories at launch]")?);
    assert!(app.screen().matches("label:Reveal alpha in Finder")?);
    assert!(app.screen().matches("text:Open repository…")?);
    app.press("role:tab[Git]")?;
    app.wait_for_within("role:radio[5 minutes]", WAIT)?;
    assert!(checked(&app, "role:radio[Fast-forward only]")?, "fast-forward only is the default");
    app.press("role:tab[Appearance]")?;
    app.wait_for_within("role:radiogroup[Appearance]", WAIT)?;
    // Closed and opened again, so the keyboard is on the list's row of the
    // page shown (Appearance).
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("role:radiogroup[Appearance]", WAIT)?;

    // Tab goes into the page, onto the Appearance choice: → moves to the
    // next option (round the end, from System to Light) and chooses it.
    app.wait(Duration::from_millis(300))?;
    app.press_key("tab")?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("right")?;
    app.wait_until("Light chosen", WAIT, |s| {
        matches!(s.accessibility_state("role:radio[Light]").map(|a| a.checked), Ok(Some(nsh_core::Checked::True)))
    })?;
    wait_for_file(&mut app, &file, r#""appearance": "light""#)?;
    assert_ne!(page_background(&app)?, Some(DARK));

    // Dark switches the window at once, no restart.
    app.press("role:radio[Dark]")?;
    app.wait_until("the dark appearance", WAIT, |s| {
        s.view_style("role:group[Settings]").ok().flatten().and_then(|v| v.background_color) == Some(DARK)
    })?;
    wait_for_file(&mut app, &file, r#""appearance": "dark""#)?;

    // The hover wash follows the choice, not the choice at mount: the
    // segment chosen since (Dark) takes none, so the sliding fill shows;
    // the one chosen when Settings opened (System) takes it now.
    let wash = |app: &Headless, radio: &str| -> Result<Option<u32>, String> {
        Ok(app.screen().view_style(&format!("role:radio[{radio}]"))?.and_then(|s| s.background_color))
    };
    app.hover("role:radio[Dark]")?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(wash(&app, "Dark")?, None, "the chosen segment, hovered, has no muted wash");
    app.hover("role:radio[System]")?;
    app.wait(Duration::from_millis(200))?;
    assert!(wash(&app, "System")?.is_some(), "an unchosen segment, hovered, has the muted wash");
    assert_eq!(wash(&app, "Dark")?, None);

    app.press("role:tab[Repositories]")?;
    app.wait_for_within("role:radiogroup[Accent of alpha]", WAIT)?;
    assert!(checked(&app, "role:radio[Auto, Violet]")?, "alpha is on Auto, its name's violet");
    app.press("role:radio[Teal]")?;
    wait_for_file(&mut app, &file, r#""repo_accents""#)?;
    wait_for_file(&mut app, &file, r#": "teal""#)?;
    app.wait_for_within("Teal", WAIT)?;
    app.press("role:tab[Git]")?;
    app.press("role:radio[Rebase]")?;
    wait_for_file(&mut app, &file, r#""pull": "rebase""#)?;
    assert!(checked(&app, "role:radio[Rebase]")?);

    // A quick run of changes, with no wait between them: the file ends
    // with the last one, and no save says it failed.
    for pull in ["Merge", "Fast-forward only", "Merge", "Rebase"] {
        app.press(&format!("role:radio[{pull}]"))?;
    }
    wait_for_file(&mut app, &file, r#""pull": "rebase""#)?;
    app.wait(Duration::from_millis(200))?;
    assert!(std::fs::read_to_string(&file).unwrap().contains(r#""pull": "rebase""#));
    assert!(!app.screen().texts().iter().any(|t| t.contains("Couldn't save settings")), "no failed save");

    // The hidden repository's Escape does nothing: Settings' closes it,
    // and the commit is still selected.
    app.press_key("escape")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    // The keyboard went back to the rail's Settings row: Space opens it.
    app.press_key("space")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;

    // The menu's Close reads Close Settings while it is shown: ⌘W closes
    // it and not the tab.
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press_key("mod+w")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;

    // The rail's Settings row, then Close settings; then a tab press.
    app.press("role:button[Settings]")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("label:Close settings")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("role:tab[alpha]")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;
    drop(app);

    // The next launch reads the file back.
    githago::open_repository(&dir);
    let mut app = start()?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    assert!(checked(&app, "role:radio[Dark]")?);
    assert_eq!(page_background(&app)?, Some(DARK));
    app.press("role:tab[Repositories]")?;
    app.wait_for_within("role:radiogroup[Accent of alpha]", WAIT)?;
    assert!(checked(&app, "role:radio[Teal]")?, "alpha's pick persisted");
    app.press("role:tab[Git]")?;
    app.wait_for_within("role:radio[Rebase]", WAIT)?;
    assert!(checked(&app, "role:radio[Rebase]")?, "the pull strategy persisted");
    drop(app);

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
