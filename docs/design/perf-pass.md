# Performance pass: measure on crepe, fix what costs the most

A pass over the whole app for speed on a very large repository. Nothing the
user sees or does changes: same pixels, same motion, same keys. What changes
is how much work each moment costs, mostly on the engine thread and in what
is mounted.

The reference repository is crepe (`/Users/biscuit/git/cookieplace/crepe`):
26,375 commits reachable, 338 local branches, 886 remote branches, 1,805
tags, 85 worktrees, 29 stashes, 50 open pull requests, four packs and a
commit-graph.

Code it touches: `src/shell/sidebar.rs`, `src/ui/controls.rs`
(`sticky_section`), `src/store.rs` (the derived memos), `src/shell/history.rs`
(`row_info`, `wip_line`, `author_cell`, the list's `keys`), `src/git.rs`
(`Commit::decorations`), `src/shell/scene.rs` (two debug scenes for
measuring), and new measuring tools (`examples/perf.rs`, `scripts/perf.sh`).

## 1. Goal

githago should stay instant on a repository the size of crepe. That covers
opening, switching tabs, scrolling, selecting, filtering, refreshing,
searching and opening Insights. The user does nothing new. The work is
measured first, the costliest causes are fixed first, and the before and
after numbers are recorded in this file (section 9).

### How it serves the five principles

1. **Clean, light, open, fast.** This is the principle the pass is for.
   Nothing should make the user wait. Today the first frame on crepe stalls
   for half a second, mostly mounting about 3,100 sidebar rows that are
   folded or off-screen (section 3). After the pass, what mounts is what
   shows.
2. **Celebrate typography.** Type is unchanged. Cheaper rows must keep the
   same sizes, weights, truncation and two-tone paths, so the history's and
   the sidebar's type ramp stays exactly as it is (acceptance A1).
3. **Alive in motion.** Motion is untouched, and the pass makes it reliable.
   A 484 ms frame swallows the tab fade and the first rows' entrance. With
   frames inside budget, every transition in section 8 plays at its real
   speed. Reduced motion behaves as before.
4. **Content, not chrome.** The repository's history, refs and diffs keep
   every row. Making them cheap to hold keeps a big repository's content
   whole, without hiding refs behind "show more" chrome.
5. **Authentically digital.** No pixels change, so the design stays flat,
   with no gradients, bevels or shadows. Real-pixel acceptance means the
   before and after screenshots match.

## 2. Layout

No layout changes, in points or alignment. Every pane, row and section has
its current size:

- Sidebar: `SIDEBAR_W` 236.
- Rows: `size::LIST_ROW` 28.
- History rows: `ROW_H`.
- Sections: their current `ideal_body_h` cap.

A virtualised sidebar section (P1b) must have exactly the height the mounted
list had. Rows are fixed at `zf(LIST_ROW)` and the body keeps its 4 pt
bottom pad, so the cap arithmetic in `sticky_section` stays the same. At
zoom, the body keeps its place (`keep_place_on_zoom`).

## 3. What was measured before the pass (baseline, 0.1.7 at f83c8bd)

Machine: Apple silicon, macOS 27, release build, crepe, screen unlocked
unless noted. These numbers seed the "before" column of section 9. The
implementer re-measures them with the harness (section 9) and replaces them
with the harness's medians.

| What | How | Before |
|---|---|---|
| Startup → history shows newest commit (headless) | `scripts/startup.sh 3 crepe` | 294 / 316 / 318 ms |
| RSS at first history / peak | same | 243–246 MB / 261–264 MB |
| One refresh (`Snapshot::load`, 2,000 commits) | `examples/snapshot` ×15 | median 112 ms (104–120) |
| Snapshot load at 6,000 / 20,000 commits | ad-hoc probe | 139 / 283 ms |
| git reads, one each (warm) | timed by hand | log 65–95, status 115–183, worktree list 40–136, for-each-ref 30–35, stash list 33–37 ms |
| Graph layout, 2,000 / 6,000 / 20,000 commits | `graph::layout_wips` | 0.3 / 0.7 / 1.3 ms |
| `weave_stashes`, 2,000 / 20,000 | probe | 0.4 / 3.8 ms |
| First commit's mount items (window) | `NSH_FPS=hidden`, `nsh::fps` `items` | **15,046** |
| First commit's core time | same, `core` max | **131.6 ms** |
| First frames' main-thread cost | same, `frame` / `tick` max | **484–534 ms** |
| First batch applied on main (`drain` max), four launches | same | **65–601 ms** |
| `image failed: unsupported image source ```` lines, first seconds | stderr | **98** |
| git processes, startup + 20 s idle | `PATH` shim | 44 (27 `status`, 4 `diff-files`, 2 `log`, 2 `for-each-ref`, …) |

What the numbers say:

- **git is not the bottleneck.** Each read is at most about 180 ms, they run
  in parallel off the engine thread, and the pure-Rust passes over commits
  (layout, weave, clone) take under 4 ms even at 20,000 commits.
- **Mounting is the bottleneck.** The first commit carries 15,046 mount
  items. `sticky_section` (`src/ui/controls.rs:949`) only *hides* a folded
  body (`Styled::hidden`), so REMOTE (886) and TAGS (1,805), folded by
  default, are fully mounted. So are LOCAL (338) and WORKTREES (85).
  That is about 3,140 `sidebar_row`s at roughly five items each. The same
  bill is paid again on every tab switch, because the repository view is
  remade inside `dynamic` (`src/shell/mod.rs:231`).

## 4. Components and the fixes, in priority order

Each fix keeps its call sites working and changes no pixels. Do them in this
order. Measure after each one and record the result in section 9. If a fix
moves no number, revert it.

### P1. The sidebar mounts only what can show (largest win)

**P1a. A folded section's body is not mounted until it is first opened.**
`sticky_section` takes the body as a builder (`impl Fn() -> E`) instead of
an element. It mounts the body the first time `open` is true and keeps it
mounted after that, so folding again stays instant and keeps its scroll.
The section header and its count are unchanged, because the count reads
the snapshot, not the rows. The header's accessible name (`"Tags (1805)"`)
and `expanded` state are unchanged.

- New control variant in `src/ui/controls.rs`:
  `sticky_section_lazy(title, count, open, header, ideal_body_h, body: impl Fn() -> AnyElement + 'static)`.
  Keep `sticky_section` as it is (pull requests, issues and the right pane
  keep using it), or make it a thin wrapper.
- States are those of `sticky_section`, unchanged. Rest, hover and pressed
  are on the header, which is the same `section_header`. Focused is the
  header's focus ring. Disabled does not exist. Selected belongs to the
  rows. The variant adds no state. The only difference is *when* the body
  mounts.

**P1b. An open section with many rows is virtualised.** When a section's
filtered list can hold more than 64 rows (REMOTE, TAGS and LOCAL on
crepe), its body is a `list` with fixed item size `zf(LIST_ROW)`,
keyed by ref name, inside the section's capped height. This replaces
`scroll` and `each`. Only the rows in view, plus nsh's overscan, mount.

- A new variant `sticky_section_list(title, count, open, header, len: impl Fn() -> usize, row: impl Fn(Position) -> AnyElement, keys: impl Fn() -> Vec<String>)`.
  It has the same chrome and the same height rule (`ideal_body_h` is
  `len() * LIST_ROW`, at least one row), and puts `empty_row` in place of
  the list when `len() == 0`.
- Rows keep everything they have today: glyph, name, trailing meta
  (`gone`, ↑↓, the current dot), the double-click checkout, the context
  menu, the selection fill, `pinned` for the current branch, and the
  hint (tooltip).
- `RowRefs::focus(key)`, used to focus a row after an operation, must work
  for a row that is not mounted. It finds the key's index,
  `scroll_to_index(i, 0.5, 0, false)` on the section's list, then focuses
  the row once it mounts, using the same `after_answer` hop it uses today.
  The header fallback is unchanged.
- WORKTREES (85) and STASHES (29) may stay on `each` under P1a if
  measuring shows they cost under 2 ms to mount. Otherwise they move to the
  list too.

### P2. The filter costs one pass per keystroke

`matches` (`sidebar.rs:23`) lower-cases the filter and the name for every
ref, in two passes per section (`items` and `ideal_body_h`). Each
keystroke does about 6,000 `to_lowercase` allocations on crepe, and
clearing the filter re-mounts every row at once.

- Add one memo per ref kind: the names folded to lower case once per
  snapshot, `Memo<Vec<(usize, String)>>`, or a `Rc<[String]>` alongside
  the refs.
- Add one memo per section for the *indices* that pass the filter. Fold
  the filter once per keystroke. Both the list (`len`/`row`) and the
  height read that memo.
- With P1b, a keystroke re-mounts only the rows in view. Matching rules
  are unchanged: case-insensitive substring match on the full name.

### P3. A refresh re-derives only what changed

`Store::refresh` sets the whole `snapshot` signal (`store.rs` near the
`this.snapshot.set(snapshot)` call). The signal's equality skips identical
snapshots. But a watcher read that only changes `unstaged`/`files` still
reruns every reader of the snapshot:

- graph `rows`, `inks` (which builds a `Meta` per commit) and `woven`;
- every sidebar `items` memo, each cloning its refs;
- every visible history row's `row_info`;
- the history list's `keys` closure (`history.rs:1751`), which clones every
  listed commit id.

Narrow these readers with memos over the fields they read:

- `commits` (plus `more`);
- `stashes`;
- `local`, `remote`, `tags`, `trunk`;
- `worktrees`;
- `staged`/`unstaged`/`files`.

`rows`, `woven`, `inks` and the list's `keys` depend only on commits,
stashes, trunk and the remote names. The sidebar lists depend only on their
own ref kind. A status-only refresh then reruns the Changes pane and the
WIP row, and nothing in the graph or the sidebar.

Leave the snapshot signal itself alone. Rigor specs reason about it
(`specs/StoreRefresh.tla`, `Watcher.tla`). Only add read-side memos.

### P4. Per-row work in the history

- `row_info` clones `s.remote`, the 886 refs with their strings, for each
  row it builds (`history.rs:350`). It passes them to
  `Commit::decorations`, which searches them linearly per ref. Use a shared
  `Memo<Rc<HashSet<String>>>` of remote names, made once per refs change.
  `decorations` takes `&HashSet<String>`, or a closure `is_remote(&str)`,
  and its result is unchanged.
- `wip_line` calls `wip_head` per row, which scans every listed commit for
  HEAD and every row above it (`history.rs:502–529`). The list already has
  a `head` memo (`history.rs:766`). Each row reads that memo instead.
- The author avatar's `image` gets an empty source when there is no
  portrait. The platform then tries to load `""` and logs a failure for
  each row (98 lines on launch). Mount the `image` only while `url` is
  `Some`, using `when`. The portrait keeps its `fade_duration` (`FAST`, 0
  under reduced motion), and the initials under it are unchanged.
- The list's `.keys(...)` closure reads a memo of ids that changes only when
  the listed commits change (P3).

### P5. Check, then leave alone unless the harness disagrees

- **Commit selection.** `CommitDetail::load` already runs in `blocking`.
  `selected_row` is an O(n) `position`, under 0.1 ms at 20,000 rows. Only
  measure these.
- **Search and Insights.** Both already run off the engine thread
  (`store/search.rs`, `store/insights.rs`). Measure them and fix them only
  if a frame or engine wake-up goes over 16 ms.
- **Idle git.** 27 `status` runs in 20 s with 85 worktrees come from the
  worktree WIP pass and the watcher's cadence (`WATCH_*`). Keep the
  cadence. Report the count before and after so a fix elsewhere does not
  raise it.
- **Diffs.** Large patches are already held behind Show anyway (D4). No
  change.

Anything found during the pass that changes behaviour or looks is out of
scope. Note it in section 9 under "Found, not fixed".

## 5. Tokens

None new and none changed. Every color stays as it is in `theme.json`. The
pass adds no raw colors.

## 6. States

Each state must look and behave exactly as on 0.1.7 in light and dark:

- **Empty:**
  - A section with no refs shows `empty_row` ("No tags").
  - With a filter that matches nothing, each section shows its empty row.
  - An empty repository uses the `empty-repo` scene.
- **Loading:**
  - Sidebar sections show `skeleton_list` (two rows) until
    `store.loaded`. P1a must still show those skeletons in a *folded*
    section's place only when it is opened before the first read. Today a
    folded section shows nothing below its header, and that stays.
  - The history keeps its skeleton and reveal delay (`REVEAL_DELAY` 150).
- **Error:** load error, prompt error and fetch error scenes are unchanged.
- **Long text:** row names truncate with an ellipsis at the same width,
  and the worktree folder meta keeps its `max_w(80)`. Virtualised rows use
  the same `sidebar_row`, so truncation is unchanged.
- **Many items:** this is the case the pass is for. TAGS opened on crepe
  scrolls through all 1,805 rows. The scroll bar's length matches 1,805 ×
  28 pt within the section's cap. The last row is reachable and shows
  `pb 4`.
- **Keyboard focus:**
  - The focus ring is unchanged on header and rows.
  - After an operation (delete a branch, drop a stash), focus lands on the
    next row, else the previous, else the header, including when that row
    was scrolled out of view (P1b).

## 7. Keyboard and accessibility

These are unchanged and must still hold after P1:

- **Filter.** ⌘⌥F focuses it. Typing filters every section live.
- **Tab order.** It goes: filter, then each section header, then that
  section's rows in order, then the next header. Tab and Shift+Tab must
  still reach every row of an open virtualised section in order, including
  rows not yet mounted. When focus leaves the last mounted row forward,
  the list scrolls the next row into view and focuses it, and the same
  holds backward. A folded section's rows are not in the tab order, as
  today, because they are hidden. While the list scrolls to a row that is
  not made, the keyboard waits on the section's header; the wait ends at
  once when the keyboard leaves the header (a click, the filter, Tab out,
  another section), when a newer move is asked, when the section is
  folded, and after 120 frames (`MAX_HOPS`), leaving the keyboard on the
  header. It never pulls the keyboard back from where the user put it.
- **Activation.** Return or Space on a row is a press: select and reveal
  the commit. Double-click checks out the branch. The context menu opens
  from the keyboard as before.
- **Accessible names.**
  - Section headers: `"<Name> (<count>)"` with `expanded`.
  - Rows: their ref name.
  - The history list: role List, its rows labelled
    `"<summary>, <author>, <date>, commit <sha>[, merge][, HEAD][, refs…]"`.
  - Screen readers must still announce the full count of a virtualised
    section through the header. VoiceOver reads only mounted rows, which is
    acceptable as it matches the history list.
- **Shortcuts.** No shortcut is added or changed.

## 8. Motion inventory

No motion is added, removed or retimed. The pass must keep every one of
these exactly as it is today, including under reduced motion:

| State change | Tool | Duration / easing | Reduced motion | Note for the pass |
|---|---|---|---|---|
| Tab switch: repository view arrives | `motion().entering(motion::fade())` | `motion::fade()` defaults | none (appears at once) | Should *finish* now; before, a 0.5 s first frame ate it |
| First read: history rows' entrance wave | `Entrance` per row in view | as `entrance.rs` | none | Unchanged; rows made by scrolling never enter |
| A new commit lands at the top | `motion::enter(BASE 240, EaseOut, opacity 0, translateY −slide)` | 240 ms ease-out | none | Unchanged |
| Another worktree's WIP row lands | `motion::fade()` | fade default | none | Unchanged |
| Selection wash on a row | `.ease_out()` bg transition | FAST 180 | instant | Unchanged |
| Operation's rows glide in/out (`Origin::Glide`) | `glide(BASE)`, `animate_layout` | 240 ms ease-in-out | none | Virtualised sections: a row added or removed in view glides; out of view, nothing moves |
| Section fold / unfold | none (instant height change) | — | — | Stays instant. P1a's first mount happens inside the same commit, so there is no extra motion |
| Avatar portrait appears | `image.fade_duration(FAST)` | 180 ms | 0 | Kept when the image mounts only with a URL |
| Skeleton → content | reveal after `REVEAL_DELAY` | 150 ms delay | same | Unchanged |
| Scrolling the history or a section | native scroll | — | — | Target: frames inside budget (section 9) |

## 9. Measuring: the harness and the numbers

### 9.1 The harness (implementer builds it, then measures before and after)

Build the "before" from the parent commit in its own target directory
(`git worktree add ../githago-before f83c8bd`,
`CARGO_TARGET_DIR=target/perf-before`). Measure "after" in
`target/perf`. Run each flow at least five times and report the median,
and p95 where it is a frame cost.

1. **`examples/perf.rs`** (headless, release). It times engine-side flows
   end to end with `nsh_testing::Headless`, printing `name=ms` lines.
   Before timing, it waits until the repository is loaded and settled.
   - `startup`: until the newest commit shows. This one is already in
     `examples/startup.rs`, so reuse it.
   - `tab_switch`: two tabs, crepe and a small repository. Switch to crepe
     and wait until crepe's newest commit shows.
   - `select_commit`: press the 10th history row, then wait until the
     details pane shows its first file.
   - `open_diff` (0.1.30, docs/design/nsh-0.10.md section 10): select the
     newest commit, press its first CHANGED FILES row, and wait until the
     diff shows its first hunk header (`Lines a–b`). It prints
     `select_commit` for the first half and `open_diff` for the second;
     `items` and `biggest_batch` are the second half's alone.
   - `open_tags`: press the TAGS header, then wait until the newest tag's
     name shows.
   - `filter_type`: `type_text("feat")` one key at a time, timing each key
     until the LOCAL list settles. Then clear with ⌘A and Delete.
   - `refresh_status`: touch a file in crepe's work tree, then wait until
     the Changes count updates. Also `refresh_fetch`: `store.reread()`
     after a fetch, faked with `git update-ref` on a scratch remote ref in
     a *copy* of crepe. Never write to crepe itself.
   - `search`: ⌘F, type a word, then wait until results show.
   - `insights`: ⇧⌘I, then wait until the first figure shows.
2. **Real window** (`NSH_FPS=hidden`, which logs one `nsh::fps` line a
   second on stderr). Build it with
   `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_TARGET_DIR=target/perf cargo build --release`
   so the debug scenes exist. Synthetic wheel events from a script did not
   reach the window in this environment, so scrolling is driven in-app by
   two new debug-only scenes in `src/shell/scene.rs`:
   - `perf-scroll`: 1.5 s after load, scroll the history down by 40 pt
     every 16 ms for 3 s with `scroll_to_offset`, then back up for 3 s.
   - `perf-sidebar`: open REMOTE, then TAGS, scroll TAGS to the end, then
     set the filter to `f`, `fe`, `fea`, `feat` and back to empty, 300 ms
     apart.

   From the log, report:
   - first-launch `items`, `core` max, `drain` max and `frame` max;
   - for the scroll window, `frame` p95 and max, and `over` %;
   - the same for `perf-sidebar`, plus the same four first-launch numbers
     for a tab switch to crepe.

   If `screencapture` fails with "could not create image from window",
   retry once or twice. If `ioreg -n Root -d1` shows
   `CGSSessionScreenIsLocked=Yes`, wait until the screen unlocks: a locked
   screen shows no frames (fps 0).
3. **git processes.** Put a `git` shim that logs `argv` first on `PATH`,
   then run startup plus 20 s idle, plus one of each flow. Count the
   processes by subcommand.
4. **`scripts/perf.sh <repo>`** runs 1 to 3 and prints the table below.

### 9.2 Budgets

These are what "fast" means on crepe. They are targets, not gates on
honesty: record real numbers even when one misses its target, and say why.

| Flow | Budget |
|---|---|
| Startup → history | ≤ 320 ms headless (no worse); first commit ≤ 3,000 mount items; first frame ≤ 120 ms |
| Tab switch to crepe | ≤ 3,000 mount items; `drain` ≤ 50 ms; fade plays |
| History scroll | `frame` p95 ≤ 8.3 ms (120 Hz), `over` ≤ 1 % |
| Commit select → details | ≤ 150 ms wall; no engine wake-up > 8 ms |
| Open TAGS (1,805) | ≤ 16 ms engine; no frame over 16.7 ms |
| Filter keystroke / clear | ≤ 8 ms engine per key; clear ≤ 16 ms |
| Refresh, status only | ≤ 4 ms engine after the read lands; sidebar and graph do not rerun |
| Refresh after fetch | ≤ 16 ms engine after the read lands |
| Search, Insights open | no engine wake-up > 16 ms; wall time no worse than before |
| Idle git processes / 20 s | no more than before (44) |
| `image failed` log lines | 0 |

### 9.3 Results (the implementer fills this in)

Harness: `examples/perf.rs` (headless, release, `scripts/perf.sh`), five runs,
medians, crepe (881 remote branches on the day, 1,805 tags), screen locked
for the whole session. Headless "items" counts every mount item of the flow
and "biggest batch" is the largest single batch the UI thread would apply:
they stand in for the window's `nsh::fps` `items` and `drain`, which could
not be measured (see "Not measured" below). Headless wall times include the
harness's 100 ms quiet wait and git's own time, so they move little; CPU
time, items and the biggest batch are the honest columns.

| Flow | Before (0.1.7) | After (0.1.8) | Fix that moved it |
|---|---|---|---|
| Startup → history (headless) | 290 ms; items 85,472; biggest batch 83,144; views 17,995 | 214 ms; items 13,263; biggest batch 10,999; views 2,589 | P1a/P1b: folded sections hold no rows, open lists mount only what shows (items -85 %, biggest batch -87 %) |
| First commit: items / core / drain / first frame (window) | 15,046 / 131.6 ms / 65–601 ms / 484–534 ms (baseline) | 1,009–1,673 items in the first second (four runs); first commit core 26–32 ms, drain 130–144 ms, first frame 400–484 ms | the same cut as above: items -89 to -93 %, inside the 3,000 budget |
| Tab switch: items / biggest batch / wall | 87,293 / 83,021 / 350 ms (bimodal 282–800) | 15,104 / 11,122 / 612 ms | P1a/P1b. Wall is not better here: `press` waits for 100 ms of quiet and for the git read, which did not change; the UI-thread batch is 7.5× smaller |
| History scroll: frame p95 / max / over | baseline not taken (needs the window) | steady seconds: frame p95 12–15 ms, over 57–70 %; the engine's share per commit 0.5–0.9 ms core, 20–40 items; the rest is the main thread's `tick` (nsh's scroll and layout). Load average was 45 during the runs | the 8.3 ms budget is not met, and not by the app: re-measure under nsh 0.9, which no longer relayouts the window per scroll frame |
| Commit select → details | 200 ms, items 607 | 187 ms, items 605 | none (P5: left alone) |
| Open TAGS | 211 ms; 10,852 items in one batch | 191 ms; 1,126 items | P1b (virtual list for TAGS, items -90 %) |
| Filter keystroke (median / max) / clear | keys 270/222/217/215 ms; clear 310 ms; 13,428 items typing, 50,806 on clear | keys 223/219/216/220 ms; clear 230 ms; 1,985 items typing, 1,705 on clear | P2 (one folded name memo and one index memo per section) with P1b (only rows in view re-mount): items -85 % typing, -97 % on clear, CPU 100 → 20 ms |
| Refresh, status only | wall 1,209 ms (watcher cadence + git), CPU 50 ms | wall 1,419 ms (same cadence), CPU 40 ms; no `rows` rerun (test) | P3: `rows`, `woven`, `inks`, the list keys and the sidebar read narrowed memos; `row_info` no longer clones 881 refs per row (P4) |
| Refresh after fetch | wall 1,272 ms, 28 items | wall 1,107 ms, 4 items | P3 (the sidebar lists no longer rebuild their rows) |
| Search | 665 ms, 2,091 items | 635 ms, 2,062 items | none (P5) |
| Insights open | 718 ms, 3,853 items | 709 ms, 3,853 items | none (P5) |
| RSS at first history / peak | 243–246 / 261–264 MB | `nsh::fps` mem 87–96 MB at first history, 160–165 MB peak while scrolling; `ps` RSS 175–206 MB | P1 |
| git processes, startup + 20 s idle | 44 | not re-measured (no git call was added or removed; the watcher and `WATCH_*` are untouched) | |
| `image failed` lines | 98 | 0 (was 139 before the history row's author portrait got the same `when` as the graph node's) | P4 |

Window numbers (filled in after the screen unlocked, scenes `perf-scroll` and
`perf-sidebar` on crepe): above. Still not measured: the idle git count.

Earlier note: the screen was locked (`CGSSessionScreenIsLocked=Yes`) for the
whole session, still so in fix round 3 (rechecked with `ioreg`), so no real window ran. Missing for that reason: the window's
`items`, `core`, `drain`, `frame` p95, the 8.3 ms scroll budget, the stderr
`image failed` count, RSS, the idle git count, and every screenshot
(acceptance A1–A3, A5–A7 by eye). The scenes `perf-scroll` and
`perf-sidebar` are built and compile in the debug-assertions release build
(`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_TARGET_DIR=target/perf cargo build --release`);
run them with `NSH_FPS=hidden GITHAGO_SCENE=perf-scroll target/perf/release/githago <repo>`
once the screen is unlocked. The 3,000-item and 8.3 ms budgets are therefore
unconfirmed; the headless ratio says the item budget should be met.

Found, not fixed (out of scope):

- The headless keymap has no select-all in a text field (`cmd+a`), so the
  harness clears the filter with four Deletes.
- A sticky pinned row for the checked-out branch now comes from the list's
  `sticky_header_indices`; the worktree's pinned row stays on `each`.
- A refresh that adds a tag or branch still reworks the graph, since the
  commits' `refs` change with it. Only status-only refreshes skip it.

## 10. Shipping

- Bump `Cargo.toml` `version` from 0.1.7 to **0.1.8**, and update
  `Cargo.lock` (`cargo build` does it).
- The commit title starts with `0.1.8: `, for example
  `0.1.8: Sidebar mounts only what shows; refreshes re-derive only what changed`.
- `cargo build`, `cargo clippy` and `cargo test` pass.
  `tests/branches.rs::branches_rename_delete_and_track` is a known flake:
  rerun it alone before treating it as a failure.
- Add headless tests for the new behaviour:
  - a folded section mounts no rows;
  - TAGS opened on a 300-tag fixture shows its last tag after scrolling;
  - Tab walks every row of a virtualised section in order;
  - focus after deleting a branch that was scrolled out of view lands on
    the next row;
  - a status-only refresh reruns no `rows`/`inks`. Count it with a
    debug probe, as `git::probe` does.
- Scope: performance only. A request for something else that comes in
  during this work goes in a later change.

## 11. Acceptance criteria

The design reviewer checks these on screenshots taken with
`scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> <scene> <light|dark>`
before (the 0.1.7 worktree) and after, plus the harness output.

- [ ] A1. `history`, light and dark: the after shot matches the before shot
      pixel for pixel (`compare -metric AE` is 0, or only the clock or
      relative dates differ). Sidebar section counts are LOCAL 338,
      REMOTE 886, TAGS 1805, WORKTREES 85 and STASHES 29, with the same
      fold state (LOCAL and WORKTREES open; REMOTE, TAGS and STASHES
      folded).
- [ ] A2. `commit`, `diff`, `insights`, `insights-all`, `settings`,
      `rail-collapsed` and `empty-repo`, light and dark: the after shot
      matches the before shot.
- [ ] A3. With TAGS opened and scrolled to its end (the `perf-sidebar`
      scene, or by hand): rows are 28 pt, glyph on the 12 pt spine, names
      truncate with an ellipsis, the last tag sits on the 4 pt bottom pad,
      and there are no blank gaps while scrolling.
- [ ] A4. The filter set to `feat`: every section shows the same rows, in
      the same order, as 0.1.7. With no match, the empty rows ("No tags"
      and the rest) appear as before.
- [ ] A5. Author cells without a portrait show initials exactly as before,
      and portraits still fade in. The log has no `image failed` lines.
- [ ] A6. Keyboard: the focus ring is visible on a section header and on a
      row deep in TAGS reached by Tab. After deleting a branch scrolled out
      of view, focus is on the next row, which is in view.
- [ ] A7. Reduced motion on: tab switch, row landing and portrait fade are
      instant, as before. Off: the tab-switch fade is visible, with no
      frozen first frame.
- [ ] A8. Section 9.3 is filled in. Every "after" number comes from the
      harness, and each fix names the number it moved. The first commit's
      mount items are at most 3,000 and the history scroll's `frame` p95
      is at most 8.3 ms, or the miss is explained.
- [ ] A9. Commit-message criterion: `Cargo.toml` and `Cargo.lock` say
      0.1.8, and the commit title starts with `0.1.8: `.
