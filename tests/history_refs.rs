//! The history's refs, headless: in their own column at the row's
//! leading edge, left of the graph and the summary.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const WAIT: Duration = Duration::from_secs(5);

/// A branch and a tag both show left of their commit's summary; a third
/// ref folds into `+1`.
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
    let summary = at(&app, "Tagged", "Tagged")?;
    for name in ["topic", "v1"] {
        let chip = at(&app, name, "Tagged")?;
        let end = chip.origin.x.0 + chip.size.width.0;
        assert!(end <= summary.origin.x.0, "{name} ends at {end}, after the summary starts at {}", summary.origin.x.0);
    }
    // The newest commit has three refs: HEAD's branch first, another
    // branch, then `+1` for the tag.
    let at = |s: &str| at(&app, s, "Top");
    let top = at("Top")?;
    let main = at("main")?;
    let other = at("other")?;
    let more = at("+1")?;
    assert!(main.origin.x.0 < other.origin.x.0, "HEAD's branch first");
    assert!(other.origin.x.0 < more.origin.x.0 && more.origin.x.0 < top.origin.x.0);
    assert!(at("v2").is_err(), "the third ref folds into +1");

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
