//! The sidebar mounts only what can show (docs/design/perf-pass.md, P1),
//! headless: a folded section makes no rows, an open one makes the rows
//! near its viewport and reaches every other by scrolling and by Tab, and
//! a refresh that changes only the work tree's status works out the graph
//! no more.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository with 150 branches and 300 tags, all on one commit.
fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-virtual-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    // One `update-ref` per ref is slow: write them in one go.
    let heads = (0..150).map(|i| format!("create refs/heads/b{i:03} HEAD\n"));
    let tags = (0..300).map(|i| format!("create refs/tags/t{i:03} HEAD\n"));
    let refs: String = heads.chain(tags).collect();
    let mut child =
        Command::new("git").arg("-C").arg(&dir).args(["update-ref", "--stdin"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), refs.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    dir
}

/// The app opens its repository through a process-wide call: one window
/// at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(10);

fn start(dir: &Path) -> Result<Headless, String> {
    githago::use_scale(1.0);
    githago::open_repository(dir);
    // The simulator gives a view its own keys as Linux does.
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

#[test]
fn the_sidebar_makes_only_what_shows() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = repo("all");
    let mut app = start(&dir)?;
    app.wait_for_within("label:b001", WAIT)?;

    // A folded section makes no rows; an open one the rows near its viewport.
    assert!(!app.shows("t000"), "a folded section makes no rows");
    assert!(app.shows("b000") && !app.shows("b149"), "an open one makes the rows near its viewport");
    app.press("label:Tags (300)")?;
    app.wait_for_within("text:t000", WAIT)?;
    assert!(!app.shows("t299"), "TAGS makes only the rows near its viewport");
    // Scrolled to its end, the last tag shows.
    app.scroll("id:tags-list", Points(1.0e6))?;
    app.wait_for_within("text:t299", WAIT)?;
    assert!(!app.shows("t000"), "the first rows are out of the list");
    app.press("label:Tags (300)")?;

    // Tab walks every row of LOCAL in order, made or not.
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = asked.clone();
    let delete = Arc::new(Mutex::new(false));
    let acting = delete.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push(d.title.clone().unwrap_or_default());
        DialogAnswer::Press(if *acting.lock().unwrap() { "Delete" } else { "Cancel" }.into())
    });
    // Which row has the focus: ⌘⌫ asks to delete it, and is cancelled.
    let focused = |app: &mut Headless| -> Result<Option<String>, String> {
        asked.lock().unwrap().clear();
        app.press_key("cmd+backspace")?;
        for _ in 0..40 {
            if let Some(title) = asked.lock().unwrap().first() {
                return Ok(Some(title.clone()));
            }
            app.wait(Duration::from_millis(25))?;
        }
        Ok(None)
    };
    app.press_key("mod+alt+f")?;
    // The filter, LOCAL's header, then its rows: `main` first (the
    // checked-out branch cannot be deleted: no alert), then b000, b001, ….
    for _ in 0..2 {
        app.press_key("tab")?;
    }
    for i in [0, 1, 2] {
        app.press_key("tab")?;
        let want = format!("Delete branch b{i:03}?");
        assert_eq!(focused(&mut app)?.as_deref(), Some(want.as_str()), "row {i}");
    }
    // Past the rows that are made: every row in order, the list scrolling.
    let mut at = 2;
    while at < 120 {
        app.press_key("tab")?;
        at += 1;
        if at % 20 == 0 {
            let want = format!("Delete branch b{at:03}?");
            assert_eq!(focused(&mut app)?.as_deref(), Some(want.as_str()), "row {at}");
        }
    }
    app.press_key("shift+tab")?;
    let want = format!("Delete branch b{:03}?", at - 1);
    assert_eq!(focused(&mut app)?.as_deref(), Some(want.as_str()), "Shift+Tab goes up one row");

    // Deleting a branch whose row has scrolled out of view: the next row has
    // the keyboard, and is in view.
    app.scroll("id:local-list", Points(1.0e6))?;
    app.wait(Duration::from_millis(300))?;
    assert!(app.shows("b149") && !app.shows("b000"), "the list is scrolled to its end");
    *delete.lock().unwrap() = true;
    app.press_key("cmd+backspace")?;
    app.wait_for_within("label:Local (150)", WAIT)?;
    app.wait(Duration::from_millis(500))?;
    *delete.lock().unwrap() = false;
    assert_eq!(focused(&mut app)?.as_deref(), Some("Delete branch b120?"), "the next row has the keyboard");
    assert!(app.shows("b120"), "and it is in view");
    // A refresh that changes only the status works out no graph.
    app.wait(Duration::from_secs(1))?;
    let before = githago::probe::graph_runs_of(&dir);
    assert!(before > 0, "the first read worked the graph out");
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();
    app.wait_for_within("text:Work in progress", WAIT)?;
    app.wait(Duration::from_millis(500))?;
    assert_eq!(githago::probe::graph_runs_of(&dir), before, "the graph is not worked out again");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A wait for a row's cell ends with the keyboard's move: folding the
/// section, or putting the keyboard in the filter, during it leaves the
/// keyboard where the user put it, and a later unfold does not pull it
/// to the row.
#[test]
fn a_wait_for_a_cell_gives_way_to_the_user() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = repo("wait");
    let mut app = start(&dir)?;
    app.wait_for_within("label:b001", WAIT)?;
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = asked.clone();
    let delete = Arc::new(Mutex::new(false));
    let acting = delete.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push(d.title.clone().unwrap_or_default());
        DialogAnswer::Press(if *acting.lock().unwrap() { "Delete" } else { "Cancel" }.into())
    });
    // Whether ⌘⌫ finds a row with the keyboard.
    let on_a_row = |app: &mut Headless| -> Result<bool, String> {
        asked.lock().unwrap().clear();
        app.press_key("cmd+backspace")?;
        for _ in 0..20 {
            if !asked.lock().unwrap().is_empty() {
                return Ok(true);
            }
            app.wait(Duration::from_millis(25))?;
        }
        Ok(false)
    };
    // A delete of a row scrolled away asks the list to scroll to its next
    // row, and waits there for the cell; the section is folded at once.
    app.scroll("id:local-list", Points(1.0e6))?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("mod+alt+f")?;
    for _ in 0..3 {
        app.press_key("tab")?;
    }
    *delete.lock().unwrap() = true;
    app.press_key("cmd+backspace")?;
    app.press("label:Local (149)").or_else(|_| app.press("label:Local (150)"))?;
    app.wait(Duration::from_millis(1500))?;
    *delete.lock().unwrap() = false;
    // Unfolded later, no row takes the keyboard.
    app.press("label:Local (149)").or_else(|_| app.press("label:Local (150)"))?;
    app.wait(Duration::from_millis(500))?;
    assert!(!on_a_row(&mut app)?, "a wait that ended does not pull the keyboard to a row");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Shift+Tab from the header after LOCAL goes to LOCAL's last row even when
/// that row is not made: the header the keyboard leaves does not end the
/// wait that LOCAL's header keeps for the row.
#[test]
fn shift_tab_into_a_list_scrolled_away_reaches_its_last_row() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = repo("back");
    let mut app = start(&dir)?;
    app.wait_for_within("label:b001", WAIT)?;
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = asked.clone();
    app.on_dialog(move |d| {
        seen.lock().unwrap().push(d.title.clone().unwrap_or_default());
        DialogAnswer::Press("Cancel".into())
    });
    let focused = |app: &mut Headless| -> Result<Option<String>, String> {
        asked.lock().unwrap().clear();
        app.press_key("cmd+backspace")?;
        for _ in 0..40 {
            if let Some(title) = asked.lock().unwrap().first() {
                return Ok(Some(title.clone()));
            }
            app.wait(Duration::from_millis(25))?;
        }
        Ok(None)
    };
    // The keyboard on REMOTE's header, by Tab: the filter, LOCAL's header,
    // `main`, b000 … b149, then REMOTE's header. LOCAL scrolled away and
    // back to its top, so its last row is not made.
    app.press_key("mod+alt+f")?;
    for _ in 0..(1 + 151 + 1) {
        app.press_key("tab")?;
    }
    app.wait(Duration::from_millis(300))?;
    assert_eq!(focused(&mut app)?, None, "the keyboard is on REMOTE's header");
    app.scroll("id:local-list", Points(1500.0))?;
    app.wait(Duration::from_millis(300))?;
    app.scroll("id:local-list", Points(-1500.0))?;
    app.wait(Duration::from_millis(300))?;
    assert!(!app.shows("b149"), "LOCAL's last row is not made");
    app.press_key("shift+tab")?;
    app.wait(Duration::from_millis(500))?;
    assert_eq!(focused(&mut app)?.as_deref(), Some("Delete branch b149?"), "Shift+Tab reaches LOCAL's last row");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Shift+Tab from the sidebar's resize stop goes into the last tag with
/// TAGS open (docs/design/sidebar-tabs.md, section 6); Tab from the last
/// tag leaves the list for the stop. Return on the row it reaches presses
/// it, which selects its commit.
#[test]
fn shift_tab_from_the_edge_stop_reaches_the_last_tag() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("githago-virtual-{}-edge", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    for i in 1..=3 {
        git(&dir, &["tag", &format!("v{i}")]);
    }
    let mut app = start(&dir)?;
    app.wait_for_within("label:Tags (3)", WAIT)?;
    app.press("label:Tags (3)")?;
    app.wait_for_within("text:v3", WAIT)?;
    // The filter, LOCAL's header and its one row, REMOTE's header, TAGS'
    // header, the three tags, then the stop.
    app.press_key("mod+alt+f")?;
    for _ in 0..=(1 + 1 + 1 + 1 + 3) {
        app.press_key("tab")?;
    }
    assert!(!app.screen().accessibility_state("role:button[v3, tag]")?.selected, "nothing pressed yet");
    app.press_key("shift+tab")?;
    app.press_key("enter")?;
    app.wait_until("the last tag pressed", WAIT, |s| s.accessibility_state("role:button[v3, tag]").is_ok_and(|a| a.selected))?;
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
