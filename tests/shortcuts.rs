//! Settings ▸ Shortcuts (docs/design/shortcuts.md), headless as Linux (which
//! hands a view its own keys, as the recorder needs): the page lists every
//! command, searches, records a key (and saves it in `keymap.json`), settles
//! a clash with Replace, removes and resets keys; and a hand-edited file is
//! picked up while the app runs, a broken one leaving the last keys.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn scratch(n: u32) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-shortcuts-{}-{}", std::process::id(), n));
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

const WAIT: Duration = Duration::from_secs(8);
const FETCH: &str = "role:button[Fetch, Shift Command F]";
const SEARCH: &str = "label:Search shortcuts";

fn keymap_text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// The two runs share the process's launch state (the settings file, the
/// repositories to open), so they go one after the other.
#[test]
fn shortcuts() -> Result<(), String> {
    the_shortcuts_page_records_replaces_removes_and_resets()?;
    the_list_is_one_tab_stop_arrows_walk_it_and_return_replaces()?;
    a_hand_edited_keymap_file_is_picked_up_and_a_broken_one_is_left_alone()
}

fn the_shortcuts_page_records_replaces_removes_and_resets() -> Result<(), String> {
    let (base, dir) = scratch(1);
    let settings = base.join("support/settings.json");
    let file = base.join("support/keymap.json");
    githago::use_scale(1.0);
    githago::use_settings_file(&settings);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;

    // The page is the list's fifth row; every command is a row, named with
    // its spoken keys, and the fixed ones say why they cannot change.
    app.press_key("mod+,")?;
    app.wait_for_within("role:region[Appearance]", WAIT)?;
    app.press("role:tab[Shortcuts]")?;
    app.wait_for_within("role:region[Shortcuts]", WAIT)?;
    assert!(app.screen().matches("role:button[Zoom In, Command Equals, Shift Command Equals]")?, "two keys");
    assert!(app.screen().matches("role:button[Command Palette, Command K]")?);
    assert!(app.screen().matches("role:button[Continue Operation, no shortcut]")?);
    assert!(app.screen().matches("label:Quit githago, Command Q, can't be changed, macOS")?);
    assert!(app.screen().matches(SEARCH)?);
    assert!(!app.screen().matches("text:Reset to ⇧⌘F")?, "unchanged: no Reset");

    // Search: "push" keeps Push and Force Push with Lease…; "zz" says none.
    app.type_text(SEARCH, "push")?;
    app.wait_for_gone(FETCH, WAIT)?;
    assert!(app.screen().matches("role:button[Push, Command P]")?);
    assert!(app.screen().matches("role:button[Force Push with Lease, Option Command P]")?);
    app.type_text(SEARCH, "zz")?;
    app.wait_for_within("text:No shortcut matches “pushzz”.", WAIT)?;
    app.press("label:Clear search")?;
    app.wait_for_within(FETCH, WAIT)?;

    // Record ⌘J for Fetch: the cell waits, Escape cancels, a key is live.
    app.press(FETCH)?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("escape")?;
    app.wait_for_gone("text:Type shortcut", WAIT)?;
    assert!(app.screen().matches("role:region[Shortcuts]")?, "Escape cancelled the recording, not Settings");
    app.press(FETCH)?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("cmd+j")?;
    app.wait_for_within("role:button[Fetch, Command J, changed from Shift Command F]", WAIT)?;
    assert!(app.screen().matches("label:Reset Fetch to Shift Command F")?);
    assert!(app.screen().matches("text:1 changed")?);
    app.wait_until("keymap.json written", WAIT, |_| keymap_text(&file).contains("\"repository.fetch\": \"cmd+j\""))?;

    // A blocked key says why and keeps listening; a clash offers Replace.
    app.press("role:button[Fetch, Command J, changed from Shift Command F]")?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("cmd+q")?;
    app.wait_for_within("text:⌘Q can't be used: macOS keeps it to quit apps.", WAIT)?;
    assert!(app.screen().matches("text:Type shortcut")?, "the cell keeps recording");
    app.press_key("cmd+shift+p")?;
    app.wait_for_within("text:⇧⌘P is Pull's shortcut.", WAIT)?;
    assert!(app.screen().matches("text:Replace")?);
    app.press("text:Replace")?;
    app.wait_for_within("role:button[Fetch, Shift Command P, changed from Shift Command F]", WAIT)?;
    app.wait_for_within("role:button[Pull, no shortcut, changed from Shift Command P]", WAIT)?;
    // The Return that replaced is not also a press that starts recording.
    std::thread::sleep(Duration::from_millis(400));
    let waiting = app.screen().texts().iter().filter(|t| **t == "Type shortcut").count();
    assert_eq!(waiting, 0, "no row waits for a key after Return on Replace");
    app.wait_until("keymap.json holds both", WAIT, |_| {
        let t = keymap_text(&file);
        t.contains("\"repository.fetch\": \"shift+cmd+p\"") && t.contains("\"repository.pull\": null")
    })?;

    // ⌫ removes a key; Reset all… (confirmed) puts every key back.
    app.press("role:button[Push, Command P]")?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("backspace")?;
    app.wait_for_within("role:button[Push, no shortcut, changed from Command P]", WAIT)?;
    assert!(app.screen().matches("text:3 changed")?);
    app.press("label:Reset Push to Command P")?;
    app.wait_for_within("role:button[Push, Command P]", WAIT)?;
    assert!(app.screen().matches("text:2 changed")?);

    // While a row records, the palette's key is recorded, not run.
    app.press("role:button[Push, Command P]")?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("mod+k")?;
    app.wait_for_within("role:button[Push, Control K, changed from Command P]", WAIT)?;
    assert!(!app.screen().matches("label:Command palette")?, "the palette stayed shut");
    app.press_key("mod+k")?;
    app.wait(Duration::from_millis(300))?;
    assert!(app.screen().matches("label:Command palette")?, "and opens again once nothing records");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

fn a_hand_edited_keymap_file_is_picked_up_and_a_broken_one_is_left_alone() -> Result<(), String> {
    let (base, dir) = scratch(2);
    let settings = base.join("support/settings.json");
    let file = base.join("support/keymap.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    githago::use_scale(1.0);
    githago::use_settings_file(&settings);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("role:region[Appearance]", WAIT)?;
    app.press("role:tab[Shortcuts]")?;
    app.wait_for_within("role:region[Shortcuts]", WAIT)?;
    assert!(app.screen().matches("role:button[Pull, Shift Command P]")?);

    // A valid change, an unknown id and a bad key: the change is in use
    // within the poll, the others are listed.
    let edit = "{\n  \"repository.pull\": \"cmd+u\",\n  \"view.palete\": \"cmd+j\",\n  \"repository.fetch\": \"cmd+shft+f\"\n}\n";
    std::fs::write(&file, edit).unwrap();
    app.wait_for_within("role:button[Pull, Command U, changed from Shift Command P]", Duration::from_secs(5))?;
    app.wait_for_within("text:/2 entries were skipped/", WAIT)?;
    assert!(app.screen().matches("role:button[Fetch, Shift Command F]")?, "a bad key leaves the default");
    assert_eq!(keymap_text(&file), edit, "a read never writes");

    // Broken JSON keeps the last keys and the file as it is.
    let broken = "{ \"repository.pull\": \"cmd+i\" \"x\": 1 }";
    std::fs::write(&file, broken).unwrap();
    app.wait_for_within("text:/keymap.json couldn't be read/", Duration::from_secs(5))?;
    assert!(app.screen().matches("role:button[Pull, Command U, changed from Shift Command P]")?);
    assert_eq!(keymap_text(&file), broken);

    // A deleted file is the defaults.
    std::fs::remove_file(&file).unwrap();
    app.wait_for_within("role:button[Pull, Shift Command P]", Duration::from_secs(5))?;

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// Tab from the search field lands on the list (one stop), ↓ walks it row
/// by row, and Return on an open conflict is Replace.
fn the_list_is_one_tab_stop_arrows_walk_it_and_return_replaces() -> Result<(), String> {
    let (base, dir) = scratch(3);
    let settings = base.join("support/settings.json");
    let file = base.join("support/keymap.json");
    githago::use_scale(1.0);
    githago::use_settings_file(&settings);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.press_key("mod+,")?;
    app.wait_for_within("role:region[Appearance]", WAIT)?;
    app.press("role:tab[Shortcuts]")?;
    app.wait_for_within("role:region[Shortcuts]", WAIT)?;

    // Tab from the search field is the list's first row: Return records.
    app.type_text(SEARCH, "")?;
    app.press_key("tab")?;
    app.press_key("return")?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("ctrl+alt+j")?;
    app.wait_until("the first row took it", WAIT, |_| keymap_text(&file).contains("\"file.open-repository\": \"ctrl+alt+j\""))?;

    // ↓ from the search field is the first row, ↓ again the second.
    app.type_text(SEARCH, "")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("return")?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("ctrl+alt+k")?;
    app.wait_until("the second row took it", WAIT, |_| keymap_text(&file).contains("\"edit.undo\": \"ctrl+alt+k\""))?;

    // Return on a conflict is Replace: Fetch takes ⇧⌘P, Pull loses it.
    app.press(FETCH)?;
    app.wait_for_within("text:Type shortcut", WAIT)?;
    app.press_key("cmd+shift+p")?;
    app.wait_for_within("text:⇧⌘P is Pull's shortcut.", WAIT)?;
    app.press_key("return")?;
    app.wait_for_within("role:button[Fetch, Shift Command P, changed from Shift Command F]", WAIT)?;
    app.wait_for_within("role:button[Pull, no shortcut, changed from Shift Command P]", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
