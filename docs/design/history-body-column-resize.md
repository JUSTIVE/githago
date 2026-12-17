# History: resize columns from the list body

Amends `docs/design/history-rows.md` (columns) and the header's
`col_resize_handle` (`src/shell/history.rs`, about line 1843). Code it
touches: `src/shell/history.rs` (`col_resize_handle`, `column_header`,
`history`, `commit_list`), `src/shell/scene.rs` (one new debug scene).
No new token, no change to `theme.json` or `src/ui/`.

Version: `Cargo.toml` (and `Cargo.lock`) 0.1.18 → **0.1.19**; the commit
title starts `0.1.19: …`.

## 1. Goal

Today a column of the commit history is resized only from the 28 pt header
line. With this change the same column boundary works anywhere down the
list: put the pointer on the boundary at any row, see the column-resize
cursor, and drag. The column widens or narrows exactly as it does from the
header. A double-click restores the default, and the width is saved where
the header saves it. Users resize the column where they are already looking
(a long ref name at row 40, a graph clipped mid-list), with no trip to the
top of the pane.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | Nothing new is drawn at rest: no rules, grips or column lines in the body. The handles are invisible 8 pt hit strips. There are at most five of them, in one overlay. Rows are not touched, so scrolling costs what it did (§9 holds the numbers). The drag follows the pointer frame by frame and is saved once, on drop. |
| **Celebrate typography** | The column labels in the header (Eyebrow: REFS, GRAPH, DESCRIPTION, AUTHOR, DATE, COMMIT) stay the only column chrome. Body text is not shifted, boxed or underlined to show a boundary. Resizing gives the summary (Body) more or less room to read. |
| **Alive in motion** | The header grip for the boundary lights in the accent over `INSTANT` as the pointer reaches it anywhere in the body. Dragging moves the columns live. A double-click glides the column back over `BASE`. Under reduced motion the colour change and the glide happen at once. |
| **Content, not chrome** | The history fills the pane. Its boundaries become controls without any visible control: the cursor is the affordance. While you drag, the only highlight is the same 2 × 14 pt grip the header already shows, not a line across the commits. |
| **Authentically digital** | Flat accent fill on a 2 pt pill. No shadow, no bevel, no ghost column, and the system resize cursor. |

## 2. Layout

The history pane, top to bottom: search band (when open), **header line
28 pt** (`HEADER_H`, hairline `border_b_1` under it), then the **body**,
the `flex_1().relative()` container holding the worktree WIP row (when
shown) and the virtual commit list. The dock floats over the body as now.

### 2.1 Boundaries (x is identical in header and body)

All widths come from the one `fit` (`RowCols`, already at the zoom). The
header's cells and the rows already share it, so a body boundary is the
header boundary at the same x, to the point.

| Boundary | What the drag resizes | x (from the pane's leading edge) | Strip spans | Shown when |
|---|---|---|---|---|
| REFS → GRAPH | refs (`cols.refs`), drag right = wider | `refs` | `x − 4 … x + 4` | `fit.refs > 0` |
| GRAPH → DESCRIPTION | graph (`cols.graph`), drag right = wider | `refs + graph`, on the graph's bar | `x − 4 … x + 4` | always with commits |
| DESCRIPTION → AUTHOR | author (`cols.author`), drag left = wider | the author cell's leading edge | `x − 4 … x + 4` | `fit.author` |
| AUTHOR → DATE | date (`cols.date`), drag left = wider | the date cell's leading edge | `x − 4 … x + 4` | `fit.date` |
| DATE → COMMIT | id (`cols.id`), drag left = wider | the id cell's leading edge | `x − 4 … x + 4` | `fit.id` |

- Strip width: **8 pt** (`zpx(8.0)`), centred on the boundary. This is the
  header handle's width (`left/right(zpx(-4.0))`, `w(zpx(8.0))`), and it
  scales with the zoom the same way.
- Strip height: the whole body, from directly under the header's hairline
  to the body's bottom edge. That includes the WIP row and the area under
  the floating dock (the dock stays on top and keeps its presses).
- Trailing edge: the body keeps `pr(GAP)` like the header and rows, so the
  trailing three boundaries line up with the header's.

### 2.2 Structure (overlay, not per row)

One overlay for the body, **not** a handle in each row:

```
body (flex_1, relative)
├─ wip_row                      (as now)
├─ dynamic(list | empty states) (as now)
├─ column_edges overlay         NEW: absolute, inset 0, PointerEvents::BoxNone
│    a twin of the header's cell row: refs w · graph w · flex_1 · author ml(GAP) w ·
│    date ml(GAP) w · id ml(GAP) w, pr(GAP); every cell BoxNone; each boundary's
│    8 pt strip an absolute child (PointerEvents::Auto) placed as the header's is
└─ veil (skeleton)              (as now, above everything while it fades)
```

- Build the overlay's cells with the same widths and margins as
  `column_header` (ideally one helper that both call) so the x positions
  cannot drift. It then also follows a side-pane layout glide frame by
  frame, because it is laid out in the same pass.
- The overlay exists only while `shows == Shows::Commits`. It is not
  present during Loading, Failed, Empty or NoMatch (§5).
- Why an overlay: a row's render cost must not grow. A handle per row
  would add five views and their bindings to every row mounted while
  scrolling. The overlay is five views in total, whatever the history's
  length.

### 2.3 Wheel and trackpad over a strip

nsh sends a wheel to the hit view and then its **ancestors**
(`nsh_core::input::wheel_listener`). The overlay is a sibling of the list's
scroll view, not its child, so a wheel over a strip would otherwise stop
there. Each strip therefore takes the wheel and forwards it:

- `on_wheel(|e: &WheelEvent|)` → `dy = e.delta.points(zpx(t::ROW_H)).y`
  (line deltas count as a row each). Then
  `list.scroll_to_offset(clamp(offset + dy, 0, content − viewport), false)`.
- `offset`, `content` and `viewport` are `Stored` values written in the
  list's existing `.on_scroll` (`ScrollEvent::offset.y`, `content_size`,
  `size`). That adds one store per scroll event, and nothing per row.
- Horizontal deltas are ignored; the history does not scroll sideways.
- Lift the list's `ElementRef` and those stores from `commit_list` to
  `history()` so the overlay can reach them.

If forwarding feels wrong on a real trackpad (no momentum, or the list
stalls at the strip), fall back to §9's alternative only if its numbers
pass. Do not ship a strip that swallows the wheel.

## 3. Components

### 3.1 Existing, reused

- `col_resize_handle` (`src/shell/history.rs`): the header grip, a 2 × 14 pt
  `rounded_full` pill. At rest it is `theme().border`; while hovered or
  dragged it is `theme().primary`.
- `controls::glide(ms)` for the reset glide (it does nothing under reduced
  motion).
- `history_cols::{clamp, *_MIN, *_MAX, *_DEFAULT}` and
  `prefs.update(|s| s.history_columns = …)` for limits and saving. Both
  are unchanged.

### 3.2 Changed: one shared edge state

Lift the five grab/drag/drop/reset closure sets out of `column_header`
into one value made in `history()` and passed to both the header and the
overlay:

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge { Refs, Graph, Author, Date, Id }

struct ColumnEdges {          // Copy: signals and stored values only
    hovered: Signal<Option<Edge>>,   // pointer over that edge's header or body strip
    dragging: Signal<Option<Edge>>,
    start: Stored<f32>,              // the width the drag began at (one drag at a time)
    // grab(edge), drag(edge, dx_at_100), drop(edge), reset(edge): today's closures, per Edge
}
```

- `hot(edge) = hovered == Some(edge) || dragging == Some(edge)`. The header
  pill for `edge` reads `hot(edge)`, whichever strip (header or body) the
  pointer is on. This is how the body gets "the same look as the header"
  (§7).
- The drag maths stays as it is today: the delta is divided by
  `untracked(t::z)`. Refs, date and id start from `cols.*`. Graph starts
  from `cols.graph` or else `g::width(lanes)`. Author starts from
  `cols.author` or else `author_display.default_width()`. Leading edges
  (author, date, id) subtract dx.
- The drop saves exactly as today (`save()` on drop). The reset sets the
  default (`REFS_DEFAULT`, `graph = None`, `author = None`, `DATE_DEFAULT`,
  `ID_DEFAULT`), saves, and calls `controls::glide(motion::BASE)` first so
  the columns glide (§7). The glide applies to header resets too, since
  the code is shared.

### 3.3 New variant: body edge strip (`col_resize_strip`, private to `history.rs`)

An invisible sibling of the header grip. It has the same hit area and
behaviour and no visible child.

| State | Look | Behaviour |
|---|---|---|
| Rest | Nothing drawn. The commits underneath show through unchanged. | — |
| Hover | Column-resize cursor (`Cursor::ColResize`). The header grip for this edge turns `primary`. The row underneath loses its hover wash, because the pointer is no longer on the row. | `hovered = Some(edge)` on enter, `None` on leave (only if it is still this edge) |
| Pressed / dragging | Cursor stays col-resize. Header grip stays `primary`. The column moves live. | `claim_touches(TouchClaim::on_start())`, `keep_touches(true)`, `on_responder_grant` → grab, `on_responder_move` → drag(`e.gesture.delta.x / z`), release or terminate → drop |
| Double-click | The column glides back to its default. | `on_press` with `clicks == 2` → reset(edge) |
| Focused | Not focusable: the strip is a pointer shortcut for the header's grip. | `focusable(false)`, `accessibility_elements_hidden(true)` |
| Disabled | Not rendered: the column is hidden by `fit` or the body is not showing commits. | `style_when(hidden)` per §2.1 |
| Selected | n/a | — |

A strip has **no** `on_press` for single clicks, **no** `on_context_menu`
and **no** drag source. Because the strip is not inside a row, pressing or
right-clicking it never reaches the row. It does not select, focus or
open a menu.

### 3.4 Fix in the header grip (needed for "the same cursor")

`col_resize_handle` calls `.cursor(Cursor::ColResize)` and then
`.cursor_pointer()` (added in 0.1.16, `0e8d953`). The second call
overwrites the style key, so the header grip shows a pointing hand. Remove
`.cursor_pointer()` from the grip. A resize grip shows the resize cursor,
both in the header and in the body.

## 4. Tokens

Existing only:

| Token | Light | Dark | Used for |
|---|---|---|---|
| `border` | `#ededf0` | `#252529` | header grip at rest |
| `primary` | `#3b6cf6` | `#6e8ff7` | header grip while hot (hovered or dragged, in header **or** body) |
| `motion::INSTANT` | 120 ms | | grip colour |
| `motion::BASE` | 240 ms | | reset glide |
| `row_fit::GAP`, `HEADER_H`, `t::ROW_H` | 12 / 28 / 34 pt | | layout |

No new token. No colour is added outside `theme.json`, because the body
draws nothing.

## 5. States

| State | Body edges |
|---|---|
| **Loading** (skeleton veil) | None. The overlay is not mounted, and the skeleton keeps `PointerEvents::None`. The header grips work as today. |
| **Failed / Empty / NoMatch** | None. The body is an empty state with no columns. |
| **Commits** | One strip per shown boundary (§2.1). |
| **Narrow pane** | A column `fit` hides (date, id, author, refs → 0) loses its strip in the header and in the body together. The graph strip always shows. |
| **Long text** | Unaffected. Summaries keep truncating at their own edge. Dragging the graph or refs edge changes the room live. |
| **Many items** (crepe, about 2,000 listed, more paged in) | Always at most 5 strips. Rows mounted while scrolling are as before. |
| **Wheel or trackpad over a strip** | The list scrolls (forwarded, §2.3), including momentum. |
| **Search band open** | The header moves down, and the overlay moves with the body. |
| **Zoom** (⌘+ / ⌘−, 90 % base) | The strips are `zpx(8)`. x comes from the zoomed `fit`. Drag deltas are divided by `z` and stored at 100 %, as in the header. |
| **Side pane opens or closes** | The columns glide (existing `glide(BASE)`), and the strips glide with them in the same layout pass. |
| **Keyboard focus** | Unchanged. A body drag does not take or drop the history's focus. If the list had the keyboard, ↑/↓ still move the selection after the drop. |
| **During a drag** | Scrolling still works, and the width keeps following the pointer. Only one drag at a time (one `start`). |

## 6. Keyboard and accessibility

- No new shortcut and no new Tab stop. The body strips are pointer-only
  twins of the header grips, so they are `accessibility_elements_hidden`
  and not focusable. The header grips are unchanged for screen readers.
  Making them keyboard-adjustable like `pane_divider` is a separate
  feature, out of scope here.
- Rows keep their roles, labels and selected state. A strip never appears
  in a row's accessibility subtree.
- Tab order is unchanged: search band → history list → ….
- `test_id`s for tests: header grips `col-edge-{refs,graph,author,date,id}`,
  their pills `col-edge-{…}-line`, body strips
  `col-body-edge-{refs,graph,author,date,id}`.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion | Why |
|---|---|---|---|---|
| Pointer onto a body or header strip: header grip `border` → `primary` | `transition_colors` on the pill | `INSTANT` 120 ms, default ease | 0 ms (read `reduce_motion()` as `pane_divider` does; the header grip gets this too) | A quiet acknowledgement that the boundary is live |
| Pointer off: `primary` → `border` | same | 120 ms | 0 ms | Symmetric |
| Drag begins (press on a strip) | none | — | — | Already hot from hover, so there is nothing new to animate |
| Drag moves: column widths | none (direct) | follows the pointer every frame | same | Animating a direct manipulation would lag behind the hand |
| Drop | grip colour as above, if the pointer has left the strip | 120 ms | 0 ms | — |
| Double-click reset (header or body) | `controls::glide(motion::BASE)` before the width change | 240 ms, ease-in-out (`LayoutCurve::EaseInEaseOut`) | at once (`glide` is a no-op) | A jump of up to hundreds of points reads better as a glide. This matches the side pane's width jumps. |
| Row under the pointer loses its wash on entering a strip | existing row `transition_colors` | `FAST` 180 ms | as now | Shows that the press there is not the row's |
| Strip appears or disappears as `fit` hides a column | none | — | — | Invisible |
| Cursor | system | — | — | — |
| Wheel over a strip | forwarded native scroll | as native | — | No added motion |

## 8. Acceptance criteria

Screenshots come from `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe
<out> <scene> light|dark` at 1440 × 900. The implementer adds the debug
scene **`history-col-hot`**, which holds `hovered = Some(Edge::Graph)` as
if the pointer rested on the graph boundary in the body.

- [ ] A1. `history` scene, light and dark: the body looks pixel-identical
      to 0.1.18. There are no lines, grips or column rules in the rows.
- [ ] A2. `history-col-hot`, light and dark: the GRAPH header grip is the
      accent (`primary`) 2 × 14 pt pill and the other four are `border`.
      Nothing in the body is highlighted.
- [ ] A3. A test screenshot (`.nsh/` test or `tests/history_columns.rs`
      with `use_scale(1.0)`) after `drag("id:col-body-edge-graph" at row
      ~10, +60 pt)` matches a screenshot after the same drag on
      `id:col-edge-graph`: same graph width, same summary x, ±0.5 pt.
- [ ] A4. The same comparison for refs (+40), author (−30, wider), date
      (−30) and id (−20). Each is clamped at its MIN and MAX exactly as
      the header clamps it.
- [ ] A5. `settings.json` `history_columns` is unchanged mid-drag
      (`drag_and_hold`) and holds the new width after `drop_held`, for a
      body drag.
- [ ] A6. A double-click on a body strip restores the default (refs 148,
      graph auto, author auto, date 84, id 68) and saves it. In a
      mid-glide frame the column is between the old and the new width,
      and with reduced motion it lands in one frame.
- [ ] A7. Pressing, double-clicking or dragging a body strip does not
      change `selected_row`, opens no context menu (right-click on the
      strip: no menu), and does not move keyboard focus. A press 6 pt away
      from the boundary, outside the strip, selects that row as before.
- [ ] A8. `app.scroll` (or a wheel) with the pointer on a body strip
      scrolls the history: the top row changes by the same amount as the
      same scroll 20 pt to the side.
- [ ] A9. At 125 % and 75 % zoom (`GITHAGO_ZOOM`), each body strip's x
      equals its header grip's x (±0.5 pt). A +60 pt drag stores
      `60 / z` points.
- [ ] A10. At a narrow history (`SHOT_SIZE=900x800`, side pane open),
      the hidden columns (date, id, …) have no strip in the body and no
      grip in the header.
- [ ] A11. In the `loading`, `load-error`, `empty-repo` and no-match
      search scenes there are no body strips (`col-body-edge-*` absent).
- [ ] A12. The header grip shows the column-resize cursor, not the
      pointing hand (`.cursor_pointer()` removed). This is verified on
      the view's style in a test, because the cursor is not in
      screenshots.
- [ ] A13. §9's table is filled in with real numbers. The "after"
      scroll-frame p95 is within 0.5 ms of "before", and mount items per
      row are unchanged.
- [ ] A14. `cargo build` and `cargo test` pass, apart from the known
      flakes (`branches_rename_delete_and_track`, `sidebar_virtual`,
      `index_lock`, `row_focus`). Version 0.1.19, commit `0.1.19: …`.

## 9. Performance (the implementer fills this in)

Method (from `docs/design/perf-pass.md` §9.1, the real-window part):

1. "Before" = `a26ca81` (0.1.18) in its own worktree and target dir.
   "After" = the feature.
2. Build both with
   `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo build --release`.
3. Run `GITHAGO_SCENE=perf-scroll NSH_FPS=hidden` on crepe (this scene
   scrolls the history 40 pt every 16 ms, down 3 s and up 3 s). Five
   launches each, keeping the `nsh::fps` lines from stderr. Kill every
   window you start.
4. Report medians, with the worst run in brackets.

Measured 2026-12-17 on crepe, 10 launches each, interleaved (before, after,
before, ...). The screen was locked, so no real window shows frames; both
sides ran in nsh's macOS test host (`nsh test --target macos --fps -v`, with
`GITHAGO_SCENE=perf-scroll NSH_FPS=hidden`, a debug-assertions build of the
dev profile, which is optimized). `--release` with
`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true` did not build the host here
(`can't find crate for zeroize_derive`), so these are not release numbers.
Rows are the `nsh::fps` seconds of the scroll (commits >= 40 a second, 5 or 6
seconds a launch, the load second left out); "median" is the median of the
10 launches, the worst launch in brackets.

| Measure | Before (0.1.18) | After (overlay) |
|---|---|---|
| Scroll frames: median frame ms | 3.90 (6.25) | 4.36 (4.66) |
| Scroll frames: p95 frame ms | 9.65 (20.35) | 9.99 (11.95) |
| Scroll frames: max frame ms (the window's max, last scroll second) | 15.7 (46.1) | 19.4 (34.4) |
| Frame rate shown (fps) | 46.6 (42.6) | 47.2 (46.2) |
| Mount `items` per commit, over the scroll | 2.35 (2.43) | 2.28 (2.44) |
| Views per mounted commit row | `commit_row` untouched | the same (the five strips are not in any row) |

Pooled over every scroll second of the 10 launches the p95 is 10.20 ms
before and 10.29 ms after (+0.09 ms; the launch medians differ by +0.34 ms,
inside the launches' own spread of 7 to 20 ms). The p95 is within 0.5 ms.
The max is a single slow frame in a launch, and varies from 11 to 46 ms
either way.

Alternative, only if forwarding the wheel (§2.3) fails: one strip layer
per row. Measure it the same way, add its column to the table, and adopt
it only if its p95 is within 0.5 ms of "before". Otherwise keep the
overlay and fix the forwarding.

Not covered by these numbers: wheel forwarding. `perf-scroll` drives
`list.scroll_to_offset` directly, so it never runs a strip's wheel path.
That path is measured on a real window only through nsh's macOS host
(`nsh test --target macos`), where a 600 pt trackpad gesture over a strip
moved the list about 380 pt before the fix (whole events lost, as each aimed
from an offset the list had not reported yet) and 600 pt beside it. The
strip now aims each wheel from the last target sent and the list's reports
hold off for 250 ms after the last strip wheel. Not re-measured on the
macOS host in this round; the headless tests
(`a_burst_of_wheels_over_a_strip_scrolls_as_far_as_beside`) report each step
at once, so they cannot show the in-flight case.

### nsh 0.10 (0.1.30), checked again

githago moved to nsh 0.10.0 (docs/design/nsh-0.10.md, sections 3.1 and 4.3).
Re-checked in `nsh-core-0.10.0` and `nsh-platform-macos-0.10.0`:

- There is still no public relative scroll (`scroll_by`): the only
  `scroll_by` is the core's own for a `ScrollHost`. `ElementRef` gained only
  `layout_rtl`. The strip keeps aiming from the last target it sent.
- `on_wheel` keeps its contract (`input::wheel_listener` is identical): the
  nearest listener that is not a scroll view takes the wheel, so the hold and
  the wheel count (`ListScroll` `hold`, `wheels`, `WHEEL_HOLD`) stay, as do
  `specs/StripWheel*.tla`. `wheel_along` passes wheels only to scroll views
  around the element, and the strip is the list's sibling.
- The headless runner still reports a scroll in the same step. JS `app.wheel`
  is new but headless only. The in-flight case is still covered by the
  specs and not by a test.
- **Changed here:** `ListScroll.rows` and the `fresh` test are gone.
  `List::on_content_size_change` (new in 0.10, once per commit) writes
  `content` as the list lays out, and the history's own `on_layout` writes
  `viewport`, so a strip wheel clamps to the true bottom even right after a
  page loaded and before any scroll. Before, a long wheel down aimed past the
  old bottom (no clamp while `rows` differed) and the wheel up that followed
  spent its first steps unwinding it: the list did not move. New test
  `a_strip_wheel_up_after_a_page_loads_moves_the_list_on_its_first_step`
  (A8f) fails on 0.1.29's code (0 pt) and passes now (40 pt).

