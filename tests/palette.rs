//! The command palette, headless (docs/design/finding-things.md, G6): ⌘K
//! opens it over the window; typing finds and ↩ runs a command, shows
//! another tab, checks out a branch; a disabled command is listed but
//! does nothing; Escape clears the query, then closes it.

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

fn repo(name: &str, message: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-palette-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", message]);
    dir
}

const WAIT: Duration = Duration::from_secs(10);
const FIELD: &str = "label:Search commands, repositories, branches and commits";

fn open(app: &mut Headless) -> Result<(), String> {
    app.press_key("mod+k")?;
    app.wait_for_within("label:Command palette", WAIT)
}

#[test]
fn the_palette_runs_commands_shows_tabs_and_checks_out_branches() -> Result<(), String> {
    let first = repo("first", "First repository commit");
    let second = repo("second", "Second repository commit");
    git(&second, &["branch", "feature/login"]);
    githago::open_repository(&first);
    githago::open_repository(&second);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("First repository commit", WAIT)?;

    // ⌘K, an empty query: the commands. Typing finds one; ↩ runs it.
    open(&mut app)?;
    app.wait_for_within("text:COMMANDS", WAIT)?;
    app.type_text(FIELD, "search hist")?;
    app.wait_for_within("label:Search History", WAIT)?;
    app.press_key("enter")?;
    app.wait_for_gone("label:Command palette", WAIT)?;
    app.wait_for_within("label:Search commits", WAIT)?;
    app.press("label:Close search")?;
    app.wait_for_gone("label:Search commits", WAIT)?;

    // A sha the history lacks: one HISTORY row, no `Go to` row.
    open(&mut app)?;
    app.type_text(FIELD, "e4b91c0")?;
    app.wait_for_within("label:Search history for “e4b91c0”", WAIT)?;
    assert!(!app.screen().shows("Go to e4b91c0"), "{:?}", app.screen().texts());
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Command palette", WAIT)?;

    // A disabled command is listed, and ↩ on it does nothing.
    open(&mut app)?;
    app.type_text(FIELD, "pop stash")?;
    app.wait_for_within("label:Pop Stash", WAIT)?;
    assert!(!app.screen().enabled("label:Pop Stash >> nth=0")?, "nothing to pop");
    // Escape clears the query, then closes.
    app.press_key("escape")?;
    app.wait_for_within("text:COMMANDS", WAIT)?;
    assert!(app.screen().matches("label:Command palette")?);
    app.press_key("escape")?;
    app.wait_for_gone("label:Command palette", WAIT)?;

    // Another tab by its name.
    let name = second.file_name().unwrap().to_string_lossy().into_owned();
    open(&mut app)?;
    app.type_text(FIELD, &name)?;
    app.wait_for_within("text:REPOSITORIES", WAIT)?;
    app.press_key("enter")?;
    app.wait_for_within("Second repository commit", WAIT)?;

    // A branch: ↩ checks it out.
    open(&mut app)?;
    app.type_text(FIELD, "feat log")?;
    app.wait_for_within("text:BRANCHES", WAIT)?;
    app.press_key("enter")?;
    app.wait_until("feature/login checked out", WAIT, |_| git(&second, &["symbolic-ref", "--short", "HEAD"]).trim() == "feature/login")?;

    // A commit by its summary: selected in the history.
    open(&mut app)?;
    app.type_text(FIELD, "second repo")?;
    app.wait_for_within("text:COMMITS", WAIT)?;
    app.press_key("enter")?;
    app.wait_for_within("label:Copy commit sha", WAIT)?;

    drop(app);
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
    Ok(())
}
