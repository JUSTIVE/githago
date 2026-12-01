//! The diff's options and image diff (docs/quality.md, D3, D4), headless:
//! whitespace left out (a whitespace-only change disappears, and hunks no
//! longer stage), other context sizes, and an image's two versions with
//! their dimensions.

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

/// Thirty lines committed, then line 5 indented (whitespace only) and
/// line 20 changed; `logo.png` committed at 16 × 8, then 32 × 24.
fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-diff-options-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    let body = lines("line", 30);
    std::fs::write(dir.join("a.txt"), &body).unwrap();
    std::fs::write(dir.join("logo.png"), png(16, 8)).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    std::fs::write(dir.join("a.txt"), body.replace("line 5\n", "    line 5\n").replace("line 20\n", "LINE 20\n")).unwrap();
    std::fs::write(dir.join("logo.png"), png(32, 24)).unwrap();
    std::fs::write(dir.join("big.txt"), lines("row", 25_000)).unwrap();
    dir
}

/// `{word} 1` to `{word} {n}`, a line each.
fn lines(word: &str, n: usize) -> String {
    use std::fmt::Write as _;
    (1..=n).fold(String::new(), |mut s, i| {
        let _ = writeln!(s, "{word} {i}");
        s
    })
}

/// A PNG's signature and header: enough for its dimensions.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

const WAIT: Duration = Duration::from_secs(8);

/// Chooses `item` from the diff header's options menu.
fn option(app: &mut Headless, item: &str) -> Result<(), String> {
    app.press("label:/^Diff options/")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item(item)
}

#[test]
fn whitespace_context_and_images() -> Result<(), String> {
    let dir = repo();
    githago::open_repository(&dir);
    // A desktop: the options are a popup menu.
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:Unstaged files (3)", WAIT)?;

    // Both changes, each its own hunk, which stage.
    app.press("label:a.txt")?;
    app.wait_for_within("text:Lines 2–8", WAIT)?;
    assert!(app.screen().shows("Lines 17–23"));
    assert!(app.screen().matches("label:Stage lines 17 to 23")?);

    // Whitespace left out: the indented line's hunk disappears, the other
    // stays, and hunks no longer stage (the header says why).
    option(&mut app, "Ignore all whitespace")?;
    app.wait_for_gone("text:Lines 2–8", WAIT)?;
    assert!(app.screen().shows("Lines 17–23"));
    app.wait_for_within("text:/Whitespace hidden: show it to stage hunks or lines/", WAIT)?;
    assert!(app.press("label:Stage lines 17 to 23").is_err(), "a hunk does not stage with whitespace hidden");
    assert!(git(&dir, &["diff", "--cached", "--name-only"]).trim().is_empty(), "nothing was staged");

    // Shown again: both hunks, and staging is back.
    option(&mut app, "Show whitespace changes")?;
    app.wait_for_within("text:Lines 2–8", WAIT)?;
    app.wait_for_gone("text:/Whitespace hidden/", WAIT)?;

    // Context: none, ten lines, the whole file.
    option(&mut app, "No context")?;
    app.wait_for_within("text:Line 20", WAIT)?;
    assert!(app.screen().shows("Line 5"));
    option(&mut app, "10 lines of context")?;
    app.wait_for_within("text:Lines 1–30", WAIT)?;
    option(&mut app, "Whole file")?;
    app.wait_for_within("text:Lines 1–30", WAIT)?;
    app.wait_for_within("text:/Context changed/", WAIT)?;
    option(&mut app, "3 lines of context")?;
    app.wait_for_within("text:Lines 17–23", WAIT)?;

    // An image: its two versions side by side, each with its dimensions.
    app.press_key("escape")?;
    app.wait_for_gone("text:Lines 17–23", WAIT)?;
    app.press("label:logo.png")?;
    app.wait_for_within("label:/^Before, .* · 16 × 8$/", WAIT)?;
    assert!(app.screen().matches("label:/^After, .* · 32 × 24$/")?);
    assert!(app.screen().shows("BEFORE") && app.screen().shows("AFTER"));
    assert!(!app.screen().shows("Binary files"));

    // A large file waits behind a notice until Show anyway.
    app.press_key("escape")?;
    app.wait_for_gone("label:/^Before, /", WAIT)?;
    app.press("label:big.txt")?;
    app.wait_for_within("text:/^This diff is large \\(.*, 25,00\\d lines\\)\\.$/", WAIT)?;
    assert!(!app.screen().shows("row 24999"), "nothing drawn yet");
    app.press("label:Show the large diff anyway")?;
    app.wait_for_gone("text:/^This diff is large/", WAIT)?;
    app.wait_for_within("text:Lines 1–25000", WAIT)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
