# UI zoom: ⌘-, ⌘= / ⌘+, ⌘0

The user asked for this in Korean: "cmd+- 로 ui 배율 수정" ("change the UI scale
with cmd+-"). Every behaviour this brief does not mention stays as it is.

The nsh skills folder (`_vendor/nsh/skills`) is not on this machine. This brief
uses the nsh 0.6.1 crate source (`~/.cargo/registry/src/*/nsh-*-0.6.1/`) and
githago's own code as the reference. Screenshots of the app as it is now
(`scripts/shot.sh ~/git/cookieplace/crepe … history|diff|settings light|dark`)
were taken before writing.

---

## 1. Goal

One window-wide zoom makes all of githago larger or smaller in steps, and
everything scales together: the history, its graph, the diff, the sidebar, the
panes, the dock and the dialogs. The user can read a big repository on a far
display, or fit more history on a laptop, without changing the system's display
settings.

What the user does:

- Presses **⌘=** (or **⌘+**, which is ⇧⌘=) to zoom in one step and **⌘-** to
  zoom out one step. The steps are **80, 90, 100, 110, 125 and 150 %**. **⌘0**
  goes back to 100 %.
- Or picks View ▸ Zoom In, Zoom Out or Actual Size.
- Or picks a step in **Settings ▸ Appearance ▸ Zoom**, a row of six segments.
- After each step, a small pill shows the new percentage ("125%") just under
  the toolbar, then fades.
- The zoom is kept in `settings.json`, so the next launch opens at the same
  zoom. Changing the zoom never reloads the repository. The history, the
  selection, the open diff, the scroll position and any text being typed all
  stay as they were.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | No new chrome. The zoom has three menu items, one Settings row and a pill that leaves by itself. A step lands in the next frame: there is no relayout animation, no reload and no "Loading". At every step the space keeps its proportions, so 150 % is as open as 100 %, and 67 % is denser without getting cramped (the paddings shrink with the text). |
| **Celebrate typography** | The type ramp (12 / 14 / 18 / 24) is scaled, not swapped. Every role keeps its size relative to the others and keeps its weight, so the hierarchy reads the same at 67 % and at 150 %. Text is laid out again at its real size, never stretched as a bitmap, so it is as sharp at 110 % as at 100 %. The pill's percentage is a Title numeral (18 light, tabular): type is the whole indicator. |
| **Alive in motion** | The pill enters (fade and a small scale) and leaves (fade). Repeated presses update its number in place. The zoom itself does not tween, deliberately: a tween would relayout the whole window on every frame (section 7). Under reduced motion the pill appears and goes without motion. |
| **Content, not chrome** | The history, the diff and the changes are what grow, so the content stays in charge. The pill floats over the content, is not interactive, and goes after 1.2 s. The only permanent new control is in Settings, not in the toolbar. |
| **Authentically digital** | Flat. The pill uses the dock's flat inverted surface and its 1 pt hairline, with no shadow and no blur. Hairline dividers stay 1 pt at every zoom. Strokes and edges snap to the half point, so they stay on the pixel grid of a 2× display and never smear across two pixels. |

---

## 2. Layout

Points throughout. A size written "×z" is its 100 % value times the zoom.
Window 1440 × 900.

### 2.1 What scales

Everything githago draws from its own tokens and literals:

- **Type:** every `typography::Type` role (size, line height, letter spacing).
- **Sizes in `ui/theme.rs`:** `ROW_H`, `RAIL_W`, `RAIL_COLLAPSED_W`,
  `SIDEBAR_W`, `TOOLBAR_H`, `RECENTS_*`, `PALETTE_*`, the whole `size`,
  `dock`, `graph` and `row_fit` modules, and the radii (`radius::sm/md/lg`).
- **Every literal length in `src/shell` and `src/ui`:** `px(…)`, the spacing
  presets (`px_3`, `gap_2`, `mt_6`, …), glyph sizes passed to `icon()`, and
  avatar sizes.
- **The graph canvas:** pitch, inset, node, lines, the HEAD ring and stash
  marks, through `graph::geometry` × z. Strokes go through `zoom::scaled`
  (half-point snap).
- **The diff:** `DiffView`'s `font_size` (default 13) and `line_height`
  (default 20) props, ×z. Both are reactive props in nsh-base
  (`diff/mod.rs`), and the hunk header (`size::DIFF_LINE`) follows them.
- **Panes and dividers:** the side pane's width and the history's column
  widths, which are stored at 100 % (section 2.4).
- **Overlays githago builds itself:** the ⌘K palette, the prompt dialogs, the
  clone dialog, the recents card, hints made by `controls::hint*`, and the dock.

### 2.2 What does not scale (system chrome)

- The macOS menu bar, native context menus (`popup_menu_at`), and alert dialogs
  (`nsh_base::alert_dialog` is the platform alert). These follow the system,
  like in every Mac app.
- The window's traffic lights and their width (`TRAFFIC_LIGHTS_W`,
  `title_bar().left`).
- **Hairlines:** pane dividers, `border_b_1` under the toolbar, and the dock's
  1 pt edge stay **1 pt** at every zoom (principle 5: real pixels).

### 2.3 The toolbar band and the title bar

The toolbar band is `round(52 × z)` tall: 35 at 67 %, 42 at 80 %, 52 at 100 %, 65 at 125 %,
78 at 150 %. `toolbar::hide_title_bar` runs once at launch, at the zoom read
then, with `TitleBarOptions::height` set to the same value; on a step it runs
again on the next frame (after the layout, never mid-launch) and only when the
height changed, so the traffic lights stay in one row, centred in the band. It also sets
`controls_offset` (x 8, y `(height - 14) / 2`), so nsh places the three buttons at
an explicit spot and writes them after the system's layout; with `height` alone nsh
centred them itself and the green one was left off the row in 2 of 8 launches at
150 % (0 of 8 with the offset). The rail's top padding
(`title_bar().top.max(TOOLBAR_H)`) and Settings' close band follow the same
value.

### 2.4 Stored widths

`side_pane_width` and `history_columns` stay in **100 % points** in
`settings.json`. They are shown at stored × z. A divider drag stores
dragged / z. Clamps (`side_pane::MIN/MAX/HISTORY_MIN`, `history_cols::*`) are
applied in 100 % units. So 360 shows as 450 at 125 %, and going back to 100 %
returns exactly to 360.

`row_fit` keeps its 100 % constants and its tests. It is called with
`w / z` (and refs and graph widths / z), and its outputs are multiplied by z.
At 150 % on a 1440 window the history is narrower, so the columns give way in
the order they already do (date, refs, id, author, then the graph caps). The
summary keeps `SUMMARY_MIN × z`.

### 2.5 The zoom pill

- **Where:** over everything, `absolute`, horizontally centred in the **content
  area** (the window right of the rail). Its top edge is
  `INDICATOR_TOP × z` (16) below the toolbar band's bottom. It stays clear of
  the window's controls, the toolbar's search and the dock.
- **Size:** `INDICATOR_H × z` tall (32), `INDICATOR_PX × z` (14) side padding,
  fully round (`rounded_full`). Width hugs the text.
- **Content:** the percentage, `zoom::label` ("125%"), in **Type::Title** (18
  light) with tabular numerals, so the pill does not change width as the digits
  change (except between 2 and 3 digits).
- **It is drawn at the new zoom.** It is part of the window, and its size shows
  the step the user just took.

### 2.6 Settings ▸ Appearance ▸ Zoom

A new `setting("Zoom", Some(…), choice)` row. It goes **after Appearance and
Accent, before Author column**: the two window-wide looks first, then the
history's.

- Label: **Zoom** (Heading). Description (Meta): "Makes everything in the
  window larger or smaller. ⌘+ and ⌘− step through these; ⌘0 is 100%."
- Control: `controls::choice("Zoom", …)` with eight text segments and no glyphs:
  `67%`, `75%`, `80%`, `90%`, `100%`, `110%`, `125%`, `150%`. Selected:
  `zoom::index(settings.zoom)`.
- The row sits at the same left edge and spacing as the other settings
  (`settings_page` gap). At 150 % the eight segments are about 530 pt wide, which
  fits inside the 560 × 1.5 column.

---

## 3. Components

### 3.1 Existing controls, unchanged in look

- `controls::choice` for Settings' Zoom row. There is one behaviour rule, in
  section 7: the sliding fill glides only when the **selection** changes at
  the **same zoom**. When the zoom changes, the segments' frames change too,
  and the fill is set to its new frame without a glide. Picking 125 % in this
  row changes both, so the fill lands without a glide and the pill announces
  the step.
- `controls::setting`, `settings_page`, `Type::Meta` / `Heading` as on every
  Settings page.
- Menu items through `commands::Item::Action`, the same as every View item.

### 3.2 New: `controls::zoom_pill(label: impl Fn() -> SharedString)`

The transient percentage. It is not interactive: `pointer_events(None)`, never
focused, and hidden from the accessibility tree. The step is announced instead
(section 6).

| State | Look |
|---|---|
| rest (shown) | `dock_bg` fill, `dock_border` 1 pt hairline, `dock_fg` text, Title 18 light, tabular, `rounded_full`, height 32 × z, padding 14 × z |
| hover / pressed / focused / disabled / selected | not applicable: the pill takes no pointer and no focus, so it has no such states. A pointer over it reaches the content under it. |
| entering | opacity 0 → 1, scale `motion::ENTER` (0.97) → 1 |
| updating (another step while shown) | the text changes in place, and the hold timer restarts. It does not enter again. |
| leaving | opacity 1 → 0 after `zoom::INDICATOR_HOLD` (1200 ms) since the last step |

It is mounted once at the window root (beside `palette_layer`), shown by a
`Signal<u64>` (the step count) that the zoom command bumps. It is not shown at
launch, nor when `settings.json` is read.

### 3.3 Menu items (View)

After **Collapse / Expand Repositories**, in a group of their own (separators
around it), in the macOS order:

| Item | Shortcut | Enabled |
|---|---|---|
| Actual Size | ⌘0 (`mod+0`) | zoom ≠ 100 % |
| Zoom In | ⌘= (`mod+=`) | zoom < 150 % |
| Zoom Out | ⌘- (`mod+-`) | zoom > 67 % |

The items do not depend on `browsing`. They work with no repository open, over
Settings, and with a dialog up: the zoom is the window's, not the repository's.
`MenuState` gains `zoom: f32`.

**⌘+ as well as ⌘=:** a menu item has one key equivalent, and nsh sends
`mod+=` to AppKit as "=" + ⌘ (`chrome.rs`, `key_equivalent`). ⇧⌘= arrives as
"+", which that item does not match. So `menu_bar()` also binds
`on_key_with("mod+shift+=", When::Always)` to Zoom In, on the desktop path as
well as the headless path. The `when` is `When::Always` because ⌘-, ⌘= and ⌘0
are not editing keys in an `NSTextField` or `NSTextView`, so typing in the
commit message or a filter does not swallow them (as in Safari and Xcode).
`not_editing` stays `false` for all three items.

### 3.4 Commands

`Command::ZoomIn`, `ZoomOut` and `ActualSize` in `commands.rs`. `run` does
`prefs.update(|s| s.zoom = zoom::bigger(s.zoom).unwrap_or(s.zoom))` (and the
same for the others), then bumps the pill. A press at a limit (⌘= at 150 %)
changes nothing and shows the pill with the unchanged percentage, so the user
sees why nothing grew. The menu item is disabled there, and the key still
reaches the extra binding.

---

## 4. Tokens

**No new colours.** The pill reuses the dock's inverted surface, which is
already in `theme.json` for light and dark: `dock-bg`, `dock-fg` and
`dock-border` (`t::dock_bg()`, `t::dock_fg()`, `t::dock_border()`). The pill and
the dock read as one family of floating, transient surfaces. Settings' row uses
`choice`'s existing tokens (`secondary` fill, `foreground`,
`muted_foreground`, `ring`).

**New size tokens (added in this change, `src/ui/theme.rs`, `pub mod zoom`):**

| Token | Value | Use |
|---|---|---|
| `zoom::STEPS` | `[0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5]` | the steps, the Settings segments |
| `zoom::DEFAULT` | `1.0` | ⌘0, a missing or broken value |
| `zoom::INDICATOR_HOLD` | 1200 ms | the pill's stay after the last step |
| `zoom::INDICATOR_H` / `INDICATOR_PX` / `INDICATOR_TOP` | 32 / 14 / 16 pt (×z) | the pill |
| `zoom::snap(z)`, `bigger(z)`, `smaller(z)`, `index(z)`, `label(z)` | functions | step logic, `"125%"` |
| `zoom::scaled(pt, z)` | `round(pt·z·2)/2` | strokes and edges on the half point |

These have a unit test (`zoom_steps_between_80_and_150_and_snaps_strays`).

**The zoom itself (implementer):**

- `Settings::zoom: f32`, serde default `1.0`, snapped with `zoom::snap` on
  read. Older builds ignore the field, and newer builds read an old file as
  100 %.
- `ui::theme::z() -> f32`: the current zoom, **tracked**, from a single
  `computed` over `prefs.get(|s| s.zoom)` provided at the root.
- Each size token becomes a function at its use, and the 100 % constant stays
  (tests and `row_fit` keep using it): for example `t::row_h()` is
  `zoom::scaled(ROW_H, z())`.
- `Type::apply` replaces the presets with
  `text_size(move || px(size·z()))`, `line_height(move || px(line·z()))` and
  `letter_spacing(move || px(0.6·z()))` for Eyebrow. Sizes are 12 / 14 / 18 /
  24 and lines 16 / 20 / 28 / 32, as the doc comments list them. Weights are
  unchanged.
- Radii: `radius::sm/md/lg` × z.

A `theme.json` change is not needed: its only sizes are the three radii, read
through `radius::*`.

---

## 5. States

| State | What shows |
|---|---|
| **No repository open** (empty window) | Hero, Body, both buttons and ⌘O scale. The menu items are enabled. The pill centres in the content area. |
| **Loading / first read** (skeletons) | Skeleton bars and their rows scale. A zoom step during a load does not restart the load, does not re-run `REVEAL_DELAY` and does not replay the history's entrance (`entrance.rs` reads `ROW_H` × z for its rows in view). |
| **Error bar** | Scales. Its 36 pt minimum is ×z, and up to four lines still wrap within it. |
| **Settings shown** | The page scales, including its 200 pt page list (×z) and 560 pt column (×z). The pill shows over Settings too. |
| **Dialog / palette / clone dialog open** | They scale in place and stay open, with the text typed kept. Their cards keep `max(…)` against the window (palette: window − 48). |
| **Long text** | Every truncation (`number_of_lines`, ellipsis in rows, ref chips' `CHIP_NAME_MIN`) works on the scaled sizes, so a long branch name ellipsizes earlier at 150 %. It never overlaps its neighbour. |
| **Many items** (crepe: 303 local, 824 remote, 1743 tags, thousands of commits) | The virtual lists keep virtualising. `virtual_list(…).estimated_item_size(…)` takes `IntoReactive<Points>` (nsh-core `element/virtual_list.rs`), so it is given `t::row_h()`. Only rows in view are rebuilt or restyled. Rows per screen go down at 150 % (about 2/3) and up at 67 %. |
| **Narrow window at 150 %** | `row_fit` gives way (section 2.4). The side pane clamps at `side_pane::MIN × z`. The rail can still fold (⌃⌘S) to win back space. Nothing overlaps. |
| **Scroll position** | Each scroller keeps its content: on a step, the offset (read at the step) is multiplied by `z_new / z_old` and applied on the next frame (the history scrolls to its top visible row; the diff, the sidebar's sections and Changes via `keep_place_on_zoom` / the diff view's offset), so the commit at the top stays at the top. This applies to the history, the diff, the sidebar and changes. Selection and focus are kept: no view is remade. |
| **Keyboard focus** | Stays on the element that had it. Focus rings scale (`zoom::scaled(2, z)`). |
| **At a limit** | Menu item dimmed. The key shows the pill with the unchanged value. |
| **Broken setting** (`"zoom": "big"`, `7`) | Read as `snap`'s nearest step, or 100 % when it is not a number. The existing settings-file note covers a file that does not parse at all. |

---

## 6. Keyboard and accessibility

- **Shortcuts:** ⌘= and ⌘+ zoom in, ⌘- zooms out, ⌘0 goes to actual size. They
  act everywhere in the window, text fields included (section 3.3). No existing
  shortcut uses these keys (`git grep` of `src/`: none).
- **⌘0 does not collide with tabs:** the tabs are ⌘1 to ⌘9 (`TAB_KEYS`).
- **Tab order:** unchanged. The pill is never focusable. In Settings ▸
  Appearance the order is Appearance → Accent → **Zoom** → Author column →
  Stashes in history. Inside Zoom, ← and → move between segments, as in every
  `choice`.
- **Accessible names:** the Settings group is "Zoom" (the `choice` label), and
  each segment's name is its text ("125%"), with the selected state. The menu
  items are named by their titles. Each step calls
  `announce_for_accessibility("Zoom 125%")` (nsh-core `element/ambient.rs`), as
  the search's result count already does. The pill itself is hidden from the
  accessibility tree, so the step is not read twice.
- **VoiceOver frames** follow the real layout, because nothing is a visual
  transform.

---

## 7. Motion inventory

`motion::*` tokens. Under reduced motion (`reduce_motion()`) every entry below
is instant.

| Change | Tool | Duration / easing | Reduced motion | Why |
|---|---|---|---|---|
| The window's layout on a zoom step | **none**: the new sizes land in the next frame | — | — | A tween would relayout and reshape text for the whole window (a big history included) on every frame, and a transform tween would blur text and misplace overlays (section 9). The pill is the motion that says something changed. |
| The pill entering | `motion().entering(enter(FAST, EaseOut, [Opacity 0, Scale ENTER]))` | 180 ms, ease-out | shows at once | arrival, small and quick |
| The pill's number on another step | none (text swaps) | — | — | it is the same pill. Re-entering on each press would flicker under key repeat. |
| The pill leaving | `exit(FAST, EaseIn, [Opacity 0])` after `INDICATOR_HOLD` | 1200 ms hold, then 180 ms ease-in | goes at once after the hold | it gets out of the way by itself |
| Settings' Zoom fill, picked by pointer or keys | `choice`'s fill | **set**, no glide (the frames change with the zoom) | set | the segment widths change in the same frame, so a glide would travel between two scales |
| Any other `choice`'s fill (selection at a constant zoom) | as today | `BASE` 240 ms ease-in-out | set | unchanged |
| History columns' width change caused by a zoom step | **none** (the `row_fit::JUMP` glide is suppressed for zoom steps) | — | — | `JUMP` is for a pane drag or a window resize. A zoom step must not glide the columns. |
| Side pane, sidebar and rail widths on a zoom step | none | — | — | same as the layout |
| Scroll offsets kept on a step | none (set in the same frame) | — | — | the content stays put, not scrolled |
| Canvas graph and charts on a step | redraw once at the new geometry, no entrance replay | — | — | the history's entrance is for the first read only |
| Everything else (hover washes, presses, selection, pane entrances) | as today, with distances (`RISE`, `SLIDE`, `TRAVEL`) × z | as today | as today | a 4 pt rise at 150 % is 6 pt, in proportion |

---

## 8. Performance and data (requirements for the implementer)

- **No reload:** the zoom touches only `Prefs` and the views. No `Store`
  method is called, and no git process runs. `store.loaded`, the snapshot and
  `busy` do not change on a step (a test checks this).
- **No remount:** the zoom is a reactive value read by styles and canvases. No
  `dynamic` is keyed on it, so view state survives a step: open sections,
  scroll, focus, a half-typed commit message and an open dialog.
- **Cost of a step:** one memo change. It restyles the mounted views (rows in
  view only) and redraws the canvases in view once. On crepe at 1440 × 900 a
  step should finish within two frames (`NSH_FPS=1`: no frame over 33 ms
  after the first).
- **Steady state:** at any fixed zoom, scrolling the history performs as at
  100 % (`NSH_FPS`, same scroll). The `z()` reads in row closures are
  subscriptions to a single memo, with no per-row allocation.
- **Avatars** are drawn discs with initials (`controls::avatar`), so a step
  fetches nothing. If remote avatar images come later, they should be
  requested at their 150 % pixel size once, so a zoom step never refetches.

---

## 9. Why a zoom at the token source, and not an nsh facility

These were checked in the nsh 0.6.1 source. No nsh API was invented.

1. **`Core::set_font_scale`** (nsh-core `core/mod.rs`) scales **text only**.
   Row heights, paddings, glyphs and the graph would stay put, and text would
   clip in fixed-height rows. It is also not reachable from a `run_app` app:
   the host sets it (`AppView::set_font_scale`, nsh-platform-macos
   `app.rs`), and macOS pins `env.font_scale = 1.0` (`system.rs`).
2. **`Core::set_zoom(id, scale)`** is the platform reporting a zoomable
   **scroll view's** pinch zoom (`Message::Zoom` in nsh-engine). It is not a
   window scale.
3. **A `.scale(z)` transform on the window's root view**, laid out at
   window ÷ z. nsh does re-rasterize scaled layers (`raster_zoom` in
   nsh-platform-macos `view.rs`), hit-tests through transforms (`input.rs`) and
   lifts text-field pads above transforms (`text_input.rs`). But:
   - Overlays (popovers, hints, anchored menus) are laid out in the surface's
     root view, outside the transformed subtree. nsh-core `core/overlay.rs`
     has no transform handling, so they would show unscaled and away from
     their anchors.
   - `raster_zoom` draws at the backing density below 1.1, so 80 % and 90 %
     would be minified bitmaps (soft text).
   - 1 pt hairlines would become 0.8 pt or 1.25 pt smears.
   - The title bar and traffic lights would not follow.

So the zoom is applied where githago's sizes come from (`ui/theme.rs`, the
`Type` ramp, and the literals in `src/shell` and `src/ui`). Every element is
laid out at its real size, and text is shaped at its real size. The one
mechanical cost is converting the literal lengths. Suggested guard: a unit test
that scans `src/shell/*.rs` and `src/ui/*.rs` for unscaled length presets and
`px(<number>)` outside an allowlist (`0`, the 1 pt hairlines), so a new view
cannot forget the zoom.

**Screenshot support (implementer):** `GITHAGO_ZOOM=1.25` sets the zoom for one
run without saving it (like `GITHAGO_APPEARANCE`). A `zoom-pill` scene holds the
pill at 125 % for good, so `scripts/shot.sh` can show it.

---

## 10. Acceptance criteria

Shots are `scripts/shot.sh ~/git/cookieplace/crepe <out> <scene> light|dark`
at 1440 × 900, with `GITHAGO_ZOOM` set. Compare each against the same scene at
100 %.

**Scaling**

- [ ] `history` at 80, 100, 125 and 150 %, light and dark: the rail, sidebar,
      toolbar, history rows, ref chips, graph (lanes, nodes, avatar discs, HEAD
      ring, stash marks) and dock all change size by the same factor. At 150 %
      a history row is 51 pt and the sidebar 354 pt; at 80 % the row is 27 pt.
      Proportions match the 100 % shot.
- [ ] No text is cut off vertically at any step. Long names ellipsize and never
      overlap the next column or chip.
- [ ] Text is as sharp at 90 % and 110 % as at 100 % (zoom the PNG: no
      bitmap softness).
- [ ] Pane dividers and the line under the toolbar are 1 pt at every step.
- [ ] `diff` (and `split`) at 125 %: the diff's text and line height are ×1.25.
      The gutter, hunk headers and file headers line up with the lines.
- [ ] `settings` at 150 %: the page list, title, segments, swatches and switch
      all scale. The Zoom row shows eight segments with 150% selected.
- [ ] `prompt` and the ⌘K palette at 125 %: the card, field and rows scale, and
      the card stays inside the window.
- [ ] At 125 % and 150 % the traffic lights are vertically centred in the
      taller toolbar band. At 67 % they still fit in it.
- [ ] `rail-collapsed` at 150 %: the folded rail is 84 pt and its marks are
      centred.
- [ ] A narrow window (`GITHAGO_SIZE=1100x800`) at 150 %: the history drops
      columns in its usual order. Nothing overlaps the dock.

**Controls**

- [ ] View shows Actual Size ⌘0, Zoom In ⌘=, Zoom Out ⌘- in their own group
      after Collapse Repositories. Each is dimmed at its limit, and Actual Size
      is dimmed at 100 %.
- [ ] Settings ▸ Appearance has **Zoom** between Accent and Author column,
      with its description and the eight segments `67% 75% 80% 90% 100% 110% 125% 150%`.
- [ ] `zoom-pill` (light and dark): a pill with "125%" in 18 light numerals,
      centred over the content area 16 × z below the toolbar, on the dock's
      inverted fill with its hairline. No shadow and no gradient.

**Behaviour** (by hand or in tests)

- [ ] ⌘=, ⇧⌘= (⌘+) and ⌘- step once per press. ⌘0 returns to 100 %. All of
      them work while the commit message field or the sidebar filter has the
      focus, and typing there is unaffected.
- [ ] The zoom survives a relaunch (`settings.json` has `"zoom": 1.25`). An
      old settings file opens at 100 %.
- [ ] A step does not reload: no skeleton, no "Loading", no entrance replay,
      no git process. The selection, the open diff, the top commit in view,
      focus and a half-typed commit message stay.
- [ ] Repeated ⌘= presses keep one pill, with its number updating in place. It
      fades 1.2 s after the last press. Under Reduce Motion it appears and goes
      without fading.
- [ ] VoiceOver announces "Zoom 125%" once per step.
- [ ] Scrolling crepe's history at 150 % and at 67 % is as smooth as at 100 %
      (`NSH_FPS`).
- [ ] `cargo build` and `cargo test` pass, including
      `zoom_steps_between_80_and_150_and_snaps_strays` and the updated menu
      tests in `commands.rs`.

## Review fixes: narrow windows and the dock

- Side pane in a room too narrow for its minimum and the history's minimum
  together: the pane gives way. Its widest becomes the room's share
  `MIN / (MIN + HISTORY_MIN)` (never under `side_pane::FLOOR`, 200: what the Changes header needs once its count is
  hidden (under 330 pt) and its Path / Tree are glyphs (under 290 pt), the title
  truncating, so its Discard button stays inside the pane), and its
  narrowest `min(MIN, widest)`, so the history keeps the larger part and
  `row_fit` drops its columns in order. At 150 % in a 1100 pt window the
  history keeps about 300 pt (100 % units) instead of 52 pt. Below
  refs + graph + `SUMMARY_MIN` the history's refs column shrinks, and under
  40 pt hides, then the graph narrows to 48 pt at least (lane 0's node and HEAD's ring whole) (`resolve_cols`), so
  the summary stays.
- The dock treats the sidebar's trailing edge as a left bound: centred while
  it clears both, else centred over the history between the sidebar and the
  divider. When it cannot clear the sidebar it covers it, and the sidebar's
  lists leave `dock::CLEARANCE x z` under their last rows
  (`dock::sidebar_clearance`), as the panes do.
