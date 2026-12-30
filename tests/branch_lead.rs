//! The branch chosen in the sidebar leads the graph's lane 0
//! (docs/design/branch-lead-lane.md), headless as macOS: with `main`
//! (HEAD) and `topic` diverging after `Base`, HEAD's line is on lane 0 at
//! first; pressing the LOCAL row `topic` puts `topic`'s line there with no
//! read of the repository and one layout; the history's own presses move no
//! lane; Escape lets the lead go back to HEAD. A checkout in a terminal
//! after a press gives lane 0 back to HEAD's line.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use githago::probe::{graph_runs_of, lanes_of, lead_ghosts_of, loads_of};
use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `main` (HEAD, two commits) and `topic` (two newer commits), diverging
/// after `Base`.
fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-branch-lead-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Base"]);
    for n in ["one", "two"] {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Main {n}")]);
    }
    git(&dir, &["switch", "--quiet", "-c", "topic", "main~2"]);
    for n in ["one", "two"] {
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("Topic {n}")]);
    }
    git(&dir, &["switch", "--quiet", "main"]);
    dir
}

const WAIT: Duration = Duration::from_secs(8);

fn lane(dir: &Path, id: &str) -> Option<u8> {
    lanes_of(dir).into_iter().find(|(i, _)| i == id).map(|(_, l)| l)
}

/// Waits until `id` is on `lane`.
fn wait_lane(app: &mut Headless, dir: &Path, id: &str, want: u8) -> Result<(), String> {
    for _ in 0..100 {
        if lane(dir, id) == Some(want) {
            return Ok(());
        }
        app.wait(Duration::from_millis(50))?;
    }
    Err(format!("{id} is on lane {:?}, not {want}: {:?}", lane(dir, id), lanes_of(dir)))
}

#[test]
fn the_branch_chosen_in_the_sidebar_leads_lane_0() -> Result<(), String> {
    let dir = repo("press");
    let (main_tip, topic_tip) = (git(&dir, &["rev-parse", "main"]), git(&dir, &["rev-parse", "topic"]));
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    for s in ["text:Main two", "text:Topic two", "text:Base"] {
        app.wait_for_within(s, WAIT)?;
    }

    // HEAD leads at first.
    wait_lane(&mut app, &dir, &main_tip, 0)?;
    assert_eq!(lane(&dir, &topic_tip), Some(1), "{:?}", lanes_of(&dir));

    // The LOCAL row `topic`: its line leads, nothing is read again, one layout.
    let (loads, runs) = (loads_of(&dir), graph_runs_of(&dir));
    app.press("label:topic")?;
    wait_lane(&mut app, &dir, &topic_tip, 0)?;
    assert_eq!(lane(&dir, &main_tip), Some(1), "{:?}", lanes_of(&dir));
    assert_eq!(loads_of(&dir), loads, "the press reads no repository");
    assert_eq!(graph_runs_of(&dir), runs + 1, "one layout");

    // A press in the history moves no lane.
    let runs = graph_runs_of(&dir);
    app.press("text:Main two >> nth=0")?;
    app.wait(Duration::from_millis(500))?;
    assert_eq!(graph_runs_of(&dir), runs, "selecting a commit lays nothing out");
    assert_eq!((lane(&dir, &topic_tip), lane(&dir, &main_tip)), (Some(0), Some(1)));

    // Escape lets go of the selection and the lead: HEAD leads again.
    app.press_key("escape")?;
    wait_lane(&mut app, &dir, &main_tip, 0)?;
    assert_eq!(lane(&dir, &topic_tip), Some(1), "{:?}", lanes_of(&dir));

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The pin outlives a rename of HEAD's branch and the reads that follow it
/// (a refresh in flight can read the disk between the rename's work and its
/// end; specs/BranchLeadPinCode.tla, RaceFix): `topic` stays on lane 0.
#[test]
fn the_lead_survives_renaming_heads_branch_with_reads_around_it() -> Result<(), String> {
    let dir = repo("rename");
    let topic_tip = git(&dir, &["rev-parse", "topic"]);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    for s in ["text:Main two", "text:Topic two", "text:Base"] {
        app.wait_for_within(s, WAIT)?;
    }
    app.press("label:topic")?;
    wait_lane(&mut app, &dir, &topic_tip, 0)?;

    // Rename HEAD's `main` from its menu, with a refresh pressed at once.
    app.right_click("label:main")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("Rename main…")?;
    app.wait_for_within("Rename main", WAIT)?;
    app.clear("id:prompt-field-0")?;
    app.type_text("id:prompt-field-0", "main2")?;
    app.press("role:button[Rename]")?;
    app.press_key("cmd+r")?;
    app.wait_for_within("label:main2", WAIT)?;
    for _ in 0..3 {
        app.press_key("cmd+r")?;
        app.wait(Duration::from_millis(300))?;
    }
    wait_lane(&mut app, &dir, &topic_tip, 0)?;
    assert_eq!(lane(&dir, &git(&dir, &["rev-parse", "main2"])), Some(1), "{:?}", lanes_of(&dir));

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A checkout outside the app right after a press is "this is my line now"
/// (docs/design/branch-lead-lane.md 3.2): once the watcher's read lands,
/// HEAD's new line leads lane 0, not the branch pressed before
/// (specs/BranchLeadPinExternal.tla, `BaseFix`).
#[test]
fn a_checkout_in_a_terminal_gives_lane_0_back_to_head() -> Result<(), String> {
    let dir = repo("outside");
    git(&dir, &["branch", "side", "main~2"]);
    git(&dir, &["switch", "--quiet", "side"]);
    git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Side one"]);
    git(&dir, &["switch", "--quiet", "main"]);
    let (main_tip, topic_tip, side_tip) =
        (git(&dir, &["rev-parse", "main"]), git(&dir, &["rev-parse", "topic"]), git(&dir, &["rev-parse", "side"]));
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    for s in ["text:Main two", "text:Topic two", "text:Side one", "text:Base"] {
        app.wait_for_within(s, WAIT)?;
    }
    wait_lane(&mut app, &dir, &main_tip, 0)?;

    // A LOCAL branch that is not HEAD's: its line leads.
    app.press("label:topic")?;
    wait_lane(&mut app, &dir, &topic_tip, 0)?;

    // `git checkout side` in a terminal: the watcher reads it, and side's
    // line (HEAD's now) leads.
    let watched = githago::probe::watcher_loads_of(&dir);
    git(&dir, &["checkout", "--quiet", "side"]);
    app.wait_until("the watcher read the checkout", WAIT, |_| githago::probe::watcher_loads_of(&dir) > watched)?;
    wait_lane(&mut app, &dir, &side_tip, 0)?;
    assert_ne!(lane(&dir, &topic_tip), Some(0), "{:?}", lanes_of(&dir));

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The lead's tip below the top of the history draws a faint line down lane
/// 0 from the top to it (docs/design/branch-lead-lane.md, section 15): with
/// `topic` newer than HEAD's `main`, the rows above `main`'s tip carry it
/// while HEAD leads; pressing `topic` (now the top row) clears it; pinning
/// `main` brings it back.
#[test]
fn a_faint_line_leads_down_to_a_tip_below_the_top() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("githago-branch-lead-ghost-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let at = |args: &[&str], date: &str| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    at(&["commit", "--quiet", "--allow-empty", "-m", "Base"], "2024-01-01T10:00:00");
    at(&["commit", "--quiet", "--allow-empty", "-m", "Main one"], "2024-01-02T10:00:00");
    git(&dir, &["switch", "--quiet", "-c", "topic", "main~1"]);
    at(&["commit", "--quiet", "--allow-empty", "-m", "Topic one"], "2024-01-03T10:00:00");
    at(&["commit", "--quiet", "--allow-empty", "-m", "Topic two"], "2024-01-04T10:00:00");
    git(&dir, &["switch", "--quiet", "main"]);
    let (main_tip, topic_tip) = (git(&dir, &["rev-parse", "main"]), git(&dir, &["rev-parse", "topic"]));
    let topic_one = git(&dir, &["rev-parse", "topic~1"]);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    for s in ["text:Main one", "text:Topic two", "text:Base"] {
        app.wait_for_within(s, WAIT)?;
    }
    let wait_ghosts = |app: &mut Headless, want: &[&str]| -> Result<(), String> {
        for _ in 0..100 {
            if lead_ghosts_of(&dir) == want {
                return Ok(());
            }
            app.wait(Duration::from_millis(50))?;
        }
        Err(format!("faint line on {:?}, not {want:?}: {:?}", lead_ghosts_of(&dir), lanes_of(&dir)))
    };

    // HEAD leads, its tip third: the two topic rows above and the tip's top.
    wait_lane(&mut app, &dir, &main_tip, 0)?;
    wait_ghosts(&mut app, &[topic_tip.as_str(), topic_one.as_str(), main_tip.as_str()])?;

    // topic leads from the top row: no faint line.
    app.press("label:topic")?;
    wait_lane(&mut app, &dir, &topic_tip, 0)?;
    wait_ghosts(&mut app, &[])?;

    // main pinned: its tip is below again.
    app.press("label:main")?;
    wait_lane(&mut app, &dir, &main_tip, 0)?;
    wait_ghosts(&mut app, &[topic_tip.as_str(), topic_one.as_str(), main_tip.as_str()])?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
