# The chosen branch on the left: a lead lane that follows the sidebar

Amends `docs/design/head-lane.md` (lane 0 is HEAD's) and, through it,
`graph-bands.md`, `stash-graph.md` and `worktree-wip.md` §2.3. Builds on
`sidebar-tree-and-accent-selection.md` (0.1.51: a selected sidebar row takes
the repository's accent) and `branch-solo.md` (a soloed branch's lane 0).

Code it touches: `src/graph.rs` (`layout_kinds`, `layout_wips`: `head` is
renamed `lead`), `src/store.rs` (`rows`, `step_back`, a new
`Store::select_branch`, the refresh's clean-up), `src/store/narrow.rs` (or
`store.rs`: the `lead` memo), `src/shell/sidebar.rs` (LOCAL, REMOTE, TAGS,
worktree and stash rows' presses), `src/shell/history.rs` (the band's colour
transition), `src/git.rs` (`probe`), `src/shell/scene.rs` (three scenes).

No `theme.json` or `src/ui` change.

## 1. Goal

When the user picks a branch in the sidebar (a LOCAL or REMOTE row, or a
worktree), that branch's line, its tip and its first parents, moves to the
leftmost lane of the history, where HEAD's line sits today. The user reads
the branch they chose down the left edge of the graph instead of hunting for
it among dozens of lanes. With no branch chosen, HEAD leads lane 0 as before.

Today, on crepe (312 local and 1,003 remote branches), choosing
`backup/DEV-7157-20261224` selects its tip and scrolls to it, but its node
sits so far right that the graph column clips it: the row is selected and its
band lit, yet the line itself is not on screen.

## 2. How the design serves the five principles

| Principle | How |
|---|---|
| Clean, light, open, fast | Nothing new is drawn: no badge, no toggle, no extra row. The re-layout reuses the commits already read (no git process, no snapshot read) and costs one layout pass, budgeted under 8 ms at crepe's full history (§9), so a press answers in the same frame as its selection. |
| Celebrate typography | No new type. The chosen branch's name stays where it is, in its sidebar row (Body, the accent ink while selected) and in its ref chip on its tip; position in the graph, not a label, says "this line is the one you chose". |
| Alive in motion | The press keeps its existing motion: the sidebar fill, the history's seek glide to the tip, the selection band. The lanes themselves swap in the same frame, deliberately not animated (§8): the eye is on the row being revealed, and lines sliding sideways across thirty rows would compete with it. |
| Content, not chrome | The history is the indicator. The chosen line on the left, an empty lane 0 above its tip, its chip at the tip: the graph says what is leading. No chrome is added to tell it. |
| Authentically digital | Flat lane colours from the existing `lane-0` to `lane-7` palette, one accent (the repository's, on the sidebar row), no shadows, no gradients, nothing new to paint. |

## 3. Behaviour

### 3.1 The lead

The graph keeps lane 0 for one commit's first-parent line, its **lead**
(head-lane.md §3, with `head` renamed `lead`; the algorithm is unchanged).
The lead is, in order:

1. While a branch is **soloed**: the soloed history's first row, as today
   (branch-solo.md). A pin (below) is kept but has no effect until solo is
   left.
2. Else, while a **pin** is set and its tip is among the loaded rows: the
   pin's tip.
3. Else **HEAD's commit**, with today's rule: reserved while it may be on a
   page not yet loaded (`more`), else only when listed.

The pin's tip that is not loaded yet (an old remote branch) does not reserve
lane 0: HEAD keeps it until the page holding the tip lands. That page lands
because the press asked for it (`select_and_reveal` loads pages to the tip),
so the one re-layout coincides with the scroll to the tip.

### 3.2 The pin

A pin is the branch the user chose in the sidebar: `Pin::Local(name)`,
`Pin::Remote(name)` or `Pin::Commit(id)`, per repository tab, held by the
`Store` (a `Signal<Option<Pin>>`), not saved across launches. A branch pin
follows the branch's **name**: a commit, pull or fetch that moves the branch
moves the lead with it.

**Set** (one new entry point, `Store::select_branch(pin, target)`, which sets
the pin and calls `select_and_reveal(target)` in one `batch`, so the lanes,
the selection and the scroll start in the same frame):

| Sidebar press (pointer, or Space / Return on the focused row) | Pin |
|---|---|
| LOCAL row | `Local(name)`, HEAD's own branch row too (same layout; a checkout whose read has not landed yet keeps the branch chosen) |
| REMOTE row | `Remote(name)` |
| Worktree row, on a branch | `Local(branch)`; the current worktree's row: `None` |
| Worktree row, detached | `Commit(its HEAD id)` |
| TAGS row | `None` (a tag is not a line; its commit is shown on whatever line holds it) |
| Stashes row | `None` |

Moving the keyboard focus with ↑ ↓ ← → in the sidebar sets nothing: only a
press does, so walking 300 branches does not re-lay out the graph per step.

**Kept** while the user works inside the history: pressing a row, the arrow
keys, the search's seek, ⌘K "Go to commit", a parent link in the details,
Insights' links, the WIP row's press. Rule: *nothing done inside the history
moves its lanes.* The sidebar row loses its accent fill when another commit
is selected (its selection is the selected commit, as today); the line stays
on the left until the user chooses otherwise.

**Cleared** (lead back to HEAD):

- Escape: in `Store::step_back`, the step that clears the selection
  (`select(None)`) also clears the pin, in the same batch; with nothing
  selected and a pin left, Escape clears the pin as the last step.
  (`Store::select(None)` itself does not clear it: the WIP row's press calls
  it.)
- A sidebar press that pins `None` (table above).
- HEAD changes branch: `Snapshot::head` (the branch name) changes, or HEAD
  detaches or attaches. A checkout says "this is my line now", so HEAD leads
  again (head-lane.md §1). A new commit on HEAD's branch changes only
  `head_id` and keeps the pin.
- The pinned branch is gone after a read (deleted, pruned by a fetch); a
  `Commit` pin whose commit is no longer listed and `more` is false.
- Renaming the pinned branch from its menu moves the pin to the new name
  (no re-layout: the tip is the same commit).

### 3.3 What does not change

- **Row order.** Only lanes move; every row keeps its place in the list, so
  the scroll position, the selection, the keyboard cursor and VoiceOver's
  reading order are unaffected.
- **HEAD ring**: stays on HEAD's node, in whatever lane HEAD's line now takes.
  The toolbar's `develop` subtitle and the LOCAL current-branch dot are HEAD's,
  as today.
- **Ref chips and ref lines**: drawn to the node's new lane, as for any
  layout.
- **Colours**:
  - *Branch* mode follows names (graph-colors.md §2.3): every branch keeps
    its hue before and after a pin. This is the mode to verify "nothing
    recolours".
  - *Author* mode: unchanged by construction.
  - *Depth* mode (default) colours by lane, so the pinned line becomes
    `lane-0` and lines that shift take their new lane's colour, exactly as a
    checkout does today. Bands, chips, node rings and strokes change in the
    same frame (§8).
- **Stashes**: a stash on HEAD's commit opens a lane beside HEAD's line and
  turns in dashed, wherever HEAD's lane is.
- **Other worktrees' WIP rows**: `layout_wips` keeps lane 0 for the lead's
  line, so a WIP above the lead's row is not fitted onto lane 0 (as for HEAD
  today).
- **The current worktree's WIP row**: its dashed line runs to HEAD's node
  when HEAD's lane is clear above it (`wip_clear`); with HEAD off lane 0 and
  another line passing through HEAD's lane above it, it falls back as it does
  today when the line cannot reach (no line crosses another).
- **Search**: it lights matches in place (search-highlight.md); the lanes
  are the pinned layout's. Limited results drawn as one-lane marks
  (`Row::mark_only`) are unchanged.
- **Solo**: the soloed tip leads; leaving solo brings the pin back if one is
  set.
- **Graph width**: `lanes` can grow by one (an empty lane 0 above an old tip);
  the column's width follows its existing rule, no animation.

## 4. Layout

Nothing is added; the layout is the graph's own (`t::graph`):

- Lane 0's centre is 21 pt from the graph column's leading edge
  (`INSET` 10 + `PITCH` 22 / 2). The pinned tip's node (20 pt avatar disc)
  sits there, its left edge 11 pt in.
- Lanes keep their 22 pt pitch; the lines that were left of the pinned line
  move one lane right each; lanes beyond the column's width clip, as today
  (graph-bands.md §2.1).
- Above the pinned tip lane 0 is empty (reserved, no stroke): the history
  above starts one lane in. This is head-lane's rule, and it marks where the
  chosen line begins.
- The row band of the selected tip starts at its node, now at lane 0, so the
  band spans nearly the whole graph column; its 3 pt bar at the graph's
  trailing edge is unchanged.
- The sidebar row is unchanged: the 0.1.51 `sidebar_selected` fill and ink
  while its tip is selected.

## 5. Components

Existing only:

- `ui::controls::sidebar_leaf_bound` / `row_of_sidebar` (LOCAL, REMOTE, TAGS,
  worktree rows): unchanged; their `on_press` closures call
  `Store::select_branch` (LOCAL, REMOTE, worktree) or clear the pin and select
  (TAGS, stashes).
- The history's row canvas (`history::paint`), `graph_avatar_dot`, the band
  and ref chips: unchanged, fed by the new rows.

No new control or variant. States of the sidebar rows (rest, hover, pressed,
focused, disabled, selected) stay as specified in
sidebar-tree-and-accent-selection.md §3.2. There is deliberately no "pinned"
state on the sidebar row (§2, Content not chrome): the graph shows it.

## 6. Tokens

Uses, unchanged: `lane-0` … `lane-7` (strokes, rings, chips, bands via
`t::lane`, `t::lane_band`, `t::lane_tint`), `sidebar_selected`,
`sidebar_selected_foreground`, the repository accent. No new token, no raw
colour.

## 7. States

| State | What the user sees |
|---|---|
| No pin | Exactly today's graph: HEAD's line in lane 0. |
| Pin on HEAD's branch | Looks the same as no pin (the press stores the branch; the lead is HEAD's line either way). |
| Pin on another branch, tip loaded | The branch's tip and first parents in lane 0; HEAD's line one or more lanes right; lane 0 empty above the tip. |
| Tip on a page not loaded (old remote branch) | Rows keep HEAD's layout while pages load to the tip (the existing reveal; "Loading…" only past `REVEAL_DELAY`); when the tip's page lands, one re-layout and the seek to the tip. |
| Pinned branch deleted, pruned, or HEAD switches branch | The next read lays out with HEAD leading; the selection follows today's rules. |
| Error (a read fails) | The last layout stays; the error bar as today. A pin is only cleared by a successful read that lacks its branch. |
| Long names | Nothing new is labelled. Chips truncate as today. |
| Many items (crepe: 27,958 commits, 1,315 branches) | One layout pass per lead change, no git process (§9). Lanes past the column clip; the chosen line is never clipped because it is lane 0. |
| Branch colours = Depth | The pinned line takes `lane-0`; others recolour by their new lane (as after a checkout). |
| Keyboard focus | Unchanged. Focus stays on the pressed sidebar row; ↑ ↓ move focus without pinning; the history's cursor is the selected row. |
| Reduced motion | The seek is a jump, the band appears at once; the re-layout is instant either way. |
| Soloed | The solo tip leads; sidebar presses still set the pin, which applies after leaving solo. |

## 8. Keyboard and accessibility

- **Pin**: Space or Return on a focused LOCAL / REMOTE / worktree row (its
  press), or a click. Double-click still checks out (which then clears the
  pin, HEAD now being that branch).
- **Unpin**: Escape (step_back: after the selection, or alone when nothing is
  selected); pressing HEAD's branch row, a tag or a stash in the sidebar;
  checking out.
- No new shortcut, no new tab stop.
- **Accessible names**: unchanged. The graph canvas, the node and the band are
  `accessibility_elements_hidden`; row labels already say the refs on each
  commit. The reading order of the history does not change (only lanes do),
  so nothing is announced.

## 9. Performance

What a lead change runs, on the engine thread: the `lead` memo (one scan of
the loaded commits for the tip, string compares), `rows` (`layout_wips`),
`inks` when Colors is Branch or Author, and the mounted rows' `RowInfo`.
It runs **no git process and no `Snapshot` read**: the pin's tip is taken from
`narrow.local` / `narrow.remote` / `narrow.worktrees`, the commits from
`narrow.commits` / `woven`.

`rows` must depend on the resolved lead **id** (a `Memo<Option<String>>`),
never on the pin or the selection directly, so:

- a press that resolves to the same lead (HEAD's branch, a pin re-pressed)
  re-runs nothing;
- selecting commits inside the history re-runs nothing (`graph_runs_of`
  unchanged);
- a refresh that does not move the pinned tip re-runs nothing (perf-pass P3
  holds).

Baseline (head-lane.md §6, release, crepe): `layout_wips` 0.27–0.31 ms at
2,000 commits, 1.47–1.82 ms at ~26,600.

**Budget**: lead resolve + `rows` + `inks` ≤ 8 ms on crepe with every page
loaded, release build; the frame that applies the press ≤ 16 ms of main-thread
cost beyond what the same `select_and_reveal` costs without a pin.

**The implementer measures and records** in head-lane.md §6 (or this file):
a table of lead change on crepe at 2,000 and all commits, Colors = Depth and
Branch, best of 40, three runs: lead resolve, `rows`, `inks` (ms), plus
`probe::loads_of` and `probe::graph_runs_of` before / after one press (loads
+0, graph runs +1).

### 9.1 Measured

On `/Users/biscuit/git/cookieplace/crepe` (release build with debug
assertions on, so the probe compiles; best of 40, three runs; the pin is
`backup/DEV-7157-20261224`, whose tip is row 1,927 of the first page and
row 2,072 of all; the lead resolve is the worst case, a scan for a tip and
for a commit that is the last row). Run with
`GITHAGO_BENCH_REPO=<crepe> cargo test --release --lib lead_change_cost -- --ignored --nocapture`
(`graph::tests::lead_change_cost`).

| commits | lead resolve | `rows` (`layout_wips`) | `inks`, Depth | `inks`, Branch | total (Branch) |
|---|---|---|---|---|---|
| 2,000 | 0.005 ms | 0.43-0.45 ms | 0 | 0.19-0.20 ms | 0.65 ms |
| 27,956 (all) | 0.039-0.044 ms | 2.06-2.34 ms | 0 | 2.26-2.38 ms | 4.8 ms at worst |

`rows` with the pinned lead and with HEAD's differ by under 4 % (2.06 vs
2.09 ms, 0.43 vs 0.43 ms): the lead costs the same wherever it is. Worst
case 4.8 ms, inside the 8 ms budget. Depth recolours nothing in `inks`
(it is the lane).

Per press, `tests/branch_lead.rs`: `probe::loads_of` +0, `probe::graph_runs_of`
+1 (a history press: +0).

## 10. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Sidebar row press → its selected fill and ink | existing (`row_of_sidebar`) | unchanged | unchanged |
| Lanes re-laid out (pin set, cleared, or the tip's page landing) | **none**: the rows' canvases redraw in the same frame | 0 | 0 | 
| Band, chip, node ring colour changed *by a re-layout* (Depth mode) | **none**: the band's `transition_colors` (FAST) is skipped for a change whose cause is a lead change, so strokes and fills change together; nothing trails | 0 | 0 |
| History scrolls to the pinned tip | existing seek (`SEEK` 180 / `SEEK_NEAR` 120, ease-out) | unchanged | jump |
| Selection band arrives on the tip row | existing `transition_colors`, `FAST` 180 ms ease-out, unless the row's lane moved in that same frame (a tip row already in view when the lead changes): then the band arrives with the lanes, 0, by the row above | `FAST`, or 0 when its lane moved | 0 |
| Escape unpins | lanes: none (as above); the band leaves with its existing FAST fade | | 0 |
| Graph column width changes by a lane | none (existing rule) | 0 | 0 |

Why the lanes do not animate: a lane change moves every stroke in view at
once, in different directions, and the canvases are drawn per row; a tween
would mean drawing two layouts per row for 180 ms while the list also
glides to the tip. The change the user asked for, and is looking at, is the
row arriving under the pointer of the seek; an instant swap in the same frame
as the selection reads as part of that one movement, as a checkout already
does today. The band's `duration` is a closure that returns 0 in a style
run where the row's lane or ink (`at`) changed and the layout count
(`Store::layouts`, bumped by the `rows` memo) moved since the last run, else
`FAST` (`row_band` in src/shell/history.rs; specs/BandEase.tla). So a tip
row already in view when the lead changes gets its selection band in the
same frame as its new lane, with no fade: the press changes the selection
and the lead in one batch, and both land in that one run. A later selection
change on any row runs the style again with `at` unchanged and eases
(`FAST`): nsh resolves every bound part of a style in one render effect, so
the duration closure runs again whenever the colour does.

## 11. Tests

- **`src/graph.rs` unit tests** (alongside the head-lane ones):
  - `main` (HEAD) and `topic` diverging after `base`, `main` newest first:
    `layout_kinds(…, Some(topic_tip))` puts every row of `topic`'s first-parent
    chain on lane 0 and `main`'s tip on lane ≥ 1; lane 0 is in no row's `top`
    or `bottom` above `topic`'s tip.
  - The same list with `Some(main_tip)` (unpinned: HEAD) puts `main` back on
    lane 0, as today's test does.
  - `layout_wips` with a WIP row above the lead's row does not fit it onto
    lane 0.
- **Headless integration test** (`tests/branch_lead.rs`, macOS idiom, like
  `tests/branch_solo.rs`): a fixture with `main` (HEAD, two commits) and
  `topic` (two newer commits) after `Base`.
  1. At start, `main`'s tip is on lane 0 and `topic`'s on lane 1.
  2. Click the LOCAL row `topic`: `topic`'s tip and `Topic one` are on lane 0,
     `main`'s tip on lane 1; `probe::loads_of` unchanged; `graph_runs_of` +1.
  3. Click `Main two`'s history row: lanes unchanged (`graph_runs_of` +0).
  4. Escape (until the selection and pin clear): `main` is back on lane 0.
  The lanes are read through a new debug-only probe,
  `git::probe::lanes_of(dir) -> Vec<(String, u8)>` (each listed id and its
  lane, recorded where `rows` runs, next to `graph_ran`). Step 2 fails
  without the feature.
- Full suite as usual; timing-sensitive tests (`sidebar_virtual`,
  `index_lock`, `row_focus`, `history_columns`, `branches`) re-run alone when
  they fail under load.

## 12. Scenes for review

Add to `src/shell/scene.rs`:

- `branch-lead`: as `sidebar-tree` (opens `backup/`, its first branch), but
  through `Store::select_branch(Pin::Local(..))`, the path a press takes.
- `branch-lead-remote`: the first REMOTE branch whose tip is not on HEAD's
  first-parent line, via `Pin::Remote`.
- `branch-lead-cleared`: `branch-lead`, then `step_back` until the pin is
  cleared.

`sidebar-tree` stays as it is (a selection without a pin) for comparison.

## 13. Release

`Cargo.toml` 0.1.55; commit title `0.1.55: the branch chosen in the sidebar
leads the graph's left lane`; push to `main`. Update head-lane.md §1 and the
doc comments of `layout_kinds` / `layout_wips` / `rows` (`head` → `lead`, a
pointer here). Afterwards remove build leftovers (a worktree's `target/`, any
separate `CARGO_TARGET_DIR`, `target/*/incremental`), keeping `target/debug`
and `target/release`.

## 14. Acceptance criteria

Screenshots on crepe, light and dark, at the default Colors (Depth) unless
stated:

- [ ] `sidebar-tree` (no pin) looks as before 0.1.55: `develop`'s line in
      lane 0, the selected backup branch's node clipped or far right.
- [ ] `branch-lead`: the selected branch's tip node is the first node from
      the graph column's leading edge (centre 21 pt in), its row band runs
      from that node to the bar, and its first parents continue down lane 0.
- [ ] `branch-lead`: lane 0 is empty in every row above the tip; no stroke is
      drawn there.
- [ ] `branch-lead`: the LOCAL row has the 0.1.51 accent fill and ink; no new
      badge, icon, border or label appears anywhere (sidebar, header, graph).
- [ ] `branch-lead`: HEAD's commit still has its ring, now off lane 0;
      `develop`'s chip and the toolbar's `develop` subtitle are unchanged.
- [ ] `branch-lead` with Colors = Branch: each branch's hue matches the same
      branch's hue in `sidebar-tree` with Colors = Branch.
- [ ] `branch-lead-remote`: the remote branch's tip leads lane 0, its chip a
      remote chip (cloud glyph) at the tip.
- [ ] `branch-lead-cleared`: identical lanes to `sidebar-tree`'s HEAD layout.
- [ ] `worktree-wip` and `stash` scenes are unchanged from 0.1.54 (no pin).
- [ ] No line crosses a node or another line's node in any of the above; no
      gradient, shadow or new colour outside the `lane-*` palette.
- [ ] `tests/branch_lead.rs` passes and fails with the lead fixed to HEAD;
      the `graph.rs` unit tests pass.
- [ ] The measurement table (§9) is in the docs, within budget, with
      `loads_of` +0 per press.
- [ ] With Reduce Motion on, a press jumps to the tip with no glide and the
      lanes swap at once; with it off, the band's colour does not ease while
      the strokes jump (one frame, all together).

## 15. The lead's faint line (0.1.56)

Asked after 0.1.55: when the pinned branch's tip sits below the top of the
history, the eye has to find where the line it chose begins. Lane 0 above
the tip is empty (§4), so nothing leads the eye down to it. 0.1.56 draws a
**faint line** in lane 0 from the top of the graph down to the tip's node.

- **Whose**: whatever leads lane 0 (§3.1): the pinned branch, the soloed
  tip, or HEAD when nothing is pinned. HEAD's tip below newer commits
  (another branch committed to more recently, a detached HEAD behind
  `origin/main`) has the same empty lane 0 above it, so the same line
  helps there; drawing it only for a pin would make the two layouts read
  differently for no reason.
- **Look**: solid, `graph::LINE` wide (the lanes' width), in the lead's ink
  (`ink.of(Above(0))`: the tip's colour in every Colors mode) at
  `t::LANE_GHOST` = (0.30 light, 0.35 dark) opacity, through
  `t::lane_ghost(i)`. Solid, not dashed: a dashed connector already means a
  stash or a work in progress (stash-graph.md, worktree-wip.md), and the
  faint line is the lead's own line to come, only quieter than any drawn
  lane. Dark takes a touch more, as the bands do, because the same alpha
  over `background` reads fainter there.
- **Where**: in lane 0 of every row above the tip, from the first row's top
  edge (it runs off the top of the graph) down to the tip node's edge, as
  every line stops at a node. It is the first of the row's lanes painted;
  a ref line stays under it as under any lane.
- **Not drawn**:
  - when the lead is the first row (nothing above it);
  - when the lead is not listed (its page not loaded, or narrowed or
    filtered out): no tip, no line;
  - where lane 0 already carries the real line: a merge above that forks
    into the lead's commit runs the lead's line down lane 0 from its own
    row (head-lane.md §3), so the faint line ends where that merge's curve
    turns down lane 0, and nothing extra is drawn below it;
  - in a WIP row (another worktree's) that sits on lane 0 (only possible
    below the tip);
  - where the current worktree's dashed WIP line runs down lane 0 to HEAD
    (HEAD leading, stashes above it): the dashed line already leads the eye
    there, so the faint one is not doubled. With a pin on another branch the
    work in progress sits in HEAD's lane, and the faint line runs on up
    through its row to the top.
  - in limited search results (`Row::mark_only`), which have no lines.
- **Layout**: `graph::Row::lead_ghost`, set by `layout_kinds` (a row laid
  out while lane 0 is still reserved, unless it is the first row and the
  lead's line begins there; cleared on every row when the lead is never
  reached) and by `layout_wips` for WIP rows above such a row. One pass,
  O(rows), no new allocation. It changes no lane, mask, width, band, hit
  area or the selected band: `graph::ghost(row, g)` turns the flag into the
  one segment the row canvas strokes. In Branch and Author colours, `inks`
  writes the lead's ink into lane 0's "above" slot of those rows, which no
  other stroke reads there (lane 0 enters none of them).
- **Tests**: `graph.rs` (`the_faint_line_*`, `no_faint_line_*`), and
  `tests/branch_lead.rs`, `a_faint_line_leads_down_to_a_tip_below_the_top`
  (via `probe::lead_ghosts_of`).
