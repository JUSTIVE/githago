//! Delete (⌘⌫) of a LOCAL row gives the focus to the next LOCAL row even
//! when REMOTE has been opened since LOCAL last changed: REMOTE's rows must
//! not replace the keys the delete remembers.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-row-focus-remote-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, bare) = (base.join("work"), base.join("origin.git"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&bare).unwrap();
    git(&bare, &["init", "--quiet", "--bare"]);
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    for name in ["m1", "m2", "m3"] {
        git(&dir, &["branch", name]);
    }
    git(&dir, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&dir, &["push", "--quiet", "origin", "main:r1", "main:r2"]);
    git(&dir, &["fetch", "--quiet", "origin"]);
    (base, dir)
}

const WAIT: Duration = Duration::from_secs(8);

#[test]
fn delete_focus_survives_an_opened_remote_list() -> Result<(), String> {
    let (base, dir) = repo();
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:m2", WAIT)?;
    // Open REMOTE: its rows are listed too (they must not replace LOCAL's keys).
    app.press("label:Remote (2)")?;
    app.wait(Duration::from_millis(800))?;

    let alerts = Arc::new(Mutex::new(Vec::<String>::new()));
    let act = Arc::new(Mutex::new(false));
    let (seen, now) = (alerts.clone(), act.clone());
    app.on_dialog(move |d| {
        seen.lock().unwrap().push(d.title.clone().unwrap_or_default());
        if *now.lock().unwrap() { DialogAnswer::Press("Delete".into()) } else { DialogAnswer::Press("Cancel".into()) }
    });
    let focused = |app: &mut Headless| -> Result<Option<String>, String> {
        *act.lock().unwrap() = false;
        alerts.lock().unwrap().clear();
        app.press_key("cmd+backspace")?;
        for _ in 0..20 {
            if let Some(t) = alerts.lock().unwrap().first() {
                return Ok(Some(t.clone()));
            }
            app.wait(Duration::from_millis(25))?;
        }
        Ok(None)
    };

    app.press_key("mod+alt+f")?;
    let mut reached = false;
    for _ in 0..30 {
        app.press_key("tab")?;
        if focused(&mut app)?.as_deref() == Some("Delete branch m1?") {
            reached = true;
            break;
        }
    }
    if !reached {
        return Err("Tab never reached m1".into());
    }
    let start = std::time::Instant::now();
    loop {
        *act.lock().unwrap() = true;
        app.press_key("cmd+backspace")?;
        if app.wait_for_gone("label:m1", Duration::from_millis(1500)).is_ok() {
            break;
        }
        if start.elapsed() > WAIT {
            return Err("m1 was never deleted".into());
        }
    }
    app.wait(Duration::from_millis(200))?;
    assert_eq!(focused(&mut app)?.as_deref(), Some("Delete branch m2?"), "the next LOCAL row");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
