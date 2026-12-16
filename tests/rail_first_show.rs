//! The rail's selection fill on a tab's first showing
//! (docs/design/rail-first-show.md): the first read of a tab shown by a
//! press lands no earlier than the fill's slide settles (within a point of its
//! stop, about 214 of `motion::BASE`'s 240 ms, and no later than 257 ms), without skeletons; under reduced motion it lands as it is
//! ready; a tab closed meanwhile never applies it; the fill is made once
//! and aimed once per press, and only ever moves forward. Headless on a
//! manual clock, so the milliseconds are the app's own.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use githago::rail_probe::{self, Event};
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

/// The probe and the load gate are the process's: one test at a time.
static ONE: Mutex<()> = Mutex::new(());

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// With `heavy`, enough tags (one `update-ref` run) to make the first
/// read worth holding for the slide (`store::slide::HEAVY`).
fn repo(base: &Path, name: &str, heavy: bool) -> PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for i in 1..=3 {
        std::fs::write(dir.join("f.txt"), i.to_string()).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("{name} commit {i}")]);
    }
    if heavy {
        let mut refs = String::new();
        for i in 0..700 {
            refs += &["create refs/tags/t", &i.to_string(), " HEAD\n"].concat();
        }
        let mut child =
            Command::new("git").arg("-C").arg(&dir).args(["update-ref", "--stdin"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
        std::io::Write::write_all(child.stdin.as_mut().unwrap(), refs.as_bytes()).unwrap();
        assert!(child.wait().unwrap().success());
    }
    dir
}

fn base(test: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("githago-railfirst-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

const WAIT: Duration = Duration::from_secs(10);

fn start(reduce_motion: bool) -> Result<Headless, String> {
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { reduce_motion, ..Environment::default() },
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// alpha shown, beta never shown; returns the app and beta's folder.
fn two(test: &str, reduce_motion: bool) -> Result<(Headless, PathBuf, PathBuf), String> {
    two_of(test, reduce_motion, true)
}

/// As [`two`]; `heavy`: beta's first read is worth holding.
fn two_of(test: &str, reduce_motion: bool, heavy: bool) -> Result<(Headless, PathBuf, PathBuf), String> {
    let base = base(test);
    let alpha = repo(&base, "alpha", false);
    let beta = repo(&base, "beta", heavy);
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&alpha);
    githago::open_repository(&beta);
    let mut app = start(reduce_motion)?;
    app.wait_for_within("alpha commit 3", WAIT)?;
    app.run_for(Duration::from_millis(600))?;
    // Only the test's own steps move the clock: a press does not run the
    // slide out before the read is let go.
    app.pause_clock()?;
    rail_probe::clear();
    Ok((app, base, beta))
}

fn since_press(kind: &str) -> Vec<Event> {
    let all = rail_probe::events();
    let from = all.iter().rposition(|e| e.kind == "press").unwrap_or(0);
    all[from..].iter().filter(|e| e.kind == kind).cloned().collect()
}

/// The first landing of a first read since the press.
fn landing() -> Option<Event> {
    since_press("land").into_iter().find(|e| e.detail.contains("first: true"))
}

#[test]
fn a_read_done_inside_the_slide_lands_when_it_ends() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("inside", false)?;
    let held = githago::load_hold::hold_next();
    app.press("label:beta")?;
    held.wait_read(WAIT)?;
    held.release();
    app.run_for(Duration::from_millis(100))?;
    assert!(landing().is_none(), "applied inside the slide: {:?}", rail_probe::events());
    assert!(!app.screen().shows("beta commit 3"));
    // The read is held, and the pane keeps its skeleton meanwhile.
    let ready = since_press("ready");
    assert!(ready.iter().any(|e| e.detail.contains("held")), "{ready:?}");
    app.run_for(Duration::from_millis(200))?;
    let land = landing().expect("the read lands");
    // Held to where the fill is within a point of its stop (about 89 % of
    // the slide), never past press + BASE + one frame (A6).
    assert!(land.ms >= 200.0 && land.ms <= 240.0 + 17.0, "lands as the slide settles: {land:?}");
    app.wait_for_within("beta commit 3", WAIT)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn a_small_repository_lands_at_once_inside_the_slide() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two_of("small", false, false)?;
    let held = githago::load_hold::hold_next();
    app.press("label:beta")?;
    held.wait_read(WAIT)?;
    held.release();
    app.run_for(Duration::from_millis(100))?;
    let land = landing().expect("the read lands");
    assert!(land.ms < 100.0, "a cheap read is not held for the slide: {land:?}");
    assert!(since_press("ready").is_empty(), "nothing waited: {:?}", rail_probe::events());
    app.wait_for_within("beta commit 3", WAIT)?;
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn a_read_done_after_the_slide_lands_at_once() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("after", false)?;
    let held = githago::load_hold::hold_next();
    app.press("label:beta")?;
    held.wait_read(WAIT)?;
    app.run_for(Duration::from_millis(400))?;
    assert!(landing().is_none());
    held.release();
    app.run_for(Duration::from_millis(100))?;
    let land = landing().expect("the read lands");
    assert!(land.ms >= 400.0 && land.ms < 400.0 + 60.0, "lands as it is ready: {land:?}");
    assert!(since_press("ready").is_empty(), "nothing waited: {:?}", rail_probe::events());
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn under_reduced_motion_the_read_is_not_held() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("reduced", true)?;
    let held = githago::load_hold::hold_next();
    app.press("label:beta")?;
    held.wait_read(WAIT)?;
    app.run_for(Duration::from_millis(50))?;
    held.release();
    app.run_for(Duration::from_millis(100))?;
    let land = landing().expect("the read lands");
    assert!(land.ms < 240.0, "not held: {land:?}");
    assert!(since_press("ready").is_empty());
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn a_tab_closed_while_held_applies_nothing() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("closed", false)?;
    let held = githago::load_hold::hold_next();
    app.press("label:beta")?;
    held.wait_read(WAIT)?;
    held.release();
    app.run_for(Duration::from_millis(60))?;
    app.press("label:Close repository >> nth=1")?;
    app.run_for(Duration::from_millis(500))?;
    let land = landing().expect("the wait ended");
    assert!(land.detail.contains("apply: false"), "a closed tab's read was applied: {land:?}");
    assert!(!app.screen().shows("beta commit 3"));
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn the_fill_is_made_once_aimed_once_and_only_moves_forward() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("once", false)?;
    app.press("label:beta")?;
    app.run_for(Duration::from_millis(700))?;
    assert_eq!(since_press("target").len(), 1, "one aim per press: {:?}", rail_probe::events());
    assert_eq!(since_press("mount").len(), 0, "the fill is not made again");
    assert_eq!(since_press("tab").len(), 0, "no tab is made again");
    let ys: Vec<f32> = since_press("y").iter().filter_map(|e| e.detail.parse().ok()).collect();
    assert!(ys.len() > 3, "samples: {ys:?}");
    assert!(ys.windows(2).all(|w| w[1] >= w[0] - 0.01), "y went back: {ys:?}");
    assert!(ys.last().is_some_and(|y| *y > 0.0));
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn rapid_presses_aim_once_each_and_end_on_the_last() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("rapid");
    let alpha = repo(&base, "alpha", false);
    let beta = repo(&base, "beta", true);
    let gamma = repo(&base, "gamma", true);
    githago::use_settings_file(base.join("support/settings.json"));
    for dir in [&alpha, &beta, &gamma] {
        githago::open_repository(dir);
    }
    let mut app = start(false)?;
    app.wait_for_within("alpha commit 3", WAIT)?;
    app.run_for(Duration::from_millis(600))?;
    app.pause_clock()?;
    rail_probe::clear();
    // A -> B -> C inside the slide.
    app.press("label:beta")?;
    app.run_for(Duration::from_millis(80))?;
    app.press("label:gamma")?;
    app.run_for(Duration::from_millis(800))?;
    let aims = rail_probe::events().iter().filter(|e| e.kind == "target").count();
    assert_eq!(aims, 2, "one aim per press: {:?}", rail_probe::events());
    let ys: Vec<f32> = rail_probe::events().iter().filter(|e| e.kind == "y").filter_map(|e| e.detail.parse().ok()).collect();
    assert!(ys.windows(2).all(|w| w[1] >= w[0] - 0.01), "y went back, a restart: {ys:?}");
    // Two pitches down (44 + 2 points, at the UI's 0.9): the fill is on gamma.
    let y = ys.last().copied().unwrap_or(0.0);
    assert!((y - 2.0 * 46.0 * 0.9).abs() < 0.5, "the fill ends on the third tab: {y}");
    app.wait_for_within("gamma commit 3", WAIT)?;
    assert!(!app.screen().shows("beta commit 3"), "the pane of the tab passed over is not the one shown");
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn the_pane_follows_the_press_by_a_frame_not_the_slide() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("pane", false)?;
    let held = githago::load_hold::hold_next();
    app.press("label:beta")?;
    held.wait_read(WAIT)?;
    app.run_for(Duration::from_millis(60))?;
    let pane = since_press("pane");
    assert!(pane.iter().any(|e| e.ms < 60.0), "the pane is made within a frame or so of the press: {:?}", rail_probe::events());
    held.release();
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn closing_the_shown_tab_in_place_waits_for_no_slide() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut app, base, _beta) = two("inplace", false)?;
    let held = githago::load_hold::hold_next();
    // Alpha is first and shown; beta takes its place.
    app.press("label:Close repository >> nth=0")?;
    held.wait_read(WAIT)?;
    held.release();
    app.run_for(Duration::from_millis(100))?;
    let land = landing().expect("the read lands");
    assert!(land.ms < 240.0, "nothing slid, nothing held: {land:?}");
    assert!(app.screen().shows("beta commit 3"));
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
