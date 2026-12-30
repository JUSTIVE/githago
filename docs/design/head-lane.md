# The current branch on the left: HEAD's lane

Amends `docs/design/graph-bands.md` and `docs/design/stash-graph.md`
(lane assignment) and `docs/design/worktree-wip.md` (§2.3, fitting a WIP
row). Code: `src/graph.rs` (`layout_kinds`, `layout_wips`),
`src/store.rs` (`rows`), `src/store/narrow.rs` (`Narrow::head_id`).

## 1. What

The commit HEAD is at, and its first parents down to the root (or the
last loaded row), always sit in the leftmost lane, lane 0, as in Fork or
GitKraken. Other branches take lanes to its right. Checking out another
branch (or detaching HEAD) lays the graph out again with the new current
line on the left.

Amended by `branch-lead-lane.md` (0.1.55): `head` is now the `lead`, which
is HEAD's commit unless a branch is chosen in the sidebar, whose tip then
leads lane 0 instead. Everything below holds for the lead.

## 2. Why

Before, `layout_kinds` gave each new line the lowest free lane in list
order, so the newest branch tip took lane 0. With HEAD on a feature branch
while main had newer commits, main ran down the left and the branch the
user works on was pushed right, its column moving as other branches got
commits. The current branch is the line the user reads most; it now has a
fixed place.

## 3. How lanes are assigned

`layout_kinds(commits, head)` walks the rows newest first, as before; each
lane holds the id of the commit it waits for. With `head` given:

- Lane 0 starts out waiting for HEAD's commit. `free_slot` and `nth_free`
  take only empty lanes, so no commit or stash above HEAD's row takes it.
- Lane 0 is *reserved*: until HEAD's row, it is left out of every row's `top`
  and `bottom` mask, so no line is drawn in it (it is empty above HEAD).
  Since 0.1.56 a faint line runs there instead, from the top of the graph to
  the lead's tip (HEAD's, or a pinned branch's): see branch-lead-lane.md
  §15.
- At HEAD's row the commit takes the lowest lane waiting for it, lane 0;
  lanes of children above that also waited for it merge in from the right.
  From then on lane 0 waits for the first parent, which again takes it, and
  so on down: HEAD's first-parent chain is lane 0 with no extra bookkeeping
  (topological order puts each child before its parents).
- A merge above HEAD whose second parent is HEAD's commit forks into lane 0
  (the lane already waiting for that commit): the reservation ends there and the
  line runs down lane 0 into HEAD's node.
- Below the root of HEAD's chain lane 0 is free again, for unrelated
  histories.

`layout_wips` passes `head` through and, for other worktrees' WIP rows
above HEAD's row, does not fit one onto lane 0 as "the empty lane left of
its commit" (it falls back to the commit's own lane, as when both
neighbours are taken).

`head: None` lays out exactly as before.

## 4. Edge cases

- **Detached HEAD**: `Snapshot::head_id` is set when detached too; its
  commit chain is pinned the same way.
- **Unborn / no HEAD**: `head_id` is `None`; nothing changes.
- **Work in progress**: the current worktree's WIP row draws its dashed
  line down HEAD's lane (`history::wip_head`); HEAD is lane 0 and nothing
  above uses lane 0, so the WIP sits on lane 0 and the line reaches HEAD.
- **Paging**: the history is laid out again from all loaded rows on each
  page. When HEAD's commit is on a page not loaded yet (`more`), lane 0 is
  still reserved, so the rows already shown keep their lanes when its page
  lands. When the history is complete and HEAD is not among the rows
  (should not happen: the log lists `HEAD`), nothing is reserved.
- **Search results** (not limited): lane 0 is reserved only when the results
  list HEAD's commit; limited results are one-lane marks, unchanged.
- **Checkout**: `Narrow::head_id` is a memo of `Snapshot::head_id`; a
  checkout changes it (and the refs of the commits), so `rows` runs again.
  A status-only refresh changes neither, so the graph does not run again
  (docs/design/perf-pass.md, P3).
- **Stashes**: a stash on HEAD's commit sees lane 0 waiting for its base,
  so it opens the next free lane and turns in at HEAD's node, dashed.

## 5. Colours

Depth colours by lane: lane 0, the current branch, is `lane-0`. Branch
colours follow names, not lanes (graph-colors.md): HEAD's line on lane 0
is drawn in its branch's hue, the trunk keeps `lane-0` to its right, and
below the fork point the best-ranking strand (the trunk) carries on in
lane 0, as before.

## 6. Cost

One more bitmask `&` per row and no extra pass: the chain is followed by
the lane itself. `rows` also scans the listed ids once for HEAD's
(string compares, under the layout's own cost).

Measured on `/Users/biscuit/git/cookieplace/crepe` (release, best of 40,
three runs, `layout_wips` before and after in one binary, HEAD on
`develop`):

| commits | session | before | after |
|---|---|---|---|
| 2,000 (first page) | 1 | 0.31 ms | 0.29 ms |
| 2,000 (first page) | 2 | 0.27 ms | 0.30 ms |
| ~26,600 (all) | 1 | 1.72-1.82 ms | 1.72-1.73 ms |
| ~26,600 (all) | 2 | 1.47 ms | 1.57-1.58 ms |

Within run-to-run noise (session 2 is up to 7% slower, session 1 up to
5% faster); the same order, well under a frame. Width is unchanged (64, the
cap, in both).

## 7. Not done

- `specs/StashLanes.tla` and `specs/StashReach.tla` model `layout_kinds`
  without a reserved lane 0 (`head: None`); they stay true for that case but do
  not cover the reservation.
