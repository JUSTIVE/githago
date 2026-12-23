//! File history, headless (docs/design/finding-things.md, A16): from a
//! commit's file row, File History lists the commits that touched the
//! file under both its names (`git log --follow`), and the older one's
//! diff is of the file under its old path.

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

/// old.txt: "one", "two"; renamed to new.txt in "three"; changed in "four".
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-file-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("old.txt"), "a\nb\nc\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "one"]);
    std::fs::write(dir.join("old.txt"), "a\nb\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "two"]);
    git(&dir, &["mv", "old.txt", "new.txt"]);
    git(&dir, &["commit", "--quiet", "-m", "three"]);
    std::fs::write(dir.join("new.txt"), "a\nB\nC\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "four"]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn file_history_follows_a_rename() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:/^four, Test, /", WAIT)?;
    app.press("label:/^four, Test, /")?;
    app.wait_for_within("label:new.txt", WAIT)?;

    // The file row's menu: File History.
    app.right_click("label:new.txt")?;
    let mut menu = None;
    for _ in 0..50 {
        menu = app.menu();
        if menu.is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    let labels: Vec<String> = menu.ok_or("no menu")?.into_iter().map(|e| e.label).collect();
    for want in ["File History", "Blame", "Open in Editor", "Copy Path"] {
        assert!(labels.iter().any(|l| l == want), "{want} in {labels:?}");
    }
    app.choose_menu_item("File History")?;

    // Four commits, from both names; the newest selected, its diff shown.
    app.wait_for_within("label:History of new.txt, 4 commits", WAIT)?;
    app.wait_for_within("label:/^three, Test, .*, renamed from old.txt$/", WAIT)?;
    app.wait_for_within("label:/^Commit [0-9a-f]{7}$/", WAIT)?;

    // The older commit, from before the rename: its diff of old.txt.
    app.press("label:/^two, Test, /")?;
    app.wait_for_within("text:old.txt", WAIT)?;
    let two = git(&dir, &["rev-parse", "--short=7", "HEAD~2"]).trim().to_owned();
    app.wait_for_within(&format!("label:Commit {two}"), WAIT)?;

    // Escape closes the file view: the history is back.
    app.press_key("escape")?;
    app.wait_for_gone("label:History of new.txt, 4 commits", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
