# The diff's room under the dock

The request: "diff 보기(커밋 diff, 파일 diff, 나란히 보기, WIP diff 모두)의
아래쪽에 하단 독이 가리는 만큼 여백을 준다: 끝까지 스크롤했을 때 마지막 diff
줄이 독에 가리지 않고 독 위에 보여야 한다." In English: every diff
(a commit's, a file's, split, the work tree's) leaves room at its bottom
for the floating dock, so that at the end of the scroll the last line sits
above the dock, not under it.

Scope is this one thing: the bottom of the diff. Nothing else changes in
the dock, the diff header, the side pane or the history.

Read alongside `docs/design/dock.md` (the dock and its placement),
`docs/design/ui-zoom.md` (zoom), `src/shell/dock.rs`
(`Place`, `Placement`, `pane_clearance`, `sidebar_clearance`),
`src/shell/diff.rs` (`diff_pane`), `src/shell/file_view.rs` (the file
view's diff) and nsh-base 0.9.0 `src/diff/view.rs` /
`src/diff/controller.rs` (`content_inset`, `clamp_inset`).

## 0. What is there now (before)

Screens: `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe … diff|split|file-diff dark|light`
at 1440 x 900. (In this session the script captured an empty
window, so the reference shots are the earlier ones of the same build
line: `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/diff-dark.png` and `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/file-diff-dark.png`. The
reviewer takes fresh ones, see section 8.)

Both diff panes put the diff in a container with
`.pb(zpx(dock::CLEARANCE))` (`diff.rs` `diff_pane`, `file_view.rs` file
diff). So:

1. **A dead band.** The diff's viewport stops 58 pt above the window's
   bottom at every width, in every placement, at every scroll position. The
   band is the pane's `background` with the dock floating in its middle. Left
   and right of the dock the band is empty: it is chrome made of nothing, and
   it takes three diff lines off every screen.
2. **The cut-off line.** The viewport's bottom edge cuts a code row in half
   right at the band (line 31 in `diff-dark.png`), so the edge of the
   content reads like a frame.
3. **No room to finish.** The scroll ends with the last row flush against the
   band, so the last line's bottom meets the dock's top edge with no air.
   With a zoom step or a different dock height the two drift out of step,
   because the padding is a constant and not the dock's actual place.
4. **Always on.** The band is there even when the dock does not stand over
   the diff.

## 1. Goal

The diff runs to the window's bottom edge, under the floating dock, like
the history does. When the dock stands over the diff, the diff's scroll
content ends with room for it. The user scrolls to the end (trackpad, End,
⌘↓, next-hunk) and reads the last line clear of the dock, with air between
them. When the dock is not over the diff, there is no extra room.

## 2. Layout

All sizes in points at 100 % zoom; every one goes through `zf` / `zpx` so a
zoom step scales them together with the dock (section 2.4).

### 2.1 The viewport

- Remove the container's `.pb(zpx(dock::CLEARANCE))` in both places
  (`diff.rs` `diff_pane`, `file_view.rs` file diff). The `diff_view` fills its
  container to the window's bottom edge. The dock floats over the lowest
  58 pt of it, as it floats over the history.
- No fill, rule, fade or scrim is added under or around the dock. The dock's
  own pill (`dock_bar`, `popover` fill + its hairline) already separates it
  from the code beneath.

### 2.2 The bottom inset

- `diff_view().content_inset(...)` gets an `EdgeInsets` with only `bottom`
  set (`top`, `left`, `right` stay 0, so nothing else moves):
  - **dock over the diff:** `bottom = zf(dock::CLEARANCE + DIFF_AIR)`, that
    is 58 + 8 = **66 pt** at 100 %. `CLEARANCE` (= `dock::H` 42 +
    `dock::MARGIN` 16) brings the last row's bottom to the dock's top edge;
    `DIFF_AIR` = 8 pt is the air above it, the same 8 the changes list uses
    in `pane_clearance(8.0)`.
  - **dock not over the diff, or not shown:** `bottom = 0`.
- nsh draws the inset as an empty spacer after the rows inside the scroll
  content (`view.rs`: `.h(clamp_inset(..).bottom)`), on the diff's own
  `background`. It does not tint, it has no gutter, and in split layout it
  spans both sides with no centre rule (the rule belongs to the rows).
- A negative or non-finite value is clamped to 0 by `clamp_inset`; the
  helper still returns only finite, non-negative values.

### 2.3 When the dock is "over the diff"

The rule is geometric, not per screen: the dock is over the diff when its
horizontal span overlaps the diff's.

- The diff's span, in the repository area's coordinates (the window less the
  rail): from `zf(SIDEBAR_W)` + the file view's column (`zf(FILE_HISTORY_W)`
  while the file view is open, else 0) to the side pane's divider
  (`area - pane`). These are the same three inputs `Placement::new` already
  takes.
- The dock's span from its `Place`, as `dock()` lays it out:
  - `Centre { .. }`: `start = (area - w) / 2`, `end = start + w`.
  - `Between { left, right, .. }` with `left > 0`: centred between `left` and
    `area - right`.
  - `Between { left: 0, right, .. }` (justified to the end): `end = area -
    right`, `start = end - w`.
- Over the diff when `start < diff_end && end > diff_start`.
- Before the dock has measured itself (`width` is `None`) the dock counts as
  over the diff, so the first frame already has the room and nothing jumps
  when the dock's `rise` entrance lands.
- The dock is not mounted while Settings is shown (`prefs.shown`); the helper
  then answers "not over". (No diff is visible under Settings today, but the
  rule must not depend on that.)

With today's placements the dock is over the diff in practice at every
window width. The rule exists so that the inset follows the dock if
placement changes (a pane wider than the area, a future dock that moves to
a side or hides), and the reviewer verifies the "no inset" branch with a unit
test rather than a screenshot (section 8).

### 2.4 Reuse, not a new calculation

Add one sibling to `pane_clearance` / `sidebar_clearance` in
`src/shell/dock.rs`, built the same way (read `Placement` from context,
return a `Copy` closure, zoom through `zf`):

```rust
/// The room a diff leaves under its last line: the dock's clearance plus
/// the diff's air while the dock stands over the diff, else none.
pub fn diff_clearance() -> impl Fn() -> Points + Copy + 'static
```

- It returns `px(zf(dock::CLEARANCE + DIFF_AIR))` or `px(0.0)`.
- It reads a new `Place`-level predicate on `Placement`, e.g. a
  `Memo<bool>` `over_diff` computed next to `place` from the same `area`,
  `pane`, `column` and `width` (section 2.3). `place_over_diff` and
  `place_with` are not changed: the dock lands exactly where it lands now.
- `DIFF_AIR` is a constant next to `CLEARANCE` in `theme::dock`
  (`pub const DIFF_AIR: f32 = 8.0;`), added by the implementer with the
  helper, so the number lives in one place.
- Both diffs call it: `content_inset(move || EdgeInsets { bottom:
  diff_clearance()(), ..EdgeInsets::default() })` (or the closure form nsh's
  `Prop` takes).

### 2.5 What else stands in that container

- **Image versions** (`image_versions`, shown in place of the diff for an
  image) and the **notice** (`notice`, failed / held / binary messages)
  lived inside the padded container and relied on its padding. They now take
  `.pb(diff_clearance())` themselves, so their content still ends above the
  dock. The image cards keep their own 16 pt padding on top of it.
- The **blame** lens in the file view is not a diff and is out of scope.

### 2.6 Zoom

Every term is zoomed: `zf(CLEARANCE + DIFF_AIR)`, and `CLEARANCE` is built
from `dock::H` (`size::LG` + pads) and `dock::MARGIN`, which the dock itself
draws through `zpx`. The diff's rows are zoomed (`zpx(size::DIFF_LINE)`,
`zpx_text(13)`). So at 67 %, 100 %, 150 % the last line's bottom sits the
same 8 zoomed points above the dock's top edge. The helper's closure reads
zoom reactively (as `pane_clearance` does), so ⌘+ / ⌘- / ⌘0 update the inset
without reopening the diff.

## 3. Components

- Existing: nsh's `diff_view` (`DiffView`) with its `content_inset` prop;
  githago's dock (`dock_bar`, `dock_action`, `dock_icon_button`) unchanged.
- No new `src/ui` control, no new variant. Rest, hover, pressed, focused,
  disabled and selected states of everything on screen are unchanged; the
  inset spacer has no states (it is not focusable or pressable, and a click
  in it does nothing, as a click past the last row does now).

## 4. Tokens

- Colours: none new. The inset is the diff's existing `background`; the dock
  keeps `popover` and its hairline. No raw colours.
- Sizes: existing `dock::CLEARANCE`, `dock::H`, `dock::MARGIN`,
  `size::DIFF_LINE`. New size constant `dock::DIFF_AIR = 8.0` (section 2.4),
  appearance-independent (same in light and dark). `theme.json` is not
  touched.

## 5. States

- **Empty** (a diff with no rows, e.g. a mode-only change, or a patch that is
  `None` and the diff hidden): the notice takes the clearance (2.5); the
  hidden diff's inset is irrelevant.
- **Loading**: the diff keeps its current loading presentation; the inset
  applies once rows exist. No layout jump when rows arrive, because the
  inset is a spacer after the rows.
- **Error** (`Load::Failed`): the notice, clear of the dock.
- **Short diff** (fewer rows than the viewport): the content is shorter than
  the viewport, no scroll, and the rows sit at the top as now. The inset
  only adds scrollable room when the content overflows; it must never make a
  short diff scroll by itself unless rows + inset exceed the viewport, in
  which case scrolling to the end shows the last line above the dock.
- **Long lines**: horizontal scroll is unaffected (`left` / `right` stay 0);
  with soft wrap the last wrapped row is the one that clears the dock.
- **Many items** (a large commit, thousands of rows; the "all changes"
  diff with file headers): the inset is one spacer at the end; at the end of
  the scroll the last file's last row is above the dock. The sticky file
  header at the top is unaffected (`top` stays 0).
- **Conflict diff** (`conflict_diff_styles`): same inset.
- **Narrow window / wide side pane**: the dock is centred over everything
  (`Place::Centre { over_pane: true, .. }`); it is still over the diff, so
  the inset stays.
- **Keyboard focus**: next / previous hunk and line selection that scroll a
  row into view at the bottom bring it above the dock, not under it, because
  nsh measures to the content including the inset (review.rs uses
  `content_inset`). A focused row never ends under the dock.

## 6. Keyboard and accessibility

- No new shortcuts. End / ⌘↓ / Space-to-page / next hunk reach the true end:
  the last line above the dock.
- Tab order unchanged: the diff, then the side pane, then the dock (the dock
  is after the panes for Tab, as now). The spacer is not in the tab order and
  has no accessible name; VoiceOver reads the same rows as before.
- Restored scroll positions (`restore_scroll`, the file view's
  `watch_scroll`) are offsets from the top; the bottom inset does not move
  them.

## 7. Motion inventory

| Change | Tool | Duration / easing | Why |
|---|---|---|---|
| Diff opens (pane slides in, `moves.pane`) | existing transition, unchanged | as now | The inset is present from the first frame, so nothing settles after the entrance. |
| Dock enters (`motion::rise`) | existing, unchanged | as now | The inset does not wait for it (section 2.3: unknown width counts as over). |
| Inset turns on / off (dock moves over or off the diff while the window or side pane is resized) | **none**, instant | 0 | The inset is the scroll content's length, not something the user looks at. Animating it would drag the scroll position at the end of the content and make the last line drift while the user drags a divider. When scrolled to the end and the inset shrinks, nsh clamps the offset in the same frame. |
| Zoom step (⌘+ / ⌘-) | none, as the rest of the zoom | 0 | Zoom re-lays out the window in one frame (ui-zoom.md); the inset follows in that frame. |
| Scroll to end, next hunk | nsh's own scroll behaviour, unchanged | as now | |

Reduced motion: nothing here adds motion, so there is nothing to reduce; the
existing transitions keep honouring it as they do now.

## 8. How it serves the five principles

1. **Clean, light, open, fast.** The 58 pt dead band goes; the diff gains
   about three lines on every screen. The inset is a number, computed from
   signals that already exist, with no waiting and no extra layout pass.
2. **Celebrate typography.** The code's rows, the content's type, run to the
   bottom edge instead of being cut by a padding edge; the end of the diff is
   marked by space, not by a line.
3. **Alive in motion.** Existing entrances stay; nothing is added that
   moves for its own sake, and the one change that could move (the inset)
   deliberately does not, so scrolling stays exact (section 7).
4. **Content, not chrome.** The diff is the interface: it fills its pane and
   the dock floats over it as the only chrome, with room left for it only
   where it actually stands.
5. **Authentically digital.** No fade, gradient or shadow to hint at
   "more below"; flat background, real pixels, the existing pill.

## 9. Acceptance criteria

Shots with `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> <scene> <light|dark>`
at 1440 x 900 unless stated. "Scrolled to the end" means after End or a
scroll to the bottom in the running app.

- [ ] `diff`, `split`, `file-diff`, `wip` (open a work-tree file's diff),
      light and dark: the diff's rows continue under the dock to the
      window's bottom edge at the top of the scroll. There is no empty band
      across the diff pane above the window's bottom edge, and no row is cut by
      an edge 58 pt above the bottom.
- [ ] Same four diffs scrolled to the end, both appearances: the last line
      is fully visible, its bottom 8 pt (± 1 pt) above the dock pill's top
      edge; below it only the diff's flat background and the dock.
- [ ] Split layout scrolled to the end: both sides end at the same height;
      the inset under them has no centre rule, no tint, no gutter.
- [ ] Commit "All changes" diff scrolled to the end: the last file's last
      row clears the dock; the file header at the top is unaffected.
- [ ] Zoom 67 %, 100 %, 150 % (`GITHAGO_ZOOM=0.67|1.5`, `diff` scene,
      scrolled to the end): the last line clears the dock with the same
      zoomed 8 pt of air; changing zoom with ⌘+ / ⌘- while scrolled to the
      end keeps the last line above the dock without reopening the diff.
- [ ] `file-diff-history` (FILE HISTORY column open), and a narrow window
      (`SHOT_SIZE=1100x800`) where the dock is centred over everything: the
      last line still clears the dock.
- [ ] An image diff and a failed / binary notice: the images and the notice
      text end above the dock, as before.
- [ ] Next hunk (keyboard) onto the last hunk: the hunk's rows are above
      the dock, not under it.
- [ ] No new colour, fill, border, shadow or gradient anywhere near the dock
      or the diff's bottom; `theme.json` unchanged.
- [ ] Unit tests in `dock.rs` next to the placement tests: the predicate is
      true for today's placements (centred, `Between` over the diff, centred
      over everything), true while the dock's width is unknown, and false for a
      dock span entirely left of the diff's start or right of the divider; and
      `diff_clearance` returns 0 when the dock is not over the diff.
- [ ] The inset flips without animation when a resize moves the dock on or
      off the diff; the scroll position does not drift while dragging the side
      pane's divider at the end of a diff.
- [ ] `cargo build` and `cargo test` pass (`branches_rename_delete_and_track`
      in `tests/branches.rs` is a known flake).
- [ ] Version 0.1.11 in `Cargo.toml` and `Cargo.lock`; the commit title
      starts `0.1.11: `.
