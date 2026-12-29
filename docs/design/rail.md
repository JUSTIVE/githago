# The repository rail: recent repositories and folding

Two additions to the rail (`src/shell/rail.rs`, redesign.md 2.2):
**Open repository** first lists the repositories opened recently, and the
rail **folds** to its tabs' marks.

## 1. Recent repositories

### What is kept

- `Workspace::recent`: canonical paths, newest first, at most
  `RECENT_MAX` (12), each once (`workspace::remember`). A repository goes
  first whenever it is opened or shown (a tab press, ⌘1…⌘9, a close that
  shows the next tab, the launch's shown tab). Links are resolved off the
  engine thread, one folder at a time in the order they were noted.
- Saved in `workspace.json` as `recent` (serde default: older files load
  with none) by the workspace's own save and its write at quit. A run with
  no workspace file (`GITHAGO_EPHEMERAL`, `open_repository` tests) keeps it
  in memory only.
- A folder gone is dropped when the step looks at the list, and the file
  saved again. A folder chosen that is no longer a repository is dropped
  too, and the error line says so.

### The step

Open repository (the rail's row, File ▸ Open Repository…, ⌘O):

| state | what shows |
|---|---|
| no recent repository | the folder picker, as before |
| one or more to reopen | the step's card beside the row |
| the card shown, Open repository again | the card closes |

The card (`ui::controls::recents_card`) is the palette's card, smaller:
`RECENTS_W` 360 wide, at most `RECENTS_MAX_H` 420, `popover` fill, 1 pt
`border` hairline, `radius::lg`, no shadow. It sits to the right of the
Open repository row, 8 pt from it, its bottom with the row's (the overlay
keeps 8 pt from the window's edges). The row shows the `rail_selection`
fill while the card is up.

- Filter band, `RECENTS_FIELD_H` 40: search glyph (14) leading, Body field
  "Filter repositories". Typing filters by name (matches lit) or by path.
- `RECENT` eyebrow, then one palette row per repository: the monogram
  (16), the name (Body), the path in Meta with the home folder written
  `~` (truncating first), and "Open" at the trailing edge for one open in a
  tab. The highlighted row shows the verb instead: "Show" (switches to its
  tab) or "Open".
- Last, with no heading: Choose folder… (folder glyph, verb "Choose"),
  which runs the folder picker.
- A filter nothing matches: "No recent repository matches “…”", Choose
  folder… still under it.

Keyboard: the field has the keyboard as the card opens; ↑ / ↓ move the
highlight, ↩ chooses, Escape clears the filter and then closes; the
keyboard goes back to the Open repository row. A press outside closes it.
Screen readers hear a dialog "Open a recent repository", a list "Recent
repositories", a field "Filter recent repositories".

### File ▸ Open Recent

A submenu after Open Repository…: the same list by folder name (with
" — ~/parent" where two share a name, `commands::recent_labels`), a
separator, then Clear Menu (disabled with nothing to clear). Choosing one
opens it, or shows its tab.

## 2. Folding the rail

| | unfolded | folded |
|---|---|---|
| width | `RAIL_W` 184 | `RAIL_COLLAPSED_W` 56: the 24 pt mark, 8 pt padding and 8 pt margin each side |
| REPOSITORIES eyebrow | shown | faded out, its height kept (the tabs do not move up) |
| a tab | mark, name, branch, changes dot, Close on hover | the mark alone; the changes dot on the mark's top trailing corner (2 pt `rail` ring); name · branch in its tooltip; no Close (⌘W closes) |
| Open repository, Settings | well and word | the well alone, "Open repository (⌘O)" / "Settings (⌘,)" in its tooltip |
| the foot | the fold chevron pointing left | the chevron pointing right |
| selection fill | slides between tabs | the same, 40 wide |

A tab's accessible name, folded, says its branch: "alpha, on main" (and
", has changes"); unfolded it stays "alpha", the branch shown beside it.

Toggle: the chevron at the rail's foot (SM icon button, "Collapse
repositories" / "Expand repositories", tooltip with ⌃⌘S), View ▸ Collapse
Repositories / Expand Repositories (⌃⌘S). Kept in settings.json as
`rail_collapsed` (default false).

### The window's controls

The traffic lights sit over the rail's top-leading corner, about
`TRAFFIC_LIGHTS_W` 78 pt wide (or `title_bar().left` where the window says
more). The rail's content starts below the title bar either way. The
toolbar's leading padding is `max(12, controls − rail width)`, so its text
starts at x 196 unfolded and at x 78 folded: never under the controls.

The rail stays a window drag region; the tabs keep their order and
⌘1…⌘9.

## 3. The strip's hue and the shown tab

The strip takes the shown repository's accent, well deeper than the
sidebar's wash, so the window's left edge reads as that repository's.
`theme::RAIL_MIX` mixes the accent's base into the ground (`#ffffff`
light, `#121214` dark):

| role | light | dark |
|---|---|---|
| `rail` (the strip) | 22 % | 26 % |
| `rail-hover` (a tab's or row's hover and press) | 29 % | 33 % |
| `rail-selection` (the shown tab's fill) | white, as before | 36 % |

The strip is deep enough that `muted-foreground` fades on it, so the
rail's quiet text (a tab's branch, its rows, the eyebrow) takes
`rail-muted`: 62 % of `foreground` over the strip. It keeps at least
4.1:1 on the strip and 3.6:1 on the shown tab's fill, and the fill
stands at least 1.2:1 off the strip (tests in `ui::theme`).

A custom colour (docs/design/repo-accent-and-sidebar-width.md §4.5) mixes
the same way, from its derived base. Its base is solved so these floors
hold too: the derivation checks each candidate against `rail_reads`
(the same mixes and floors, with a small margin), so a deep red or a
bright green moves to a lightness where the strip still reads.

The rows under the tabs (Open repository, Clone from GitHub, Settings)
draw their glyph's square in `rail-hover` and the glyph in the accent
(`primary`), not the neutral `secondary`.

The shown tab is a little larger than the others: its mark scales to
`1.12` around its centre and its name and branch to `1.05` from their
leading edge (a transform, so nothing reflows and the fill keeps its
place). It grows and shrinks over `BASE` as the fill slides, at once
under reduced motion. Folded, only the mark shows, so only the mark grows.

## 4. The window's frame and the content panel

Folded, the rail and the title bar used to read as two unrelated strips:
the rail in `rail`, the title bar in the lighter `sidebar` wash with a
`border` hairline under it. Now the two are one frame, an L in the shown
repository's hue around the content.

- **Frame.** The toolbar (the title bar: the repository's name, its
  branch, Insights and Search) takes `rail`, as the strip does, folded and
  unfolded, light and dark. It eases with the strip on a switch
  (`transition_colors`, `RECOLOUR`, ease-in-out, 0 under reduced motion).
  The band under it in `window()` (`title-underlay`, 0.1.32: the colour is
  there from the first frame, before the pane fades in) is `rail` too. The
  hairline under the toolbar is gone: the panel's edge is the line. The
  traffic lights sit over the frame's top-leading corner, as before.
- **Text on the frame** takes the rail's tab's tones, which hold their
  contrast on `rail` (§3): the name `foreground` (Title, bold), the branch
  glyph and name `rail-muted`, the fetch note `rail-muted` while quiet and
  `foreground` while a fetch or push runs. Insights and Search
  (`tool_toggle`) rest in `rail-muted`, hover and press in `rail-hover`,
  and are `rail-selection` with a `foreground` glyph while selected, as the
  rail's rows.
- **Content panel.** Below the title bar and right of the rail, everything
  (the in-progress banner, the error bar, the sidebar, the history and the
  right pane) is one panel (`content-panel`) in `background`, its top
  leading corner rounded `radius::lg` (`radius-lg`, 10 at 100 %, with the
  zoom), the other corners square and flush with the window's edges. It
  clips its children, so the sidebar's wash and the history's fill follow
  the corner. The floating dock and the dialog layer stay outside it.
- **While a pane fades in** (launch, a switch), the frame shows past the
  corner too: `title-underlay` reaches a `radius::lg` square below the band
  at the leading edge, and the sidebar's wash underlay rounds its top
  leading corner the same while it starts right under the title bar.
- **Unchanged.** The empty window (no repository) and Settings have no
  toolbar and keep their look.

### Seams (0.1.50)

Where two fills meet edge to edge, a very faint hairline reads the edge:
the `seam` token, one for every such place.

- **Token.** `seam` is `foreground` at a few percent: `#1d1d2012`
  (7 %) light, `#ececef14` (8 %) dark. Translucent, it sits a quiet step
  from whichever fill it is drawn on (deeper in light, lighter in dark) and
  takes that fill's hue, so it follows the repository's accent with no
  palette of its own. Drawn on the deeper side, it reads as that side's
  rim. `t::seam()`, `t::seam_w()`: `SEAM_W` 1 pt at 100 %, with the zoom,
  on the half point (`zoom::scaled`), never under half a point.
- **The panel on the frame** (`panel-seam`). Along the content panel's
  leading and top edges, round its `radius::lg` corner: a layer inside the
  panel (it clips) with the same top leading radius and a leading and top
  border, so the curve is stroked with the sides. The border is the frame's
  fill (`rail`, easing with it over `RECOLOUR`) with `seam` over it, so the
  line is the frame's rim whatever the panel shows at its edge (the
  sidebar's wash, a banner, the history). It lets the pointer through and
  is hidden from screen readers.
- **Sidebar | history**: the sidebar's trailing border is `seam` (it was a
  1 pt `border`), over the sidebar's wash. The resize edge's pill and focus
  line still sit on it.
- **History | right pane**: the leading border of the changes, a commit's
  details, the file view's commit pane, a pull request and the stash pane is
  `seam`. `pane_divider` lies over it as before; its 2 pt `primary` line
  still shows on hover, drag and focus, and covers the seam.
- **FILE HISTORY | the diff**: the column's trailing border is `seam`.
- **The in-progress banner and the error bar**: a bottom `seam` where their
  tint meets the panes under them.
- **Not seams.** Rules between parts of one fill keep `border`: the history's
  column header, a pane header's rule, the commit box's top, the sidebar's
  section headers (their own look, in the sidebar's rows). The search and
  solo bands share the history's fill, so there is no edge to mark. The
  dock pill keeps its own `dock-border` hairline; it floats, apart from the
  panes.

## Motion inventory

| change | tool | timing | reduced motion |
|---|---|---|---|
| Fold | the words (tab names and branches, the rows' words, the eyebrow) fade out (`transition_opacity`), then the rail's width, the toolbar's padding and the panes beside it glide in one layout animation (`glide`) | fade `FAST` ease-out, then width `BASE` ease-in-out | at once |
| Unfold | the width glides first, then the words fade in | width `BASE`, then fade `FAST` | at once |
| The fold chevron | turns 180° (`animated_value`) | `BASE` ease-in-out | at once |
| The changes dot moving to the mark | fades in as the words fade out | `FAST` | at once |
| The step opening | the card grows from the row: opacity 0 → 1, scale `ENTER` → 1, x −`SLIDE` → 0 (`motion().entering`) | `FAST` ease-out | appears at once |
| The step closing | leaves at once, as a native menu does | — | — |
| Highlight in the card | the palette row's wash | `INSTANT` | at once |
| The shown tab's size | mark `1` → `1.12`, words `1` → `1.05` (`transition_transform`) | `BASE` | at once |

The history and the sidebar only reflow to the new width once, in the
glide's single layout change; nothing re-measures per frame.

## Tests

- `tests/rail_recents.rs`: nothing to reopen goes to the picker; two
  recents list, choosing one opens it with no picker; ⌘O opens the step;
  Choose folder… runs the picker; the list survives a restart and a folder
  gone is dropped (from the list and the file); the filter.
- `tests/rail_fold.rs`: the chevron folds (names hidden, labels keep them,
  the rail 56 wide), settings.json keeps it, ⌘1/⌘2 still switch, the next
  launch opens folded, ⌃⌘S unfolds; the toolbar's text starts at x ≥ 78 in
  both states.
- Unit: `workspace::remember`, old workspace files, `recent_rows`,
  `commands::recent_labels` and the Open Recent submenu.

Scenes: `rail-collapsed`, `open-recents`, `rail-collapsed-recents`.
