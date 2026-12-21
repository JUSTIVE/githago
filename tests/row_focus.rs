//! Focus after a row's own action (docs/design/everyday-git-1.md, section
//! 6), headless and by keyboard only: Drop (⌘⌫) of the focused stash row
//! gives the focus to the next stash row, then, the list empty, to the
//! Stashes tab (selected, and with the keyboard); Rename keeps it on the row under its new name; Delete
//! (⌘⌫) gives it to the next LOCAL row.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-row-focus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    for name in ["b-one", "b-three", "b-two"] {
        git(&dir, &["branch", name]);
    }
    for message in ["first", "second"] {
        std::fs::write(dir.join("a.txt"), format!("{message}\n")).unwrap();
        git(&dir, &["stash", "push", "--quiet", "-m", message]);
    }
    dir
}

const WAIT: Duration = Duration::from_secs(8);

/// What the alerts answer: Cancel while the focus is only being asked
/// about, else the action.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Ask,
    Act,
}

#[test]
fn the_focus_follows_a_rows_own_action() -> Result<(), String> {
    let dir = repo();
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    // The simulator gives a view its own keys (the rows' ⌘⌫) as Linux
    // does; on macOS it hands them to the keymap only.
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:b-three", WAIT)?;
    app.press("label:Stashes (2)")?;
    app.wait_for_within("label:/^second, /", WAIT)?;

    let alerts = Arc::new(Mutex::new(Vec::<String>::new()));
    let mode = Arc::new(Mutex::new(Mode::Ask));
    let (seen, now) = (alerts.clone(), mode.clone());
    app.on_dialog(move |d| {
        let title = d.title.clone().unwrap_or_default();
        seen.lock().unwrap().push(title.clone());
        match (*now.lock().unwrap(), title.starts_with("Delete branch ")) {
            (Mode::Ask, _) => DialogAnswer::Press("Cancel".into()),
            (Mode::Act, true) => DialogAnswer::Press("Delete".into()),
            (Mode::Act, false) => DialogAnswer::Press("Drop".into()),
        }
    });
    // Which row has the focus: ⌘⌫ asks to remove it, and is cancelled.
    let focused = |app: &mut Headless| -> Result<Option<String>, String> {
        *mode.lock().unwrap() = Mode::Ask;
        alerts.lock().unwrap().clear();
        app.press_key("cmd+backspace")?;
        for _ in 0..20 {
            if let Some(title) = alerts.lock().unwrap().first() {
                return Ok(Some(title.clone()));
            }
            app.wait(Duration::from_millis(25))?;
        }
        Ok(None)
    };
    let act = |app: &mut Headless| -> Result<(), String> {
        *mode.lock().unwrap() = Mode::Act;
        app.press_key("cmd+backspace")
    };
    // From a filter (`field`'s, else Branches' by ⌥⌘F), Tab until `row` has
    // the focus.
    let tab_to = |app: &mut Headless, field: Option<&str>, row: &str| -> Result<(), String> {
        match field {
            // Typing puts the keyboard in the field; the query passes every row.
            Some(field) => app.type_text(field, "s")?,
            None => app.press_key("mod+alt+f")?,
        }
        for _ in 0..30 {
            app.press_key("tab")?;
            if focused(app)?.as_deref() == Some(row) {
                return Ok(());
            }
        }
        Err(format!("Tab never reached {row}"))
    };

    // ⌘⌫ on the first stash row, confirmed: the next one has the focus.
    tab_to(&mut app, Some("text:Filter stashes"), "Drop stash “second”?")?;
    act(&mut app)?;
    app.wait_for_within("label:Stashes (1)", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused(&mut app)?.as_deref(), Some("Drop stash “first”?"), "the next row");

    // The last one: the Stashes tab has it, selected. ← and → act on a tab
    // that has the keyboard, so → moving to GitHub shows it had.
    act(&mut app)?;
    app.wait_for_within("label:Stashes (0)", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert!(app.screen().accessibility_state("label:Stashes (0)")?.selected, "the tab is selected");
    app.press_key("right")?;
    app.wait_until("the keyboard was on the tab", WAIT, |s| s.accessibility_state("role:tab[/^GitHub/]").is_ok_and(|a| a.selected))?;
    // Branches again, for the rows below.
    app.press("label:Branches (4)")?;
    app.wait_for_within("label:b-one", WAIT)?;

    // Rename, from b-one's menu: the row under its new name has the focus.
    app.right_click("label:b-one")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("Rename b-one…")?;
    app.wait_for_within("Rename b-one", WAIT)?;
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "b-renamed")?;
    app.press("role:button[Rename]")?;
    app.wait_for_within("label:b-renamed", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused(&mut app)?.as_deref(), Some("Delete branch b-renamed?"), "the renamed row");

    // ⌘⌫ deletes it (merged: one alert): the next row has the focus. The
    // rename's own read may still hold the busy gate, which ignores the
    // key; pressing again until the row goes is safe for the same reason
    // (a delete under way holds the gate too).
    let start = std::time::Instant::now();
    loop {
        act(&mut app)?;
        if app.wait_for_gone("label:b-renamed", Duration::from_millis(1500)).is_ok() {
            break;
        }
        if start.elapsed() > WAIT {
            return Err("b-renamed was never deleted".into());
        }
    }
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused(&mut app)?.as_deref(), Some("Delete branch b-three?"), "the next row");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
