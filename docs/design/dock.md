# The floating dock

The repository's actions leave the title bar for a floating dock at the
bottom centre of the window. The top bar keeps what it is for: the window's
drag area and controls inset, the repository's name, its branch and remote
status, and Search. Read alongside `docs/design/redesign.md` (§2.3 is
superseded by this page) and `src/shell/dock.rs`.

## Why

Content, not chrome: the title bar now carries the place (which repository,
which branch, what the remote is doing) and nothing else, so it reads as
quiet as the panes. The actions sit where the pointer already is, near the
content they change, in one compact group that never competes with the
repository's name.

## Layout

- **Area.** The window less the rail (the repository's area: sidebar,
  history or diff or file view, side pane).
- **Place.** Centred horizontally over the area, `dock::MARGIN` (16 pt)
  above the window's bottom edge. When centred it would reach within 16 pt
  of the side pane's divider, it moves left to end 16 pt short of the
  divider; when even that leaves less than 16 pt on its leading side, it
  centres over the area again and may cover the divider's bottom and the
  side pane (the panes under it then leave room, below). `dock::place` is
  the rule, unit tested.
- **Shape.** One pill: `dock::H` tall (an MD icon button, 28, with
  `dock::PAD` 6 round it and the 1 pt hairline), fully round ends.
- **Content.** The same groups, in the same order, as the toolbar had:
  `[Undo Redo] | [Fetch Pull Push] | [Branch Stash Pop] | [Terminal GitHub]
  | [Refresh]`. MD icon buttons (`tool_button`, `tool_button_why`,
  `busy_icon_button`), 4 pt apart in a group; a 1 × 16 pt `border` rule
  between groups, 8 pt clear of each.
- **Surface.** `popover` fill, the 1 pt `border` hairline, and the one
  elevation of the system: a soft `shadow-md` in the `elevation` colour
  (`theme.json`, light 10 %, dark 45 % black). The dock is the only surface
  that floats over content, so it is the only one with a shadow; the
  `ui::controls::dock_bar` and `dock_separator` controls draw it.

## Content it covers

The dock never hides the last of anything:

- The history list ends in a footer `dock::CLEARANCE` tall (the dock's
  height plus its margin), so its last row scrolls above the dock.
- The diff and the file view's diff end `dock::CLEARANCE` above the bottom.
- The changes and details lists leave the same room under their last row
  while the dock covers the side pane (`dock::pane_clearance`).

## Layers and visibility

Above the panes, after them in the tree; under the dialog (`prompt_layer`)
and the ⌘K palette, which come later. Tooltips and menus are popups, over
everything; a tooltip opens above its button (nsh's default side). The dock
is not shown over Settings (it is unmounted while Settings is up and rises
in again after) nor in the empty window (no repository is mounted). Outside
its pill it takes no pointer (`PointerEvents::BoxNone`).

## Motion

Rises in (`motion::rise`: fade from 0, 4 pt up, `FAST`, ease out) as it is
made: with the repository, and on leaving Settings. Instant under reduced
motion.

## Keyboard and accessibility

- A toolbar for VoiceOver (`AccessibilityRole::Toolbar`) named "Repository
  actions"; each button keeps its label and its tooltip with the shortcut
  and, while disabled for an operation in progress, the reason.
- Tab reaches the dock after the main content (sidebar, history, side
  pane) and before a dialog. The shortcuts are the menu bar's and are
  unchanged (⌘Z, ⇧⌘Z, ⇧⌘F, ⇧⌘P, ⌘P, ⌥⌘P, ⇧⌘N, ⌥⌘S, ⇧⌥⌘S, ⌘R); Push's menu
  still opens on a right-click or ⌃↩.
- The error bar's Dismiss still hands the focus to Refresh, now in the dock.

## Checked by

`tests/dock.rs` (headless, 1440 × 900): the toolbar role and name; each
action in the dock once and Search in the top bar; the dock's centre and
bottom; clear of the divider; the history's oldest row above the dock once
scrolled to the end; Fetch from a local bare remote; Undo after a commit
made in the app; gone over Settings and back after. `dock::tests` covers
the placement rule.
