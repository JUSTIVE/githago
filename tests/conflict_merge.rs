//! A merge conflict (A11, docs/design/everyday-git-2.md), headless: the
//! merge from a LOCAL row's menu stops on a conflict and is left in
//! progress with the banner (`Merging feature/x into main`, 1 file
//! conflicted, Continue disabled) and the file in CONFLICTED FILES; Take
//! feature/x's version from its menu, then Continue: a merge commit with
//! two parents, the banner gone, the file as feature/x has it, and one
//! undo step.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-conflict-merge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "base\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    git(&dir, &["switch", "--quiet", "-c", "feature/x"]);
    std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Theirs"]);
    git(&dir, &["switch", "--quiet", "main"]);
    std::fs::write(dir.join("a.txt"), "ours\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Ours"]);
    dir
}

const WAIT: Duration = Duration::from_secs(8);

fn menu(app: &mut Headless, row: &str, item: &str) -> Result<(), String> {
    app.right_click(row)?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item(item)
}

/// Waits for `selector`, answering Merge to a confirm shown after the
/// step that raised it settled (the counts are read on a blocking thread
/// first, slower under load): `wait_for_within` answers no dialog.
fn wait_answering(app: &mut Headless, selector: &str) -> Result<(), String> {
    for _ in 0..160 {
        if app.pending_dialog().is_some() {
            app.answer_dialog(DialogAnswer::Press("Merge".into()))?;
        }
        if app.screen().matches(selector)? {
            return Ok(());
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.wait_for_within(selector, WAIT)
}

#[test]
fn merge_conflict_take_theirs_then_continue() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.on_dialog(|_| DialogAnswer::Press("Merge".into()));
    app.wait_for_within("label:feature/x", WAIT)?;
    menu(&mut app, "label:feature/x", "Merge feature/x into main…")?;

    // Left in progress: the banner, no error bar, the file first.
    wait_answering(&mut app, "label:Merging feature/x into main, 1 file conflicted")?;
    assert!(dir.join(".git/MERGE_HEAD").exists(), "not aborted");
    assert!(!app.screen().matches("label:/^Error:/")?, "no error bar");
    assert!(app.screen().matches("label:Conflicted files (1)")?);
    assert!(app.screen().matches("label:a.txt, conflicted")?);
    assert!(!app.screen().matches("label:Unstaged files (1)")?, "not in UNSTAGED too");
    assert!(!app.screen().shows("Write a summary to commit"), "the composer is hidden");

    // Take feature/x's version from the row's menu.
    menu(&mut app, "label:a.txt, conflicted", "Take feature/x's version")?;
    app.wait_for_within("label:Merging feature/x into main, No conflicts left · Continue commits the merge", WAIT)?;
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "theirs\n");

    // Continue: a merge commit, the banner gone, an undo step.
    app.press("label:Continue merge")?;
    app.wait_for_gone("label:/^Merging feature/", WAIT)?;
    assert_eq!(git(&dir, &["log", "-1", "--format=%P"]).split_whitespace().count(), 2, "a merge commit");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]), "Merge branch 'feature/x'");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "theirs\n");
    app.wait_for_within("label:Undo merge of feature/x", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
