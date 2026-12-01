# What top-tier means for githago

The bar: a native git client people choose over GitKraken, Fork, Tower and
Sublime Merge, because it is faster, clearer and safer. Each item says how it
is checked; **Status** is filled from that check, with the evidence, and
re-checked when the code it covers changes.

Last audit: 2026-12-01, at `16077d6` (four read-only auditors, by area), while
the redesign run was in progress.

Status: ✅ done · 🟡 partial · ❌ missing · ⏱ needs measuring

## A. Everyday git

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| A1 | Open, clone and init a repository | clone from URL with progress; init a folder; open by drag onto the window or `githago <path>` | 🟡 | Open a folder with ⌘O (workspace.rs) or `githago <path>` (lib.rs). Gap: No clone with progress, no init, no drag onto the window. |
| A2 | Status of the work tree, always current | external edits show without pressing refresh (file-system watching) | ✅ | The shown tab polls the stat data of `HEAD`, `index`, refs, `packed-refs`, `config` and the changed files, and `git status` every 2 s; a change reads the repository again after it settles, never during an operation, never for a hidden or closed tab (specs Watcher*, WatcherFirstRead, IndexLock). tests/watcher.rs (a terminal commit shows), watcher_files.rs, watcher_first_read.rs, index_lock.rs. Gap: polling, not FSEvents; the 2 s status read scales with the work tree. |
| A3 | Stage and unstage files | per file and all, by click and keyboard | 🟡 | Per-file and all stage/unstage buttons (changes.rs) on Op::Stage/Unstage; covered by tests. Gap: No stage key on a selected file. |
| A4 | Stage and unstage hunks and lines | from the diff | ✅ | Stage, unstage and discard a hunk (its header's controls, S / U) or selected lines, through `git apply --cached` (`src/hunks.rs`); discard saves a copy to Stashes first; binary and mode-only refused; a change to the index since the diff was read refuses (specs PartialStage). tests/hunks.rs, partial.rs. Gap: not checked on screen. |
| A5 | Discard changes | per file, hunk and all, with a confirm and a way back | 🟡 | Per file (an unstaged row's hover action, the diff header) and Discard all (changes.rs, diff.rs): a confirm naming the files, then `git::Discard` puts a copy on the stash list (`git::snapshot`: a stash commit made through a temporary index, `git stash store`) before `git restore --worktree` / `git clean` (all: `reset --hard`); tests/discard.rs, `git::tests::discard_keeps_a_copy`. Gap: No hunk discard. |
| A6 | Commit | summary + body, amend, sign-off, GPG/SSH signing honoured, hooks run and their output shown | 🟡 | Summary and body through `--file -`, amend with the HEAD message, ⌘↩; hooks and signing honoured (no --no-verify). Gap: No sign-off; "Commit options" is inert; hook output shown only on failure. |
| A7 | Branches | create, rename, delete (with unmerged warning), checkout, set upstream, ahead/behind counts | ✅ | Toolbar Branch, rename, delete with a confirm and a second one naming the unmerged commits (specs BranchDelete), set/unset upstream, ↑/↓ and `gone` on each LOCAL row; counts cached by (tip, upstream tip): 284 tracking branches load in 81 ms warm (161 ms counted every load). tests/branches.rs, git::tests::ahead_behind_follows_the_tips_and_says_gone. Gap: not checked on screen. |
| A8 | Merge | merge a branch into the current one, fast-forward or not | ✅ | Merge into current from a branch's menu (sidebar, graph), a confirm saying fast-forward or merge commit and how many commits; Undo through the reflog. tests/merge.rs. Gap: not checked on screen. |
| A9 | Rebase | onto a commit; interactive (reorder, squash, fixup, reword, drop) with a UI | 🟡 | Rebase onto; reword, drop and move by a scripted `rebase -i`; tested. Gap: No squash or fixup, no interactive rebase UI, merges refused. |
| A10 | Cherry-pick, revert, reset | from the history | ✅ | Cherry-pick, revert (merge `-m 1`), reset soft/mixed/hard (hard confirms); abort on conflict; tested. |
| A11 | Conflicts | list conflicted files, pick ours/theirs per hunk, mark resolved, continue or abort | ✅ | A stopped merge, rebase, cherry-pick, revert or stash pop stays in progress with a banner (Continue, Abort, Skip for rebase), also at reopen; conflicted files first; per file Take ours / theirs, Open in editor, Mark resolved, Restore conflict; per region Take in the diff; a Take refuses if the file changed since it was checked (specs InProgress, TakeFile, TakeConfirm, StashStop). tests/conflict_merge.rs, conflict_rebase.rs, reopen_mid_merge.rs, take_file.rs. Gap: not checked on screen. |
| A12 | Stash | create (with message, include untracked), apply, pop, drop, show its diff | ✅ | Stash (message optional, untracked included), Apply, Pop (a conflict keeps the stash and says so), Drop with a confirm, the stash's diff when selected; toolbar Stash and Pop live. tests/stash.rs. Gap: not checked on screen. |
| A13 | Tags | create (light and annotated), delete, push | 🟡 | Light and annotated tags from the context menu; tested. Gap: No tag delete or push. |
| A14 | Remotes | add, remove, fetch, pull (ff / rebase / merge), push, force-with-lease with a confirm | ✅ | Fetch, push, pull fast-forward / merge / rebase from Settings; force push with `--force-with-lease --force-if-includes` behind a red confirm naming the commits replaced; add and remove remotes (URL checked, no shell); nothing runs on a tab not yet read. tests/force_push.rs, unread_repository.rs. Gap: not checked on screen. |
| A15 | Undo | undo the last operation (reflog-based), as the toolbar promises | ✅ | `src/undo.rs`: `Store::run_recorded` reads HEAD before and after each op that moves it (commit, amend, reset, rewrites, cherry-pick, revert, checkout, pull); Undo/Redo (toolbar, ⌘Z / ⇧⌘Z outside text fields) move back with `reset --soft` / `--mixed` / `--keep` or a checkout, refusing when HEAD moved since or git would overwrite changes; the tooltip names the step. Unit tests on real repositories (commit, resets, drop, checkout), tests/menu.rs; specs/UndoRun.tla. |
| A16 | History tools | file history, blame, search commits by message, author, sha and path | ❌ | History filter/date/id/columns icons and toolbar Search are no-ops. Gap: No file history, blame or commit search. |
| A17 | Submodules, worktrees, LFS | shown and usable | 🟡 | Worktrees listed and created from a commit. Gap: Worktree rows do nothing; no submodules or LFS. |

## B. GitHub

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| B1 | Pull requests | list, open, check out, create | ✅ | `gh pr list`; rows open the PR pane (B2), hover checks out, Create runs `gh pr create --web`. Gap: Create opens the browser, not an in-app form. |
| B2 | PR detail | description, checks, review comments, diff | 🟡 | A pull request pressed in the sidebar opens the PR pane in the right pane (`src/shell/pull.rs`, `gh pr view --json`): title, number, state, author, base ← head, mergeable, review decision, checks summary and list, the description, the commits (a press reveals one in the history), Open on GitHub and Check out; Escape closes it. Parsing on tests/fixtures/gh; tests/github_checks.rs with a fake `gh`. Gap: No review comments or diff. |
| B3 | Commit status | CI result beside each commit | ✅ | The history's rows in view ask their checks (`gh api graphql`, up to 50 commits a request, one at a time, kept by id; `src/store/hubbing.rs`), asked again after a fetch, pull or push; a passed / failed / running mark sits before the id, named for screen readers, and the commit's details list its checks with links. Quiet without `gh`, signed out or off GitHub. tests/github_checks.rs. Gap: not checked on screen. |
| B4 | Issues | list and open | ✅ | `gh issue list`; rows open the issue; disabled issues fall back. |
| B5 | Sign-in | through `gh`; the app holds no token; a clear state when not signed in | ✅ | All through `gh` with prompts off; no token held; unavailable state shown; tested. Gap: Not-signed-in shows gh's raw line, no `gh auth login` guidance. |

## C. History and graph

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| C1 | Correct lane layout | merges, octopus merges, many branches; unit tested | ✅ | graph.rs: 11 tests (straight line, merge, octopus, many branches, crossings, a lane reused in one row, a merge into a waiting lane, turns, node edges, spans); 64 lanes, all drawn. |
| C2 | Graph quality | smooth curves, readable lane colours, merge nodes distinct, refs tied to their lane | 🟡 | One canvas per row; quarter-circle turns (graph::strokes); merge rings, HEAD ring, dashed WIP connector; a ref line from the node to its chips; lane colours per appearance (theme.json). Stable column width, kept on evidence (docs/design/redesign.md §2.6). Visual check on screenshots pending: the screen was locked during the run. |
| C3 | Big histories | 100k+ commits: loads progressively, scrolls without stutter | 🟡 | A page of `HISTORY_PAGE` (2000) commits, then a page more each time the list nears its end (`on_load_more` → `Store::load_more`, a quiet "Loading older commits…" row under the last one); a load reads the limit as it starts and the generations keep an older, shorter load from landing last (specs/HistoryPage.tla). tests/history_pages.rs: 2050 commits, the 2001st shows after ⌘↓ ↓, then the oldest. open-webui (8337 commits): a page's re-read is 53–65 ms for the whole history, layout under 1 ms. Gap: each page re-reads the whole history to the new limit (not `--skip`); 100k+ not measured; scroll smoothness not checked on screen (display locked). |
| C4 | Navigation | jump to HEAD, to a branch, to a sha; keyboard up/down through commits | ❌ | No up/down, jump-to-HEAD, branch or sha navigation; sidebar ref rows have no press. Gap: Keyboard and jump navigation missing. |
| C5 | Filters | by branch, author, path; hide remotes | ❌ | Filter icons in the history header are no-ops; the filter only filters sidebar refs; `--remotes` always. Gap: No branch, author or path filters; can't hide remotes. |
| C6 | Commit detail | message, author, date, parents (clickable), files, diff | 🟡 | Full message, author, date, short id, parents, files (each opens its diff), View all changes. Gap: Parents not clickable; no committer or commit date. |

## D. Diff

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| D1 | Unified and split | switchable, remembered | ✅ | Unified/Split segments write `Settings.diff.layout` (diff and file history). Words changed within a line pair highlighted by DiffView (rows in view only); off only for a pair with a line over 10,000 bytes (nsh's own cap, per pair; the rest of the patch keeps its highlight). |
| D2 | Syntax highlighting and word diff | | ✅ | DiffView defaults: syntax colours by path, word-level inline diff. Gap: No control over inline mode. |
| D3 | Whitespace and context options | ignore whitespace, context lines | ✅ | Diff header's options menu: whitespace (show / at end of line / amount / all) and context (3 / 0 / 10 / whole file), kept in `Settings.diff`, given to git (`DiffOptions::git_args`). Hunk and line actions are off, with a hint, unless both are git's defaults (tests/diff_options.rs). |
| D4 | Images, binaries, large files | image side by side, binary notice, huge files don't freeze | ✅ | png, jpg, gif, webp, svg (by name or sniffed when git says binary): before and after side by side with size and dimensions (`image_diff`). A patch over 2 MB or 20,000 lines waits behind a notice with Show anyway, unparsed. Gap: a whole commit's or stash's images still read as binary. |
| D5 | Renames and mode changes | shown as such | 🟡 | `-M` everywhere; DiffView shows old → new and modes. Gap: Commit file list shows a rename like a modify, new path only. |

## E. Performance

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| E1 | Startup | window with content in under 500 ms on a large repository | 🟡 | Measured 2026-12-01 with `scripts/startup.sh` (headless, release; open-webui, 8337 commits, three tabs of it; before = `83d5e90`, after = the performance batch): time from start to the shown tab's newest commit in the history, 140 ms → 67 ms median (n=7; one tab: 104 → 67 ms). Only the shown tab reads at launch; the others read when first shown (tests/lazy_tabs.rs: a hidden tab runs no git or gh; specs/LazyTabs.tla); its rail row shows the name, the branch once read. The settings, workspace.json and the argument's `toplevel` are read in `launch_appearance` (main.rs, before the engine). Gap: headless only; the window's first frame with AppKit not timed (display locked). |
| E2 | Refresh | status + history refresh on open-webui under 200 ms; git processes per refresh counted | 🟡 | Snapshot::load on open-webui (release, `examples/snapshot.rs`): 86 ms → 55 ms median (n=15; 52–72); 7 git processes, the six after `rev-parse --show-toplevel` now at once on scoped threads (so about the log's time). A background fetch after which `refs/remotes` and `refs/tags` (a remote's HEAD aside) match the shown snapshot's is no longer followed by a read; one made outside githago still shows (tests/fetch_no_reload.rs; specs/FetchNoReload.tla). Hub: the two gh calls run at once. Gap: still 7 processes (not merged); gh still ~0.7 s per Refresh. |
| E3 | No work on the UI thread | every git call and parse off the engine thread | 🟡 | All git calls in store and menus run in `blocking`; workspace.json is saved off the engine thread, one save at a time (SettingsSave's Serial pattern), as a temporary file renamed over, and once more as the app quits (specs/WorkspaceSaveQuit.tla); the launch reads (settings, workspace.json, `toplevel`) run in main.rs before the engine. Gap: a headless run without main.rs (tests) reads them on the engine thread; the history keys closure still clones every id per snapshot. |
| E4 | Lists virtualized | history, files, tags, pull requests, branches | 🟡 | History virtualized and paged; the changes' file groups and the details' file list are `virtual_list`s in their pane's scroll (`ListViewport::Parent`), so "Show all" of thousands of files makes only the rows near the viewport. Gap: Tags (83), PRs/issues (50), branches, stashes and work trees still use `each` in `scroll`. |
| E5 | Rows cheap | bindings and views per history row; no per-row clones of the snapshot | 🟡 | The graph is one canvas per row; each row reads the selection through one memo (`is_selected`), so a selection change reruns the bindings of the row it leaves and the row it lands on only. Gap: not profiled on screen. |
| E6 | Memory | peak and steady memory on a large repository | 🟡 | Measured 2026-12-01 with `scripts/startup.sh` (headless, release; open-webui, 8337 commits, three tabs of it; before = `83d5e90`, after = the performance batch): resident memory once the window shows the history 38.2 → 34.8 MB, and 5 s later 42.5 → 39.2 MB (the hidden tabs read nothing); peak (`/usr/bin/time -l`) 53.9 → 53.4 MB. ~403 B per commit, ~0.8 MB per snapshot per tab. Gap: headless (no AppKit views); memory after scrolling many pages not measured. |
| E7 | Live resize | resizing the window keeps every frame within the display's budget, in a dev build too | 🟡 | `NSH_FPS=hidden` logs nsh's frame monitor (`nsh::fps`) once a second (`src/main.rs`). 60 scripted resizes on open-webui, 2026-12-01: release 1.4 ms per frame (p95 3.8 ms), 2% of frames over budget; debug 10.4 ms (p95 22 ms), 56% over. A `sample` of the debug main thread put 62% of its busy time in objc2's per-message encoding checks (on while debug assertions are). They are off for objc2 alone in dev builds (`Cargo.toml`), and the debug binary no longer contains them; idle frames after launch went from 1.71 to 0.58 ms mean (release 0.77). Each resize commit still carries ~375 mount items (every visible row re-placed). Gap: the debug resize numbers after the fix need a run with the window on the current Space (scripted resizing needs it there); the per-resize item count is not reduced. |

## F. Correctness and safety

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| F1 | Never lose work | destructive actions confirm and name what is lost; nothing deletes without a way back | ✅ | Every reset (soft, mixed, hard), rebase onto, move up/down and drop confirms with an alert naming the commits it touches; reword's dialog says what Save rewrites; checkout with changes says git carries them or refuses (commit_menu.rs). Discard keeps a stash copy; Undo moves HEAD back. Hard reset still loses uncommitted changes, which its confirm says. |
| F2 | Operations leave the repository consistent | a failed rebase, cherry-pick or revert is aborted or clearly in progress | ✅ | Cherry-pick, revert, rebase and rewrites abort on failure and say so; tested; pull is --ff-only. Gap: A failing --abort, or an operation already in progress from outside, isn't surfaced. |
| F3 | Concurrency is modelled | async state (refresh, run, tabs, selection) has TLA+ models that pass, with must-fail mutations | 🟡 | everystate: StoreRefresh, Cancel, Error, BusyGlyph, the dialog and diff models, `UndoRun` (Store::run's busy gate and the undo record) and `SelectionById` (selection across refreshes and tab switches), each with must-fail mutations (specs/README.md). Gap: The commit-details load (`follow_selection`) is not modelled. |
| F4 | State keyed by identity | selection and open diffs follow the commit, not the row index, across refreshes | ✅ | `Store.selected` is a commit id; `selected_row` and `selected_commit` follow the rows; a refresh that drops the commit clears it (store.rs). tests/selection.rs; specs/SelectionById.tla. |
| F5 | Errors are understandable | git's message shown, with what to do | 🟡 | git's stderr shown verbatim, selectable, dismissable; conflicts explained. Gap: No next step ("stash first", "set upstream", "gh auth login"). |
| F6 | Tests | unit tests for git parsing and actions; headless UI tests for each flow | ✅ | 21 unit tests and 5 headless UI tests pass. Gap: No headless tests for fetch/pull/push, PR checkout, filter, error bar, selection across refresh. |
| F7 | No shell injection | git and gh run with argument lists, never a shell string with user data | ✅ | Every git/gh call uses argument lists; no `sh -c`; the two shell strings hold only app-made temp paths. Typed branch and tag names are checked as they are typed (`git::RefName::check`, an inline error in the dialog), again with `git check-ref-format` before running, and passed after `--`. |

## G. Design and interaction

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| G1 | One design system | tokens in theme.json, controls in src/ui, no raw colors in panes | ✅ | No raw colours in src/shell or src/ui; tokens in theme.json; panes import crate::ui. Gap: Some pressable rows are hand-built views rather than one shared row control. |
| G2 | The five principles | clean/light/open/fast, typography, motion, content not chrome, authentically digital | 🟡 | Redesign to docs/design/redesign.md: a type ramp (ui::theme::typography), a lighter disabled commit bar, quieter chrome, motion throughout. The actions moved from the title bar to a floating dock at the bottom centre (docs/design/dock.md; tests/dock.rs), the title bar keeping the name, branch, remote status and Search. Visual check on screenshots pending: the screen was locked during the run. |
| G3 | Light and dark | both designed and checked | 🟡 | theme.json has light and dark; light checked once by screenshot. Gap: No committed light screenshot or contrast check. |
| G4 | Empty, loading and error states | for every pane | ✅ | History: skeleton rows, 'Couldn't read this repository' with Try again, 'No commits yet'; changes: a clean-tree state; diff, details, GitHub as before; scenes loading / load-error / empty-repo in scene.rs. |
| G5 | Motion | state changes animate; reduced motion honoured | 🟡 | The tab fill slides, selection, diff open/close, dialog enter/exit, sections, error bar, the first read's wave and a new commit's drop-in; `reduce_motion()` checked (8 places); DiffReopen, PromptDismiss, PromptInert, CommitLanding modelled. Visual check on screenshots pending: the screen was locked during the run. |
| G6 | Keyboard first | every action by keyboard; command palette (⌘K); shortcuts listed | ❌ | 5 shortcuts: ⌘1–9, ⌘O, ⌘↩, Escape (×2). Gap: No ⌘K palette, no arrow keys in history, no shortcut list; the "⌘⌥F" hint has no binding. |
| G7 | Accessibility | VoiceOver names and roles, focus visible, contrast | 🟡 | History rows now carry a label (summary, author, date, refs); icon buttons labelled; the dock is a toolbar named "Repository actions" (tests/dock.rs); focus rings; a leaving dialog is hidden from VoiceOver. Gap: no contrast check; focus does not return to the opener when a dialog closes. |
| G8 | Native macOS | menu bar with real menus, ⌘, settings, window state restored, drag and drop | 🟡 | Menu bar githago / File / Edit / View / Repository / Window / Help (`src/commands.rs`, tests/menu.rs); ⌘, opens Settings; Undo/Redo go to a field being edited, else githago's Undo. Gap: Window frame not restored; no drag and drop. |
| G9 | Settings | appearance, git, GitHub, repositories | 🟡 | Appearance (Light/Dark/System live, accent), Repositories (Reveal, Remove, reopen at launch), Git (pull strategy, auto-fetch through the busy gate, git version), GitHub (`gh auth status`); `settings.json` with a `.bak` (tests/settings.rs, settings_remove.rs, auto_fetch*.rs; specs AutoFetch*, SettingsSave). Gap: not yet checked on screen; motion and hover polish from the design review (focus return to the opener, switch hover, fade out on close). |
| G10 | Localization | English and Korean | ❌ | Every string is an inline English literal. Gap: No localization layer, no Korean. |

## H. Product and engineering

| ID | Item | Check | Status | Evidence |
|---|---|---|---|---|
| H1 | App bundle | `.app` with icon, name, version | ✅ | `scripts/bundle.sh` builds `target/bundle/githago.app`: release binary, Info.plist (id, version and build, macOS 14 minimum, category), an icon rendered from `assets/icon.svg`, ad-hoc signed. Opens from Finder into the saved tabs or the empty window; see [H1 evidence](#h1-evidence). |
| H2 | Signing and notarization | | ❌ | No signing or notarization. |
| H3 | Updates | an update channel | ❌ | No updater or feed. |
| H4 | CI | build, test, clippy `-D warnings`, fmt, specs on every push | ✅ | `.github/workflows/ci.yml` on push and pull request: build `--all-targets` and test on macos-15, clippy `-D warnings` and `cargo fmt --check` required, and the specs through `scripts/specs.sh`. Gap: not yet seen running on GitHub. |
| H5 | Warning-free | clippy pedantic at 0 | ✅ | `cargo clippy --all-targets`: 0 warnings with pedantic (2026-12-01); two graph geometry functions allow short names, with the reason beside them. rustfmt at width 140 (`rustfmt.toml`), `cargo fmt --check` clean. |
| H6 | README and docs | what it is, install, build, architecture | ✅ | README.md: what it is, features, requirements, build and run (environment variables), tests and models, architecture, the agent workflow. Gap: no install for users (no `.app`, H1). |
| H7 | License | | ✅ | LICENSE: the MIT text, as Cargo.toml says. |

### H1 evidence

`scripts/bundle.sh` (2026-12-01) runs `cargo build --release` and assembles
`target/bundle/githago.app` (`BUNDLE_DIR` moves it):

- `Contents/MacOS/githago`, the release binary.
- `Contents/Info.plist`: `CFBundleName` githago, `CFBundleIdentifier`
  `dev.githago.app` (`BUNDLE_ID` overrides it), `CFBundleShortVersionString`
  from Cargo.toml's `version`, `CFBundleVersion` from `git rev-list --count
  HEAD`, `LSMinimumSystemVersion` 14.0 (nsh-platform-macos supports macOS
  14+), `NSHighResolutionCapable`, `LSApplicationCategoryType`
  `public.app-category.developer-tools`, `NSHumanReadableCopyright`.
- `Contents/Resources/githago.icns`, rendered at every iconset size from
  `assets/icon.svg` (the accent-blue tile with a branch drawn as the graph
  draws it) by `scripts/render-icon.swift` (AppKit's SVG support) and
  `iconutil`. No image is committed.
- Signed ad-hoc (`codesign --force --deep -s -`), so it runs on the Mac
  that built it. `SIGN_IDENTITY` is the hook for H2: a Developer ID
  identity signs with the hardened runtime and a timestamp. Notarization
  is not done.

Launched from Finder or the Dock the app gets no arguments, `/` as its
working directory and launchd's `PATH` (`/usr/bin:/bin:/usr/sbin:/sbin`).
The saved tabs reopen as before; with none, `/` is not a repository, so
the empty window opens. The `GITHAGO_*` variables are all unset there and
default to the saved settings and tabs. So that `gh` (and a Homebrew git)
are found, `main.rs` re-runs the bundled binary once with
`/opt/homebrew/bin` and `/usr/local/bin` added to the end of `PATH` when
they exist and are missing (`githago::launch_path`, unit-tested in
`src/lib.rs`). A binary run outside a `.app` is unchanged.

Checked on 2026-12-01 (macOS 27.2): the script ran clean; `codesign -v`
"valid on disk, satisfies its Designated Requirement"; `plutil -lint` OK;
`open -n target/bundle/githago.app` started the process with `/` as its
working directory, and it quit on request. The bundled binary run with
launchd's `PATH` re-ran itself with
`/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin`.

## Order of work

From the audit, most harmful first. Each line runs through the `feature`
workflow (`docs/workflow.md`) unless it says otherwise, and its items are
re-checked here when it lands.

1. **Redesign on the five principles, with the git graph** (C2, G2, G4, G5, part
   of G7 and E5): landed 2026-12-01; C1 and G4 done, the rest wait on a
   screenshot check (the screen was locked during the run).
2. **Safety**: selection keyed by commit id (F4); branch and tag names checked and
   passed after `--` (F7); confirms on every history rewrite (F1); Discard with a
   confirm (A5); Undo of the last operation from the reflog (A15). A model of
   `Store::run` and the selection (F3). Landed 2026-12-01 (8260373); open:
   Undo checks and moves HEAD in two git processes (specs `UndoGo`), and
   Discard copies then removes in two.
3. **Settings page** (G9), with the application menu and ⌘, (part of G8):
   landed 2026-12-01. Fixed after the run: remote and other operations refused
   until the repository is read (`git -C ""` would act on the working
   directory), and the fetch status hint only on a failure. Open: the design
   review's motion and hover minors, and a screen check.
4. **Performance** (E1–E6, C3): load only the shown tab at launch; git work and
   workspace I/O off the engine thread; parallel or fewer git processes per
   refresh; virtualize long lists; progressive history past 2000 commits; measure
   startup and memory in the app. Landed 2026-12-01 (uncommitted on `83d5e90`):
   first history 140 → 67 ms with three open-webui tabs, a refresh 86 → 55 ms,
   `scripts/startup.sh` to measure again; open: merged git reads, the sidebar's
   lists, a screen check.
5. **Everyday git gaps**: part 1 landed 2026-12-01: watching (A2), stash (A12),
   branches (A7); fixed after the run: ahead/behind cached by tip pair (it was
   counted for every tracking branch on every load). Part 2 landed
   2026-12-01: hunks and lines (A4), merge (A8), force-with-lease and remotes
   (A14), conflicts (A11); fixed after the run: a Take re-checks the file's
   id inside the operation (an editor's save is never replaced unasked), a
   Take or Mark resolved counts as resolved only once it ran, and the
   conflict row no longer reads its own memos after a confirm.
6. **Finding things**: ⌘K command palette and arrow-key history (G6, C4); search,
   filters, file history and blame (A16, C5).
7. **Engineering, done directly**: LICENSE (H7), README (H6), CI running build,
   tests, fmt, clippy and the specs (H4), clippy to 0 (H5).
8. **Later**: GitHub PR detail and CI status (B2, B3), diff options and image diff
   (D1, D3, D4), localization with Korean (G10), app bundle, signing and updates
   (H1–H3).
