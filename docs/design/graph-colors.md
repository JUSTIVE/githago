# Graph colors: Depth, Branch or Author

Amends `docs/design/graph-bands.md` (lane colours, bands, chips),
`docs/design/history-rows.md` (the node ring) and `docs/design/settings.md`
(the Appearance page). Code it touches: `src/settings.rs` (a new
`GraphColors` field), `src/shell/settings.rs` (`appearance`), `src/store.rs`
(a colour pass beside `rows`), `src/graph.rs` (the pass and its tests),
`src/shell/history.rs` (`row_info`, `paint`, `graph_avatar_dot`, `row_band`,
the band's bar, the chips), `src/git.rs` (the trunk's name, §2.4).

No `theme.json` or `src/ui` change: the eight `lane-0` to `lane-7` tokens and
every helper built on them (`t::lane`, `t::lane_tint`, `t::lane_band`,
`t::stack_edge`, `controls::ref_chip`, `controls::ref_stack`) already take a
palette index of any size (`i % 8`). What changes is the index the history
passes them: today it is always the lane, after this it is the row's
**ink**, chosen by the setting.

Version: HEAD is 0.1.4. The build bumps `Cargo.toml` (and `Cargo.lock`) to
**0.1.5** and its commit subject starts `0.1.5: …`.

## 1. Goal

The user chooses what a colour in the commit graph means: the lane it sits
in (**Depth**, today's behaviour and the default), the branch it belongs to
(**Branch**), or the person who wrote it (**Author**). With Branch on, a
branch keeps one colour wherever its lane runs and every time the repository
opens, so `develop` is always the same blue and a feature branch is
recognisable before its name is read. With Author on, one glance down the
graph shows who did the work.

The user opens Settings › Appearance, picks a segment under Author column,
closes Settings, and the history's node rings, lines, row bands, band bars
and ref chips all follow the new rule.

### Before (shot today on crepe, 1440 × 900)

- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/now-history-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/now-history-dark.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/now-settings-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/now-settings-dark.png`

What they show: each lane has one hue (lane 0 blue, 1 orange, 2 teal and so
on), so the colour says only how far right a commit sits. In crepe, eight
feature branches open one after another at lanes 1 to 7, and the eighth
wraps back to lane 0's blue, matching `develop`. The same feature reopened
after a fetch can land on another lane and change colour. Appearance today
lists Appearance, Accent, Zoom, Author column, then two switches.
(The scratchpad is temporary; re-shoot with `scripts/shot.sh` if they are gone.)

### How each principle is served

| Principle | In this design |
|---|---|
| Clean, light, open, fast | One more setting, on the existing page, and one segmented control. It adds no element, line or layer to the history. Colours are worked out **once, when the rows are built** (§2.3). Scrolling, selecting and painting read an index; they never hash a name. Switching the mode recolours without laying the graph out again. |
| Celebrate typography | The setting is a Heading (14 medium) with a Meta line (12, `muted_foreground`) under it and Body segments: the same ramp as Author column above it. The segments are words, not swatches or icons. In the history the colour never replaces text: branch names stay in the chips and author names stay in the author column and the row's label. |
| Alive in motion | The choice's fill slides to the chosen segment (`motion::BASE`, ease-in-out), as every `choice` does. The recolour itself is not animated: it happens behind Settings, which covers the history, so the user never sees the change happen (§7). Selection, entrance and band transitions keep their motion and use the new colour. |
| Content, not chrome | The new meaning goes onto the content: the graph's own lines, rings and bands. Nothing new goes onto the chrome. There is no legend, no colour key in the toolbar and no badge. The chips the history already has are the key in Branch mode, and the author column is the key in Author mode. |
| Authentically digital | Flat colour from the existing eight-hue palette. No gradients, shadows or new tints. A colour comes from a name by a hash, and the result is stable and exact. Nothing in the graph imitates a material. |

## 2. Layout and behaviour

### 2.1 The setting

Settings › Appearance, directly **under Author column** and above the
"Stashes in history" switch. It is built exactly like Author column:
`setting(label, description, choice(...))`.

```
Author column                                      Heading 14 medium
How authors appear in the commit history.          Meta 12, 4 pt under
[ Avatar ][ First letter ][ Avatar + letter ]      choice, 8 pt under
                                                   24 pt (gap_6)
Graph colors                                       Heading
What a color in the commit graph follows: its      Meta, 4 pt under
lane, its branch, or its author.
[ Depth ][ Branch ][ Author ]                      choice MD, 8 pt under
                                                   24 pt
(•) Stashes in history
```

- Label: **Graph colors**. Description (Meta): **"What a color in the
  commit graph follows: its lane, its branch, or its author."** It wraps
  inside the 560 pt column. It is one line at 100 % and two at 150 %.
- Segments, in this order: **Depth**, **Branch**, **Author**. They are text
  only, with no glyph, like Author column. They are left-aligned on the
  column's spine. They are 28 pt tall (`size::MD`), 12 pt side padding,
  2 pt apart, as in `settings.md` §2.
- Default: Depth. A settings file without the field, or with an unknown
  value, reads as Depth.

### 2.2 What the colour applies to

Every place the history paints from the lane palette takes the row's
**ink** instead of its lane:

| Element | Today | After |
|---|---|---|
| Node ring (avatar disc's ring, `graph_avatar_dot`) | `t::lane(row.lane)` | `t::lane(ink.node)` |
| Merge dot | `ink(lane)` | `t::lane(ink.node)` |
| Lines and curves (`graph::strokes`) | `t::lane(stroke.lane)` | the stroke's ink, by the rule in §2.3 |
| Ref line (chips → node) | `ink(lane)` | `t::lane(ink.node)` |
| Row band (`row_band`) | `t::lane_band(lane, sel)` | `t::lane_band(ink.node, sel)` |
| Band's bar at the graph's trailing edge | `t::lane(lane)` | `t::lane(ink.node)` |
| Ref chips and stack edges (`ref_chip`, `ref_stack`) | `lane` = `band_lane ∪ row.lane` | `ink.node` (a WIP row: its HEAD commit's `ink.node`) |

These are unchanged in every mode:

- Stashes: neutral mark, dashed connector, `stash_band`.
- A worktree's work in progress: hollow ring, dashed line. Its band, bar and
  chip take its HEAD commit's **ink** (today: its HEAD commit's lane).
- The HEAD ring (`foreground`).
- The avatar's own disc colour (`avatar-*`, per person).
- The Insights charts and the rail's monograms. They are not the graph.

The palette never changes: each mode only chooses which of `lane-0` to
`lane-7` a row gets.

### 2.3 The rule for each mode

Each row gets `node`, an index 0 to 7, plus the ink of every lane that
enters the row from its top edge (`above[i]`). The ink leaving a lane at the
row's bottom edge is the next row's `above[i]`. One rule then colours every
stroke in all three modes. **A line takes the colour of the commit it leaves
from.**

| Stroke (`graph::strokes`) | Ink |
|---|---|
| Line passing through lane `i` | `above[i]` |
| Own lane, top edge → node | `above[lane]` |
| Own lane, node → bottom edge | `node` |
| Merge-in curve from lane `j` | `above[j]` |
| Fork-out curve to lane `j` | `below[j]` (the ink the new lane carries down) |

**Depth** (default): `node = lane % 8`, `above[i] = i % 8`. This must be
pixel-identical to 0.1.4. No per-row storage is needed; the pass can return
"Depth" and let the painter use the lane.

**Branch**: a lane carries a **strand**, a named line of commits.

1. **Naming.** A strand's name is decided by rank. Highest first:
   1. **Trunk**: the repository's default branch (§2.4).
   2. **A branch name**: a local branch, or a remote branch with its
      `<remote>/` stripped (so `feature/x` and `origin/feature/x` are one
      name).
   3. **A merge's branch**: for a strand opened by a merge's second parent
      with no branch at that parent, the name parsed from the merge's
      subject. Accept `Merge pull request #N from owner/<name>`,
      `Merge branch '<name>'[ of …][ into …]` and
      `Merge remote-tracking branch '<remote>/<name>'`.
   4. **Unnamed**: the strand's first commit id.
2. **Opening.** A commit that no lane waits for (a tip) opens a strand named
   by its own refs (rank 1 or 2). With no ref, it is named by its id
   (rank 4). A fork-out opens a strand for the parent: it uses the parent
   commit's own branch refs if it has any (look them up through an id → row
   map built once per pass), else the merge-subject name, else the parent's
   id.
3. **Continuing.** A commit that takes a lane continues that lane's
   strand. In a commit waited for by several lanes, the best-ranking strand
   among them (lowest rank; on a tie the lane `graph::layout` takes) carries
   on, so the trunk survives a join even under a newer feature tip. The other
   lanes end there.
4. **Renaming down a lane.** At a commit with a branch ref, the strand takes
   that ref's name **only if it ranks higher** than the strand's current
   name. So `feature/x` sitting on top of `develop` colours its own commits
   in the feature's colour. From `develop`'s tip down, the lane is trunk.
   A stale `backup/…` branch pointing into `develop` does not recolour
   `develop`, because it ranks lower.
5. **Colour.** Trunk takes `lane-0`. Any other name takes
   `1 + hue_of(name) % 7` (`controls::hue_of`, FNV-1a + SplitMix, which is
   case-folded). So trunk is never shared, and the same name gives the same
   hue on every launch and every machine. Two different branches can share
   one of the seven hues. This is accepted, because stable colours matter
   more here than unique ones; the chips name them.

**Author**: `node = hue_of(email) % 8`. The email is trimmed and lowercased,
or the author's name when the email is empty. `above[i]` is the node ink of
the last commit that left lane `i` (rule above). A merge's fork-out curve
therefore takes the merge's author colour, and the line down to the parent
stays in that colour until the parent's node.

**Rows of a limited search** (`Row::mark_only`, no lines): Depth and Branch
give `lane-0`, because a mark with no strand has no branch. Author gives the
author's colour. A search that is not limited (`Some(false)`, real
parentage) runs the pass over its own rows like the history.

### 2.4 The trunk

The trunk is the branch `<remote>/HEAD` points at, for the upstream remote
(`origin` when there is no upstream). Read it with the refs the snapshot
already lists: add `%(symref)` to `REFS_FORMAT` so `refs/remotes/origin/HEAD`
reports its target. This adds no new git call. With no `<remote>/HEAD`, use
the first of `main`, `master`, `develop`, `trunk` that exists locally or on
the remote. With none of these, no strand ranks as trunk and every name
hashes into lanes 1 to 7. (In crepe the trunk is `develop`.)

### 2.5 Where and when it is computed (performance)

- A new memo beside `Store::rows`, `inks`, depends on: the rows, the listed
  commits (ids, parents, refs, email, author, summary), the trunk, and the
  setting. It does **not** depend on the selection, the scroll position,
  the search query text, the appearance or the zoom.
- One pass, newest first, in the same order as `layout`: O(rows × live
  lanes). Each distinct name or email is hashed once, through a `HashMap`
  cache that lives for the pass.
- Storage per row has no heap allocation. Store `node: u8` and `above` as
  64 lanes × 3 bits packed into `[u64; 4]` (16 lanes a word, so lane 63 fits), in a `Vec` parallel to `rows`.
  Depth stores nothing.
- Changing the mode reruns only this pass, not `layout`. Changing the
  selection reruns neither.
- `row_info` copies the row's `node` (and the WIP's HEAD ink) into
  `RowInfo`, and `paint` reads `above`/`below` by index. Neither hashes or
  scans.
- Budget on crepe (17k commits, a debug build is fine to measure): the pass
  takes ≤ 20 ms. Scrolling and moving the selection with ↑/↓ feel the same
  as in Depth.

## 3. Components

- **`ui::controls::choice`**, unchanged: label "Graph colors", options
  `(None, "Depth", "Color by lane depth")`,
  `(None, "Branch", "Color by branch")`,
  `(None, "Author", "Color by author")`, `focus: None`. Its states are the
  existing ones (settings.md §2, "Segmented choice"):
  - rest: no container fill, unselected text `muted_foreground`;
  - hover: `muted` fill on the hovered segment;
  - pressed: the hover fill, one step stronger (the control's own);
  - focused: the focus ring on the chosen segment (one Tab stop);
  - selected: `secondary` fill behind the segment, which slides between
    segments, and `foreground` text;
  - disabled: never. The setting is always available, including when no
    repository is open, because it is saved for the next history shown.
- **`ui::controls::setting`**, unchanged.
- **`ref_chip` / `ref_stack`**, unchanged. Their `lane` parameter already
  means "palette index". The history passes `ink.node`.
- **New in `src/settings.rs`** (not `ui`): `GraphColors { Depth (default),
  Branch, Author }`, serde `snake_case` (`"depth"`, `"branch"`,
  `"author"`), with `ALL` and `name()` like `AuthorDisplay`. Add a
  `Settings::graph_colors` field, and extend the round-trip test.
- **New in `src/graph.rs`**: the pass (`inks(...)`) and its ink type, with
  unit tests: Depth equals the lane, a branch keeps its colour across a lane
  change, trunk is `lane-0`, the rename-by-rank rule, the merge-subject
  parse, and a fork-out's ink equals the next row's `above`.

No new control and no new variant.

## 4. Tokens

Existing only:

| Token / helper | Used for |
|---|---|
| `lane-0` … `lane-7` (`t::lane`) | rings, lines, merge dot, ref line, band bar |
| `t::lane_band(i, selected)` (BAND, BAND_SELECTED) | row band |
| `t::lane_tint(i, head)` (LANE_TINT) | chip fill |
| `t::stack_edge(i, depth)` | ref stack edges |
| `secondary`, `muted`, `muted_foreground`, `foreground` | the choice |

No new token and no raw colour. Branch and Author index into the same
eight hues, so every contrast promise in `t::lane`'s doc (3:1 against
`background`, `muted`, `selection`) and in `light-saturation.md` still holds.

## 5. States

| State | Behaviour |
|---|---|
| Empty repository / no commits | Nothing to colour. The setting still saves. |
| Loading (history skeleton, first page) | The skeleton is neutral as today. When the rows arrive the pass runs with them. A later page appended (`more`) extends the pass (or reruns it; it is ≤ 20 ms). Already-shown rows keep their colours, because a pass over newer rows never depends on rows below. |
| Error loading the history | Unchanged: no graph, no colours. |
| Fetch / refresh | Branch: a branch keeps its colour (its name did not change). A branch deleted after a merge keeps its colour when the merge subject names it. Author: unchanged. Depth: as today, lanes may shift. |
| Long branch names | Irrelevant to the colour: a name of any length hashes to one index. The chip truncates as today. |
| Detached HEAD, no remote, no trunk found | Branch still works: no strand ranks as trunk, so names hash into hues 1 to 7 (§2.4). |
| Many items (17k commits, 60+ lanes) | Per row: 25 bytes and no allocation. Lanes past `MAX_LANES` fold into the last one, as today, and take that lane's ink. |
| Many authors / many branches | Eight hues (seven for branches): collisions are expected and accepted (§2.3). The names on chips and in the author column disambiguate. |
| Unnamed strand (no ref, no parsable merge) | Coloured by its first commit id: stable across launches, since commit ids don't change. |
| Stash, worktree WIP | As §2.2: neutral, or the HEAD commit's ink. |
| Limited search results | Lane-0, or the author's colour in Author mode (§2.3). |
| Selected row | The band deepens as today (`BAND_SELECTED`) in the row's ink. A selected chip's fill is still `background`. |
| Keyboard focus in the history | Unchanged; the focus ring is not a lane colour. |

## 6. Keyboard and accessibility

- The choice is one Tab stop, between Author column's choice and the
  "Stashes in history" switch. ←/→ (and ↑/↓) move and choose at once, as
  every `choice` does. Space and Return do nothing extra.
- No menu command or shortcut. Author column has none either; this is a
  set-once preference.
- Accessible names: the group is "Graph colors". The segments are "Color by
  lane depth", "Color by branch" and "Color by author", each with
  `checked`/`selected` state from `choice`. The description is the group's
  hint (as `setting` gives every control).
- Colour is never the only carrier of meaning. Each row's accessible label
  already says its author and every ref name at it
  (`"<summary>, <author>, <date>, commit <sha>, …, <refs>"`). It does not
  change, and no colour name is announced.
- Contrast: the same eight tokens, so ≥ 3:1 against `background`, `muted`
  (hover) and `selection` in both appearances. Chip text stays
  `foreground`.

## 7. Motion inventory

| Change | Tool | Duration / easing | Reduced motion |
|---|---|---|---|
| Choosing a segment (click or arrow) | The `choice` fill's `animated_value` translate (existing) | `motion::BASE` 240 ms, ease-in-out | Jumps to the segment |
| Graph recolours after the mode changes | **None**: the colours swap in one frame | — | — |
| Row selection's band deepening (existing) | `transition_colors` (existing) | `motion::FAST` 180 ms, ease-out, in the row's ink | Instant (existing behaviour) |
| Rows entering (history entrance, existing) | The existing entrance, unchanged; the lines it draws down use the new inks | As today | As today |

Why the recolour has no motion: the change happens on the Settings page,
which covers the history. By the time Settings closes, the history is
already in the new colours, and an animation would play to nobody.
Tweening the colour of a 17k-row canvas would also mean repainting every
visible row for every frame, which the speed principle forbids. If Settings
is ever shown beside the history, revisit this: a `motion::FAST` crossfade
of the graph canvas would be the tool.

## 8. Acceptance criteria

Shots on crepe (`/Users/biscuit/git/cookieplace/crepe`) at 1440 × 900, both
appearances. Add scenes to `src/shell/scene.rs` for the shots:
`history-branch` and `history-author` (the history with the mode set for the
run, ephemeral), plus the existing `history` and `settings`.

- [ ] Settings › Appearance shows **Graph colors** directly under Author
      column and above "Stashes in history", 24 pt below Author column's
      choice. The Meta description is 4 pt under the label, and the choice
      is 8 pt under the description.
- [ ] Its segments read **Depth | Branch | Author**, text only, on the
      column's spine, the same height and spacing as Author column's.
      Depth is selected on a fresh settings file.
- [ ] `history` (Depth) in light and dark is pixel-identical to the 0.1.4
      shots (§1 "Before").
- [ ] `history-branch`: every commit of `develop` (lane 0 from its tip
      down) is `lane-0` blue. No other branch on screen is `lane-0`.
- [ ] `history-branch`: a feature branch's node rings, its line, its row
      bands, its band bars and its chip are one hue. The fork curve from
      its merge into it and the line down to its first commit are that same
      hue.
- [ ] `history-branch`: the top commit carrying a local `feature/…` chip
      above `develop` shows that feature's hue on its own rows only. From
      `develop`'s tip down the lane is blue.
- [ ] `history-branch`: quitting and reopening (or re-shooting) gives the
      same hue for every named branch. A branch that moved lanes after a
      fetch keeps its hue.
- [ ] `history-author`: all rows by the same author have the same ring,
      band and chip hue. The line leaving each commit downward is in that
      commit's author colour.
- [ ] In every mode, stashes stay neutral (grey dashed ring, grey band). A
      worktree WIP row's band and chip match its HEAD commit's row. The HEAD
      ring stays `foreground`.
- [ ] In every mode, a selected row's band is the deeper strength of the
      same hue, and the selected chip's fill is `background`.
- [ ] No colour outside `lane-0` to `lane-7`, and no new token or raw colour
      in the diff (`theme.json` unchanged).
- [ ] Arrow keys move the choice and the fill slides (240 ms). With Reduce
      Motion on, it jumps.
- [ ] VoiceOver reads "Graph colors" and "Color by branch, selected" (or
      the equivalent `checked` state).
- [ ] On crepe, the colour pass logs ≤ 20 ms (a temporary timing print is
      enough). Holding ↓ through the history in Branch and Author is as
      smooth as in Depth. Switching modes does not rerun `graph::layout`.
- [ ] `cargo build`, `cargo clippy` and `cargo test` pass, with the new
      `graph` tests (§3). `tests/branches.rs::branches_rename_delete_and_track`
      is a known flake at HEAD; it does not block.
- [ ] `Cargo.toml` and `Cargo.lock` say 0.1.5, and the commit subject
      starts `0.1.5: `.
