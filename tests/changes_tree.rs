//! The Changes pane's Tree view, headless: Tree lists each group as a
//! folder tree (folder rows with their counts, the files under them);
//! closing a folder hides its files; a folder's Stage all stages every
//! file under it; ← / → close, open and move between a folder and its
//! files; the choice is kept in the settings file and read back by the
//! next launch, and a commit's CHANGED FILES follow it. By keyboard: a
//! folder's Stage all, Unstage all or Discard all hands the keyboard to
//! the next row, else the one before, else the group's header; ↑ / ↓ stop
//! at a group's first and last row in the Tree and the Path look alike.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

/// One app at a time in this binary: `githago::open_repository` fills a
/// process-wide list the next app takes, so two tests starting at once
/// could open each other's repository.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn one() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn write(dir: &Path, path: &str, text: &str) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// `src/top.rs`, `src/shell/a.rs`, `src/shell/b.rs` and `readme.md`
/// changed; `docs/guide/new.md` new.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-changes-tree-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for path in ["src/top.rs", "src/shell/a.rs", "src/shell/b.rs", "readme.md"] {
        write(&dir, path, "one\n");
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    for path in ["src/top.rs", "src/shell/a.rs", "src/shell/b.rs", "readme.md"] {
        write(&dir, path, "two\n");
    }
    write(&dir, "docs/guide/new.md", "new\n");
    (base, dir)
}

const WAIT: Duration = Duration::from_secs(8);

fn start() -> Result<Headless, String> {
    start_on(Os::MacOs)
}

fn start_on(os: Os) -> Result<Headless, String> {
    let environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

fn expanded(app: &Headless, selector: &str) -> Result<Option<bool>, String> {
    Ok(app.screen().accessibility_state(selector)?.expanded)
}

#[test]
fn the_tree_view_lists_folders_and_acts_on_them() -> Result<(), String> {
    let _one = one();
    let (base, dir) = scratch("lists");
    let file = base.join("support/settings.json");
    githago::use_settings_file(&file);
    githago::open_repository(&dir);
    let mut app = start()?;
    app.wait_for_within("label:src/shell/a.rs", WAIT)?;
    assert!(!app.screen().matches("label:/^src, /")?, "Path lists no folders");

    app.press("role:button[Tree]")?;
    // Folders first with their counts, a single-child chain as one row.
    app.wait_for_within("label:src, 3 changed files, expanded", WAIT)?;
    for selector in [
        "label:shell, 2 changed files, expanded",
        "label:docs/guide, 1 changed file, expanded",
        "label:src/shell/a.rs",
        "label:src/shell/b.rs",
        "label:src/top.rs",
        "label:readme.md",
        "label:docs/guide/new.md",
    ] {
        assert!(app.screen().matches(selector)?, "{selector}");
    }
    assert_eq!(expanded(&app, "label:/^src, 3 changed files/")?, Some(true));
    // A file row shows its name only.
    assert!(app.screen().matches("text:a.rs")?);
    assert!(!app.screen().matches("text:src/shell/")?, "no directory before the name");

    // Closing a folder hides its files, and only its.
    app.press("label:shell, 2 changed files, expanded")?;
    app.wait_for_gone("label:src/shell/a.rs", WAIT)?;
    assert!(app.screen().matches("label:shell, 2 changed files, collapsed")?);
    assert!(!app.screen().matches("label:src/shell/b.rs")?);
    assert!(app.screen().matches("label:src/top.rs")?);
    assert_eq!(expanded(&app, "label:/^shell, 2 changed files/")?, Some(false));

    // The keyboard: the closed folder has it (it was pressed). → opens
    // it, → again moves into it, ← moves to its folder, ← closes it.
    app.press_key("right")?;
    app.wait_for_within("label:src/shell/a.rs", WAIT)?;
    app.press_key("right")?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("left")?;
    app.wait(Duration::from_millis(100))?;
    assert!(app.screen().matches("label:shell, 2 changed files, expanded")?, "← on a file moves to its folder, which stays open");
    app.press_key("left")?;
    app.wait_for_gone("label:src/shell/a.rs", WAIT)?;
    app.press_key("right")?;
    app.wait_for_within("label:src/shell/a.rs", WAIT)?;
    // ↑ to `src`, ← closes it: everything under it goes.
    app.press_key("up")?;
    app.wait(Duration::from_millis(100))?;
    app.press_key("left")?;
    app.wait_for_gone("label:src/top.rs", WAIT)?;
    assert!(app.screen().matches("label:src, 3 changed files, collapsed")?);
    app.press_key("right")?;
    app.wait_for_within("label:src/top.rs", WAIT)?;
    assert!(app.screen().matches("label:shell, 2 changed files, expanded")?, "an inner folder stays as it was");

    // A folder's Stage all stages every file under it.
    app.press("label:Stage all in src/shell")?;
    app.wait_for_within("label:Staged files (2)", WAIT)?;
    assert!(app.screen().matches("label:Unstaged files (3)")?);
    // In STAGED, the tree is `src/shell` as one row.
    assert!(app.screen().matches("label:src/shell, 2 changed files, expanded")?);
    assert!(app.screen().matches("label:src, 1 changed file, expanded")?);

    // Kept in the settings file, and read back by the next launch.
    let saved = file.clone();
    app.wait_until("settings.json with the tree", WAIT, move |_| {
        std::fs::read_to_string(&saved).is_ok_and(|t| t.contains("\"file_view\"") && t.contains("\"tree\""))
    })?;
    drop(app);
    githago::open_repository(&dir);
    let mut app = start()?;
    app.wait_for_within("label:src/shell, 2 changed files, expanded", WAIT)?;
    // A commit's CHANGED FILES are a tree too.
    app.press("text:First >> nth=0")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;
    app.wait_for_within("label:src, 3 changed files, expanded", WAIT)?;
    app.press("label:shell, 2 changed files, expanded")?;
    app.wait_for_gone("label:src/shell/a.rs", WAIT)?;
    assert!(app.screen().matches("label:src/top.rs")?);
    app.press("label:Back to work in progress")?;
    app.wait_for_within("label:src/shell, 2 changed files, expanded", WAIT)?;
    app.press("role:button[Path]")?;
    app.wait_for_gone("label:/changed files?, (expanded|collapsed)$/", WAIT)?;
    drop(app);

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// The file row with the keyboard, by its path: its menu (Shift+F10, as
/// Linux asks a focused view for it) copies it. `None` on any other row
/// (a folder's has no menu).
fn focused_file(app: &mut Headless) -> Result<Option<String>, String> {
    app.press_key("shift+f10")?;
    for _ in 0..20 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(25))?;
    }
    let Some(menu) = app.menu() else { return Ok(None) };
    if !menu.iter().any(|e| e.label == "Copy Path") {
        app.close_menu()?;
        return Ok(None);
    }
    app.choose_menu_item("Copy Path")?;
    app.wait(Duration::from_millis(50))?;
    Ok(app.screen().clipboard().map(str::to_owned))
}

/// `key`, `n` times, a moment after each.
fn keys(app: &mut Headless, key: &str, n: usize) -> Result<(), String> {
    for _ in 0..n {
        app.press_key(key)?;
        app.wait(Duration::from_millis(30))?;
    }
    Ok(())
}

/// Gives folder row `label` the keyboard (pressed twice: it closes and
/// opens), then Tabs `tabs` times to its action `action` and presses it.
fn act_on_folder(app: &mut Headless, label: &str, tabs: usize, action: &str) -> Result<(), String> {
    let closed = label.replace(", expanded", ", collapsed");
    app.press(&format!("label:{label}"))?;
    app.wait_for_within(&format!("label:{closed}"), WAIT)?;
    app.press(&format!("label:{closed}"))?;
    app.wait_for_within(&format!("label:{label}"), WAIT)?;
    keys(app, "tab", tabs)?;
    assert!(app.screen().matches(&format!("label:{action}"))?, "{action}");
    app.press_key("enter")
}

#[test]
fn a_folders_action_and_the_arrows_keep_the_keyboard() -> Result<(), String> {
    let _one = one();
    let (base, dir) = scratch("keys");
    git(&dir, &["add", "readme.md"]);
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&dir);
    // Linux: Shift+F10 opens the focused row's menu.
    let mut app = start_on(Os::Linux)?;
    app.on_dialog(|_| DialogAnswer::Press("Discard".into()));
    app.wait_for_within("label:src/shell/a.rs", WAIT)?;
    let unstaged = ["docs/guide/new.md", "src/shell/a.rs", "src/shell/b.rs", "src/top.rs"];
    let in_history = |app: &Headless| app.screen().matches("label:Copy commit sha");

    // Path: from the composer back to an UNSTAGED row, then ↑ / ↓ to the
    // group's ends, where they stop: not into STAGED, nor the history's
    // selection.
    // Typing nothing puts the keyboard in the summary.
    app.type_text("text:Commit summary", "")?;
    let mut on = None;
    for _ in 0..12 {
        app.press_key("shift+tab")?;
        on = focused_file(&mut app)?;
        if on.as_deref().is_some_and(|p| unstaged.contains(&p)) {
            break;
        }
    }
    assert!(on.as_deref().is_some_and(|p| unstaged.contains(&p)), "Shift+Tab reached no UNSTAGED row: {on:?}");
    keys(&mut app, "up", 6)?;
    let first = focused_file(&mut app)?.ok_or("no row at the top")?;
    keys(&mut app, "down", 1)?;
    let second = focused_file(&mut app)?.ok_or("no second row")?;
    assert_ne!(first, second, "↓ moves");
    keys(&mut app, "down", 6)?;
    let last = focused_file(&mut app)?.ok_or("no row at the end")?;
    assert!(unstaged.contains(&first.as_str()) && unstaged.contains(&last.as_str()), "{first}, {last}");
    keys(&mut app, "down", 1)?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some(last.as_str()), "↓ stops at the group's last row");
    keys(&mut app, "up", 8)?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some(first.as_str()), "↑ stops at its first");
    assert!(!in_history(&app)?, "the arrows stay in the group");

    // Tree: the same, at a file and at a folder.
    app.press("role:button[Tree]")?;
    app.wait_for_within("label:src, 3 changed files, expanded", WAIT)?;
    let shell = "shell, 2 changed files, expanded";
    app.press(&format!("label:{shell}"))?;
    app.wait_for_within("label:shell, 2 changed files, collapsed", WAIT)?;
    app.press("label:shell, 2 changed files, collapsed")?;
    app.wait_for_within(&format!("label:{shell}"), WAIT)?;
    keys(&mut app, "right", 1)?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some("src/shell/a.rs"), "→ moves into the folder");
    keys(&mut app, "down", 8)?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some("src/top.rs"), "the group's last row");
    keys(&mut app, "down", 1)?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some("src/top.rs"), "↓ stops there");
    keys(&mut app, "up", 10)?;
    assert_eq!(focused_file(&mut app)?, None, "its first row is a folder");
    keys(&mut app, "left", 1)?;
    app.wait_for_within("label:docs/guide, 1 changed file, collapsed", WAIT)?;
    keys(&mut app, "up", 1)?;
    keys(&mut app, "right", 1)?;
    app.wait_for_within("label:docs/guide, 1 changed file, expanded", WAIT)?;
    assert!(!in_history(&app)?, "the arrows stay in the group");

    // A folder's Stage all: the row now at its place has the keyboard.
    act_on_folder(&mut app, shell, 2, "Stage all in src/shell")?;
    app.wait_for_within("label:Staged files (3)", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some("src/top.rs"), "the next row");

    // Unstage all, in STAGED: the next row again.
    act_on_folder(&mut app, "src/shell, 2 changed files, expanded", 1, "Unstage all in src/shell")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some("readme.md"), "the next row");

    // The last folder of a group: the row before it.
    app.press("label:Stage all in docs/guide")?;
    app.wait_for_within("label:Staged files (2)", WAIT)?;
    app.press("label:Stage src/top.rs")?;
    app.wait_for_within("label:Staged files (3)", WAIT)?;
    app.press("label:Unstage readme.md")?;
    app.wait_for_within("label:Staged files (2)", WAIT)?;
    act_on_folder(&mut app, "src, 1 changed file, expanded", 1, "Unstage all in src")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused_file(&mut app)?.as_deref(), Some("docs/guide/new.md"), "the row before");

    // The group emptied: its header.
    act_on_folder(&mut app, "docs/guide, 1 changed file, expanded", 1, "Unstage all in docs/guide")?;
    app.wait_for_within("label:Staged files (0)", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(app.screen().accessibility_state("label:Staged files (0)")?.expanded, Some(true));
    app.press_key("enter")?;
    app.wait_until("the header pressed", WAIT, |s| {
        s.accessibility_state("label:Staged files (0)").is_ok_and(|a| a.expanded == Some(false))
    })?;

    // Discard all, confirmed: the next row, the folder `src` (← closes it).
    act_on_folder(&mut app, "docs/guide, 1 changed file, expanded", 1, "Discard all changes in docs/guide")?;
    app.wait_for_gone("label:docs/guide/new.md", WAIT)?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused_file(&mut app)?, None, "a folder");
    keys(&mut app, "left", 1)?;
    app.wait_for_within("label:src, 3 changed files, collapsed", WAIT)?;
    drop(app);

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
