//! Solo branch (docs/design/branch-solo.md), headless as macOS (so the
//! native menus show and can be chosen from): a commit's menu solos the
//! branch that reaches it, a branch chip's menu solos its branch; the
//! other branch's commits leave the history and `Solo: <branch>` shows
//! over it; its ✕, or Escape, brings them back.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// `main` and `topic`, diverging after `Base`: two commits each, HEAD on
/// `main`.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-branch-solo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Base"]);
    git(&dir, &["switch", "--quiet", "-c", "topic"]);
    for n in ["one", "two"] {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Topic {n}")]);
    }
    git(&dir, &["switch", "--quiet", "main"]);
    for n in ["one", "two"] {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Main {n}")]);
    }
    dir
}

const WAIT: Duration = Duration::from_secs(8);

/// Right-clicks `at` and waits for the menu; its entries.
fn open_menu(app: &mut Headless, at: &str) -> Result<Vec<(String, bool)>, String> {
    app.right_click(at)?;
    for _ in 0..100 {
        if let Some(menu) = app.menu() {
            return Ok(menu.into_iter().map(|e| (e.label, e.disabled)).collect());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err(format!("no menu opened on {at}"))
}

/// The whole history: both branches' commits, no solo.
fn whole(app: &mut Headless) -> Result<(), String> {
    for s in ["text:Main two", "text:Main one", "text:Topic two", "text:Topic one", "text:Base"] {
        app.wait_for_within(s, WAIT)?;
    }
    app.wait_for_gone("text:Solo: topic", WAIT)
}

/// Only `topic`'s commits, and the indicator.
fn soloed(app: &mut Headless) -> Result<(), String> {
    app.wait_for_within("text:Solo: topic", WAIT)?;
    app.wait_for_gone("text:Main two", WAIT)?;
    app.wait_for_gone("text:Main one", WAIT)?;
    for s in ["text:Topic two", "text:Topic one", "text:Base"] {
        app.wait_for_within(s, WAIT)?;
    }
    Ok(())
}

#[test]
fn solo_a_branch_and_leave_it() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    whole(&mut app)?;

    // A commit no branch is at: its menu solos the branch that reaches it.
    let menu = open_menu(&mut app, "text:Topic one >> nth=0")?;
    assert!(menu.iter().any(|(l, d)| l == "Solo topic" && !d), "{menu:?}");
    app.choose_menu_item("Solo topic")?;
    soloed(&mut app)?;
    // Its ✕ leaves it.
    app.press("label:Leave solo topic")?;
    whole(&mut app)?;

    // The branch chip's own menu: Solo, then Escape leaves it.
    open_menu(&mut app, r"label:/^Topic two, / >> text:topic")?;
    app.choose_menu_item("Solo topic")?;
    soloed(&mut app)?;
    app.press_key("escape")?;
    whole(&mut app)?;

    // A search while soloed looks in the soloed history alone: `Main`
    // matches nothing there, `Topic` both of its commits. Escape clears the
    // field, closes the band, and only then leaves the solo.
    open_menu(&mut app, "text:Topic one >> nth=0")?;
    app.choose_menu_item("Solo topic")?;
    soloed(&mut app)?;
    app.press_key("mod+f")?;
    app.wait_for_within("label:Search commits", WAIT)?;
    app.type_text("label:Search commits", "Main")?;
    app.wait_for_within("text:No matches", WAIT)?;
    app.clear("label:Search commits")?;
    app.type_text("label:Search commits", "Topic")?;
    app.wait_for_within(r"text:/^(\d / 2|2 matches)$/", WAIT)?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Search commits", WAIT)?;
    soloed(&mut app)?;
    app.press_key("escape")?;
    whole(&mut app)?;

    // A commit both branches reach, none at it: HEAD's branch is soloed.
    let menu = open_menu(&mut app, "text:Base >> nth=0")?;
    assert!(menu.iter().any(|(l, _)| l == "Solo main"), "{menu:?}");
    app.choose_menu_item("Solo main")?;
    app.wait_for_within("text:Solo: main", WAIT)?;
    app.wait_for_gone("text:Topic two", WAIT)?;
    app.wait_for_within("text:Main two", WAIT)?;
    app.press("label:Leave solo main")?;
    app.wait_for_within("text:Topic two", WAIT)?;
    app.wait_for_gone("text:Solo: main", WAIT)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
