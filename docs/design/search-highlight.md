# Search highlights, not filters (0.1.41)

This changes what the history search band (⌘F) does with what it finds. It
builds on `docs/design/search-without-scopes.md` (0.1.17) and
`docs/design/finding-things.md`. Up to 0.1.40 a query **replaced the history**
with the commits it matched. From 0.1.41 the history stays whole, as in a
browser's Find:

- every matching row gets a flat amber fill,
- the match the search points at gets a deeper amber,
- ↩ and ⌘G step to the next match, scrolling there quickly and smoothly,
- the band counts `n / N`.

These stay exactly as they are:

- the one field and its four halves (message, sha, author, path), the
  three walks, the exact-id path and the sha index (`specs/ShaIndex.tla`);
- the 150 ms debounce and the generations;
- the lit ink in the summary (`primary`) and in the id (`foreground`);
- the band's glide and fade, ⌘F, and Esc.

**What the app looks like now** (crepe, 26,445 commits, 1440×900, both
appearances, `cache` typed). Row 1 is the field and ✕. Row 2 is `All branches ▾
Anyone ▾`, then the count `343 commits` at the right. The list shows only those
343 commits. Most of them light no ink at all: they were found by path or by
author, so the user cannot see why they are there. The band is 76 pt.

## 1. Goal

The user finds where something happened **in the history as it is**, among its
neighbours, merges and branches, instead of in a list torn out of it. They
press ⌘F and type `cache`. Every commit that matches turns amber where it
stands, and the first one below the top of the view becomes the current match:
it is selected, with its details on the right. ↩ (or ⌘G) jumps to the next match,
⇧↩ (or ⇧⌘G) to the previous one, and the band reads `4 / 343`. If a match lies
deep in history that has not loaded yet, the history loads that far and goes
there. Esc clears the query and then closes the band. The highlights go with
it, and the last match stays selected.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | The band shrinks from two rows (76 pt) to **one (44 pt)**. Both chips go, and the history gains 32 pt. The search reads **ids only**: no `log` page read per run and no result paging. Each row decides its fill with one hash-set lookup. A step to the next match scrolls in at most 180 ms however far it is. A held ↩ moves at once, so a held key never trails. |
| 2. Celebrate typography | The count `4 / 343` (Meta, tabular figures) is the band's only reading, and it says where you are and how many there are. The field keeps 14/20. No icon or badge says "match": the fill and the lit ink do. |
| 3. Alive in motion | The scroll to a match is a short ease-out glide (120 ms within half a screen, 180 ms further). A far match jumps to within one screen and glides the rest, so it is never slow. The current fill washes along with the selection (FAST). Lit rows wash in and out over INSTANT when the matches change, and never while scrolling. Under reduced motion all of it is instant. |
| 4. Content, not chrome | The history is the result. Nothing is hidden or reordered, and the graph keeps its lanes and merges. The chips that narrowed the list are gone (section 3, *Chips*). The band is a field, a count, two arrows and Close. |
| 5. Authentically digital | Two new flat fills (`find-match`, `find-current`) (in dark, amber and burnt orange), the same fill pattern as the selection. No border, ring, shadow, glow or gradient on a match. |

## 2. Layout

The window frame keeps its sizes: rail 184, toolbar 52, sidebar 236, history
flex, right pane 360. All values below are points at 100 % and go through
`zpx` (the 0.9 base applies).

### The band: one row, 44 pt

```
| 12 |⌕ cache…………………………………………⊗| 8 |  4 / 343| 8 |∧| 2 |∨| 8 |✕| 12 |
```

- Box: `px 12`, `pt 8`, `pb 8`, one row of 28. **44 pt** in all, on the list's
  `background`, with no rule under it (the column header row follows, as today).
- **Field**: `search_field_hinted`, MD 28, `flex_1`, `min_w 120`, starting at the
  12 pt spine.
- **Count**: `Type::Meta`, `muted_foreground`, tabular figures, right-aligned in
  its own box. The box's width is **reserved for the widest text the total
  allows**: the width of `N / N` with both numbers at N's digit count, as
  formatted with `stats::grouped`. Stepping from `9 / 343` to `10 / 343` then
  never moves the field. With no query the box is 0 wide and the gap before it
  is dropped.
- **Previous / Next**: two `icon_button`s (SM 24) holding `ChevronUp` and
  `ChevronDown` (`ChevronUp` is new, added with this brief), 2 pt apart.
- **Close**: `icon_button(Icon::Close, "Close search")`, 8 pt after Next.
- **Error**: `field_error` under the row, as today. Only then does the band
  grow taller.
- **Width check.** At about 374 pt of history (a 1000 pt window with both
  panes), the fixed part is 12 + 8 + 8 + 24 + 2 + 24 + 8 + 24 + 12 = 122 pt,
  plus the count. The widest count crepe can give, `26,445 / 26,445`, is about
  105 pt in Meta. The field keeps about 147 pt, above its 120 minimum.
  `Search commits` still fits.

### Rows

- Columns and widths are unchanged. **Nothing is removed from the history or
  reordered.** Stash and worktree rows stay where they are, and they are never
  matches.
- The match fill covers **the same span as the selection's wash**: from the
  graph's right edge (`refs + graph`) to the row's end, full row height (34).
  The refs and graph columns stay clear, so the lanes, nodes, lane bands and ref
  chips read as before.
- Lit ink in the summary and the id is unchanged (section 3 of
  `search-without-scopes.md`).

### Where a match lands in view

- If the target row is already **fully in view, at least 2 rows clear of the
  list's top and bottom edges**, the list does not scroll. Only the fills and
  the selection move.
- Otherwise the row lands at the **centre** of the list's viewport, as a
  reveal does today (`focus().reveal`, `percentage(0.5)`). Near the history's
  ends, the list clamps to its scroll range.

## 3. Components

| Part | Control | Change |
|---|---|---|
| Field | `search_field_hinted` | placeholder `Search commits` (unchanged); hint now `Highlights commits by message, sha, author or path. Return goes to the next.` |
| Count | `Type::Meta` text, tabular, reserved width | new texts (section 5) |
| Previous match | `icon_button(Icon::ChevronUp, "Previous match")` + tooltip `Previous match ⇧⌘G` | **new use**; disabled with no matches |
| Next match | `icon_button(Icon::ChevronDown, "Next match")` + tooltip `Next match ⌘G` | **new use**; disabled with no matches |
| Close | `icon_button(Icon::Close, "Close search")` | none |
| Branch chip, author chip, their menus | `filter_chip`, `chip_menu` | **removed** (see *Chips*) |
| Empty state `No commits match` + `Clear filters` | `empty_state`, `button` | **removed**: the history never empties for a search |
| Row match fill | **`ui::controls::find_fill`** (new, added with this brief) | section below |
| `ChevronUp` | `ui::icons::Icon::ChevronUp` (new, added with this brief) | `m6 15 6-6 6 6`, the mirror of `ChevronDown` |

### `find_fill(found, animate)` (added in `src/ui/controls.rs`)

`find_fill` is a sibling of `selection_fill`: an absolute layer behind a
row's content. The caller places its left edge at `refs + graph`, as with the
selection. `found` returns `controls::Found`: `No`, `Match` or `Current`.
`animate` is true when **the same row's** state changes, and false when a
recycled list cell comes to show another row (the author highlight's rule,
`author-highlight.md` §3). It goes **after** `selection_fill` in the row's
children, so it paints over the selection.

| State | Look |
|---|---|
| Not a match (`No`) | clear; the row is exactly as today (hover `muted`, press `secondary`, selection `selection`) |
| Match, rest | `find-match` fill |
| Match, hover | unchanged: the fill already marks the row, and it paints over the hover wash. The pointer cursor still shows. A wash over amber would read as a third match state. |
| Match, pressed | the row becomes selected, so it is the current match (next row) |
| Current match (a match that is the selected row) | `find-current` fill. It stands in for the `selection` wash on that row. The lane band still deepens, as for any selected row. |
| Focused (list has the keyboard) | as Current or Match; the history draws no ring on a selected row today, and none is added |
| Disabled | not used. A worktree's in-progress row is never a match. |
| Selected but not a match | `No`: the plain `selection` wash, as today |

A row matched by the search **and** faded by the author highlight keeps its
fill at full strength, with its text at 0.3. The fill is not a text part, so
the fade does not apply to it. Matches therefore stay findable among other
people's commits.

### What is the current match

The current match is **derived, not stored**: it is the selected row, when
that row is a match. There is no second cursor to fall out of step with the
selection.

- **Next (↩, ⌘G, the ∨ button)**: the first match below the selected row, in
  history order. With nothing selected, it is the first match at or below the
  top row in view. After the last match it **wraps** to the first.
- **Previous (⇧↩, ⇧⌘G, ∧)**: the same rules upwards, wrapping from the first
  match to the last.
- **As a query lands** (each new generation's first ids): if the selected row
  is a match, it stays put. Otherwise the search goes to the first match at or
  below the top row in view, or the first above it when there is none below.
  This is find-as-you-type: typing `cach` → `cache` keeps the match you are on
  if it still matches.
- **Going to a match selects it** (`select_row`), so its details show, as a
  press would. The keyboard stays in the field, so ↩ can be pressed again.
- **Clicking or arrowing to a non-match** leaves no current match. The count
  reads `343 matches`, and the next ↩ goes from that row.

### Chips (designer's decision)

**Both chips are removed.**

- **Branch chip.** The history always shows every branch, remote branch, tag
  and HEAD (`log --branches --remotes --tags HEAD`). A match scope narrower than
  what is on screen (`Local`, `Current`) would leave rows whose text plainly
  contains the query unlit, which reads as a bug. Matches are always found over
  the history's own set (`Branches::All`'s index). `Branches` stays in
  `find.rs` only as the index's key.
- **Author chip.** Its job, narrowing to one person, is already done twice:
  - typing a name matches that author (the author half);
  - the AUTHOR header's *Highlight authors* (0.1.30) dims everyone else.

  With both set, your matches are amber and full-strength, and others' matches
  are amber and faded. ↩ steps through every match, faded or not: the two
  features stay independent. Keeping the chip as a match scope would add a
  second author picker that does almost the same as the header.

The band drops from two rows to one. `Search.branches`, `Search.author`,
`set_search_branches`, `set_search_author`, `clear_search_filters`,
`frequent_authors` (if nothing else uses it) and the `--author=<chip>` paths in
the walks go. `Query` becomes the text alone.

## 4. Tokens

New tokens, added to `theme.json` with this brief, with accessors
`theme::find_match()` and `theme::find_current()`:

| Token | Light | Dark | Use |
|---|---|---|---|
| `find-match` | `#fcefc2` | `#473609` | a row the open search matches |
| `find-current` | `#f9dc7e` | `#6e3200` | the current match (the selected match) |

They are two warm steps, like a browser's yellow and orange: in light a paler and a deeper yellow, in dark an amber and a burnt orange (a lightness step capped at 1.18:1 by the muted ink's 3:1 bar, so the hue and saturation carry the rest). Amber
sits beside the existing semantic `modified` (`#c28a2c` / `#e0aa55`). In dark the
fill is a saturated, warm amber a step lighter than the olive moss and the
grey-brown sand selections (at least 1.2:1 from both), so a selected non-match
never reads as a lit match. They
are not accent roles: they do not change with the repository's accent.

Contrast of the ink on them (WCAG 2), measured while writing this:

| Ink on | `find-match` light | `find-current` light | `find-match` dark | `find-current` dark | today on `selection` (light / dark) |
|---|---|---|---|---|---|
| `foreground` | 14.6 | 12.5 | 9.9 | 8.4 | — |
| `muted_foreground` (date, id) | 3.69 | 3.15 | 3.55 | 3.01 | 3.72 / 4.32 |
| `primary` (lit summary) | 3.92 | 3.34 | 3.85 | 3.27 | 3.95 / 4.69 |
| fill vs `background` | 1.15 | 1.35 | 1.55 | 1.82 | — |
| `find-match` vs `find-current` | 1.17 + saturation | | 1.18 + hue (amber 43° to burnt orange 26°) and saturation | | — |
| dark `find-current` vs the moss / sand / blue `selection` | | | | 1.41 / 1.41 / 1.43 | — |
| dark `find-match` vs the moss / sand `selection` (`#2c2e10` / `#302b25`) | | | 1.20 / 1.20 | | — |

The match fill keeps the row's ink as legible as today's selection. The current
fill keeps muted and lit ink above 3:1. That is the bar for these secondary
inks, and the summary itself stays above 8:1.

These existing tokens are used: `background` (band), `secondary`
(field, icon-button hover), `ring` (focused field, focus-visible buttons),
`primary` (lit summary, caret), `foreground` (lit id, text), `muted_foreground`
(count, placeholder, glyphs), `destructive` (error line), `selection` (a
selected non-match), `muted` (hover on a non-match). Type comes from the ramp:
14/20 (field), Meta (count, error), Body (summary), Mono (ids).

Motion tokens added to `theme::motion` with this brief: `SEEK = FAST` (180),
`SEEK_NEAR = INSTANT` (120), `SEEK_REACH = 1.0` (viewports). There are no raw
colours outside `theme.json`.

## 5. States and engine

### What a run produces

A run's output is now **only the ordered id list of matches** and a set for
lookup:

- `ids: Arc<Vec<Oid>>`, in history order (each hit placed by its position in
  the All index, as 0.1.17 does);
- `set: Arc<HashSet<Oid>>` (or a set of positions), built as the ids land.
  **A row's fill is one `contains` on this set**: O(1) per row, with no scan,
  and no per-row work proportional to the match count;
- `rank: HashMap<Oid, usize>` (an id's place among the matches), used only for
  the count's `n`. One lookup per selection change, never per row.

What is gone: `Results.commits`, `more`, the first-page `log --no-walk` read,
`search_page`, `FIRST_ROWS`, `want_page` and the result paging. The rows are
the history's own. **Process budget per run: at most 3 walks** (message,
author, path). An exact 40-hex id runs none (index lookup).

The index and the history must walk the **same revs in the same order**, so
that an index position is a history position. The history is `log --branches
--remotes --tags HEAD --topo-order`, and the All index feeds `rev-list
--topo-order --stdin` the same tips. A test asserts that the first 2000 index
ids equal the history's first 2000 commit rows in order, with stash and
worktree rows skipped.

### Going to a match that has not loaded

The history loads `HISTORY_PAGE` (2000) at a time. If the target id has no row
yet (`row_of` is `None`):

1. Its index position `p` is known. The history reads **once, up to `p +
   HISTORY_PAGE`** (the `load_upto` / `loads.limit` path that `load_more` uses).
   It does not step page by page.
2. The list keeps its scroll position while the page loads. When the row
   exists, the seek runs (section 7). The target is checked again as the page
   lands: only the newest target of the newest generation is sought
   (`NoStaleSeek`, section 9).
3. A newer ↩ or ⇧↩ while loading retargets. The load already in flight goes
   on if it covers the new target. Otherwise one read to the further limit
   replaces it.
4. The count shows the new `n / N` at once. If the read runs past
   `REVEAL_DELAY` (150 ms), the count reads `Loading…` until it lands.

The list stays virtualized: loading 26k rows makes the list longer and builds
no more cells.

### The count

| State | Count text |
|---|---|
| Band open, empty field | none (0 width); ∧ ∨ disabled |
| Typing, debounce pending | the previous text |
| Searching past 150 ms | `Searching…` |
| First ids landed, walks still running, current match | `4 / 200+` |
| …no current match | `200+ matches` |
| All walks done, current match | `4 / 343` (grouped: `1,204 / 26,445`) |
| …no current match | `343 matches`, `1 match` |
| No match | `No matches`; ∧ ∨ disabled; nothing lit; selection untouched |
| Exact id | `1 / 1`, that row current, its id lit in full (windowed to 7 cells) |
| Loading a far match past 150 ms | `Loading…` |
| Error | `Search failed`, and git's first line under the row in `destructive` Meta; the previous matches stay lit |

### Other states

| State | What shows |
|---|---|
| **Long text** | The field scrolls its text, and the band never grows. |
| **Many items** | `e` matches most of crepe: thousands of rows lit. The list scrolls at the same frame rate as with the band closed, and only the set lookup is added per row. ↩ on a run of adjacent matches moves one row at a time, and the list does not scroll while the row stays 2 rows clear of the edge. |
| **Repository refreshed** | `rerun_search` as today. The old matches stay lit until the rerun lands, and then the current match stays if its id still matches. |
| **Band closed (Esc on an empty field, ✕, ⌘F in the field)** | Matches cleared, and every lit row washes back. The selection stays on the last current match. The run is stopped. |
| **Esc with text** | Clears the query, so nothing is lit. The band stays open. |
| **⌘K `Search history for “…”`** | Opens the band with the text and goes to the first match below the top of view. |
| **Blame's *select in history*** | It passes a full id: the exact-id path highlights that one commit and seeks to it, loading history if needed. Before, the list was replaced by one row. |
| **Keyboard focus** | The field keeps the keyboard through ↩ and ⇧↩. ↓ moves the keyboard into the list (selection unchanged, or the current match). In the list, ↑ ↓ move the selection as always, and ⌘G and ⇧⌘G still step through matches. |

## 6. Keyboard and accessibility

### Shortcuts

| Key | Where | Does |
|---|---|---|
| ⌘F | anywhere in a repository | opens the band, or focuses the field; in the field, closes the band (unchanged) |
| ↩ | the field | next match |
| ⇧↩ | the field | previous match |
| ⌘G | band open (field or list has the keyboard) | next match |
| ⇧⌘G | band open | previous match |
| ↓ | the field | into the list (unchanged) |
| Esc | the field | clears the query, then closes the band (unchanged) |

⌘G and ⇧⌘G are new keymap commands:

- `view.find-next`, `Find Next`, `["mod+g"]`
- `view.find-previous`, `Find Previous`, `["shift+mod+g"]`

Both go in `src/keymap.rs` beside `SearchHistory`. They are editable in
Settings ▸ Shortcuts and listed in the View menu after *Search History*. They
are disabled while the band is closed or there are no matches. Neither key is
bound in githago today.

### Tab order

field → Previous match → Next match → Close → list. The two chip stops are
gone.

### Accessible names

- Band group: `Search history`.
- Field: `Search commits`, hint `Highlights commits by message, sha, author or
  path. Return goes to the next.`
- Buttons: `Previous match`, `Next match`, `Close search`, each with its
  tooltip showing the shortcut (`hinted`).
- Count: plain text, read with the band.
- A matching row's label gets **`, matches search`**, after the existing
  `, sha contains …` and `, author matches` suffixes. The current match is
  the selected row, so `selected` already says it. Tests can find lit rows
  through this suffix.

### Announcements (polite)

- When a search settles: `343 matches` or `No matches`.
- On each step: `Match 4 of 343`, followed by the row's label as the selection
  moves.

## 7. Motion inventory

| State change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Band opens / closes (history moves) | existing `glide(motion::BASE)` | 240, ease in-out | instant |
| Band content appears | existing `motion::fade()` | FAST 180, ease-out | instant |
| **Seek to a match, distance ≤ ½ viewport** | **frame-driven scroll** (`request_animation_frame` + `scroll_to_offset(…, false)`; offset = row × `zf(ROW_H)`) | **SEEK_NEAR 120**, ease-out cubic | one `scroll_to_index(…, false)` |
| **Seek, ½ to 1 viewport** | same | **SEEK 180**, ease-out cubic | instant |
| **Seek, beyond 1 viewport (`SEEK_REACH`)** | jump at once to one viewport short of the target (on the side it comes from), then glide that last viewport | **SEEK 180 total cap**, ease-out cubic | instant |
| Seek while another is in flight | retarget from the current offset (no queue) | new duration from there | instant |
| Seek from a held key (key repeat) | **none**: `scroll_to_index(…, false)`, as a held arrow key does today, so a held key never trails | — | — |
| User scrolls (wheel or trackpad) during a seek | the seek stops where it is; the user wins | — | — |
| Target already 2 rows clear in view | **none**: no scroll, only the fills move | — | — |
| Current match moves (selection) | `find_fill` wash `find-current` ↔ `find-match`, plus `selection_fill`'s existing wash | FAST 180, ease-out | instant |
| Matches land or change (a new generation) | `find_fill` wash on rows that stay in their cells | INSTANT 120, ease-out | instant |
| A recycled cell shows another row while scrolling | **none**: fill set at once (`animate = false`), so scrolling never shimmers | — | — |
| Band closes: every lit row clears | `find_fill` wash to clear | INSTANT 120 (FAST for the current one, to `selection`) | instant |
| Count text changes | **none**: text, not a move; `Searching…` and `Loading…` wait 150 ms (a delay, not motion) | — | — |
| ∧ ∨ ✕ hover, press | existing `icon_frame` | INSTANT; press scale `PRESS_ICON` | no scale, instant |
| ∧ ∨ enable / disable | existing disabled style | — | — |
| Far page loads | **none**: data; the list holds still until the seek | — | — |
| Error line shows / hides | **none** (`field_error`) | — | — |

Why not nsh's animated `scroll_to_index(…, true)`: on macOS it is a fixed
300 ms ease-out (`nsh-platform-macos` `scroll::ANIMATION`), longer than FAST,
and it does not cap by distance. Between a jump and a long glide over thousands
of virtual rows, the jump-then-glide keeps every seek ≤ 180 ms and only ever
builds about two screens of cells. The existing reveal from the sidebar keeps
its own animated scroll. This brief changes only the search's.

Reduced motion (`reduce_motion()`): every scroll above is one instant
`scroll_to_index`, and every wash has 0 duration (`find_fill` checks it). The
band uses the existing instant paths.

## 8. Acceptance criteria

Shoot on crepe (`/Users/biscuit/git/cookieplace/crepe`) at 1440×900 and
1000×800, in both appearances, through a temporary `.nsh/shots/*.test.tsx`:
`app.keyboard.press("mod+f")`, `app.type("label:Search commits", "cache")`,
`app.wait(2500)`, `app.screenshot(path)`, then `app.keyboard.press("enter")` a
few times with a shot after each.

**Band**

- [ ] The band is **one row, 44 pt**: the field from the 12 pt spine, the count,
      ∧ ∨ and ✕, with no chips and no second row. There is no rule under it.
- [ ] The count reads `n / 343` (or the current total) in Meta muted tabular
      figures. Stepping from `9 /` to `10 /` does not move the field's right
      edge (compare two shots).
- [ ] At 1000×800, `Search commits` is whole, the field is at least 120 pt, and
      ✕ is fully inside the pane.
- [ ] With an empty field the count is absent and ∧ ∨ are at 0.35 opacity.
      With `zzqq`, the count reads `No matches`, ∧ ∨ are dimmed, no row is lit,
      and the history is unchanged.

**History**

- [ ] With `cache`, the history has **the same rows as with the band closed**:
      the same first row, the same graph, the stash and worktree rows in place,
      and the same scroll length.
- [ ] Matching rows have the `find-match` fill from the graph's right edge to
      the row end. The refs and graph columns are not tinted. Rows found only by
      path or author are lit by the fill alone, with no ink.
- [ ] The selected match has the deeper `find-current` fill and no blue
      `selection` wash. A selected non-match shows the plain `selection` wash.
- [ ] In light and dark, a match and the current match are told apart at a
      glance. Date and id ink stay readable on both, and lit summary text stays
      `primary` and the lit id `foreground`.
- [ ] With accent *moss* and *sand* (`accent-moss`, `accent-sand` scenes), a
      selected non-match row is still told apart from a match row.
- [ ] With the AUTHOR header's highlight set, a faded match keeps its full
      amber fill under 0.3 text.

**Moving**

- [ ] ↩ in the field selects the next match below and its details show on the
      right. The keyboard stays in the field, so a second ↩ goes on. After the
      last match, ↩ wraps to the first. ⇧↩ goes back, and ⌘G and ⇧⌘G do the same
      from the list.
- [ ] A match already in view, 2 or more rows from an edge, is reached with no
      scroll. One out of view lands centred.
- [ ] A step to a match many screens away completes in ≤ 180 ms after the key
      (screen recording, or a probe logging the seek's start and end). One
      within half a screen completes in ≤ 120 ms.
- [ ] With Reduce Motion on, every step lands in one frame with no glide and
      no wash.
- [ ] On crepe, ⇧↩ from the first match of `cache` wraps to the last match, in
      history not yet loaded (beyond row 2000). The history loads that far
      **in one read** and lands centred on it. Rows 0–2000 have not moved in
      the meantime. The count reads `343 / 343`, or `Loading…` first if the
      read is slower than 150 ms.
- [ ] Esc with text clears the highlights and keeps the band. A second Esc
      closes it. The last current match stays selected, with the plain
      `selection` wash.

**Engine, spec and tests**

- [ ] (Perf) `e` on crepe: scrolling the lit history from top to row 20,000 by
      ⌘↓ / End and by trackpad shows no more dropped frames than with the band
      closed. The per-row fill decision is one set lookup (code review).
- [ ] (Perf) A run starts at most 3 walks and **no `log` page read**. An exact
      id runs no process. The engine thread never runs git.
- [ ] (Test) The first 2000 All-index ids equal the history's first 2000 commit
      rows (stash and WIP skipped), on a fixture with branches and on crepe
      (ignored test).
- [ ] (Spec) `specs/HistorySearch.tla` is updated (section 9). Its configs
      pass, and each mutation config fails as documented.
- [ ] (Test) `tests/search.rs`, `tests/search_typing.rs`, `tests/search_focus.rs`
      assert the new model: the row count unchanged, lit rows by the `,
      matches search` label suffix, the selection on the first match, ↩ / ⇧↩ /
      ⌘G stepping and wrapping, Esc clearing, the count text, and typing fast
      lighting only the newest generation (`search_hold`). Tests that used the
      chips or the empty state are rewritten or removed.
- [ ] No new colour beyond `find-match` and `find-current`, and no border,
      shadow, badge or icon on a row.
- [ ] `cargo build` and `cargo test` pass. Time-sensitive tests that fail under
      load pass when run alone. `Cargo.toml` and `Cargo.lock` say 0.1.41, and
      the commit title starts `0.1.41: `.

## 9. `specs/HistorySearch.tla`

The model keeps its generations, debounce, kill and refresh. It changes in
these places:

- **`shown` → `lit`**: the generation whose matches are lit (0: none). There
  is no list replacement any more. `filtered` becomes **`open`** (the band is
  open with a query).
- **`AskPage` / `PageLand` → `Seek(t)` / `SeekLoad` / `SeekLand`**: a step asks
  for target `t` (a match of generation `lit`). If its row is not loaded, a
  history load to its limit starts. The seek lands (scrolls and selects) only
  if `t` is still the newest target **and** `lit = gen` as it lands
  (`SeekGuard`).
- **Promises**:
  - `NewestLands`: unchanged, read over `lit`.
  - `NoStaleLand`: unchanged.
  - `BoundedRunning`: unchanged.
  - `FilterSurvivesRefresh` → **`LitSurvivesRefresh`**: once matches are lit,
    a repository read never unlights them while the band is open (the old set
    stays until the rerun lands).
  - `PageOfSameQuery` → **`NoStaleSeek`**: no seek lands for a target of an
    older generation or an older step.
  - New **`ClosedUnlit`**: `~open => lit = 0`.
- **Mutations** (each must fail, exit 12):
  - `HistorySearchNoGen.cfg` (`Guarded = FALSE`): unchanged.
  - `HistorySearchNoKill.cfg` (`Kill = FALSE`): unchanged.
  - `HistorySearchRefreshUnfilters.cfg` becomes `HistorySearchRefreshUnlights.cfg`
    (`RefreshKeeps = FALSE`: a read clears `lit`).
  - `HistorySearchPageAcrossQuery.cfg` becomes `HistorySearchStaleSeek.cfg`
    (`SeekGuard = FALSE`).

  Update the module comment's source references (`search_page` and `land`'s
  page are gone; `seek_match` and `load_upto` come in).
- `SearchIds.tla`, `SearchMerge.tla` and `SearchStop.tla` model the id list,
  the merge and the stops, which all stay. Their configs must still pass.
  `SearchIds`'s "shown" now means "lit", so rename it in its comments only if
  the meaning is the same.

## 10. What is removed

- The two-row band, the branch and author chips with their menus and
  accessible names, `Clear filters`, and `No commits match` with its hints
  (`Query::nothing`, `chip_set`).
- `Results.commits`, `more`, `search_page`, the first-page and next-page
  `log --no-walk` reads, `FIRST_ROWS`, `want_page`, and `commits_text`'s use in
  the band (`stats::grouped` formats the count).
- The list's search mode: `with_listed` and `row_info` always read the
  history, never search results.
- Nothing stored a chip, so there is nothing to migrate.
