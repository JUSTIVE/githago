//! Open repository's first step, headless (docs/design/rail.md): the
//! repositories opened recently, listed before the folder picker (open
//! ones too); with none it goes straight to the picker; choosing a recent one
//! opens it without the picker; Choose folder… runs the picker; ⌘O opens
//! the step too; the list is kept in the workspace file across a restart,
//! a folder gone since dropped from it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn base() -> PathBuf {
    std::env::temp_dir().join(format!("githago-rail-recents-{}", std::process::id()))
}

/// A repository named `name` with one commit, "First of <name>".
fn repo(name: &str) -> PathBuf {
    let dir = base().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), name).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", &format!("First of {name}")]);
    // As the workspace keeps it: its links resolved.
    std::fs::canonicalize(&dir).unwrap()
}

const WAIT: Duration = Duration::from_secs(10);
const STEP: &str = "label:Recent repositories";

fn start() -> Result<Headless, String> {
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// The recent list the workspace file holds.
fn recent_in(file: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("recent").cloned())
        .and_then(|r| serde_json::from_value(r).ok())
        .unwrap_or_default()
}

/// Waits until the file's recent list is `want`, saying what it holds if
/// it never is.
fn wait_recent(app: &mut Headless, file: &Path, want: &[PathBuf]) -> Result<(), String> {
    let (f, w) = (file.to_owned(), want.to_vec());
    app.wait_until("the recent list saved", WAIT, move |_| recent_in(&f) == w)
        .map_err(|e| format!("{e}; the file's recent list: {:?}, wanted {want:?}", recent_in(file)))
}

fn picker_opened(app: &Headless) -> usize {
    app.screen().file_requests().iter().filter(|r| format!("{r:?}").contains("Open")).count()
}

#[test]
fn open_repository_lists_the_recent_ones_first() -> Result<(), String> {
    let (alpha, beta, gamma) = (repo("alpha"), repo("beta"), repo("gamma"));
    let file = base().join("support/workspace.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // A workspace file from before the recent list was kept.
    std::fs::write(&file, serde_json::json!({ "repos": [gamma], "active": 0 }).to_string()).unwrap();
    githago::use_settings_file(base().join("support/settings.json"));
    githago::use_workspace_file(&file);
    let mut app = start()?;
    app.wait_for_within("First of gamma", WAIT)?;
    app.on_open_dialog(vec![alpha.clone()])?;

    // gamma, the one recent, is its tab: the step still shows, with it
    // marked open; Choose folder… runs the picker.
    wait_recent(&mut app, &file, std::slice::from_ref(&gamma))?;
    app.press("role:button[Open repository]")?;
    app.wait_for_within(STEP, WAIT)?;
    assert!(app.screen().matches(&format!("{STEP} >> label:gamma"))?);
    app.press("label:Choose folder…")?;
    app.wait_for_within("First of alpha", WAIT)?;
    assert_eq!(picker_opened(&app), 1);
    wait_recent(&mut app, &file, &[alpha.clone(), gamma.clone()])?;

    // alpha closed: two recents, alpha to reopen and gamma marked open.
    // Choosing alpha opens it, with no picker.
    app.press_key("mod+w")?;
    app.wait_for_within("First of gamma", WAIT)?;
    app.press("role:button[Open repository]")?;
    app.wait_for_within(STEP, WAIT)?;
    assert!(app.screen().matches(&format!("{STEP} >> label:alpha"))?);
    assert!(app.screen().matches(&format!("{STEP} >> label:gamma"))?);
    assert!(app.screen().shows(&alpha.display().to_string()), "its folder beside its name");
    assert!(app.screen().matches("label:Choose folder…")?);
    app.press(&format!("{STEP} >> label:alpha"))?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.wait_for_gone(STEP, WAIT)?;
    assert_eq!(picker_opened(&app), 1, "a recent one opens without the picker");

    // ⌘O opens the step too; Escape closes it.
    app.press_key("mod+w")?;
    app.wait_for_within("First of gamma", WAIT)?;
    app.press_key("mod+o")?;
    app.wait_for_within(STEP, WAIT)?;
    app.press_key("escape")?;
    app.wait_for_gone(STEP, WAIT)?;

    // Choose folder… runs the picker.
    app.on_open_dialog(vec![beta.clone()])?;
    app.press("role:button[Open repository]")?;
    app.wait_for_within("label:Choose folder…", WAIT)?;
    app.press("label:Choose folder…")?;
    app.wait_for_within("First of beta", WAIT)?;
    assert_eq!(picker_opened(&app), 2);
    // beta closed for the next launch; alpha's folder goes meanwhile.
    app.press_key("mod+w")?;
    app.wait_for_within("First of gamma", WAIT)?;
    wait_recent(&mut app, &file, &[gamma.clone(), beta.clone(), alpha.clone()])?;
    drop(app);
    std::fs::remove_dir_all(&alpha).unwrap();

    // The next launch reads the list back; alpha, gone, is not listed and
    // is dropped from the file.
    let mut app = start()?;
    app.wait_for_within("First of gamma", WAIT)?;
    app.press("role:button[Open repository]")?;
    app.wait_for_within(STEP, WAIT)?;
    assert!(app.screen().matches(&format!("{STEP} >> label:beta"))?);
    assert!(!app.screen().matches(&format!("{STEP} >> label:alpha"))?, "a folder gone is not listed");
    wait_recent(&mut app, &file, &[gamma.clone(), beta.clone()])?;
    // Typing filters the list.
    app.type_text("label:Filter recent repositories", "gam")?;
    app.wait_for_gone(&format!("{STEP} >> label:beta"), WAIT)?;
    assert!(app.screen().matches(&format!("{STEP} >> label:gamma"))?);
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone(STEP, WAIT)?;
    drop(app);

    let _ = std::fs::remove_dir_all(base());
    Ok(())
}
