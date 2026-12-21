//! The sidebar's tabs (docs/design/sidebar-tabs.md), headless: ⌥⌘1 to ⌥⌘4
//! and the strip's arrows choose a tab, ⌥⌘F goes back to Branches with the
//! keyboard in its field, each tab filters on its own, and each
//! repository keeps its tab.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::{DialogAnswer, Headless};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository with a few branches, a stash and one more worktree.
fn repo(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("githago-tabs-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join(format!("repo-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    for b in ["alpha", "beta"] {
        git(&dir, &["branch", b]);
    }
    git(&dir, &["worktree", "add", "--quiet", "-b", "gamma", base.join("wt-gamma").to_str().unwrap(), "HEAD"]);
    std::fs::write(dir.join("a.txt"), "changed\n").unwrap();
    git(&dir, &["stash", "push", "--quiet", "-m", "keep this"]);
    dir
}

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(10);

fn start(dirs: &[&Path]) -> Result<Headless, String> {
    githago::use_scale(1.0);
    for dir in dirs {
        githago::open_repository(dir);
    }
    let environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())
}

/// Whether the tab whose name starts with `name` is the chosen one.
fn chosen(app: &Headless, name: &str) -> bool {
    app.screen().accessibility_state(&format!("role:tab[/^{name}/]")).is_ok_and(|a| a.selected)
}

#[test]
fn the_keys_choose_a_tab_and_alt_cmd_f_goes_back_to_branches() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("keys");
    let mut app = start(&[&dir])?;
    app.wait_for_within("label:alpha", WAIT)?;
    assert!(chosen(&app, "Branches"), "a launch opens on Branches");
    // Nothing of the other tabs is made before they are shown.
    assert!(!app.screen().matches("label:/^keep this, /")? && !app.shows("wt-gamma"), "hidden tabs make no rows");

    for (keys, name, row) in [
        ("mod+alt+2", "Worktrees", "text:wt-gamma"),
        ("mod+alt+3", "Stashes", "label:/^keep this, /"),
        ("mod+alt+4", "GitHub", "text:Filter GitHub"),
        ("mod+alt+1", "Branches", "label:alpha"),
    ] {
        app.press_key(keys)?;
        app.wait_until(name, WAIT, |s| s.accessibility_state(&format!("role:tab[/^{name}/]")).is_ok_and(|a| a.selected))?;
        app.wait_for_within(row, WAIT)?;
    }

    // The strip: Shift+Tab from the filter reaches it; ← and → stop at the
    // ends.
    app.press_key("mod+alt+f")?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("shift+tab")?;
    for _ in 0..4 {
        app.press_key("right")?;
    }
    app.wait_until("GitHub", WAIT, |s| s.accessibility_state("role:tab[/^GitHub/]").is_ok_and(|a| a.selected))?;
    for _ in 0..5 {
        app.press_key("left")?;
    }
    app.wait_until("Branches", WAIT, |s| s.accessibility_state("role:tab[/^Branches/]").is_ok_and(|a| a.selected))?;
    app.press_key("end")?;
    app.wait_until("GitHub", WAIT, |s| s.accessibility_state("role:tab[/^GitHub/]").is_ok_and(|a| a.selected))?;

    // ⌥⌘F from another tab shows Branches with the caret in its field.
    app.press_key("mod+alt+f")?;
    app.wait_until("Branches", WAIT, |s| s.accessibility_state("role:tab[/^Branches/]").is_ok_and(|a| a.selected))?;
    app.wait(Duration::from_millis(300))?;
    for c in ["b", "e", "t"] {
        app.press_key(c)?;
    }
    app.wait_for_gone("label:alpha", WAIT)?;
    assert!(app.shows("beta"), "the typing went to Branches' field");
    drop(app);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    Ok(())
}

#[test]
fn each_tab_filters_on_its_own() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("filters");
    let mut app = start(&[&dir])?;
    app.wait_for_within("label:alpha", WAIT)?;
    app.type_text("text:Filter branches", "zzz")?;
    app.wait_for_within("text:No matches", WAIT)?;
    // A branch query does not empty Worktrees.
    app.press("role:tab[/^Worktrees/]")?;
    app.wait_for_within("text:wt-gamma", WAIT)?;
    assert!(!app.shows("No matches"));
    app.type_text("text:Filter worktrees", "nothing-like-this")?;
    app.wait_for_within("text:No matches", WAIT)?;
    app.clear("text:nothing-like-this")?;
    app.wait_for_within("text:wt-gamma", WAIT)?;
    // Back on Branches, its query is still there.
    app.press("role:tab[/^Branches/]")?;
    app.wait_for_within("text:No matches", WAIT)?;
    drop(app);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    Ok(())
}

#[test]
fn each_repository_keeps_its_tab() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (one, two) = (repo("one"), repo("two"));
    let mut app = start(&[&one, &two])?;
    app.wait_for_within("label:alpha", WAIT)?;
    app.press_key("mod+1")?;
    app.wait(Duration::from_millis(600))?;
    app.press_key("mod+alt+3")?;
    app.wait_until("Stashes", WAIT, |s| s.accessibility_state("role:tab[/^Stashes/]").is_ok_and(|a| a.selected))?;
    app.press_key("mod+2")?;
    app.wait(Duration::from_millis(800))?;
    app.wait_until("Branches in the other", WAIT, |s| s.accessibility_state("role:tab[/^Branches/]").is_ok_and(|a| a.selected))?;
    app.press_key("mod+1")?;
    app.wait_until("Stashes again", WAIT, |s| s.accessibility_state("role:tab[/^Stashes/]").is_ok_and(|a| a.selected))?;
    drop(app);
    for dir in [one, two] {
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
    Ok(())
}

/// A shortcut that hides the field holding the caret gives the keyboard to
/// the chosen tab: ← and → then move the strip.
#[test]
fn a_tab_chosen_from_a_field_takes_the_keyboard() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("fieldkeys");
    let mut app = start(&[&dir])?;
    app.wait_for_within("label:alpha", WAIT)?;
    // Filter worktrees' caret, then ⌥⌘1.
    app.press_key("mod+alt+2")?;
    app.wait_for_within("text:wt-gamma", WAIT)?;
    app.type_text("text:Filter worktrees", "gam")?;
    app.press_key("mod+alt+1")?;
    app.wait_until("Branches", WAIT, |s| s.accessibility_state("role:tab[/^Branches/]").is_ok_and(|a| a.selected))?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("right")?;
    app.wait_until("Worktrees", WAIT, |s| s.accessibility_state("role:tab[/^Worktrees/]").is_ok_and(|a| a.selected))?;
    // ⌥⌘F, then ⌥⌘3: the same from Branches' field.
    app.press_key("mod+alt+f")?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("mod+alt+3")?;
    app.wait_until("Stashes", WAIT, |s| s.accessibility_state("role:tab[/^Stashes/]").is_ok_and(|a| a.selected))?;
    app.wait(Duration::from_millis(300))?;
    app.press_key("right")?;
    app.wait_until("GitHub", WAIT, |s| s.accessibility_state("role:tab[/^GitHub/]").is_ok_and(|a| a.selected))?;
    drop(app);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    Ok(())
}

/// After a Drop on a filtered list, the keyboard goes to the next stash the
/// filter shows, not to the one the whole list's place would give.
#[test]
fn a_drop_under_a_filter_focuses_the_next_stash_shown() -> Result<(), String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = repo("dropfilter");
    git(&dir, &["stash", "drop", "--quiet"]);
    // Newest first: other, keep one, keep two, keep three.
    for name in ["keep three", "keep two", "keep one", "other"] {
        std::fs::write(dir.join("a.txt"), format!("{name}\n")).unwrap();
        git(&dir, &["stash", "push", "--quiet", "-m", name]);
    }
    // The simulator gives a view its own keys (the rows' ⌘⌫) as Linux does.
    githago::use_scale(1.0);
    githago::open_repository(&dir);
    let environment = Environment { os: Os::Linux, idiom: Idiom::Desktop, ..Environment::default() };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    app.wait_for_within("label:alpha", WAIT)?;
    app.press_key("mod+alt+3")?;
    app.wait_for_within("label:/^keep one, /", WAIT)?;
    app.type_text("text:Filter stashes", "keep")?;
    app.wait_for_gone("label:/^other, /", WAIT)?;
    // The title ⌘⌫ asks for the row with the keyboard, cancelled; `Drop`
    // answers the one that is wanted.
    let alerts = Arc::new(Mutex::new(Vec::<String>::new()));
    let answer = Arc::new(Mutex::new("Cancel"));
    let (seen, pick) = (alerts.clone(), answer.clone());
    app.on_dialog(move |d| {
        seen.lock().unwrap().push(d.title.clone().unwrap_or_default());
        DialogAnswer::Press((*pick.lock().unwrap()).into())
    });
    let focused = |app: &mut Headless| -> Result<Option<String>, String> {
        alerts.lock().unwrap().clear();
        app.press_key("cmd+backspace")?;
        for _ in 0..20 {
            if let Some(title) = alerts.lock().unwrap().first() {
                return Ok(Some(title.clone()));
            }
            app.wait(Duration::from_millis(25))?;
        }
        Ok(None)
    };
    // From the filter, Tab until "keep one" has the keyboard.
    let mut reached = false;
    for _ in 0..30 {
        app.press_key("tab")?;
        let got = focused(&mut app)?;
        if got.as_deref() == Some("Drop stash “keep one”?") {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab never reached keep one");
    *answer.lock().unwrap() = "Drop";
    app.press_key("cmd+backspace")?;
    app.wait_for_gone("label:/^keep one, /", WAIT)?;
    app.wait(Duration::from_millis(300))?;
    *answer.lock().unwrap() = "Cancel";
    assert_eq!(focused(&mut app)?.as_deref(), Some("Drop stash “keep two”?"), "the next stash the filter shows");
    drop(app);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    Ok(())
}
