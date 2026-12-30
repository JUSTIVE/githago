//! The commit's head (title, author, parents) stays at the top of its
//! details while the message, the checks and the files scroll under it, and
//! CHANGED FILES' header sticks right under it
//! (docs/design/sticky-commit-head.md), headless.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// One commit of 300 files with a 40-line message.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-commit-head-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Ada Tester"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for i in 0..300 {
        std::fs::write(dir.join(format!("f{i:03}.txt")), "x\n").unwrap();
    }
    git(&dir, &["add", "."]);
    let message = std::iter::once("Big change".to_owned()).chain(std::iter::once(String::new())).chain((1..=40).map(|i| format!("line {i} of why"))).collect::<Vec<_>>().join("\n");
    git(&dir, &["commit", "--quiet", "-m", &message]);
    dir
}

/// The app opens its repository through a process-wide call: one window at
/// a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(10);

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

fn at(app: &Headless, selector: &str) -> Result<nsh_engine::Bounds<Points>, String> {
    let l = app.screen().layout(selector)?.ok_or(format!("{selector} is not on screen"))?;
    assert!(!l.hidden && !l.clipped, "{selector} shows whole: {l:?}");
    Ok(l.bounds)
}

#[test]
fn the_head_stays_and_changed_files_sticks_under_it() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^Big change, Ada Tester, /", WAIT)?;
    app.press("label:/^Big change, Ada Tester, /")?;
    app.wait_for_within("label:Changed files (300)", WAIT)?;
    app.settle();
    let top = at(&app, "label:Back to work in progress")?.origin.y.0;

    app.scroll("id:changed-files-header", Points(1500.0))?;
    app.settle();
    let title = at(&app, "id:commit-title")?;
    let author = at(&app, "text:Ada Tester")?;
    let head = at(&app, "id:commit-head")?;
    let header = at(&app, "id:changed-files-header")?;
    assert!(title.origin.y.0 - top < 200.0 && author.origin.y.0 - top < 200.0, "the title and the author are in the pane's top 200 pt");
    assert!(title.origin.y.0 >= head.origin.y.0 && author.origin.y.0 + author.size.height.0 <= head.origin.y.0 + head.size.height.0 + 0.5);
    assert!(head.size.height.0 <= 192.0, "the head is at most 192 pt: {head:?}");
    assert!(
        (header.origin.y.0 - (head.origin.y.0 + head.size.height.0)).abs() <= 1.0,
        "CHANGED FILES sticks right under the head: head {head:?}, header {header:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// CHANGED FILES' header sums the commit's lines: 300 files of one line
/// each, none removed.
#[test]
fn the_header_shows_the_commit_s_total_lines() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^Big change, Ada Tester, /", WAIT)?;
    app.press("label:/^Big change, Ada Tester, /")?;
    app.wait_for_within("label:300 lines added, 0 removed", WAIT)?;
    app.settle();
    app.scroll("id:changed-files-header", Points(1500.0))?;
    app.settle();
    let total = at(&app, "label:300 lines added, 0 removed")?;
    let header = at(&app, "id:changed-files-header")?;
    assert!(
        total.origin.y.0 >= header.origin.y.0 && total.origin.y.0 + total.size.height.0 <= header.origin.y.0 + header.size.height.0 + 0.5,
        "the total sits in CHANGED FILES' header: {total:?} / {header:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn up_never_puts_a_row_under_the_stuck_header() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^Big change, Ada Tester, /", WAIT)?;
    app.press("label:/^Big change, Ada Tester, /")?;
    app.wait_for_within("label:Changed files (300)", WAIT)?;
    // ↩ from the history: the first file row; ↓ walks down the list.
    app.press_key("enter")?;
    app.wait_for_within("label:f000.txt", WAIT)?;
    for _ in 0..40 {
        app.press_key("down")?;
        app.wait(Duration::from_millis(50))?;
    }
    app.settle();
    // The focused row (40) scrolled to just under the stuck header's top.
    let row = app.screen().layout("label:f040.txt")?.ok_or("row 40")?.bounds.origin.y.0;
    app.scroll("label:f040.txt", Points(row - 246.0))?;
    app.settle();
    let header = at(&app, "id:changed-files-header")?;
    let floor = header.origin.y.0 + header.size.height.0;
    let first = 40;
    // ↑ walks back: the row it lands on is never under the stuck header.
    for n in (first - 20..first).rev() {
        app.press_key("up")?;
        app.settle();
        let row = at(&app, &format!("label:f{n:03}.txt"))?;
        assert!(row.origin.y.0 >= floor - 0.5, "row {n} is under the header: {row:?} / floor {floor}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn enter_never_puts_the_first_row_under_the_stuck_header() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^Big change, Ada Tester, /", WAIT)?;
    app.press("label:/^Big change, Ada Tester, /")?;
    app.wait_for_within("label:Changed files (300)", WAIT)?;
    app.settle();
    // Scroll a little into the files: the header sticks, row 0 is made.
    let head = at(&app, "id:commit-head")?;
    let natural = app.screen().layout("id:changed-files-header")?.ok_or("header")?.bounds.origin.y.0;
    app.scroll("id:changed-files-header", Points(natural - (head.origin.y.0 + head.size.height.0) + 36.0))?;
    app.settle();
    app.press_key("enter")?;
    app.wait_for_within("label:f000.txt", WAIT)?;
    app.settle();
    let header = at(&app, "id:changed-files-header")?;
    let row = at(&app, "label:f000.txt")?;
    assert!(row.origin.y.0 >= header.origin.y.0 + header.size.height.0 - 0.5, "row 0 is under the header: {row:?} / {header:?}");
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn tree_enter_never_puts_the_first_row_under_the_stuck_header() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let settings = std::env::temp_dir().join(format!("githago-commit-head-settings-{}.json", std::process::id()));
    std::fs::write(&settings, r#"{"file_view":"tree"}"#).unwrap();
    githago::use_settings_file(&settings);
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^Big change, Ada Tester, /", WAIT)?;
    app.press("label:/^Big change, Ada Tester, /")?;
    app.wait_for_within("label:Changed files (300)", WAIT)?;
    app.settle();
    let head = at(&app, "id:commit-head")?;
    let natural = app.screen().layout("id:changed-files-header")?.ok_or("header")?.bounds.origin.y.0;
    app.scroll("id:changed-files-header", Points(natural - (head.origin.y.0 + head.size.height.0) + 36.0))?;
    app.settle();
    app.press_key("enter")?;
    app.wait_for_within("label:f000.txt", WAIT)?;
    app.settle();
    let header = at(&app, "id:changed-files-header")?;
    let row = at(&app, "label:f000.txt")?;
    assert!(row.origin.y.0 >= header.origin.y.0 + header.size.height.0 - 0.5, "row 0 is under the header: {row:?} / {header:?}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&settings);
    Ok(())
}
