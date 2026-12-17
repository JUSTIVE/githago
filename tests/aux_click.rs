//! The mouse's Back button (docs/design/nsh-0.10.md, 4.1), headless through
//! `press_button`: it does what the on-screen Back of the page shown does
//! (a diff to the history, the file view to where it was opened from,
//! Settings and Insights closed), and nothing with a dialog up or on the
//! bare history, where it never clears a search or a selection. Forward
//! does nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_core::MouseButton;
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// f.txt changes in "one", "two" and "three".
fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-aux-click-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for (text, message) in [("a\nb\nc\n", "one"), ("a\nB\nc\n", "two"), ("a\nB\nC\n", "three")] {
        std::fs::write(dir.join("f.txt"), text).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", message]);
    }
    dir
}

const WAIT: Duration = Duration::from_secs(10);

/// One window at a time: the repository to open and the settings file are
/// the process's.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn start(tag: &str) -> Result<(Headless, PathBuf), String> {
    let dir = repo(tag);
    githago::use_scale(1.0);
    githago::use_settings_file(dir.join("../githago-aux-click-support").join(format!("{tag}-settings.json")));
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:/^three, Test, /", WAIT)?;
    app.wait(Duration::from_secs(1))?;
    Ok((app, dir))
}

fn selected(app: &Headless, row: &str) -> bool {
    app.screen().accessibility_state(row).is_ok_and(|a| a.selected)
}

fn open_menu(app: &mut Headless, row: &str) -> Result<(), String> {
    app.right_click(row)?;
    for _ in 0..50 {
        if app.menu().is_some() {
            return Ok(());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err("no menu opened".into())
}

/// A press of `button` over `selector`, then time for what it does.
fn press(app: &mut Headless, selector: &str, button: MouseButton) -> Result<(), String> {
    app.press_button(selector, None, button)?;
    app.wait(Duration::from_millis(600))
}

#[test]
fn back_leaves_a_diff_and_the_file_view_for_where_they_were_opened_from() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, dir) = start("diff")?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.press("label:f.txt")?;
    app.wait_for_within("label:Back to history", WAIT)?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;

    // Forward does nothing; Back is the diff's Back to history, the
    // commit staying selected.
    press(&mut app, "label:Back to history", MouseButton::Forward)?;
    assert!(app.screen().matches("label:Back to history")?, "Forward changes nothing");
    press(&mut app, "label:Back to history", MouseButton::Back)?;
    app.wait_for_gone("label:Back to history", WAIT)?;
    assert!(selected(&app, "label:/^two, Test, /"), "the selection stays");

    // From a diff into the file view: Back returns to that diff, then the
    // history.
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.press("label:Show history of f.txt")?;
    app.wait_for_within("label:Back to diff of f.txt", WAIT)?;
    press(&mut app, "label:Back to diff of f.txt", MouseButton::Back)?;
    app.wait_for_gone("label:Back to diff of f.txt", WAIT)?;
    assert!(app.screen().matches("label:Back to history")?, "back at the diff it came from");
    press(&mut app, "label:Back to history", MouseButton::Back)?;
    app.wait_for_gone("label:Back to history", WAIT)?;

    // From the history (a file row's File History): Back returns to the
    // history, the commit still selected.
    open_menu(&mut app, "label:f.txt")?;
    app.choose_menu_item("File History")?;
    app.wait_for_within("label:History of f.txt, 3 commits", WAIT)?;
    press(&mut app, "label:History of f.txt, 3 commits", MouseButton::Back)?;
    app.wait_for_gone("label:History of f.txt, 3 commits", WAIT)?;
    assert!(selected(&app, "label:/^two, Test, /"), "back at the history, the commit selected");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn back_closes_settings_and_insights() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, dir) = start("pages")?;
    app.press_key("mod+,")?;
    app.wait_for_within("role:group[Settings]", WAIT)?;
    press(&mut app, "role:group[Settings]", MouseButton::Forward)?;
    assert!(app.screen().matches("role:group[Settings]")?, "Forward changes nothing");
    press(&mut app, "role:group[Settings]", MouseButton::Back)?;
    app.wait_for_gone("role:group[Settings]", WAIT)?;

    app.press_key("mod+shift+i")?;
    app.wait_for_within("label:Close insights", WAIT)?;
    press(&mut app, "label:Close insights", MouseButton::Back)?;
    app.wait_for_gone("label:Close insights", WAIT)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn back_changes_nothing_with_a_dialog_up_or_on_the_bare_history() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, dir) = start("still")?;
    // A dialog: Back leaves it open.
    open_menu(&mut app, "text:two >> nth=0")?;
    app.choose_menu_item("Create branch here…")?;
    app.wait_for_within("Create branch", WAIT)?;
    press(&mut app, "Create branch", MouseButton::Back)?;
    assert!(app.screen().shows("Create branch"), "the dialog is still open");
    app.press("Cancel")?;
    app.wait_for_gone("Create branch", WAIT)?;

    // A selection and a search: the history's own state, which Escape
    // clears and Back never does.
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.press_key("mod+f")?;
    app.wait_for_within("label:Search commits", WAIT)?;
    app.type_text("label:Search commits", "two")?;
    app.wait(Duration::from_millis(600))?;
    press(&mut app, "label:/^two, Test, /", MouseButton::Back)?;
    assert!(selected(&app, "label:/^two, Test, /"), "the selection stays");
    assert!(app.screen().matches("label:Search commits")?, "the search stays");
    assert!(app.screen().matches("label:f.txt")?, "the details stay");
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait(Duration::from_millis(400))?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn back_leaves_settings_alone_with_its_dialog_up_or_a_shortcut_recording() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, dir) = start("settings-dialog")?;
    app.press_key("mod+,")?;
    app.wait_for_within("role:group[Settings]", WAIT)?;
    app.press("role:tab[Repositories]")?;
    app.wait_for_within("role:region[Repositories]", WAIT)?;
    app.press("Add remote…")?;
    app.wait_for_within("text:/^Add a remote to/", WAIT)?;
    press(&mut app, "text:/^Add a remote to/", MouseButton::Back)?;
    assert!(app.screen().matches("role:group[Settings]")?, "Settings stays under its dialog");
    assert!(app.screen().matches("text:/^Add a remote to/")?, "the dialog stays");
    app.press("Cancel")?;
    app.wait_for_gone("text:/^Add a remote to/", WAIT)?;

    // A shortcut being recorded is the recorder's.
    app.press("role:tab[Shortcuts]")?;
    app.wait_for_within("role:region[Shortcuts]", WAIT)?;
    app.press("role:button[/^Fetch, /]")?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    press(&mut app, "text:Type shortcut", MouseButton::Back)?;
    assert!(app.screen().matches("role:group[Settings]")?, "Settings stays while recording");
    app.press_key("escape")?;
    app.wait_for_gone("text:Type shortcut", WAIT)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
