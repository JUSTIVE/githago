//! Debug builds only: `GITHAGO_SCENE` opens the window in a given state,
//! so a screenshot (`scripts/shot.sh`) can show it without clicking.
//!
//! | value | shows |
//! |---|---|
//! | `history` (or unset) | the history and the work in progress |
//! | `history-branch`, `history-author` | the history with Graph colors set to Branch or Author for the run (docs/design/graph-colors.md) |
//! | `history-authors-picked`, `history-authors-menu` | the two authors with most commits in the loaded history highlighted, the other rows faded; `-menu` with the AUTHOR header's list open (docs/design/author-highlight.md) |
//! | `history-solo`, `history-solo-search` | the first local branch that is not HEAD's soloed: its commits alone, `Solo: <branch>` over the history; `-search` with `fix` searched in it (docs/design/branch-solo.md) |
//! | `history-tag-held` | the newest tagged commit's row in view, its tag chip held as if its tag menu were open (docs/design/tag-menu.md); the row is not selected |
//! | `history-col-hot` | the history with the graph column's edge lit, as when the pointer rests on it in the body: its header grip in the accent |
//! | `commit` | the newest commit selected, its details on the right |
//! | `diff` | the first changed file's diff, or else the newest commit's |
//! | `split` | the same diff, side by side |
//! | `file-diff` | the newest commit selected and its first changed file's diff open (one file) |
//! | `file-diff-history` | `file-diff`, then History pressed: the file view on the same diff, FILE HISTORY loaded |
//! | `file-diff-deep` | `file-diff` on the newest commit's file with the most folders (shoot at 900x700 and 1100x800: the header's folder is cut at its head, `…/`, or gone) |
//! | `file-full`, `file-plain` | `file-diff-history` with the file view's display forced to Full (the whole file, changes marked) or File (the file's text) for the run, nothing written (docs/design/file-display.md) |
//! | `file-plain-markdown` | a Markdown file (`GITHAGO_SCENE_FILE`, default README.md) in the file view's File display, from its newest commit, Rendered |
//! | `file-plain-deleted` | the newest commit that deletes a file, the file view on that file in File: "Deleted in this commit" |
//! | `perf-file-display` | `GITHAGO_SCENE_FILE` (default README.md) in File display, then Full 3 s later |
//! | `file-diff-history-wip` | the first tracked changed file's unstaged diff, then History pressed: the work in progress selected (shoot a repository with changes) |
//! | `worktree-wip` | the first other worktree's work in progress row of the history, centred, once the first status pass has found it (docs/design/worktree-wip.md) |
//! | `prompt` | the new-branch dialog |
//! | `prompt-error` | the new-branch dialog with a name git would refuse: its inline error |
//! | `error` | the error bar |
//! | `load-error` | the error bar, as a failed read of the repository leaves it |
//! | `loading` | a load in flight for good: the Refresh glyph turning |
//! | `first-load` | the first read held for good: the skeletons |
//! | `history-fanned` | the first commit with two or more refs selected, the list with the keyboard: its ref stack fanned out |
//! | `wip` | the work in progress selected (shoot a repository with changes) |
//! | `changes-tree` | `wip` with the changes listed as a folder tree |
//! | `empty-window` | no repository open |
//! | `empty-repo` | the history (shoot a fresh `git init`: "No commits yet") |
//! | `settings` | Settings open, auto-fetch every 15 minutes, signed in to GitHub |
//! | `settings-signed-out` | Settings on its GitHub page, gh answering "not signed in" |
//! | `settings-fetch-error` | Settings on its Git page, a failed background fetch recorded (the toolbar's note too, once closed) |
//! | `settings-empty` | Settings on its Repositories page, no repository open |
//! | `dock-counts` | HEAD on `main`, 2 ahead of its upstream and 3 behind: the dock's count badges |
//! | `entrance-30`, `entrance-60` | the first read's entrance held at 30 % or 60 % of its progress: the graph part drawn, nodes popping, text fading |
//! | `dock-running` | `dock-counts` with a Fetch in flight: Fetch on the accent tint, Pull and Push dimmed |
//! | `rail-collapsed` | the rail folded to its tabs' marks (docs/design/rail.md) |
//! | `open-recents` | Open repository's step: the shown repository and the folders beside it as recent ones |
//! | `rail-collapsed-recents` | `open-recents` beside the folded rail |
//! | `insights` | the Insights page, all time on the current branch (docs/design/insights.md) |
//! | `insights-all` | the Insights page, all time on all branches |
//! | `insights-tip`, `insights-lines-tip`, `insights-heat-tip` | the page with a bar's or a heatmap cell's tip showing; `insights-lines` has Lines chosen |
//! | `zoom-pill` | the zoom at 125 % and its percentage pill, held for good (docs/design/ui-zoom.md) |
//! | `accent-<key>` (`accent-blue` … `accent-graphite`) | the history with every repository's accent forced to that hue for the run, nothing written, and HEAD's branch selected (its sidebar row and its commit's row; docs/design/repo-accent-and-sidebar-width.md); with `GITHAGO_SCENE_SEARCH` the search is lit too, HEAD's commit staying selected (a selected non-match beside the matches) |
//! | `settings-shortcuts` | Settings on its Shortcuts page (docs/design/shortcuts.md) |
//! | `settings-shortcuts-changed` | the same with Command Palette on ⇧⌘P, Pull unbound, Fetch on ⌘J, and a keymap.json with entries left out |
//! | `settings-shortcuts-recording`, `-conflict`, `-blocked` | Fetch waiting for keys with ⇧⌘ held; Command Palette after ⇧⌘P (Pull's); Fetch after ⌘Q |
//! | `settings-shortcuts-search`, `-search-none` | the query `push`, and `zz` |
//! | `palette-changed` | the palette over the `-changed` keymap, with the query `pu`: Pull (no key) and Push |
//! | `settings-repos` | Settings on its Repositories page: each repository's accent row |
//! | `settings-repos-custom` | the same with the shown repository on a custom colour (`#e0592a`) and its custom colour popover open |
//! | `accent-custom-<rrggbb>` | the history with every repository's accent forced to that custom colour for the run, as `accent-<key>` |
//! | `search`, `search-next`, `search-far` | the search band with `GITHAGO_SCENE_SEARCH` (default `cache`) typed and its matches lit; `-next` / `-far` step to the next / previous match 2.5 s later (docs/design/search-highlight.md) |
//! | `sidebar-tree` | the history with LOCAL's first folder (`backup`) opened and the commit of that folder's first branch selected (docs/design/sidebar-tree-and-accent-selection.md); `sidebar-tree-<accent key>` forces the accent as `accent-<key>` does |
//! | `branch-lead`, `branch-lead-remote`, `branch-lead-cleared` | the sidebar's chosen branch leads lane 0 (docs/design/branch-lead-lane.md): `sidebar-tree`'s first `backup/` branch, via `Store::select_branch`; the first REMOTE branch off HEAD's line (REMOTE open); `branch-lead` then Escape |
//! | `sidebar-tree-remote`, `sidebar-tree-filter`, `sidebar-tree-narrow` | `sidebar-tree` with LOCAL folded and REMOTE open; with the query `PJM-34` in the filter; at the 180 pt minimum width |
//! | `sidebar-hot` | the history with the sidebar's resize edge held as hot: its pill lit |
//! | `sidebar-narrow`, `sidebar-wide` | the history with the sidebar's width held at 180 or at 400 for the run, HEAD's branch selected |
//! | `sidebar-worktrees`, `sidebar-stashes`, `sidebar-github` | the history with that sidebar tab chosen once the repository has been read, HEAD's branch selected (docs/design/sidebar-tabs.md) |
//! | `sidebar-github-pulls` | `sidebar-github` with five made-up pull requests in place of GitHub's: open and draft, their checks passed, failed, running and none, one selected (docs/design/sidebar-tabs.md, addendum 0.1.49) |
//! | `flight-file` | `commit` (or `GITHAGO_SCENE_COMMIT`'s), then the first CHANGED FILES row wholly on show focused (which mounts its twin) and, once the twin rests, its diff opened (T4: its file name flies from the row to the diff's header; docs/design/shared-element-transitions.md) |
//! | `flight-history` | `file-diff`, then History (T7: the header's leading group flies right), then Back after 1 s (T8) |
//! | `flight-slow` | `file-diff`, then History once the diff's leading group has settled (1.5 s plus the flight's length: with `GITHAGO_FLIGHT_MS=60000` about 62 s), so it flies (T7). Shoot it with `GITHAGO_FLIGHT_MS=60000` from a window-server capture taken after that: the move is held for a minute, so the capture is mid-flight |
//! | `flight-storm` | `file-diff`, then History and Back alternated every 120 ms for 3 s and a zoom step at 2 s; the probe says what was raised when it ends |
//! | `flight-scroll` | `commit`, then from 3.5 s the details pane scrolled down 28 pt every 16 ms for 3 s, then up for 3 s, with the first row on show focused at 3 s: CHANGED FILES scrolls holding one twin, the focused row's (run with `NSH_FPS=hidden`) |
//! | `perf-scroll` | the history scrolled down 40 pt every 16 ms for 3 s, from 1.5 s after the load, then up for 3 s (docs/design/perf-pass.md; run with `NSH_FPS=hidden`); `GITHAGO_SCENE_PICK=n` highlights the n authors with most commits first |
//! | `perf-sidebar` | REMOTE opened, then TAGS, TAGS scrolled to its end, then the filter set to `f`, `fe`, `fea`, `feat` and empty, 300 ms apart (same) |
//! | `commit-markdown` | the second commit's details (a repository whose second commit's message is Markdown; docs/design/markdown-rendering.md) |
//! | `commit-scrolled` | `commit-markdown`'s commit with its details scrolled about 900 pt after 2.5 s: the head and its rule at the top, CHANGED FILES stuck under it (docs/design/sticky-commit-head.md) |
//! | `file-markdown`, `file-markdown-source` | `GITHAGO_SCENE_FILE` (default README.md) in the file view's Blame, rendered or as its blame |
//! | `perf-markdown` | `file-markdown`, then the time to its first layout logged and the document scrolled as `perf-scroll` does (same) |
//! | `insights-loading` | the Insights page with its first read held for good: the skeleton |

use std::time::Duration;

use nsh_core::prelude::*;

use crate::git::DiffSource;
use crate::store::{Prompt, PromptField, Store};

/// The progress the history's entrance is held at (`entrance-30`,
/// `entrance-60`), for a shot of it mid-way.
pub fn entrance_at() -> Option<f32> {
    match std::env::var("GITHAGO_SCENE").as_deref() {
        Ok("entrance-30") => Some(0.3),
        Ok("entrance-60") => Some(0.6),
        _ => None,
    }
}

/// What the palette opens with: the `palette-changed` scene types `pu`, so
/// Pull (no key now) and Push are in view, not scrolled out of sight.
pub fn palette_query() -> String {
    match std::env::var("GITHAGO_SCENE").as_deref() {
        Ok("palette-changed") => "pu".to_owned(),
        _ => String::new(),
    }
}

/// Whether the graph column's edge is held as hot (`history-col-hot`), for a
/// shot of its header grip lit.
pub fn col_hot() -> bool {
    std::env::var("GITHAGO_SCENE").as_deref() == Ok("history-col-hot")
}

/// The accent `accent-<key>` forces on every repository for the run
/// (`accent-custom-rrggbb`: that custom colour).
pub fn forced_accent() -> Option<crate::ui::theme::Accent> {
    let scene = std::env::var("GITHAGO_SCENE").ok()?;
    if let Some(key) = scene.strip_prefix("sidebar-tree-") {
        return crate::ui::theme::Accent::ALL.into_iter().find(|a| a.key() == key);
    }
    let key = scene.strip_prefix("accent-")?;
    if let Some(hex) = key.strip_prefix("custom-") {
        return crate::ui::theme::Accent::parse(&format!("#{hex}"));
    }
    crate::ui::theme::Accent::ALL.into_iter().find(|a| a.key() == key)
}

/// The colour `settings-repos-custom` gives the shown repository.
pub const SCENE_CUSTOM: [u8; 3] = [0xe0, 0x59, 0x2a];

/// Whether the scene opens a custom colour popover
/// (`settings-repos-custom`).
pub fn custom_popover() -> bool {
    std::env::var("GITHAGO_SCENE").as_deref() == Ok("settings-repos-custom")
}

/// Whether the repository called `name` is the shown one, whose custom
/// colour popover `settings-repos-custom` opens.
pub fn opens_custom(name: &str) -> bool {
    custom_popover()
        && crate::workspace::workspace().current().is_some_and(|r| r.store.dir.with(|d| crate::workspace::repo_name(d) == name))
}

/// Whether the history opens its AUTHOR header's list
/// (`history-authors-menu`), for a shot of it.
pub fn opens_author_picker() -> bool {
    std::env::var("GITHAGO_SCENE").as_deref() == Ok("history-authors-menu")
}

/// Whether the sidebar's resize edge is held as hot (`sidebar-hot`), for a
/// shot of its pill lit.
pub fn sidebar_hot() -> bool {
    std::env::var("GITHAGO_SCENE").as_deref() == Ok("sidebar-hot")
}

/// Whether the zoom's percentage pill stays for good (`zoom-pill`), for a
/// shot of it.
pub fn holds_zoom_pill() -> bool {
    std::env::var("GITHAGO_SCENE").as_deref() == Ok("zoom-pill")
}

/// Before the workspace is made: whether to start with no tabs
/// (`empty-window`). `first-load` holds the first read for good.
pub fn prepare() -> bool {
    match std::env::var("GITHAGO_SCENE").as_deref() {
        Ok("empty-window" | "settings-empty") => true,
        Ok("first-load") => {
            // Never released: the read waits after reading, the panes stay
            // as before any read.
            std::mem::forget(crate::store::load_hold::hold_next());
            false
        }
        _ => false,
    }
}

/// The Settings scenes, at the root: Settings opened once the window is up,
/// and the gh answer and the fetch note faked for the shot.
pub fn apply_root() {
    let Ok(scene) = std::env::var("GITHAGO_SCENE") else { return };
    if scene.starts_with("rail-collapsed") || scene == "open-recents" {
        rail_scene(&scene);
        return;
    }
    if let Some(width) = match scene.as_str() {
        "sidebar-narrow" | "sidebar-tree-narrow" => Some(crate::settings::sidebar::MIN),
        "sidebar-wide" => Some(crate::settings::sidebar::MAX),
        _ => None,
    } {
        crate::prefs::prefs().update(move |s| s.sidebar_width = width);
        return;
    }
    if let Some(by) = scene.strip_prefix("history-") {
        let by = match by {
            "branch" => crate::settings::GraphColors::Branch,
            "author" => crate::settings::GraphColors::Author,
            _ => return,
        };
        crate::prefs::prefs().update(move |s| s.graph_colors = by);
        return;
    }
    if scene == "zoom-pill" {
        let prefs = crate::prefs::prefs();
        set_timeout(Duration::from_millis(1500), move || prefs.zoom_to(1.25));
        return;
    }
    if scene == "palette-changed" {
        let prefs = crate::prefs::prefs();
        changed_keymap(prefs);
        set_timeout(Duration::from_secs(2), super::palette::toggle);
        return;
    }
    if !scene.starts_with("settings") {
        return;
    }
    let prefs = crate::prefs::prefs();
    if scene == "settings-shortcuts-changed" {
        changed_keymap(prefs);
    }
    let ws = crate::workspace::workspace();
    if scene == "settings" {
        prefs.update(|s| s.auto_fetch_minutes = Some(15));
    }
    if scene == "settings-repos-custom"
        && let Some(repo) = ws.current()
    {
        let dir = repo.store.dir.with(|d| d.clone());
        prefs.set_repo_accent(&dir, Some(crate::ui::theme::Accent::Custom(SCENE_CUSTOM)));
    }
    // The page the scene is about.
    prefs.show_page(match scene.as_str() {
        "settings-signed-out" => crate::settings::Page::GitHub,
        "settings-fetch-error" => crate::settings::Page::Git,
        "settings-empty" | "settings-repos" | "settings-repos-custom" => crate::settings::Page::Repositories,
        s if s.starts_with("settings-shortcuts") => crate::settings::Page::Shortcuts,
        _ => crate::settings::Page::Appearance,
    });
    set_timeout(Duration::from_millis(1500), move || prefs.open());
    // After the real `gh auth status` has answered.
    set_timeout(Duration::from_millis(3500), move || match scene.as_str() {
        "settings" => prefs.sign_in.set(crate::store::Load::Ready(crate::github::SignIn::Accounts(vec![crate::github::Account {
            host: "github.com".into(),
            login: "octocat".into(),
            valid: true,
        }]))),
        "settings-signed-out" => prefs.sign_in.set(crate::store::Load::Ready(crate::github::SignIn::SignedOut)),
        "settings-fetch-error" => {
            prefs.update(|s| s.auto_fetch_minutes = Some(5));
            if let Some(repo) = ws.current() {
                repo.store
                    .remote()
                    .fetch_note
                    .set(Some("fatal: unable to access 'https://example.com/r.git/': Could not resolve host".into()));
            }
        }
        _ => {}
    });
}

/// The rail's scenes: folded, and Open repository's step listing the
/// shown repository (open) and the folders beside it (to reopen).
fn rail_scene(scene: &str) {
    let prefs = crate::prefs::prefs();
    let ws = crate::workspace::workspace();
    if scene.starts_with("rail-collapsed") {
        prefs.update(|s| s.rail_collapsed = true);
    }
    if !scene.ends_with("recents") {
        return;
    }
    set_timeout(Duration::from_millis(1500), move || {
        let Some(repo) = ws.current() else { return };
        let dir = repo.store.dir.with(|d| d.clone());
        let mut beside: Vec<std::path::PathBuf> = dir
            .parent()
            .and_then(|p| std::fs::read_dir(p).ok())
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir() && *p != dir && p.join(".git").exists())
            .collect();
        beside.sort();
        beside.truncate(5);
        let mut recents = vec![crate::workspace::Recent { dir, tab: Some(repo.id) }];
        recents.extend(beside.into_iter().map(|dir| crate::workspace::Recent { dir, tab: None }));
        ws.recents.set(Some(recents));
    });
}

/// Scrolls to the first worktree row once a status pass has found one,
/// asking again each second for up to `tries` more.
fn reveal_worktree_wip(store: Store, tries: u32) {
    let id = store.with_listed_untracked(|c| c.iter().find(|c| c.worktree.is_some()).map(|c| c.id.clone()));
    match id {
        Some(id) => store.focus().reveal.set(Some(id)),
        None if tries > 0 => drop(set_timeout(Duration::from_secs(1), move || reveal_worktree_wip(store, tries - 1))),
        None => {}
    }
}

/// The commit the `history-tag-held` scene shows, its tags held
/// ([`crate::ui::controls::hold_tag_chip_for_scene`]).
fn held_tag_commit(store: Store) -> Option<String> {
    let dir = store.dir.with(|d| d.clone());
    let out = crate::git::git(&dir, &["log", "--branches", "--tags", "HEAD", "--format=%H%x09%D"]).ok()?;
    let rows: Vec<(String, Vec<String>, usize)> = out
        .lines()
        .filter_map(|l| {
            let (id, refs) = l.split_once('\t')?;
            let refs: Vec<&str> = refs.split(", ").filter(|r| !r.is_empty()).collect();
            let tags = refs.iter().filter_map(|r| r.strip_prefix("tag: ").map(str::to_owned)).collect::<Vec<_>>();
            (!tags.is_empty()).then(|| (id.to_owned(), tags, refs.len()))
        })
        .collect();
    let (id, tags, _) = rows.iter().find(|r| r.1.len() == 1 && r.2 == 1).or_else(|| rows.first())?;
    for tag in tags {
        crate::ui::controls::hold_tag_chip_for_scene(tag);
    }
    Some(id.clone())
}

/// The `sidebar-github-pulls` scene's pull requests: open and draft, their
/// checks passed, failed, running and none, the third selected.
fn fake_pulls(store: Store) {
    use crate::github::{Author, CheckState, Hub, PullRequest};
    let pr = |number: u64, title: &str, branch: &str, draft: bool, login: &str| PullRequest {
        number,
        title: title.into(),
        url: format!("https://github.com/octo/demo/pull/{number}"),
        head_ref_name: branch.into(),
        is_draft: draft,
        author: Author { login: login.into() },
        state: "OPEN".into(),
    };
    let pulls = vec![
        pr(41, "Cache the parsed config", "config-cache", false, "ann"),
        pr(40, "Retry a failed fetch", "retry-fetch", false, "bo"),
        pr(38, "Rewrite the introduction", "docs-intro", true, "ann"),
        pr(37, "Speed up the graph's layout", "graph-speed", false, "cy"),
        pr(35, "Try a new sidebar layout", "spike/sidebar", true, "dee"),
    ];
    let checks = [(41, CheckState::Success), (40, CheckState::Failure), (38, CheckState::Pending), (37, CheckState::Pending)];
    store.hub.set(crate::store::Load::Ready(Hub { pulls, issues: Vec::new(), unavailable: None }));
    store.hubbing().pull_checks.set(checks.into_iter().collect());
    store.hubbing().pull.set(Some(37));
}

pub fn apply(store: Store) {
    let Ok(scene) = std::env::var("GITHAGO_SCENE") else { return };
    let prefs = use_context::<crate::prefs::Prefs>();
    // `history-tag-held`: the chips are held before their rows are made (a
    // chip holds when it is made): the newest commit with a tag alone on it,
    // else the newest tagged commit, every tag chip of it.
    let held_tag_commit = (scene == "history-tag-held").then(|| held_tag_commit(store)).flatten();
    // Once the repository has been read.
    set_timeout(Duration::from_millis(1500), move || match scene.as_str() {
        s if s.starts_with("accent-") || s == "sidebar-narrow" || s == "sidebar-wide" => {
            // HEAD's branch: its row of the sidebar and its commit's row of
            // the history are selected.
            let target = store.snapshot.with_untracked(|s| {
                let head = s.head.as_deref()?;
                s.local.iter().find(|r| r.name == head).map(|r| r.target.clone())
            });
            if let Some(target) = target {
                store.select_and_reveal(&target);
                // With `GITHAGO_SCENE_SEARCH`, the search is lit too and
                // HEAD's commit is selected again once it has settled: a
                // selected non-match beside the matches.
                if let Ok(text) = std::env::var("GITHAGO_SCENE_SEARCH") {
                    store.search_for(text);
                    set_timeout(Duration::from_millis(1500), move || store.select_and_reveal(&target));
                }
            }
        }
        // The sidebar's chosen branch leads the graph's lane 0
        // (docs/design/branch-lead-lane.md): `sidebar-tree`'s branch through
        // the press's own path; `-remote`: the first remote branch whose tip
        // is not on HEAD's first-parent line; `-cleared`: then Escape.
        scene if scene.starts_with("branch-lead") => {
            use crate::store::Pin;
            store.set_folder(crate::ref_tree::RefTree::Local, "backup/", true);
            let pick = store.snapshot.with_untracked(|snap| {
                if scene == "branch-lead-remote" {
                    let mut line = std::collections::HashSet::new();
                    let by_id: std::collections::HashMap<&str, &crate::git::Commit> = snap.commits.iter().map(|c| (c.id.as_str(), c)).collect();
                    let mut at = snap.head_id.as_deref();
                    while let Some(c) = at.and_then(|id| by_id.get(id)) {
                        line.insert(c.id.as_str());
                        at = c.parents.first().map(String::as_str);
                    }
                    let mut remote: Vec<&crate::git::Ref> =
                        snap.remote.iter().filter(|r| by_id.contains_key(r.target.as_str()) && !line.contains(r.target.as_str())).collect();
                    remote.sort_by_key(|r| r.name.to_lowercase());
                    return remote.first().map(|r| (Pin::Remote(r.name.clone()), r.target.clone()));
                }
                let mut under: Vec<&crate::git::Ref> = snap.local.iter().filter(|r| r.name.starts_with("backup/")).collect();
                under.sort_by_key(|r| r.name.to_lowercase());
                under.first().map(|r| (Pin::Local(r.name.clone()), r.target.clone()))
            });
            if let Some((pin, target)) = pick {
                store.select_branch(Some(pin), &target);
                if scene == "branch-lead-cleared" {
                    set_timeout(Duration::from_millis(1500), move || store.step_back(|| {}, || {}));
                }
            }
        }
        s if s.starts_with("sidebar-tree") => {
            // LOCAL's first folder open, and the commit of its first branch
            // selected; the query of `-filter`.
            let first = store.snapshot.with_untracked(|s| {
                let mut under: Vec<&crate::git::Ref> = s.local.iter().filter(|r| r.name.starts_with("backup/")).collect();
                under.sort_by_key(|r| r.name.to_lowercase());
                under.first().map(|r| r.target.clone())
            });
            store.set_folder(crate::ref_tree::RefTree::Local, "backup/", true);
            if let Some(target) = first {
                store.select_and_reveal(&target);
            }
            if s == "sidebar-tree-filter" {
                store.filter.set("PJM-34".into());
            }
        }
        "sidebar-worktrees" => store.sidebar().tab.set(crate::store::SidebarTab::Worktrees),
        "sidebar-stashes" => store.sidebar().tab.set(crate::store::SidebarTab::Stashes),
        "sidebar-github" => store.sidebar().tab.set(crate::store::SidebarTab::GitHub),
        "sidebar-github-pulls" => {
            store.sidebar().tab.set(crate::store::SidebarTab::GitHub);
            fake_pulls(store);
            // Again once a real read of GitHub has surely landed.
            set_timeout(Duration::from_millis(2500), move || fake_pulls(store));
        }
        "commit" | "flight-scroll" => store.select_row(Some(0)),
        // A branch soloed (docs/design/branch-solo.md): the first local
        // branch that is not HEAD's, else HEAD's; `-search` with `fix`
        // searched in it.
        "history-solo" | "history-solo-search" => {
            let name =
                store.snapshot.with_untracked(|s| s.local.iter().find(|r| !r.is_head).or_else(|| s.local.first()).map(|r| r.name.clone()));
            if let Some(name) = name {
                store.solo(crate::find::Solo::local(name));
            }
            if scene == "history-solo-search" {
                set_timeout(Duration::from_millis(1500), move || store.search_for("fix".to_owned()));
            }
        }
        // The search band with `GITHAGO_SCENE_SEARCH` (default `cache`)
        // typed, the matches lit; `-next` steps to the next match 2.5 s
        // later, `-far` to the previous one (a wrap to the last match, in
        // history not yet loaded on a large repository).
        s if s.starts_with("search") => {
            store.search_for(std::env::var("GITHAGO_SCENE_SEARCH").unwrap_or_else(|_| "cache".to_owned()));
            let dir = match s {
                "search-next" => 1,
                "search-far" => -1,
                _ => 0,
            };
            if dir != 0 {
                set_timeout(Duration::from_millis(2500), move || store.step_match(dir, false));
            }
        }
        // The two authors with most commits highlighted (and their list
        // opened by the history, `opens_author_picker`); `perf-scroll`
        // highlights `GITHAGO_SCENE_PICK` of them (none by default).
        "history-authors-picked" | "history-authors-menu" | "perf-scroll" => {
            let n =
                if scene == "perf-scroll" { std::env::var("GITHAGO_SCENE_PICK").ok().and_then(|n| n.parse().ok()).unwrap_or(0) } else { 2 };
            for a in untracked(|| store.history_authors()).into_iter().take(n) {
                store.toggle_author(&a.email);
            }
        }
        "flight-file" => flight_file(store, 600),
        // The second commit's details: a repository whose second commit's
        // message is Markdown (docs/design/markdown-rendering.md).
        "commit-markdown" | "commit-scrolled" => store.select_row(Some(1)),
        // A Markdown file's Blame, rendered or as its source:
        // `GITHAGO_SCENE_FILE` (default README.md).
        "file-markdown" | "file-markdown-source" | "perf-markdown" => {
            if let Some(prefs) = prefs {
                prefs.update(|s| s.markdown_source = scene == "file-markdown-source");
            }
            let path = std::env::var("GITHAGO_SCENE_FILE").unwrap_or_else(|_| "README.md".to_owned());
            *MARKDOWN_OPENED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::time::Instant::now());
            store.open_file(path, crate::store::Lens::Blame);
        }
        "diff" | "split" => {
            if scene == "split"
                && let Some(prefs) = prefs
            {
                prefs.update(|s| s.diff.layout = crate::diff_options::Layout::Split);
            }
            let file = store
                .snapshot
                .with_untracked(|s| s.unstaged.first().map(|f| (f.clone(), false)).or_else(|| s.staged.first().map(|f| (f.clone(), true))));
            match file {
                Some((f, staged)) => store.open_diff(DiffSource::of_file(&f, staged)),
                None => {
                    if let Some(c) = store.commit_at(0) {
                        store.select(Some(c.id.clone()));
                        store.open_diff(DiffSource::Commit { id: c.id, parent: c.parents.first().cloned(), path: None });
                    }
                }
            }
        }
        "file-diff-history-wip" => {
            // The first tracked file changed in the work tree: its unstaged
            // diff, then History pressed.
            let file = store.snapshot.with_untracked(|s| s.unstaged.iter().find(|f| f.change != crate::git::Change::Untracked).cloned());
            let Some(f) = file else { return };
            store.open_diff(DiffSource::Unstaged(f.path.clone()));
            set_timeout(Duration::from_millis(1500), move || store.open_file(f.path, crate::store::Lens::History));
        }
        // The file view in File, a Markdown file Rendered, or a file the
        // newest deleting commit removed (docs/design/file-display.md).
        "file-plain-markdown" | "file-plain-deleted" | "perf-file-display" => {
            let deleted = if scene == "file-plain-deleted" {
                let out = std::process::Command::new("git")
                    .arg("-C")
                    .arg(store.dir.with(|d| d.clone()))
                    .args(["log", "--diff-filter=D", "--name-only", "--format=", "-1"])
                    .output();
                out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find(|l| !l.is_empty()).map(str::to_owned))
            } else {
                None
            };
            if let Some(prefs) = prefs {
                prefs.update(|s| {
                    s.markdown_source = false;
                    s.file_display = crate::settings::FileDisplay::File;
                });
            }
            let path = deleted.unwrap_or_else(|| std::env::var("GITHAGO_SCENE_FILE").unwrap_or_else(|_| "README.md".to_owned()));
            *MARKDOWN_OPENED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::time::Instant::now());
            store.open_file(path, crate::store::Lens::History);
            if scene == "perf-file-display" {
                set_timeout(Duration::from_secs(3), move || store.set_file_display(crate::settings::FileDisplay::Full));
            }
        }
        "file-diff" | "file-diff-history" | "file-full" | "file-plain" | "file-diff-deep" | "flight-history" | "flight-slow"
        | "flight-storm" => {
            if let Some(prefs) = prefs {
                prefs.update(|s| {
                    s.file_display = match scene.as_str() {
                        "file-full" => crate::settings::FileDisplay::Full,
                        "file-plain" => crate::settings::FileDisplay::File,
                        _ => crate::settings::FileDisplay::Diff,
                    };
                });
            }
            let Some(c) = store.commit_at(0) else { return };
            store.select(Some(c.id.clone()));
            // Once the commit's files are read.
            set_timeout(Duration::from_millis(1500), move || {
                // `file-diff-deep`: the file with the most folders above it.
                let file = store.detail.with_untracked(|d| match d {
                    crate::store::Load::Ready(d) if scene == "file-diff-deep" => {
                        d.files.iter().max_by_key(|f| f.path.matches('/').count()).map(|f| f.path.clone())
                    }
                    crate::store::Load::Ready(d) => d.files.first().map(|f| f.path.clone()),
                    _ => None,
                });
                let Some(path) = file else { return };
                store.open_diff(DiffSource::Commit { id: c.id.clone(), parent: c.parents.first().cloned(), path: Some(path.clone()) });
                if matches!(scene.as_str(), "file-diff-history" | "file-full" | "file-plain") {
                    set_timeout(Duration::from_millis(1500), move || store.open_file(path, crate::store::Lens::History));
                } else if scene == "flight-slow" {
                    // The diff's leading group is a source only once it has
                    // settled (`flight::life`: the flight's length and a
                    // moment), which `GITHAGO_FLIGHT_MS` makes long too.
                    let settle = 1500 + crate::ui::theme::motion::flight_ms() as u64 + 60;
                    set_timeout(Duration::from_millis(settle), move || {
                        crate::flight_probe::note("event history");
                        store.open_file(path, crate::store::Lens::History);
                    });
                } else if scene == "flight-history" {
                    set_timeout(Duration::from_millis(1500), move || {
                        crate::flight_probe::note("event history");
                        crate::flight_probe::watch("history", 400.0, 16.7);
                        store.open_file(path, crate::store::Lens::History);
                        set_timeout(Duration::from_secs(1), move || {
                            crate::flight_probe::note("event back");
                            crate::flight_probe::watch("back", 400.0, 16.7);
                            store.close_file();
                        });
                    });
                } else if scene == "flight-storm" {
                    set_timeout(Duration::from_millis(1500), move || storm(store, path, prefs));
                }
            });
        }
        "prompt" | "prompt-error" => store.ask(Prompt {
            title: "New branch at HEAD".to_owned(),
            confirm: "Create branch",
            fields: vec![PromptField::line("Branch name", if scene == "prompt" { "feature/example" } else { "-d my branch" })],
            on_confirm: std::rc::Rc::new(|_| {}),
            note: None,
            check: Some(std::rc::Rc::new(|name: &str| crate::git::RefName::Branch.check(name).err())),
        }),
        "error" => store.error.set(Some("fatal: an example error from git, to see the bar.".into())),
        "load-error" => store
            .load_error
            .set(Some("fatal: Unable to create '.git/index.lock': File exists. An example error reading the repository.".into())),
        // Left on: no load finishes to turn it off.
        "loading" => {
            store.loading.set(true);
            store.refreshing.set(true);
        }
        "history-tag-held" => {
            if let Some(id) = held_tag_commit {
                store.focus().reveal.set(Some(id));
            }
        }
        "history-fanned" => {
            let remote = store.snapshot.with_untracked(|s| s.remote.clone());
            let row = store.with_listed_untracked(|c| c.iter().position(|c| c.decorations(&remote).len() >= 2));
            if let Some(row) = row {
                store.select_row(Some(row));
                store.focus().history.set(true);
            }
        }
        // The first stash's row of the history, selected and centred.
        "stash" => {
            if let Some(id) = store.snapshot.with_untracked(|s| s.stashes.first().map(|s| s.id.clone())) {
                store.select_stash_row(id.clone());
                store.reveal_stash(&id);
                store.focus().history.set(true);
            }
        }
        "insights" | "insights-all" | "insights-tip" | "insights-heat-tip" | "insights-lines" | "insights-lines-tip" => {
            if scene == "insights-all" {
                store.set_insights_reach(crate::stats::Reach::All);
            }
            if scene.starts_with("insights-lines") {
                store.insights().measure.set(crate::stats::Measure::Lines);
            }
            store.open_insights();
            // A bar's or a cell's tip, once the numbers have shown.
            let insights = store.insights();
            match scene.as_str() {
                "insights-tip" | "insights-lines-tip" => {
                    set_timeout(Duration::from_millis(3500), move || insights.bar_datum.set(Some(20)));
                }
                "insights-heat-tip" => {
                    set_timeout(Duration::from_millis(3500), move || insights.cell_datum.set(Some((1, 14))));
                }
                _ => {}
            }
        }
        "insights-loading" => {
            // Never released: the read waits after reading.
            std::mem::forget(crate::store::insights_hold::hold_next());
            store.open_insights();
        }
        "wip" => store.select(None),
        "worktree-wip" => reveal_worktree_wip(store, 30),
        "changes-tree" => {
            if let Some(prefs) = prefs {
                prefs.update(|s| s.file_view = crate::settings::FileView::Tree);
            }
            store.select(None);
        }
        "dock-counts" | "dock-running" => {
            store.snapshot.update(|s| {
                s.head = Some("main".to_owned());
                if let Some(main) = s.local.iter_mut().find(|r| r.name == "main") {
                    main.upstream.get_or_insert_with(|| "origin/main".to_owned());
                    main.track = crate::git::Track { ahead: 2, behind: 3, gone: false };
                }
            });
            if scene == "dock-running" {
                store.busy.set(true);
                store.remote().running.set(Some(crate::git::Remote::Fetch));
            }
        }
        _ => {}
    });
}

thread_local! {
    /// The newest commit details' CHANGED FILES: their scroll and the refs
    /// of their rows by path (`flight-file`, `flight-scroll`).
    static FILE_ROWS: std::cell::RefCell<Option<(ElementRef, super::KeyRefs<String>)>> = const { std::cell::RefCell::new(None) };
}

/// The commit `flight-file` opens: `GITHAGO_SCENE_COMMIT` (a commit id or
/// its start, one the history lists) or the first row's.
fn scene_commit(store: Store) -> Option<crate::git::Commit> {
    match std::env::var("GITHAGO_SCENE_COMMIT") {
        Ok(id) if !id.is_empty() => store.with_listed_untracked(|c| c.iter().find(|c| c.id.starts_with(&id)).cloned()),
        _ => store.commit_at(0),
    }
}

/// `flight-file`: the commit (`scene_commit`, asked again each 100 ms until
/// the history lists it) is selected; its files are pressed as below.
fn flight_file(store: Store, tries: u32) {
    match scene_commit(store) {
        Some(c) => {
            store.select(Some(c.id.clone()));
            spawn(press_first_file(store, c));
        }
        None if tries > 0 => {
            // A commit further down than the history's first page: the
            // history reads pages until it lists it (asked again each 2 s).
            if tries.is_multiple_of(20)
                && let Ok(id) = std::env::var("GITHAGO_SCENE_COMMIT")
            {
                store.select_and_reveal(&id);
            }
            drop(set_timeout(Duration::from_millis(100), move || flight_file(store, tries - 1)));
        }
        None => crate::flight_probe::note("event no-commit"),
    }
}

/// The topmost CHANGED FILES row wholly inside the details' scroll (rows a
/// list keeps made beside its viewport are not rows the user can press):
/// its path and ref.
async fn first_shown_row(store: Store) -> Option<(String, ElementRef)> {
    let (pane, refs) = FILE_ROWS.with(|f| f.borrow().clone())?;
    let files: Vec<String> = store.detail.with_untracked(|d| match d {
        crate::store::Load::Ready(d) => d.files.iter().take(super::details::FILES_SHOWN).map(|f| f.path.clone()).collect(),
        _ => Vec::new(),
    });
    let view = pane.measure().await?;
    // Under the stuck CHANGED FILES header is not on show.
    let (top, bottom) = (view.page.y.0 + crate::ui::theme::zf(crate::ui::theme::size::PANE_HEADER), view.page.y.0 + view.frame.size.height.0);
    let mut best: Option<(f32, String, ElementRef)> = None;
    for path in files {
        let Some(row) = refs.get(&path) else { continue };
        let Some(m) = row.measure().await else { continue };
        let (y, h) = (m.page.y.0, m.frame.size.height.0);
        if h > 0.0 && y >= top && y + h <= bottom && best.as_ref().is_none_or(|b| y < b.0) {
            best = Some((y, path, row));
        }
    }
    best.map(|(_, p, r)| (p, r))
}

/// `flight-file`: once the commit's files are read, the first row wholly on
/// show (CHANGED FILES is below the message and the checks: `perf_files`
/// scrolls the pane to its end meanwhile) takes the keyboard's focus, as Tab
/// or ↩ would give it. That arms the row (`flight::arming`): its twin is
/// mounted and keyed a frame later. Once the twin rests (flights on), or
/// the same moment later (flights off), the row is opened as a press on it
/// would. A twin mounts only under the pointer or the focus, so without the
/// focus the scene would wait for a twin that never comes.
async fn press_first_file(store: Store, c: crate::git::Commit) {
    use crate::flight_probe as probe;
    let step = || timer(Duration::from_millis(100));
    // The files, read and laid out; two seconds for `perf_files` to scroll.
    let mut waited = 0;
    while waited < 20 || !store.detail.with_untracked(|d| matches!(d, crate::store::Load::Ready(_))) {
        step().await;
        waited += 1;
    }
    let mut found = None;
    for _ in 0..100 {
        found = first_shown_row(store).await;
        if found.is_some() {
            break;
        }
        step().await;
    }
    let Some((path, row)) = found else {
        probe::note("event no-row");
        return;
    };
    row.focus();
    probe::note(format!("event focus-row {path}"));
    let key = super::flight::open_key(&super::flight::repo_id(store), &path, "");
    // A moment after the twin rests: the probe measures it a frame later.
    let mut seen = 0;
    for _ in 0..100 {
        step().await;
        if super::flight::off() || super::flight::shown(&key) {
            seen += 1;
        }
        if seen >= 4 {
            break;
        }
    }
    if seen < 4 {
        probe::note("event no-twin");
        return;
    }
    probe::note("event press-row");
    probe::watch("press-row", 400.0, 16.7);
    store.open_diff(DiffSource::Commit { id: c.id.clone(), parent: c.parents.first().cloned(), path: Some(path) });
}

/// `flight-storm`: History and Back alternated every 120 ms for 3 s (the
/// first is History) and a zoom step at 2 s. A window resize at 1 s is the
/// test host's (`app.setViewport`: the app cannot size its own window).
/// Once it ends the probe says how much is still raised 300 ms after the
/// last event.
fn storm(store: Store, path: String, prefs: Option<crate::prefs::Prefs>) {
    use crate::flight_probe as probe;
    let steps = 3000 / 120;
    for i in 0..steps {
        let path = path.clone();
        set_timeout(Duration::from_millis(120 * i), move || {
            if i % 2 == 0 {
                probe::note("event history");
                store.open_file(path, crate::store::Lens::History);
            } else {
                probe::note("event back");
                store.close_file();
            }
        });
    }
    if let Some(prefs) = prefs {
        set_timeout(Duration::from_secs(2), move || {
            probe::note("event zoom");
            prefs.zoom_by(crate::ui::theme::zoom::bigger);
        });
    }
    // Back to the diff, whatever the last step was.
    set_timeout(Duration::from_millis(120 * steps), move || {
        if store.inspect().open.with_untracked(Option::is_some) {
            store.close_file();
        }
    });
    set_timeout(Duration::from_millis(120 * steps + 300 + 400), move || {
        let at = probe::ms();
        probe::note(format!(
            "storm idle: raised={} at {:.0} ms ({:.0} ms after the last move began)",
            probe::raised_at(at),
            at,
            at - probe::last_t0()
        ));
    });
}

/// The details' CHANGED FILES scroll (`pane`) and row refs, for
/// `flight-file` and `flight-scroll`. `flight-scroll`: at 3 s after the load
/// (the commit's files are read) the first row wholly on show takes the
/// keyboard's focus, which mounts its twin (one twin in the list, as with a
/// user on a row); from 3.5 s the pane is scrolled down 28 pt (a row) every
/// 16 ms for 3 s, then up for 3 s.
pub(super) fn perf_files(pane: ElementRef, refs: super::KeyRefs<String>, store: Store) {
    FILE_ROWS.with(|f| *f.borrow_mut() = Some((pane, refs)));
    // `flight-file`: the files are below the message and the checks.
    if std::env::var("GITHAGO_SCENE").as_deref() == Ok("flight-file") {
        for i in 1..=4 {
            set_timeout(Duration::from_millis(500 * i), move || pane.scroll_to_end(false));
        }
    }
    // `commit-scrolled`: the files under the stuck header.
    if std::env::var("GITHAGO_SCENE").as_deref() == Ok("commit-scrolled") {
        set_timeout(Duration::from_millis(2500), move || pane.scroll_to_offset(px(900.0), false));
    }
    if std::env::var("GITHAGO_SCENE").as_deref() != Ok("flight-scroll") {
        return;
    }
    set_timeout(Duration::from_secs(3), move || {
        spawn(async move {
            if let Some((path, row)) = first_shown_row(store).await {
                row.focus();
                crate::flight_probe::note(format!("event focus-row {path}"));
            }
        });
    });
    let tick = stored(0u32);
    set_timeout(Duration::from_millis(3500), move || {
        drop(set_interval(Duration::from_millis(16), move || {
            let n = tick.replace(tick.with(|n| *n) + 1);
            let down = 3000 / 16;
            let at = if n < down {
                Some(n)
            } else if n < 2 * down {
                Some(2 * down - n)
            } else {
                None
            };
            if let Some(at) = at {
                pane.scroll_to_offset(px(at as f32 * 28.0), false);
            }
        }));
    });
}

/// `perf-scroll`: from 1.5 s after the load, `list` (the history's) is
/// scrolled down 40 pt every 16 ms for 3 s, then up for 3 s.
pub fn perf_scroll(list: ElementRef) {
    if std::env::var("GITHAGO_SCENE").as_deref() != Ok("perf-scroll") {
        return;
    }
    let tick = stored(0u32);
    set_timeout(Duration::from_millis(1500), move || {
        drop(set_interval(Duration::from_millis(16), move || {
            let n = tick.replace(tick.with(|n| *n) + 1);
            let down = 3000 / 16;
            let at = if n < down {
                Some(n)
            } else if n < 2 * down {
                Some(2 * down - n)
            } else {
                None
            };
            if let Some(at) = at {
                list.scroll_to_offset(px(at as f32 * 40.0), false);
            }
        }));
    });
}

/// When `perf-markdown` opened the file.
static MARKDOWN_OPENED: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// `perf-markdown` (docs/design/markdown-rendering.md §8): a rendered
/// Markdown file laid out for the first time, `built` after its blame was
/// read. Logs the time from the open, then scrolls `scroll` down 40 pt
/// every 16 ms for 3 s and back up for 3 s (run with `NSH_FPS=hidden`).
pub fn perf_markdown(scroll: ElementRef, built: Duration) {
    if std::env::var("GITHAGO_SCENE").as_deref() != Ok("perf-markdown") {
        return;
    }
    let opened = MARKDOWN_OPENED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
    let Some(opened) = opened else { return };
    eprintln!(
        "perf-markdown: first layout {:.1} ms after the open (view built in {:.1} ms)",
        opened.elapsed().as_secs_f64() * 1e3,
        built.as_secs_f64() * 1e3
    );
    let tick = stored(0u32);
    set_timeout(Duration::from_secs(1), move || {
        eprintln!("perf-markdown: scroll starts");
        drop(set_interval(Duration::from_millis(16), move || {
            let n = tick.replace(tick.with(|n| *n) + 1);
            let down = 3000 / 16;
            let at = if n < down {
                Some(n)
            } else if n < 2 * down {
                Some(2 * down - n)
            } else {
                None
            };
            if let Some(at) = at {
                scroll.scroll_to_offset(px(at as f32 * 40.0), false);
            }
            if n == 2 * down {
                eprintln!("perf-markdown: scroll ends");
            }
        }));
    });
}

/// `sidebar-tree-remote`: LOCAL folded and REMOTE open.
pub fn sidebar_tree(local_open: Signal<bool>, remote_open: Signal<bool>) {
    if matches!(std::env::var("GITHAGO_SCENE").as_deref(), Ok("sidebar-tree-remote" | "branch-lead-remote")) {
        local_open.set(false);
        remote_open.set(true);
    }
}

/// `perf-sidebar`: opens REMOTE, then TAGS, scrolls TAGS to its end, then
/// sets the filter to `f`, `fe`, `fea`, `feat` and empty, 300 ms apart.
pub fn perf_sidebar(store: Store, remote_open: Signal<bool>, tags_open: Signal<bool>, tags_list: ElementRef) {
    if std::env::var("GITHAGO_SCENE").as_deref() != Ok("perf-sidebar") {
        return;
    }
    let steps: [Box<dyn Fn()>; 9] = [
        Box::new(move || remote_open.set(true)),
        Box::new(move || tags_open.set(true)),
        Box::new(move || tags_list.scroll_to_end(false)),
        Box::new(move || store.filter.set("f".into())),
        Box::new(move || store.filter.set("fe".into())),
        Box::new(move || store.filter.set("fea".into())),
        Box::new(move || store.filter.set("feat".into())),
        Box::new(move || store.filter.set(String::new())),
        Box::new(|| {}),
    ];
    for (i, step) in steps.into_iter().enumerate() {
        set_timeout(Duration::from_millis(2500 + 300 * i as u64), step);
    }
}

/// The Shortcuts scenes (docs/design/shortcuts.md, 6.4), once the page is up:
/// the state each shows is put on its rows through the page's own steps.
#[cfg(debug_assertions)]
pub(super) fn shortcuts(ctl: &super::shortcuts::Ctl) {
    use crate::keymap::{CommandId, parse_key};
    let ctl = *ctl;
    let Ok(scene) = std::env::var("GITHAGO_SCENE") else { return };
    let key = |text: &str| parse_key(text).unwrap_or_else(|e| panic!("{e}"));
    let go = move |f: Box<dyn Fn()>| drop(set_timeout(Duration::from_millis(600), f));
    match scene.as_str() {
        "settings-shortcuts-recording" => go(Box::new(move || {
            ctl.start(CommandId::Fetch);
            ctl.hold(key("shift+cmd+p").modifiers);
        })),
        "settings-shortcuts-conflict" => go(Box::new(move || {
            ctl.start(CommandId::Palette);
            ctl.record(CommandId::Palette, key("shift+cmd+p"));
        })),
        "settings-shortcuts-blocked" => go(Box::new(move || {
            ctl.start(CommandId::Fetch);
            ctl.record(CommandId::Fetch, key("cmd+q"));
        })),
        "settings-shortcuts-search" => go(Box::new(move || ctl.set_query("push"))),
        "settings-shortcuts-search-none" => go(Box::new(move || ctl.set_query("zz"))),
        _ => {}
    }
}

/// The keymap the `-changed` scenes show: Command Palette on ⇧⌘P (Pull has
/// none), Fetch on ⌘J, and a file with entries the page leaves out.
#[cfg(debug_assertions)]
fn changed_keymap(prefs: crate::prefs::Prefs) {
    let text = r#"{
  "view.command-palette": "shift+cmd+p",
  "repository.fetch": "cmd+j",
  "view.palete": "cmd+j",
  "repository.stash": "cmd+shft+s"
}"#;
    let parsed = crate::keymap::parse(text);
    prefs.apply_read(crate::keymap::Read::Text { text: text.to_owned(), parsed });
}
