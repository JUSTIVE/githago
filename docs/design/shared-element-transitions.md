# Shared element transitions

When a view in githago replaces another, the element the two share (a
file's name, a header's leading group) travels from where it showed to its
place in the new view. The eye follows the object instead of re-finding it.
Scope: this feature only. Version 0.1.24.

## 1. Goal

When you open a file's diff, the file's name should visibly become the diff's
title. When you open that file's history, the title should visibly slide
over to make room for FILE HISTORY. Today the first happens far from the
pointer with nothing linking the two, and the second is a 230 pt jump of
the header's leading group (see the `file-diff` and `file-diff-history`
shots). The user does nothing new: they open files and diffs and go Back
as they do today, and the shared element carries their eye. No transition
waits on a flight, and input is never blocked.

### What nsh 0.9 offers (checked in `nsh-core-0.9.0`, not assumed)

nsh 0.9 has native shared elements. **Use them; do not build an overlay.**

- `View::shared_element(key)`, `View::shared_bounds(key)` and
  `View::shared_transition(LayoutTransition)` are in
  `src/element/builder.rs` (impl `View`, about line 2950). The core is in
  `src/core/shared.rs`. The key is reactive (`IntoReactive<Option<Arc<str>>>`).
- **Pairing happens within a single commit.** A keyed view *released* (taken out
  of the tree) and a view *keyed in the same commit* (made with the key, or
  given it) are one element. The **entering** view starts at the frame the
  leaving one showed at (`window_frame`, through scroll views and list cells)
  and moves to its own frame as a native layout animation of its frame alone.
  Nothing runs on the Rust side per frame.
- Only the entering view moves. The leaving one is gone at once, except
  with `shared_bounds`, where it fades out moving onto the new bounds while the
  new one fades in.
- A source that does not show pairs with nothing: a spare or scrolled-out
  list cell, or a view never laid out. `window_frame` ignores opacity, so a
  **transparent view still counts as showing**. Section 3.2 relies on this.
- With reduced motion it is placed at once (`pair_shared_elements`:
  `if reduce { continue }`).
- While it moves, the view and each ancestor whose frame does not hold
  the whole path get a `zIndex` of `i32::MAX - 1`. They go back when the
  move settles (`settle_ms`) or when the view is released. A new pair for a
  view that is still moving settles the old move first.
- Views that clip it (`overflow: hidden`, a scroll view) still clip it.
- **What it does not do:**
  - **It does not start from where a moving view is drawn.** The leaving
    frame is the layout (model) frame, so releasing a view mid-flight
    pairs from its *target*, not from where it is drawn.
  - **Transforms and opacity on ancestors still apply.** A pane playing a
    `Motion` (opacity, `TranslateX`), or created under a `glide`'s create
    fade, carries its flying descendant with it.
  - **Text is not scaled.** The frame animates and the text is laid out at
    its final size, so pair only ends set at the same type size.

The task's fallback (an overlay driven by `animated_value` from an
`ElementRef`'s bounds) is **not used**. Native pairing does the work on the
layer, with no per-frame engine cost, and honours reduced motion itself.

### What nsh 0.10 changes (0.1.30; checked in `nsh-core-0.10.0/src/core/shared.rs`)

githago moved to nsh 0.10.0 and the twins stay. What the release did to
shared elements, and what it means here:

- **Unchanged:** a pair is still made within one commit (the source must
  leave in the commit that makes the destination); a flight still starts
  from the layout frame, not from where a moving view is drawn; text is
  still not scaled; there is still no way to key a view for one commit
  only. These are the limits the twins (`controls::flight_twin`,
  `glide_frames`) work around, so the workaround stands.
- **New in 0.10:** pairs are made only within one layout root (#5464); a
  start frame is right inside a zoomed scroll view (#5828); **the commit's
  own layout animation resumes after a pair** (0.9 reset it to none); and a
  **hero pairing** for `animation="shared"` NavStack pages, where the source
  stays on the page below.
- **Why the hero pairing is not used:** it pairs a NavStack page with the
  page below it. githago has no NavStack, and its sources (CHANGED FILES
  rows) are in the side pane, not on a page below the diff. Moving the middle
  column into pages would change its layout and every pane entrance for
  nothing the user sees. There is no matched-geometry or "source stays"
  pairing outside NavStack pages.
- **Effect on the `glide_frames` commits:** the other frames in the same
  commit now glide as the commit asked, where 0.9 cut them off. Start and
  target frames are the same as under 0.9 (checked: `tests/flight.rs`, and
  the `flight-file`, `flight-history` and `flight-slow` shots).

## 2. Every transition in the app, and which ones carry a shared element

Found from the code: every `open_diff`, `open_file`, `switch_file`,
`close_file`, `leave_file`, `DiffMotion::close`, `step_back`,
`select_and_reveal`, palette `Act` and pane `when` in `src/shell/`.
"Source leaves" means the source view is released in the commit that makes
the destination. That is native pairing's own condition.

| # | Transition (where in code) | Source leaves? | Shared element | Verdict |
|---|---|---|---|---|
| T1 | History row selected (click, ↑/↓) → Commit details in the side pane (`select_row`; `side_pane` pane 1) | No, the row stays and gets the selection fill | Subject: row Body 14 → details Title 18 light | **No.** Both ends stay on screen, so it is a second copy rather than one object, and the sizes differ (text is not scaled). It would fire on every ↑/↓. The selection fill is the link. |
| T2 | History row, Space or "Whole diff" → the commit's whole diff (`history.rs` `HistoryWholeDiff` → `open_diff(Commit{path: None})`) | Hidden, not released | None. The row shows subject, author and date; the header shows "All changes" and "Commit f2ec3b7". The SHA column is not shown by default. | **No.** Nothing is common to both ends. Making something up to animate would be decoration. Today's slide (BASE, 16 pt) stays. |
| T3 | Details "View all changes" / commit menu "Compare with working directory" / stash's all → whole diff (`details.rs:579`, `commit_menu.rs:336`, `stash.rs:271`) | No | A button label is not content | **No.** As T2. |
| T4 | Details CHANGED FILES row → that file's diff (`details.rs:424`) | Row stays; history hidden | **File name** | **Yes, one way.** This is Quick Look's idiom: the item opens out of the row you pressed, which stays. The diff arrives in the middle, far from the pointer in the right pane. The flight shows where your file went. Section 3.2 covers how a staying row can be a source. |
| T5 | Changes (WIP) row → unstaged, staged or untracked diff (`changes.rs:333, 401`) | As T4 | File name | **Yes, one way**, as T4. |
| T6 | Stash pane file row → stash file diff (`stash.rs:149`) | As T4 | File name | **Yes, one way**, as T4. |
| T7 | Diff header History or Blame, ⇧⌘H, ⇧⌘B, the [⋯] menu → the file view on the same file (`diff.rs:1057`, `file_menu.rs`, `menu_bar.rs:152`; `open_file` with `from = Some(diff)`) | **Yes**: the diff pane is released (`when(diff && !file_open)`) as the file pane is made | **Header's leading group** (Back, folder, name, origin) | **Yes, both ways.** Today the group jumps right by FILE HISTORY's width (256 pt, drawn 230 pt) while the rest of the header stays: the one jump in an otherwise still swap. This is the purest case: same text, same size, only the place changes. |
| T8 | File view Back, or Escape, → the diff it came from (`file_view.rs` `back`, `step_back` → `close_file`) | Yes, the file pane is released | Leading group | **Yes**, the reverse of T7. |
| T9 | File view Back → history (file view opened from the history, a file menu or Insights, no diff behind it) | Yes | None. History has no header. | **No.** Today's history return (FAST, -8 pt) stays. |
| T10 | Diff Back or Escape → history, after T4–T6 (`DiffMotion::close`) | Yes, the diff pane is released after its exit | File name → its row | **No reverse flight.** The row never left and is still selected. The change on Back is the history returning in the middle, and that is where the eye should go. A flight to the right pane would pull it away. Today's exit (pane out FAST, history in FAST) stays. |
| T11 | Insights Files row → the file view (`insights.rs:604`) | **Yes**, the Insights pane is released | **File name** | **Yes, one way.** The pane leaves, so this is a true shared element, the same as T4 in look. The reverse is T9, so there is none. |
| T12 | Sidebar branch, tag or worktree row → history selects and reveals its commit (`select_and_reveal`) | No, the sidebar stays | Branch name → ref chip on the row | **No.** Both stay. The landing frame moves while the reveal scrolls, so a flight would miss. It would also fire on every ↑/↓ in the sidebar. The selection fill on the revealed row is the link. |
| T13 | ⌘K palette: Commit item → history row; Branch → checkout; Tab → another repository; Search (`palette.rs` `Act::*`) | The palette is released after its exit | Commit subject → row | **No.** The card's exit (scrim fade, 8 pt drop) and the reveal's scroll run at the same time. The landing row moves and the source fades, so the flight would start in a fading card and land on a moving target. Checkout and tab switch are not navigations to a shared object. |
| T14 | Rail tab → another repository (`window()` `dynamic`) | Yes | Repository name → toolbar title | **No.** The rail stays, so there is no single object. The sizes differ (rail Body → toolbar Title 18). Today's cross-fade is right. |
| T15 | Within an open pane: another file in an open diff, another commit in FILE HISTORY, `switch_file`, staged/unstaged toggle (`diff.rs:690`), lens History ⇄ Blame | No, same pane | Name changes in place | **No, by rule R1.** Content swapping inside a pane is browsing, and must stay instant under ↑/↓. |
| T16 | "Open in Changes" (file view → that file's work-tree diff; `open_in_changes`) | Yes, file pane released, diff pane made | Leading group | **Yes**, as T8, because the path is the same. |
| T17 | Insights page open or close, Settings, dialogs, the in-progress banner, the error bar | – | None | **No.** No element is shared. Their own motions stay. |

### Rules every flight obeys

- **R1. Only between views, never within one.** A flight runs only in the
  commit where a pane is made as another is released or hidden. Content
  changing inside a pane that stays never flies.
- **R2. Same object.** Keys carry the object's identity (the path), scoped
  to the repository: `"{repo-id}/open/{path}"` and `"{repo-id}/lead/{path}"`.
  A different file, or another tab's file at the same path, never pairs.
- **R3. Same size.** Both ends are set at the same type size, so the
  frame's move is a pure translation, and at most a width change from
  truncation. Text is never stretched.
- **R4. Never from a mid-flight frame.** A view that is flying cannot be a
  source. If it is released mid-flight, the new view appears at rest:
  one honest snap, never a jump back to a stale start (section 7.2).
- **R5. Reduced motion: none.** nsh skips the move, and the app also skips
  the fades that replace the pane entrance (section 7). Every end state is
  the same as with motion.

### Also found in the code (checked by the implementer, 0.1.24)

The table above was walked again against every call of `open_diff`,
`open_file`, `switch_file`, `close_file`, `leave_file`, `open_in_changes`,
`select_in_history`, `select_and_reveal`, `open_insights` and
`close_insights`. These are the ones it did not name, and none carries a
shared element:

| Where in code | What it does | Verdict |
|---|---|---|
| `history.rs` Space (`HistoryWholeDiff`), `store.rs` `select_stash` | the commit's, or the stash's, whole diff | As T2: no path, no name. |
| `commit_menu.rs` Compare with working directory | `AgainstWorkTree` diff | As T3. |
| `diff.rs` staged / unstaged toggle, `apply_part`'s `Follow::Open` | the same file's other side opens in the pane that stays | As T15: no flight within a pane. |
| `inspect.rs` the file view's effect on the selected FILE HISTORY row (`open_diff` of that commit's file) | the diff behind the file view follows the row | As T15. |
| `details.rs` / `file_view.rs` a blame run's commit (`select_in_history`) | the file view closes, the history selects and reveals the commit | As T9 plus T12: the history has no header, and the landing row scrolls. |
| `palette.rs` `Act::Commit`, `Act::Search` (`leave_file`) | the file view, if open, closes first | As T13. |
| `toolbar.rs`, `dock.rs`, `menu_bar.rs` Insights open and close | the Insights page replaces the history | As T17. |
| `menu_bar.rs` (⇧⌘H, ⇧⌘B) with Insights open | `open_file` closes Insights, the file view opens | As T9: no twin was pressed, so the file view enters as it did. From an Insights Files row it is T11. |
| `details.rs` / `changes.rs` / `stash.rs` a CHANGED FILES row's own menu (File History, Blame), with the row under the pointer or focused | the file view of that file opens over the history | **Flies, as T11** (found in review round 2, `tests/flight.rs`): the row is armed, its twin is released as the file view is made, and the file view's name is keyed `open/{path}`, so the row's own name flies to the file view's header. It is the same object, and the move is the one T11 makes. `specs/SharedFlight.tla` has no action for it (it is `OpenFromInsights` from the history); the model needs that action added. |

### How this was built (0.1.24)

- nsh 0.9's native shared elements are used: `View::shared_element`,
  `shared_transition`, no overlay. The names the code uses are those of the
  crate (`shared_element`, `shared_transition`, `LayoutAnimation`,
  `LayoutTransition`), checked in `nsh-core-0.9.0/src/element/builder.rs` and
  `src/core/shared.rs`.
- `src/shell/flight.rs`: keys, the registry of what rests, `Site`, `Life`
  (keyed as made, unkeyed from the next frame, the leading group keyed again
  once settled), `lead`, `NameFlight`, `twin`, `Entry` (how a pane comes in).
- `src/ui/controls.rs`: `glide_frames`, `flight_twin`, `MakeTwin`; the file
  and Insights rows take an optional twin (`file_row_at`, `path_row`).
- `src/ui/theme.rs`: `motion::flight()`, `motion::flight_ms()`.
- `src/flight_probe.rs` and the scenes `flight-file`, `flight-history`,
  `flight-slow`, `flight-storm`, `flight-scroll` (debug builds only);
  `GITHAGO_FLIGHT=off`, `GITHAGO_FLIGHT_MS`, `GITHAGO_PROBE=flight`.
- `specs/SharedFlight.tla` and its configs; `tests/flight.rs`.

## 3. Layout

**No end state changes.** Every resting screen is pixel-for-pixel today's.
The feature adds motion between them and invisible structure.
Points are at 100 % (drawn at `zoom::BASE` 0.9).

### 3.1 The leading group (T7, T8, T16)

- **What it is.** In both the diff header (`diff.rs` `header`) and the file
  view header (`file_view.rs` `header`), wrap Back, `path_group` (folder +
  name) and the origin Meta in **one** row view:
  `flex_row`, `items_center`, gap as the header's (8, or 4 when folded),
  `flex_shrink(1)`, `min_w(0)`.
- **Squeeze must hold.** `Squeeze`'s watchers (`watch`, `watch_origin`,
  `watch_tail`) must measure exactly what they measure now. The wrapper
  must not change any width at rest. Verify with the `file-diff-deep`
  shots at 900x700 and 1100x800.
- **Keys and direction.** The wrapper is
  `shared_element("{repo}/lead/{path}")` with `shared_transition(motion::flight())`.
  The lead starts at the header's left inset, after the rail and sidebar:
  - in the diff, at the middle pane's leading edge;
  - in the file view, 256 pt further right, after FILE HISTORY and its
    hairline.
  The vertical place is the same (header 40 pt, centred), so T7 moves it
  +256 pt and T8 and T16 move it −256 pt. Nothing moves vertically.
- **Origin.** The origin is included so it never overlaps. On T8 the
  group moves left over where a separate origin would already sit.
- **Content at the two ends.** Folder `…/`, gone or whole, and the origin
  text may differ between the two ends. The entering group lays out its
  own content at once and moves as one box. It is left-aligned, so Back
  and the name ride its leading edge.

### 3.2 The file name (T4, T5, T6, T11)

- **Destination.** The `Type::Heading` name `text` in `path_group`, in the
  diff header (T4–T6) or the file view header (T11), wrapped in a view
  keyed `"{repo}/open/{path}"`.
- **Keyed for one commit only.** That key is set only in the commit that
  makes the header. It is cleared on the next frame (`next_frame`), so it
  can never be a leaving source later (R1, T10).
- **Source: a flight twin, a new `ui` control (section 4).** It is a
  transparent copy of the row's file name, set in **`Type::Heading`** (the
  destination's role), placed over the row's visible name:
  - It is absolutely positioned at the name's leading edge, vertically
    centred in the 28 pt row (line 20 in both roles).
  - Its width is `min(natural Heading width, the name's box)`, truncated
    as the row truncates.
  - Opacity 0, `pointer_events(None)`, `accessibility_elements_hidden(true)`,
    keyed `"{repo}/open/{path}"`.
- **Why a twin.**
  - The row stays on screen, so its own name cannot be released (T4–T6).
  - Measuring it in Heading makes the start frame the destination's own
    size (R3). Body regular is narrower than Heading medium. Without the
    twin, the header name would start in a box a few points too narrow and
    flash an ellipsis.
- **When it exists.** Twins live only while nothing is open over the
  history. Use `when(store.diff is None && file view closed && Insights
  closed …)`, per the pane, so opening a diff releases every visible
  row's twin in the same commit. Only the one whose key matches pairs.
- **Which rows.**
  - Twins go only in file rows of the side pane (details CHANGED FILES,
    changes, stash) and in Insights' Files rows.
  - Never in the history, the sidebar, FILE HISTORY or the palette.
  - Only cells that show carry one (list virtualisation decides).
- **The flight's path.** From the row's name in the right pane (or
  Insights' row) to the header's name in the middle pane, at the header's
  name x and the header's centre line. In the 1440x900 crepe shot that is
  about 760 pt left and 0–850 pt up. nsh lifts the destination's
  ancestors up to the one holding the whole path (the repository's row),
  so it draws above the side pane.
- **Clipping.** No ancestor of the destination may clip it on the way.
  The middle pane and its header must not be `overflow_hidden` while a
  flight runs.

## 4. Components

### Existing, unchanged at rest

- `pane_header`, `icon_button` (Back), `diff::path_group`, `Type::Heading`,
  `Type::Meta` (origin), `file_row_at`, `file_row_bound`, `path_row`.

### New: `ui::controls::flight_twin` (a source for a shared name)

- **Signature (suggested).**
  `flight_twin(key: impl Fn() -> Option<Arc<str>> + 'static, name: impl Fn() -> SharedString + 'static) -> View`.
- **What it draws.** An absolutely placed, transparent `Type::Heading` text
  of `name`, `number_of_lines(1)`, truncated, keyed with `shared_element(key)`.
- **States.** It has no visual states.
  - Rest, hover, pressed, focused and selected: never drawn (opacity 0).
    The row underneath shows its own states exactly as today.
  - Disabled: no twin. Its key is `None`, for example a deleted file in
    Insights.
- **Placement in the row.** `file_row_at` and `path_row` take it beside
  their name `text`: wrap the name in `view().relative()` and add the twin
  as an absolute child at `left(0)`, vertically centred.
- **Call sites.** Add it through an optional parameter on new `*_shared`
  variants, or a builder method, so the existing call sites keep
  compiling unchanged.

### New: a commit that animates frames only

- **Why.** `open_file` from a diff calls `glide(BASE)`
  (`LayoutAnimation::all`). Its create fade would fade the new file pane,
  and with it the flying lead. Its delete fade would leave the old lead
  fading in place: a ghost.
- **What to add.** `ui::controls::glide_frames(ms)`, which is
  `LayoutAnimation { update: Some(EaseInEaseOut, ms), ..default }`, and
  nothing under reduced motion.
- **Where it is used.**
  - The commit of T7 and T16 uses `glide_frames(BASE)`. The side pane still
    glides to its new width, and FILE HISTORY keeps its own `arrive` motion.
  - `close_file` (T8) uses the same if it glides.

### Pane entrances when a flight runs

- **The rule.** No ancestor of a flying element may play opacity or a
  transform while it flies. So in the commit where a flight will run, the
  pane root plays nothing.
- **Instead, for T4, T5, T6 and T11:**
  - The diff body (or the file view's body), the header's tail (segments,
    options, History/Blame, [⋯], file actions) and the lead's other
    children (Back, folder, origin) each fade in.
  - The fade is `motion::fade()` (FAST, opacity only, no travel). The name
    flies (`motion::flight()`).
- **Instead, for T7, T8 and T16:** the pane root plays nothing. The body
  keeps what `file_pane` already chooses: a commit diff is "still", a
  work-tree diff fades in place, and DiffMotion's `Return::Still` and
  `Return::Fade` do the same on Back. The lead flies.
- **"A flight will run" means:**
  - reduced motion is off; and
  - for T4–T6 and T11, a twin with this key is mounted and laid out. Keep
    a `KeyRefs`-style registry of twins, as `shell::KeyRefs` does, and
    check it before `open_diff`'s commit;
  - for T7, T8 and T16, both headers exist (always true there).
- **Otherwise** today's entrance plays exactly as now: the pane in from
  the trailing edge (BASE, 16 pt, fade), or the file pane's `arrive`.

## 5. Tokens

- **Colour: none new.** The flying text keeps its own colour
  (`foreground` for the name, `muted_foreground` for folder and origin)
  and its own fills, which are none. Nothing gains a fill, border, shadow
  or scrim while flying.
- **New motion token** (added in `src/ui/theme.rs`, `motion::flight()`):
  - Value: `LayoutTransition::new(EaseInEaseOut, motion::BASE)`, 240 ms.
  - It has no light or dark variant (motion).
  - Ease in and out is the curve `glide` and the rail's selection slide use,
    so a flight lands in step with the layout gliding beside it (T7: the
    side pane narrowing).
  - BASE, "moving into place", is the existing step for a selection
    sliding.
- **Existing motion used:**
  - `motion::fade()` (FAST 180, EaseOut) for the parts that fade in place
    of a pane's entrance;
  - `motion::BASE` for `glide_frames`.

## 6. States

| State | Behaviour |
|---|---|
| Empty (no changed files, no rows) | No twins, no flight; the pane enters as today. |
| Loading (patch still `Load::Loading`) | The header and its name exist from `store.diff` at once, so the name flies. The body's skeleton or notice fades in under it. Nothing waits for the patch. |
| Loading (file history still reading, T7) | The lead flies. FILE HISTORY shows its skeleton with its own `arrive`. |
| Error (patch failed, history read failed) | As loading: the flight runs, then the notice or error shows in place. A flight never hides an error. |
| Long text (path deeper than the row, truncated name) | The twin truncates as the row does, so the name starts truncated and opens to the header's width on the way. In the header, `…/` or folder gone as `Squeeze` decides; that is the end frame. |
| Many items (crepe's 1,610-file commit, 1,800 tags) | Twins only in cells that show (about 30). A row scrolled out pairs with nothing, and the pane enters as today. Measured in section 9. |
| Narrow window (900x700), zoom 67 %–150 % | Frames are in window points at the zoom, so the flight follows. At 150 % the lead's +256 pt is drawn +346 pt (`zf`). |
| Keyboard focus | Unchanged. Focus goes where it goes today (Back after Space from the history; the row ring stays). Focus rings are drawn by the focused control at its own place, and a flying element is never focused. Twins are not focusable. |
| Reduced motion | No flight and no replacement fades: everything is at its end state in the first frame, as today under reduced motion. |
| Light and dark | Identical motion. Nothing in the flight is appearance-dependent. |

## 7. Motion inventory

### 7.1 Every state change this feature touches

| Change | Tool | Duration / easing | Reduced motion | Why this tool |
|---|---|---|---|---|
| T7, T16: lead group, diff header → file view header | Native shared element (`shared_element`, `shared_transition(flight())`) | 240 ms, ease-in-out, +256 pt horizontal | At once | One object changing place. The layer moves it, with no engine work per frame. |
| T8: lead group, file view header → diff header | Same | 240 ms, ease-in-out, −256 pt | At once | Reverse of T7. Back mirrors the way in. |
| T7, T8, T16: side pane width | `glide_frames(BASE)` (update only) | 240 ms, ease-in-out | At once | Today's glide, without its create and delete fades (they would fade the lead). |
| T7: FILE HISTORY column enters | Existing `arrive` motion on the column | As today | As today | Unchanged. |
| T7, T8: diff body | Existing `file_pane` `quiet` and `still`, or fade-in-place; DiffMotion `rest` and `fade_in` | As today | As today | Same diff: still; a work-tree diff: fades in place. |
| T4, T5, T6, T11: file name, row → header | Native shared element, the source a `flight_twin` | 240 ms, ease-in-out, cross-pane | At once | The Quick Look idiom: the item opens out of the row you pressed. |
| T4–T6, T11, with a flight: diff/file body, header tail, Back, folder, origin | `motion::fade()` on each part (not on the pane root) | 180 ms, ease-out, opacity only | At once | Replaces the pane's slide for this case only. A slide would carry the flying name with it (ancestor transform), and a pane-level fade would hide it. |
| T4–T6, T11, no flight (row scrolled out, from the keyboard with no twin, whole diffs) | Today's `DiffMotion::enter` or `file_pane` `arrive` | 240 ms, ease-out, 16 pt + fade | At once | Unchanged. |
| T10: diff Back → history | Today's `DiffMotion::close` | Pane out 180 ms ease-in, 8 pt; history in 180 ms ease-out, −8 pt | At once | No reverse flight (T10, section 2). |
| T9, T1–T3, T12–T15, T17 | Unchanged | As today | As today | No shared element (section 2). |
| A flight's lift above siblings | nsh's `zIndex` lift, restored at settle | For the flight | None (no flight) | Lets the name cross the side pane. Restored by nsh. |

### 7.2 Interruptions and re-entry

The rules below are checked in TLA+: `specs/SharedFlight.tla`, with
`SharedFlight.cfg` and the "as written" configs described after the list.

- **Input is never blocked.** Flights are layer animations. Every pane is
  live and pressable from the first frame, and twins and flying views take
  no pointer events (twins: `pointer_events(None)`; the flying header
  parts are the real controls, at their animated place).
- **Another transition during a flight**, for example Back during T7, or
  History pressed again:
  - The flying view is released mid-flight. Its key is `None` while it
    flies (R4: set `None` on the frame after it was made, keyed again
    when it settles at `motion::BASE`, i.e. `settle_ms`). So it pairs with
    nothing, and the new view appears at rest in its place: one snap.
  - It never starts a second flight from the stale target frame, which
    would jump forward and then fly back.
  - The next transition after that flies normally, because its source
    is at rest.
- **Back during a T4 flight.** `DiffMotion::close` plays its exit on the
  pane, carrying the flying name with it. Since the header name is
  already un-keyed, nothing pairs on release. That is today's close,
  started earlier.
- **Window resize or zoom step during a flight.** The commit that moves
  the destination sets its frame without animation, and the flight ends
  at the new rest frame in that frame: one snap, no flight to a stale
  target. Verify this on macOS: if the host keeps animating toward the
  old target, the app must stop it by re-setting the frame in that commit
  (`ElementRef` layout command).
- **Tab switch during a flight.** The repository pane is released and
  the flight with it (`shared_released` settles it, and nothing stays
  lifted). Keys carry the repository id, so the next tab never pairs with
  the last.
- **Settings over the repository.** The repository stays mounted
  (hidden), and no release happens. A flight in progress finishes unseen.
- **Rapid repeats** (T7/T8 alternated every 50 ms; ↑/↓ in CHANGED FILES
  with the diff open):
  - Alternating T7/T8: at most one flight per element at a time; every
    interrupted one snaps.
  - ↑/↓ with the diff open: R1 holds, so there are no flights at all.
- **Reduced motion toggled during a flight.** The running flight finishes
  (it is already on the layer). The next transition has none.

**`SharedFlight.tla`.**

- **Model.**
  - Variables: the open view (History, Diff(p), File(p), Insights) per
    repository; the shown repository; each element's state (`Rest`,
    `Flying(from, to)`, `Gone`); key bindings (twins mounted, header name
    keyed, lead keyed); `reduce`.
  - Actions: `OpenFromRow(p)`, `OpenFromInsights(p)`, `OpenFile`,
    `Back`, `Escape`, `OpenInChanges`, `SwitchFile(q)`, `Resize`, `Zoom`,
    `ShowTab(r)`, `Settle`, `NextFrame`, `ToggleReduce`.
- **Invariants:**
  - `OneFlightPerElement`;
  - `StartsAtRest`: a flight's `from` is a rest frame;
  - `NoFlightWithinPane` (R1);
  - `NoFlightAcrossRepos` (R2);
  - `NoFlightUnderReduce`;
  - `NoReverseToRow` (T10);
  - `NothingLiftedAtRest`: no lifts once no element is flying.
- **Liveness:** `<>[] (\A e : state[e] # Flying)` under weak fairness of
  `Settle`.
- **"As written" configs, each of which must fail.** The repository keeps
  these beside each spec (as with `DiffCloseAsWritten.cfg`):
  - the header name left keyed: `NoReverseToRow` fails;
  - keys without the repository id: `NoFlightAcrossRepos` fails;
  - a flying view keyed: `StartsAtRest` fails;
  - twins kept while a diff is open: `NoFlightWithinPane` fails.

## 8. Keyboard and accessibility

- **No new shortcuts.** Every way into T4–T8, T11 and T16 flies the same:
  mouse, ↩, Space, ⇧⌘H, ⇧⌘B, the [⋯] menu, the menu bar and Escape.
- **Tab order unchanged.** Twins are not focusable. The lead wrapper is a
  plain view, not a focus group, so Back and the origin keep their order.
- **Accessible names unchanged.** Twins are
  `accessibility_elements_hidden(true)`. VoiceOver hears today's labels
  ("Back to history", "Back to diff of X", the row's full path). A flight
  posts no announcement, because it is not new information.
- **Reduce Motion** (System Settings ▸ Accessibility ▸ Display) removes
  every flight and every replacement fade (R5).

## 9. Performance (crepe; numbers go in this file's Results section)

Flights cost the engine nothing per frame. The risks lie elsewhere:

- twins add text views to rows;
- while any key exists, `shared_leaving` walks each removed subtree;
- a lift restacks the destination's ancestors (T4: the middle pane);
- `glide_frames` animates the side pane.

Measure them; do not assume.

- **Debug switch** (`#[cfg(debug_assertions)]`): `GITHAGO_FLIGHT=off`
  makes no keys and no twins, for a baseline in the same session.
- **Debug probe** (`#[cfg(debug_assertions)]`, like `rail_probe`):
  `GITHAGO_PROBE=flight` logs one line per event: key, start frame and
  target frame (window points), t₀, settle time, and each ancestor's motion
  opacity and translate at t₀. That line is how intermediate states are
  checked, since `app.press` waits for quiet and the test host's
  screenshot cannot catch a frame mid-flight.
- **Debug scenes** (`scene.rs`, already debug-only):
  - `flight-file`: `commit` (or `GITHAGO_SCENE_COMMIT`'s commit), then
    the first CHANGED FILES row wholly on show given the keyboard's focus,
    which mounts its twin, and once the twin rests that row opened (T4).
    With flights off the row is focused and opened at the same moment.
  - `flight-history`: `file-diff`, then History pressed (T7), then Back
    after 1 s (T8).
  - `flight-storm`: T7 and T8 alternated every 120 ms for 3 s, a window
    resize at 1 s and a zoom step at 2 s. For the TLA+ invariants'
    run-time twin: the probe log must show no `StartsAtRest` breach and
    nothing lifted 300 ms after the last event.
  - `flight-scroll`: `commit`, the first row on show focused at 3 s (one
    twin in the list, as with a user on a row), then from 3.5 s CHANGED
    FILES scrolled a row every 16 ms for 3 s, down and up.
  - `flight-slow`: `flight-history` with `GITHAGO_FLIGHT_MS=60000`, for a
    `SHOT_LEGACY=1` window-server capture mid-flight (the host's in-process
    screenshot draws model values).
- **Numbers.** Run each with `NSH_FPS=hidden`, five runs each, flights on
  and off, and report median and worst:

| What | Target |
|---|---|
| Frame max during the 240 ms after the press (T4 on crepe's newest commit, 1,610 files; T7 on its largest single-file diff) | ≤ 16.7 ms, and ≤ off + 2 ms |
| Frames over 16.7 ms during a flight | 0 at median, ≤ 1 worst |
| Press → first frame (T4, T7) | ≤ off + 2 ms |
| CHANGED FILES scroll on the 1,610-file commit (twins mounted): frame p95 | ≤ off + 1 ms |
| `perf-scroll` and `perf-sidebar` (keys exist while twins show): frame p95 / max | ≤ off + 1 ms / ≤ off + 2 ms |

Note the machine's load average beside each run (perf-pass.md).

## 10. How it serves the five principles

1. **Clean, light, open, fast.**
   - It adds no element and no line. Resting screens are unchanged.
   - Nothing waits: content is there from the first frame, input is never
     blocked, flights are 240 ms on the layer, and the pane slide they
     replace is the same length.
   - Browsing (↑/↓, switching files) stays instant (R1).
2. **Celebrate typography.**
   - The things that travel are type: the file's name in Heading, and the
     header's Back-folder-name-origin line.
   - Same size at both ends (R3), so the type is never stretched. The
     Heading-measured twin keeps even the weight from jumping.
3. **Alive in motion.**
   - Pane changes now say where the object went: the name leaves the row
     for the title, and the title slides over to make room for its
     history.
   - The motion is quick (BASE) and purposeful (only where the same
     object is at both ends).
   - Interruptions snap honestly instead of replaying.
   - Reduced motion removes all of it.
4. **Content, not chrome.**
   - The content itself moves; no frame, card or ghost box is drawn.
   - The rejected cases (section 2) are the ones where motion would have
     been chrome: copies of things that never left, or labels that only
     look alike.
5. **Authentically digital.**
   - Flat text moving in a straight line on one curve.
   - No shadow, scale-up, blur, glow or scrim while flying.
   - Real pixels, its own colour, nothing imitated.

## 11. Delivery notes for the implementer

- Bump to 0.1.24 in `Cargo.toml` and `Cargo.lock`. The commit title starts
  `0.1.24: `.
- `cargo build --release` must pass before the commit. The probe, the
  scenes and the `GITHAGO_FLIGHT*` switches are `#[cfg(debug_assertions)]`,
  including their `use` and `mod` lines. 0.1.22 broke release this way.
- Remove the `#[allow(dead_code)]` on `motion::flight()` once it is used.
- Tests (`nsh-testing`, at `githago::use_scale(1.0)`):
  - each paired view's keys in each state (twins present only with nothing
    open; header name keyed only in its first commit; keys carry the
    repository id);
  - under reduced motion, the end frames equal today's.
- Known flakes, not this feature's: `branches_rename_delete_and_track`,
  `sidebar_virtual`, `index_lock`, `row_focus`.

## 12. Acceptance criteria

Checked on screenshots (`scripts/shot.sh`, crepe, 1440x900, light and dark
unless said), the probe log and the Results table.

**Status after review round 2.** The boxes below stay unticked until each is
shown in the Results. Done in round 2: the probe's "no extra flights" for
T2, T3, T9, T12, T14, T16 and T17 is driven by `tests/flight.rs`, with
positive tests for T4 from the keyboard, T11 and T16; T7 is seen mid-flight
in a dark capture. Open: the T4 mid-flight capture and the light T7 capture
(a covered window shows no move; bringing it to the front takes the
keyboard from the person at the machine), the resize and zoom during a
flight on the macOS host (only the headless end screens are tested), and
T4's performance targets on crepe (measured, but the machine's load swamps
the baseline, so the numbers neither meet nor miss them). The ancestors
criterion is met for the diff pane (values read) and by construction for
the file pane.

- [ ] **Resting screens are unchanged.** `commit`, `wip`, `stash`, `diff`,
      `file-diff`, `file-diff-history`, `file-diff-deep` (900x700 and
      1100x800), `file-diff-history-wip` and `insights`, in both
      appearances, match 0.1.23's pixel for pixel. That means no visible
      twin, no doubled or bolder name in a row, and no shift of the
      header's folder, name or origin.
- [ ] **Diff header to file view, in a `flight-slow` capture**
      (`SHOT_LEGACY=1`, both appearances):
  - [ ] Back, folder, name and origin sit between the diff position and
        the file view position.
  - [ ] They are on the header's centre line, in one piece, and fully
        opaque.
  - [ ] There is no second copy of them, no shadow, no box and no fill.
  - [ ] They are drawn over FILE HISTORY's header and not clipped.
- [ ] **Row to diff (T4), in a mid-flight capture**
      (`flight-file` with `GITHAGO_FLIGHT_MS=60000`, `SHOT_LEGACY=1`):
  - [ ] Exactly one moving file name, in Heading, at full opacity, above
        the side pane and not clipped at the pane's edge.
  - [ ] The row it left still shows its own name, now selected.
  - [ ] The diff body and the header's other parts are fading in place,
        not sliding.
- [ ] **Probe: lead moves.** `flight-history` logs T7 with
      start.x − target.x = −256 × zoom × 0.9 (±0.5 pt) and the same y, and
      T8 with the opposite.
- [ ] **Probe: name moves.** `flight-file` logs T4's start frame at the
      pressed row's name and its target at the header name.
- [ ] **Probe: ancestors at rest.** Every flight logs ancestor opacity 1
      and translate 0 at t₀.
- [ ] **Probe: no extra flights.** No flight is logged for T1–T3, T9, T10,
      T12–T15 or T17, for ↑/↓ through CHANGED FILES with a diff open, or
      for ⌘K → commit.
- [ ] **Reduced motion.** Every flight scene logs zero flights, and its end
      screens equal the reduced-motion end screens of 0.1.23.
- [ ] **Interruptions.** `flight-storm` logs no flight starting from a
      non-rest frame and nothing lifted 300 ms after the last event. The
      final screen equals a clean `file-diff` or `file-diff-history`.
- [ ] **TLA+.** `specs/SharedFlight.tla` passes TLC with `SharedFlight.cfg`.
      Each "as written" config fails on its named invariant. The outputs
      are kept as the repository does for other specs.
- [ ] **Performance.** The Results table (section 9) is filled with crepe
      numbers, five runs each, flights on and off, every target met. Any
      target missed is written down with its cause.
- [ ] **Accessibility.** The VoiceOver order and labels on the diff and file
      view headers are unchanged: an accessibility-tree dump before and
      after shows the same elements, and no twin.
- [ ] **Builds.** `cargo build` and `cargo build --release` pass. Version is
      0.1.24.

## Results

Measured and checked by the implementer, 2026-12-17, on 0.1.24. Machine:
Apple silicon, macOS 27, load average 5 to 14 for the whole session (other
work ran beside it), the app in nsh's macOS test host (the screen was
locked), a dev build with `opt-level = 3` (`CARGO_PROFILE_DEV_OPT_LEVEL=3`:
`nsh test --release` fails to load its proc-macro dylibs on this machine,
"mis-aligned LINKEDIT string pool"). Repository: crepe, 26k commits, the
newest commit has 1,610 files.

### Resting screens (0.1.23 against 0.1.24)

`scripts/shot.sh`, light and dark, 1440x900 (deep also 900x700, 1100x800).
Byte for byte the same: `commit`, `wip`, `diff`, `file-diff` (both),
`file-diff-history`, `file-diff-history-wip`, `file-diff-deep` at both
sizes, and `insights` dark: 17 of 20 shots. The three that differ
(`stash` light and dark, `insights` light) differ from run to run on 0.1.23
itself (two runs of 0.1.23 against each other: 352,107 and 5,890 pixels;
the history graph and a chart are not deterministic), and the part of
`stash` that this feature touches, the side pane, is identical in all runs.
No twin is visible, no name is doubled, and no header part moved.

### Probe (`GITHAGO_PROBE=flight`, `tests/flight.rs`)

| What | Result |
|---|---|
| T7, diff to file view (zoom 100 %) | start.x 389.0, target.x 619.5: +230.5 pt = 256 x 0.9 (+-0.5), same y |
| T8, Back | -230.5 pt, same y |
| T7 at zoom 150 % / 67 % | +345.5 / +154.5 pt (256 x zoom x 0.9 = 345.6 / 154.4) |
| T4, row to header (1,610-file commit, measured with a twin in every row; since then that commit has no twin and slides in) | start [1147.5, 71.5] (the pressed row's name, in the side pane), target [432.0, 55.5] (the header's name) |
| T11, Insights row to file view | name flies from the Files row to the header |
| Every move's ancestors at its first frame | Diff pane (T4 to T6, T7, T8's leading groups made in it): `opacity=1.00 translate=0.0 (read)`, read after the first frame from the pane's own `Motion` values (`MotionChannel::Opacity` and `TranslateX`, `flight::read`), not from the entry. File pane: `(by construction)`: its entrance is a motion that plays, with no value to read, so what is logged is what the entry makes it. No other container of the middle column carries a motion. Not checked: that nsh paired the views the way the app's registry says (the start frame is the app's own record of the twin's rest frame, not the pairing's; `nsh test --trace` MountItems not read). |
| Browsing starts no move | Driven by `tests/flight.rs` (review round 2 added the rest): T1 (up/down through the history, a twin on show), Insights open and close (T17, a twin on show), Settings open and close (T17), T13 (the palette to a commit), T15 (up/down with a diff open, another file in the open diff), T10 (Escape to the history), T2 (Space on the history's row), T3 (View all changes), T9 (Back from a file view opened from a row's menu, and from Insights), T12 (a sidebar branch's row), T14 (tab switches with a twin on show and the same file in the other tab): no move. **What the probe sees:** a move is logged when a view is made keyed while another view with its key rests in the app's registry, so a header name or leading group pairing with a twin or a header shows. **What it cannot see:** a twin made as another twin leaves (the details made again for the next commit, Insights opening over the side pane): a twin is keyed a frame after it is made, so it carries no key in that commit and there is nothing to log; that it pairs with nothing is held by `SharedFlightTwins.tla` (`NoFlightIntoTwin`), not the probe. Nor does the probe read nsh's own pairing. |
| Positive flights driven by a test | T4 from the pointer, T4 from the keyboard's focus (↩ in the history gives the row the focus, ↩ again opens it: one `name` move, and the pointer passing over the focused row and leaving keeps its twin), T7, T8, T11 (an Insights Files row under the pointer: one `name` move into the file view), T16 (Open in Changes: one `lead` move, −256 pt, same y). A row's own menu (File History) with the row armed flies the row's name as T11 (section 2, "Also found"). |
| Reduced motion | no key made, no move, end screens by label as with motion (`tests/flight.rs`) |
| `flight-storm` (History and Back every 120 ms for 3 s, a zoom step at 2 s; the scene does not resize) | one move, the first, from a lead at rest; every later History or Back found its source flying and snapped; `storm idle: raised=0` 700 ms after the last event |
| A resize while the name is on its way (`tests/flight.rs`, `set_viewport` twice right after the press, headless) | the diff is the end screen, Escape and a second press work, at most one move a press, and the second press is asserted to make one `name` move before its target is checked to end inside the window. This is the headless engine: it does not show whether the macOS host keeps animating toward a stale target, which is **open** |

### TLA+ (`specs/SharedFlight.tla`, everystate 0.4.6)

- `SharedFlight.cfg` (the code): passes, 639,444 states generated, 136,472
  distinct, depth 28, all eight invariants and `Quiesces`.
- `SharedFlightNameKeyedAsWritten.cfg`: exit 12, `NoReverseToRow`.
- `SharedFlightNoRepoAsWritten.cfg`: exit 12, `NoFlightAcrossRepos`.
- `SharedFlightFlyingKeyedAsWritten.cfg`: exit 12, `StartsAtRest`.
- `SharedFlightTwinsKeptAsWritten.cfg`: exit 12, `NoFlightWithinPane`.
- `SharedFlightTwins.tla` (a twin is a pairing destination as well as a source): `SharedFlightTwins.cfg` (a twin keyed in the commit it is made in, the code before this fix) exits 12, `NoFlightIntoTwin` (8 distinct states). `SharedFlightTwinsKeyLate.cfg` (a twin keyed a frame after it is made or re-keyed: the code) exits 0, 52 distinct states.
- `SharedFlightFirstFrame.cfg`: exit 12, `StartsAtRest`: **open finding.** A view
  is keyed in the commit that makes it, and unkeyed on the next frame. If
  input releases it in that one frame it pairs from its target. The model
  assumes input arrives after the frame (`FrameFirst`); nsh offers no way to
  key a view for the pairing commit only.

`scripts/specs.sh SharedFlight`: all 6 runs exit as their comments say.

### Accessibility

`Screen::accessibility(None)` dumped for the history, the commit pane, the
diff, the file view and the diff again, on 0.1.23 and 0.1.24 over the same
fixture: identical after replacing the commit ids (987, 850, 1210, 1134 and
1210 lines). No node has a twin's name or a `/open/` key.

### Performance (section 9)

Five runs each, flights on and off, alternated pair by pair. "Tick" is nsh's
per-second main-thread frame cost (`nsh::fps`), the second after the press;
the host's frames come every 26 ms even with nothing to do, so the
frame-interval counts ("frames over 16.7 ms") cannot be read here and are
not claimed. The first frame is the app's own clock from the press to the next frame.

| What | Flights on, median (worst) | Off, median (worst) | Target | Met |
|---|---|---|---|---|
| T7 + T8 (`flight-history`), tick max in the second | 8.3 (12.9) ms | 8.4 (13.3) ms | <= 16.7 and <= off + 2 | yes |
| T7 + T8, press to first frame | 121.4 (133.7) ms | 122.0 (128.5) ms | <= off + 2 | yes |
| T4 (`flight-file`, crepe's newest commit), tick max in the second, per-row twins (the first build) | 75.5 (79.1) ms | 10.7 (11.7) ms | <= 16.7 and <= off + 2 | no: the cut-off below; round 2's numbers are in the table above |
| T4, press to first frame, per-row twins (the first build) | 210.8 (212.4) ms | 131.9 (134.6) ms | <= off + 2 | no: as above |
| T4, worst frame gap in 400 ms | 66.1 (75.3) ms | 26.2 (29.8) ms | | |
| CHANGED FILES scroll (`flight-scroll`, round 1: a twin in every cell, the first build; since round 2 the scene focuses one row and scrolls with that one twin, not re-measured), tick p95 | 9.75 ms | 8.56 ms | <= off + 1 | +1.2: see below |
| `perf-scroll`, tick p95 / max | 10.61 / 14.4 ms | 9.37 / 11.7 ms | <= off + 1 / + 2 | +1.2 / +2.7: see below |
| `perf-sidebar`, tick p95 / max | 8.83 / 9.1 ms | 8.48 / 8.5 ms | <= off + 1 / + 2 | yes |

**T4 again, review round 2 (2026-12-17, the scene fixed).** `flight-file`
now gives the first CHANGED FILES row wholly on show the keyboard's focus,
which mounts its twin, and opens it once the twin rests (round 1's scene
waited for a twin that, with twins mounted only under the pointer or the
focus, never came: that, not the locked screen, is why it never pressed).
Five pairs each, on then off, `nsh test --target macos` host (the window
delivers frames: the screen is unlocked), `NSH_FPS=hidden`,
`GITHAGO_PROBE=flight`, `GITHAGO_SCENE=flight-file`, crepe, a dev build at
`CARGO_PROFILE_DEV_OPT_LEVEL=3` in its own target dir; `GITHAGO_SCENE_COMMIT`
picks the commit. Tick max: the largest per-second `tick` max from the
press to the second after the probe's 400 ms frame window. First frame:
the probe's press to the next frame. Every flights-on run logged one
`name` move, every off run none.

| Commit | Flights on, median (worst) | Off, median (worst) | Load (1 min) |
|---|---|---|---|
| HEAD `1d47702d34`, 7 files: tick max | 34.4 (84.5) ms | 46.6 (149.6) ms | 11.6 to 43.5 |
| HEAD, press to first frame | 134.3 (159.7) ms | 126.5 (407.1) ms | |
| `fc5ec4ba9b`, 179 files (flies: not `crowded`): tick max | 58.6 (184.8) ms | 106.8 (113.7) ms | 28.7 to 43.6 |
| `fc5ec4ba9b`, press to first frame | 184.0 (424.6) ms | 120.6 (253.1) ms | |
| One pair each, 20 / 40 / 78 / 120 files: first frame on / off | 93 / 95 / 110 / 115 ms | 92 / 101 / 152 / 126 ms | 12 to 16 |

**These numbers cannot decide the targets.** The machine ran other work
throughout (other sessions' Rust builds, a browser test run; the load
average was 12 to 44 during the pairs and 100 to 220 earlier in the
session), and the baseline itself swings more than any effect being looked
for: with flights off, tick max ran from 19 to 150 ms and press to first
frame from 103 to 407 ms between runs of the same commit, and on the
179-file commit the off median is the worse one. Neither side meets 16.7 ms
under this load, so "≤ 16.7 ms" and "≤ off + 2 ms" are **not shown met and
not shown missed**. What the runs do show: the scene reaches its press with
flights on and off, one name move each time, and no run of either kind
stands apart. The cut-off (`flight::crowded`, more than 200 files) is
**not changed**: one early pair on the 179-file commit read 101 ms on
against 18.6 ms off, the five pairs after it did not repeat that, and
changing the cut-off on noise would be a guess. The measurement is set up
to be run again on a quiet machine:
`GITHAGO_SCENE=flight-file GITHAGO_SCENE_COMMIT=<sha> GITHAGO_FLIGHT=on|off
NSH_FPS=hidden GITHAGO_PROBE=flight GITHAGO_REPO=<crepe>` with a
`.nsh/*.test.tsx` that opens the app, sets the viewport and waits about
30 s. If a flights-on tick then stands above off + 2 ms, the cut-off should
follow the cost (round 1's trace put it in nsh's lift of the header's
ancestors, a native restack, on the main thread).

Load average per pair (on / off): `flight-history` 7.5 / 7.9, `flight-file`
5.5 / 5.6, `flight-scroll` 7.3 / 8.2, `perf-scroll` 6.9 / 9.0, `perf-sidebar`
7.8 / 7.4. Runs were made in the order on, off, pair by pair; the first few
pairs of `flight-history`, `flight-scroll`, `perf-scroll` and `perf-sidebar`
ran before the `flight-file` scene was changed (it waited a fixed 1.5 s for
a row; it now scrolls to CHANGED FILES and waits for a row's twin), which
touches none of them.

**Misses, and why.**

- **T4 on a 1,610-file commit costs 79 ms more at the press.** The engine's
  commit is the same with and without the flight (60.5 ms against 61.3 ms
  with the name unkeyed, `nsh test --trace`); the 15 extra mount items (one
  more native re-insert of a view among its siblings, the lift, and the
  frame animation) cost the *main thread* the difference (drain 142 ms
  against 61 ms). It is nsh's lift of the destination's ancestors above the
  side pane: unkeying only the name, with the twins and the fades still
  there, brings it back to 125 ms. It is not the app's twins (they are
  mounted either way) and not the fades (tried: `nofade`, same 207 ms).
  The same flight on githago's own small commit takes 121 to 125 ms to the
  first frame, as crepe's baseline does, so the cost grows with what the
  commit's panes hold. T7 and T8 lift a smaller subtree and cost nothing.
  **Fixed by not flying there** (review round 1): a list longer than
  `FILES_SHOWN` (200 rows, `flight::crowded`) mounts no twin, so on crepe's
  1,610-file commit no key is set, nothing pairs, nsh lifts nothing, and
  the diff slides in as with flights off (`Entry::Slide`). A commit of up to
  200 files still flies, and what it costs there was not measured (githago's
  own small commit: 121 to 125 ms to the first frame, as the baseline).
  **The T4 row on crepe was not re-measured in round 1:** the stated reason
  then (a locked screen, the host stopping its frames) was wrong. The scene
  waited for a row's twin, and twins mount only under the pointer or the
  keyboard's focus, which the scene gave neither: it could never press.
  Round 2 fixed the scene and measured a 7-file and a 179-file commit
  (above), on a machine too loaded for the numbers to decide the targets.
  The 1,610-file commit is no longer crepe's newest and was not run; it
  mounts no twin (`crowded`), so it has no key to pair.
- **Twins are now one per list, not one per cell** (review round 1): a twin
  is mounted only in the row under the pointer or holding the keyboard's
  focus, two signals of their own since review round 2 (`file_row_at`'s
  `hovered`, `flight::arming`'s `focused`; the twin shows while either is
  on, so the pointer leaving a focused row keeps its twin). Insights' Files
  rows are armed the same way (`path_row`, round 2). It is keyed a frame after
  it is made or re-keyed, so it is a source and never a destination
  (`SharedFlightTwins`). A press with neither (a script, a menu) has no twin
  and the diff slides in. The per-cell cost of a twin (a wrapper, an
  absolute view, a Heading text, a `computed`, an effect) is gone; a cell
  keeps a signal, two pointer handlers and a `when`. The mount-item and
  view-create counts of a scroll (6805 vs 5056 and 1045 vs 760 in the
  review) were not re-measured.
- **Scroll and `perf-scroll` p95 are 1.2 ms over, the `perf-scroll` max
  2.7 ms.** `perf-scroll` has nothing keyed (no commit selected, no twin) and
  shows the same +1.2 ms with the lower load on the flights-on side, so this
  is the measurement's noise floor (machine load, run order), not twins. The twins' own cost in `flight-scroll` is
  inside that floor.
- Frames over 16.7 ms during a move: not measured (above).

### Captures

Review round 2, 2026-12-17, on an unlocked session, debug build,
`GITHAGO_FLIGHT_MS=60000`, crepe, window-server captures
(`screencapture -l`) of the window, taken at set times after the probe
logged the event (files under `target/shots-flight/`, not kept in the
repository).

- **T7, `flight-slow`, dark (`slow-dark-1.png`, `slow-dark-14.png`, 1 s and
  15 s after History): seen mid-flight.** Back, folder, name and origin
  are one piece on the header's centre line, near their start at 1 s and a
  little further right at 15 s (ease in and out over 60 s), fully opaque,
  one copy, no shadow, box or fill. They are drawn **over** FILE HISTORY's
  header (its label shows under them, the group on top) and are not
  clipped. The probe logged the move: +230.5 pt, the same y.
- **T7, `flight-slow`, light, and T4, `flight-file`, light and dark: no move
  seen.** In each the moving view is already at its target in the first
  capture (0.5 s, 1 s, 1.5 s after the event) and stays there, although the
  probe logged the move (T4: −818 pt, −367 pt; T7: +230.5 pt). Those windows
  were behind other windows, not the frontmost; the dark T7 window was the
  key window when captured. nsh's macOS host ticks a frame's move on the
  window's display link, which AppKit fires only while some of the window
  shows (`nsh-platform-macos` `window.rs`, `Sight::seen`), so a capture of
  a covered window does not show a move. Why those windows showed the end
  frame rather than the start was not traced further. A
  mid-flight T4 capture needs the window brought to the front, which takes
  the keyboard from the person at the machine; it was not taken. **T4 on
  screen stays open:** one moving name, in Heading, above the side pane,
  not clipped, is not verified by a capture.
- **Found on the way:** `flight-slow` could never fly with
  `GITHAGO_FLIGHT_MS=60000`: the diff's leading group is a source only once
  it has settled (`flight::life`, the flight's length and a moment), and
  History came 1.5 s after the diff opened. The scene now waits that long
  (about 62 s). And `scripts/window-id.swift` picks the largest githago
  window, which on this machine is a window that is not on screen (1440x932,
  blank); `SHOT_LEGACY=1 scripts/shot.sh` therefore captured a blank window.
  The captures above took the window that is on screen
  (`kCGWindowIsOnscreen`). The script is not changed here.
- Not verified on screen: whether the macOS host keeps animating toward a
  stale target when the window is resized or zoomed mid-flight (the design
  asks to verify it; the app does nothing for it).


## Cut-off, as shipped (0.1.27)

`flight::crowded` cuts at `CROWDED = 100` files, not at `FILES_SHOWN`
(200): crepe's 179-file commit `fc5ec4ba9b` read press to first frame at
a median 184 ms with flights on against 121 ms off. The machine was at a
load average of 12 to 44 and the off baseline swung widely, so this is
provisional, and both the cut and T4's targets want re-measuring on a
quiet machine (5 pairs, `GITHAGO_SCENE=flight-file`,
`GITHAGO_SCENE_COMMIT`, flights on and off).
