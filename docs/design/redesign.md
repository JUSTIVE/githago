# Redesign: the five principles, a top-tier graph

Covers every pane: rail, toolbar, sidebar, history (with the graph), changes,
commit details, diff, dialog, error bar and the empty window. Closes the
design gaps in `docs/quality.md` C1, C2, E5 (graph), G2, G4, G5 and G7
(history row labels).

The system stays as it is: githago's own flat `src/ui` layer on `nsh_base`.
That means neutral greys and one blue accent, fills instead of borders,
hairlines only between panes, no shadows, and the repository tabs as a
vertical strip at the far left. Nothing from nsh-metro.

Read alongside: `theme.json`, `src/ui/theme.rs` (the new `graph`,
`typography`, `size`, `radius` and `motion` tokens were added for this
brief) and `src/ui/icons.rs` (`Unified`, `Split`, `Alert` and `Copy` were
added).

---

## 1. Goal

The history is the product. The redesign makes the commit graph read at a
glance: curved lanes, distinct merges, a marked HEAD and working tree, and
refs that sit on their lane. It also gives type, space and motion the job
that boxes and labels do today.

The user reads the history and selects a commit to see its message and
files. They open a file's diff and go back. They stage files and commit.
They switch repositories in the rail. Each of these is quieter and faster
to read than it is now, and each change of state moves.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | Rows grow from 28 to 32 pt. The history's column header and the `BRANCH / TAG` column go, and the summary gets their 128 pt plus the header's 30 pt. The "Viewing 4" line, the composer's tab strip, the "Commit options" row and the changes pane's sort/branch strip go too. Skeletons appear only after 150 ms, so a fast read never flashes one. Each history row is one canvas plus a few texts, not about 29 views. |
| **Celebrate typography** | A seven-role ramp (`ui::theme::typography::Type`). **Hero** 24 light, **Title** 18 light, **Heading** 14 medium, **Body** 14, **Meta** 12 muted, **Eyebrow** 12 medium caps and **Mono** 12. Weights are light for 18 pt and up, otherwise regular plus one medium step. There is no semibold anywhere, and section glyphs are replaced by type alone. |
| **Alive in motion** | Selection washes in. The rail's selection slides. The diff travels in from the trailing edge and leaves faster. Sections fold with a turning chevron. Tabs cross-fade, dialogs rise, the error bar glides, a new commit lands and skeletons breathe. All of it is instant under reduced motion (section 7). |
| **Content, not chrome** | The toolbar becomes icon-only, with 16 pt glyphs and tooltips instead of 10.5 pt captions. Refs move inline, beside the summary they label. A disabled Commit is a quiet grey fill, not a 40 % accent slab. A clean tree hides the composer. |
| **Authentically digital** | Flat fills, 2 pt strokes, true circles and quarter turns drawn at device pixels by one canvas per row. No gradients, bevels or shadows. The dialog's edge is a 1 pt hairline. |

---

## 2. Layout

Points throughout. The window at 1440 × 900, left to right: rail 184,
sidebar 236, history (flex), right pane 360. The toolbar is 52 pt tall and
spans everything right of the rail; it is also the title bar.

### 2.1 Spines

- **Pane inset: 12 pt.** The toolbar's leading text, the sidebar's filter
  and section titles, the history's first lane inset (8 plus the half
  pitch, so about 16), the changes and details headers and the composer all
  start their content 12 pt from their pane's leading edge. The exception
  is the history graph, whose `graph::INSET` is 8 because the node's centre
  is what aligns.
- **Row centre line.** Every row (history 32, list rows 28, pane headers
  40) centres its glyphs and texts on one line. Mixed sizes within a row
  align by baseline.
- **Trailing edges.** Each pane's trailing content stops 12 pt from its
  edge. A scroll view sits against the edge and pads its content, not
  itself.

### 2.2 Rail (`src/shell/rail.rs`), 184 wide, `rail` fill

Folded to 56 (its tabs' marks), and Open repository's recent-repositories
step: see `docs/design/rail.md`.

- Top padding: `title_bar().top`, at least `TOOLBAR_H` (52), as today.
- Header: Eyebrow `REPOSITORIES`, 16 pt from the leading edge, 8 pt below it.
- Tabs: 44 tall, `mx 8`, `px 8`, radius `radius::md()`, 2 pt apart.
  - Monogram: 24 square, radius `radius::md()` (not `size × 0.28`), letter
    12 pt medium.
  - Then an 8 pt gap and two lines, 2 pt apart.
  - Line 1: the name, Body. The active tab uses medium, the only weight
    change.
  - Line 2: a 12 pt branch glyph, a 4 pt gap and the branch in Meta. When
    the tree has changes, a 6 pt `modified` dot follows the branch.
  - Close: SM icon button (24) at the trailing edge, revealed on hover or
    focus, as today.
- The selection is **one** `background` fill behind the active tab, which
  slides to the chosen tab (section 7). Tabs carry no fill of their own.
  Hover is `secondary`.
- Open repository: 36 tall, `mx 8`, `mb 12`. It shows a 24 square
  `secondary` fill, radius md, with a 14 pt Plus glyph, then an 8 pt gap and
  Body muted text. The dashed border goes.

### 2.3 Toolbar (`src/shell/toolbar.rs`), 52 tall, `background`, hairline bottom

> Superseded in part by `docs/design/dock.md`: the actions and Refresh
> moved to a floating dock at the bottom centre (`src/shell/dock.rs`). The
> top bar keeps the leading block (now flexible) and Search.

- Leading block (width `SIDEBAR_W − 12`, so it ends over the sidebar's
  edge):
  - Title: the repository name, 18/28 light, truncated.
  - Under it, 2 pt apart: a 12 pt branch glyph, the branch in Meta, and the
    remote status (`· Fetching…`) in Meta, coloured `primary`.
- Actions, centred in the space that remains: **MD icon buttons** (28
  square, 16 pt glyph), with no caption and a tooltip naming the action.
  - Groups `[Undo Redo] [Fetch Pull Push] [Branch Stash Pop] [Terminal
    GitHub]`, 4 pt apart within a group and 16 pt between groups.
  - The 14 pt spacer views go; the gaps belong to the parent.
- Trailing: `[Refresh] [Search]`, MD icon buttons, 4 pt apart. Refresh keeps
  `busy_icon_button`; only its size changes to MD.
- An action that has no handler yet (Undo, Redo, Branch, Stash, Pop,
  Terminal, Search) is **disabled**, not a press that does nothing. A
  disabled button has 0.35 opacity, no hover and no press.

### 2.4 Sidebar (`src/shell/sidebar.rs`), 236 wide, `sidebar` fill, hairline trailing edge

- Filter: an MD field (28), 12 pt inset all round (`px 12`, `pt 12`,
  `pb 8`), placeholder `Filter`, with the search glyph inside its trailing
  edge as today. The "Viewing N" line goes. ⌘⌥F focuses the field and its
  tooltip says so.
- Sections (`ui::controls::section`): header 28 tall with `px 12`.
  - The title is Eyebrow, then the count in Meta tabular right after a
    6 pt gap, then a flexible space, then a 12 pt chevron that turns.
  - The section glyphs go: type carries the group.
  - Sections are 8 pt apart.
- Rows (`sidebar_row`): 28 tall, with a fill inset 6 pt each side and a
  14 pt glyph whose leading edge sits on the 12 pt spine, under the
  section title's first letter. Then an 8 pt gap and the name in Body.
  - The current branch is medium, with a 6 pt `primary` dot in a fixed
    trailing slot. It has **no fill**: a fill means selection.
  - A ref row is now pressable: it selects that commit in the history and
    scrolls it into view (C4). It is `selected` (the `sidebar_accent` fill)
    while its commit is the selected one.
  - Worktree rows keep the folder in Meta at the trailing edge.
- GitHub sections:
  - The "Create pull request" link-styled text becomes a ghost SM text
    button with a Plus glyph, on the row spine.
  - PR and issue rows are 44 tall: Body on the first line, Meta on the
    second, and a 14 pt glyph on the spine.
  - "Check out" stays a revealed SM icon button.

### 2.5 History (`src/shell/history.rs`), flex, `background`

- **No column header.** The list starts under the toolbar's hairline. The
  WIP row, when shown, is the first row.
- Row: 32 tall, `ROW_H`. Columns, leading to trailing:
  1. **Refs**: the ref chips (section 2.7), right-aligned toward the
     graph, 4 pt inset at the leading edge. The column is as wide as the
     widest chip set in the listing (at most `REFS_W`, 160; 0 when no
     listed commit has refs), the same on every row.

> **Fitting (docs/design/history-rows.md).** The summary is protected at
> 240 pt. Below that the columns yield in a fixed order: the date drops,
> then the refs column shrinks to 72, then the id drops, then the author
> avatar drops, then the graph caps at 96 and its outer lanes clip. One
> pure function of the history's width (`row_fit`) decides it for every
> row: WIP, skeleton, search results and "Loading older commits…" too.
> Hidden columns leave layout (`Styled::hidden`); the row's accessible
> label still names the author, date, id and checks. A jump in width
> (≥ 24 pt at once: the side pane opening, a zoom) glides the columns in
> `motion::BASE`; a drag follows the pointer. The rule and its worked
> widths are in history-rows.md §2.
  2. **Graph**: one canvas, `graph::width(lanes)` wide (section 2.6).
  3. **Message** (flex, `min_w 0`): the summary in Body, truncated,
     starting at the graph column's end.
  4. **Author**: a 20 pt avatar, centred in a 28 pt slot. In the history,
     avatars are neutral: a `lane_tint(hue)` fill with `foreground`
     initials, 12 pt medium. Solid lane colours here would compete with
     the graph. The details pane keeps the solid avatar.
  5. **Date**: Meta, tabular, 80 wide, end-aligned (`YYYY-MM-DD`, as
     today). The first column to drop when the summary is short.
  6. **Id**: Mono, 64 wide, then 12 pt to the pane's edge. Drops after
     the refs have shrunk to 72.
- The column gaps are 12 pt (message → author → date → id).

### 2.6 The graph: one canvas per row

(The geometry in this section is superseded: see `graph-bands.md` §2, and
its 0.1.53 note for the current pitch 22, node 20 and `INSET` 10.)

The canvas is `canvas(move || paint(...))` from `nsh_core`, in place of
`graph_cell`'s ~20 views. It is hidden from accessibility, because the
row's label carries its meaning. It redraws only when its row, its pitch or
the WIP/HEAD flags change. Colours are adaptive tokens, so a change of
appearance redraws natively.

**Geometry** (`ui::theme::graph`):

| Quantity | Value |
|---|---|
| Pitch | `graph::pitch(lanes)`: 16 up to 12 lanes; above that `16 × 12 / lanes`, never under 8. open-webui (24 lanes in its 2 000 newest commits) draws at 8 |
| Column width | `graph::width(lanes) = lanes × pitch + 2 × 8`. Lanes come from the widest row loaded, **unclamped** (drop `.clamp(1, 8)` in `Store::new`). open-webui: 208 pt Kept stable after review (2026-12-01): on open-webui's 2,000 loaded commits the median row spans 14 lanes, the 75th to 95th percentiles 21, the widest 24; only the newest screen is narrow (about 6). A percentile width would not narrow it, and a width following the viewport slid every row sideways while scrolling, so the column stays the widest row's. A user-resizable column is the follow-up. |
| Lane `i` centre | `x(i) = 8 + pitch × (i + 0.5)` |
| Row middle | `m = ROW_H / 2 = 16` |
| Stroke | 2 pt, round caps, lane `i` in `lane(i)` |
| Node | `graph::node(pitch)`: 10 at pitch 16, never under 6 |
| Quarter-turn radius | `graph::turn(dx, ROW_H)`: `min(|dx|, 16)` |

**Paint order**, so nodes sit on top:

1. Ref line.
2. Vertical lines.
3. Curves.
4. Nodes.

**What is drawn per row**, from the extended `graph::Row` (section 9):

- **A lane passing through** (`row.passes(i)`): a vertical line from
  `(x(i), 0)` to `(x(i), H)`.
- **The commit's own lane `L`.**
  - The top segment (`top` has `L`) runs from `(x(L), 0)` to
    `(x(L), m − r)`.
  - The bottom segment (`bottom` has `L`) runs from `(x(L), m + r)` to
    `(x(L), H)`, where `r` is the node's radius.
  - Lines stop at the node's edge, so the node needs no knock-out ring and
    sits cleanly on any row fill: hover, selection or plain.
- **Merging in from above** (`merges_in` has `j`): lane `j` ends here.
  - Draw a vertical from `(x(j), 0)` down to `(x(j), m − R)`.
  - Then a quarter turn of radius `R = turn(x(j) − x(L))` into the row's
    middle. It is a cubic whose control points are `KAPPA × R` along each
    tangent.
  - Then a horizontal run at `m` to the node's edge `(x(L) ± r, m)`.
  - The stroke is in `lane(j)`, the colour of the line that ends.
- **Forking out below** (`forks_out` has `j`): the commit's other parents,
  in lane `j`. This is the same shape mirrored: from the node's edge
  horizontally to `x(j) ∓ R`, a quarter turn down, then vertical to
  `(x(j), H)`. The stroke is in `lane(j)`.
  - When lane `j` is also passing through (the parent is already waited on
    there), its vertical is drawn as well, and the curve joins it.
- **Adjacent lanes** (`|dx| = pitch ≤ 16`): the connection is a pure
  quarter circle plus a short vertical when `pitch < 16`. This is the
  common case, and it is what makes the graph read as curves rather than
  elbows.
- **Crossings**: a curve or run drawn over a passing lane simply crosses it.
  There is no halo, which keeps rows cheap and avoids a mismatch with the
  hover fill. Curves are painted after verticals, so the lane that is
  changing reads on top.
- **Node kinds**, at `(x(L), m)`:

  | Commit | Drawn |
  |---|---|
  | Ordinary (1 parent) | A filled disc in `lane(L)`, diameter `node` |
  | Merge (2+ parents) | A **ring**: stroke 2 pt in `lane(L)`, outer diameter `node`, hollow, so the row's fill shows through. An octopus draws the same ring; its extra curves say the rest |
  | Root (0 parents) | A disc, no bottom segment |
  | **HEAD** | Its own kind (disc or ring), plus a ring in `foreground`: stroke 1.5, 2 pt outside the node (`HEAD_RING`, `HEAD_GAP`) |

- **Ref line**: on a row whose commit has refs, a 1 pt line in `lane(L)`
  runs at `m` from the canvas's leading edge (`x = 0`), where the refs
  column's chips end, to the node's leading edge (HEAD's ring on HEAD's
  row). It is drawn under everything else, so the lanes it passes cross
  over it, and chip and line read as one stroke from the names to their
  commit. Rows without refs draw none.
- **Column width is stable**: every row, and the WIP row, is
  `graph::width(lanes)` wide, for the whole load. It does not follow the
  lanes on screen and never changes while scrolling; it changes only when
  a new load changes `lanes`. The summary starts after the column.
- **Lane colours** follow the column (`lane(i % 8)`): a line keeps its
  colour from top to bottom, and neighbours always differ. The palette
  (`theme.json` `lane-0` to `lane-7`) was retuned for this brief. It runs
  blue, orange, teal, magenta, green, violet, gold, rose, so neighbours
  alternate warm and cool. Each holds at least 3:1 against `background`,
  `muted` (hover) and `selection` in its appearance (measured: light
  3.05–5.66, dark 5.1–9.3).
- **No folding.** Every lane gets its own column up to `graph::MAX_LANES`
  (64). This replaces the 8 drawn lanes and the 32-lane mask.

### 2.7 Ref chips (in the refs column)

- A chip is 20 tall (`size::CHIP`), radius `radius::sm()`, `px 6`, with a
  4 pt gap between glyph and text.
  - Its fill is `lane_tint(L)`, the commit's lane hue at 24 % in light, 16 % in dark (HEAD's twice that).
  - Its text is `foreground`, 12 pt medium (Eyebrow's weight and size
    without the caps or tracking).
  - Its glyph is 12 pt in `lane(L)`: branch for a local branch, cloud for
    a remote, tag for a tag.
- **HEAD's branch** has its fill at twice the tint (`LANE_TINT × 2`) and a
  `Check` glyph in place of the branch glyph.
- When a remote branch points at the same commit as its local branch
  (`main` and `origin/main`), the two become one chip. It shows the local
  name, with a 12 pt cloud glyph after it in `muted_foreground`.
- At most **two chips** show, 4 pt apart, HEAD's branch first, then `+N`
  in Meta. Each chip's name truncates at 160 pt, and when the refs column
  is short, down to `size::CHIP_NAME_MIN` (32; a shorter name stays
  whole); what still does not fit is clipped at the trailing end. The full list is in the row's tooltip and accessible
  label.
- The old `ref-chip` and `ref-chip-ink` tokens stay in `theme.json` for
  existing call sites. The history no longer uses them.

### 2.8 The WIP row, the working tree

- **Shown only while the tree has changes.** A clean tree has no WIP row:
  the right pane says so instead (section 2.9).
- 32 tall, like a commit row.
- In the graph column, the node sits in the **column of HEAD's lane**. It
  is a hollow ring, stroke 2 in `muted_foreground` ("not a commit yet"). It
  is *not* dashed, because a dashed ring reads as a spinner, as today's
  does.
- When HEAD is the first commit row, a **dashed connector** (3 on, 3 off,
  2 pt, `muted_foreground`) runs from the ring to the bottom edge. The HEAD
  row then draws its top segment dashed in the same colour, so the working
  tree hangs visibly off HEAD. When HEAD is lower (open-webui, where
  `origin/dev` is ahead), there is no connector, and HEAD's ring marks it
  instead.
- Message column:
  - `Work in progress` in Body. The "// WIP" pill goes.
  - Then a 12 pt gap and the counts, each a 12 pt glyph in its tone with
    the number in Meta tabular, 4 pt apart (pencil `modified`, plus
    `added`, minus `deleted`). Only non-zero counts show.
- No author, date or id.

### 2.9 Changes (`src/shell/changes.rs`), 360 wide, hairline leading edge

- **Header**, 40 tall (`size::PANE_HEADER`), `px 12`:
  - `Changes` in Heading, then a 6 pt gap and the count in Meta (`4 files`).
  - A flexible space, then the segmented Path / Tree (SM), then a 4 pt gap,
    then the **Discard all** SM icon button (Trash).
  - Discard all has a `muted_foreground` glyph at rest. On hover it shows
    `destructive` at 10 % with a `destructive` glyph. It is disabled when
    there are no changes.
  - The "0 file changes on main" text, the branch chip and the Sort button
    go. The branch is in the toolbar.
- **Groups**: a header 28 tall, `px 12`.
  - A 12 pt chevron (it turns), a 6 pt gap, the Eyebrow `UNSTAGED` or
    `STAGED`, a 6 pt gap and the count in Meta tabular.
  - A flexible space, then a ghost SM text button `Stage all` or
    `Unstage all`, hidden when the group is empty.
  - Groups are 8 pt apart. The hairline between them goes: hairlines are
    only between panes.
- **File rows** (shared with details; see `file_row` in section 3), 28 tall.
  - A 14 pt change glyph in its tone on the 12 pt spine, an 8 pt gap, the
    directory in Body muted (truncating first), then the name in Body.
  - The trailing slot holds the row action, an SM icon button (Plus
    `Stage <path>` or Minus `Unstage <path>`). It is revealed on hover, on
    keyboard focus within the row, or when the row is selected.
- **Composer**, pinned at the bottom, hairline top edge (it is a fixed
  region with the list scrolling above it), `p 12`, gap 8:
  - **Amend**: the `checkbox` control (section 3), labelled
    `Amend previous commit`.
  - **Fields**: one `secondary` surface, radius md, as today.
    - Summary: 32 tall, Body 14 (not the literal 15), placeholder
      `Commit summary`. The remaining-characters count sits in Meta tabular
      at the trailing edge and turns `destructive` below 0.
    - Description: 96 tall, Body.
    - Focus: a `ring` border and a `background` fill.
  - **Commit button**: LG (32), full width.

    | State | Look | Label |
    |---|---|---|
    | Can commit | primary fill, `primary_foreground`, medium | `Commit 1 file` / `Commit 3 files` / `Amend last commit` |
    | Nothing staged | **disabled default**: `secondary` fill, `muted_foreground`, regular, no hover or press | `Stage files to commit` |
    | Staged, no summary | disabled default | `Write a summary to commit` |
    | Busy | primary at 0.85, same size | `Committing…` |

    This fixes G2's disabled bar: the disabled button carries the same
    weight as the fields above it.
  - The tab-like "Commit" strip with its underline, the Stash and Share
    noop buttons, and "Commit options" all go.
- **Clean tree** (no unstaged, staged or untracked files, and not
  amending): the groups and the composer are hidden.
  - At 33 % of the list's height, the Title `Working tree clean`, an 8 pt
    gap, then Meta `Nothing to commit on <branch>.`, all centred.
  - With Amend checked, the composer shows (it can reword the last commit).

### 2.10 Commit details (`src/shell/details.rs`), 360 wide

- **Header**, 40 tall, `px 12`:
  - An SM Close icon button (`Back to work in progress`), a 4 pt gap,
    `Commit` in Heading.
  - A flexible space, then the short id in Mono (selectable), a 4 pt gap
    and an SM Copy icon button (`Copy commit sha`).
- **Body**, one scroll, `p 16`:
  - The summary in **Title** (18 light), wrapping and selectable.
  - 8 pt below it, the message body in Body `foreground` (it is content,
    not metadata), selectable, hidden when empty.
  - 16 pt below that, the author block: a 28 avatar (solid, as today), an
    8 pt gap, then the name in Heading over `authored 2025-01-28` in Meta.
  - 12 pt below that, the parents line: `Parents` in Meta, then each parent
    as a ghost SM button in Mono (`ce6e8d1`), labelled
    `Select parent ce6e8d1`. Pressing it selects that commit and scrolls the
    history to it (C6). A root commit shows `Root commit` in Meta.
- **Files**: a header 40 tall, `px 12`.
  - The Eyebrow `CHANGED FILES` plus the count in Meta, then a flexible
    space, then a ghost SM text button `View all changes`.
  - Then file rows as in changes, without the stage action.

### 2.11 Diff (`src/shell/diff.rs`), in place of the history

- **Header**, 40 tall, `px 12`, gap 8:
  - An SM Back icon button (`Back to history`).
  - The file's name in Heading, with its directory before it in Body muted
    (truncating first). `All changes` stays as the title for a whole
    commit.
  - The origin in Meta (`Unstaged changes`, `Commit 8c7e52e`, …).
  - A flexible space, then the segmented `Unified` / `Split` (SM) with the
    new `Icon::Unified` and `Icon::Split` glyphs. Today Split wrongly shows
    the Tree glyph.
  - Then the primary SM text button `Stage file` or `Unstage file` (sentence
    case), hidden for a commit.
- **Body**: the `diff_view` as today.

### 2.12 Dialog (`src/shell/prompt.rs`)

- Scrim: `background` at 0.55 over the whole window, as today.
- Card:
  - Width 400, `p 20`, gap 16, radius `radius::lg()` (10, from the theme,
    not a literal).
  - `popover` fill and a 1 pt `border` hairline. It is the one floating
    surface, and its edge is that hairline: no shadow.
- Title: in **Title** (18 light).
- Fields: the flat `field` look (MD 28, `secondary` fill, `ring` border on
  focus), not the bordered inputs used today. A multiline field is 96 tall.
- Footer, right-aligned, 8 pt apart: `Cancel` (default MD) and the confirm
  button (primary MD).
  - Confirm labels are sentence case: `Create branch`, `Create tag`, `Save`.
  - Confirm is **disabled** while the first field is blank. Today a press
    silently does nothing.

### 2.13 Error bar (`src/shell/mod.rs`)

- Full width under the toolbar, `px 12`, `py 8`, at least 36 tall,
  `destructive` at 10 %.
- Contents, gap 8:
  - A 14 pt `Icon::Alert` in `destructive`, so the bar does not rely on
    colour alone.
  - The message in Body `foreground`, selectable. It wraps to at most four
    lines, then truncates.
  - An SM Copy icon button (`Copy error`), which copies the full message.
  - An SM Dismiss icon button, as today, including the focus hand-off to
    Refresh.
- Role `Alert`, label `Error: <message>`.

### 2.14 Empty window (`shell::empty`)

- Centred in the area right of the rail, which stays a window drag region.
- Content:
  - Hero: `No repository open`.
  - 8 pt below it, Body muted: `Open a folder that holds a git repository.`
  - 24 pt below that, a primary LG button: `Open repository…`.
  - 8 pt below the button, Meta: `⌘O`.

---

## 3. Components

All of them live in `src/ui/controls.rs`. Panes compose them and never style
`nsh_base` controls directly. Existing call sites keep compiling: change a
signature only together with its callers.

### 3.1 Existing controls, restyled

| Control | Change |
|---|---|
| `icon_button` | Gains a size: `IconSize::Sm` (24, 14 pt glyph; the default, so the old call sites keep their size) and `IconSize::Md` (28, 16 pt glyph, toolbar). Press: **scale 0.95** on `motion::soft()` and the `secondary` fill, replacing opacity 0.6. Hover: `secondary` fill, `foreground` glyph, with `transition_colors` over `INSTANT`. |
| `tool_button` | Becomes `icon_button(.., Md)` with a tooltip of its label. Callers keep their labels, which tests rely on (`label:Refresh`). |
| `busy_icon_button` | Takes the size. Otherwise unchanged. |
| `text_button` | Becomes `button(label, Variant, Size)` with `Variant::{Primary, Default, Ghost}` and `Size::{Sm 24, Md 28, Lg 32}`. Keep `text_button(label, primary, f)` as a shim mapping to Primary/Default at Md while panes move over. |
| `segment` | SM (24), 14 pt glyph, Body label. The chosen segment has a `secondary` fill; within a group, one fill slides (section 7). |
| `section` | Eyebrow title, Meta count, trailing chevron that turns. Drops the leading glyph parameter. Header 28 tall. Gains `accessibility_label = "<Title> (<n>)"` in sentence case (`Local (1)`) and `expanded`. |
| `sidebar_row` | Becomes pressable (`on_press`), with a `selected` state. `current` means medium weight plus the trailing dot, no fill. Its fill is inset 6 pt each side. |
| `field` / `flat_input` | Unchanged look (MD 28). The dialog and the composer use it too. |
| `avatar` | Gains `tone: Avatar::{Solid, Tint}`. Tint is a `lane_tint(hue)` fill with `foreground` initials. Initials use **medium**, not semibold. |
| `monogram` | Radius `radius::md()`. Letter in medium. |
| `column_label` | Unused once the history header goes. Remove it. |

### 3.2 New controls

**`checkbox(label, checked, on_change)`**: 16 pt box, radius `radius::sm()`.

| State | Look |
|---|---|
| Rest, off | `input` fill, no border |
| Rest, on | `primary` fill, a 12 pt `Check` glyph in `primary_foreground` |
| Hover | off: `secondary`. On: unchanged |
| Pressed | box scales 0.95, `soft`, `FAST` |
| Focused | 2 pt `ring` outline around the box and label |
| Disabled | 0.35 opacity, no hover |

Role `Checkbox`, `checked` exposed, the label is its name. Body label, 8 pt
gap.

**`file_row(change, path, selected, action: Option<RowAction>)`**: the row of
changes and details (section 2.9). It is pressable and opens the diff.

| State | Look |
|---|---|
| Rest | no fill |
| Hover | `muted` fill (a quiet wash) |
| Pressed | `secondary` fill. Rows deepen, they do not scale |
| Selected | `selection` fill. The action shows |
| Focused | 2 pt `ring` outline inside the row, inset 2. The action shows |

Disabled does not apply.

**`ref_chip(kind, name, lane, head)`**: section 2.7. It is not pressable on
its own; the row is.

**`commit_row` look** (in history; not a `ui` control because it is a
virtual-list cell, but it uses only `ui` parts):

| State | Look |
|---|---|
| Rest | no fill |
| Hover | `muted` fill |
| Pressed | `secondary` fill |
| Selected | `selection` fill. Hover on a selected row keeps `selection` |
| Focused (list has focus) | the selected row also gets a 2 pt `ring` outline inset 2 |

**`skeleton_bar(width)`**: 10 tall, radius `radius::sm()`, `skeleton` fill.
It breathes (section 7). Hidden from accessibility.

**`empty_state(title, hint, action: Option<...>)`**: Title (or Hero for the
window), Meta hint, optional button, centred, gaps 8 and 24.

---

## 4. Tokens

### 4.1 Existing tokens in use

- **Surfaces:** `background`, `foreground`, `sidebar`, `rail`, `popover`.
- **Fills and text:** `secondary`, `muted`, `muted-foreground`, `input`,
  `border`, `ring`, `primary`, `primary-foreground`.
- **Selection and status:** `selection`, `sidebar-accent`, `destructive`,
  `added`, `modified`, `deleted`.
- **Radius:** `radius`.
- **Motion:** `motion::{INSTANT, FAST, BASE, SLOW, SPIN_HALF_TURN}`.

### 4.2 New tokens, added with this brief

In `theme.json`:

| Token | Light | Dark | For |
|---|---|---|---|
| `lane-0` | `#0145fe` | `#6b99ff` | blue (retuned) |
| `lane-1` | `#e75e03` | `#ff8815` | orange |
| `lane-2` | `#049a8c` | `#00c9b7` | teal |
| `lane-3` | `#fd05c6` | `#f062cb` | magenta |
| `lane-4` | `#499b03` | `#81cd15` | green |
| `lane-5` | `#7804fe` | `#a687ff` | violet |
| `lane-6` | `#b67f03` | `#e9b100` | gold |
| `lane-7` | `#fe055a` | `#ff6e89` | rose |

The lanes were saturated on 2026-12-14: OKLCH chroma × 1.25 (less where
the sRGB gamut ends), lightness kept, so each still holds 3:1 against
`background`, `muted` and `selection`. On 2026-12-15 the light lanes took
the chroma left before the gamut edge (blue, magenta, violet, rose; the
others were already on it). On 2026-12-15 (again) each light lane moved to the
lightness of its hue's chroma peak within the 3:1 floor.
| `skeleton` | `#ececef` | `#26262a` | skeleton bars |
| `radius-sm` (theme) | `4px` | | chips, checkbox, skeleton |
| `radius-lg` (theme) | `10px` | | the dialog |

In `src/ui/theme.rs`:

- **Colours and radii:** `lane_tint(i, head)` with `LANE_TINT = (0.24, 0.16)`;
  `skeleton()`; `radius::{sm, md, lg}`.
- **Row and pitch:** `ROW_H` is now 32 (was 28); `LANE_W` is now 16, the
  widest pitch.
- **Graph:** `graph::{PITCH 16, PITCH_MIN 8, ROOMY_LANES 12, INSET 8,
  LINE 2, NODE 10, HEAD_RING 1.5, HEAD_GAP 2, REF_LINE 1, DASH 3, KAPPA}`,
  plus `pitch()`, `node()`, `turn()` and `width()`.
- **Type:** `typography::Type::{Hero, Title, Heading, Body, Meta, Eyebrow,
  Mono}` with `apply()`, and `typed(content, Type)`.
- **Sizes:** `size::{SM 24, MD 28, LG 32, CHIP 20, GLYPH_SM 14, GLYPH_MD 15,
  GLYPH_TOOL 16, PANE_HEADER 40, LIST_ROW 28}`.
- **Motion, added:** `SLOWER 500`, `REVEAL_DELAY 150`, `STAGGER 40`,
  `ENTRANCE 420`, `RISE 4`, `SLIDE 8`, `TRAVEL 16`, `PRESS 0.97`,
  `PRESS_ICON 0.95`, `ENTER 0.97`, and `soft()` (cubic-bezier 0.22, 1,
  0.36, 1).

### 4.3 Rules

- No literal font sizes, weights or colours in panes. Every `text_size(px(…))`,
  `FontWeight::SEMIBOLD` and `rounded(px(…))` in `src/shell` goes, in favour
  of `Type`, `size` and `radius`. The audited exceptions are hairlines and
  the graph's geometry, which lives in `ui::theme::graph`.

---

## 5. States

| Pane | Empty | Loading | Error | Long text | Many items | Keyboard focus |
|---|---|---|---|---|---|---|
| Rail | No tabs: just the header and Open repository | Tab branch line shows the last known branch; no spinner (the toolbar's Refresh turns) | n/a | Name and branch truncate | Scrolls; ⌘1–9 | Tabs in order, ring on the tab |
| Toolbar | n/a | Refresh turns (`busy_icon_button`) | The error bar below it | Title truncates within its 224 pt | n/a | Left to right, rings outside each square |
| Sidebar | A section with no items shows `No branches` / `No tags` / `No stashes` in Meta on the row spine when opened; its count says 0 | Before the first read: **two skeleton rows** in each open section, after 150 ms | GitHub: the reason in Meta (as today, restyled) | Rows truncate; PR titles truncate per line | Tags (83) and PRs (50) collapsed by default except PRs; rows virtualized when built (E4, implementer's choice) | Filter, then section headers and rows in order |
| History | **Empty repository**: the history area shows the Title `No commits yet` and the Meta `Stage files and write a summary to make the first commit.`, centred at 33 %. The WIP row still shows above it when there are changes | **First read**: 12 skeleton rows after 150 ms. Each has a 6 pt `skeleton` disc on lane 0 with a 2 pt `skeleton` line through it, a bar at 40–70 % (varying by row) of the message column, and a 64 pt bar in the date column. They breathe. Hidden from a11y; the pane's label is `Loading history`. A later refresh shows nothing new: Refresh turns, and rows update in place | **Never loaded**: Title `Couldn't read this repository`, with git's message in the error bar and a default MD `Try again` that refreshes. **Loaded before**: the last history stays, and the bar says why | Summary truncates; refs keep their 160 pt column (max 2 chips, names truncating); full text in the tooltip and label | 2 000 rows virtualized; 24+ lanes draw at pitch 8, none folded | ↑/↓ moves the selection (section 6); the selected row shows a ring while the list has focus |
| Changes | **Clean tree**: section 2.9 | Before the first read: two skeleton file rows per group, after 150 ms | Stage/commit failures go to the error bar; the composer keeps its text | Directories truncate before names; summary scrolls within its field | Groups scroll above the pinned composer | Group headers, rows, row action, Amend, summary, description, Commit |
| Details | n/a (always a commit) | **Skeleton** after 150 ms: a Title-height bar at 80 %, two Body bars at 100 % and 60 %, then three file-row bars | The reason in Meta, `destructive`, plus a ghost SM `Try again` | Summary wraps; body wraps and scrolls with the files | Files listed (virtualize past 200, implementer's choice) | Close, Copy, parents, View all changes, files |
| Diff | `No changes in this file` (Body muted, centred) | `Loading…` in Meta, centred, **after 150 ms** (a fast diff never flashes it) | The reason, centred, Body muted, plus `Try again` | `diff_view` scrolls both ways | `diff_view` | Back, segments, Stage file, then the diff |
| Dialog | n/a | n/a | Confirm disabled while the first field is blank | Title wraps | n/a | First field auto-focused; Tab → Cancel → confirm; Return confirms; Escape cancels |
| Error bar | Not shown | n/a | It is the error state | Wraps to 4 lines, then truncates; Copy takes the whole message | One message at a time (latest wins) | Copy, Dismiss |
| Empty window | It is the empty state | n/a | n/a | n/a | n/a | Open repository… has initial focus |

---

## 6. Keyboard and accessibility

### 6.1 Shortcuts

Each one appears in its control's tooltip.

| Keys | Action | Status |
|---|---|---|
| ⌘1 … ⌘9 | Show tab N | exists |
| ⌘O | Open repository… | exists |
| ⌘W | Close the shown repository tab | **new** |
| ⌘R | Refresh | **new** |
| ⌘⌥F | Focus the sidebar filter | **new** (the placeholder promised it) |
| ⌘↩ | Commit | exists |
| ↑ / ↓ | With the history focused: select the previous or next commit (↑ from the first commit selects the WIP row when shown) and scroll it into view | **new** (C4) |
| ⌘↑ / ⌘↓ | First or last commit | **new** |
| ↩ | With a commit selected in the history: View all changes | **new** |
| Space | On a focused file row: stage or unstage it | **new** |
| Escape | Close the dialog, else close the diff, else deselect the commit (back to WIP) | extends |

### 6.2 Tab order

1. Rail tabs.
2. Open repository.
3. Search.
4. Error bar: Copy, Dismiss.
5. Sidebar filter, then section headers and rows.
6. The history list: one stop, arrows within.
7. The right pane, top to bottom.
8. The diff header, when open (it replaces the history in the order).
9. The dock's actions, left to right, Refresh last (`docs/design/dock.md`).

### 6.3 Accessible names and roles

- **History row** (G7): role `Button`, `selected` exposed. Label:
  `<summary>, <author>, <YYYY-MM-DD>, commit <short id>` followed by
  `, merge` for a merge, `, HEAD` at HEAD, and `, <ref>, <ref>` for its
  refs, **all** refs and not just the two shown. Example:
  `Merge pull request #8835 from …, Timothy Jaeryang Baek, 2025-01-23,
  commit b72150c, merge, HEAD, main, origin/main`.
- **History list**: role `List`, label `History`.
- **WIP row**: `Work in progress, 3 modified, 1 added`.
- **Graph canvas, skeletons, dots and change glyphs**: hidden. The label
  carries what they show.
- **Group headers**: `<Title> (<n>)` in sentence case, `expanded` exposed:
  `Unstaged files (2)`, `Staged files (1)`, `Changed files (1)`,
  `Local (1)`, `Tags (83)`.
- **File row**: the path. Its action: `Stage <path>` / `Unstage <path>`.
- **Tab**: role `Tab`, name the repository, `selected`. With changes, the
  name gains `, has changes`.
- **Toolbar buttons**: their labels as today. Disabled ones expose
  `disabled`.
- **Commit button**: its visible label.
- **Summary counter**: `<n> characters left`.
- **Error bar**: role `Alert`, `Error: <message>`.
- **Dialog**: role `Dialog`, its title.

### 6.4 Contrast and focus

- Contrast: lane strokes meet 3:1 (section 2.6). Body and Meta use
  `foreground` and `muted_foreground` as today. Chip text is `foreground`
  on a 24 % (light) / 16 % (dark) tint.
- Focus rings: 2 pt `ring`, outside the control, or inset 2 on full-width
  rows so the list's clip does not hide them.

### 6.5 Test selectors that change (update only these)

| Test | Old | New |
|---|---|---|
| `tests/app.rs` | `Unstaged Files (n)` / `Staged Files (n)` | `label:Unstaged files (n)` / `label:Staged files (n)` |
| `tests/app.rs` | `Stage All Changes` / `Unstage All` | `Stage all` / `Unstage all` |
| `tests/app.rs`, `tests/diff.rs` | `text:Stage File >> nth=0` (row) | `label:Stage a.txt` (or the path the test uses) |
| `tests/diff.rs` | `text:Stage File` in the diff header, if used | `Stage file` |
| `tests/app.rs` | `Commit changes to 1 file` | `Commit 1 file` |
| `tests/app.rs` | `Amend Previous Commit` | `Amend last commit` |
| `tests/diff.rs` | `1 changed files` | `label:Changed files (1)` |
| `tests/menu.rs` | `Create Branch` | `Create branch` |

Unchanged: `label:Refresh`, `label:Refreshing`, `label:Back to work in
progress`, `label:Amend previous commit`, `text:Commit summary`,
`label:a.txt`, `Unstaged changes`, `Staged changes`, the
`Commit [0-9a-f]{7}` origin, `Loading…` (diff), `Save`, `text:Branch name`,
`id:prompt-field-0`, `label:<repo>`, `label:Close repository`.

---

## 7. Motion inventory

The tools are nsh transitions (`transition_colors` / `transition_opacity` /
`transition_transform` with `duration`), `motion()` with `entering` / `play`,
`animated_value` with `timing`, and `animate_layout`. Tokens come from
`ui::theme::motion`. **Reduced motion: every line below is instant** unless
its row says otherwise. Motions go through `Motion::play`, which already
lands at the end under reduced motion. Transitions read `reduce_motion()`
and set duration 0. `animate_layout` is skipped, as the error bar's Dismiss
does today.

| # | Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|---|
| 1 | Hover on any pressable: buttons, icon buttons, rows, tabs, chips' row | `transition_colors` | `INSTANT`, ease-out | instant |
| 2 | Press, buttons | `active` scale `PRESS` 0.97 plus a deeper fill | `FAST`, `soft()` | fill only |
| 3 | Press, icon buttons, checkbox box | scale `PRESS_ICON` 0.95 | `FAST`, `soft()` | fill only |
| 4 | Press, rows (history, files, sidebar, tabs) | the fill deepens to `secondary`, no scale | `INSTANT` | instant |
| 5 | Focus ring | none: it must be immediate | — | — |
| 6 | **History selection moves** | The new row's `selection` fill washes in and the old one washes out (`transition_colors` on the row's background). One sliding fill is not used: rows are virtual and the list scrolls | `FAST`, ease-out | instant |
| 7 | **Details follow the selection** | The details body is remade per commit and enters via `motion().entering`: opacity 0 → 1, y `RISE` 4 → 0 | `FAST`, ease-out | instant |
| 8 | Changes ↔ details (selecting a commit or the WIP row) | The incoming pane enters with opacity 0 → 1; the outgoing one is removed at once. Siblings cross-fade, they do not slide | `FAST`, ease-out | instant |
| 9 | **Diff opens** | The diff pane enters via `motion().entering`: opacity 0 → 1, x `+TRAVEL` 16 → 0 (forward, from the trailing edge). The history is hidden under it | `BASE`, ease-out | appears at once |
| 10 | **Diff closes** (Back, Escape) | The diff plays opacity → 0 and x → `+SLIDE` 8, then `close_diff()`. The history re-shows with opacity 0 → 1 and x `−SLIDE` → 0 (back). It keeps its scroll | leave `FAST` ease-in; history `FAST` ease-out | closes at once |
| 11 | Unified ↔ Split, Path ↔ Tree (segments) | One `secondary` fill per group, its x and width animated values (`timing`) moving to the chosen segment | `BASE`, ease-in-out | jumps |
| 12 | **Sidebar section folds** | The chevron rotates 0° ↔ 90° (one ChevronRight with a rotate bound to an animated value), and `animate_layout` runs for the fold so the sections below glide | chevron `FAST` ease-in-out; layout `BASE` ease-in-out | jumps |
| 13 | **Changes group folds** | as #12 | as #12 | jumps |
| 14 | **Repository tab switches** | The rail's single selection fill slides: y as an animated value moving to the new tab's offset. The repository view, remade per tab, enters with opacity 0 → 1 (siblings cross-fade) | fill `BASE` ease-in-out; content `FAST` ease-out | both instant |
| 15 | Tab opened / closed | `animate_layout` for the rail list update; a new tab fades in | `BASE` ease-in-out | jumps |
| 16 | Close button revealed on a tab or row action | `transition_opacity` 0 ↔ 1 | `INSTANT` | instant |
| 17 | A file is staged or unstaged (the user's doing) | `animate_layout` before the update: the row leaves one group and the groups reflow; the arriving row fades in | `BASE` ease-in-out; fade `FAST` | jumps |
| 18 | WIP row appears or goes after the user's stage, commit or discard | `animate_layout` (the history below glides) plus the row's opacity. After an external change (a refresh), no motion | `BASE` ease-in-out | jumps |
| 19 | **A commit lands** (the row with a new id at index 0 after the user's Commit) | That one row enters: opacity 0 → 1, y `−SLIDE` → 0, as if dropping out of the WIP row. A refresh that brings commits plays nothing | `BASE`, ease-out | instant |
| 20 | Commit button label changes (Stage files… ↔ Commit 3 files ↔ Committing…) | Label swap: the old label fades out, the new one fades in rising `RISE` 4. Fill colour by `transition_colors` | `FAST` | instant |
| 21 | Clean-tree empty state appears (the tree became clean by the user's commit) | Fades in rising `RISE`; the composer leaves with `animate_layout` | `BASE` ease-out | instant |
| 22 | **Dialog opens** | Scrim opacity 0 → 1 over `FAST`. Card via `motion().entering`: opacity 0 → 1, scale `ENTER` 0.97 → 1, y `SLIDE` 8 → 0 | card `SLOW`, ease-out | appears at once |
| 23 | Dialog closes (Cancel, Escape, confirm, scrim) | The card plays opacity → 0 and scale → 0.97, then it is removed; the scrim fades out | `FAST`, ease-in (leaving is faster) | at once |
| 24 | **Error bar appears** | `animate_layout` (the panes below glide down), and the bar's content fades in | `BASE` ease-out; fade `FAST` | jumps |
| 25 | Error bar dismissed | `animate_layout`, as today | `BASE` ease-in-out | jumps (as today) |
| 26 | Refresh busy | `busy_icon_button`'s half turns, as today | `SPIN_HALF_TURN` linear, settling `BASE` ease-out | no turn; glyph in `primary` |
| 27 | **Skeletons** (history, sidebar, changes, details) | Shown after `REVEAL_DELAY`. Opacity breathes 1 ↔ 0.55, looped alternate. When content arrives, the skeleton fades out while the rows fade in under it. The history's skeleton is one overlay from loading to the hand-off (its breath never restarts), over the work in progress and the rows, so nothing jumps; one that never showed goes at once | breath `SLOWER × 2` (1 s) ease-in-out; hand-off `FAST` ease-out | still at 0.7; content appears at once |
| 28 | First history load lands (the user just opened the repository, or a lazy tab is first shown) | **The entrance**: one progress `t`, an `animated_value` 0 → 1, that every row in view reads natively (`src/entrance.rs`, `Entrance` in `src/shell/history.rs`). The rows are as many as fit the history's height (the window's before the history is first measured, so a first read that lands before the layout leaves no row in view out), and no more than there are; the work in progress leads when it shows. The graph draws in as one drawing: each row's canvas clips its lanes to the line's height in that row (`t` mapped through the row's own breakpoints, continuous from row to row, ease-out over the first 60 % of `t`), each node (and its ref line) pops in, scale 0.6 → 1 and opacity 0 → 1 over 20 % of `t`, as the line reaches it. The text columns (refs, summary, avatar, date, id) fade in, opacity only (no offset, so they never leave the graph's line), over 40 % of `t` from when the line reaches the row: a row-ordered stagger. Rows below the fold, recycled cells made after it, a cell recycled for another row while it plays (it drops its part and draws its row whole), a page, a refresh, a tab coming back and the landed commit (#19) play nothing; once it ends (`end_wave`) canvases draw plainly and nothing moves per frame | `ENTRANCE` 420 linear on `t`; parts ease-out | `t` is 1 at once: everything shows |
| 29 | Diff `Loading…` | Shown after `REVEAL_DELAY`, fades in | `FAST` | appears at once (still after the delay) |
| 30 | Empty window | The block enters once: opacity 0 → 1, y `SLIDE` 8 → 0 | `SLOW`, ease-out | instant |
| 31 | Remote status (`· Fetching…`) appears or goes | Fade, rising `RISE` | `FAST` | instant |
| 32 | Counts (file counts, summary counter, section counts) | **No motion**: values that update as the user types or on every refresh | — | — |
| 33 | The graph | **No motion** after the first read's entrance (#28): dense data cells; canvas redraws are instant | — | — |
| 34 | Drag / throw | None in this design (no resizers). — | — | — |

Leaving is always faster than entering. A new motion interrupts from the
current value (`play` reverses from where it is). Create each motion once,
in its component body, not in a binding.

---

## 8. Acceptance criteria

Verified on screenshots in **light and dark**, on **open-webui** (large,
24 lanes) and **githago** (small), with `scripts/shot.sh`.

- [ ] **Scenes needed**: `history`, `commit`, `diff`, `split`, `prompt`,
  `error`, `load-error`, `loading`.
- [ ] **New debug scenes**, added to `src/shell/scene.rs` and to
  `shot.sh`'s usage:
  - `first-load`: a load held so the skeleton shows.
  - `wip`: a scratch edit, or a repository with changes, so the WIP row
    shows.
  - `empty-window`: no tabs.
  - `empty-repo`: shot on a fresh `git init`.
- [ ] **Refresh both docs images** with the new look:
  - `docs/screenshot.png`: open-webui, `history`, dark.
  - `docs/diff.png`: open-webui, `diff` or `split`, dark.

### The graph

The graph's sizes below are this redesign's; `graph-bands.md` §2 and §4
replaced them (a fixed pitch and avatar nodes), and 0.1.53 made the graph
smaller: pitch 22, node 20, `INSET` 10, merge dot 8, stash mark 15, so a
lane's centre is at `10 + 22 × (i + 0.5)` and one lane's column is 59 pt.

- [ ] Lane connections are **curves**. Adjacent lanes join with a quarter
  circle, and distant lanes with a horizontal run ending in a quarter turn.
  There are no right-angle elbows anywhere on open-webui's first screen.
- [ ] **All lanes are drawn.** On open-webui, lines visibly continue past
  the 8th lane (today they fold), and the graph column is about 208 pt wide
  at pitch 8, the same on every row and while scrolling. A ref line runs
  from the graph's leading edge, where the chips end, to its node. On githago it is 16 pt pitch.
- [ ] Neighbouring lanes always have different hues. In both appearances
  the 8 hues are distinguishable from each other and from `selection` and
  hover fills. Lane 0 is blue.
- [ ] **Merge commits are hollow rings**; ordinary commits are filled discs.
  Both are visible on one screen of open-webui.
- [ ] **HEAD's node has a `foreground` ring** around it, and its chip has
  the stronger tint and a check glyph.
- [ ] The **WIP row** shows only with changes, with a solid hollow
  `muted_foreground` ring in HEAD's column (not dashed, and not like a
  spinner). On githago with HEAD at the top, a dashed connector reaches
  HEAD's node.
- [ ] **Refs sit on their lane**: each chip's fill is its commit's lane hue,
  and a 1 pt line in that hue runs from the chip to the node. The
  `BRANCH / TAG` column is gone.
- [ ] Lines stop at nodes' edges: on a selected and a hovered row, no ring
  in the background colour shows around any node.
- [ ] Each history row's graph is **one canvas**. `graph_cell` and its
  ~20 views per row are gone (check the view tree or the code).

### Typography

- [ ] Only the ramp's sizes (24, 18, 14, 12) appear. No 10.5, 11, 15 or 17.
- [ ] No semibold or bold anywhere: light at 18 and 24, medium for
  emphasis.
- [ ] The toolbar has no captions.
- [ ] The repository name in the toolbar and the commit summary in details
  are 18 light. The empty window's headline is 24 light.
- [ ] Group headers are 12 pt medium caps with tracking. Ids are mono 12.

### Weight and chrome

- [ ] The disabled commit button is a `secondary` fill with muted text,
  visibly no heavier than the summary field above it. Its label explains
  what is missing.
- [ ] Gone:
  - the history column header and its four noop buttons;
  - "Viewing N";
  - the composer's tab strip;
  - "Commit options";
  - the changes header's branch chip and Sort;
  - the dashed Open repository box;
  - the hairline between file groups.
- [ ] Hairlines appear only between panes: toolbar bottom, sidebar
  trailing, right pane leading, composer top, diff header bottom. No
  shadows. No gradients.
- [ ] One accent: blue appears only for primary buttons, focus rings, the
  current-branch dot, the remote status and selection. Lane 0 is data.

### States (G4)

- [ ] A clean tree shows `Working tree clean` in the right pane, with no
  groups, no composer and no WIP row.
- [ ] An empty repository shows `No commits yet` in the history.
- [ ] `first-load` shows skeleton rows in the history, sidebar and changes,
  with no "Loading…" text in the history.
- [ ] The error bar has an alert glyph and a Copy button, and wraps a long
  message.
- [ ] Long summaries truncate. A row with more than 2 refs shows `+N`.

### Alignment

- [ ] The sidebar's section titles, row glyphs and filter start on one
  12 pt spine.
- [ ] Changes and details headers, group headers and file glyphs share
  their 12 pt spine.
- [ ] History date and id columns are tabular and end-aligned; ids stop
  12 pt from the pane edge.

### Motion (G5)

Verified in the running app and noted per line of section 7.

- [ ] Selection washes in.
- [ ] The diff travels in from the trailing edge and leaves faster.
- [ ] Sections fold with a turning chevron and gliding content.
- [ ] Tabs cross-fade with a sliding rail fill.
- [ ] The dialog rises from 0.97.
- [ ] Skeletons breathe.
- [ ] With macOS "Reduce motion" on, all of these are instant.

### Accessibility and keyboard (G7, G6)

- [ ] History rows are named as in section 6.3 (headless test or
  VoiceOver).
- [ ] ↑/↓ moves the history selection.
- [ ] ⌘R, ⌘W and ⌘⌥F work.
- [ ] Escape steps back: dialog, then diff, then selection.
- [ ] Focus rings are visible on the toolbar, rows and dialog.

### Tests

- [ ] `cargo build` and `cargo test` pass.
- [ ] The only selector edits are those in section 6.5.
- [ ] `graph.rs` has the new unit tests (section 9), all passing.
- [ ] Clippy warnings do not increase.

---

## 9. Graph data: extending `src/graph.rs`

Keep the layout algorithm (lanes wait for a commit id; the first waiting
lane is the commit's; other waiting lanes end there; the first parent takes
the commit's lane; other parents reuse a waiting lane or take a free one).
Extend what a row records, so curves know which way each link goes:

```rust
pub const MAX_LANES: usize = 64;          // was 32; masks become u64

pub struct Row {
    pub lane: u8,
    pub top: u64,        // lines from the top edge to the middle (as today)
    pub bottom: u64,     // lines from the middle to the bottom edge (as today)
    pub merges_in: u64,  // lanes from above that end at this commit
    pub forks_out: u64,  // lanes below that hold this commit's other parents
    pub links: u64,      // merges_in | forks_out, kept for existing callers
    pub parents: u8,     // 0 root, 1 ordinary, 2+ merge
}

impl Row {
    /// Lane `i` runs straight through this row.
    pub fn passes(&self, i: usize) -> bool; // top & bottom has i, i != lane, merges_in lacks i
    pub fn is_merge(&self) -> bool;          // parents >= 2
}
```

- `width()` reads the new masks. `Store::lanes` drops its `.clamp(1, 8)`;
  `graph::width` in `ui::theme` turns it into points.
- Optionally, a pure `graph::strokes(row, pitch, row_h) -> Vec<Stroke>`
  (lane, kind, points) beside the layout, so the curve geometry is
  unit-testable. The canvas then only strokes what it returns.

**New unit tests** (in `graph.rs`'s `tests`). The two existing tests keep
passing; their `.links` stays a field.

1. **Octopus merge.** `o` has parents `[a, b, c]`; `b` and `c` each have
   parent `a`.
   - `o` has `parents == 3`, `is_merge()`, and `forks_out == 0b110`.
   - `a`'s row has `merges_in == 0b110`.
   - `width == 3`.
2. **Many branches.** 40 tips `t0…t39`, each with parent `base`.
   - Every tip is on its own lane (0…39). None is folded under 64.
   - `base` has `merges_in` with 39 bits.
   - `width == 40`.
   - Also: 70 tips fold the lanes past 63 into lane 63, as documented.
3. **Crossing lanes.** `c1` has parent `base`, `c2` has parent `q`, and
   `m` has parents `[r, base]`.
   - `m` is in lane 2 and has `forks_out == 0b001`.
   - Lane 1 passes through `m`'s row (`passes(1)`); its bit is in neither
     `merges_in` nor `forks_out`.
4. **Lane reused in the same row.** A lane ends at a commit (`merges_in`
   has `j`) and is taken again by the commit's second parent (`forks_out`
   has `j`). Both bits are set, and `passes(j)` is false.
5. **Merge into a passing lane.** A commit's second parent is already
   waited on in lane `j`.
   - `forks_out` has `j`.
   - `passes(j)` is true: the vertical is drawn and the curve joins it.
6. *(If `strokes` is added)* An adjacent fork at pitch 16 starts at the
   node's edge `(x(L) + r, 16)` and ends at `(x(L+1), 32)` with one
   quarter turn of radius 16. At pitch 8 the radius is 8, followed by a
   vertical.

Performance check (E5): count the views and bindings of one history row
before and after. The target is at most 10 views (one of them the canvas)
and at most 25 bindings. The ref names and their lane are computed once per
row in a memo, not per binding.
