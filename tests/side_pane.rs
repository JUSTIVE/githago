//! The right pane's divider, headless: a drag follows the pointer and is
//! saved to the settings file once, as it ends, and the next launch reads
//! it back; the width is held between 280 and what leaves the history
//! 420 (600 in a 1440 pt window); ← / → (⌥ for more) move it from the
//! keyboard; a double-click puts it back to 360; hovering it shows the
//! accent.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_core::geometry::{Point, Points};
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Root, Size};
use nsh_testing::{DragOptions, Headless, Screen};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn scratch() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-side-pane-{}", std::process::id()));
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

const WAIT: Duration = Duration::from_secs(5);
const DIVIDER: &str = "role:adjustable[Resize the side pane]";

fn start() -> Result<Headless, String> {
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

fn width(screen: &Screen) -> Option<f32> {
    screen.layout_nodes().into_iter().find(|n| n.test_id.as_deref() == Some("side-pane")).map(|n| n.bounds.size.width.0)
}

fn wait_width(app: &mut Headless, want: f32) -> Result<(), String> {
    app.wait_until(&format!("the side pane {want} wide"), WAIT, move |s| width(s).is_some_and(|w| (w - want).abs() < 0.5))
        .map_err(|e| format!("{e} (it is {:?})", width(app.screen())))
}

fn saved(file: &Path) -> Option<f32> {
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json.get("side_pane_width")?.as_f64().map(|w| w as f32)
}

fn wait_saved(app: &mut Headless, file: &Path, want: f32) -> Result<(), String> {
    let file = file.to_owned();
    app.wait_until(&format!("settings.json with the width {want}"), WAIT, move |_| saved(&file) == Some(want))
}

/// The divider's line shows the accent (hovered, dragged or focused).
fn lit(screen: &Screen) -> bool {
    matches!(screen.view_style("id:divider-line"), Ok(Some(s)) if s.background_color.is_some_and(|c| c & 0xff != 0))
}

fn left(by: f32) -> Point<Points> {
    Point::new(Points(-by), Points(0.0))
}

#[test]
fn the_side_pane_resizes_by_its_divider() -> Result<(), String> {
    let (base, dir) = scratch();
    let file = base.join("support/settings.json");
    githago::use_settings_file(&file);
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let mut app = start()?;
    app.wait_for_within("First of alpha", WAIT)?;
    wait_width(&mut app, 360.0)?;
    assert!(app.screen().matches(DIVIDER)?, "the divider is named for screen readers");
    assert!(!lit(app.screen()), "at rest the line is the pane's border");

    // Hovered, the line takes the accent.
    app.hover(DIVIDER)?;
    app.wait_until("the accent line", WAIT, lit)?;

    // Mid-drag the width follows the pointer and nothing is saved yet;
    // the drop saves it.
    app.drag_and_hold(DIVIDER, left(100.0), DragOptions::default())?;
    wait_width(&mut app, 460.0)?;
    assert!(lit(app.screen()), "the line keeps the accent while dragged");
    app.wait(Duration::from_millis(200))?;
    assert_eq!(saved(&file), None, "nothing is saved while the drag goes on");
    app.drop_held()?;
    wait_saved(&mut app, &file, 460.0)?;
    wait_width(&mut app, 460.0)?;

    // The clamp: the history keeps 420 of the 1020 it shares (1440 less
    // the rail's 184 and the sidebar's 236), so 600 at most; 280 at least.
    app.drag(DIVIDER, left(1000.0), DragOptions::default())?;
    wait_width(&mut app, 600.0)?;
    wait_saved(&mut app, &file, 600.0)?;
    app.drag(DIVIDER, left(-1000.0), DragOptions::default())?;
    wait_width(&mut app, 280.0)?;
    wait_saved(&mut app, &file, 280.0)?;

    // A double-click puts it back to 360.
    app.wait(Duration::from_millis(600))?;
    app.press(DIVIDER)?;
    app.press(DIVIDER)?;
    wait_width(&mut app, 360.0)?;
    wait_saved(&mut app, &file, 360.0)?;

    // The keyboard: a commit selected (its details, with no text field,
    // in the pane), Tab until the divider has the focus (its line lit).
    app.hover("text:First of alpha >> nth=0")?;
    app.press("text:First of alpha >> nth=0")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;
    app.wait_until("the line at rest", WAIT, |s| !lit(s))?;
    let mut reached = false;
    for _ in 0..60 {
        app.press_key("tab")?;
        app.wait(Duration::from_millis(150))?;
        if lit(app.screen()) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the divider");
    // ← widens by 16, → narrows by 16, ⌥← widens by 64.
    app.press_key("left")?;
    wait_width(&mut app, 376.0)?;
    wait_saved(&mut app, &file, 376.0)?;
    app.press_key("right")?;
    app.press_key("right")?;
    wait_width(&mut app, 344.0)?;
    app.press_key("alt+left")?;
    wait_width(&mut app, 408.0)?;
    wait_saved(&mut app, &file, 408.0)?;
    drop(app);

    // The next launch reads it back.
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let mut app = start()?;
    app.wait_for_within("First of alpha", WAIT)?;
    wait_width(&mut app, 408.0)?;
    drop(app);

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
