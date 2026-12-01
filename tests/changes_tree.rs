//! The Changes pane's Tree view, headless: Tree lists each group as a
//! folder tree (folder rows with their counts, the files under them);
//! closing a folder hides its files; a folder's Stage all stages every
//! file under it; ← / → close, open and move between a folder and its
//! files; the choice is kept in the settings file and read back by the
//! next launch, and a commit's CHANGED FILES follow it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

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
fn scratch() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-changes-tree-{}", std::process::id()));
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
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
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
    let (base, dir) = scratch();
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
