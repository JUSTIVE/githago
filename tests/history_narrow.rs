//! The history in a narrow window, headless: the summary keeps its room
//! (docs/design/history-rows.md). The date and id give way, the refs
//! column shrinks, and the row's label still says everything.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{Bounds, EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const WAIT: Duration = Duration::from_secs(5);

/// A text's frame, by what it says, on the row of the summary `row` (the
/// sidebar names the branches too).
fn at(app: &Headless, s: &str, row: &str) -> Result<Bounds<Points>, String> {
    let nodes = app.screen().layout_nodes();
    let frame = |s: &str| {
        nodes.iter().filter(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == s)).map(|n| n.bounds).collect::<Vec<_>>()
    };
    let row = *frame(row).first().ok_or_else(|| format!("no summary {row:?} on screen"))?;
    frame(s).into_iter().find(|b| (mid(b) - mid(&row)).abs() < 8.0).ok_or_else(|| format!("no text {s:?} on the row"))
}

fn mid(b: &Bounds<Points>) -> f32 {
    b.origin.y.0 + b.size.height.0 / 2.0
}

/// A `YYYY-MM-DD` text shown on the row of `row`, if any.
fn date_on_row(app: &Headless, row: &Bounds<Points>) -> Option<String> {
    let is_date = |t: &str| t.len() == 10 && t.char_indices().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() });
    app.screen()
        .layout_nodes()
        .iter()
        .filter(|n| !n.hidden && (mid(&n.bounds) - mid(row)).abs() < 8.0)
        .filter_map(|n| n.text.as_ref().map(|t| t.text.text.clone()))
        .find(|t| is_date(t))
}

/// At 1100 x 800 the newest commit, with three refs, still shows its chip
/// and at least 200 pt of summary; its date has left the row, not its
/// label.
#[test]
fn a_narrow_history_gives_the_summary_room() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("githago-history-narrow-{}", std::process::id()));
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
        viewport: Size::new(Points(1100.0), Points(800.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within(r"label:/^Top, Test Person, \d{4}-\d{2}-\d{2}, commit [0-9a-f]{7}, HEAD, /", WAIT)?;
    app.wait_for_within(r"label:/^Tagged, Test Person, \d{4}-\d{2}-\d{2}, commit [0-9a-f]{7}, /", WAIT)?;
    app.wait_for_within("text:Top", WAIT)?;

    let top = at(&app, "Top", "Top")?;
    assert!(top.size.width.0 >= 200.0, "the summary is {} wide", top.size.width.0);
    let main = at(&app, "main", "Top")?;
    let end = main.origin.x.0 + main.size.width.0;
    assert!(end <= top.origin.x.0, "main ends at {end}, after the summary starts at {}", top.origin.x.0);
    let date = date_on_row(&app, &top);
    assert!(date.is_none(), "the date still shows: {date:?}");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
