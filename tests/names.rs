//! A typed branch name git would refuse (or read as an option) is caught
//! in the dialog: an inline error, the confirm disabled.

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

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Only"]);
    dir
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn a_bad_branch_name_is_refused_in_the_dialog() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Only", WAIT)?;

    app.right_click("text:Only >> nth=0")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("Create branch here…")?;
    app.wait_for_within("Create branch", WAIT)?;
    app.type_text("text:Branch name", "-d")?;
    app.wait_for_within("A branch name can't start with “-”.", WAIT)?;
    assert!(!app.screen().enabled("Create branch")?, "the confirm is disabled");
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "a..b")?;
    app.wait_for_within("A branch name can't contain “..”.", WAIT)?;
    assert!(!app.screen().enabled("Create branch")?);
    // Return in the field does not confirm either.
    app.press_key("enter")?;
    assert!(app.screen().shows("Create branch"));

    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "good/name")?;
    app.wait_for_gone("A branch name can't contain “..”.", WAIT)?;
    app.press("Create branch")?;
    app.wait_until("the branch", WAIT, |_| git(&dir, &["branch", "--list"]).contains("good/name"))?;
    assert_eq!(git(&dir, &["branch", "--list", "--format=%(refname:short)"]).lines().count(), 2);

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
