//! The history's refs, headless: in their own column at the row's
//! leading edge, left of the graph and the summary.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

/// One app at a time in this binary: `githago::open_repository` fills a
/// process-wide list the next app takes, so two tests starting at once
/// could open each other's repository.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn one() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const WAIT: Duration = Duration::from_secs(5);

/// A commit's refs show left of its summary; two or more stack, the top
/// card's name alone, and fan out while the mouse is over them.
#[test]
fn refs_sit_in_a_column_left_of_the_summary() -> Result<(), String> {
    let _one = one();
    let dir = std::env::temp_dir().join(format!("githago-history-refs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test Person"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Tagged"]);
    git(&dir, &["branch", "topic"]);
    git(&dir, &["tag", "v1"]);
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Top"]);
    git(&dir, &["branch", "other"]);
    git(&dir, &["tag", "v2"]);

    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() },
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    // The row still says its refs.
    app.wait_for_within(r"label:/^Tagged, Test Person, \d{4}-\d{2}-\d{2}, commit [0-9a-f]{7}, (topic, v1|v1, topic)$/", WAIT)?;
    app.wait_for_within("text:topic", WAIT)?;

    // A text's frame, by what it says, on the row of the summary `row`
    // (the sidebar names the branches too).
    let at = |app: &Headless, s: &str, row: &str| {
        let nodes = app.screen().layout_nodes();
        let frame = |s: &str| {
            nodes.iter().filter(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == s)).map(|n| n.bounds).collect::<Vec<_>>()
        };
        let mid = |b: &nsh_engine::Bounds<Points>| b.origin.y.0 + b.size.height.0 / 2.0;
        let row = *frame(row).first().ok_or_else(|| format!("no summary {row:?} on screen"))?;
        frame(s).into_iter().find(|b| (mid(b) - mid(&row)).abs() < 8.0).ok_or_else(|| format!("no text {s:?} on the row"))
    };
    // Two refs stack: the first (a branch before a tag) is the top card,
    // the tag is behind it, its name not shown.
    let summary = at(&app, "Tagged", "Tagged")?;
    let chip = at(&app, "topic", "Tagged")?;
    let end = chip.origin.x.0 + chip.size.width.0;
    assert!(end <= summary.origin.x.0, "topic ends at {end}, after the summary starts at {}", summary.origin.x.0);
    assert!(at(&app, "v1", "Tagged").is_err(), "v1 is stacked behind topic");

    // The newest commit has three refs: HEAD's branch on top, another
    // branch and a tag behind it.
    let top = at(&app, "Top", "Top")?;
    let main = at(&app, "main", "Top")?;
    assert!(main.origin.x.0 + main.size.width.0 <= top.origin.x.0, "the stack ends before the summary");
    for name in ["other", "v2"] {
        assert!(at(&app, name, "Top").is_err(), "{name} is stacked behind main");
    }
    assert!(at(&app, "+1", "Top").is_err(), "the stack replaces +N");

    // The mouse over the stack spreads it into a column of whole names
    // floating over the rows around (the newest row: all below), every
    // card at the same x, none over the summary, which has not moved.
    app.hover("id:refs-main")?;
    app.wait(Duration::from_millis(400))?;
    let column = fanned_column(&app, "Top", &["main", "other", "v2"])?;
    let mut ys: Vec<f32> = column.iter().map(|f| f.origin.y.0).collect();
    ys.sort_by(f32::total_cmp);
    assert!(ys.windows(2).all(|w| w[1] - w[0] >= 10.0), "the cards are stacked vertically: {ys:?}");
    // The cards past the row start below its edge, where its focus ring
    // runs, not across it.
    let row = stack_of(&app, "Top")?;
    let bottom = row.origin.y.0 + row.size.height.0;
    for f in &column[1..] {
        assert!(f.origin.y.0 > bottom + 3.0, "a card at {f:?} crosses the row's edge at {bottom}");
    }
    let summary = at(&app, "Top", "Top")?;
    assert_eq!(summary.origin.x.0, top.origin.x.0, "the fan does not move the summary");
    for f in &column {
        assert!(f.origin.x.0 + f.size.width.0 <= summary.origin.x.0, "a card at {f:?} runs over the summary at {summary:?}");
    }
    assert!(at(&app, "v1", "Tagged").is_err(), "only the hovered stack fans");

    // Leaving folds it back: only the top name shows.
    app.hover("label:/^Tagged, /")?;
    app.wait(Duration::from_millis(400))?;
    assert!(at(&app, "main", "Top").is_ok());
    assert!(fanned_column(&app, "Top", &["main"]).is_ok());
    for name in ["other", "v2"] {
        assert!(fanned_column(&app, "Top", &[name]).is_err(), "{name} is back behind main");
    }

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The frame of the summary `row`.
fn summary_of(app: &Headless, row: &str) -> Result<nsh_engine::Bounds<Points>, String> {
    app.screen()
        .layout_nodes()
        .iter()
        .find(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == row))
        .map(|n| n.bounds)
        .ok_or_else(|| format!("no summary {row:?}"))
}

/// The frame of the ref stack on the row of the summary `row`: the row's
/// height.
fn stack_of(app: &Headless, row: &str) -> Result<nsh_engine::Bounds<Points>, String> {
    let summary = summary_of(app, row)?;
    let mid = |b: &nsh_engine::Bounds<Points>| b.origin.y.0 + b.size.height.0 / 2.0;
    app.screen()
        .layout_nodes()
        .iter()
        .find(|n| n.test_id.as_deref().is_some_and(|id| id.starts_with("refs-")) && (mid(&n.bounds) - mid(&summary)).abs() < 8.0)
        .map(|n| n.bounds)
        .ok_or_else(|| format!("no stack on {row:?}"))
}

/// The frames of the texts `names` in the refs and graph area of the
/// row of the summary `row`: right of the stack's leading edge (the
/// sidebar names the refs too), left of the summary. Each name's
/// leftmost frame (the column's card, not the faded stack's top card).
/// Their x is the same within 1 pt.
fn fanned_column(app: &Headless, row: &str, names: &[&str]) -> Result<Vec<nsh_engine::Bounds<Points>>, String> {
    let nodes = app.screen().layout_nodes();
    let summary = summary_of(app, row)?;
    let stack = stack_of(app, row)?;
    let frames = names
        .iter()
        .map(|s| {
            nodes
                .iter()
                .filter(|n| {
                    !n.hidden
                        && n.text.as_ref().is_some_and(|t| t.text.text == *s)
                        && n.bounds.origin.x.0 >= stack.origin.x.0 - 0.5
                        && n.bounds.origin.x.0 < summary.origin.x.0
                })
                .map(|n| n.bounds)
                .min_by(|a, b| a.origin.x.0.total_cmp(&b.origin.x.0))
                .ok_or_else(|| format!("no {s:?} in the fan"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let x = frames[0].origin.x.0;
    for (s, f) in names.iter().zip(&frames) {
        assert!((f.origin.x.0 - x).abs() <= 1.0, "{s:?} at x {} is not in line with {x}", f.origin.x.0);
    }
    Ok(frames)
}

/// Five refs spread into a column: every name, one card a slot, all in
/// line, none over the summary, which does not move.
#[test]
fn five_refs_spread_into_a_column() -> Result<(), String> {
    let _one = one();
    let dir = std::env::temp_dir().join(format!("githago-history-fan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test Person"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Commit 4"]);
    git(&dir, &["branch", "feature/a-rather-long-branch-name"]);
    git(&dir, &["branch", "other"]);
    git(&dir, &["tag", "v1.0.0"]);
    git(&dir, &["tag", "release-candidate"]);

    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() },
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:/^Commit 4, /", WAIT)?;
    app.wait_for_within("id:refs-main", WAIT)?;
    let summary = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .iter()
            .find(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == "Commit 4"))
            .map(|n| n.bounds.origin.x.0)
            .ok_or("no summary")
    };
    let before = summary(&app)?;

    app.hover("id:refs-main")?;
    app.wait(Duration::from_millis(400))?;
    let names = ["main", "feature/a-rather-long-branch-name", "other", "release-candidate", "v1.0.0"];
    let column = fanned_column(&app, "Commit 4", &names)?;
    let mut ys: Vec<f32> = column.iter().map(|f| f.origin.y.0).collect();
    ys.sort_by(f32::total_cmp);
    assert!(ys.windows(2).all(|w| w[1] - w[0] >= 10.0), "one card a slot: {ys:?}");
    assert_eq!(summary(&app)?, before, "the fan does not move the summary");
    for f in &column {
        assert!(f.origin.x.0 + f.size.width.0 <= before, "a card at {f:?} runs over the summary at {before}");
    }

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The fanned column takes no pointer: pressing the stack under it
/// selects its row, as pressing any other part of the row does.
#[test]
fn pressing_a_fanned_stack_selects_its_row() -> Result<(), String> {
    let _one = one();
    let dir = std::env::temp_dir().join(format!("githago-history-fan-press-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test Person"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Tagged"]);
    git(&dir, &["branch", "topic"]);
    git(&dir, &["tag", "v1"]);
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Top"]);

    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() },
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("id:refs-topic", WAIT)?;
    app.hover("id:refs-topic")?;
    app.wait(Duration::from_millis(400))?;
    app.wait_for_within("id:ref-fan", WAIT)?;
    app.press("id:refs-topic")?;
    app.wait_until("Tagged selected", WAIT, |s| s.accessibility_state("label:/^Tagged, /").is_ok_and(|a| a.selected))?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A column opened by the keyboard never leaves the list: it folds while
/// the list scrolls and opens again at rest only with its row wholly in
/// view.
#[test]
fn a_fanned_column_stays_inside_the_list_as_it_scrolls() -> Result<(), String> {
    let _one = one();
    let dir = std::env::temp_dir().join(format!("githago-history-fan-scroll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test Person"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    for i in 1..=60 {
        std::fs::write(dir.join("a.txt"), format!("{i}")).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", &format!("Commit {i}")]);
        if i == 50 {
            git(&dir, &["branch", "topic"]);
            git(&dir, &["tag", "v50"]);
        }
    }

    githago::open_repository(&dir);
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment: Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() },
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("id:refs-topic", WAIT)?;
    // Selected with the list's keyboard: the column opens.
    app.press("label:/^Commit 50, /")?;
    app.wait(Duration::from_millis(400))?;
    app.wait_for_within("id:ref-fan", WAIT)?;

    // The list's viewport: the scroll view around its end.
    let viewport = |app: &Headless| -> Result<nsh_engine::Bounds<Points>, String> {
        let nodes = app.screen().layout_nodes();
        let mut at = nodes.iter().find(|n| n.test_id.as_deref() == Some("history-end")).ok_or("no history-end")?.parent;
        loop {
            let n = nodes.iter().find(|n| n.id == at).ok_or("no scroll view round the list")?;
            if n.scroll.is_some() {
                return Ok(n.bounds);
            }
            at = n.parent;
        }
    };
    let inside = |app: &Headless, when: &str| -> Result<(), String> {
        let list = viewport(app)?;
        for fan in app.screen().layout_nodes().iter().filter(|n| !n.hidden && n.test_id.as_deref() == Some("ref-fan")) {
            let (top, bottom) = (fan.bounds.origin.y.0, fan.bounds.origin.y.0 + fan.bounds.size.height.0);
            let (lt, lb) = (list.origin.y.0, list.origin.y.0 + list.size.height.0);
            assert!(top >= lt - 0.5 && bottom <= lb + 0.5, "{when}: the column at {top}..{bottom} leaves the list's {lt}..{lb}");
        }
        Ok(())
    };
    inside(&app, "at rest")?;
    let mut opened_again = false;
    for step in 0..12 {
        if app.scroll("id:history-end", Points(110.0)).is_err() {
            break;
        }
        inside(&app, &format!("scrolling, step {step}"))?;
        app.wait(Duration::from_millis(400))?;
        inside(&app, &format!("at rest, step {step}"))?;
        opened_again |= app.screen().count("id:ref-fan").unwrap_or(0) > 0;
    }
    assert!(opened_again, "the column opens again once the list is at rest with its row in view");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
