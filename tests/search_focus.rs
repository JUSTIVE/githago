//! ⌘F puts the keyboard in the history search field: typing right after
//! it searches, with no click on the field, both when the band opens and
//! when it is already open and the list has the keyboard.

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

fn commit(dir: &Path, author: &str, file: &str, message: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("{message}\n")).unwrap();
    git(dir, &["add", "."]);
    git(
        dir,
        &[
            "-c",
            &format!("user.name={author}"),
            "-c",
            &format!("user.email={}@example.com", author.to_lowercase()),
            "commit",
            "--quiet",
            "-m",
            message,
        ],
    );
}

fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    commit(&dir, "Alice", "README.md", "Add readme");
    commit(&dir, "Bob", "src/cache.rs", "Fix cache bug");
    commit(&dir, "Alice", "src/cache.rs", "Fix cache again");
    commit(&dir, "Bob", "docs.md", "Write docs");
    dir
}

const WAIT: Duration = Duration::from_secs(10);
const FIELD: &str = "label:Search commits";

#[test]
fn command_f_focuses_the_search_field() -> Result<(), String> {
    let dir = repo("search-focus");
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Write docs", WAIT)?;

    // Opening: the next keys are the query's.
    app.press_key("mod+f")?;
    app.wait_for_within(FIELD, WAIT)?;
    for k in ["d", "o", "c", "s"] {
        app.press_key(k)?;
    }
    app.wait_for_within("text:1 / 1", WAIT)?;
    assert!(app.screen().matches("label:/^Write docs, .*matches search/")?, "the query 'docs' lit its commit");
    assert!(app.screen().shows("Fix cache bug"), "the history keeps every row");

    // Already open, the keyboard in the list: ⌘F takes it back to the field.
    app.press("Write docs")?;
    app.press_key("mod+f")?;
    app.press_key("x")?;
    app.wait_for_within("No matches", WAIT)?;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
