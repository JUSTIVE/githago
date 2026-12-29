//! The sidebar's lists as trees by the `/` in their names, and selection in
//! the repository's accent (docs/design/sidebar-tree-and-accent-selection.md),
//! headless: LOCAL, REMOTE, TAGS and the Worktrees tab group their refs under
//! folder rows (a lone ref stays flat, a chain of single folders is one row,
//! the checked-out branch is pinned outside the tree); a press and the arrow
//! keys open and close folders; a query opens every folder and clearing it
//! brings back the user's; a repository keeps its folders while another is
//! shown; a selected row is filled and inked in the accent.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use nsh_engine::{EngineConfig, Environment, Idiom, Os, Points, Root, Size};
use nsh_testing::Headless;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// One test at a time: the repositories and the settings file are the
/// process's.
static ONE: Mutex<()> = Mutex::new(());

const WAIT: Duration = Duration::from_secs(10);

/// `main` (and most branches) on the first commit; `feature/search`, which
/// is checked out, on the second. Local: main, develop, feature/login,
/// feature/search, feature/deep/a, feature/deep/b, fix/one, a/b/c/d,
/// a/b/c/e, and wt/a and wt/b in worktrees. Remote: origin/main,
/// origin/feature/x, origin/feature/y. Tags: release/1.0, release/1.1, v1.
fn repo(base: &Path, name: &str) -> PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "First"]);
    for b in ["develop", "feature/login", "feature/deep/a", "feature/deep/b", "fix/one", "a/b/c/d", "a/b/c/e"] {
        git(&dir, &["branch", b]);
    }
    for t in ["release/1.0", "release/1.1", "v1"] {
        git(&dir, &["tag", t]);
    }
    for (b, folder) in [("wt/a", "wt-a"), ("wt/b", "wt-b")] {
        git(&dir, &["worktree", "add", "--quiet", "-b", b, base.join(format!("{name}-{folder}")).to_str().unwrap(), "main"]);
    }
    for r in ["origin/main", "origin/feature/x", "origin/feature/y"] {
        git(&dir, &["update-ref", &format!("refs/remotes/{r}"), "HEAD"]);
    }
    git(&dir, &["switch", "--quiet", "-c", "feature/search"]);
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Second"]);
    dir
}

fn base(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("githago-sidebar-tree-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

/// The app on `dirs`, the first shown. `manual`: a clock only the test
/// moves, and reduced motion (the colours are read once it has settled).
fn start(dirs: &[&Path], settings: &str, manual: bool) -> Result<Headless, String> {
    let file = dirs[0].parent().unwrap().join("support/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, settings).unwrap();
    githago::use_scale(1.0);
    githago::use_settings_file(&file);
    for dir in dirs {
        githago::open_repository(dir);
    }
    // The simulator gives a view its own keys as Linux does.
    let environment = Environment { os: if manual { Os::MacOs } else { Os::Linux }, idiom: Idiom::Desktop, reduce_motion: manual, ..Environment::default() };
    let mut config = EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        environment,
        ..EngineConfig::new(Root::of::<githago::App>())
    };
    if manual {
        config.clock = nsh_core::time::Clock::manual(SystemTime::now());
    }
    Headless::start(config).map_err(|e| e.to_string())
}

fn has(app: &Headless, selector: &str) -> bool {
    app.screen().matches(selector).unwrap_or(false)
}

fn expect(app: &Headless, selector: &str, want: bool, what: &str) {
    assert_eq!(has(app, selector), want, "{what}: `{selector}`");
}

#[test]
fn refs_group_into_folders_and_fold_by_press_and_arrow_keys() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("fold");
    let dir = repo(&base, "tree");
    let mut app = start(&[&dir], "{}", false)?;

    // LOCAL. HEAD's folder is open, with HEAD pinned out of its count.
    app.wait_for_within("label:feature, 3 branches, expanded", WAIT)?;
    expect(&app, "label:deep, 2 branches, collapsed", true, "a folder in an open folder, closed");
    expect(&app, "label:a/b/c, 2 branches, collapsed", true, "a chain of single folders is one row");
    expect(&app, "label:wt, 2 branches, collapsed", true, "a folder");
    expect(&app, "label:fix/one", true, "a lone ref is flat");
    expect(&app, "label:fix, 1 branch, collapsed", false, "no folder of one");
    expect(&app, "label:fix, 1 branches, collapsed", false, "no folder of one");
    assert_eq!(app.screen().count("label:feature/search")?, 1, "the pinned branch is not repeated in its folder");
    expect(&app, "label:feature/login", true, "a leaf in the open folder, by its full name");
    expect(&app, "label:main", true, "a loose branch");
    expect(&app, "label:feature/deep/a", false, "what is in a closed folder is not made");
    // Folders are tree items with their depth; a leaf has its depth too.
    assert_eq!(app.screen().accessibility_level("label:feature, 3 branches, expanded")?, Some(1));
    assert_eq!(app.screen().accessibility_level("label:deep, 2 branches, collapsed")?, Some(2));
    assert_eq!(app.screen().accessibility_level("label:feature/login")?, Some(2));
    assert_eq!(app.screen().accessibility_level("label:main")?, Some(1));
    assert_eq!(app.screen().accessibility_state("label:feature, 3 branches, expanded")?.expanded, Some(true));
    assert_eq!(app.screen().accessibility_state("label:deep, 2 branches, collapsed")?.expanded, Some(false));
    // The row of the checked-out branch says so.
    assert!(app.screen().accessibility_state("label:feature/search")?.current.is_some(), "the pinned row is the current one");

    expect(&app, "role:tree[Local branches]", true, "LOCAL's list is a Tree");
    // REMOTE: the remote's own folder is open, its folders closed.
    app.press("label:Remote (3)")?;
    expect(&app, "role:tree[Remote branches]", true, "REMOTE's list is a Tree");
    app.wait_for_within("label:origin, 3 branches, expanded", WAIT)?;
    expect(&app, "label:feature, 2 branches, collapsed", true, "REMOTE groups under the remote");
    expect(&app, "label:origin/main", true, "a remote branch, by its full name");
    expect(&app, "label:origin/feature/x", false, "closed");
    app.press("label:Remote (3)")?;

    // TAGS.
    app.press("label:Tags (3)")?;
    app.wait_for_within("label:release, 2 tags, collapsed", WAIT)?;
    expect(&app, "role:tree[Tags]", true, "TAGS' list is a Tree");
    expect(&app, "label:v1, tag", true, "a loose tag");
    app.press("label:release, 2 tags, collapsed")?;
    app.wait_for_within("label:release/1.0, tag", WAIT)?;
    // Not a double-click.
    app.wait(Duration::from_millis(500))?;
    app.press("label:release, 2 tags, expanded")?;
    app.wait_for_gone("label:release/1.0, tag", WAIT)?;
    app.press("label:Tags (3)")?;

    // WORKTREES: by branch name.
    app.press("role:tab[/^Worktrees/]")?;
    app.wait_for_within("label:wt, 2 worktrees, collapsed", WAIT)?;
    expect(&app, "role:tree[Worktrees]", true, "the worktrees' list is a Tree");
    expect(&app, "label:feature/search, tree", true, "this window's worktree is pinned, by its full branch name and its folder");
    app.press("label:wt, 2 worktrees, collapsed")?;
    app.wait_for_within("label:wt/a, tree-wt-a", WAIT)?;
    app.press("role:tab[/^Branches/]")?;

    // Folding, by press and by the arrow keys.
    app.press("label:deep, 2 branches, collapsed")?;
    app.wait_for_within("label:feature/deep/a", WAIT)?;
    expect(&app, "label:deep, 2 branches, expanded", true, "opened by a press");
    // The press gave the keyboard to the folder: ↓ ↓ goes to its second child.
    app.press_key("down")?;
    app.press_key("down")?;
    // ← from a child goes to its folder, which stays open; ← again closes it.
    app.press_key("left")?;
    app.wait(Duration::from_millis(200))?;
    expect(&app, "label:deep, 2 branches, expanded", true, "← from a child only goes to its folder");
    app.press_key("left")?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;
    expect(&app, "label:feature/deep/a", false, "closed");
    // → opens it; → again goes to its first child, and ← back to it.
    app.press_key("right")?;
    app.wait_for_within("label:deep, 2 branches, expanded", WAIT)?;
    app.press_key("right")?;
    app.press_key("left")?;
    app.wait(Duration::from_millis(200))?;
    expect(&app, "label:deep, 2 branches, expanded", true, "← from the first child goes to the folder");
    // ← at the top of the tree stops; ↑ at the first row stops.
    app.press_key("left")?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;

    // The user's choice is kept under a query, and comes back with the
    // query gone. `deep` is closed now.
    app.type_text("id:filter-branches", "deep/a")?;
    app.wait_for_within("label:feature/deep/a", WAIT)?;
    expect(&app, "label:a/b/c, 2 branches, collapsed", false, "only matches show");
    expect(&app, "label:feature/search", false, "the pinned branch is a match like another");
    expect(&app, "label:deep, 2 branches, collapsed", false, "a folder left with one match shows it flat");
    app.clear("id:filter-branches")?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;
    expect(&app, "label:a/b/c, 2 branches, collapsed", true, "the tree is back");
    expect(&app, "label:feature/deep/a", false, "as the user left it");
    // A query opens every folder holding a match, and a press closes one
    // for it only.
    app.type_text("id:filter-branches", "feature/")?;
    app.wait_for_within("label:deep, 2 branches, expanded", WAIT)?;
    expect(&app, "label:feature/deep/b", true, "a match in a folder the user had closed");
    expect(&app, "label:feature/search", true, "the pinned branch matches");
    app.press("label:deep, 2 branches, expanded")?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;
    expect(&app, "label:feature/deep/b", false, "closed for the query");
    // A changed query opens it again; the two refs left share one chain.
    app.type_text("id:filter-branches", "d")?;
    app.wait_for_within("label:feature/deep, 2 branches, expanded", WAIT)?;
    app.clear("id:filter-branches")?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;
    expect(&app, "label:feature, 3 branches, expanded", true, "the user's own state");

    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn a_repository_keeps_its_folders_while_another_is_shown() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("session");
    let dir = repo(&base, "tree");
    let other = base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "--quiet", "-b", "main"]);
    git(&other, &["config", "user.name", "Test"]);
    git(&other, &["config", "user.email", "test@example.com"]);
    git(&other, &["commit", "--quiet", "--allow-empty", "-m", "First of other"]);
    let mut app = start(&[&dir, &other], "{}", false)?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;
    app.press("label:deep, 2 branches, collapsed")?;
    app.wait_for_within("label:feature/deep/a", WAIT)?;
    app.press("label:a/b/c, 2 branches, collapsed")?;
    app.wait_for_within("label:a/b/c/d", WAIT)?;

    app.press("role:tab[other]")?;
    app.wait_for_within("text:First of other", WAIT)?;
    expect(&app, "label:deep, 2 branches, expanded", false, "the other repository has its own sidebar");
    app.press("role:tab[tree]")?;
    app.wait_for_within("label:deep, 2 branches, expanded", WAIT)?;
    expect(&app, "label:feature/deep/a", true, "the folder is as it was left");
    expect(&app, "label:a/b/c, 2 branches, expanded", true, "so is the other");
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// A hex colour of `theme.json`'s light palette, as the harness reads it
/// back (0xRRGGBBAA).
fn light(key: &str) -> u32 {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/theme.json")).unwrap();
    let theme: serde_json::Value = serde_json::from_str(&text).unwrap();
    let hex = theme["cssVars"]["light"][key].as_str().unwrap_or_else(|| panic!("no {key}"));
    (u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap() << 8) | 0xff
}

fn background(app: &Headless, selector: &str) -> Option<u32> {
    app.screen().view_style(selector).ok().flatten().and_then(|s| s.background_color)
}

#[test]
fn a_selected_row_is_filled_and_inked_in_the_accent_and_a_folder_never() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("accent");
    let dir = repo(&base, "tree");
    let mut app = start(&[&dir], r#"{"appearance":"light"}"#, true)?;
    app.wait_for_within("label:feature, 3 branches, expanded", WAIT)?;
    app.run_for(Duration::from_millis(500))?;
    // Pink, picked in Settings as the accent test does.
    app.press_key("mod+,")?;
    app.wait_for_within("label:Close settings", WAIT)?;
    app.press("role:tab[Repositories]")?;
    app.wait_for_within("role:radiogroup[Accent of tree]", WAIT)?;
    app.wait_for_within("role:radiogroup[Accent of tree] >> role:radio[Pink]", WAIT)?;
    app.run_for(Duration::from_millis(600))?;
    app.press("role:radiogroup[Accent of tree] >> role:radio[Pink]")?;
    app.run_for(Duration::from_millis(400))?;
    app.press_key("escape")?;
    app.wait_for_gone("label:Close settings", WAIT)?;
    app.run_for(Duration::from_millis(400))?;

    let fill = light("accent-pink-wash-selected");
    let ink = light("accent-pink-ink");
    let base_colour = light("accent-pink");
    let dot = "label:feature/search >> id:sidebar-dot";

    // A branch pressed is selected: the hue's fill, not the grey of a press.
    app.press("label:main")?;
    app.run_for(Duration::from_millis(400))?;
    assert_eq!(background(&app, "label:main"), Some(fill), "the selected row is filled in the accent");
    // Every row on that commit is selected: develop is on it, feature/search is not.
    assert_eq!(background(&app, "label:develop"), Some(fill), "another ref on the commit shows selected too");
    assert_ne!(background(&app, "label:feature/search"), Some(fill), "a ref on another commit does not");
    // The pinned branch's dot is the accent at rest, and the ink while its
    // commit is selected.
    assert_eq!(background(&app, dot), Some(base_colour), "the current dot, at rest");
    app.press("label:feature/search")?;
    app.run_for(Duration::from_millis(400))?;
    assert_eq!(background(&app, "label:feature/search"), Some(fill), "the pinned row, selected");
    assert_eq!(background(&app, dot), Some(ink), "its dot takes the ink while it is selected");
    assert_ne!(background(&app, "label:main"), Some(fill), "the first is not selected now");
    // A folder is never filled, however many of its refs are selected.
    assert_ne!(background(&app, "label:feature, 3 branches, expanded"), Some(fill));

    // A double-click on a folder leaves it open (the second press is
    // ignored; the clock stands still between the two).
    app.press("label:a/b/c, 2 branches, collapsed")?;
    app.press("label:a/b/c, 2 branches, expanded")?;
    app.run_for(Duration::from_millis(400))?;
    expect(&app, "label:a/b/c, 2 branches, expanded", true, "a double-click leaves the folder open");
    // A folder has no menu.
    app.right_click("label:a/b/c, 2 branches, expanded")?;
    app.run_for(Duration::from_millis(300))?;
    assert!(app.menu().is_none(), "no menu on a folder");
    // A leaf has its menu as before.
    app.right_click("label:a/b/c/d")?;
    for _ in 0..40 {
        if app.menu().is_some() {
            break;
        }
        app.run_for(Duration::from_millis(50))?;
    }
    assert!(app.menu().is_some(), "a branch has its menu");
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

#[test]
fn a_keystroke_in_filter_worktrees_keeps_a_folder_closed_under_the_branches_query() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("crosstalk");
    let dir = repo(&base, "tree");
    let mut app = start(&[&dir], "{}", false)?;
    app.wait_for_within("label:feature, 3 branches, expanded", WAIT)?;
    // Under the branches' query every folder is open; a press closes
    // `deep` for that query.
    app.type_text("id:filter-branches", "feature/")?;
    app.wait_for_within("label:deep, 2 branches, expanded", WAIT)?;
    app.press("label:deep, 2 branches, expanded")?;
    app.wait_for_within("label:deep, 2 branches, collapsed", WAIT)?;
    // A query in the other field, and its folder closed for it.
    app.press("role:tab[/^Worktrees/]")?;
    app.wait_for_within("label:wt, 2 worktrees, collapsed", WAIT)?;
    app.type_text("id:filter-worktrees", "w")?;
    app.wait_for_within("label:wt, 2 worktrees, expanded", WAIT)?;
    app.press("label:wt, 2 worktrees, expanded")?;
    app.wait_for_within("label:wt, 2 worktrees, collapsed", WAIT)?;
    // The branches' query has not changed: `deep` stays closed.
    app.press("role:tab[/^Branches/]")?;
    app.wait_for_within("label:feature/search", WAIT)?;
    app.wait(Duration::from_millis(300))?;
    expect(&app, "label:deep, 2 branches, collapsed", true, "Filter worktrees leaves the branches' closes alone");
    expect(&app, "label:feature/deep/a", false, "still closed");
    // And the reverse: a keystroke in Filter branches leaves `wt` closed.
    app.type_text("id:filter-branches", "s")?;
    app.wait(Duration::from_millis(300))?;
    app.press("role:tab[/^Worktrees/]")?;
    app.wait(Duration::from_millis(300))?;
    expect(&app, "label:wt, 2 worktrees, collapsed", true, "Filter branches leaves the worktrees' closes alone");
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}

/// The views under the list `selector`, and its leaf rows (labels matching
/// `leaf`).
fn views_under(app: &Headless, selector: &str) -> Result<usize, String> {
    let top = app.screen().id(selector)?;
    let nodes = app.screen().layout_nodes();
    let parent: std::collections::HashMap<_, _> = nodes.iter().map(|n| (n.id, n.parent)).collect();
    Ok(nodes
        .iter()
        .filter(|n| {
            let mut at = n.parent;
            loop {
                if at == top {
                    return true;
                }
                match parent.get(&at) {
                    Some(&p) if p != at => at = p,
                    _ => return false,
                }
            }
        })
        .count())
}

#[test]
fn a_leaf_row_of_a_tree_is_a_few_views() -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = base("views");
    let dir = base.join("tags");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "First"]);
    let refs = (0..400).map(|i| format!("create refs/tags/t{i:03} HEAD")).collect::<Vec<_>>().join("\n") + "\n";
    let mut child = Command::new("git").arg("-C").arg(&dir).args(["update-ref", "--stdin"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), refs.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    let mut app = start(&[&dir], "{}", false)?;
    app.wait_for_within("label:Tags (400)", WAIT)?;
    app.press("label:Tags (400)")?;
    app.wait_for_within("label:t000, tag", WAIT)?;
    app.wait(Duration::from_millis(300))?;
    let leaves = app.screen().count("label:/^t\\d{3}, tag$/")?;
    let views = views_under(&app, "role:tree[Tags]")?;
    let per = views as f32 / leaves as f32;
    eprintln!("TAGS: {views} views for {leaves} leaf rows ({per:.2} a row)");
    assert!(leaves > 0, "rows are made");
    // 0.1.48's flat tag row: the list's cell, the menu's wrapper, the row,
    // its glyph, its name and its dot (6). 0.1.51 made 9: a view of the
    // cell's own, and the name split in a view of two texts.
    assert!(per <= 6.5, "a leaf row is about 0.1.48's views: {per:.2}");
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
