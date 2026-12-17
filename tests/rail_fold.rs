//! The repository rail folded to its tabs' marks, headless
//! (docs/design/rail.md): its chevron and ⌃⌘S fold and unfold it, the
//! names and branches leave the rail but stay in the tabs' labels, the
//! choice is kept in settings.json, ⌘1 / ⌘2 still switch tabs, and the
//! toolbar's text starts past the window's controls either way.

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
    std::env::temp_dir().join(format!("githago-rail-fold-{}", std::process::id()))
}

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
    dir
}

const WAIT: Duration = Duration::from_secs(10);

/// One window at a time: the repositories to open and the settings file
/// are the process's.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Where macOS's window controls end, from the window's leading edge.
const TRAFFIC_LIGHTS: f32 = 78.0;

fn start() -> Result<Headless, String> {
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// Whether the text `s` is shown somewhere.
fn laid(app: &Headless, s: &str) -> bool {
    app.screen().texts().contains(&s)
}

/// The toolbar's text: its leading edge.
fn toolbar_x(app: &Headless) -> Result<f32, String> {
    app.screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("toolbar-title"))
        .map(|n| n.bounds.origin.x.0)
        .ok_or_else(|| "no toolbar title".to_owned())
}

/// The rail's width: where the toolbar's title starts, less its padding,
/// is not it; the Settings row's trailing edge is.
fn settings_row_right(app: &Headless) -> Result<f32, String> {
    let id = app.screen().id("role:button[Settings]")?;
    app.screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.id == id)
        .map(|n| n.bounds.origin.x.0 + n.bounds.size.width.0)
        .ok_or_else(|| "no Settings row".to_owned())
}

#[test]
fn the_rail_folds_to_its_marks_and_remembers() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (alpha, beta) = (repo("alpha"), repo("beta"));
    let settings = base().join("support/settings.json");
    githago::use_settings_file(&settings);
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    let mut app = start()?;
    app.wait_for_within("First of alpha", WAIT)?;
    assert!(laid(&app, "beta"), "unfolded, the tabs' names show");
    let x = toolbar_x(&app)?;
    assert!(x >= TRAFFIC_LIGHTS, "unfolded, the toolbar's text starts at {x}, under the window's controls");
    assert!(settings_row_right(&app)? > 150.0);

    // The chevron folds it: the names leave, the labels keep them.
    app.press("label:Collapse repositories")?;
    app.wait_until("the names hidden", WAIT, |s| !s.texts().contains(&"beta"))?;
    app.wait_for_within("label:Expand repositories", WAIT)?;
    app.wait(Duration::from_millis(400))?;
    assert!(!laid(&app, "Open repository"), "the rows' words leave too");
    assert!(app.screen().matches("role:tab[alpha, on main]")?, "the shown tab's label says its branch");
    assert!(app.screen().matches("role:tab[beta]")?);
    assert!(app.screen().matches("role:button[Open repository]")?);
    let right = settings_row_right(&app)?;
    assert!(right < 60.0, "folded, the rail is the marks' width: the Settings row ends at {right}");
    let x = toolbar_x(&app)?;
    assert!(x >= TRAFFIC_LIGHTS, "folded, the toolbar's text starts at {x}, under the window's controls");
    app.wait_until("settings.json says so", WAIT, |_| {
        std::fs::read_to_string(&settings).is_ok_and(|s| s.contains(r#""rail_collapsed": true"#))
    })?;

    // The tabs keep their keys.
    app.press_key("mod+2")?;
    app.wait_for_within("First of beta", WAIT)?;
    app.press_key("mod+1")?;
    app.wait_for_within("First of alpha", WAIT)?;
    drop(app);

    // The next launch opens it folded; ⌃⌘S unfolds it.
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    let mut app = start()?;
    app.wait_for_within("First of alpha", WAIT)?;
    assert!(!laid(&app, "beta"), "folded at launch");
    assert!(app.screen().matches("label:Expand repositories")?);
    app.press_key("ctrl+cmd+s")?;
    app.wait_until("the names back", WAIT, |s| s.texts().contains(&"beta"))?;
    app.wait_for_within("label:Collapse repositories", WAIT)?;
    assert!(app.screen().matches("role:tab[alpha]")?);
    let x = toolbar_x(&app)?;
    assert!(x >= TRAFFIC_LIGHTS, "unfolded again, the toolbar's text starts at {x}");
    app.wait_until("settings.json says so", WAIT, |_| {
        std::fs::read_to_string(&settings).is_ok_and(|s| s.contains(r#""rail_collapsed": false"#))
    })?;
    drop(app);

    let _ = std::fs::remove_dir_all(base());
    Ok(())
}

/// A middle click closes a repository tab, as its × does, folded or not
/// (docs/design/nsh-0.10.md, 4.2); on the rail's other rows it does nothing.
#[test]
fn a_middle_click_closes_a_tab_and_nothing_else() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (alpha, beta, gamma) = (repo("alpha-m"), repo("beta-m"), repo("gamma-m"));
    let settings = base().join("support-middle/settings.json");
    githago::use_settings_file(&settings);
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    githago::open_repository(&gamma);
    let mut app = start()?;
    app.wait_for_within("First of alpha-m", WAIT)?;
    assert!(laid(&app, "gamma-m"));

    // The other rows: nothing happens.
    let before = app.screen().texts().len();
    for row in ["Open repository", "Clone from GitHub", "Settings"] {
        app.press_button(&format!("role:button[{row}]"), None, nsh_core::MouseButton::Middle)?;
        app.wait(Duration::from_millis(300))?;
    }
    assert_eq!(app.screen().texts().len(), before, "a middle click on the other rows changes nothing");
    assert!(!app.screen().matches("role:group[Settings]")?, "Settings did not open");
    assert!(laid(&app, "beta-m") && laid(&app, "gamma-m"), "no tab closed");

    // A tab: unfolded, then folded.
    app.press_button("role:tab[beta-m]", None, nsh_core::MouseButton::Middle)?;
    app.wait_until("beta closed", WAIT, |s| !s.texts().contains(&"beta-m"))?;
    assert!(laid(&app, "gamma-m") && laid(&app, "alpha-m"), "only that tab closed");
    app.press("label:Collapse repositories")?;
    app.wait_for_within("label:Expand repositories", WAIT)?;
    app.wait(Duration::from_millis(400))?;
    app.press_button("role:tab[gamma-m]", None, nsh_core::MouseButton::Middle)?;
    app.wait_until("gamma closed", WAIT, |s| !s.matches("role:tab[gamma-m]").unwrap_or(true))?;
    assert!(app.screen().matches("role:tab[alpha-m, on main]")?, "alpha is left");
    Ok(())
}
