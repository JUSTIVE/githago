# Other worktrees' work in progress in the history graph

Amends `docs/design/stash-graph.md` (the weave, §2.1; the row, §2.2) and
`docs/design/graph-bands.md` (nodes, §2.2; bands, §2.4). Code it touches:
`src/git.rs` (`Worktree`, `parse_worktrees`, `weave_stashes`, `Commit`),
`src/graph.rs` (`layout_kinds`, `Row`), `src/store.rs` (`rows`,
`with_listed`, `select_row`, `step_selection`, `refresh_focusing`),
`src/shell/history.rs` (`row_info`, `paint`, `paint_wip`, `commit_row`,
`row_band`, `row_bar`, `chips_view`), `src/ui/controls.rs` (`RefKind`,
`chip_body`), `src/settings.rs`, `src/shell/settings.rs` (`appearance`),
`src/shell/scene.rs`, `scripts/shot.sh`.

### Revision 2 (2026-12-14): what changed since the first build

The first build (uncommitted on `main`: `tests/history_worktree.rs`,
`specs/WorktreePass*.tla`) is the base; this revision fixes what review
found in it. Nothing here adds a token or a control.

| # | Severity | Defect | Fixed by |
|---|---|---|---|
| R1 | major | A WIP row was laid out by the stash rule, which opens a **new lane outside** the lanes in use. On crepe the WIP's ring and connector fall past the graph column's edge: the row shows its band, chip and summary but **no node and no line** (seen at 1440 × 900 in both appearances: the first WIP row, chip `dev-…`, 7 changes, above `[FE] [DEV-7000] 신고 대상 칩…`). | §2.3, rewritten: the WIP takes the empty lane **right next to its HEAD commit's lane**, or else the HEAD commit's own lane. It never opens a lane. |
| R2 | major | `git::read_worktree_wips_with` gives the 4× first-read limit to every worktree missing from `previous`, but `previous` holds only worktrees **with changes**: every clean worktree is "never read" on every pass and gets 20 s each time. | §2.6 "Per worktree": the 4× is for a path no earlier pass of this tab read, clean or not. |
| R3 | minor | A pass that lands after its key was cleared (the candidates went away meanwhile, `specs/WorktreePassGone.tla`) still writes its stale `found` into `wips` and `fresh_wips`. | §2.6 "Landing". |
| R4 | minor | With no candidates and no pass running, `WipPass.key` and `started` stay, so a worktree that comes back at the same HEAD within 30 s gets no pass and no row (`specs/WorktreePassReturn.tla`, `EmptyKeyAlways`). | §2.6 "When there are no candidates". |

## 1. Goal

When another worktree of the open repository has uncommitted changes, the
history shows that work as a row of its own, directly above the commit the
worktree is on and branching off it, with an **Open worktree** button. The
user sees at a glance where unfinished work is waiting across their
worktrees (crepe has 83), and opens one in githago with one press.

The current worktree is left out: its own changes are already the
"Work in progress" row at the top. A worktree with no changes draws nothing.

### The reference (described; the user's image is not copied here)

- A WIP row branches off the worktree's HEAD commit and sits directly above
  that commit's row.
- Its node is a dashed/hollow circle, the same look as the current
  repository's Work in progress node.
- The row carries the band of the HEAD commit's lane colour.
- Its text, left to right: `// WIP` (dim italic), a pencil and the number of
  changed files, `on <short sha of HEAD>` (dim italic), and a small
  `Open Worktree` button.

### Before

`scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> history light|dark`
could not take a picture on the machine this brief was written on: every
attempt printed `could not create image from window` (no screen-recording
permission for the session), and **left the launched githago running**. That
is the `shot.sh` defect fixed in §9. Shoot the before pictures in both
appearances before building, once §9 is in.

What the code shows today: the history's first row is the current
worktree's Work in progress (`wip_row`, a hollow 26 pt muted ring, a dashed
line down to HEAD, no band). Stashes are woven rows with a dashed muted
ring and a neutral band. Other worktrees show only in the sidebar's
WORKTREES section (pressing a row there scrolls to its branch's commit; its
context menu has **Open in new tab**, `workspace().open(path)`).

Measured on crepe (2026-12-14): 83 worktrees, 3 with changes besides
crepe itself (`pjm-3408` with 26 entries, `dev-6511-capture` with 2,
`.claude/worktrees/sad-easley-372940` with 3). A serial `git status` over
all 83 took 14.9 s (about 180 ms each), which is why §2.6 bounds it.
`pjm-3408`'s HEAD is row 591 of the first page; the other two HEADs are rows 2113
and 2633 in `--topo-order`, so they appear only once the second page
loads (§5).

**Before revision 2** (the first build, `worktree-wip` scene, 1440 × 900,
shot during the first build's review; on 2026-12-14 `shot.sh` again
failed with `could not create image from window` and left nothing
running, the §9 trap works): in both appearances the first WIP row shows
its band in the HEAD commit's colour, the `dev-…` chip, `// WIP ✎ 7` and
**Open worktree**, but **no ring and no connector** anywhere in the graph
column. The row's lane lies past the column's right edge. The HEAD
commit's row below looks like any commit, with nothing turning into it.
After revision 2 the ring sits one lane right (or left) of that commit's
node, inside the column.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | A worktree WIP row is the same 34 pt row as any other, with no header, group or box, and it adds no lane: the graph stays as narrow as the commits make it (§2.3). Nothing waits: the history paints from its own read as now, and the worktrees' status is read afterwards off the engine thread, four at a time, each with a time limit, at most once per 30 s unless the user refreshes (§2.6). A worktree with no changes costs a row of nothing. |
| **Celebrate typography** | The row is told by type alone: `// WIP` in Body italic, `on 615da51` in Meta italic, both in `muted_foreground`. Italic is the only new treatment and it means one thing: "not a commit yet". Sizes come from the ramp (14 and 12); there is no new size or weight. |
| **Alive in motion** | Rows that arrive with a status pass fade in where they land; the button presses with the shared 0.97 scale; opening the worktree moves the rail's selection to its tab (existing). Reduced motion makes each instant (§7). |
| **Content, not chrome** | The unfinished work is content, so it lives in the history one lane beside the commit it grew from, not in a panel or a lane of its own at the edge. Its only control is one 18 pt button; the worktree's name is a ref chip like any branch's. No new icon besides the existing Pencil and Worktree glyphs. |
| **Authentically digital** | A flat hollow ring, a flat dashed connector at whole pixels (`graph::DASH`), the lane band's flat translucent fill, a flat `secondary` button. No shadow, gradient or bevel is added (the graph's existing edge shadow is untouched). |

---

## 2. Layout

Points at 100 % zoom throughout; every size follows the zoom as the rest of
the row does (`zpx`, `graph_scale`).

### 2.1 Which worktrees

From `git worktree list --porcelain` (already read with every snapshot):

- `Worktree` gains `head: Option<String>` (the `HEAD <sha>` line),
  `bare: bool` (`bare` line) and `prunable: bool` (`prunable` line).
- A worktree is a **candidate** when it is not bare, not prunable, has a
  `head`, its folder exists, and its path is not the current snapshot's
  `root` (compare canonical paths, so a symlinked path still matches). When
  the current tab *is* a linked worktree, the main worktree is a candidate
  like any other.
- A candidate gets a row when its status pass (§2.6) counted at least one
  change.

### 2.2 Where a worktree WIP row sits (the weave)

`git::weave_worktrees(listed: Vec<Commit>, wips: &[WorktreeWip]) -> Vec<Commit>`,
a pure, unit-tested function run on the output of `weave_stashes` (or the
snapshot's commits when nothing was woven):

- For each WIP whose `head` is a listed commit at row `b`, insert an entry
  **immediately before row `b`**: below any stash placed before `b`, so the
  WIP touches the commit it grew from.
- Several WIPs on one commit: in worktree-name order (folder name,
  case-insensitive), each its own entry.
- A WIP whose `head` is not listed is left out (no page is fetched for it).
  It appears when the page holding its HEAD lands.
- Not woven while a search's results show, nor when the setting is off
  (§3.5). The sidebar is unchanged in both cases.

The entry is a `Commit` with `id = "worktree:" + path` (cannot collide with
a sha), `parents = [head]`, `time` of its HEAD commit, empty author, and a
new field `worktree: Option<WorktreeWip>`. `WorktreeWip` is
`{ path: String, name: String /* folder */, branch: Option<String>, head: String, changed: usize }`.

### 2.3 The graph of a WIP row

**A WIP row never opens a lane.** It sits on the empty lane right next to
its HEAD commit's lane, or, when neither neighbour is empty, on the HEAD
commit's lane itself. This is the reference's look (the WIP hangs one
lane beside the commit it grew from) and it keeps every ring inside the
lanes the history already draws, so none is cut at the column's edge.
The first build laid a WIP out as a stash (R1), which opens a lane past
the ones in use; stashes keep that rule, WIP rows no longer share it.

**How it is laid out.** `graph::layout_kinds` lays out every entry
*except* the WIP rows, exactly as with the setting off; the WIP rows are
then fitted in (a separate pure step, e.g. `graph::fit_wips`, unit-tested
in `src/graph.rs`). So turning the setting on, or a pass adding or
removing a row, never moves a commit's or stash's lane and never changes
the column's lane count (`Store::lanes`, `graph::width`).

For the WIP rows directly above their HEAD commit row `h` (one or more:
§2.2 puts them immediately before `h`, so only WIP rows of the same
commit lie between), with `base = rows[h].lane`, `n = graph::width` of the
rows without WIPs, and `passing = rows[h].top` (the lanes that run down
into `h`'s row from above):

1. A lane `c` is **empty** for a WIP when `c < n`, `c` is not in
   `passing`, and no other WIP of the same commit took it.
2. Each WIP, nearest `h` first (the bottom one, i.e. the last in
   folder-name order), takes the first empty lane of **`base + 1`, then
   `base − 1`**. Right first: the reference hangs the WIP to the right,
   and lanes grow to the right, so it reads as a branch off the commit.
3. When neither is empty, it takes **`base`**, the HEAD commit's lane.
   Several WIPs on `base` stack on it, each ring straight above the next.

Only the two neighbours are tried: a WIP further away would cross other
lanes with its turn, and the point of the row is that it touches its
commit.

**What each row carries** (`Row` keeps `wip: bool`):

- *The WIP row:* `lane` = the chosen lane; `top` = `passing` plus the
  lanes of the WIP rows above it of the same commit that are not its own;
  `bottom` = `top` plus its own lane; `dashed` = `rows[h].dashed & passing`
  (a stash connector already running through), plus the lanes of the WIP
  rows above it (their connectors pass it), plus its own lane unless that
  lane is in `passing` (see below). No `merges_in`,
  `forks_out` or `links`. `stash` stays `false`.
- *The HEAD row `h`:* its WIP lanes are added to `top`, and to
  `merges_in` (and `links`) when they are not `base`, so its existing
  curve drawing turns each into `h`'s node; those lanes are added to
  `dashed`. Nothing else of `h` changes.

**On the HEAD commit's lane.** When `base` is not in `passing` (the HEAD
commit is a branch tip), the WIP's connector runs straight down `base`,
dashed, into the node. When `base` *is* in `passing` (a child commit's
line runs down into the HEAD commit), the WIP ring sits on that line: the
line stops at the ring's edge above and below as at any node, and below
the ring the segment is that line, **solid in the lane's colour**, not
dashed (the commit line is the truth; the two would be drawn on the same
pixels). The ring still says "WIP" by itself.

Worked cases (each a unit test):

| Case | Lanes around `h` | WIP lane |
|---|---|---|
| HEAD at lane 0, lane 1 free, 3 lanes in use | `passing = {0, 2}` | 1 |
| HEAD at lane 1, lane 2 carries a line, lane 0 free | `passing = {1, 2}` | 0 |
| HEAD at lane 2 of 3 in use (rightmost), lane 1 carries a line | `passing = {1, 2}` | 2 (`base`: `3` is not `< n`) |
| HEAD is the only lane, a tip | `n = 1` | 0 (`base`), dashed straight down |
| Three WIPs on one commit at lane 1, lanes 0 and 2 free | — | bottom WIP 2, middle 0, top 1 (`base`) |
| crepe, the `worktree-wip` scene's row | — | the lane next to its HEAD's, inside the column |

Painting (`paint`), on a row with `wip`:

- **Node.** The current Work in progress node, unchanged in look: a hollow
  ring of diameter `NODE` (26), stroke `LINE` (2), `muted_foreground`
  (`foreground` never: the row is not selectable, §3.3). Its inside is
  filled `background` first so the lines and the band do not show through
  (the band's round cap is under it). Lines stop at `edge = NODE / 2`.
- **Connector.** Dashed `[DASH, DASH]`, `LINE` 2, `muted_foreground`, round
  caps, from the node's bottom down the WIP's lane and its quarter turn
  into the HEAD commit's node (existing dashed-lane drawing). On a
  neighbour lane the turn spans one lane, the shortest curve the graph
  draws. On the HEAD commit's lane it is straight; when a commit line
  already runs there, that solid line is drawn instead (§2.3).
- **Inside the column.** The node and connector are always within the
  lanes the history uses without WIP rows, so they are clipped only when
  the HEAD commit's own lane is (the user narrowed the graph column, or
  the lanes pass `ROOMY_LANES`; graph-bands §2.1).
- **Ref line.** 1 pt (`REF_LINE`) from the canvas's leading edge to the
  node, in `muted_foreground` (as a stash's).
- No HEAD ring, no merge dot, no avatar (`graph_avatar_dot` draws nothing
  for it).

### 2.4 The row

34 pt (`ROW_H`), the same columns and fit as a commit row (`resolve_cols`).

| Column | A worktree WIP row shows |
|---|---|
| Refs | One worktree chip (§3.1): the folder glyph and the folder name, outlined (0.1.54), right-aligned against the graph like a commit's chips. |
| Graph | Band and bar in **the HEAD commit's lane** colour (`lane_band(base_lane, false)`, `lane(base_lane)`), the band's cap centred on the WIP's own node. Then node, connector and ref line (§2.3). |
| Summary | Left to right, `gap` 8, vertically centred: **`// WIP`** in Body (14/20) *italic*, `muted_foreground`; **Pencil** glyph 12 pt in `modified` and the count in Meta, tabular, gap 4 (exactly the current WIP row's count cell, `count(Icon::Pencil, …)`); **`on 615da51`** in Meta (12/16) *italic*, tabular (`muted_foreground` from Meta); then 12 pt (`GAP`) and the **Open worktree** button (§3.2). The rest of the column is empty. |
| Author, date, id | Empty, keeping their widths so columns line up. No checks mark; GitHub is never asked about the synthetic id. |

`base_lane` is the lane of the row the WIP branches into (its HEAD
commit's `Row::lane`); `row_band` and `row_bar` read it from `RowInfo`
(new field `band_lane: Option<usize>`, `None` for every other row).

The count is the number of entries `git status` printed (§2.6). At 1000 or
more it shows `999+`; the accessible label carries the exact number.

### 2.5 Alignment

- The node's centre is on its lane centre and the row's middle, like every
  node, so the dashed turn meets the HEAD commit's node on the shared curve
  geometry.
- The chip is 20 pt high on the refs column's baseline; the summary starts
  at the same x as every summary (`pl(GAP)` after the graph).
- The button is 18 pt high, centred in the 34 pt row (8 pt above and
  below); its label's baseline sits 1 pt below the Body text's (12/16 in an
  18 pt box against 14/20), which reads as aligned at this size.
- The summary's pieces do not move between rest and hover (no hover wash on
  this row, §3.3).

### 2.6 Reading the worktrees' status (cost bound)

This is not visible but it is the design's "fast": the history must never
wait on 80 worktrees.

- **Off the engine thread.** One pass is a `blocking` task spawned under the
  store's owner, after an applied read of the repository. Results are
  applied in one batch when the pass ends (one re-weave, one re-layout).
- **Per worktree:** `git -C <path> status --porcelain=v1 -z
  --untracked-files=normal --ignore-submodules=all --no-renames` with
  `GIT_OPTIONAL_LOCKS=0` (as every read), counting entries. Untracked
  folders count once (`normal`, not `all`): far cheaper on large trees.
- **At most 4 at a time** (a fixed pool). **Each limited to 5 s**: a status
  still running is killed and that worktree keeps its last known count
  (or no row if it never had one).
- **A first read gets 20 s (4 × 5 s), once per path (R2).** A cold
  `git status` on a large tree (first after boot, after a checkout) can
  take longer than 5 s. The tab's pass bookkeeping (`WipPass`) keeps the
  set of paths any earlier pass **read to the end**, clean ones included
  (`read: HashSet<String>`, or the path list the reader returns next to
  its rows). `read_worktree_wips_with` takes that set instead of deriving
  "seen" from `previous` (which holds only worktrees with changes): a path
  in the set gets 5 s, a path not in it 20 s. A path whose status timed
  out is **not** added (it was not read), so it keeps 20 s until a read
  completes; one whose status failed (not a work tree) is added (asking
  longer will not help). The set is pruned to the current candidates
  when a pass lands. `previous` stays the source of the count a timed-out
  worktree keeps. The doc comments of `read_worktree_wips_timed` and
  `read_worktree_wips_with` say this ("a path no earlier pass read to the
  end, clean or not, gets four times the limit"); the first's current
  sentence "A worktree never read before" is true only with this fix.
  Worst case on crepe after the first pass: 83 clean worktrees cost 5 s
  each at most, not 20 s.
- **When:** after an applied read, if the last pass started more than 30 s
  ago, or the worktree list or any candidate's HEAD changed since. A user
  Refresh (toolbar, ⌘R) always starts one. One pass at a time per tab; a
  pass asked for during one runs once after it.
- **When there are no candidates (R4).** `Store::worktree_pass` with an
  empty candidate list clears `wips` and **always** forgets the key and
  the start (`WipPass.key = []`, `started = None`), whether or not a pass
  runs; when one runs it also sets `again`. So a worktree that leaves
  (its HEAD off the listed commits, a failed `git worktree list`) and
  comes back at the same HEAD gets a pass at once, not after 30 s
  (`specs/WorktreePassReturn.tla` with `EmptyKeyAlways = TRUE` holds).
- **Landing (R3).** When a pass lands and `WipPass.key` is empty, the
  candidates it read went away while it ran: its `found` is stale. It
  then leaves `wips` and `fresh_wips` alone (no row comes back, no fade is
  queued) and only runs the follow-up (`worktree_pass(asked)`, which
  takes the empty branch or starts a pass for the current key). Its time
  still updates `took` as today; its read paths still join the R2 set
  (their reads did complete).
- **Not at all** when the setting is off, when there is only one worktree,
  or while the tab is hidden (`specs/LazyTabs.tla`: a hidden tab runs no
  git). A pass finishing after its tab closed is dropped.
- Debug builds count these processes in `git::probe` like any other, so
  `tests/lazy_tabs.rs` keeps passing.

---

## 3. Components

### 3.1 Worktree chip: `RefKind::Worktree` (new variant, `src/ui/controls.rs`)

Not added in this change: adding the variant breaks the exhaustive
`RefKind` matches in `src/git.rs` (`rank`) and `src/shell/history.rs`
(`chips_view`'s `kind`), so the implementer adds it with them
(`ChipKind::Worktree`; rank 5).

`ref_chip(RefKind::Worktree, "<folder>", base_lane, false, false, || false)`:

| State | Look |
|---|---|
| Rest | 20 pt high, radius `sm`. **Outlined, not filled** (0.1.54): no fill, a 1 pt ring (`chip::RING`, zoomed) in `lane(base_lane)` inside the box; the padding is 6 − 1 = 5 pt so the chip is as wide as a filled one. Glyph `Icon::Folder` 12 pt in `lane(base_lane)`. Name: the worktree's folder name, 12/16 medium, `foreground`, truncating to `CHIP_NAME_MIN` (32) at the least. |
| Held / HEAD | Fills with `lane_tint(base_lane, true)` under the ring, as any chip deepens (tag-menu.md). A worktree chip has no menu today, so this is the rule, not a state seen. |
| Hover | Tooltip `<folder> · <~/path> · <branch or "detached">` (`hint`). The row has no hover wash (§3.3), so the chip is unchanged. |
| Pressed | Nothing. Double-click: nothing (a worktree chip is not checked out). |
| Focused | Not a focus stop. |
| Disabled | n/a. |
| Selected | n/a: the row is never selected. (`chip_body`'s `selected` fill rule still applies if ever passed `true`.) |

**Why outlined (0.1.54).** Until 0.1.53 the chip was filled like every
other ref, with the sidebar's Worktree glyph; at 12 pt that glyph and the
Tag glyph read alike, so a worktree chip passed for a tag. The rule now:
a ref that names a *place* (a worktree) is an outline; a ref that names a
*commit* (branch, remote, tag) or a stash is a fill. Every chip goes
through `chip_body`, so the lone chip, the fanned stack's top card and the
popover's chips all follow; the accessible label still says worktree.
The glyph is the plain `Icon::Folder` (a worktree is a checked-out
folder). The sidebar keeps `Icon::Worktree` on its WORKTREES tab and rows:
there `Icon::Folder` already marks a branch-name group in the Branches
tree (0.1.51), and a folder on a worktree row would read as a group that
opens. In the history no ref is a folder group, so the folder is
unambiguous there.

### 3.2 Open worktree button: existing `controls::button`, XS, Default

`button("Open worktree", Variant::Default, Size::Xs, open)` where
`open = move || workspace().open(PathBuf::from(path))`.

The label is sentence case, as every githago command ("Open in new tab",
"Create worktree from this commit"); the reference's "Open Worktree" is the
other client's casing.

`workspace().open` shows the worktree's tab when it is already open, and
otherwise adds a tab and shows it (it is read on first show). This is the
sidebar WORKTREES row's **Open in new tab**. The sidebar row's *press*
scrolls to the worktree's commit instead; the request's "same as pressing
the sidebar item" means opening it in githago, so the button opens it.

| State | Look (existing control, nothing new) |
|---|---|
| Rest | 18 pt high, 6 pt horizontal padding, radius `sm`, fill `secondary`, label 12/16 regular `foreground`. |
| Hover | Fill `input`, `INSTANT` (120 ms) colour transition. |
| Pressed | Fill `input`, scale `PRESS` 0.97. |
| Focused | `focus_ring` when focus-visible (reachable by VoiceOver; not a Tab stop, §6). |
| Disabled | Not used: a worktree whose folder is gone is not a candidate (§2.1). If it were disabled it would take the existing `secondary` fill with `muted_foreground` text. |
| Selected | n/a. |

`.focusable(false)` and `.flex_shrink_0()`; its accessible label is
`Open worktree <folder>` (the visible text stays `Open worktree`).

### 3.3 The row

Reuse `commit_row`; branch on the entry's kind for chip, graph, summary,
press and menu, as the stash rows do (one row type, one key per entry, the
key being the synthetic id).

- **Not selectable.** `on_press` does nothing; no `hover` wash and no
  `active` press on the row (only the button reacts, so the pointer is
  never told the whole row is a target). `selection_fill` is never on.
- **Context menu** (right click anywhere on the row):
  **Open worktree**, **Reveal in Finder** (the sidebar's two items, same
  actions).
- `store.select_row(Some(i))` on a WIP row is a no-op. `step_selection`,
  `select_end` and the page keys **skip** WIP rows: a step that would land
  on one goes on to the next row in the same direction.
- `selected_row` never names a WIP row.

### 3.4 Store

- `Store.worktree_wips: Signal<Vec<WorktreeWip>>` (applied in one batch per
  pass), and the pass's bookkeeping (key, last start, in flight, again,
  and the paths read to the end, §2.6 R2).
- `woven` becomes stashes then worktrees (§2.2); every row-indexed helper
  already works on `with_listed`, so they follow.
- `wip_clear` (the current WIP's dashed line to HEAD) treats a WIP row like
  any row: if a worktree WIP sits on HEAD's lane above HEAD (no empty
  neighbour, §2.3), the line is not drawn (as today with a stash). A WIP
  on a neighbour lane leaves HEAD's lane clear.
- `rows` lays out the entries without WIP rows, then fits the WIP rows in
  (§2.3); `lanes` is the width of that layout, unchanged by WIP rows.

### 3.5 Setting: existing `controls::switch`

`Settings.history_worktrees: bool`, `true` by default (the struct is
`#[serde(default)]`). In **Settings ▸ Appearance**, directly under
"Stashes in history":

`switch("Worktree changes in history", Some("Show uncommitted changes in your other worktrees as rows off the commit each is on."), on, set)`

Off: no rows and **no status passes**. Turning it on starts a pass at once.

---

## 4. Tokens

No new colours; `theme.json` is unchanged.

| Use | Token |
|---|---|
| Node ring, connector, ref line | `muted_foreground` (light `#7a7a84`, dark `#8d8d97`) |
| Node fill | `background` |
| Band / bar | `lane_band(base_lane, false)` / `lane(base_lane)` (`lane-0`…`lane-7`) |
| Chip | no fill, 1 pt `lane(base_lane)` ring (0.1.54), `lane(base_lane)` folder glyph, `foreground` name |
| `// WIP`, `on <sha>` | `muted_foreground` (Body italic; Meta italic) |
| Count | Pencil in `modified`; number in Meta |
| Button | `secondary` rest, `input` hover and press, `foreground` label |

Geometry, all existing: `ROW_H` 34, `graph::NODE` 26, `LINE` 2, `DASH` 3,
`REF_LINE` 1, `BAND_INSET` 4, `BAR` 3, `size::XS` 18, `size::CHIP` 20,
`CHIP_NAME_MIN` 32, `GAP` 12.

Type: Body and Meta from the ramp with `.italic()` (nsh's `Styled::italic`).
No new `Type` role: italic is a modifier used only on these two strings.

Contrast: `muted_foreground` on `background` and on a lane band at 0.12
(light) / 0.16 (dark) stays above 3:1 for the ring and dash (non-text) and
above 4:1 for the italic text; the button's `foreground` on `secondary` is
above 12:1 in both appearances.

---

## 5. States

| State | Behaviour |
|---|---|
| **Empty** (no other worktree has changes, or only one worktree) | No rows, no lanes; nothing else changes. |
| **Loading** (pass in flight) | Nothing shows for it: no skeleton, no spinner. The history is fully usable; rows appear when the pass ends. The first-read entrance never waits for it. |
| **Error** (a worktree's status fails, e.g. folder gone, not a work tree) | That worktree has no row; no error is shown (the sidebar still lists it). A **timeout** keeps the last known count. `git worktree list` failing gives no rows (already `unwrap_or_default`). |
| **HEAD on a later page** | No row until that page lands, then it appears in place without motion (below the fold, like paged commits). crepe's `dev-6511-capture` and `sad-easley-372940` are like this. |
| **HEAD not reachable** (a detached worktree whose commits are on no branch) | No row: there is no place for it. The sidebar still lists the worktree. (Including such HEADs in the log read is a possible follow-up, not this change.) |
| **Search shown / setting off** | No worktree rows. Closing the search brings them back from the last pass (no new pass). |
| **Long text** | Folder names truncate in the chip (full name and path in its tooltip). `// WIP`, the count and the button never truncate. When the summary column is short, `on <sha>` drops first, then the count, by the current WIP row's wrap-away trick. At `SUMMARY_MIN` (240) `// WIP`, the count and the button fit. |
| **Many items** | Each dirty worktree is one row; **no worktree adds a lane**. Ten worktrees on `develop` are ten rows stacked above it: the bottom one on the lane right of `develop`'s, the next on the lane left of it (when empty), the rest on `develop`'s own lane, ring above ring (§2.3). The column's width does not change when passes add or remove rows. 85 candidates cost one pass of about 4 s wall time at 4 at a time (§2.6), never on the engine thread. |
| **The worktree is the current one** | Excluded (§2.1): its changes are the top Work in progress row. |
| **Keyboard focus** | WIP rows are never selected, so they never show the selection wash; ↑↓ pass over them. The button shows `focus_ring` only when VoiceOver moves to it. |
| **Busy** (an operation running) | The button stays enabled: opening another tab does not touch this repository. |

---

## 6. Keyboard and accessibility

- The history list stays **one Tab stop**. WIP rows are not focusable and
  not selectable; ↑ ↓ ⇞ ⇟ Home End skip them.
- The button is `focusable(false)` (in-list controls never break the
  list's single Tab stop), but it is an accessibility element with role
  Button, so VoiceOver reaches and presses it.
- Keyboard-only path to the same action, unchanged: the sidebar WORKTREES
  row's context menu (⇧F10) → **Open in new tab**.
- Row: role `Group` (not Button: it does nothing on press), label
  `Work in progress in worktree <folder>, <n> changed files, on <short sha>, branch <branch>`
  (`, detached` instead of the branch when detached). The graph canvas and
  the chip are `accessibility_elements_hidden` (the label says both).
- Button label: `Open worktree <folder>`.
- Settings switch: accessible name "Worktree changes in history", hint the
  description.

---

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| A pass adds a WIP row in view | the row's `motion()`: `motion::fade()` (opacity 0→1) | `FAST` 180 ms, ease-out | Appears at once |
| Rows below a new WIP row move down | none: the list re-lays out, as when a stash lands; animating every row below would slide the whole history. **If the insertion is above the first visible row, the scroll offset grows by the inserted rows' height so what the user is reading does not move.** | — | — |
| A WIP row leaves (worktree committed or cleaned) | none: the row is removed and the list closes up; the change that matters happened in the other worktree | — | — |
| Its count changes between passes | none: tabular digits swap in place | — | — |
| Its lane appears or goes | none, and nothing else moves: a WIP takes a lane already drawn (§2.3), so no commit's lane and no column width changes | — | — |
| Button hover | `transition_colors` (existing) | `INSTANT` 120 ms | Instant |
| Button press | scale `PRESS` 0.97 (existing) | `INSTANT` 120 ms | No scale |
| Open worktree | the existing tab switch (rail selection, the new tab's first read and entrance) | existing | existing |
| First-read entrance | WIP rows take no part (they come after the first read) | — | — |
| Setting switched | the switch's thumb (existing); rows appear or go in one frame (many rows across the history cannot be followed as motion) | `FAST` 180 ms | Instant |

---

## 8. Acceptance criteria

Shoot crepe in light and dark at 1440 × 900 and with
`SHOT_SIZE=1100x800`, using a new scene `worktree-wip` (add it to
`src/shell/scene.rs` and `scripts/shot.sh`'s scene list): it waits for the
first status pass and reveals the first worktree WIP row, centred. On
crepe that is `pjm-3408` above `6c0f634` (row 591); on a quick fixture, a
repository with `git worktree add ../wt` and one edited file in `../wt`.

- [ ] Each other worktree with uncommitted changes whose HEAD is loaded has exactly one row, directly above its HEAD commit's row (below any stash rows on that commit).
- [ ] The current worktree has no such row; its changes are only in the top "Work in progress" row.
- [ ] A worktree with no changes has no row; a bare or prunable worktree has none.
- [ ] The row's node is a hollow 26 pt grey ring like the top Work in progress node, not a portrait, fully visible (not cut at the graph column's edge), with a dashed grey connector turning into the HEAD commit's node.
- [ ] The ring sits on the lane **immediately right** of the HEAD commit's lane when that lane has no line through it; otherwise immediately left; otherwise on the HEAD commit's own lane, directly above its node. It is never further out than the rightmost lane the commit rows use.
- [ ] On crepe, the `worktree-wip` scene's row has its ring and connector drawn (the first build drew none: they fell past the column's edge), in light and dark.
- [ ] Turning "Worktree changes in history" off and on leaves every commit and stash on the same lane and the graph column at the same width (compare two shots).
- [ ] A WIP on the HEAD commit's own lane under a child's line: the line runs solid in the lane colour through the ring (broken only at the ring), not dashed.
- [ ] The row's band and the 3 pt bar are in the HEAD commit's lane colour, in both appearances.
- [ ] The refs column shows one chip: the folder glyph and the folder name, outlined in that lane's colour (0.1.54; a tag's chip stays filled); hovering shows the full path and branch.
- [ ] The summary reads `// WIP` (grey italic, 14 pt), a pencil with the changed-file count, `on <7-char sha>` (grey italic, 12 pt), then a small grey `Open worktree` button 18 pt high.
- [ ] Author, date and id cells are empty and columns stay aligned with the rows above and below.
- [ ] Pressing **Open worktree** opens that worktree as a tab (or shows its tab if open) and the rail selects it.
- [ ] Right-clicking the row shows Open worktree and Reveal in Finder.
- [ ] Hovering the row shows no wash; pressing the row does nothing; ↑ ↓ through the history skip the row.
- [ ] Three worktrees on one commit (fixture, HEAD lane with both neighbours empty) show three rows in folder-name order: the bottom on the right neighbour, the middle on the left neighbour, the top on the HEAD commit's lane; no lane is added.
- [ ] At 1100 × 800 with the summary column at its minimum, `on <sha>` disappears before the count, and the button stays whole.
- [ ] Opening crepe (83 worktrees), the history appears as fast as before (first paint not delayed); the rows arrive a few seconds later without the visible rows jumping.
- [ ] With a search showing, no worktree rows; closing it brings them back.
- [ ] Settings ▸ Appearance has "Worktree changes in history", on by default, below "Stashes in history". Off removes every worktree row and lane at once.
- [ ] With reduced motion on, rows appear without fading and the button does not scale.
- [ ] VoiceOver reads the row as "Work in progress in worktree <folder>, <n> changed files, on <sha>, branch <branch>" and the button as "Open worktree <folder>".
- [ ] No gradient, shadow, bevel or border is added; `git diff theme.json` is empty.
- [ ] `scripts/shot.sh` leaves no githago process behind when screencapture fails (§9).

Not visible on a screenshot; the reviewer checks them by test and spec:

- [ ] `src/graph.rs` has a unit test per worked case of §2.3 (right neighbour, left neighbour, HEAD's lane when both are taken or out of range, a lone tip, three WIPs on one commit) and one asserting the non-WIP rows of a layout are identical with and without WIP entries.
- [ ] R2: a `src/git.rs` test with a clean candidate read once gives it the 5 s limit on the next pass (e.g. the limit chosen is observable through a test seam), and a timed-out path keeps 20 s; the doc comments of `read_worktree_wips_timed` / `read_worktree_wips_with` describe "read to the end, clean or not".
- [ ] R3: a pass landing with `WipPass.key` empty leaves `wips` and `fresh_wips` unchanged and runs the follow-up (`tests/history_worktree.rs` or a store test).
- [ ] R4: `Store::worktree_pass` with no candidates resets `key` and `started` whether or not a pass runs; `specs/WorktreePassReturn.tla` with `EmptyKeyAlways = TRUE` (and `EmptyAgain = TRUE`) passes TLC, and `specs/README.md` records it.
- [ ] `cargo build`, `cargo test` (apart from the known flake `tests/branches.rs` `branches_rename_delete_and_track`) and `cargo clippy` pass.

---

## 9. Tooling: `scripts/shot.sh` leaves the app running on failure

With `set -eu`, a failing `screencapture` (or `sips`) exits the script
before its final `kill $pid`, so the launched githago stays open. Seen while
writing this brief: two windows left behind. Fix, right after `pid=$!`:

```sh
pid=$!
trap 'kill $pid 2>/dev/null' EXIT
```

The trailing `kill $pid` and the early `kill $pid; exit 1` may stay (a
second kill of a gone pid is silenced by the trap's `2>/dev/null`; make the
early one `exit 1` alone if preferred).
