# The history graph: avatar nodes on lane bands

Amends `docs/design/redesign.md` ("The graph"), `docs/design/history-rows.md`
(graph column width, §2.1) and `docs/design/stash-graph.md` (§2.3 painting,
§2.1 the weave). It builds on 9be0796 (author avatars in the graph's dots)
and e1f2c7f (stashes in the graph). Code: `src/graph.rs` (`Geometry::turn`,
`join`, `layout_kinds`), `src/git.rs` (`weave_stashes`), `src/store.rs`
(`rows`, `lanes`), `src/store/hubbing.rs`, `src/github.rs`
(`checks_query`, `parse_checks`), `src/shell/history.rs` (`resolve_cols`,
`paint`, `graph_avatar_dot`, `paint_wip`, `commit_row`, `wip_row`,
`skeleton_rows`), `src/ui/theme.rs` (`graph`, `lane_band`, `stash_band`).

> **0.1.53: a smaller graph.** The user asked for the graph a bit smaller.
> Every measure below is now: pitch **22** (was 30), node **20** (was 26),
> `INSET` **10** (was 12), merge dot **8** (was 10), stash mark **15**
> (`STASH_INSET` 5, was 20), so the natural column is 59 pt for one lane
> and 257 for ten (was 69 and 339). `LINE` 2, `RING` 2, the HEAD ring
> (1.5 pt, 2 pt gap), `TAIL` 24, `BAR` 3, `BAND_INSET` 4 and `ROW_H` 34 are
> unchanged; the proportions are kept. A node's initials are 9 pt (were
> 12), to fit the 16 pt disc. The text below gives the 0.1.53
> values, with the earlier ones in brackets where they are named.

## 1. Goal

Make the graph show who did what and which branch each row belongs to.
Each commit is a large round portrait of its author, ringed in its lane's
colour. A faint band in that colour runs from the node to the message, so
the eye can follow a row from its lane to its words. The user reads the
history as before (scrolling, searching, selecting, paging) and can tell
branches and authors apart without opening a commit.

### The reference (described; the user's screenshot is not copied here)

The user sent a screenshot of another client's graph and asked for this
look. It shows:

- **Commit nodes** are author portraits (photos, an app logo, a generated
  identicon) about as tall as the row's band. Each sits inside a thin ring in
  its lane's colour.
- **Merge commits** are a small solid dot in the lane's colour, with no
  portrait.
- **Bands.** Each row has a pale band in its lane's colour (pink, orange,
  yellow, green, blue, violet). The band starts under the node and runs right
  to the end of the graph area. Rows are separated by a white gap, so the
  bands read as a stack of separate pills.
- **The bar.** Where the graph area meets the message column, each row has a
  short vertical bar in its lane's colour, as tall as the band. The messages
  sit on plain white.
- **Connectors.** A branch leaving or a merge arriving runs straight along
  the row's middle from the node, then turns down (or up) into its lane with
  a round corner about half a lane wide. There are no diagonals.
- **Lanes** are spaced a little wider than a node. Lines are about 2 pt in
  the lane colour. Very faint horizontal lines in lane colours cross the
  empty left part of the graph.
- **The edge.** The graph area casts a soft grey shadow onto the message
  column.

### Before

Shot with `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> history light|dark`
at the default size, and again with `GITHAGO_SIZE=1800x1000`:

- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/1d36c8ee-2b10-4872-bcea-17322c881d15/scratchpad/now-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/1d36c8ee-2b10-4872-bcea-17322c881d15/scratchpad/now-dark.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/1d36c8ee-2b10-4872-bcea-17322c881d15/scratchpad/wide-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/1d36c8ee-2b10-4872-bcea-17322c881d15/scratchpad/wide-dark.png`

What they show, in both appearances: **crepe's history has no message
column at all.** The graph column fills the whole history, so the header
reads `G` at the default size (`GRAPH` only at 1800 wide, still with no
REFS-to-AUTHOR columns after it). Only lane 0 shows, with 12 pt discs at the
narrowest pitch. Two faults cause this:

1. **Stash lanes held open.** `graph::weave` places a stash whose base is
   not loaded yet by time, at once. Its dashed lane then waits for a base
   that never arrives in the loaded rows, so it runs to the bottom edge. With
   29 stashes these lanes take the graph to the 64-lane cap
   (`64 × 16 + 24 = 1048 pt`). This is the stash review's open minor.
2. **The graph cap is gone.** `resolve_cols` (since 45a8fbc) no longer
   applies `history-rows.md`'s last step, which caps the graph toward
   `GRAPH_MIN` so the summary keeps `SUMMARY_MIN`. Nothing stops a wide
   graph from taking the row.

This design fixes both (§2.6, §2.7). Re-shoot the before pictures before
building, because the scratchpad is temporary.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | The graph gets more room per lane (a 22 pt pitch; 30 until 0.1.53) and an 8 pt gap between bands, so rows breathe. Stash lanes are held only for stashes whose base is loaded, and the graph is capped again, so the message keeps 240 pt where the pane allows. Portraits come with the GitHub checks query that already runs for the rows in view: no extra request and no other service. Bands are two plain views per recycled row, with no extra canvas work. |
| **Celebrate typography** | The summary stays Body on plain `background`, and the band never reaches under the words. Initials in a portrait are 9 pt medium, shown in every node (the node is 20 pt at every lane count). Until 0.1.53 they were the ramp's 12 pt in a 26 pt node; in the 16 pt disc of a 20 pt node 12 pt cut two wide letters ("MW"), so the node's initials are the one size off the ramp. |
| **Alive in motion** | Bands fade in with the row's text in the first-read entrance. A portrait fades in over its initials when it loads. The selected row's band deepens with the selection wash. Reduced motion makes each instant (§7). |
| **Content, not chrome** | The new colour is the history itself: who (portrait) and which line of work (lane hue, carried to the message by the band and bar). Nothing is boxed. There is no new border, header or icon, and the reference's faint lane hairlines are left out (§2.5). |
| **Authentically digital** | Flat translucent fills of the lane tokens, a flat 3 pt bar, and real photos at whole pixels. **The reference's soft shadow is built, as the one exception to principle 5**: a faint 20 pt gradient on the graph's side of its edge, the message column's shadow over the lanes (§2.5), because the request asks for it. Bands' square ends and the bar sit beside it (§2.4). |

---

## 2. Layout

Points throughout. The row stays 34 pt (`ROW_H`). New or changed geometry
is in §4.

### 2.1 Lanes

| Measure | Value |
|---|---|
| Pitch (`graph::PITCH`) | **22** (30 until 0.1.53; 24 before that), **always**. It does not shrink with the lane count: crepe has about 60 lanes, and a pitch shrunk to 16 gave 12 pt nodes and tiny portraits, so the look never showed. |
| Node | `NODE` 20 (26 until 0.1.53) at every lane count (the node never shrinks either). |
| Lane centre | `INSET 10 + 22 × (i + 0.5)`. |
| Line | `LINE` 2 pt, round caps, in `lane(i)` (unchanged). |
| Column width (natural) | `INSET 10 + min(lanes, ROOMY_LANES 10) × 22 + TAIL 24 + BAR 3`: 59 for one lane, 257 for ten or more (69 and 339 until 0.1.53). `graph::width` changes to this. |
| Many lanes | The column keeps that width (or the one the user dragged it to). Lanes past its edge are **clipped under the message column**, whose leading edge casts the soft shadow over them (§2.5), as in the reference. Their nodes stay discoverable (§2.4). |

### 2.2 Nodes

The row's middle is at y 17, and the node is centred on its lane there.

| Node | Look | Size |
|---|---|---|
| **Commit** | The author's portrait, clipped round, inside a `RING` 2 pt ring in `lane(row.lane)`. The portrait is 16 pt across. Without a portrait: a disc in `avatar_color(hue)` with initials (§3.1). | `NODE` **20**, always. |
| **Merge** (2+ parents) | A solid dot in `lane(row.lane)`. No portrait, no ring, no letters. | `MERGE_DOT` **8** at every pitch. |
| **HEAD** | The node as above, plus the existing ring: `HEAD_RING` 1.5 pt in `foreground`, `HEAD_GAP` 2 pt outside the node. That is 27 pt across around a 20 pt node, inside the 34 pt row. | `head_ring(pitch, merge)` reads the node's radius as now. |
| **Stash** | A hollow circle with a dashed 1.5 pt `muted_foreground` ring (`DASH` 3, gap 3), filled `background`, with no portrait. It replaces the rounded square. `foreground` ring while selected. | `STASH_MARK = NODE − STASH_INSET 5`: 15. |
| **Work in progress** | The existing hollow 2 pt ring in `muted_foreground`, now at `NODE` (20), and the dashed line down to HEAD. | 20 |

Lines stop at the node's edge (`Geometry::edge`): the node's radius, the
dot's radius (4) on a merge, or out past the HEAD ring on HEAD.

### 2.3 Connectors

The connectors keep `graph::join`'s shape: they run along the row's middle
from the node's edge, then turn a quarter circle into the other lane's
vertical. The turn's radius changes:

`Geometry::turn(dx) = (TURN × pitch).min(dx.abs()).min(row_h / 2)`, with
`TURN` = 0.5: **11** (the pitch is always 22).

At today's radius (up to half the row, 17) the curve reads as a slant on
adjacent lanes. A half-pitch radius gives the run, a round corner and then
a vertical. The run grows the further the lane is. With a 20 pt node and
pitch 22, an adjacent fork runs 1 pt and then turns, and a merge dot's
connector runs 7 pt and then turns. The elliptical fallback (`rx` narrowed
when the gap is short) stays as it is.

### 2.4 The band and the bar (each commit row and each stash row)

Inside the graph column, behind the canvas:

| Part | Geometry | Fill |
|---|---|---|
| **Band** | From 13 left of the row's mark's centre (`centre − half the band's height`) to `graph_w − BAR`, y from `BAND_INSET` 4 to `ROW_H − 4` (26 tall). The leading end is a full semicircle (radius 13), centred on the mark. Around a 20 pt node it shows as a 3 pt rim of the tint; a smaller mark (an 8 pt merge dot, a 15 pt stash mark) sits inside the cap, so the band shows a rounded end around it and never a squared-off end above or below it. The trailing end is square. | `t::lane_band(lane, selected)`; on a stash row `t::stash_band(selected)` |
| **Bar** | x from `graph_w − 3` to `graph_w`, the same y as the band (26 tall), square. | `t::lane(lane)`; on a stash row `muted_foreground` |

- `graph_w` is the **resolved** column width (`fit.graph`), not the lane
  maths, so the band and bar stay at the edge when the graph is capped or the
  user has resized the column.
- The canvas (lines and curves) is clipped at `graph_w − BAR`, so no lane
  draws over the bar.
- Lines of other lanes that pass through the band are drawn over it, as in
  the reference. Paint order, back to front: row hover or selection fill,
  band, bar, canvas (ref line, lines, curves, merge dot, stash mark, HEAD
  ring), portrait view.
- **A node past the column's edge** (a far lane in a graph with many
  lanes, or a narrow column): its row is still discoverable. The bar, in
  the lane's colour, sits at the message column as always, and the band
  runs in from the column's leading edge to the bar, square at both ends
  (no cap, as no node is there), in the lane's tint. The ref line, when
  the row has chips, runs on to the edge. So the eye can follow a row's
  colour from its words to the left edge and tell which lane it belongs
  to, even though the node is out of sight; widening the column brings the
  node into view.
- **The work in progress row has no band and no bar.** It is not history
  yet, and its hollow ring and dashed line say so. Its message starts at the
  same x as every row (the bar's 3 pt is empty).
- **Skeleton rows**: a 20 pt `skeleton` disc on lane 0 and no band. Their
  bars start at the same x as a summary.

The summary starts `GAP` 12 after the bar, at `graph_w + 12`. The message
column's fill stays `background`. Hover (`muted`) spans the whole row,
so it shows in the gap between bands, under the translucent band, and behind
the message. Selection (`selection_fill`) starts at the graph column's
trailing edge: the chips and the graph keep their ground, and the deepened
band marks the row there.

### 2.5 Not built from the reference

- **Faint per-lane hairlines across the empty graph** (optional in the
  request; principle 4). The existing 1 pt ref line from the column's leading
  edge to a node with chips stays. It is the one horizontal line in that
  area, and it carries meaning.

**The edge shadow.** A 20 pt strip (`t::SHADOW_W`) on the graph's side of
its trailing edge, ending at the bar (`graph_w − BAR − 20` to `graph_w −
BAR`), full row height (so it is continuous across the gaps between bands),
pointer-transparent, over the canvas and the portraits, on every commit and
stash row and on the work in progress row. It is the message column's
leading edge casting a soft shadow over the lanes beside it, as in the
reference, and it is what the clipped lanes sink into. A horizontal gradient
from clear at its left to `t::edge_shadow(true)` (ink at 12% in light,
`background`'s darkest at 60% in dark) at the bar. It lies left of the bar and
so never touches text.

### 2.6 The graph column's width: the cap comes back

With no user override (`cols.graph == None`), `resolve_cols` applies
`history-rows.md`'s order again, with one change: **the refs shrink after
the id drops** (it was before). Drop the date, drop the id, shrink the
refs toward `REFS_MIN`, drop the author, then cap the graph toward
`GRAPH_MIN` 96 until the summary has `SUMMARY_MIN` 240 (`t::row_fit`
computes the same). The reason: on a small repository at the default window
the HEAD chip truncated to `m…` while the id column, which the eye needs
less, kept its room. A capped graph clips its lanes at a real pixel edge
(§2.4). A width the user dragged is honoured as now. The header reads
`GRAPH` whenever the column is at least the label's width.

### 2.7 Stashes: no lane held for a base that is not loaded

A stash row's connector (a dashed lane down to its base) is drawn
**whenever its base is among the loaded rows**, however far below it. A stash
whose base is **not loaded** is laid out as having no parents: its mark
stands alone, with no connector and no lane held below it, as
`stash-graph.md`'s unreachable case already draws. (A lane held for a base
that never arrives in the loaded rows would run to the bottom edge and widen
the graph; crepe has 29 stashes whose bases are thousands of rows down.)
Placement is unchanged: by time, never below a listed base
(`graph::weave`), so the newest stashes still show at once.

- `weave_stashes` gives a stash its base as parent when the base is listed,
  and none otherwise. `layout_kinds` does not change. (An earlier version of
  this design cut a connector to a base more than 200 rows below,
  `STASH_REACH`. In crepe that left none of the 29 connected, so the cut is
  gone.)
- When a later page loads the base, the stash gets its connector on that
  relayout (a paging relayout already happens).
- The accessible label keeps `made on <short id>` (the first parent's id is
  known even when the base is not loaded). It says
  `, base commit not in the history` only when the whole history is loaded
  and the base is not in it (as now).
- Result for crepe: lanes are held only for stashes whose base is loaded;
  none runs to the bottom edge for a base that is not.
- **Pass-through lanes draw on a stash row** like on a commit row, whatever
  the row's lane and selection: the row's lanes that run top to bottom
  (`Row::passes`) are stroked first, behind the ref line and the stash mark
  (`graph::strokes`; a test pins it, with a stash on a far lane).

---

## 3. Components

### 3.1 The graph node (`graph_avatar_dot`, `src/shell/history.rs`)

This keeps the existing positioned view over the canvas (one per recycled
row). It changes as follows:

| State | Look |
|---|---|
| **Rest, portrait loaded** | 20 pt circle: the 2 pt `lane(lane)` ring (`border_2`) round a 16 pt `image(url)` that fills the circle (`object_fit` cover, `rounded_full`, `overflow_hidden`). |
| **Rest, no portrait** (not on GitHub, gh signed out, not answered yet, failed) | The same ring round a disc of `avatar_color(hue)` with `initials` (two letters, as `controls::initials`) at 9 pt medium (12 until 0.1.53) in `primary_foreground`. The node is 20 pt at every lane count, so the letters always show. |
| **Loading** | The initials disc. The image is laid over it and fades in when it loads (`Image::fade_duration(FAST)`, 0 under reduced motion). |
| **Merge** | The view is hidden. The canvas draws the 8 pt dot. |
| **Stash / WIP** | The view is hidden. The canvas draws the mark. |
| **Hover / pressed** | Unchanged. The row's wash is behind it. The node takes no pointer (`PointerEvents::None`). |
| **Selected** | Unchanged. The band behind deepens (§2.4). |
| **Focused** | The node is not a focus stop. The row shows no ring: its wash and band mark it. |
| **Disabled** | n/a. |

The image is decorative and stays `accessibility_elements_hidden`. The
author's name is already in the row's label.

**Where the portrait comes from.** GitHub's answer to the checks query that
already runs for the rows in view (`hubbing.want_checks`, B3). Add
`author{avatarUrl(size:64) email}` to `checks_query`'s `...on Commit`
fragment. `parse_checks` returns it alongside, and `Hubbing` keeps
`avatars: HashMap<String /* lower-case e-mail */, String /* url */>`. A row
looks its author's e-mail up there, so one answered commit gives the
author's portrait on every row. That makes no new request and uses no new
host. Never use Gravatar or any other service, because that would send
authors' e-mail hashes off the machine. Stash rows are not asked (as now).
The author column's 20 pt avatar stays as it is (initials). This change is
the graph's.

### 3.2 The band and bar

These are two absolute views in the graph cell of `commit_row`, before the
canvas, with `pointer_events None` and `accessibility_elements_hidden`. They
are plain `view()`s and not canvas paint, so their colour can transition
(§7) without repainting lines.

| State | Band | Bar |
|---|---|---|
| Rest | `lane_band(lane, false)` (light 26 %, dark 16 % of the lane) | `lane(lane)` |
| Row hover | Unchanged. The `muted` wash shows through it and around it | Unchanged |
| Row pressed | Unchanged. The `secondary` press shows through | Unchanged |
| Selected | `lane_band(lane, true)` (44 % / 32 %) | Unchanged |
| Focused (list has the keyboard) | As selected, with no ring | Unchanged |
| Stash row | `stash_band(selected)` | `muted_foreground` |
| Disabled | n/a | n/a |

### 3.3 Existing controls, unchanged

`ref_chip` / `ref_stack` (the refs column), `selection_fill`, `avatar_bound`
(author column), `matched_text` (search), `skeleton`. No new control in
`src/ui/controls.rs`.

---

## 4. Tokens

No new colour in `theme.json`. Every fill derives from existing tokens.

**Colour roles added in this change** (`src/ui/theme.rs`):

| Role | Light | Dark |
|---|---|---|
| `lane_band(i, false)` | `lane-i` at 26 % | `lane-i` at 16 % |
| `lane_band(i, true)` | `lane-i` at 44 % | `lane-i` at 32 % |
| `stash_band(false)` | `muted-foreground` (#7a7a84) at 18 % (`STASH_BAND`) | `muted-foreground` (#8d8d97) at 16 % |
| `stash_band(true)` | at 34 % (`STASH_BAND_SELECTED`) | at 32 % |

(`t::BAND = (0.26, 0.16)`, `t::BAND_SELECTED = (0.44, 0.32)`; light raised from 12 % / 26 % to 18 % / 34 % and then to 26 % / 44 % on 2026-12-15 for a more saturated graph. Stash rows keep 18 % / 34 % (`STASH_BAND`).) Over
`selection` (#eaf0fe / #222a42) the 44 % / 32 % band is still a clear step
from a neighbouring unselected band. Dark takes more alpha because the same
share of a light hue over #161618 reads fainter.

Existing tokens used: `lane-0…7` (lines, ring, merge dot, bar),
`avatar-0…15` + `primary-foreground` (initials disc), `muted-foreground`
(stash, WIP), `foreground` (HEAD ring), `background`, `muted`, `secondary`,
`selection`, `ring`, `skeleton`.

**Geometry** (`src/ui/theme.rs`, `graph`):

| Token | Value | Status |
|---|---|---|
| `RING` | 2 | added |
| `MERGE_DOT` | 10 → **8** (0.1.53) | added |
| `BAND_INSET` | 4 | added |
| `BAR` | 3 | added |
| `TAIL` | 24 | added |
| `TURN` | 0.5 (× pitch) | added |
| `PITCH` | 24 → 30 → **22** (0.1.53), never shrunk | the implementer changes it |
| `NODE` | 18 → 26 → **20** (0.1.53), never shrunk | the implementer changes it |
| `ROOMY_LANES` | 12 → **10**: the most lanes the *natural* column width shows | the implementer changes it |
| `width(lanes)` | `INSET + min(lanes, ROOMY_LANES) × PITCH + TAIL + BAR` | the implementer changes it |
| `mark(merge)`, `STASH_MARK`, `head_ring(merge)` | merge → `MERGE_DOT`; no pitch argument | the implementer changes it |
| `PITCH_MIN`, `pitch(lanes)`, `node(pitch)`, `STASH_MIN`, `LETTERS_MIN` | gone: nothing shrinks | the implementer removes them |
| `SHADOW_W` | 8 → **20**, on the graph's side of the bar | the implementer changes it |
| `MERGE_MIN`, `MERGE_LINE_THIN`, `merge_line` | no longer used | the implementer removes them |

The added ones carry `#[allow(dead_code)]` until the graph uses them.

---

## 5. States

| State | Behaviour |
|---|---|
| **Empty** (no commits) | "No commits yet" as now. No bands. |
| **Loading** (first read) | Skeleton rows (20 pt discs, no band). Then the entrance (§7). |
| **Portraits loading** | Initials discs. Each portrait fades in when it arrives. The rows do not move. |
| **Not on GitHub / gh signed out / query error** | Initials discs, and no error is shown for portraits (the checks' own states are unchanged). |
| **A portrait URL fails** | The initials disc stays (`on_error` does nothing). |
| **Long text** | Unchanged: the summary truncates to one line. Bands never hold text. |
| **Many lanes** (crepe, about 60) | Pitch stays 22 and nodes 20 pt, with their letters. The column keeps its width (natural: ten lanes; capped to leave the summary 240 pt where the pane is narrow; or as dragged). Lanes past it are clipped under the message column's shadow, and their rows keep the bar and a band in the lane's tint (§2.4). |
| **Many stashes** (crepe, 29) | A stash takes a lane (dashed, to its base) only when its base is loaded. The rest stand alone with a neutral band. The header reads `GRAPH`. |
| **Search results** | Unlimited results: laid out and banded as the history. Limited results (`mark_only`): each mark on lane 0 with lane 0's band. Matched text lighting is unchanged. |
| **Selected** | The `selection` wash from the graph column's trailing edge on (the refs and graph columns keep their ground), with the band deepened to 44 % / 32 %. |
| **Keyboard focus** | No ring on the selected row; the wash and the deepened band mark it. |
| **HEAD** | The node with its `foreground` ring. Lines stop outside the ring. |
| **Work in progress** | Hollow ring at 20 pt, dashed to HEAD, with no band or bar. |

---

## 6. Keyboard and accessibility

Nothing changes. The list stays one Tab stop. ↑ ↓ ⇞ ⇟ Home End ⌘↑ ⌘↓ step,
Space opens the diff, ↩ goes into the details, and paging across the end
works as now. The row's role (Button), label (`<summary>, <author>, <date>,
commit <id>[, merge][, HEAD][, refs]`) and `selected` state are unchanged.
The stash label is as in §2.7. The canvas, the band, the bar and the
portrait are `accessibility_elements_hidden`.

Colour is never the only carrier. The lane is also the node's column and
its connectors, and merge versus commit is shape (dot versus portrait).
Lane hues hold 3:1 against `background`, `muted` and `selection` (existing
`t::lane` rule), which covers the ring, the dot and the bar.

---

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| First read: lines draw down, nodes pop | existing entrance (`entrance.rs`, `Parts.line`, `scale`, `alpha`) | `ENTRANCE` 420 ms | none (existing) |
| First read: band and bar | bound to the entrance's `text` part (opacity), so they come in with the words after the node has popped | inside `ENTRANCE` | none |
| A new commit or stash lands at the top | the row's `arrive` motion (existing), which carries band, bar and node with it | `BASE` 240 ms, ease-out, opacity + translateY −`SLIDE` 8 | appears at once |
| Selecting a row | band: `transition_colors` from rest to selected strength, alongside `selection_fill`'s wash | `FAST` 180 ms, ease-out | instant |
| Row hover | existing `transition_colors` on the row; the band does not change | `FAST` 180 ms | instant |
| Portrait arrives | `Image::fade_duration` over the initials disc | `FAST` 180 ms | 0 (instant) |
| Graph widens or narrows (lanes change, cap engages) | existing column fit: a jump glides, a listing change does not (`history-rows.md`) | `BASE` 240 ms | instant |
| A stash gains its connector when its base's page loads | none: a paging relayout below the fold; animating one lane across many rows could not be followed | — | — |
| Lanes past the column's edge | none: they are clipped, nothing resizes | — | — |

---

## 8. Acceptance criteria

Shoot crepe (`scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> history light|dark`)
at the default size and with `GITHAGO_SIZE=1100x800`, and a small repository
(githago itself) at the default size. Use the `commit` scene for a selected
row and the `stash` scene for a selected stash.

- [ ] crepe's history shows the message column in both appearances at both sizes. The column header reads `GRAPH`, not `G`. The summary is at least 240 pt wide when the pane allows it; in a pane too narrow for that (crepe at `GITHAGO_SIZE=1100x800`, about 210 pt) the floors `REFS_MIN` 72 and `GRAPH_MIN` 96 hold and the summary takes what is left.
- [ ] No dashed stash lane runs to the bottom edge of the loaded rows. A stash whose base is loaded has its dashed connector to it, however far below; one whose base is not loaded shows its mark alone with no connector.
- [ ] Commit nodes are 20 pt circles (at ≤ 10 lanes): an author photo where GitHub has one, otherwise a coloured initials disc, each inside a 2 pt ring of the lane's colour.
- [ ] Merge commits are an 8 pt solid dot in the lane's colour, with no photo or letters.
- [ ] Each commit row has a band in its lane's hue from the node to the graph column's edge, round end concentric with the node (a 3 pt rim of it round the node) and square at the edge. Bands of neighbouring rows are separated by an 8 pt gap. In dark, the bands are visible but not loud.
- [ ] A 3 pt bar in the row's lane colour sits at the graph column's trailing edge, as tall as the band, and the summary starts 12 pt after it on plain `background`.
- [ ] The message column's leading edge casts a soft 20 pt shadow over the graph's trailing end, left of the bar, in light and dark, continuous across rows including the work in progress row, and never over text. There is no other shadow, and no new border.
- [ ] Branch-offs and merges run horizontally from the node, then turn into the lane with a visibly round corner (about 11 pt at full pitch). There are no slanted segments.
- [ ] Lanes are 22 pt apart and nodes 20 pt at every lane count (crepe, about 60 lanes, included). The graph column keeps its width and never pushes the summary under 240 pt while the pane allows; lanes past its edge are clipped under the shadow, and their rows keep the lane-coloured bar and a band running in from the column's left edge.
- [ ] The selected row reads clearly: the selection wash from the graph's edge on (none behind the chips or the graph), a band visibly deeper than its neighbours, and no focus ring, with or without the keyboard. Hovering a row shows the `muted` wash in the gaps and behind the message.
- [ ] HEAD's node keeps its outer `foreground` ring, and it fits inside the row.
- [ ] Stash rows have a dashed hollow circle (20 pt), a grey band and a grey bar, with no photo. Their chips and summaries are unchanged.
- [ ] The work in progress row has a 20 pt hollow grey ring, a dashed line to HEAD, and no band or bar. Its text lines up with the summaries below it.
- [ ] Skeleton rows show 20 pt discs, and their bars line up with the summaries that replace them.
- [ ] Message and sha search, paging past the first 2000 rows, ↑ ↓ / Home / End navigation and the context menus behave as before.
- [ ] With reduced motion on, selecting a row and a portrait arriving change instantly, with no fade.
- [ ] Scrolling crepe's history is as smooth as before. Portraits arrive without extra GitHub requests (the checks batch carries them), and no request goes to any host but GitHub.
