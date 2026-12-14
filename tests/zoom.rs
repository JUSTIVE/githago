//! The window's zoom (docs/design/ui-zoom.md), headless: ⌘= and ⇧⌘= step
//! up once per press, ⌘- steps down, ⌘0 resets; each is saved, none reads
//! the repository again (no skeleton, no git process), and a press at the
//! smallest or largest step stays there.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use githago::probe::loads_of;
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn repository() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-zoom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let work = base.join("work");
    std::fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "--quiet", "-b", "main"]);
    git(&work, &["config", "user.name", "Test"]);
    git(&work, &["config", "user.email", "test@example.com"]);
    std::fs::write(work.join("a.txt"), "a").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "Initial"]);
    (base, work)
}

fn saved_zoom(file: &Path) -> f64 {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["zoom"].as_f64()).unwrap_or(1.0)
}

/// The saved zoom once it is `want` (the save runs off the engine thread),
/// or what it is after a second.
fn settled(app: &mut Headless, file: &Path, want: f64) -> Result<f64, String> {
    for _ in 0..40 {
        app.run_for(Duration::from_millis(50))?;
        std::thread::sleep(Duration::from_millis(25));
        if (saved_zoom(file) - want).abs() < 1e-6 {
            break;
        }
    }
    Ok(saved_zoom(file))
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn the_zoom_steps_without_reading_the_repository() -> Result<(), String> {
    let (base, work) = repository();
    let file = base.join("support/settings.json");
    githago::use_settings_file(&file);
    githago::open_repository(&work);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        clock: nsh_core::time::Clock::manual(SystemTime::now()),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Initial", WAIT)?;
    app.run_for(Duration::from_secs(6))?;
    let loads = loads_of(&work);

    let at = |app: &mut Headless, key: &str, want: f64| -> Result<(), String> {
        app.press_key(key)?;
        let got = settled(app, &file, want)?;
        assert!((got - want).abs() < 1e-6, "{key}: zoom {got}, wanted {want}");
        app.wait_for_within("Initial", WAIT)?;
        Ok(())
    };
    at(&mut app, "mod+=", 1.1)?;
    at(&mut app, "mod+shift+=", 1.25)?;
    at(&mut app, "mod+=", 1.5)?;
    at(&mut app, "mod+=", 1.5)?;
    at(&mut app, "mod+-", 1.25)?;
    at(&mut app, "mod+0", 1.0)?;
    for _ in 0..6 {
        app.press_key("mod+-")?;
    }
    assert!((settled(&mut app, &file, 0.67)? - 0.67).abs() < 1e-6, "⌘- stops at 67 %");
    assert_eq!(loads_of(&work), loads, "no step read the repository again");
    Ok(())
}
