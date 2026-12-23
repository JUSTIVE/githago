//! The history's columns resized from the list body as from the header
//! (docs/design/history-body-column-resize.md), headless: each boundary's
//! invisible strip down the body drags the same column the same way (limits,
//! save on drop, double-click default, zoom), takes no row's press, focus
//! or menu, passes the wheel to the list, and is not there for a column
//! `fit` hides nor in a state with no commits.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Point, Points, Root, Size};
use nsh_testing::{DragOptions, Headless};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// One test at a time: the scale, the settings file and the repositories
/// are the process's.
static ONE: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(8);
const EDGES: [&str; 5] = ["refs", "graph", "author", "date", "id"];

fn base(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("githago-history-columns-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn init(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "--quiet", "-b", "main"]);
    git(dir, &["config", "user.name", "Test Person"]);
    git(dir, &["config", "user.email", "test@example.com"]);
}

/// A repository of 60 commits, "Commit 00" to "Commit 59".
fn repository(base: &Path) -> PathBuf {
    let dir = base.join("work");
    init(&dir);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    git(&dir, &["add", "."]);
    for n in 0..60 {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Commit {n:02}")]);
    }
    git(&dir, &["branch", "topic"]);
    dir
}

struct Run {
    app: Headless,
    file: PathBuf,
}

/// `zoom`: the window's zoom with the side pane at its narrowest, for room
/// for every column; `None`: as the app opens.
fn start(dir: &Path, base: &Path, zoom: Option<f64>, reduce_motion: bool) -> Result<Run, String> {
    let file = base.join("support/settings.json");
    if let Some(zoom) = zoom {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, format!(r#"{{"side_pane_width":300,"zoom":{zoom}}}"#)).unwrap();
    }
    githago::use_scale(1.0);
    githago::use_settings_file(&file);
    githago::open_repository(dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, reduce_motion, ..Environment::default() };
    let app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    Ok(Run { app, file })
}

impl Run {
    fn shown(&mut self) -> Result<(), String> {
        self.app.wait_for_within("text:Commit 59", WAIT)?;
        self.app.run_for(Duration::from_millis(600))
    }

    /// Whether `selector` is on screen and not hidden.
    fn visible(&self, selector: &str) -> Result<bool, String> {
        Ok(self.app.screen().layout(selector)?.is_some_and(|l| !l.hidden && l.bounds.size.width.0 > 0.0))
    }

    fn x(&self, selector: &str) -> Result<f32, String> {
        Ok(self.bounds(selector)?.origin.x.0)
    }

    fn bounds(&self, selector: &str) -> Result<nsh_engine::Bounds<Points>, String> {
        self.app.screen().layout(selector)?.map(|l| l.bounds).ok_or_else(|| format!("no {selector} on screen"))
    }

    /// Where every strip and grip is, and where the summary starts.
    fn xs(&self) -> Result<Vec<f32>, String> {
        let mut xs = vec![self.x("text:Commit 55")?];
        for e in EDGES {
            if self.visible(&format!("id:col-edge-{e}"))? {
                xs.push(self.x(&format!("id:col-edge-{e}"))?);
            }
        }
        Ok(xs)
    }

    fn drag(&mut self, selector: &str, dx: f32) -> Result<(), String> {
        self.app.drag(selector, Point { x: Points(dx), y: Points(0.0) }, DragOptions::default())?;
        self.app.run_for(Duration::from_millis(400))
    }

    fn saved(&self) -> serde_json::Value {
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        serde_json::from_str::<serde_json::Value>(&text).ok().map_or(serde_json::Value::Null, |v| v["history_columns"].clone())
    }

    /// The saved width of `edge` once the save, which runs off the engine
    /// thread, has landed it (`None` for auto).
    fn saved_after(&mut self, edge: &str, is: impl Fn(Option<f64>) -> bool) -> Result<Option<f64>, String> {
        for _ in 0..60 {
            self.app.run_for(Duration::from_millis(50))?;
            std::thread::sleep(Duration::from_millis(25));
            let now = self.saved()[edge].as_f64();
            if is(now) {
                return Ok(now);
            }
        }
        Ok(self.saved()[edge].as_f64())
    }

    fn double_click(&mut self, selector: &str) -> Result<(), String> {
        self.app.press(selector)?;
        self.app.press(selector)?;
        self.app.run_for(Duration::from_millis(600))
    }

    fn selected(&self, row: &str) -> Result<bool, String> {
        Ok(self.app.screen().accessibility_state(&format!("label:/^{row}, /"))?.selected)
    }
}

fn same(a: &[f32], b: &[f32], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: {a:?} against {b:?}");
    for (a, b) in a.iter().zip(b) {
        assert!((a - b).abs() <= 0.5, "{what}: {a:?} against {b:?}");
    }
}

/// A3, A4: a drag of each strip leaves the columns where the same drag of
/// its header grip does, also past the limits; the limits are the saved
/// ones.
#[test]
fn a_body_drag_resizes_as_the_headers_does() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("drag");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let rest = run.xs()?;
    assert_eq!(rest.len(), 6, "all five grips show at 2000 wide: {rest:?}");
    // (edge, drag, and the saved key, its limits)
    let cases: [(&str, f32, &str, f64, f64); 5] = [
        ("refs", 40.0, "refs", 64.0, 360.0),
        ("graph", 60.0, "graph", 64.0, 1960.0),
        ("author", -30.0, "author", 28.0, 160.0),
        ("date", -30.0, "date", 64.0, 160.0),
        ("id", -20.0, "id", 54.0, 140.0),
    ];
    for (edge, by, key, min, max) in cases {
        let (body, header) = (format!("id:col-body-edge-{edge}"), format!("id:col-edge-{edge}"));
        // The strip is where its grip is, 8 pt wide, the body's height.
        let (s, g) = (run.bounds(&body)?, run.bounds(&header)?);
        assert!((s.origin.x.0 - g.origin.x.0).abs() <= 0.5, "{edge}: strip {s:?}, grip {g:?}");
        let eight = 8.0 * 0.67;
        assert!((s.size.width.0 - g.size.width.0).abs() <= 0.5 && (s.size.width.0 - eight).abs() <= 1.0, "{edge}: {s:?} {g:?}");
        assert!(s.size.height.0 > 500.0, "{edge}: the strip runs down the body: {s:?}");
        for by in [by, 5000.0 * by.signum(), -5000.0 * by.signum()] {
            run.drag(&body, by)?;
            let from_body = run.xs()?;
            let width = run.saved_after(key, |w| w.is_some())?;
            run.double_click(&header)?;
            same(&run.xs()?, &rest, &format!("{edge}: the double-click on the header restores"));
            run.drag(&header, by)?;
            same(&from_body, &run.xs()?, &format!("{edge} by {by}"));
            let again = run.saved_after(key, |w| w.is_some())?;
            assert_eq!(width, again, "{edge} by {by}: what is saved");
            if by.abs() > 1000.0 {
                let limit = if (by < 0.0) == matches!(edge, "author" | "date" | "id") { max } else { min };
                assert_eq!(width, Some(limit), "{edge} by {by}: the limit");
            }
            run.double_click(&header)?;
            same(&run.xs()?, &rest, &format!("{edge}: restored"));
        }
    }
    Ok(())
}

/// A5, A6: nothing is saved while a body drag is held; the drop saves; a
/// double-click on a strip restores the defaults and saves them.
#[test]
fn a_body_drag_saves_on_drop_and_a_double_click_restores() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("save");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let before = run.saved();
    run.app.drag_and_hold("id:col-body-edge-refs", Point { x: Points(40.0), y: Points(0.0) }, DragOptions::default())?;
    run.app.run_for(Duration::from_millis(600))?;
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(run.saved(), before, "nothing is saved mid-drag");
    let held = run.x("id:col-edge-refs")?;
    run.app.drop_held()?;
    let want = 148.0 + 40.0 / 0.67;
    let saved = run.saved_after("refs", |w| w.is_some())?.unwrap_or(0.0);
    assert!((saved - want).abs() < 0.1, "saved on the drop: {saved}, wanted {want}");
    assert!((run.x("id:col-edge-refs")? - held).abs() <= 0.5, "the drop leaves the width");

    // Every column off its default, then each strip's double-click.
    for (edge, by) in [("refs", 40.0), ("graph", 60.0), ("author", -30.0), ("date", -30.0), ("id", -20.0)] {
        run.drag(&format!("id:col-body-edge-{edge}"), by)?;
    }
    let moved = run.xs()?;
    for edge in EDGES {
        run.double_click(&format!("id:col-body-edge-{edge}"))?;
    }
    run.saved_after("graph", |w| w.is_none())?;
    run.saved_after("refs", |w| w == Some(148.0))?;
    let saved = run.saved();
    assert_eq!(saved["refs"].as_f64(), Some(148.0));
    assert!(saved["graph"].is_null() && saved["author"].is_null(), "{saved}");
    assert_eq!(saved["date"].as_f64(), Some(84.0));
    assert_eq!(saved["id"].as_f64(), Some(68.0));
    assert_ne!(run.xs()?, moved);
    Ok(())
}

/// A6: with motion on, a double-click still lands at the default (the
/// glide itself is the window's: this model does not animate layout).
#[test]
fn a_double_click_with_motion_lands_at_the_default() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("glide");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), false)?;
    run.shown()?;
    let rest = run.x("id:col-edge-graph")?;
    run.drag("id:col-body-edge-refs", 100.0)?;
    assert!(run.x("id:col-edge-graph")? > rest + 90.0);
    run.double_click("id:col-body-edge-refs")?;
    run.app.run_for(Duration::from_secs(1))?;
    assert!((run.x("id:col-edge-graph")? - rest).abs() <= 0.5);
    Ok(())
}

/// A6: under reduced motion it lands in one frame.
#[test]
fn a_double_click_lands_at_once_under_reduced_motion() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("reduced");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let rest = run.x("id:col-edge-graph")?;
    run.drag("id:col-body-edge-refs", 100.0)?;
    run.app.press("id:col-body-edge-refs")?;
    run.app.press("id:col-body-edge-refs")?;
    run.app.run_for(Duration::from_millis(16))?;
    assert!((run.x("id:col-edge-graph")? - rest).abs() <= 0.5);
    Ok(())
}

/// A7: a strip is not a row: pressing, double-clicking, dragging or
/// right-clicking it neither selects, nor opens a menu, nor takes the
/// keyboard from the list; a press beside it selects its row.
#[test]
fn a_strip_takes_no_rows_press_focus_or_menu() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("rows");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    run.app.press("text:Commit 50")?;
    run.app.run_for(Duration::from_millis(400))?;
    assert!(run.selected("Commit 50")?, "the row is selected");
    for edge in EDGES {
        let strip = format!("id:col-body-edge-{edge}");
        run.app.press(&strip)?;
        run.double_click(&strip)?;
        run.drag(&strip, 3.0)?;
        run.drag(&strip, -3.0)?;
        run.app.right_click(&strip)?;
        run.app.run_for(Duration::from_millis(300))?;
        assert!(run.app.menu().is_none(), "{edge}: no menu");
        assert!(run.selected("Commit 50")?, "{edge}: the row stays selected");
        for n in [49, 51, 54] {
            assert!(!run.selected(&format!("Commit {n}"))?, "{edge}: Commit {n}");
        }
    }
    // The list still has the keyboard: ↓ moves the selection on.
    run.app.press_key("down")?;
    run.app.run_for(Duration::from_millis(300))?;
    assert!(run.selected("Commit 49")?, "↓ after the strips: the list kept the keyboard");

    // 6 pt beside the strip (its edge is 4 pt from the boundary, so 10 pt
    // from it), a press is the row's.
    let strip = run.bounds("id:col-body-edge-graph")?;
    let row = run.bounds("text:Commit 45")?;
    let at = Point { x: Points(strip.origin.x.0 + 8.0 + 6.0 - row.origin.x.0), y: Points(row.size.height.0 / 2.0) };
    run.app.press_at("text:Commit 45", at)?;
    run.app.run_for(Duration::from_millis(300))?;
    assert!(run.selected("Commit 45")?, "a press outside a strip selects its row");
    Ok(())
}

/// A8: a wheel over a strip scrolls the list as one beside it.
#[test]
fn a_wheel_over_a_strip_scrolls_the_list() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("wheel");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let top = |run: &Run| run.x("text:Commit 55").and(run.bounds("text:Commit 55").map(|b| b.origin.y.0));
    let start = top(&run)?;
    // Beside: on a summary.
    run.app.wheel("text:Commit 50", Point { x: Points(0.0), y: Points(120.0) })?;
    run.app.run_for(Duration::from_millis(400))?;
    let beside = start - top(&run)?;
    assert!(beside > 100.0, "the wheel beside scrolls by {beside}");
    // On a strip, from the same place.
    run.app.wheel("text:Commit 50", Point { x: Points(0.0), y: Points(-120.0) })?;
    run.app.run_for(Duration::from_millis(400))?;
    assert!((top(&run)? - start).abs() <= 0.5, "back to the top");
    for edge in EDGES {
        run.app.wheel(&format!("id:col-body-edge-{edge}"), Point { x: Points(0.0), y: Points(120.0) })?;
        run.app.run_for(Duration::from_millis(400))?;
        let on = start - top(&run)?;
        assert!((on - beside).abs() <= 0.5, "{edge}: {on} against {beside}");
        run.app.wheel(&format!("id:col-body-edge-{edge}"), Point { x: Points(0.0), y: Points(-120.0) })?;
        run.app.run_for(Duration::from_millis(400))?;
    }
    Ok(())
}

/// A8b: wheels in a burst, with no frame between them, scroll a strip as far
/// as they do beside it: each aims from the last one's target, not from the
/// offset the list last reported.
#[test]
fn a_burst_of_wheels_over_a_strip_scrolls_as_far_as_beside() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("burst");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let y = |run: &Run| run.bounds("text:Commit 55").map(|b| b.origin.y.0);
    let start = y(&run)?;
    let burst = |run: &mut Run, on: &str, dy: f32| -> Result<(), String> {
        for _ in 0..6 {
            run.app.wheel(on, Point { x: Points(0.0), y: Points(dy) })?;
        }
        run.app.run_for(Duration::from_millis(600))
    };
    burst(&mut run, "text:Commit 50", 20.0)?;
    let beside = start - y(&run)?;
    assert!(beside > 60.0, "the burst beside scrolls by {beside}");
    burst(&mut run, "text:Commit 50", -20.0)?;
    assert!((y(&run)? - start).abs() <= 0.5, "back to the top");
    for edge in EDGES {
        let strip = format!("id:col-body-edge-{edge}");
        burst(&mut run, &strip, 20.0)?;
        let on = start - y(&run)?;
        assert!((on - beside).abs() <= 0.5, "{edge}: {on} against {beside}");
        burst(&mut run, &strip, -20.0)?;
        assert!((y(&run)? - start).abs() <= 0.5, "{edge}: back to the top");
    }
    Ok(())
}

/// A8d: wheels over a strip and beside it, mixed inside one hold, add up:
/// a scroll the list makes on its own ends the strip's hold, so the next
/// strip wheel starts from where the list is, not from the old target.
#[test]
fn wheels_over_a_strip_and_beside_it_in_one_hold_add_up() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("mixed");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let y = |run: &Run| run.bounds("text:Commit 55").map(|b| b.origin.y.0);
    let start = y(&run)?;
    let step = |run: &mut Run, on: &str| -> Result<(), String> {
        run.app.wheel(on, Point { x: Points(0.0), y: Points(20.0) })?;
        run.app.run_for(Duration::from_millis(30))
    };
    for _ in 0..3 {
        step(&mut run, "text:Commit 50")?;
    }
    run.app.run_for(Duration::from_millis(600))?;
    let beside = start - y(&run)?;
    run.app.wheel("text:Commit 50", Point { x: Points(0.0), y: Points(-200.0) })?;
    run.app.run_for(Duration::from_millis(600))?;
    assert!((y(&run)? - start).abs() <= 0.5, "back to the top");
    for edge in EDGES {
        let strip = format!("id:col-body-edge-{edge}");
        step(&mut run, &strip)?;
        step(&mut run, "text:Commit 50")?;
        step(&mut run, &strip)?;
        run.app.run_for(Duration::from_millis(600))?;
        // The same three in one frame: the list's own wheel lands between
        // the strip's two targets before it reports anything.
        for on in [strip.as_str(), "text:Commit 50", strip.as_str()] {
            run.app.wheel(on, Point { x: Points(0.0), y: Points(20.0) })?;
        }
        run.app.run_for(Duration::from_millis(600))?;
        let mixed = start - y(&run)?;
        assert!((mixed - 2.0 * beside).abs() <= 0.5, "{edge}: {mixed} against {beside}");
        run.app.wheel("text:Commit 50", Point { x: Points(0.0), y: Points(-200.0) })?;
        run.app.run_for(Duration::from_millis(600))?;
    }
    Ok(())
}

/// A8c: a search with no match, cleared, leaves the list where it was (a
/// search lights rows, it never remounts the list); a wheel over a strip
/// moves it from where the list is, not by an older offset.
#[test]
fn a_wheel_over_a_strip_after_a_remount_starts_from_where_the_list_is() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("remount");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let y = |run: &Run| run.bounds("text:Commit 55").map(|b| b.origin.y.0);
    for _ in 0..4 {
        run.app.wheel("text:Commit 50", Point { x: Points(0.0), y: Points(120.0) })?;
        run.app.run_for(Duration::from_millis(300))?;
    }
    run.app.press_key("mod+f")?;
    run.app.run_for(Duration::from_millis(500))?;
    run.app
        .type_text("role:searchbox[Search commits] >> nth=0", "zzzz-no-such-thing")
        .or_else(|_| run.app.type_text("label:Search commits", "zzzz-no-such-thing"))?;
    run.app.wait_for_within("No matches", WAIT)?;
    run.app.press_key("escape")?;
    run.app.run_for(Duration::from_secs(1))?;
    run.shown()?;
    let at = y(&run)?;
    run.app.wheel("id:col-body-edge-graph", Point { x: Points(0.0), y: Points(10.0) })?;
    run.app.run_for(Duration::from_millis(400))?;
    let moved = at - y(&run)?;
    assert!(moved > 0.0 && moved < 40.0, "a 10 pt wheel over a strip moved the list by {moved}");
    Ok(())
}

/// A12: a background read fails while the commits stay on screen: the strips
/// stay, and a drag held on one still saves when it is dropped.
#[test]
fn a_failed_read_keeps_the_strips_and_a_held_drag_saves() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("failed-mid");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    run.app.drag_and_hold("id:col-body-edge-refs", Point { x: Points(40.0), y: Points(0.0) }, DragOptions::default())?;
    run.app.run_for(Duration::from_millis(200))?;
    let head = std::fs::read_to_string(dir.join(".git/HEAD")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), "garbage\n").unwrap();
    for _ in 0..16 {
        run.app.run_for(Duration::from_millis(250))?;
        std::thread::sleep(Duration::from_millis(50));
    }
    let strip = run.visible("id:col-body-edge-refs")?;
    let commits = run.visible("text:Commit 55")?;
    run.app.drop_held()?;
    run.app.run_for(Duration::from_millis(400))?;
    std::fs::write(dir.join(".git/HEAD"), head).unwrap();
    let saved = run.saved_after("refs", |w| w.is_some())?;
    assert!(commits && strip, "commits shown {commits}, strip shown {strip}");
    assert!(saved.is_some(), "the drag's width was saved on the drop");
    Ok(())
}

fn zoomed(run: &mut Run, key: &str, to: f64) -> Result<(), String> {
    for _ in 0..8 {
        let now = std::fs::read_to_string(&run.file)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["zoom"].as_f64())
            .unwrap_or(1.0);
        if (now - to).abs() < 1e-6 {
            break;
        }
        run.app.press_key(key)?;
        run.app.run_for(Duration::from_millis(300))?;
        std::thread::sleep(Duration::from_millis(100));
    }
    run.app.run_for(Duration::from_millis(600))
}

/// A9: at 125 % and 75 % each strip is at its grip, and a drag stores the
/// points at 100 %.
#[test]
fn the_strips_follow_the_zoom() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("zoom");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(1.0), true)?;
    run.shown()?;
    for (key, z) in [("mod+shift+=", 1.25), ("mod+0", 1.0), ("mod+-", 0.75)] {
        if key == "mod+0" {
            zoomed(&mut run, key, 1.0)?;
            continue;
        }
        if z < 1.0 {
            // Down to 75 %, whichever steps lie between.
            for _ in 0..4 {
                run.app.press_key(key)?;
                run.app.run_for(Duration::from_millis(300))?;
            }
        } else {
            zoomed(&mut run, key, z)?;
        }
        std::thread::sleep(Duration::from_millis(200));
        run.app.run_for(Duration::from_millis(800))?;
        let saved = std::fs::read_to_string(&run.file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        let zoom = saved.and_then(|v| v["zoom"].as_f64()).unwrap_or(1.0);
        for edge in EDGES {
            if run.visible(&format!("id:col-edge-{edge}"))? {
                let (s, g) = (run.x(&format!("id:col-body-edge-{edge}"))?, run.x(&format!("id:col-edge-{edge}"))?);
                assert!((s - g).abs() <= 0.5, "zoom {zoom}, {edge}: strip {s}, grip {g}");
            }
        }
        let wide = run.bounds("id:col-body-edge-refs")?.size.width.0;
        run.drag("id:col-body-edge-refs", 60.0)?;
        let refs = run.saved_after("refs", |w| w.is_some())?;
        let want = 148.0 + 60.0 / zoom / f64::from(1.0_f32);
        // Points at 100 % = the pointer's points over the scale (90 % base
        // is off here: `use_scale(1.0)`), at the zoom's step.
        assert!((refs.unwrap_or(0.0) - want).abs() < 0.6, "zoom {zoom}: stored {refs:?}, wanted {want}");
        assert!(wide > 0.0);
        run.double_click("id:col-edge-refs")?;
    }
    Ok(())
}

/// A10: in a narrow history a column `fit` hides has neither a grip nor a
/// strip; the graph's is always there.
#[test]
fn a_hidden_column_has_no_strip() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("narrow");
    let dir = repository(&base);
    let mut run = start(&dir, &base, None, true)?;
    run.shown()?;
    run.app.press("text:Commit 55")?;
    run.app.run_for(Duration::from_secs(1))?;
    let mut hidden = 0;
    for edge in EDGES {
        let grip = run.visible(&format!("id:col-edge-{edge}"))?;
        let strip = run.visible(&format!("id:col-body-edge-{edge}"))?;
        assert_eq!(grip, strip, "{edge}: grip {grip}, strip {strip}");
        hidden += usize::from(!grip);
    }
    assert!(hidden >= 1, "the narrow history hides a column");
    assert!(run.visible("id:col-body-edge-graph")?, "the graph's strip stays");
    Ok(())
}

/// A11: no strips without commits to show: the skeleton, an unreadable
/// repository, an empty one, a search with no match.
#[test]
fn there_are_no_strips_without_commits() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let none = |run: &Run| -> Result<bool, String> {
        for e in EDGES {
            if run.visible(&format!("id:col-body-edge-{e}"))? {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // The empty repository.
    let base_a = base("empty");
    let empty = base_a.join("work");
    init(&empty);
    let mut run = start(&empty, &base_a, Some(0.67), true)?;
    run.app.wait_for_within("No commits yet", WAIT)?;
    assert!(none(&run)?, "empty");
    assert!(run.app.screen().matches("id:col-edge-graph")?, "the header's grips stay");
    drop(run);

    // A search with no match narrows nothing: the strips stay with the commits.
    let base_b = base("nomatch");
    let dir = repository(&base_b);
    let mut run = start(&dir, &base_b, Some(0.67), true)?;
    run.shown()?;
    assert!(!none(&run)?, "the strips show with commits");
    run.app.press_key("mod+f")?;
    run.app.run_for(Duration::from_millis(500))?;
    run.app
        .type_text("role:searchbox[Search commits] >> nth=0", "zzzz-no-such-thing")
        .or_else(|_| run.app.type_text("label:Search commits", "zzzz-no-such-thing"))?;
    run.app.wait_for_within("No matches", WAIT)?;
    assert!(!none(&run)?, "no match leaves the commits and their strips");
    drop(run);

    // The first read held.
    let base_c = base("loading");
    let dir = repository(&base_c);
    let held = githago::load_hold::hold_next();
    let mut run = start(&dir, &base_c, Some(0.67), true)?;
    held.wait_read(WAIT)?;
    run.app.run_for(Duration::from_secs(1))?;
    assert!(none(&run)?, "loading");
    assert!(run.app.screen().matches("id:col-edge-graph")?, "the header's grips stay");
    drop(held);
    drop(run);

    // A repository git cannot read.
    let base_d = base("failed");
    let broken = repository(&base_d);
    std::fs::write(broken.join(".git/HEAD"), "garbage\n").unwrap();
    let mut run = start(&broken, &base_d, Some(0.67), true)?;
    run.app.run_for(Duration::from_secs(4))?;
    assert!(none(&run)?, "failed read");
    Ok(())
}

/// A8d: something else moves the list inside a strip wheel's hold (a wheel
/// beside the strip); the next strip wheel carries on from where the list
/// is, as a wheel beside it would.
#[test]
fn a_strip_wheel_after_another_move_inside_the_hold_starts_from_the_list() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("hold");
    let dir = repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    run.shown()?;
    let y = |run: &Run| run.bounds("text:Commit 55").map(|b| b.origin.y.0);
    let start = y(&run)?;
    let wheel = |run: &mut Run, on: &str, dy: f32, ms: u64| -> Result<(), String> {
        run.app.wheel(on, Point { x: Points(0.0), y: Points(dy) })?;
        run.app.run_for(Duration::from_millis(ms))
    };
    // Beside: three wheels of 40 pt, the reference.
    for _ in 0..3 {
        wheel(&mut run, "text:Commit 50", 40.0, 300)?;
    }
    let beside = start - y(&run)?;
    for _ in 0..3 {
        wheel(&mut run, "text:Commit 50", -40.0, 300)?;
    }
    assert!((y(&run)? - start).abs() <= 0.5, "back to the top");
    // Strip, then beside, then strip, each inside the last one's hold.
    let strip = "id:col-body-edge-graph";
    wheel(&mut run, strip, 40.0, 60)?;
    wheel(&mut run, "text:Commit 50", 40.0, 60)?;
    wheel(&mut run, strip, 40.0, 600)?;
    let on = start - y(&run)?;
    assert!((on - beside).abs() <= 0.5, "strip, beside, strip moved {on}, three wheels beside {beside}");
    Ok(())
}

/// A repository one page and a little more long, made at once with
/// `git fast-import`: "Commit 2050" down to "Commit 2", then "Oldest commit".
fn long_repository(base: &Path) -> PathBuf {
    use std::fmt::Write as _;
    use std::io::Write as _;
    let dir = base.join("work");
    init(&dir);
    let total = githago::git::HISTORY_PAGE + 50;
    let mut stream = String::new();
    for i in 1..=total {
        let message = if i == 1 { "Oldest commit".to_owned() } else { format!("Commit {i}") };
        let _ = write!(
            stream,
            "commit refs/heads/main\nmark :{i}\ncommitter Test Person <test@example.com> {} +0000\ndata {}\n{message}\n",
            1_700_000_000 + i,
            message.len()
        );
        if i > 1 {
            let _ = writeln!(stream, "from :{}", i - 1);
        }
        stream.push('\n');
    }
    let mut child =
        Command::new("git").arg("-C").arg(&dir).args(["fast-import", "--quiet"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(stream.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    git(&dir, &["reset", "--quiet", "--hard", "main"]);
    dir
}

/// A8f: a page of history loaded in, and no scroll since: the first strip
/// wheel knows the list's true bottom (nsh's content-size report, not the
/// last scroll's), so a wheel up that follows a long wheel down moves the
/// list at once, as one beside the strip does. Before, the long wheel aimed
/// past the old bottom and the wheel up spent its step unwinding it.
#[test]
fn a_strip_wheel_up_after_a_page_loads_moves_the_list_on_its_first_step() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("page");
    let dir = long_repository(&base);
    let mut run = start(&dir, &base, Some(0.67), true)?;
    let total = githago::git::HISTORY_PAGE + 50;
    run.app.wait_for_within(&format!("text:Commit {total}"), WAIT)?;
    // The page's last row (⌘↓), the next page loading under it.
    run.app.press_key("mod+down")?;
    run.app.wait_for_within(&format!("text:Commit {}", total - githago::git::HISTORY_PAGE + 1), WAIT)?;
    run.app.wait_until("the next page", WAIT, |s| !s.shows("Loading older commits…"))?;
    run.app.run_for(Duration::from_millis(1500))?;
    let strip = "id:col-body-edge-graph";
    let wheel = |run: &mut Run, on: &str, dy: f32, ms: u64| -> Result<(), String> {
        run.app.wheel(on, Point { x: Points(0.0), y: Points(dy) })?;
        run.app.run_for(Duration::from_millis(ms))
    };
    // The first thing after the load: down as far as it goes, and 40 pt up
    // inside the same hold.
    wheel(&mut run, strip, 1_000_000.0, 60)?;
    wheel(&mut run, strip, -40.0, 800)?;
    let y = |run: &Run| run.bounds("text:Oldest commit").map(|b| b.origin.y.0);
    let up = y(&run)?;
    // The bottom itself, by a long wheel down once the list has reported.
    wheel(&mut run, strip, 1_000_000.0, 800)?;
    let bottom = y(&run)?;
    assert!((up - bottom - 40.0).abs() <= 1.0, "the wheel up moved the list by {} pt, not 40", up - bottom);
    Ok(())
}
