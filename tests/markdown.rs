//! Markdown in the right pane and the file view, headless
//! (docs/design/markdown-rendering.md): a commit message written in
//! Markdown shows its heading, list and code block, its trailers as
//! written; a plain message stays one text as written; a link opens its
//! URL; a Markdown file's Blame shows the document rendered, and Source
//! (remembered in Settings) its blame.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const MARKDOWN: &str = "Parse configs lazily

The parser reads a file when a key is asked for.

## Why

Startup read **every** file. See [the issue](https://example.com/issues/12).

- `Config::get` reads on first use
- `Config::load` is gone

```rust
let cfg = Config::open(\"app.toml\")?;
```

Co-Authored-By: Bo <bo@example.com>
Signed-off-by: Ann <ann@example.com>
";

const PLAIN_BODY: &str = "The parser read past the end.
Changes:
  parser.c: check the length
  lexer.c: stop at EOF";

/// README.md, then a commit whose message is Markdown, then a plain one.
fn repo(base: &Path) -> PathBuf {
    let dir = base.join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("README.md"), "# Demo project\n\nA **small** library.\n\n## Install\n\n- one\n- two\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Add README"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", MARKDOWN]);
    std::fs::write(dir.join("a.txt"), "b\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", &format!("Fix the crash on start\n\n{PLAIN_BODY}")]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn markdown_renders_where_it_was_written() -> Result<(), String> {
    let base = std::env::temp_dir().join(format!("githago-markdown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = repo(&base);
    let settings = base.join("support/settings.json");
    githago::use_settings_file(&settings);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;

    // A plain message: one text, as written, its line breaks and indents
    // kept; nothing of it rendered.
    app.wait_for_within("label:/^Fix the crash on start, Test, /", WAIT)?;
    app.press("label:/^Fix the crash on start, Test, /")?;
    app.wait_for_within(&format!("text:{PLAIN_BODY}"), WAIT)?;
    assert!(!app.screen().matches("id:commit-message")?, "a plain message is not rendered");

    // A Markdown message: its heading is a header, its list items and code
    // block are texts of their own, its trailers one text as written.
    app.press("label:/^Parse configs lazily, Test, /")?;
    app.wait_for_within("id:commit-message", WAIT)?;
    let msg = |what: &str| format!("id:commit-message >> {what}");
    for want in ["role:header[Why]", "text:Config::get reads on first use", "text:let cfg = Config::open(\"app.toml\")?;"] {
        app.wait_for_within(&msg(want), WAIT).map_err(|e| format!("the message shows {want}: {e}"))?;
    }
    assert!(!app.screen().shows("## Why"), "the heading's hashes are markup, not text");
    assert!(app.screen().matches(&msg("text:Co-Authored-By: Bo <bo@example.com>\nSigned-off-by: Ann <ann@example.com>"))?);

    // A link opens its URL in the browser.
    app.press(&msg("text:the issue"))?;
    app.wait_until("the link opened", WAIT, |s| s.opened_urls().iter().any(|u| u == "https://example.com/issues/12"))?;

    // README.md's Blame: rendered by default, Source shows its blame.
    app.press("label:/^Add README, Test, /")?;
    app.wait_for_within("label:README.md", WAIT)?;
    app.right_click("label:README.md")?;
    for _ in 0..50 {
        if app.menu().is_some() {
            break;
        }
        app.wait(Duration::from_millis(50))?;
    }
    app.choose_menu_item("Blame")?;
    app.wait_for_within("id:markdown-file >> role:header[Demo project]", WAIT)?;
    assert!(app.screen().matches("id:markdown-file >> role:header[Install]")?);
    assert!(app.screen().accessibility_state("role:button[Rendered]").is_ok_and(|a| a.selected), "Rendered is chosen");
    app.press("role:button[Source]")?;
    app.wait_for_within("text:# Demo project", WAIT)?;
    assert!(!app.screen().matches("id:markdown-file")?, "Source shows the blame in place of the document");
    app.wait_until("Source remembered", WAIT, |_| {
        std::fs::read_to_string(&settings).is_ok_and(|s| s.contains("\"markdown_source\": true"))
    })?;
    app.press("role:button[Rendered]")?;
    app.wait_for_within("id:markdown-file >> role:header[Demo project]", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
