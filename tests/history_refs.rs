//! The history's refs, headless: in their own column at the row's
//! leading edge, left of the graph and the summary.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const WAIT: Duration = Duration::from_secs(5);

/// A commit's refs show left of its summary; two or more stack, the top
/// card's name alone, and fan out while the mouse is over them.
#[test]
fn refs_sit_in_a_column_left_of_the_summary() -> Result<(), String> {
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

    // The mouse over the stack fans it out: every name, HEAD's branch
    // against the graph and the rest toward the leading side in order,
    // and the summary has not moved.
    app.hover("id:refs-main")?;
    app.wait(Duration::from_millis(400))?;
    // The column holds two cards and a count: `v2` is counted.
    let main = at(&app, "main", "Top")?;
    let other = at(&app, "other", "Top")?;
    let more = at(&app, "+1", "Top")?;
    assert!(more.origin.x.0 < other.origin.x.0 && other.origin.x.0 < main.origin.x.0, "fanned toward the leading side");
    assert!(at(&app, "v2", "Top").is_err(), "v2 is counted, not shown");
    fanned_in_column(&app, "Top", &["+1", "other", "main"])?;
    assert_eq!(at(&app, "Top", "Top")?.origin.x.0, top.origin.x.0, "the fan does not move the summary");
    assert!(at(&app, "v1", "Tagged").is_err(), "only the hovered stack fans");

    // Leaving folds it back.
    app.hover("label:/^Tagged, /")?;
    app.wait(Duration::from_millis(400))?;
    assert!(at(&app, "main", "Top").is_ok());
    for name in ["other", "v2"] {
        assert!(at(&app, name, "Top").is_err(), "{name} is back behind main");
    }

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The fanned stack of the row of the summary `row`, its visible items
/// leading to trailing (`order`, the top card last): one apart from the
/// next by at least a card's padding and glyph, every one inside the
/// stack's box (none cut at its leading edge, none over the graph).
fn fanned_in_column(app: &Headless, row: &str, order: &[&str]) -> Result<(), String> {
    let nodes = app.screen().layout_nodes();
    let mid = |b: &nsh_engine::Bounds<Points>| b.origin.y.0 + b.size.height.0 / 2.0;
    let row_mid = nodes
        .iter()
        .find(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == row))
        .map(|n| mid(&n.bounds))
        .ok_or_else(|| format!("no summary {row:?}"))?;
    let on_row = |b: &nsh_engine::Bounds<Points>| (mid(b) - row_mid).abs() < 8.0;
    let top = order.last().copied().unwrap_or_default();
    let stack = nodes
        .iter()
        .find(|n| n.test_id.as_deref() == Some(&format!("refs-{top}")) && on_row(&n.bounds))
        .map(|n| n.bounds)
        .ok_or_else(|| format!("no stack refs-{top} on {row:?}"))?;
    // The rightmost frame of a text: the fan's top card, over the faded
    // stack's.
    let frames = order
        .iter()
        .map(|s| {
            nodes
                .iter()
                .filter(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == *s) && on_row(&n.bounds))
                .map(|n| n.bounds)
                .max_by(|a, b| a.origin.x.0.total_cmp(&b.origin.x.0))
                .ok_or_else(|| format!("no {s:?} in the fan"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (left, right) = (stack.origin.x.0, stack.origin.x.0 + stack.size.width.0);
    for (s, f) in order.iter().zip(&frames) {
        let end = f.origin.x.0 + f.size.width.0;
        assert!(f.origin.x.0 >= left && end <= right + 0.5, "{s:?} at {}..{end} leaves the stack's {left}..{right}", f.origin.x.0);
    }
    // A name's text and the next card's are at least the padding between
    // them, a 4 pt gap and the next glyph apart: the cards do not overlap.
    for (w, pair) in frames.windows(2).zip(order.windows(2)) {
        let gap = w[1].origin.x.0 - (w[0].origin.x.0 + w[0].size.width.0);
        assert!(gap >= 16.0, "{:?} and {:?} are {gap} apart: the cards overlap", pair[0], pair[1]);
    }
    Ok(())
}

/// Five refs fan out inside the refs column: names truncate, the cards
/// that still do not fit are counted, nothing overlaps or clips, and the
/// graph and summary stay clear.
#[test]
fn five_refs_fan_out_inside_the_column() -> Result<(), String> {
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
    // What shows: the top card last, then the others in label order, a
    // count for the rest.
    let names = ["feature/a-rather-long-branch-name", "other", "release-candidate", "v1.0.0"];
    // On the row (the sidebar names the refs too).
    let nodes = app.screen().layout_nodes();
    let mid = |b: &nsh_engine::Bounds<Points>| b.origin.y.0 + b.size.height.0 / 2.0;
    let frames = |s: &str| {
        nodes.iter().filter(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == s)).map(|n| mid(&n.bounds)).collect::<Vec<_>>()
    };
    let row = *frames("Commit 4").first().ok_or("no summary")?;
    let visible = |s: &str| frames(s).iter().any(|m| (m - row).abs() < 8.0);
    let shown: Vec<&str> = names.iter().copied().filter(|s| visible(s)).collect();
    let count = format!("+{}", names.len() - shown.len());
    let mut order: Vec<&str> = Vec::new();
    if shown.len() < names.len() {
        assert!(visible(&count), "the {} cards left over are counted as {count}", names.len() - shown.len());
        order.push(&count);
    }
    order.extend(shown.iter().rev());
    order.push("main");
    fanned_in_column(&app, "Commit 4", &order)?;
    assert_eq!(summary(&app)?, before, "the fan does not move the summary");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
