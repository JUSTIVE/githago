//! The floating dock of the repository's actions, headless as macOS: it is
//! a toolbar named "Repository actions" at the bottom centre of the area
//! right of the rail, clear of the side pane's divider, holding Undo, Redo,
//! Fetch, Pull, Push, Refresh and More (whose menu holds New Branch, Stash,
//! Pop, Insights and Open on GitHub); the top bar no longer holds the actions; its
//! Fetch fetches from a local bare remote, after which Pull counts the
//! commit behind, and a commit made in the app is counted on Push and taken
//! back by its Undo; Settings hides it; the history's last row scrolls
//! above it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_core::geometry::{Bounds, Points};
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Root, Size};
use nsh_testing::{Headless, Screen};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A bare remote; `mine` with 40 commits pushed and an untracked file;
/// `theirs` pushed one more, which `mine` has not fetched.
fn repo() -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-dock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]);
    for clone in ["mine", "theirs"] {
        git(&base, &["clone", "--quiet", "remote.git", clone]);
        let dir = base.join(clone);
        git(&dir, &["config", "user.name", "Test"]);
        git(&dir, &["config", "user.email", "test@example.com"]);
    }
    let (mine, theirs) = (base.join("mine"), base.join("theirs"));
    for n in 1..=40 {
        git(&mine, &["commit", "--quiet", "--allow-empty", "-m", &format!("Step {n}")]);
    }
    git(&mine, &["push", "--quiet", "origin", "main"]);
    git(&theirs, &["pull", "--quiet", "origin", "main"]);
    git(&theirs, &["commit", "--quiet", "--allow-empty", "-m", "Theirs"]);
    git(&theirs, &["push", "--quiet", "origin", "main"]);
    std::fs::write(mine.join("new.txt"), "new").unwrap();
    (base, mine)
}

const WAIT: Duration = Duration::from_secs(10);
const DOCK: &str = "role:toolbar[Repository actions]";

fn bounds(screen: &Screen, selector: &str) -> Option<Bounds<Points>> {
    let id = screen.id(selector).ok()?;
    screen.layout_nodes().into_iter().find(|n| n.id == id).map(|n| n.bounds)
}

#[test]
fn the_dock_holds_the_actions_over_the_content() -> Result<(), String> {
    let (base, mine) = repo();
    githago::use_settings_file(base.join("support/settings.json"));
    githago::use_scale(1.0);
    githago::open_repository(&mine);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("text:Step 40 >> nth=0", WAIT)?;
    app.wait_for_within(DOCK, WAIT)?;

    // Seven actions in the dock, once each: the top bar keeps only Search.
    for label in ["Nothing to undo", "Nothing to redo", "Fetch", "Pull", "Push", "Refresh", "More actions"] {
        assert!(app.screen().matches(&format!("{DOCK} >> label:{label}"))?, "{label} in the dock");
        assert_eq!(app.screen().count(&format!("label:{label}"))?, 1, "{label} once");
    }
    for gone in ["New branch", "Terminal", "GitHub", "Nothing to stash", "No stashes"] {
        assert!(!app.screen().matches(&format!("{DOCK} >> label:{gone}"))?, "{gone} is not in the dock");
    }
    assert!(app.screen().matches("label:Search history")?, "Search stays in the top bar");
    assert!(!app.screen().matches(&format!("{DOCK} >> label:Search history"))?);

    // More's menu holds the occasional actions, a disabled one saying why.
    app.press(&format!("{DOCK} >> label:More actions"))?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    let menu: Vec<(String, bool)> = app.menu().ok_or("More opens its menu")?.into_iter().map(|e| (e.label, e.disabled)).collect();
    assert_eq!(
        menu,
        [
            ("New Branch…".to_owned(), false),
            ("Stash 1 Change…".to_owned(), false),
            ("No Stashes".to_owned(), true),
            ("Insights".to_owned(), false),
            ("Open on GitHub".to_owned(), false),
        ]
    );
    app.close_menu()?;

    // At the bottom centre of the 1256 pt right of the rail (x 812), 16 pt up,
    // clear of the side pane (its divider at 1440 − 360).
    app.wait_until("the dock in place", WAIT, |s| {
        bounds(s, "id:dock").is_some_and(|b| {
            let mid = b.origin.x.0 + b.size.width.0 / 2.0;
            (mid - 812.0).abs() < 1.0 && (b.origin.y.0 + b.size.height.0 - (900.0 - 16.0)).abs() < 1.0
        })
    })?;
    let dock = bounds(app.screen(), "id:dock").ok_or("no dock")?;
    assert!(dock.origin.x.0 + dock.size.width.0 <= 1440.0 - 360.0 - 16.0, "{dock:?} clears the divider");

    // The history's last row scrolls above it: the list ends in the
    // dock's clearance.
    app.scroll("text:Step 40 >> nth=0", Points(10_000.0))?;
    app.wait_for_within("text:Step 1 >> nth=0", WAIT)?;
    assert!(app.screen().matches("id:history-end")?, "the history leaves room for the dock");
    app.wait_until("the oldest commit above the dock", WAIT, |s| {
        bounds(s, "text:Step 1 >> nth=0").is_some_and(|b| b.origin.y.0 + b.size.height.0 <= dock.origin.y.0)
    })
    .map_err(|e| format!("{e}: Step 1 at {:?}, the dock at {dock:?}", bounds(app.screen(), "text:Step 1 >> nth=0")))?;

    // Fetch, from the dock, from the bare remote: their commit shows.
    app.press(&format!("{DOCK} >> label:Fetch"))?;
    app.wait_for_within("text:Theirs >> nth=0", WAIT)?;
    assert_eq!(git(&mine, &["log", "-1", "--format=%s", "origin/main"]), "Theirs");
    // Their commit is waiting: Pull counts it (VoiceOver hears the count).
    app.wait_for_within(&format!("{DOCK} >> label:Pull, 1 commit behind"), WAIT)?;
    assert!(app.screen().matches(&format!("{DOCK} >> label:Push"))?, "nothing to push yet");

    // A commit made in the app, then the dock's Undo takes it back.
    app.press("Stage all")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.type_text("text:Commit summary", "Docked")?;
    app.press("Commit 1 file")?;
    app.wait_for_within("Working tree clean", WAIT)?;
    assert_eq!(git(&mine, &["log", "-1", "--format=%s"]), "Docked");
    app.wait_for_within(&format!("{DOCK} >> label:Push, 1 commit ahead"), WAIT)?;
    let undo = format!("{DOCK} >> label:Undo commit “Docked”");
    app.wait_for_within(&undo, WAIT)?;
    app.press(&undo)?;
    app.wait_until("HEAD back at Step 40", WAIT, |_| git(&mine, &["log", "-1", "--format=%s"]) == "Step 40")?;
    app.wait_for_within("label:Staged files (1)", WAIT)?;
    app.wait_for_within(&format!("{DOCK} >> label:Push"), WAIT)?;

    // Settings covers the repository and its dock; leaving brings it back.
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.wait_for_gone(DOCK, WAIT)?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.wait_for_within(DOCK, WAIT)?;

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
