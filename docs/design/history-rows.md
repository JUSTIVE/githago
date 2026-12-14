# History rows: give the commit message room

Amends `docs/design/redesign.md` §2.5 (history row columns), §2.6 (graph
column width) and §2.7 (ref chips). Code: `src/shell/history.rs`
(`refs_column`, `chips_view`, `commit_row`, `wip_row`, `skeleton_rows`,
`older_commits`), `src/ui/theme.rs`, `src/ui/controls.rs` (`ref_chip`).

## 1. Goal

The commit message is the row. Today every other column is fixed, so the
summary gets whatever is left. At the default 1440 × 900 window, with the
sidebar and the side pane open, open-webui's history column is 660 pt wide.
Refs 160 + graph 208 + avatar 40 + date 92 + id 96 + trailing 12 leaves the
summary **52 pt**, which shows "Merg…".

After this change the summary is protected. The other columns give way in a
fixed, documented order until the summary has 240 pt. What the user does
with it is the same as before, read the history and pick a commit, but now
the messages can be read without opening each commit.

### Before (take these as the reference)

- `/Users/ben/git/personal/githago/target-rows/shots/rows-before-history-light.png`
  shows the defect at 1440 × 900. Every summary is cut to 4–6 characters
  ("Merg…", "Updat…", "i18n:…"). The refs column is a 160 pt band, mostly
  empty, and the date and id are fully shown.
- `/Users/ben/git/personal/githago/target-rows/shots/rows-before-history-dark.png`
  is the same scene in dark. This capture came out at a larger window and
  scrolled, so the summary had room: the defect depends on width, not on
  appearance.
- `/Users/ben/git/personal/githago/target-rows/shots/rows-before-split-light.png`
  and `.../rows-before-split-dark.png` show the split diff, where the
  history is hidden. They are only a regression reference.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | An empty 160 pt band no longer sits before every row. The refs column is only as wide as the widest chip set the listing holds, and 0 when the listing has none. Fitting is one pure function of the history's width, computed once per width change rather than per row, so resizing never waits. |
| **Celebrate typography** | The summary in Body is the line that reads. Dropped columns are not replaced by icons or ellipses: date and id leave whole, and the summary's own truncation is the only ellipsis on a row. No new type sizes. |
| **Alive in motion** | When a pane jump changes the fit (a jump is the side pane opening or closing, the divider reset, the window zoomed), the columns glide to their new widths in `motion::BASE`. A drag or a live resize follows the pointer frame by frame. Reduced motion makes every change instant (§7). |
| **Content, not chrome** | The ordering is the principle. The commit message, the content, is kept. The date and id are restatements that the details pane and the row's label already carry, so they go first. The refs and graph then give up width. The author avatar, decoration, goes before the graph is capped. |
| **Authentically digital** | Dropped columns vanish. They are not faded. A capped graph clips at a real pixel edge, with no gradient mask and no fade-out ramp. |

---

## 2. Layout

Points throughout. **W** is the history column's width, measured with
`on_layout` on the `history()` root view. This follows the pattern in
`dock.rs` / `shell/mod.rs`: set a signal only when the value changes by at
least 0.5.

### 2.1 Natural widths (what each column wants)

| Column | Natural | Notes |
|---|---|---|
| Refs **R** | `min(REFS_MAX, widest chip set in the listing + REFS_INSET)`; **0** when no listed commit has a chip | Measured, not estimated (§2.3). Stable for a listing, like the graph: it changes only when the listing changes (a load, a page, a search's results). It does not follow the rows in view, because a column that followed the viewport slid every row sideways while scrolling (redesign §2.6, the same reason the graph is stable). |
| Graph **G** | `g::width(lanes)` | Unchanged: 208 for open-webui's 24 lanes at pitch 8. |
| Summary | flex, `min_w 0` | Wants at least `SUMMARY_MIN` = **240**. |
| Author | `GAP + AUTHOR_W` = 12 + 28 = **40** | 20 pt avatar centred in 28. |
| Date | `GAP + DATE_W` = 12 + 80 = **92** | |
| Id | `GAP + ID_W` = 12 + 84 = **96** | Checks mark 14 + 6 + Mono id 64. |
| Trailing | `GAP` = **12** | Always kept. |

### 2.2 The rule: who gives way, in order

Start with every column at its natural width. While
`summary = W − 12 − refs − graph − [author] − [date] − [id]` is below
`SUMMARY_MIN`, apply the next step. **Stop at the first step that reaches
240.** A step that shrinks a column (2 and 5) shrinks it only by the
deficit, never below its floor.

1. **The date drops** (−92). The details pane says it, and so does the
   row's label.
2. **The refs column shrinks** toward `REFS_MIN` = **72** (or to R when R is
   already under 72). The chips truncate as today: each name down to
   `size::CHIP_NAME_MIN`, then the trailing chip clips. `+N` stays whole.
3. **The id and its checks mark drop** (−96). The checks state is still in
   the label (`c.spoken()`).
4. **The author avatar drops** (−40). The author is in the label.
5. **The graph caps** toward `GRAPH_MIN` = **96** (or G when G is already
   under 96). The pitch does not shrink further, since below 8 nodes collide
   with neighbouring lines. The canvas is narrower, and lanes past its
   trailing edge clip (it is already `overflow_hidden`).
6. The summary takes whatever is left and truncates as now.

Every row uses the same result, so every column lines up down the list.
Widening the window replays the steps in reverse. The function is
deterministic in (W, R, G), so it cannot flap.

Put the rule in one pure, unit-tested function. The implementer adds it to
`src/ui/theme.rs` beside the tokens (§4):

```rust
pub struct RowFit { pub refs: f32, pub graph: f32, pub author: bool, pub date: bool, pub id: bool }
pub fn row_fit(w: Option<f32>, refs: f32, graph: f32) -> RowFit
```

`w = None` (not measured yet) returns the natural layout with every column
shown.

### 2.3 Measuring R

Measure R with `measure_text`, the same call `ref_chip` already makes for
its floor. Factor the chip's natural width out of `ref_chip` into
`controls::ref_chip_width(name, remote_too) -> f32`:

    2 × PAD 6 + GLYPH 12 + GAP 4 + min(measure_text("500 12px system-ui", name) + 1, 160)
      + (remote_too ? GAP 4 + GLYPH 12 : 0)

A commit's chip set is the width of its first `MAX_CHIPS` (2) chips, plus
4 pt between them, plus `+N` when there is more:
`4 + measure_text("400 12px system-ui", "+N")`. R is the maximum over the
listed commits, plus `REFS_INSET` 4, capped at `REFS_MAX` 160. Only
decorated commits are measured (tens, not thousands). Compute it in a
`computed` on the listing, not per row.

### 2.4 Worked widths (the reviewer's numbers)

open-webui: R = 160 (capped), G = 208.

| Window (sidebar + side pane open) | W | Date | Refs | Id | Author | Graph | Summary |
|---|---|---|---|---|---|---|---|
| 1920 × 1080, pane 360 | 1140 | shown | 160 | shown | shown | 208 | **532** |
| 1600 × 1000 | 820 | gone | 160 | shown | shown | 208 | **304** |
| 1440 × 900 (default) | 660 | gone | 72 | gone | shown | 208 | **328** |
| 1280 × 800 | 500 | gone | 72 | gone | gone | 176 | **240** |
| 1100 × 800 (pane at its 280 floor) | 400 | gone | 72 | gone | gone | 96 | **220** |

> **Amended by `graph-bands.md` §2.6:** the id now goes *before* the refs
> shrink (date, id, refs, author, graph), so a chip keeps its name while it
> can. The table and thresholds below are the old order's.

Thresholds for this repository: the date goes below W 848; refs shrink
between 756 and 668; the id goes below 668; the avatar below 572; the graph
caps below 532.

`tests/history_refs.rs`-style fixture (2 commits, HEAD `main`, `other`, a
tag; 1 lane): R ≈ 145, G = 32. At 1100 × 800 (W = 400): the date goes,
refs shrink to 72, the id goes, and the summary is **244** with the avatar
kept.

### 2.5 The other rows follow the same fit

- **WIP row**: the refs column has width `fit.refs`, and the graph canvas
  has width `fit.graph`. Its message column is unchanged: it has no author,
  date or id.
- **Skeleton rows** (first load, no listing yet): `row_fit(W, REFS_MIN,
  g::width(1))`. The refs column is 72. The date bar shows only while
  `fit.date` holds. The id spacer is `ID_W` only while `fit.id` holds. Add
  an author spacer of 40 while `fit.author` holds, so bars line up with the
  rows that replace them.
- **Search results**: the listing is the results, so R is measured over
  them. A message search whose results carry no refs reserves **0**, and
  the graph starts at the pane's edge (first lane centre at 8 + pitch/2).
- **"Loading older commits…"**: `pl = fit.refs + fit.graph`, so it starts
  where the summaries start.
- **Ref line** (graph canvas): unchanged. It runs from the canvas's leading
  edge to the node. When the node's lane is clipped by the cap, the line
  runs to the clip edge.

### 2.6 Alignment

- The summary's leading edge is `fit.refs + fit.graph` on every row (WIP,
  commit, skeleton, older-commits).
- Trailing columns stay end-aligned with the 12 pt trailing inset. When the
  date goes, the id moves to sit where the date ended, so the trailing
  edge stays put.
- The search band above the list keeps its own 12 pt spine. It is not tied
  to the columns.

---

## 3. Components

No new control and no new variant.

- `refs_column()` takes its width from the fit: `w(move || px(fit.get().refs))`.
  It is hidden (`Styled::hidden`) when `refs == 0`, so it reserves nothing.
- `chips_view` shows one ref as a lone chip, as before, and two or more as
  a ref stack (§3.1). `+N` is gone: the stack replaces it.
- `ref_chip` is unchanged in look. Its width maths moves into
  `controls::ref_chip_width` (§2.3) so the refs measure and the chip share
  one formula.
- Row columns use `style_when(move || !fit.get().date, Styled::hidden)` and
  the same for the id and author slots. Hiding removes them from layout. The
  row's own accessible label already names everything, so nothing is lost
  to VoiceOver.
- The graph `canvas` width becomes `px(fit.get().graph)`. Painting is
  unchanged.

### 3.1 Ref stack (a commit with two or more refs)

Code: `controls::ref_stack`, `controls::RefLabel`, tokens
`size::{STACK_EDGE, STACK_INSET, STACK_LAYERS}`, `theme::stack_edge`.

**Collapsed (rest).** One card shows: the first label, which is HEAD's
branch when it is here (`decorations` sorts it first), else the first
branch, tag, remote in that order. It is a normal `ref_chip`,
right-aligned against the graph, so the ref line still runs from it to
the node. Below it sit up to `STACK_LAYERS − 1` = 2 more cards' lower
edges, each `STACK_EDGE` = 3 pt further down: a 1 pt gap that shows the
row, then 2 pt of the card in the lane's hue, narrowed `STACK_INSET` =
3 pt a side per layer (`stack_edge(lane, depth)`: 0.56 alpha one deep,
0.28 two deep; stronger than a chip's 0.16 fill so the cut reads). The
gap makes the two edges read as two cards, not one thick underline. Two
layers take exactly the 6 pt between a 20 pt chip and the 32 pt row's
edge. Past three refs, `+N` (Meta) before the stack counts the rest.
Every card's edge takes the lane's hue: a label's kind is told by its
glyph, and the chips have no kind colour to show.

Why the edges go down, not toward the leading side: at the default window
the refs column is at its 72 pt floor (§2.2 step 2) and a chip such as
`main ☁` already takes about all of it; a sideways offset would clip the
edges exactly where stacks are most common. The edges cost no width, so
nothing in §2 changes: R is still measured as two chips and a count.

The stack takes the column's 4 pt inset (`ml(−REFS_INSET)`). The top
card's name truncates down to its `CHIP_NAME_MIN` floor; past that the
stack clips at the leading edge. The pile (top card and edges) is centred
on the row: the top card sits half the edges' height above the row's
middle, so two layers leave 3 pt to each row edge.

**Fanned.** While the pointer is over the stack, or while the row is
selected **and** the list has the keyboard, and the list is at rest, the
stack fades out
and the cards spread **vertically** into a column of whole chips that
floats over the rows around it: an overlay (`overlay()` anchored to the
stack, its top card laid over the stack with `cover`), above the list's
rows and below anything opened later (dialogs, the palette, popovers).
The column starts at the refs column's leading edge; each card is as wide
as its name needs, at most `fit.refs + fit.graph` less the plate's padding
(a longer name truncates), so it never reaches the summary. The top card
stays on the row's middle; the others take slots 2 pt apart, the first
slot on either side moved out (`controls::fan_clear`) so the cards past
the row sit on their own plate starting 1 pt outside the row's edge: the
selected row's inset focus ring (2 pt inside its edges) stays whole, never
crossed by a plate or a card (`controls::fan_plates`: one plate above
the row, one round the top card, one below). The slots go
(`controls::fan_slots`) alternately below and above it (the first
below), all below when the row is too near the list's top for the ones
above, all above near its bottom, and in a list too short for either as
many below as fit and the rest above, so the column stays inside the
list's viewport (measured when the fan opens). It opens only with the
stack wholly inside the list's viewport, and folds at once while the list
scrolls (an overlay follows its anchor out of the list's clipping, over
the header): it opens again, measured anew, 120 ms (`SCROLL_REST`) after
the list's last move if it still should. Past `FAN_MAX` = 6 labels,
a `+N` card (Meta) ends the column. The cards keep their lane tint and
kind glyph, even on a selected row. Behind them a plate in `background`,
3 pt round the cards, the chips' radius and a 1 pt `border` hairline,
hides the graph underneath; no shadow (principle 5). The summary does not
move. The column takes no pointer (`pointer_events(None)` on the
overlay): a press, a right-click or a hover there reaches what is under
it, so pressing the stack selects its row and the rows it floats over
stay pressable. Leaving the stack folds it back. The stack's tooltip,
which the pointer still reaches through the column, names every ref.

**Motion.** One progress value p, 0 → 1 in `motion::FAST` (180 ms) ease-out
when fanning, 1 → 0 ease-in-out when folding. Each card starts under the
collapsed top card (right-aligned in the column, on the pile's middle) and
slides to its slot (translate x and y by (1 − p) of the distance) while it
fades in, each 12 ms after the card before it; the plate fades in with p;
the stack (top card, edges, `+N`) fades out over the same p. The column is
shown from the moment it starts until it has folded back
(`set_timeout(FAST)`), then removed. Under Reduce Motion both directions
are instant, and a row mounted fanned (a selected row scrolled into view)
opens at once.

**Accessibility.** The stack is `accessibility_elements_hidden`: the row's
label already names every ref. No new tab stop; the keyboard reaches the
fan by selecting the row (↑ ↓ in the list).

**Debug scene.** `GITHAGO_SCENE=history-fanned` selects the first commit
with two or more refs and gives the list the keyboard, so `shot.sh` can
show a fanned stack.

Interaction states of the row (rest, hover `muted`, pressed `secondary`,
selected `selection` wash, focused inset ring) do not change. Column fitting
is not a state of the row.

## 4. Tokens

No colour tokens. `theme.json` is unchanged, so light and dark come out
identical apart from their existing values. The implementer adds these
size tokens to `src/ui/theme.rs`, next to `REFS_W`, together with the code
that uses them. They were not added in the design pass because the lib
denies dead code.

```rust
/// How a history row gives its message room (docs/design/history-rows.md).
pub mod row_fit {
    pub const SUMMARY_MIN: f32 = 240.0; // the summary the rule protects
    pub const REFS_MIN: f32 = 72.0;     // refs column floor (while any refs)
    pub const REFS_MAX: f32 = super::REFS_W; // 160, the old fixed width
    pub const GRAPH_MIN: f32 = 96.0;    // capped graph floor; lanes past it clip
    pub const JUMP: f32 = 24.0;         // a width change ≥ this at once glides
}
```

`REFS_W` stays, now documented as the refs column's maximum. Update its doc
comment: "every row keeps it" no longer holds.

Existing tokens it uses: `ROW_H`, `REFS_W`, `graph::{width, INSET, PITCH_MIN}`,
`size::CHIP_NAME_MIN`, `motion::BASE`, and the row colours `muted`,
`secondary`, `selection`, `lane(i)` and `lane_tint`.

## 5. States

| State | What shows |
|---|---|
| Loading (skeleton) | Bars laid out with the skeleton fit (§2.5). A narrow window shows narrow skeletons with no date bar. |
| Empty repository / load failed / no match | Unchanged `empty_state`. No columns. |
| Listing with no refs (search results, detached with no branches) | Refs column 0. The graph starts at the row's leading edge. |
| Long ref names | Truncate inside the fitted column (`CHIP_NAME_MIN` floor), and the second chip clips. The full names are in the row's label. |
| Many refs on one commit | A ref stack (§3.1): the top card, up to two edges below it, `+N` past three. Hover or keyboard selection spreads them into a floating column of whole chips over the rows around, `+N` past six. |
| Many lanes (≥ 12) | Pitch 16 → 8 as now. Below the cap threshold, the lanes past `fit.graph` clip at the canvas edge. |
| Long summary | Truncates with one ellipsis at the summary's end. It is the only truncation a reader sees in a ≥ 1440 window apart from chip names. |
| Narrowest (W ≤ 400) | Refs 72, graph 96, summary takes the rest. There is no author, date or id. |
| Keyboard focus | The selected row's inset ring spans the row from the graph column's trailing edge to its end, whatever columns show. |
| Light / dark | Same geometry. Colours as before. |

## 6. Keyboard and accessibility

- No new shortcuts or tab stops. The list is still one Tab stop, and ↑ ↓ /
  ⇞ ⇟ / Home / End behave as today.
- **The row's accessible label is unchanged and complete**: summary,
  author, date, commit id, merge, HEAD, every ref name, and the checks state
  when GitHub has answered. Hidden columns lose nothing for VoiceOver. The
  headless test asserts the label still carries the date and id at
  1100 × 800.
- Hidden columns are removed from layout (`Styled::hidden`), so they are
  not focusable, not hit-tested and not announced twice.
- The graph canvas stays `accessibility_elements_hidden(true)`.

## 7. Motion inventory

| Change | Motion | Reduced motion |
|---|---|---|
| Fit changes after a **jump**: \|ΔW\| ≥ `row_fit::JUMP` (24) in one layout, which covers the side pane opening, closing or resetting, a divider ← / → nudge with ⌥ (64), and zoom or full screen. Columns appear or disappear and refs or graph change width. | `controls::glide(motion::BASE)` (240 ms, ease-in-out layout animation) around the `fit` signal's update. The id slides to where the date was, and the summary's edge glides. | Instant (`glide` is a no-op). |
| Fit changes after a **small step**: \|ΔW\| < 24, as in a divider drag or a live window resize. | None. The layout follows the pointer each frame, and a transition would trail it. | Instant. |
| Fit changes because the **listing** changed (R or G new: a load, a page, a search's results) | None. It happens with the list's own change (the wave on first load, the results swapping in). A second motion on top would compete. | Instant. |
| Row hover / press / selection | Unchanged: `transition_colors`, `motion::FAST`. | Unchanged. |
| First-load wave, landed commit | Unchanged (redesign §7). | Unchanged. |
| Chip truncation as refs shrink | None. Text reflows with its column. | — |
| A ref stack fans out / folds (§3.1) | Cards slide up and down out from under the top card, 12 ms apart, and fade in on a plate that fades in; edges fade out: `motion::FAST`, ease-out (fold: ease-in-out). | Instant. |

The first `on_layout` (W goes from `None` to a value) does not glide. It
sets the fit before the rows' first frame, or in the same frame as the
skeleton, and shows no visible jump.

## 8. Acceptance criteria

Screenshots, open-webui, both appearances, saved under
`/Users/ben/git/personal/githago/target-rows/shots/`:
`rows-after-history-{light,dark}.png`, `rows-after-split-{light,dark}.png`,
`rows-after-wip-{light,dark}.png` (any repo with changes),
`rows-after-loading-light.png`, and one shot at a narrow window (1100 × 800
or the smallest the window allows) in light.

- [ ] **Default window, history scene**: summaries read as phrases, for
      example "Merge pull request #8837 from TiancongLx/dev", not "Merg…".
      The summary column is about 320 pt or more.
- [ ] At the default window the date and id columns are gone and the author
      avatars remain. The trailing edge stays 12 pt from the side pane's
      divider.
- [ ] The refs column is visibly narrower than before (about 72 pt).
      `origin/dev` truncates inside its chip, `main ☁` + `v0.5.7` show the
      first chip and clip or fold the second. `+N`, where present, is whole.
- [ ] On every row the summary starts at the same x (WIP row, commit rows,
      "Loading older commits…").
- [ ] The graph is unchanged at the default window: same width (208), same
      pitch, the ref line still runs from the chips to the node.
- [ ] **Narrow window**: no row shows date, id or avatar. The graph is cut at
      a hard edge (no fade). A row with refs still shows at least one chip
      and a summary of at least 200 pt.
- [ ] **Wide window (≥ 1920)**: every column is back, refs at their natural
      width (≤ 160), and nothing changes from the "before" layout except a
      narrower refs column when the listing's chips are short.
- [ ] A message search whose results have no refs: no refs band. The graph
      starts at the pane's leading edge.
- [ ] Skeleton rows (loading scene) line up with the columns the loaded rows
      take at that width.
- [ ] Light and dark are identical in geometry. No new colours, no
      gradients, no shadows on rows.
- [ ] Resizing the side pane by drag: columns drop and return without
      animation and without flicker at the thresholds. Opening or closing
      the side pane glides them once (240 ms). Under Reduce Motion, both are
      instant.

Tests the implementer adds or keeps green:

- [ ] Unit tests for `row_fit`: the open-webui table in §2.4 row by row,
      `None` gives all shown, R = 0 gives refs 0, and widening replays the
      steps in reverse (monotone in W).
- [ ] Headless at **1100 × 800**, on the `history_refs.rs` fixture: the
      summary text's frame on a row with refs ("Top") is **≥ 200 pt** wide,
      the chip still ends before the summary starts, and the row's label
      still matches `…, \d{4}-\d{2}-\d{2}, commit [0-9a-f]{7}, …`.
- [ ] `tests/history.rs`, `history_refs.rs`, `history_keys.rs`,
      `history_pages.rs`, `search.rs`, `row_focus.rs` still pass. Update
      assertions that assume a 160 pt column.
- [ ] `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
      are clean.
