//! File history from a file's diff, headless
//! (docs/design/file-history-from-diff.md): History in a commit's
//! single-file diff opens the file view on the commit being read, and Back
//! returns to the same diff.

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

/// f.txt changes in "one", "two" and "three"; "two" also adds g.txt.
fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-file-history-from-diff-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), "a\nb\nc\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("f.txt"), "a\nB\nc\n").unwrap();
    std::fs::write(dir.join("g.txt"), "g\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "two"]);
    std::fs::write(dir.join("f.txt"), "a\nB\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "three"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

/// One window at a time: the repository to open is the process's.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn history_from_a_diff_keeps_the_commit_and_back_returns_to_it() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("back");
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    // "two" is not the newest commit of f.txt.
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.press("label:f.txt")?;
    let two = git(&dir, &["rev-parse", "--short=7", "HEAD~1"]).trim().to_owned();
    app.wait_for_within(&format!("text:Commit {two}"), WAIT)?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait_for_within("label:Show blame of f.txt", WAIT)?;

    // History: the file's three commits, "two" selected, the diff unchanged.
    app.press("label:Show history of f.txt")?;
    app.wait_for_within("label:History of f.txt, 3 commits", WAIT)?;
    app.wait_until("two selected", WAIT, |s| s.accessibility_state("label:/^two, Test, /").is_ok_and(|a| a.selected))?;
    app.wait_for_within(&format!("text:Commit {two}"), WAIT)?;
    app.wait_for_within("label:Back to diff of f.txt", WAIT)?;

    // Another commit's diff, then Back: the diff opened from.
    app.press("label:/^three, Test, /")?;
    let three = git(&dir, &["rev-parse", "--short=7", "HEAD"]).trim().to_owned();
    app.wait_for_within(&format!("text:Commit {three}"), WAIT)?;
    app.press("label:Back to diff of f.txt")?;
    app.wait_for_gone("label:History of f.txt, 3 commits", WAIT)?;
    app.wait_for_within(&format!("text:Commit {two}"), WAIT)?;
    app.wait_for_within("label:Back to history", WAIT)?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;

    // Escape from the file view returns to the diff too.
    app.press("label:Show blame of f.txt")?;
    app.wait_for_within("label:Back to diff of f.txt", WAIT)?;
    app.press_key("escape")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    // The keyboard lands on the diff's History button: Space presses it.
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.press_key("space")?;
    app.wait_for_within("label:Back to diff of f.txt", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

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

/// The file view's parts: FILE HISTORY is a column with no ×, the right
/// pane is the Commit pane of the selected row (not the history's
/// details, whose selection stays), and another file pressed in its
/// CHANGED FILES moves the file view to that file at the same commit.
#[test]
fn the_column_and_the_commit_pane_follow_the_file() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("column");
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.press("label:Show history of f.txt")?;
    let two = git(&dir, &["rev-parse", "--short=7", "HEAD~1"]).trim().to_owned();

    // The column, the list and the Commit pane, as groups.
    app.wait_for_within("label:File history", WAIT)?;
    app.wait_for_within("text:FILE HISTORY", WAIT)?;
    app.wait_for_within("label:History of f.txt, 3 commits", WAIT)?;
    app.wait_for_within(&format!("label:Commit {two}"), WAIT)?;
    assert!(!app.screen().matches("label:Close file history")?, "the column has no ×");
    assert!(!app.screen().matches("label:Back to work in progress")?, "the Commit pane has no ×");
    assert!(!app.screen().shows("View all changes"), "no View all changes in the Commit pane");

    // Another file of the commit: the file view moves to it, at "two".
    app.press("label:g.txt")?;
    app.wait_for_within("label:History of g.txt, 1 commits", WAIT)?;
    app.wait_until("two selected", WAIT, |s| s.accessibility_state("label:/^two, Test, /").is_ok_and(|a| a.selected))?;
    app.wait_for_within(&format!("label:Commit {two}"), WAIT)?;
    // Back still returns to the diff the view was opened from.
    app.press("label:Back to diff of f.txt")?;
    app.wait_for_gone("label:File history", WAIT)?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The work in progress's row: the Commit pane says it is not committed
/// and how the file is changed, and the file view's hunk buttons stage a
/// hunk and the line follows (partly staged, then staged). The keyboard's
/// return to the pressed button is `Shown::refocus_after_press`, the one
/// function the diff pane's and the file view's hunk headers share.
#[test]
fn the_work_in_progress_row_stages_hunks_from_the_file_view() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("hunk");
    let text = |f: &dyn Fn(usize) -> String| {
        (1..=40).fold(String::new(), |mut all, n| {
            all.push_str(&f(n));
            all.push('\n');
            all
        })
    };
    std::fs::write(dir.join("long.txt"), text(&|n| format!("l{n}"))).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "long"]);
    std::fs::write(dir.join("long.txt"), text(&|n| if n == 2 || n == 38 { format!("L{n}") } else { format!("l{n}") })).unwrap();
    let mut app = start(&dir)?;
    app.wait_for_within("label:Unstaged files (1)", WAIT)?;
    app.press("label:long.txt")?;
    app.wait_for_within("label:Show history of long.txt", WAIT)?;
    app.press("label:Show history of long.txt")?;
    app.wait_for_within("text:Not committed yet", WAIT)?;
    app.wait_for_within("text:Modified · not staged", WAIT)?;
    app.wait_for_within("label:Open long.txt in Changes", WAIT)?;
    app.wait_for_within("label:/^Stage lines 1 to /", WAIT)?;
    app.press("label:/^Stage lines 1 to /")?;
    let d = dir.clone();
    let cached = move |what: &str| git(&d, &["diff", "--cached", "--", "long.txt"]).contains(what);
    let first = cached.clone();
    app.wait_until("the first hunk staged", WAIT, move |_| first("+L2\n"))?;
    // The patch is read again; the keyboard is on the same place's button.
    app.wait_for_within("text:Modified · partly staged", WAIT)?;
    // The remaining hunk's button is there, and stages it.
    app.wait_for_within("label:/^Stage lines /", WAIT)?;
    app.press("label:/^Stage lines /")?;
    app.wait_until("the second hunk staged too", WAIT, move |_| cached("+L38\n"))?;
    app.wait_for_within("text:Modified · staged", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A long folder in a narrow diff: the header leaves no gap where the
/// folder was (the name sits right after Back plus the header's gap), and
/// the folder is never a lone letter.
#[test]
fn a_long_folder_in_a_narrow_header_leaves_no_gap() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("deep");
    let deep = "yoshi/app/[lang]/(main)/analytics/components";
    std::fs::create_dir_all(dir.join(deep)).unwrap();
    std::fs::write(dir.join(deep).join("Analytics.tsx"), "x\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "deep"]);
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(900.0), Points(700.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:/^deep, Test, /", WAIT)?;
    app.press("label:/^deep, Test, /")?;
    app.wait_for_within("label:/Analytics.tsx/", WAIT)?;
    app.press("label:/Analytics.tsx/")?;
    app.wait_for_within("text:Analytics.tsx", WAIT)?;
    // Narrow: `…/` or nothing, and the name follows Back at the header's
    // gap; wide: the folder cut at its head, never under its minimum.
    for (w, wide) in [(900.0, false), (940.0, false), (1200.0, true), (900.0, false)] {
        app.set_viewport(Size::new(Points(w), Points(700.0)))?;
        std::thread::sleep(Duration::from_millis(800));
        let nodes = app.screen().layout_nodes();
        let text = |n: &nsh_testing::LayoutNode| {
            n.text.as_ref().map(|t| format!("{t:?}").split("text: \"").nth(1).unwrap_or("").split('"').next().unwrap_or("").to_owned())
        };
        let name = nodes.iter().find(|n| text(n).as_deref() == Some("Analytics.tsx") && n.bounds.origin.y.0 < 80.0).ok_or("no name")?;
        // Not the zero-size box the header measures the folder's own width in.
        let measuring = |n: &nsh_testing::LayoutNode| nodes.iter().any(|p| p.id == n.parent && p.bounds.size.width.0 == 0.0);
        // The folder's text and `…/` are views of their own: the one shown.
        let folder = nodes
            .iter()
            .filter(|n| {
                text(n).is_some_and(|t| (t.contains('…') || t.contains("yoshi")) && t.ends_with('/'))
                    && n.bounds.origin.y.0 < 80.0
                    && !measuring(n)
            })
            .max_by(|a, b| a.bounds.size.width.0.total_cmp(&b.bounds.size.width.0));
        let name_x = name.bounds.origin.x.0;
        let folder_w = folder.map_or(0.0, |f| f.bounds.size.width.0);
        if wide {
            assert!(folder_w >= 120.0, "at {w}: the folder is {folder_w} wide");
        } else {
            assert!(folder_w == 0.0 || folder_w <= 30.0, "at {w}: a cut folder of {folder_w}");
        }
        // Back: the 24 pt button nearest left of what follows it.
        let first = folder.filter(|f| f.bounds.size.width.0 > 0.0).map_or(name_x, |f| f.bounds.origin.x.0);
        let back = nodes
            .iter()
            .filter(|n| {
                text(n).is_none()
                    && (n.bounds.size.width.0 - 24.0).abs() < 0.5
                    && (n.bounds.origin.y.0 - name.bounds.origin.y.0).abs() < 20.0
            })
            .filter(|n| n.bounds.origin.x.0 + 24.0 <= first + 0.5)
            .max_by(|a, b| a.bounds.origin.x.0.total_cmp(&b.bounds.origin.x.0))
            .ok_or_else(|| format!("no Back at {w}"))?;
        let gap = first - (back.bounds.origin.x.0 + 24.0);
        assert!(gap < 10.0, "at {w}: {gap} points between Back and the path");
    }
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Another file pressed in the Commit pane of a row the view was not
/// opened from: the pane keeps that commit the whole time (no blank
/// header while the list is read again).
#[test]
fn the_commit_pane_keeps_its_commit_when_the_file_changes() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("keeps");
    std::fs::write(dir.join("f.txt"), "a\nB\nD\n").unwrap();
    std::fs::write(dir.join("g.txt"), "g2\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "four"]);
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^four, Test, /", WAIT)?;
    app.press("label:/^four, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.press("label:Show history of f.txt")?;
    app.wait_for_within("label:History of f.txt, 4 commits", WAIT)?;
    // A row the view was not opened from.
    app.press("label:/^two, Test, /")?;
    let two = git(&dir, &["rev-parse", "--short=7", "HEAD~2"]).trim().to_owned();
    let pane = format!("label:Commit {two}");
    app.wait_for_within(&pane, WAIT)?;
    app.wait_for_within("label:g.txt", WAIT)?;

    // The pane's body is not made again (that is what a blank header, a
    // second read and the rise would come with): the row pressed is the
    // same view after the list is read.
    let rows = |app: &Headless| -> Vec<_> {
        app.screen()
            .layout_nodes()
            .into_iter()
            .filter(|n| n.bounds.origin.x.0 > 1000.0 && n.text.as_ref().is_some_and(|t| format!("{t:?}").contains("text: \"g.txt\"")))
            .map(|n| n.id)
            .collect()
    };
    let before = rows(&app);
    assert!(!before.is_empty(), "the g.txt row of the Commit pane");
    app.press("label:g.txt")?;
    app.wait_for_within("label:History of g.txt, 2 commits", WAIT)?;
    app.wait_for_within(&pane, WAIT)?;
    assert_eq!(rows(&app), before, "the Commit pane's body was made again for the same commit");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The file view's header keeps its folder (or `…/`) after History from a
/// diff: the folder's mode is worked out again once the flight lets go of
/// the name, never left at "not at all" by a measure taken mid-flight.
#[test]
fn the_file_view_header_keeps_its_folder_after_history_from_a_diff() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("folder");
    let deep = "backend/src/services/account";
    std::fs::create_dir_all(dir.join(deep)).unwrap();
    std::fs::write(dir.join(deep).join("enforcement.service.ts"), "x\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "deep"]);
    let mut app = start(&dir)?;
    app.wait_for_within("label:/^deep, Test, /", WAIT)?;
    app.press("label:/^deep, Test, /")?;
    app.wait_for_within("label:/enforcement.service.ts/", WAIT)?;
    app.press("label:/enforcement.service.ts/")?;
    app.wait_for_within("label:Show history of enforcement.service.ts", WAIT)?;
    app.press("label:Show history of enforcement.service.ts")?;
    app.wait_for_within("label:Back to diff of enforcement.service.ts", WAIT)?;
    std::thread::sleep(Duration::from_millis(1500));
    let nodes = app.screen().layout_nodes();
    let text = |n: &nsh_testing::LayoutNode| {
        n.text.as_ref().map(|t| format!("{t:?}").split("text: \"").nth(1).unwrap_or("").split('"').next().unwrap_or("").to_owned())
    };
    let measuring = |n: &nsh_testing::LayoutNode| nodes.iter().any(|p| p.id == n.parent && p.bounds.size.width.0 == 0.0);
    let folder = nodes
        .iter()
        .filter(|n| {
            text(n).is_some_and(|t| (t.contains('…') || t.contains("backend")) && t.ends_with('/'))
                && n.bounds.origin.y.0 < 80.0
                && !measuring(n)
        })
        .max_by(|a, b| a.bounds.size.width.0.total_cmp(&b.bounds.size.width.0));
    let w = folder.map_or(0.0, |f| f.bounds.size.width.0);
    assert!(w >= 10.0, "the header's folder is {w} wide at rest");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
