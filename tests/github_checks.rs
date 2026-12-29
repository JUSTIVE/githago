//! GitHub's checks and the PR pane (docs/quality.md, B2, B3), headless,
//! with a fake `gh` on the PATH answering from tests/fixtures/gh (no
//! network): the commits in view get their checks' marks in one batched
//! GraphQL request, the selected commit's details list its checks, and a
//! pull request pressed in the sidebar opens the PR pane, which Escape
//! closes.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository whose `origin` is on GitHub (never fetched), with two
/// commits, and a folder holding the fake `gh`, which logs its arguments.
fn scratch() -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("githago-gh-checks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["remote", "add", "origin", "https://github.com/octo/demo.git"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Older commit"]);
    std::fs::write(dir.join("a.txt"), "b\n").unwrap();
    git(&dir, &["commit", "--quiet", "-am", "Newest commit"]);

    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gh");
    let log = base.join("gh.log");
    let script = format!(
        r#"#!/bin/sh
echo "$@" >> '{log}'
case "$1 $2" in
  "pr list") cat '{f}/pr_list.json' ;;
  "issue list") echo '[]' ;;
  "pr view") cat '{f}/pr_view.json' ;;
  "api graphql") case "$*" in
      *pullRequest\(*) cat '{f}/pull_checks.json' ;;
      *) cat '{f}/checks.json' ;;
    esac ;;
  "auth status") echo '  Logged in to github.com account octo (keyring)' ;;
  *) echo "fake gh: $*" >&2; exit 1 ;;
esac
"#,
        log = log.display(),
        f = fixtures.display()
    );
    let gh = bin.join("gh");
    std::fs::write(&gh, script).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    (base, dir, log)
}

const WAIT: Duration = Duration::from_secs(8);

#[test]
fn checks_marks_and_the_pull_request_pane() -> Result<(), String> {
    let (base, dir, log) = scratch();
    // The fake `gh` comes first on the PATH `gh` is run with.
    githago::use_gh_from(base.join("bin"));
    githago::use_settings_file(base.join("support/settings.json"));
    githago::open_repository(&dir);
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("Newest commit", WAIT)?;

    // The rows in view: the newest commit passed (`c0`), the older failed
    // (`c1`), each mark named for screen readers, and the row says so too.
    app.wait_for_within("label:Checks passed", WAIT)?;
    app.wait_for_within("label:Checks failed", WAIT)?;
    assert!(app.screen().matches("label:/^Newest commit, .*, checks passed$/")?, "the row's label ends with its checks");
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    // The commits' checks (the pull requests' checks are a request of their own).
    let commits_asked = |l: &str| l.starts_with("api graphql") && !l.contains("pullRequest(");
    let graphql: Vec<&str> = calls.lines().filter(|l| commits_asked(l)).collect();
    assert_eq!(graphql.len(), 1, "the rows in view are asked in one request: {calls}");
    assert!(graphql[0].contains("--hostname github.com") && graphql[0].contains("owner=octo") && graphql[0].contains("name=demo"));
    assert!(graphql[0].contains("c0:object") && graphql[0].contains("c1:object") && !graphql[0].contains("c2:object"));

    // The newest commit's details list its checks; a check opens its page.
    app.press("label:/^Newest commit, /")?;
    app.wait_for_within("CHECKS", WAIT)?;
    assert!(app.screen().matches("label:build, Passed")?);
    assert!(app.screen().matches("label:ci/lint, Passed")?);
    app.press("label:build, Passed")?;
    app.wait_until("the check's page opened", WAIT, |s| {
        s.opened_urls().iter().any(|u| u == "https://github.com/octo/demo/actions/runs/1/job/11")
    })?;
    let asked = std::fs::read_to_string(&log).unwrap_or_default().lines().filter(|l| commits_asked(l)).count();
    assert_eq!(asked, 1, "a commit's checks are asked once, then kept");

    // The pull request in the sidebar's GitHub tab opens the PR pane.
    app.press("role:tab[/^GitHub/]")?;
    // Each row says its state and its checks together, which come after
    // the list in one request of their own, asked by number.
    app.wait_for_within("label:#7 Cache the parsed config, Open, checks running", WAIT)?;
    for want in ["label:#8 Retry a failed fetch, Draft, checks failed", "label:#9 Rewrite the introduction, Open, checks passed"] {
        app.wait_for_within(want, WAIT)?;
    }
    assert!(app.screen().matches("label:#10 Try a new layout, Draft")?, "no checks: nothing said of them");
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    let pulls: Vec<&str> = calls.lines().filter(|l| l.starts_with("api graphql") && l.contains("pullRequest(")).collect();
    assert_eq!(pulls.len(), 1, "the listed pull requests' checks are one request: {calls}");
    assert!(pulls[0].contains("--hostname github.com") && pulls[0].contains("owner=octo") && pulls[0].contains("name=demo"));
    assert!(pulls[0].contains("p0:pullRequest(number:7)") && pulls[0].contains("p3:pullRequest(number:10)"));
    assert!(calls.lines().any(|l| l.starts_with("pr list") && l.contains("state")), "the list asks for the state: {calls}");
    app.press("label:/^#7 Cache the parsed config, /")?;
    app.wait_for_within("id:pull-pane >> text:main ← config-cache", WAIT)?;
    let pane = |what: &str| format!("id:pull-pane >> {what}");
    for want in [
        "text:#7 · Open · ann",
        "label:No conflicts with the base branch",
        "label:Approved",
        "label:1 of 3 checks running",
        // The description is Markdown: two paragraphs.
        "id:pull-description >> text:Caches the parsed config.",
        "id:pull-description >> text:Fixes #12.",
        "label:Commits (2)",
        "label:Test the cache, Bo, commit 2222222, opens on GitHub",
        "label:test, Running",
        "role:button[Open on GitHub]",
        "label:Check out pull request #7",
    ] {
        assert!(app.screen().matches(&pane(want))?, "the PR pane shows {want}");
    }
    assert!(!app.screen().matches("CHANGED FILES")?, "the commit's details gave way to the pull request");
    app.press(&pane("role:button[Open on GitHub]"))?;
    app.wait_until("the pull request's page opened", WAIT, |s| s.opened_urls().iter().any(|u| u == "https://github.com/octo/demo/pull/7"))?;
    let views = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(views.lines().any(|l| l.starts_with("pr view 7 --json")), "the pane reads the pull request: {views}");

    // A commit missing from the history read opens its page on GitHub.
    app.press(&pane("label:Test the cache, Bo, commit 2222222, opens on GitHub"))?;
    app.wait_until("the commit's page opened", WAIT, |s| {
        s.opened_urls().iter().any(|u| u == "https://github.com/octo/demo/pull/7/commits/2222222222222222222222222222222222222222")
    })?;
    assert!(app.screen().matches("id:pull-pane")?, "the pane stays");

    // Escape closes the pane: the changes are back on the right.
    app.press_key("escape")?;
    app.wait_for_gone("id:pull-pane", WAIT)?;

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
