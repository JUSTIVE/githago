//! Shared element flights, headless (docs/design/shared-element-transitions.md):
//! which transitions carry a shared element and which do not, where each
//! starts and ends (the probe, `githago::flight_probe`), and that reduced
//! motion has none. nsh moves a view natively, so the middle of a move is
//! not on any screen the test host can read; the probe is the record.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use githago::flight_probe as probe;
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// f.txt changes in "one", "two" and "three"; "two" also adds g.txt.
fn repo(tag: &str) -> PathBuf {
    repo_with(tag, |_| {})
}

/// [`repo`], then `more` on it.
fn repo_with(tag: &str, more: impl FnOnce(&Path)) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-flight-{tag}-{}", std::process::id()));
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
    more(&dir);
    dir
}

const WAIT: Duration = Duration::from_secs(10);
/// Longer than a flight and the pause after it (`flight::life`).
const SETTLED: Duration = Duration::from_millis(500);

/// One window at a time: the repository to open is the process's.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn start(dir: &Path, reduce_motion: bool) -> Result<Headless, String> {
    start_with(&[dir], reduce_motion)
}

/// [`start`] with each of `dirs` open, a tab each, the first shown.
fn start_with(dirs: &[&Path], reduce_motion: bool) -> Result<Headless, String> {
    githago::use_scale(1.0);
    for dir in dirs {
        githago::open_repository(dir);
    }
    probe::clear();
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, reduce_motion, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// The moves of `kind` logged so far.
fn moves(kind: &str) -> Vec<probe::Move> {
    probe::moves().into_iter().filter(|m| m.kind == kind).collect()
}

/// Opens "two", then f.txt's diff from its CHANGED FILES row.
fn open_diff(app: &mut Headless) -> Result<(), String> {
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    // The pointer on the row mounts its twin, which is keyed a frame later
    // and measured: then the row is pressed.
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(300))?;
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    Ok(())
}

#[test]
fn a_row_opens_into_the_diff_and_the_header_goes_to_the_file_view_and_back() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("moves");
    let mut app = start(&dir, false)?;
    open_diff(&mut app)?;
    app.wait(SETTLED)?;

    // T4: the file's name leaves the row, in the side pane, for the header,
    // in the middle: to the left and up.
    let names = moves("name");
    assert_eq!(names.len(), 1, "one name flight: {:?}", probe::lines());
    let name = &names[0];
    assert!(name.key.ends_with("/open/f.txt"), "{name:?}");
    assert!(name.start.x > name.target.x + 200.0, "from the side pane to the middle: {name:?}");
    assert!((name.start.w - name.target.w).abs() < 12.0, "the same type size at both ends: {name:?}");
    assert!(name.ancestors.contains("opacity=1.00 translate=0.0"), "{name:?}");
    assert!(name.ancestors.contains("(read)"), "the pane's own values, read at the first frame: {name:?}");

    // T7: the leading group moves right by FILE HISTORY's width, on the same line.
    app.press("label:Show history of f.txt")?;
    app.wait_for_within("label:Back to diff of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    let leads = moves("lead");
    assert_eq!(leads.len(), 1, "{:?}", probe::lines());
    let (start, target) = (leads[0].start, leads[0].target);
    assert!((target.x - start.x - 256.0).abs() <= 0.5, "T7 runs +256: {:?}", leads[0]);
    assert!((target.y - start.y).abs() <= 0.5, "T7 stays on its line: {:?}", leads[0]);
    assert!(leads[0].ancestors.contains("opacity=1.00 translate=0.0"), "{:?}", leads[0]);

    // T8: Back is the way it came.
    app.press("label:Back to diff of f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    let leads = moves("lead");
    assert_eq!(leads.len(), 2, "{:?}", probe::lines());
    assert!((leads[1].start.x - leads[1].target.x - 256.0).abs() <= 0.5, "T8 runs -256: {:?}", leads[1]);
    assert!((leads[1].target.y - leads[1].start.y).abs() <= 0.5, "{:?}", leads[1]);
    assert!(leads[1].ancestors.contains("opacity=1.00 translate=0.0"), "{:?}", leads[1]);

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn nothing_flies_within_a_pane_or_to_the_history() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("within");
    let mut app = start(&dir, false)?;
    open_diff(&mut app)?;
    app.wait(SETTLED)?;
    let before = probe::moves().len();

    // T15: another file of the commit, in the open diff: browsing is instant.
    app.press("label:g.txt")?;
    app.wait_for_within("label:Show history of g.txt", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(probe::moves().len(), before, "no flight within a pane: {:?}", probe::lines());

    // T10: Escape returns to the history; nothing flies back to the row.
    app.press_key("escape")?;
    app.wait_for_gone("label:Show history of g.txt", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(probe::moves().len(), before, "no flight back to a row: {:?}", probe::lines());

    // T3: the details' View all changes: the whole diff has no path, so no
    // name and no leading group to fly.
    app.press("text:View all changes")?;
    app.wait_for_within("text:All changes", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(probe::moves().len(), before, "no flight for the whole diff: {:?}", probe::lines());

    // T2: Space on the history's row, the same whole diff from the history.
    app.press_key("escape")?;
    app.wait_for_gone("text:All changes", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("space")?;
    app.wait_for_within("text:All changes", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(probe::moves().len(), before, "no flight for Space's whole diff: {:?}", probe::lines());

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn twins_are_mounted_with_nothing_open_and_keys_carry_the_repository() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("twins");
    let mut app = start(&dir, false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.wait(Duration::from_millis(400))?;
    let repo = dir.display().to_string();
    let open = |rests: &std::collections::HashMap<String, probe::Frame>| {
        let mut keys: Vec<String> = rests.keys().filter(|k| k.contains("/open/")).cloned().collect();
        keys.sort();
        keys
    };
    assert!(open(&probe::rests()).is_empty(), "no twin in a row nothing is on: {:?}", probe::rests().keys().collect::<Vec<_>>());
    app.hover("label:g.txt")?;
    app.wait(Duration::from_millis(400))?;
    assert_eq!(
        open(&probe::rests()),
        vec![format!("{repo}/open/g.txt")],
        "one twin, in the row the pointer is on, keyed with the repository"
    );
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(400))?;
    assert_eq!(open(&probe::rests()), vec![format!("{repo}/open/f.txt")], "the twin follows the pointer");

    // A diff open over the history releases every twin.
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(Duration::from_millis(400))?;
    assert!(open(&probe::rests()).is_empty(), "no twin under an open diff: {:?}", probe::rests().keys().collect::<Vec<_>>());

    // The name is keyed only as the header is made, so it is no source later.
    app.press_key("escape")?;
    app.wait_for_gone("label:Show history of f.txt", WAIT)?;
    app.wait(Duration::from_millis(400))?;
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(400))?;
    assert_eq!(open(&probe::rests()).len(), 1, "a twin again once the history shows and a row is under the pointer");
    assert!(moves("name").len() <= 1, "{:?}", probe::lines());

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn browsing_starts_no_flight() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("browse");
    let mut app = start(&dir, false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    // A twin is on show, under the pointer, as the history is browsed.
    app.hover("label:f.txt")?;
    app.wait(SETTLED)?;
    assert!(probe::moves().is_empty(), "{:?}", probe::lines());

    // T1: up and down through the history; each commit's details are made
    // again with the same file's row, and no twin pairs with another.
    //
    // What the probe can see here: a move is logged when a view is made
    // keyed while another view with its key rests (the app's registry), so
    // a header name or leading group made against a twin would show. What
    // it cannot see: a twin made in the commit another twin leaves, as the
    // details are made again for the next commit, or as Insights opens over
    // them. A twin is keyed a frame after it is made, so it carries no key
    // in that commit and the probe has nothing to log whatever nsh did; that
    // it pairs with nothing is held by `specs/SharedFlightTwins.tla`
    // (`NoFlightIntoTwin`), not by this test. Nor does the probe read nsh's
    // own pairing: it is the app's record of where a source rested.
    for key in ["up", "down", "down", "up", "down"] {
        app.press_key(key)?;
        app.wait(Duration::from_millis(250))?;
        assert!(probe::moves().is_empty(), "{key}: {:?}", probe::lines());
    }

    // Insights opens and closes over the history, twins and all.
    app.press_key("mod+shift+i")?;
    app.wait(SETTLED)?;
    app.press_key("mod+shift+i")?;
    app.wait(SETTLED)?;
    assert!(probe::moves().is_empty(), "Insights: {:?}", probe::lines());

    // T13: the palette to a commit.
    app.press_key("mod+k")?;
    app.wait_for_within("label:Command palette", WAIT)?;
    app.type_text("label:Search commands, repositories, branches and commits", "one")?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("enter")?;
    app.wait(SETTLED)?;
    assert!(probe::moves().is_empty(), "palette: {:?}", probe::lines());

    // T15: up and down through CHANGED FILES with the diff open.
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(300))?;
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    let before = probe::moves().len();
    for key in ["down", "down", "up", "down"] {
        app.press_key(key)?;
        app.wait(Duration::from_millis(250))?;
        assert_eq!(probe::moves().len(), before, "{key}: {:?}", probe::lines());
    }

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn a_resize_during_a_flight_leaves_the_end_screens_right() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("resize");
    let mut app = start(&dir, false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(300))?;
    app.press("label:f.txt")?;
    // The window changes size twice while the name is still on its way.
    app.set_viewport(Size::new(Points(1180.0), Points(760.0)))?;
    app.set_viewport(Size::new(Points(1440.0), Points(900.0)))?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    assert!(app.screen().matches("label:Back to history")?, "the diff is the end screen");
    // It closes and opens again, and the flight runs again from the new frames.
    let first = moves("name").len();
    app.press_key("escape")?;
    app.wait_for_gone("label:Show history of f.txt", WAIT)?;
    app.hover("label:f.txt")?;
    app.wait(SETTLED)?;
    app.press("label:f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    let names = moves("name");
    assert!(names.len() <= first + 1, "at most one flight a press: {:?}", probe::lines());
    // The second press, from a row at rest under the pointer, flies: the
    // end condition below is about a move that was made.
    assert_eq!(names.len(), first + 1, "the second press flies: {:?}", probe::lines());
    let last = names.last().expect("a name move");
    assert!(last.target.x > 0.0 && last.target.x + last.target.w <= 1440.0, "ends inside the window: {last:?}");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn reduced_motion_has_no_flight_and_the_same_end_screens() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("reduced");
    let mut app = start(&dir, true)?;
    open_diff(&mut app)?;
    app.press("label:Show history of f.txt")?;
    app.wait_for_within("label:Back to diff of f.txt", WAIT)?;
    app.wait_for_within("text:FILE HISTORY", WAIT)?;
    app.press("label:Back to diff of f.txt")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    assert!(probe::moves().is_empty(), "no flight under reduced motion: {:?}", probe::lines());
    assert!(probe::rests().is_empty(), "nothing is keyed under reduced motion: {:?}", probe::rests().keys().collect::<Vec<_>>());
    // The end screen is the diff of f.txt, as with motion.
    assert!(app.screen().matches("label:Back to history")?);
    assert!(!app.screen().shows("FILE HISTORY"));

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Waits for the file's menu of `row` and chooses File History: the file
/// view with no diff behind it.
fn file_history_of(app: &mut Headless, row: &str) -> Result<(), String> {
    app.right_click(row)?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("File History")
}

#[test]
fn a_row_focused_from_the_keyboard_flies_on_return() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("keys");
    let mut app = start(&dir, false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    // ↩ in the history gives the first CHANGED FILES row the keyboard: the
    // pointer is on the history's row, so the focus alone mounts the twin.
    app.press_key("enter")?;
    app.wait(Duration::from_millis(400))?;
    let repo = dir.display().to_string();
    assert!(
        probe::rests().contains_key(&format!("{repo}/open/f.txt")),
        "the focused row holds a twin: {:?}",
        probe::rests().keys().collect::<Vec<_>>()
    );
    // The pointer passing over the focused row and leaving does not take
    // the twin away: the focus still holds it.
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(100))?;
    app.hover("label:/^two, Test, /")?;
    app.wait(Duration::from_millis(300))?;
    assert!(
        probe::rests().contains_key(&format!("{repo}/open/f.txt")),
        "the pointer leaving keeps the focused row's twin: {:?}",
        probe::rests().keys().collect::<Vec<_>>()
    );
    app.press_key("enter")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    let names = moves("name");
    assert_eq!(names.len(), 1, "one name flight from the focused row: {:?}", probe::lines());
    assert!(names[0].key.ends_with("/open/f.txt"), "{:?}", names[0]);
    assert!(names[0].start.x > names[0].target.x + 200.0, "from the side pane to the middle: {:?}", names[0]);

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn transitions_with_no_shared_element_start_no_flight() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // A branch at "one" for the sidebar (T12) and f.txt changed in the work
    // tree, so its file view has a work in progress to open in Changes (T16).
    let dir = repo_with("none", |dir| {
        git(dir, &["branch", "side", "HEAD~2"]);
        std::fs::write(dir.join("f.txt"), "a\nB\nC\nd\n").unwrap();
    });
    let settings = dir.with_extension("settings.json");
    githago::use_settings_file(&settings);
    let mut app = start(&dir, false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:g.txt", WAIT)?;
    // A twin on show throughout, under the pointer.
    let armed = |app: &mut Headless| -> Result<(), String> {
        app.hover("label:g.txt")?;
        app.wait(Duration::from_millis(300))
    };
    armed(&mut app)?;
    let none = |what: &str| assert!(probe::moves().is_empty(), "{what}: {:?}", probe::lines());

    // T12: a sidebar branch's row selects and reveals its commit.
    app.press("label:/^side(,|$)/")?;
    app.wait_for_within("label:/^one, Test, /", WAIT)?;
    app.wait(SETTLED)?;
    none("T12, a branch's row");

    // T17: Settings over the repository, and back.
    app.press("label:/^two, Test, /")?;
    armed(&mut app)?;
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("label:Close settings")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.wait(SETTLED)?;
    none("T17, Settings");

    // T9: File History from the row's menu (no diff behind it), then Back
    // to the history, which has no header to fly to.
    //
    // The menu is the row's own, and the row is armed (the pointer is on
    // it), so the row's name flies to the file view's header as from an
    // Insights row (T11): one name move, of that file, and nothing else.
    file_history_of(&mut app, "label:g.txt")?;
    app.wait_for_within("label:/^History of g.txt, /", WAIT)?;
    app.wait(SETTLED)?;
    let names = moves("name");
    assert!(names.len() <= 1 && names.iter().all(|m| m.key.ends_with("/open/g.txt")), "the row's own name at most: {:?}", probe::lines());
    assert!(moves("lead").is_empty(), "no leading group: there was no header: {:?}", probe::lines());
    let before = probe::moves().len();
    app.press("label:Back to history")?;
    app.wait_for_gone("label:/^History of g.txt, /", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(probe::moves().len(), before, "T9, the file view's Back to the history: {:?}", probe::lines());

    // T16: f.txt's file view, its work in progress, Open in Changes: the
    // leading group goes from the file view's header to the diff's, the
    // same path (a positive flight, as T8), and nothing else flies.
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    file_history_of(&mut app, "label:f.txt")?;
    app.wait_for_within("label:/^History of f.txt, /", WAIT)?;
    app.wait_for_within("label:Open f.txt in Changes", WAIT)?;
    app.wait(SETTLED)?;
    let names = moves("name").len();
    app.press("label:Open f.txt in Changes")?;
    app.wait_for_within("label:Show history of f.txt", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(moves("name").len(), names, "T16 flies no name: {:?}", probe::lines());
    let leads = moves("lead");
    assert_eq!(leads.len(), 1, "T16: the leading group, once: {:?}", probe::lines());
    let m = &leads[0];
    assert!(m.key.ends_with("/lead/f.txt"), "{m:?}");
    assert!((m.start.x - m.target.x - 256.0).abs() <= 0.5, "T16 runs -256, as T8: {m:?}");
    assert!((m.target.y - m.start.y).abs() <= 0.5, "on its line: {m:?}");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&settings);
    Ok(())
}

#[test]
fn another_tab_never_pairs() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (alpha, beta) = (repo("tab-a"), repo("tab-b"));
    let mut app = start_with(&[&alpha, &beta], false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(300))?;
    // T14: to the other repository and back, with a twin on show in the
    // first and the same commit, file and rows in the second.
    for key in ["mod+2", "mod+1", "mod+2"] {
        app.press_key(key)?;
        app.wait(SETTLED)?;
    }
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("label:f.txt", WAIT)?;
    app.hover("label:f.txt")?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("mod+1")?;
    app.wait(SETTLED)?;
    assert!(probe::moves().is_empty(), "T14, a tab switch: {:?}", probe::lines());

    drop(app);
    let _ = std::fs::remove_dir_all(&alpha);
    let _ = std::fs::remove_dir_all(&beta);
    Ok(())
}

#[test]
fn an_insights_row_flies_into_the_file_view_and_back_flies_nothing() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("insights");
    let mut app = start(&dir, false)?;
    app.wait_for_within("label:/^two, Test, /", WAIT)?;
    app.press_key("mod+shift+i")?;
    let row = "label:/^f\\.txt, 3 commits, .*Show its history$/";
    app.wait_for_within(row, WAIT)?;
    app.wait(SETTLED)?;
    let repo = dir.display().to_string();
    assert!(
        !probe::rests().keys().any(|k| k.contains("/open/")),
        "no twin in a row nothing is on: {:?}",
        probe::rests().keys().collect::<Vec<_>>()
    );
    // T11: the pointer on the Files row mounts its twin; pressed, the name
    // flies to the file view's header.
    app.hover(row)?;
    app.wait(Duration::from_millis(400))?;
    assert!(probe::rests().contains_key(&format!("{repo}/open/f.txt")), "{:?}", probe::rests().keys().collect::<Vec<_>>());
    app.press(row)?;
    app.wait_for_within("label:/^History of f.txt, /", WAIT)?;
    app.wait(SETTLED)?;
    let names = moves("name");
    assert_eq!(names.len(), 1, "T11: one name flight: {:?}", probe::lines());
    assert!(names[0].key.ends_with("/open/f.txt"), "{:?}", names[0]);

    // T9: Back from that file view: no header behind it, nothing flies.
    let before = probe::moves().len();
    app.press("label:/^Back to /")?;
    app.wait_for_gone("label:/^History of f.txt, /", WAIT)?;
    app.wait(SETTLED)?;
    assert_eq!(probe::moves().len(), before, "T9: {:?}", probe::lines());

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
