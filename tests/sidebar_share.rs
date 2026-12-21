//! The sidebar's open sections share its height so a short one shows whole
//! (docs/design/sidebar-share.md), headless: with hundreds of branches
//! open in LOCAL, REMOTE's two rows under it are still on screen,
//! unclipped, and LOCAL scrolls in what is left; the Worktrees tab shows
//! its rows whole, this window's first (docs/design/sidebar-tabs.md).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository with 400 branches, two remote branches and two more
/// worktrees.
fn repo() -> PathBuf {
    // The real path: git lists worktrees by it, and the app matches this
    // window's worktree to its own root.
    let base = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("githago-share-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("main-repo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    let refs: String = (0..400)
        .map(|i| format!("create refs/heads/b{i:03} HEAD\n"))
        .chain(["r-one", "r-two"].map(|n| format!("create refs/remotes/origin/{n} HEAD\n")))
        .collect();
    let mut child =
        Command::new("git").arg("-C").arg(&dir).args(["update-ref", "--stdin"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), refs.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    for name in ["wt-one", "wt-two"] {
        git(&dir, &["worktree", "add", "--quiet", "-b", &name.replace("wt-", "tree-"), base.join(name).to_str().unwrap(), "HEAD"]);
    }
    dir
}

/// The app opens its repository through a process-wide call: one window
/// at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(10);

fn start(dir: &Path) -> Result<Headless, String> {
    githago::use_scale(1.0);
    githago::open_repository(dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// Whether `selector`'s element is on screen, whole.
fn whole(app: &Headless, selector: &str, name: &str) -> Result<(), String> {
    let at = app.screen().layout(selector)?.ok_or(format!("{name} is not on screen"))?;
    assert!(!at.hidden && !at.clipped, "{name} shows whole: {at:?}");
    assert!(at.bounds.size.height.0 > 0.0, "{name} has a height: {at:?}");
    Ok(())
}

#[test]
fn remote_shows_under_hundreds_of_branches() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let mut app = start(&dir)?;
    app.wait_for_within("label:b001", WAIT)?;
    app.press("label:Remote (2)")?;
    app.wait_for_within("text:origin/r-two", WAIT).or_else(|_| app.wait_for_within("text:r-two", WAIT))?;
    app.settle();

    for name in ["r-one", "r-two"] {
        whole(&app, &format!("text:/{name}$/"), name)?;
    }
    // LOCAL keeps the rest, and still shows a good part of its rows.
    let first = app.screen().layout("label:b001")?.ok_or("b001 is not on screen")?;
    assert!(!first.clipped, "LOCAL's first rows show: {first:?}");
    Ok(())
}

#[test]
fn worktrees_fill_their_tab() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo();
    let mut app = start(&dir)?;
    app.wait_for_within("label:b001", WAIT)?;
    app.press("label:Worktrees (3)")?;
    app.wait_for_within("text:wt-two", WAIT)?;
    app.settle();
    for name in ["wt-one", "wt-two"] {
        whole(&app, &format!("text:{name}"), name)?;
    }
    // This window's worktree is the first row (pinned: it paints last), and
    // the branches are gone.
    let row = |name: &str| app.screen().layout(&format!("role:button[/{name}/]"))?.ok_or(format!("{name}'s row"));
    let (first, second) = (row("main-repo")?, row("wt-one")?);
    assert!(first.bounds.origin.y.0 < second.bounds.origin.y.0, "this window's worktree is first: {first:?} {second:?}");
    assert!(!app.shows("b001"), "Branches' rows are not shown");
    Ok(())
}
