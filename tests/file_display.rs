//! The file view's Diff, Full and File displays, headless
//! (docs/design/file-display.md): Diff is the hunk around the change, Full
//! the whole file with the change marked and no hunk separator, File the
//! file's text with no diff; the choice is kept in Settings and comes
//! back; a Markdown file's File shows the document rendered (or its
//! source); ⌃⌘1 returns to Diff.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn thirty(twenty: &str) -> String {
    (1..=30).map(|i| if i == 20 { format!("{twenty}\n") } else { format!("row number {i}\n") }).collect()
}

/// lib.txt is 30 lines whose last commit changes line 20; README.md is
/// Markdown.
fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-file-display-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("lib.txt"), thirty("row number 20")).unwrap();
    std::fs::write(dir.join("README.md"), "# Demo project\n\nA small library.\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("lib.txt"), thirty("row number twenty")).unwrap();
    std::fs::write(dir.join("README.md"), "# Demo project\n\nA small library, changed.\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "two"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

/// One window at a time: the repository to open is the process's.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn start(dir: &Path) -> Result<Headless, String> {
    githago::use_scale(1.0);
    githago::open_repository(dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// Opens `file`'s file view from commit "two"'s diff of it.
fn open_file_view(app: &mut Headless, file: &str) -> Result<(), String> {
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within(&format!("label:{file}"), WAIT)?;
    app.press(&format!("label:{file}"))?;
    app.wait_for_within(&format!("label:Show history of {file}"), WAIT)?;
    app.press(&format!("label:Show history of {file}"))?;
    app.wait_for_within(&format!("label:History of {file}, 2 commits"), WAIT)?;
    Ok(())
}

fn selected(app: &Headless, name: &str) -> bool {
    app.screen().accessibility_state(&format!("role:button[{name}]")).is_ok_and(|a| a.selected)
}

#[test]
fn diff_full_and_file_show_the_file_as_asked() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = std::env::temp_dir().join(format!("githago-file-display-support-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let settings = base.join("settings.json");
    githago::use_settings_file(&settings);
    let dir = repo("modes");
    let mut app = start(&dir)?;
    open_file_view(&mut app, "lib.txt")?;

    // Diff (the default): the hunk around line 20, not the file's start.
    app.wait_for_within("id:file-diff", WAIT)?;
    app.wait_until("Diff chosen", WAIT, |s| s.accessibility_state("role:button[Diff]").is_ok_and(|a| a.selected))?;
    app.wait_for_within("text:row number twenty", WAIT)?;
    app.wait_for_within("text:/^Lines /", WAIT)?;
    assert!(!app.screen().matches("text:row number 1")?, "Diff does not reach line 1");

    // Full: the whole file, the change in it, no hunk separator.
    app.press("role:button[Full]")?;
    app.wait_for_within("text:row number 1", WAIT)?;
    app.wait_for_within("text:row number 30", WAIT)?;
    assert!(app.screen().matches("text:row number twenty")?, "the change is shown");
    assert!(!app.screen().matches("text:/^Lines /")?, "Full has no separator row");
    assert!(app.screen().matches("id:file-diff")?, "Full is the diff view");
    assert!(selected(&app, "Full"));

    // File: the text, no diff view, the origin says At.
    app.press("role:button[File]")?;
    app.wait_for_within("id:file-text", WAIT)?;
    app.wait_for_gone("id:file-diff", WAIT)?;
    app.wait_for_within("text:row number 1", WAIT)?;
    assert!(app.screen().matches("text:row number twenty")?, "File shows the file at the commit");
    assert!(!app.screen().matches("text:row number 20")?, "the old line 20 is not shown: File marks no change");
    assert!(selected(&app, "File"));
    assert!(!app.screen().matches("label:Unified")? && !app.screen().matches("label:Diff options")?, "File has no diff controls");

    // The choice is saved for the app.
    app.wait_until("File saved", WAIT, |_| std::fs::read_to_string(&settings).is_ok_and(|s| s.contains("\"file_display\": \"file\"")))?;

    // Closing the file view and opening it again: File.
    app.press_key("escape")?;
    app.wait_for_gone("label:File history", WAIT)?;
    // Back at the diff it was opened from.
    app.wait_for_within("label:Show history of lib.txt", WAIT)?;
    app.press("label:Show history of lib.txt")?;
    app.wait_for_within("id:file-text", WAIT)?;
    assert!(selected(&app, "File"), "the saved choice comes back");

    // ⌃⌘1 returns to Diff.
    app.press_key("ctrl+cmd+1")?;
    app.wait_for_within("id:file-diff", WAIT)?;
    app.wait_for_gone("id:file-text", WAIT)?;
    assert!(selected(&app, "Diff"));
    app.wait_until("Diff saved", WAIT, |_| std::fs::read_to_string(&settings).is_ok_and(|s| s.contains("\"file_display\": \"diff\"")))?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn a_markdown_file_in_file_is_rendered_or_source() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = std::env::temp_dir().join(format!("githago-file-display-md-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    githago::use_settings_file(base.join("settings.json"));
    let dir = repo("md");
    let mut app = start(&dir)?;
    open_file_view(&mut app, "README.md")?;
    app.wait_for_within("id:file-diff", WAIT)?;
    assert!(!app.screen().matches("role:button[Rendered]")?, "Rendered / Source is for File only");

    app.press("role:button[File]")?;
    app.wait_for_within("id:markdown-file >> role:header[Demo project]", WAIT)?;
    assert!(app.screen().accessibility_state("role:button[Rendered]").is_ok_and(|a| a.selected), "Rendered is chosen");
    app.press("role:button[Source]")?;
    app.wait_for_within("id:file-text", WAIT)?;
    app.wait_for_gone("id:markdown-file", WAIT)?;
    app.press("role:button[Rendered]")?;
    app.wait_for_within("id:markdown-file >> role:header[Demo project]", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// big.txt: 400 lines, the second commit changes line 5.
fn big_repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-file-display-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    let text =
        |five: &str| -> String { (1..=400).map(|i| if i == 5 { format!("{five}\n") } else { format!("row number {i}\n") }).collect() };
    std::fs::write(dir.join("big.txt"), text("row number 5")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("big.txt"), text("row number five")).unwrap();
    git(&dir, &["commit", "--quiet", "-am", "two"]);
    dir
}

/// Reading a file in File, a step to another commit's version, or a
/// change of display, keeps the place: the line at the top stays at the
/// top (docs/design/file-display.md §5.6).
#[test]
fn a_commit_step_and_a_display_switch_keep_the_place() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = std::env::temp_dir().join(format!("githago-file-display-place-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    githago::use_settings_file(base.join("settings.json"));
    let dir = big_repo("place");
    let mut app = start(&dir)?;
    open_file_view(&mut app, "big.txt")?;
    app.press("role:button[File]")?;
    app.wait_for_within("id:file-text", WAIT)?;
    app.wait_for_within("text:/^row number 1$/", WAIT)?;

    // Scrolled down, line 1 is gone and a later one shows.
    app.scroll("id:file-text", Points(3000.0))?;
    app.wait_for_gone("text:/^row number 1$/", WAIT)?;
    let row = |app: &Headless, n: u32| -> Option<f32> {
        let want = format!("row number {n}");
        app.screen()
            .layout_nodes()
            .iter()
            .filter(|node| {
                node.text
                    .as_ref()
                    .is_some_and(|t| format!("{t:?}").split("text: \"").nth(1).and_then(|r| r.split('"').next()) == Some(want.as_str()))
            })
            .map(|node| node.bounds.origin.y.0)
            .next()
    };
    let before = row(&app, 160).ok_or("row 160 is not shown after scrolling")?;

    // The other commit's version: the same place, not line 1.
    app.press("label:/^one, Test, /")?;
    let _ = app.wait_for_within("text:/^row number 5$/", WAIT);
    std::thread::sleep(Duration::from_millis(800));
    assert!(!app.screen().matches("text:/^row number 1$/")?, "a commit step starts again at line 1");
    let after = row(&app, 160).ok_or("row 160 is not shown after the step")?;
    assert!((after - before).abs() < 1.0, "row 160 moved from {before} to {after}");

    // Full: the same line at the top (give or take the rows the old lines add).
    app.press("role:button[Full]")?;
    app.wait_for_within("id:file-diff", WAIT)?;
    std::thread::sleep(Duration::from_millis(800));
    assert!(!app.screen().matches("text:/^row number 1$/")?, "Full starts again at line 1");
    assert!(row(&app, 160).is_some(), "row 160 is still in view in Full");

    // And back to File: still the same place.
    app.press("role:button[File]")?;
    app.wait_for_within("id:file-text", WAIT)?;
    std::thread::sleep(Duration::from_millis(800));
    assert!(!app.screen().matches("text:/^row number 1$/")?, "File starts again at line 1");
    let back = row(&app, 160).ok_or("row 160 is not in view in File again")?;

    // A change elsewhere in the work tree reads the repository again; the
    // text shown is neither made again nor sent to line 1.
    std::fs::write(dir.join("other.txt"), "unrelated\n").unwrap();
    let _ = app.wait_for_within("label:/other.txt/", WAIT);
    std::thread::sleep(Duration::from_millis(1200));
    let later = row(&app, 160).ok_or("row 160 is gone after an unrelated change")?;
    assert!((later - back).abs() < 1.0, "the text moved from {back} to {later} on an unrelated change");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// The y of the row `row number {n}` on screen, if it is drawn.
fn row_y(app: &Headless, n: u32) -> Option<f32> {
    let want = format!("row number {n}");
    app.screen()
        .layout_nodes()
        .iter()
        .filter(|node| {
            node.text
                .as_ref()
                .is_some_and(|t| format!("{t:?}").split("text: \"").nth(1).and_then(|r| r.split('"').next()) == Some(want.as_str()))
        })
        .map(|node| node.bounds.origin.y.0)
        .next()
}

/// File on the work in progress keeps the line at the top as the file is
/// saved with a change far below it; a step through the commits in Diff,
/// then File, shows that commit's text (not the one read before) and not
/// line 1 of another version once it lands (design §5.1, §5.6).
#[test]
fn a_saved_work_tree_file_and_a_diff_step_keep_the_place() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = std::env::temp_dir().join(format!("githago-file-display-wip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    githago::use_settings_file(base.join("settings.json"));
    let dir = big_repo("wip");
    let text = |tail: &str| -> String {
        (1..=400)
            .map(|i| {
                if i == 5 {
                    "row number five\n".to_owned()
                } else if i == 165 {
                    format!("{tail}\n")
                } else {
                    format!("row number {i}\n")
                }
            })
            .collect()
    };
    std::fs::write(dir.join("big.txt"), text("tail one")).unwrap();
    let mut app = start(&dir)?;
    open_file_view(&mut app, "big.txt")?;
    app.press("role:button[File]")?;
    app.wait_for_within("id:file-text", WAIT)?;

    // The work in progress, scrolled down.
    app.wait_for_within("label:Work in progress, not committed yet", WAIT)?;
    app.press("label:Work in progress, not committed yet")?;
    app.wait_until("the work in progress selected", WAIT, |s| {
        s.accessibility_state("label:Work in progress, not committed yet").is_ok_and(|a| a.selected)
    })?;
    std::thread::sleep(Duration::from_millis(800));
    app.scroll("id:file-text", Points(3000.0))?;
    app.wait_for_gone("text:/^row number 1$/", WAIT)?;
    let before = row_y(&app, 160).ok_or("row 160 is not shown after scrolling")?;
    assert!(app.screen().matches("text:/^tail one$/")?, "line 165 not in view before the save");

    // Saved in an editor with the last line changed: the text is new, the
    // place the same.
    std::fs::write(dir.join("big.txt"), text("tail two")).unwrap();
    app.wait_for_within("text:/^tail two$/", WAIT)?;
    std::thread::sleep(Duration::from_millis(800));
    assert!(!app.screen().matches("text:/^row number 1$/")?, "a save sends the view to line 1");
    let after = row_y(&app, 160).ok_or("row 160 is gone after the save")?;
    assert!((after - before).abs() < 1.0, "row 160 moved from {before} to {after} on a save");

    // Diff, a step to commit one there, then File: commit one's text.
    app.press("role:button[Diff]")?;
    app.wait_for_within("id:file-diff", WAIT)?;
    app.press("label:/^one, Test, /")?;
    std::thread::sleep(Duration::from_millis(600));
    app.press("role:button[File]")?;
    app.wait_for_within("id:file-text", WAIT)?;
    app.wait_for_within("text:/^row number 5$/", WAIT)?;
    assert!(!app.screen().matches("text:/^row number five$/")?, "another commit's text is shown for this one");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// A long file name leaves Diff, Full and File in the header: they fold
/// into [⋯] last (docs/design/file-display.md §2.2).
#[test]
fn a_long_name_keeps_the_display_words_in_the_header() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = std::env::temp_dir().join(format!("githago-file-display-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    githago::use_settings_file(base.join("settings.json"));
    let dir = repo("long");
    let long = "recruitment-report-admin.registration.ts";
    std::fs::write(dir.join(long), "const x = 1;\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "three"]);
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^three, Test, /", WAIT)?;
    app.press("label:/^three, Test, /")?;
    app.wait_for_within(&format!("label:{long}"), WAIT)?;
    app.press(&format!("label:{long}"))?;
    app.wait_for_within(&format!("label:Show history of {long}"), WAIT)?;
    app.press(&format!("label:Show history of {long}"))?;
    app.wait_for_within(&format!("label:/^History of {long}/"), WAIT)?;
    for word in ["Diff", "Full", "File"] {
        app.wait_for_within(&format!("role:button[{word}]"), WAIT)?;
    }
    app.press("role:button[File]")?;
    app.wait_for_within("id:file-text", WAIT)?;
    assert!(selected(&app, "File"), "the segments show which display is on");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
