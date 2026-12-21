//! The sidebar's open sections share its height so a short one shows whole
//! (docs/design/sidebar-share.md), headless: with hundreds of branches
//! open in LOCAL, the worktrees under it are still on screen, unclipped,
//! and LOCAL scrolls in what is left.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository with 400 branches and two more worktrees.
fn repo() -> PathBuf {
    let base = std::env::temp_dir().join(format!("githago-share-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("main-repo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    let refs: String = (0..400).map(|i| format!("create refs/heads/b{i:03} HEAD\n")).collect();
    let mut child =
        Command::new("git").arg("-C").arg(&dir).args(["update-ref", "--stdin"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), refs.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    for name in ["wt-one", "wt-two"] {
        git(&dir, &["worktree", "add", "--quiet", "-b", &name.replace("wt-", "tree-"), base.join(name).to_str().unwrap(), "HEAD"]);
    }
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn worktrees_show_under_hundreds_of_branches() -> Result<(), String> {
    let dir = repo();
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:b001", WAIT)?;
    app.wait_for_within("text:wt-two", WAIT)?;
    app.settle();

    for name in ["wt-one", "wt-two"] {
        let at = app.screen().layout(&format!("text:{name}"))?.ok_or(format!("{name} is not on screen"))?;
        assert!(!at.hidden && !at.clipped, "the worktree {name} shows whole: {at:?}");
        assert!(at.bounds.size.height.0 > 0.0, "the worktree {name} has a height: {at:?}");
    }
    // LOCAL keeps the rest, and still shows a good part of its rows.
    let first = app.screen().layout("label:b001")?.ok_or("b001 is not on screen")?;
    assert!(!first.clipped, "LOCAL's first rows show: {first:?}");
    Ok(())
}
