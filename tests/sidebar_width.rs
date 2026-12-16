//! The sidebar's resize edge, headless (docs/design/repo-accent-and-sidebar-width.md):
//! a drag follows the pointer and is saved once, on the drop, within 180 to
//! 400 (and what leaves the side pane and the history their least); a
//! double-click returns to 236; zoom scales the width and divides the drag;
//! a narrow window shows less than is saved; the keyboard and screen
//! readers step it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use nsh_core::geometry::{Point, Points};
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Root, Size};
use nsh_testing::{DragOptions, Headless, Screen};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// One test at a time: the scale, the settings file and the repositories
/// are the process's.
static ONE: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(8);
const EDGE: &str = "id:sidebar-edge";

fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-sidebar-width-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("alpha");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("f.txt"), "f").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First of alpha"]);
    git(&dir, &["branch", "topic"]);
    (base, dir)
}

struct Run {
    app: Headless,
    file: PathBuf,
    base: PathBuf,
}

/// `saved`: a settings file to start from (`None`: none); `size`: the
/// window; `scale`: what "100 %" is drawn at.
fn start(name: &str, saved: Option<&str>, size: (f32, f32), scale: f32, reduce_motion: bool) -> Result<Run, String> {
    // A desktop window opens at its own size (1440 x 900); a narrower one
    // is the root alone in a smaller viewport.
    let desktop = size.0 >= 1440.0;
    let (base, dir) = scratch(name);
    let file = base.join("support/settings.json");
    if let Some(saved) = saved {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, saved).unwrap();
    }
    githago::use_scale(scale);
    githago::use_settings_file(&file);
    githago::open_repository(&dir);
    let environment = if desktop {
        Environment { os: Os::MacOs, idiom: Idiom::Desktop, reduce_motion, ..Environment::default() }
    } else {
        Environment { reduce_motion, ..Environment::default() }
    };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(size.0), Points(size.1)),
        environment,
        clock: nsh_core::time::Clock::manual(std::time::SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First of alpha", WAIT)?;
    app.run_for(Duration::from_millis(500))?;
    Ok(Run { app, file, base })
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn node(screen: &Screen, id: &str) -> Option<nsh_engine::Bounds<Points>> {
    screen.layout_nodes().into_iter().find(|n| n.test_id.as_deref() == Some(id)).map(|n| n.bounds)
}

impl Run {
    /// The rail's width, which the sidebar starts after: its tab's margins
    /// and the tab.
    fn rail(&self) -> f32 {
        let tab = self.app.screen().layout("role:tab[alpha]").ok().flatten().expect("alpha's tab").bounds;
        2.0 * tab.origin.x.0 + tab.size.width.0
    }

    /// The sidebar's width as drawn: the strip is centred on its trailing
    /// edge.
    fn width(&self) -> f32 {
        let e = node(self.app.screen(), "sidebar-edge").expect("the edge");
        e.origin.x.0 + e.size.width.0 / 2.0 - self.rail()
    }

    fn side_pane(&self) -> nsh_engine::Bounds<Points> {
        node(self.app.screen(), "side-pane").expect("the side pane")
    }

    fn saved(&self) -> Option<f32> {
        let text = std::fs::read_to_string(&self.file).ok()?;
        let json: serde_json::Value = serde_json::from_str(&text).ok()?;
        json.get("sidebar_width")?.as_f64().map(|w| w as f32)
    }

    fn wait_saved(&mut self, want: f32) -> Result<(), String> {
        let file = self.file.clone();
        self.app
            .wait_until(&format!("sidebar_width {want}"), WAIT, move |_| {
                std::fs::read_to_string(&file)
                    .ok()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    .is_some_and(|j| j.get("sidebar_width").and_then(serde_json::Value::as_f64).is_some_and(|w| (w as f32 - want).abs() < 0.01))
            })
            .map_err(|e| format!("{e} (saved: {:?})", self.saved()))
    }

    fn settle(&mut self) -> Result<(), String> {
        self.app.run_for(Duration::from_millis(400))
    }

    fn drag(&mut self, by: f32) -> Result<(), String> {
        self.app.drag(EDGE, Point::new(Points(by), Points(0.0)), DragOptions::default())?;
        self.settle()
    }

    fn at(&self, want: f32, what: &str) {
        self.at_within(want, 0.5, what);
    }

    /// `tolerance`: at a zoom the strip's offsets are each rounded to the
    /// half point, which can add up to a point.
    fn at_within(&self, want: f32, tolerance: f32, what: &str) {
        let now = self.width();
        assert!((now - want).abs() <= tolerance, "{what}: the sidebar is {now} wide, wanted {want}");
    }

    /// The pill's fill is not clear.
    fn lit(&self, id: &str) -> bool {
        matches!(self.app.screen().view_style(&format!("id:{id}")), Ok(Some(s)) if s.background_color.is_some_and(|c| c & 0xff != 0))
    }
}

/// A11, A9, A12: a drag by +80 widens the sidebar by 80, nothing is saved
/// until the drop, the limits are 180 and 400, a press on the strip selects
/// nothing, and a double-click returns to 236 and saves it.
#[test]
fn a_drag_widens_the_sidebar_and_is_saved_on_the_drop() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("drag", None, (1440.0, 900.0), 1.0, true)?;
    run.at(236.0, "at first");
    // The strip is 8 pt wide on the hairline; its pill is 2 x 14, level
    // with the history header's grips, and clear at rest.
    let (strip, pill) = (node(run.app.screen(), "sidebar-edge").unwrap(), node(run.app.screen(), "sidebar-edge-pill").unwrap());
    let grip = node(run.app.screen(), "col-edge-refs-line").unwrap();
    assert!((strip.size.width.0 - 8.0).abs() <= 0.5 && (pill.size.width.0 - 2.0).abs() <= 0.5 && (pill.size.height.0 - 14.0).abs() <= 0.5);
    assert!((pill.origin.x.0 + 1.0 - (strip.origin.x.0 + 4.0)).abs() <= 0.5, "the pill is centred on the hairline: {pill:?} {strip:?}");
    assert!((pill.origin.y.0 - grip.origin.y.0).abs() <= 0.5, "level with the grips: {pill:?} {grip:?}");
    assert!(!run.lit("sidebar-edge-pill") && !run.lit("sidebar-edge-line"), "nothing is lit at rest");
    run.app.hover(EDGE)?;
    run.settle()?;
    assert!(run.lit("sidebar-edge-pill") && !run.lit("sidebar-edge-line"), "hovered, only the pill");

    run.app.drag_and_hold(EDGE, Point::new(Points(80.0), Points(0.0)), DragOptions::default())?;
    run.settle()?;
    std::thread::sleep(Duration::from_millis(200));
    run.at(316.0, "mid-drag");
    assert_eq!(run.saved(), None, "nothing is saved mid-drag");
    run.app.drop_held()?;
    run.wait_saved(316.0)?;
    run.at(316.0, "after the drop");

    run.drag(1000.0)?;
    run.at(400.0, "the most");
    run.wait_saved(400.0)?;
    run.drag(-1000.0)?;
    run.at(180.0, "the least");
    run.wait_saved(180.0)?;

    // The history and the side pane took what the sidebar gave.
    assert!((run.side_pane().origin.x.0 - (run.rail() + 180.0 + (1440.0 - run.rail() - 180.0 - 360.0))).abs() <= 0.5);

    // Double-click: 236, saved. With reduced motion, in one frame.
    run.app.press(EDGE)?;
    run.app.press(EDGE)?;
    run.app.run_for(Duration::from_millis(16))?;
    run.at(236.0, "after a double-click");
    run.wait_saved(236.0)?;
    Ok(())
}

/// A11: a press on the strip is not a row's.
#[test]
fn a_press_on_the_strip_selects_nothing() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("press", None, (1440.0, 900.0), 1.0, true)?;
    assert!(!run.app.screen().matches("label:Copy commit sha")?);
    // At the height of a branch row, on the hairline.
    let row = run.app.screen().layout("text:topic >> nth=0")?.expect("the topic row").bounds;
    let strip = node(run.app.screen(), "sidebar-edge").unwrap();
    let at = Point::new(Points(4.0), Points(row.origin.y.0 + row.size.height.0 / 2.0 - strip.origin.y.0));
    run.app.press_at(EDGE, at)?;
    run.app.press_at(EDGE, at)?;
    run.settle()?;
    assert!(!run.app.screen().matches("label:Copy commit sha")?, "no branch was selected, so no commit's details open");
    // The row itself still takes a press.
    run.app.press("text:topic >> nth=0")?;
    run.settle()?;
    assert!(run.app.screen().matches("label:Copy commit sha")?, "a press on the row selects it");
    Ok(())
}

/// A13: at 125 % and 75 % the sidebar is drawn at the zoomed width, and a
/// drag of +60 stores 60 / zoom more.
#[test]
fn the_width_is_in_points_at_100_percent_and_drawn_at_the_zoom() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // (zoom, drag): at 125 % a 1440 pt window is 968 pt at 100 %, which
    // holds the sidebar to 268 (the side pane and the history keep 700),
    // so +60 would pass it; +30 stays under.
    for (zoom, by) in [(1.25_f32, 30.0_f32), (0.75, 60.0)] {
        let mut run = start(&format!("zoom{zoom}"), Some(&format!(r#"{{"zoom":{zoom}}}"#)), (1440.0, 900.0), 1.0, true)?;
        let drawn = |w: f32| (w * zoom * 2.0).round() / 2.0;
        run.at_within(drawn(236.0), 1.0, &format!("{zoom}: at first"));
        run.drag(by)?;
        let want = 236.0 + by / zoom;
        run.at_within(drawn(want), 1.0, &format!("{zoom}: after +{by}"));
        run.wait_saved(want)?;
        // The side pane and the history share what the sidebar leaves.
        let pane = run.side_pane();
        assert!((pane.origin.x.0 + pane.size.width.0 - 1440.0).abs() <= 0.5);
        if zoom > 1.0 {
            run.drag(60.0)?;
            run.at_within(drawn(268.0), 1.0, "125 %: held at what leaves the side pane and the history their least");
            run.wait_saved(268.0)?;
        }
    }
    Ok(())
}

/// A14: a narrow window shows 180 with 400 saved, keeps 400, and gives it
/// back when the window widens.
#[test]
fn a_narrow_window_holds_the_sidebar_and_keeps_what_was_saved() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let saved = r#"{"sidebar_width":400.0}"#;
    let mut run = start("narrow", Some(saved), (900.0, 800.0), 1.0, true)?;
    run.at(180.0, "900 wide");
    // What is left of the row for the history, once the side pane has
    // its share. The sidebar gives way first and wholly (to 180), but at
    // 900 pt the side pane's own rule (it takes 280 / 700 of what the
    // sidebar leaves) holds the history under the 420 a wider window
    // keeps: 322 here, 100 more than with the sidebar at 236.
    let pane = run.side_pane();
    let history = pane.origin.x.0 - (run.rail() + 180.0);
    eprintln!("history {history}, pane {}", pane.size.width.0);
    assert!(history >= 322.0 - 1.0, "the history keeps {history}");
    assert_eq!(std::fs::read_to_string(&run.file).unwrap(), saved, "the saved width is kept as it was");
    run.app.set_viewport(Size::new(Points(1440.0), Points(900.0)))?;
    run.settle()?;
    run.at(400.0, "1440 wide");
    assert_eq!(run.saved(), Some(400.0));
    Ok(())
}

/// A15: Tab reaches the edge after the sidebar's sections and lights its
/// focus line; ← / → move it by 16, with ⌥ by 64, each saved; screen
/// readers hear its name and width.
#[test]
fn the_keyboard_steps_the_width_and_screen_readers_hear_it() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut run = start("keys", None, (1440.0, 900.0), 1.0, true)?;
    let edge = run.app.screen().accessibility(Some("role:adjustable[Resize the sidebar]"))?.expect("the edge is named");
    assert_eq!(edge.value.as_deref(), Some("236 points"));
    let mut reached = false;
    for _ in 0..80 {
        run.app.press_key("tab")?;
        run.app.run_for(Duration::from_millis(150))?;
        if run.lit("sidebar-edge-line") {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the edge");
    assert!(run.lit("sidebar-edge-pill"), "its pill is lit with its line");
    for (key, want) in [("right", 252.0), ("alt+right", 316.0), ("left", 300.0), ("alt+left", 236.0)] {
        run.app.press_key(key)?;
        run.settle()?;
        run.at(want, key);
        run.wait_saved(want)?;
    }
    let edge = run.app.screen().accessibility(Some("role:adjustable[Resize the sidebar]"))?.expect("named");
    assert_eq!(edge.value.as_deref(), Some("236 points"));
    Ok(())
}
