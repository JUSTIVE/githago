//! The AUTHOR header's highlight (docs/design/author-highlight.md),
//! headless: its list shows the loaded history's authors, most commits
//! first; ticking two fades every other commit row (and not theirs) and
//! saves them for the repository; Clear brings every row back; in the
//! open list the keyboard moves, ticks and closes.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

/// One test at a time: the scale, the settings file and the repositories
/// are the process's.
static ONE: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(10);
/// `ui::theme::FADED`.
const FADED: f32 = 0.3;

fn git(dir: &Path, args: &[&str], env: &[(&str, &str)]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).envs(env.iter().copied()).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// Oldest first: Cy once, Bo twice, Ann three times, interleaved; the
/// repository's own user is Bo.
fn repository(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-author-highlight-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"], &[]);
    git(&dir, &["config", "user.name", "Bo"], &[]);
    git(&dir, &["config", "user.email", "bo@example.com"], &[]);
    let commits = [("Cy", "cy@example.com", "Cy 1"), ("Ann", "ann@example.com", "Ann 1"), ("Bo", "bo@example.com", "Bo 1")];
    let more = [("Ann", "ann@example.com", "Ann 2"), ("Bo", "Bo@Example.com", "Bo 2"), ("Ann", "ann@example.com", "Ann 3")];
    for (name, email, message) in commits.iter().chain(&more) {
        let env =
            [("GIT_AUTHOR_NAME", *name), ("GIT_AUTHOR_EMAIL", *email), ("GIT_COMMITTER_NAME", *name), ("GIT_COMMITTER_EMAIL", *email)];
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", message], &env);
    }
    (base, dir)
}

fn start(base: &Path, dir: &Path) -> Result<(Headless, PathBuf), String> {
    let file = base.join("support/settings.json");
    githago::use_scale(1.0);
    githago::use_settings_file(&file);
    githago::open_repository(dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, reduce_motion: true, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("text:Ann 3", WAIT)?;
    app.run_for(Duration::from_millis(600))?;
    Ok((app, file))
}

/// The opacity the row of `summary` shows its summary with.
fn opacity(app: &Headless, summary: &str) -> Result<f32, String> {
    Ok(app.screen().view_style(&format!("text:{summary}"))?.ok_or_else(|| format!("no {summary}"))?.effective_opacity)
}

fn faded(app: &Headless) -> Result<Vec<&'static str>, String> {
    let mut out = Vec::new();
    for s in ["Cy 1", "Ann 1", "Bo 1", "Ann 2", "Bo 2", "Ann 3"] {
        let o = opacity(app, s)?;
        if (o - FADED).abs() < 0.01 {
            out.push(s);
        } else {
            assert!((o - 1.0).abs() < 0.01, "{s}: {o}");
        }
    }
    Ok(out)
}

fn saved(file: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    serde_json::from_str::<serde_json::Value>(&text).ok().map_or(serde_json::Value::Null, |v| v["repo_authors"].clone())
}

fn picked(app: &Headless) -> Result<Option<String>, String> {
    let node = app.screen().accessibility(Some("id:author-picker"))?;
    Ok(node.and_then(|n| n.value))
}

#[test]
fn ticking_two_authors_fades_the_others_and_clear_brings_them_back() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (base, dir) = repository("press");
    let (mut app, file) = start(&base, &dir)?;
    assert!(faded(&app)?.is_empty(), "nothing fades with no one picked");
    // The header stays in its column: from the author's grip to the next
    // shown one (the date's, the id's), or the history's end.
    let at = |s: &str| app.screen().layout(s).ok().flatten().filter(|l| !l.hidden).map(|l| l.bounds);
    let cell = at("id:col-edge-author").ok_or("no author grip")?;
    let end = at("id:col-edge-date").or_else(|| at("id:col-edge-id")).map(|b| b.origin.x.0);
    let trigger = at("id:author-picker").ok_or("no header")?;
    eprintln!("cell {cell:?} end {end:?} trigger {trigger:?}");
    assert!(trigger.origin.x.0 >= cell.origin.x.0 - 0.5, "{trigger:?} starts in the column {cell:?}");
    if let Some(end) = end {
        assert!(trigger.origin.x.0 + trigger.size.width.0 <= end + 0.5, "{trigger:?} ends by {end}");
    }

    app.press("id:author-picker")?;
    app.wait_for_within("id:pick-ann@example.com", WAIT)?;
    // Most commits first, one row per e-mail (Bo's two cases are one).
    let ys: Vec<f32> = ["ann", "bo", "cy"]
        .iter()
        .map(|n| app.screen().layout(&format!("id:pick-{n}@example.com")).ok().flatten().map_or(f32::NAN, |l| l.bounds.origin.y.0))
        .collect();
    assert!(ys[0] < ys[1] && ys[1] < ys[2], "Ann (3), Bo (2), Cy (1): {ys:?}");
    assert!(app.screen().shows("ann@example.com") && app.screen().shows("3"));

    app.press("id:pick-ann@example.com")?;
    app.run_for(Duration::from_millis(300))?;
    app.press("id:pick-cy@example.com")?;
    app.run_for(Duration::from_millis(300))?;
    // The list stays open while ticking.
    assert!(app.screen().matches("id:pick-bo@example.com")?, "the list stays open");
    assert_eq!(faded(&app)?, ["Bo 1", "Bo 2"], "only Bo's rows fade");
    assert_eq!(picked(&app)?.as_deref(), Some("2 picked"));
    assert!(app.screen().matches("label:/^Bo 1, Bo, .*, faded$/")?, "a faded row says so");
    let key = dir.to_string_lossy().into_owned();
    for _ in 0..40 {
        if saved(&file)[&key].as_array().is_some_and(|a| a.len() == 2) {
            break;
        }
        app.run_for(Duration::from_millis(50))?;
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(saved(&file)[&key], serde_json::json!(["ann@example.com", "cy@example.com"]), "saved for the repository");

    // Only me: Bo, git's user here.
    app.press("text:Only me")?;
    app.run_for(Duration::from_millis(300))?;
    assert_eq!(faded(&app)?, ["Cy 1", "Ann 1", "Ann 2", "Ann 3"]);

    app.press("text:Clear")?;
    app.run_for(Duration::from_millis(300))?;
    assert!(faded(&app)?.is_empty(), "Clear brings every row back");
    assert_eq!(picked(&app)?, None);
    for _ in 0..40 {
        if saved(&file).get(&key).is_none() {
            break;
        }
        app.run_for(Duration::from_millis(50))?;
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(saved(&file).get(&key).is_none(), "nothing picked, nothing saved: {}", saved(&file));
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn the_keyboard_opens_the_list_ticks_and_closes_it() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (base, dir) = repository("keys");
    let (mut app, _file) = start(&base, &dir)?;
    // The list takes the keyboard as it opens (headless, which view has
    // the focus is not observable, so the header is pressed).
    app.press("id:author-picker")?;
    app.wait_for_within("id:pick-ann@example.com", WAIT)?;
    app.run_for(Duration::from_millis(300))?;
    // The first row is highlighted as it opens: ↓ to Bo, Space ticks him.
    app.press_key("down")?;
    app.press_key("space")?;
    app.run_for(Duration::from_millis(300))?;
    assert_eq!(faded(&app)?, ["Cy 1", "Ann 1", "Ann 2", "Ann 3"], "Bo ticked by the keyboard");
    // ↑ to Ann, Return ticks her too.
    app.press_key("up")?;
    app.press_key("enter")?;
    app.run_for(Duration::from_millis(300))?;
    assert_eq!(faded(&app)?, ["Cy 1"]);
    app.press_key("escape")?;
    app.wait_for_gone("id:pick-ann@example.com", WAIT)?;
    assert_eq!(faded(&app)?, ["Cy 1"], "closing keeps the highlight");
    // Opened again, the picks are ticked: Return on Ann unticks her.
    app.press("id:author-picker")?;
    app.wait_for_within("id:pick-ann@example.com", WAIT)?;
    app.run_for(Duration::from_millis(300))?;
    app.press_key("enter")?;
    app.run_for(Duration::from_millis(300))?;
    assert_eq!(faded(&app)?, ["Cy 1", "Ann 1", "Ann 2", "Ann 3"]);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
