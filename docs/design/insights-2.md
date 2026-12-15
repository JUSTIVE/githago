# Insights, second pass: more to read, a readout on every datum, a toolbar toggle

Builds on docs/design/insights.md (the page, its choosers, its read and
cache), which stays true except where this brief says otherwise. Code:
`src/stats.rs`, `src/store/insights.rs`, `src/shell/insights.rs`,
`src/shell/toolbar.rs`, `src/ui/charts.rs`, `src/ui/controls.rs`.

## 1. Goal

Make Insights a page for understanding a repository, not just counting
its commits. It adds lines changed, the most-changed files and folders,
each contributor's span and lines, merges, and branches and tags. Every
bar and heatmap cell gives its exact numbers in a tip under the pointer
or the keyboard, and a toolbar toggle beside Search opens and closes the
page. The user opens it from the toolbar's corner and picks a range. They
read the shape of the work and point at a week or an hour to get its
numbers. From there they go to a person's commits, a file's history or a
branch's tip in one press.

### How it serves the five principles

1. **Clean, light, open, fast.** It stays one column at most 880 wide,
   with 36 between sections and no boxes around them. The page never
   waits for the slow numbers. The commit pass (about 0.1 s) shows
   everything it can at once. Lines and files are counted after it, off
   the engine thread. Each place that needs them holds its own small
   skeleton and fills in as the count lands. A range already counted
   shows at once.
2. **Celebrate typography.** Figures are Hero (24 light) over Meta labels.
   Sections are Eyebrow over a Meta sentence. A hotspot's path is one line
   in two tones: the folder in `muted-foreground`, the file name in
   `foreground`. Paths get no folder icons, and contributor rows get no
   badges. In the tip, the value is in Heading and its date and notes are
   in Meta.
3. **Alive in motion.** Bars rise on first show and morph between Commits
   and Lines. The tip rises in as it first appears. Lists that grow glide
   open. All of this is quick (120 to 360 ms), and all of it is still
   under reduced motion (§7).
4. **Content, not chrome.** The repository's numbers are the page. Its
   only controls are the choosers and one Close. The toolbar gains one
   16 pt glyph that sits quiet until hovered or selected. Rows take the
   user to the content (history, file history, a branch's commit).
5. **Authentically digital.** Everything is flat colour on real pixels.
   Series use `lane-0` and diffs use `added` and `deleted`. The tip is the
   dock's flat inverse fill, with no border, shadow or gradient.

## 2. Layout

### 2.1 Toolbar toggle

The toggle sits at the toolbar's trailing end, at the window's top-right
corner. It goes just before Search, which keeps the corner:

```
[ crepe              ] ............................ [▮▮▮] [⌕]   ← 12 pt to the edge
[ ⎇ develop          ]
```

- The two toggles form one group with a 4 pt gap, inside the toolbar's
  existing 16 pt gap after the title. Both are MD (28 × 28) with a 16 pt
  glyph (`size::GLYPH_TOOL`), centred on the 52 pt toolbar
  (`TOOLBAR_H`).
- The control is `tool_toggle(Icon::Insights, "Insights", open, toggle)`,
  wrapped in `with_hint(…, "Insights (⇧⌘I)")`. Its press opens the page
  if closed and closes it if open, the same as ⇧⌘I. It is disabled until
  the repository has loaded (`!store.loaded`), as Search is.
- While the page shows, the toggle is selected: a `secondary` fill with a
  `foreground` glyph. This holds whichever way the page was opened
  (toolbar, ⇧⌘I, View menu, dock's More, palette).

### 2.2 The page

The page keeps its two header bands: the name band with Close, then the
choosers (Range and Branches). They are unchanged, and the pane's one
hairline still sits under them. The scrolled column keeps its geometry:
12 pt leading inset, `pt 20`, at most 880 wide, ending clear of the dock.
Sections are 36 apart, with 12 between a section's own parts.

In order:

1. **Totals.** Eight figures in two rows of four. Each column is a
   quarter of the content width (`percentage(0.25)`, `pr 16`), with 20
   between the rows. When the content is narrower than 560, the figures
   wrap to two columns.

   | row | 1 | 2 | 3 | 4 |
   |---|---|---|---|---|
   | activity | Commits | Contributors | Lines added | Lines removed |
   | span | First commit | Latest commit | Merges | Files changed |

   - **Lines added** shows "+2,314,902". The "+" is in `added` and the
     digits are in `foreground`. **Lines removed** shows "−1,120,488",
     with "−" (U+2212) in `deleted`. The sign is the chart's legend, so
     the page needs no other key.
   - **Merges** shows "540" with the label "Merges · 3 %". The percentage
     is merges out of all commits in the range, rounded. Under 1 % it
     reads "< 1 %".
   - **Files changed** is the number of distinct paths touched in the
     range.
   - Above 9,999,999 a figure compacts to "12.3 M". The accessible name
     always gives the full number.
   - Branches and tags leave the totals for §2.2.6, because they describe
     the repository now, not the range.

2. **Over time.** One row holds the Eyebrow and, at its trailing end, a
   `segments("Measure", …)` of two `word_segment`s: **Commits** and
   **Lines**. The Eyebrow follows the choice: "COMMITS OVER TIME" or
   "LINES OVER TIME". Under the row is the section's Meta sentence. It no
   longer changes on hover, because the tip now carries the datum. Then
   comes the chart, 160 tall across the column.
   - Commits draws today's bars in `lane-0`, one per week, or per month
     beyond 366 days.
   - Lines is a diverging chart on a baseline at the chart's middle
     (y = 80). Lines added rise in `added` and lines removed fall in
     `deleted`. Both use one scale, the larger of the busiest added and
     the busiest removed, so their heights compare. Bar width, gap and
     corner are the commit bars' (`BAR_MAX` 28). The corners are rounded
     on the side away from the baseline. The baseline is the 1 pt
     `border` line, drawn at the middle.
   - The sentence for Lines is "+412,880 and −120,331 lines over 53
     weeks; the most was the week of 3 Mar 2025, +31,002 −4,180."

3. **Top contributors.** Eyebrow and Meta line as now. The rows become
   two-line `person_row_detail`s (§3.2), 44 tall:

   ```
   (BJ)  Bae Junehyeon                      ▬▬▬▬────────   4,188   +412k −88k
         4 Jan 2022 – 3 days ago
   ```

   - The leading avatar is 24 solid. The name is Body over the span in
     Meta: the first commit's local date, an en dash, then the latest
     commit's age ("3 days ago", or a date when more than 30 days back).
   - At the trailing end come a share bar (`PERSON_SHARE_W` 160, or 120
     below 720 content width) and the commit count (Meta, tabular, 64,
     right-aligned). Last is the lines column: Meta, tabular, 96,
     right-aligned, "+412k −88k", with the signs in `added` and
     `deleted`.
   - Below 600 content width, the lines column folds into the Meta line
     after the span: "4 Jan 2022 – 3 days ago · +412k −88k".
   - The list shows the top 10 first. If there are more, a
     `button("Show all 46", Ghost, Sm)` sits under the list, aligned to
     the rows' 8 pt inset. Pressed, it lists every author and becomes
     "Show top 10". With more than 200 authors it shows the top 200 and
     says "The 200 with the most commits, of 382".

4. **Most changed** (new). One row holds the Eyebrow "MOST CHANGED" and
   a trailing `segments("Group", …)` with **Files** and **Folders**. Under
   it is the Meta sentence: "By the commits that touched them, 90 days".
   The trailing phrase is the range's `phrase()` style. Then come up to 10
   `path_row`s (§3.3), 28 tall:

   ```
   packages/frontend/src/  checkout.tsx        ▬▬▬▬▬▬──────   214 commits   +12k −4k
   ```

   - The path truncates from the head ("…/src/checkout.tsx") so the file
     name always shows. The folder part is Body in `muted-foreground` and
     the name is Body in `foreground`.
   - The share bar is 120 wide in `lane-0`, against the top row's count
     (the top row is full). The count is Meta, tabular, 96, for example
     "214 commits". The lines are Meta, tabular, 96.
   - Files are ranked by how many commits touched them, ties broken by
     lines changed. This keeps one vendored import from topping the list.
   - Folders group by the path's first two parts ("packages/frontend/").
     A file at the root groups under "(root)", and a file one folder deep
     groups under that folder.
   - A file row is a button that opens its File History
     (`open_file(path, Lens::History)`). A path that no longer exists at
     HEAD is still listed but is not pressable, and its Meta notes
     "deleted". Folder rows are not pressable.
   - "Show 10 more" (Ghost, SM) adds rows ten at a time, up to 50.

5. **Activity.** The heatmap is unchanged in size (16 pt cells, 3 apart)
   but becomes hoverable and focusable (§3.4). Its Meta line stays.

6. **Branches and tags** (new, of the repository now). One row holds the
   Eyebrow "BRANCHES AND TAGS" and a trailing Meta note "Now, whatever the
   range". Under it:
   - Four figures in one row of quarters: Local branches · Remote
     branches · Tags · Stale. **Stale** counts local branches whose tip
     commit is more than 90 days old, labelled "Stale · 90+ days".
   - A Meta sentence: "Latest tag v2.3.1, 3 days ago." When there are no
     tags it reads "No tags yet."
   - Then a Meta line "Most recently active", followed by the 5 local
     branches with the newest tip commits, each a `path_row` in its branch
     form:
     - a 14 pt `Icon::Branch` in `muted-foreground`
     - the name in Body, truncating at its end
     - the tip's author avatar (20, tinted)
     - the age in Meta, 80, right-aligned
     - a press selects and reveals the tip in the history
       (`close_insights` then `select_and_reveal(target)`)
     - HEAD's branch name in Heading.

7. The Meta footnote, extended: "Authors are merged by e-mail, after the
   repository's .mailmap. Lines and files count commits that aren't
   merges; renames count as a delete and an add."

### 2.3 The datum tip

The tip is a small inverse card (§3.1) for the datum under the pointer or
the keyboard:

- **Bars** (Commits or Lines): it sits above the chart's top edge,
  horizontally centred on the bar's slot, 6 pt clear. Its height above
  the chart never moves, so it slides along the row of bars instead of
  bobbing with their heights. It may cover the section's Eyebrow and Meta
  line while it shows.
- **Heatmap cells:** it sits above the cell, 6 pt clear, centred on it.
- **Edges:** at the window's edges it flips to below the anchor, and it
  keeps 8 pt from the window's edges.

Content by chart, top to bottom (label · value · notes):

| datum | label (Meta, `tip-muted`) | value (Heading, `tip-foreground`, tabular) | notes (Meta, `tip-muted`), at most two |
|---|---|---|---|
| week bar, Commits | "Week of 3 Mar 2025" | "31 commits" | "+1,204 −380 lines" (once lines are counted); "Most by Ann Lee, 12" |
| month bar, Commits | "March 2025" | "112 commits" | the same two |
| bar, Lines | "Week of 3 Mar 2025" | "+1,204  −380" | "31 commits"; "Most by Ann Lee, 12" |
| empty bar | "Week of 10 Mar 2025" | "No commits" | none |
| heatmap cell | "Tuesdays, 14:00–15:00" | "212 commits" | "1.2 % of all"; "Most by Ann Lee, 40" |
| empty cell | "Sundays, 3:00–4:00" | "No commits" | none |

On the inverse `tip` fill, `added` and `deleted` fall short of contrast
in one appearance or the other. So inside the tip the signs stay in
`tip-foreground`, and the order of the two numbers says which is which
(added first).

"Most by" counts the bucket's or the cell's author with the most commits,
ties broken by name. It is left out when the bucket has a single commit.

## 3. Components

Existing controls used: `tool_toggle`, `with_hint`, `segments`,
`word_segment`, `figure`, `person_row` (kept for any other call site),
`button` (Ghost, SM), `empty_state`, `skeleton`, `skeleton_bar`,
`skeleton_block`, `avatar`, `icon`, `charts::bar_chart`,
`charts::heatmap` and `charts::share_bar`.

`figure`'s label becomes `impl Into<SharedString>`, so "Merges · 3 %" can
be built at run time. Existing `&'static str` call sites keep compiling.

New pieces, all in `src/ui/` (none use nsh-metro):

### 3.1 `charts::datum_tip` (new)

An nsh `Overlay` anchored to an element ref (the bar's slot, or the
cell), placed `Top`, offset 6, `Align::Center`, margin 8.

- **Box:** `px 10`, `py 8`, gap 2 between lines, `radius-md` (6),
  `min_w 112`, `max_w 240`. Lines wrap at the max.
- **Fill:** `tip`, with no border and no shadow.
- **Lines:** label in Meta coloured `tip-muted`; value in Heading
  (14/20 medium, tabular) coloured `tip-foreground`; up to two notes in
  Meta coloured `tip-muted`.
- **Hit testing:** pointer events pass through, so a tip that covers the
  Eyebrow never steals the hover.
- **Accessibility:** hidden. Its words are the chart's accessible value
  (§6).

| state | look |
|---|---|
| hidden | not in the tree (no datum) |
| shown | as above |
| hover, pressed, focused, disabled, selected | none: it is not interactive. The datum it describes shows hover or focus in the chart. |

### 3.2 `controls::person_row_detail` (new variant of `person_row`)

`person_row` grows a second line and a lines column. Its signature is
`(name, email, span: &str, count: &str, lines: Option<(u64, u64)>, share,
spoken, wide: bool, on_press)`.

- **Box:** 44 tall, `px 8`, `radius-md`, gap 12. The name (Body,
  truncating) sits over the span (Meta, truncating), with gap 0.
- **Lines:** with `None` (still counting), the lines column holds a
  `skeleton_bar(56)`. When `wide` is false, the lines join the span line
  instead.

| state | look |
|---|---|
| rest | no fill |
| hover | `secondary` fill, `INSTANT` |
| pressed | `input` fill, `PRESS` scale |
| focused (keyboard) | `focus_ring` |
| disabled | n/a (always pressable) |
| selected | n/a |

### 3.3 `controls::path_row` (new)

A 28 tall row (`size::LIST_ROW`), `px 8`, `radius-md`, gap 12. It has two
forms that share the box:

- **Path:** a two-tone path, `share_bar(share, 0)` at 120, the count and
  the lines.
- **Branch:** a glyph, the name, an avatar and the age.

Pressable rows are `base_button`s. A row with no press is a plain `view`
with no hover; it covers folders and deleted files.

| state | look |
|---|---|
| rest | no fill |
| hover | `secondary` fill, `INSTANT` (pressable rows only) |
| pressed | `input` fill, `PRESS` scale |
| focused | `focus_ring` |
| disabled | not pressable: no hover or press, text unchanged, a "deleted" Meta note for a gone file |
| selected | n/a |

### 3.4 Chart changes

**`charts::bar_chart`** takes a `Series`, either `Single(counts)` or
`Diverging { added, removed }`.

- It exposes each slot's element ref so the tip can anchor to it.
- It keeps one `datum: Signal<Option<usize>>` for both pointer and
  keyboard. Hover is unchanged: the datum's bar stays full and the others
  fall to 45 %. Diverging bars fade both halves together.
- Changing the series morphs the heights (§7).

**`charts::heatmap`** becomes focusable with a `datum: Signal<Option<(day,
hour)>>`.

- One invisible element per cell carries the tip's anchor (168 of them,
  `accessibility_elements_hidden`).
- The datum's cell is drawn with a 2 pt `foreground` outline. The outline
  sits outside the cell, in the 3 pt gap. Other cells are unchanged, so
  the heat still reads.
- With the keyboard, `focus_ring` goes round the grid. ← → move by hour,
  ↑ ↓ by day, and Home and End go to the row's 0:00 and 23:00.
  The first arrow starts at the busiest cell.

**`Icon::Insights`** (added in this change) is three column bars with no
axes, drawn in the app's 2 pt round stroke.

## 4. Tokens

- **Used:** `background`, `foreground`, `muted-foreground`, `secondary`,
  `input`, `border`, `ring`, `skeleton`, `added`, `deleted`, `lane-0`,
  `avatar-*`, `radius-md`, `radius-sm`.
- **Motion:** `INSTANT`, `FAST`, `BASE`, `SLOW`, `REVEAL_DELAY`,
  `PRESS`, `RISE`.
- **Type:** Hero, Heading, Body, Meta and Eyebrow.

**New** (added to `theme.json`, with accessors `t::tip()`,
`t::tip_foreground()` and `t::tip_muted()` in `src/ui/theme.rs`):

| token | light | dark | use |
|---|---|---|---|
| `tip` | `#1d1d20` | `#f7f7f9` | the datum tip's fill: the dock's inverse surface |
| `tip-foreground` | `#f4f4f6` | `#18181b` | the tip's value |
| `tip-muted` | `#a1a1aa` | `#52525b` | the tip's label and notes (≥ 4.5:1 on `tip` in both) |

The tip tokens hold the dock's values today, but they are separate tokens
so the tip can be tuned without moving the dock. There are no raw colours
outside `theme.json`.

## 5. States

### 5.1 The commit pass

| state | shows |
|---|---|
| first read under way | the existing skeleton after `REVEAL_DELAY` (now eight figure blocks and 16 bars) |
| another range or scope reading | the shown page at 60 % opacity until it lands (unchanged) |
| no commit, or none in the range | the existing empty states; the toolbar toggle is still selected |
| read failed | the existing error and Try again |

### 5.2 The lines pass

The lines pass runs after the commit pass, off the engine thread (§8).
These states apply to Lines added, Lines removed, Files changed, the
Lines chart, the contributors' lines column, Most changed and the tips'
lines note.

| state | shows |
|---|---|
| counting | the figure values are `skeleton_block(80, 24)`; Most changed shows 5 skeleton rows; the lines column shows skeleton bars; the Lines segment stays choosable and its chart is a skeleton of 16 diverging bars. Most changed's Meta line reads "Counting lines… 38 %", updated at most every 250 ms. Tips leave the lines note out. |
| counted | everything fills in at once with a `FAST` fade (no per-row churn) |
| failed | Most changed shows "Couldn't count lines" (Meta) with a `button("Try again", Ghost, Sm)`; the line figures show "–"; the commit numbers are untouched |
| a range already counted | at once, from the per-commit cache (§8); no skeleton |

### 5.3 Other states

| state | shows |
|---|---|
| no file changes in range (only merges) | Most changed: "No files changed in the last 30 days" (Meta) |
| one author | "One author by commits"; no Show all |
| many authors (382) | top 10, then Show all (capped at 200) |
| many files | top 10, Show 10 more up to 50 |
| long names and paths | names truncate at the end, paths at the head; branch names at the end; the tip wraps at 240 |
| huge numbers | figures group digits, compacting above 9,999,999 ("12.3 M"); rows compact above 9,999 ("412k") |
| no tags / no branches beyond HEAD | "No tags yet."; Stale "0"; Most recently active lists what there is |
| narrow page (< 560) | figures in two columns; lines fold into the span line; segments wrap under their Eyebrow |
| keyboard focus | see §6; the datum shown by the keyboard has the same outline and tip as by the pointer |

## 6. Keyboard and accessibility

### 6.1 Shortcuts

- ⇧⌘I, the toolbar toggle and View ▸ Insights all toggle the page.
- Escape first clears a chart's datum, hiding the tip. Otherwise it
  closes the page, as before.

### 6.2 Tab order

1. the toolbar's Insights and Search toggles (with the toolbar)
2. Close
3. Range segments
4. Branches segments
5. the Measure segments
6. the over-time chart
7. each contributor row, then Show all
8. the Group segments, each pressable path row, then Show 10 more
9. the heatmap
10. each branch row

Space and Return press.

### 6.3 Accessible names

- **Toolbar toggle:** its name is "Insights" and it exposes selected while
  the page shows. Its hint is "Insights (⇧⌘I)".
- **Charts:** they stay images named by their sentence. Their
  accessibility value is the datum's words, read in the tip's order
  ("Week of 3 Mar 2025, 31 commits, plus 1,204 minus 380 lines, most by
  Ann Lee, 12"). It is announced as the datum changes. The per-bar
  elements already over the bar chart keep their names. Each heatmap
  row's name is unchanged.
- **Figures:** a figure is read as one, for example "Lines added, 2,314,902" or
  "Merges, 540, 3 percent". While counting it reads "Lines added,
  counting".
- **Contributor rows:** "Ann Lee, 120 commits, 14 percent, plus 12,400
  minus 3,100 lines, from 4 Jan 2022 to 3 days ago. Show their commits".
- **Path rows:** "packages/frontend/src/checkout.tsx, 214 commits, plus
  12,000 minus 4,000 lines. Show its history". A folder or a deleted file
  is read as text, without "Show its history".
- **Branch rows:** "develop, current branch, last commit 3 days ago by
  Ann Lee. Show in history".
- **Segments:** each segment group is a radio group named "Measure",
  "Group", "Range" or "Branches".

## 7. Motion inventory

| change | tool | duration, easing | reduced motion |
|---|---|---|---|
| toolbar toggle selected / deselected | colour transition (`icon_frame`'s) | `INSTANT` | as is (colour only) |
| toolbar toggle pressed | `PRESS_ICON` scale | `INSTANT` | as is |
| page opens / closes | existing fade + panes' `glide` | `FAST` / `BASE` | fade lands at rest; glide skipped |
| bars on first show | existing `grow_bars` | `SLOW` ease-out | full height at once |
| Commits ↔ Lines | an `AnimatedValue` 0→1 interpolating each bar's top and bottom from the old series to the new (commit bars collapse to the baseline's middle as the halves grow) | `BASE` ease-in-out | the new series at once |
| segment chosen | colour transition (`word_segment`) | `BASE` | as is |
| datum tip appears | `motion::rise` (opacity 0→1, 4 pt up) | `FAST` ease-out | appears at rest |
| datum moves to another bar or cell | none: the tip re-anchors and its words change at once. It follows the pointer, and a tween would lag it | – | same |
| datum tip hides | opacity to 0 | `INSTANT` ease-out | removed at once |
| bar or cell under the datum | instant redraw (45 % fade of the others, the cell's outline) | none, it tracks the pointer | same |
| lines pass lands | the counted parts fade in from 0 (skeleton out, values in) | `FAST` ease-out | swapped at once |
| counting progress text | text change, no motion | – | – |
| Show all / Show 10 more / Show top 10 | `glide` of the column's layout; new rows `rise_after(i × STAGGER)` for the first 10 new rows, the rest at rest | `BASE`; `FAST` each, 40 ms apart | glide skipped; rows appear at rest |
| Files ↔ Folders | the list crossfades (old out, new `rise`) | `FAST` | swapped at once |
| row hover / press | colour transition, `PRESS` scale | `INSTANT` | as is |
| skeletons | `skeleton()`'s breath after `REVEAL_DELAY` | 1 s each way | still at 70 % |
| reading another key | existing 60 % opacity | `FAST` | as is |

## 8. Data and performance (what the design needs)

Measured on crepe (17,201 commits on develop, 540 merges):
`git log --numstat` over all of HEAD takes 11.5 s, and over 90 days
4.4 s. The commit pass stays at about 0.1 to 0.3 s. So the page never
waits for lines.

- **The commit pass** (`stats::read`, as now) adds a few fields to its
  format:
  - `%H`, to join with lines
  - `%P`, whose parent count gives the merges
  - each bucket's and each heat cell's top author (counts per author per
    bucket, of which only the top is kept)
  - each author's first and latest local date

  It lands first, and the page shows from it.
- **Branches and tags** come from one cheap `git for-each-ref
  --format=%(objectname)%09%(committerdate:unix)%09%(authoremail)
  refs/heads refs/tags`. It is read with the commit pass and cached on the
  snapshot's refs.
- **The lines pass** runs after the commit pass lands, in `blocking`,
  never on the engine thread.
  - It takes the range's non-merge `%H`s that are not yet in the
    session's per-commit cache. It feeds them newest first to `git log
    --no-walk=unsorted --stdin --numstat --no-renames --format=%x1e%H`.
  - It parses as it streams, putting each commit's `(path id, added,
    removed)` list into the cache, which is keyed by sha and immutable,
    with paths interned. Every 250 ms it publishes progress
    (`counted / needed`).
  - When it ends, the range's lines aggregates are built from the cache
    in Rust and land in one batch.
  - A newer key or closing the page stops the git process (`Stop`). What
    was parsed stays cached, so the next pass reads only what is missing.
    Switching All time → 90 days after a full count is therefore
    immediate, and a new commit costs one commit's numstat.
  - It uses the generation rule of the commit pass: only the newest
    generation lands.
- **Pointer tracking** only writes the datum signal when the index
  changes (as `bar_chart` does now). The tip's words are built from
  aggregates already in memory, never read from git.

## 9. Acceptance criteria

- [ ] The toolbar's trailing end shows two 28 pt toggles, 4 apart:
      Insights (three bars), then Search in the corner. Insights' hint
      reads "Insights (⇧⌘I)".
- [ ] Pressing Insights opens the page and selects the toggle (a
      `secondary` fill with a foreground glyph). Pressing again closes it
      and the toggle returns to rest. ⇧⌘I and View ▸ Insights select and
      deselect it the same way.
- [ ] The totals are two rows of four figures: Commits, Contributors,
      Lines added (+ in green), Lines removed (− in red) / First commit,
      Latest commit, Merges ("Merges · 3 %"), Files changed. The numbers
      are Hero light over Meta labels. Branches and tags no longer appear
      among the totals.
- [ ] Over time has Commits | Lines segments right of its Eyebrow, and
      the Eyebrow reads COMMITS OVER TIME or LINES OVER TIME. Lines shows
      green bars up and red bars down from a middle hairline.
- [ ] Hovering a bar shows a tip above the chart, centred on the bar:
      dark in light mode and light in dark mode. It is flat, with no
      border and no shadow, and reads date, value, lines and top author.
      The other bars fade to 45 %.
- [ ] Hovering a heatmap cell outlines it in 2 pt foreground and shows a
      tip above it ("Tuesdays, 14:00–15:00", "212 commits", share, top
      author).
- [ ] Tabbing into the bar chart and pressing → shows the same tip and
      emphasis as hovering. Arrows move it, and Escape clears it. The
      same holds for the heatmap with ← → ↑ ↓.
- [ ] Contributor rows are 44 pt with two lines (name over "first –
      latest"), with a share bar, the count and "+412k −88k" (signs
      coloured). Show all expands the list.
- [ ] Most changed lists files with the folder muted and the name in
      foreground, truncated from the head. Each row has a `lane-0` share
      bar, "N commits" and lines. Files | Folders switches the grouping,
      and pressing a file opens its File History.
- [ ] Branches and tags shows Local, Remote, Tags and Stale figures, the
      latest tag sentence, and five recently active branches with HEAD's
      in Heading. A press reveals the branch tip in the history.
- [ ] On crepe, All time: the commit numbers, bars, heatmap and
      contributors show within a fraction of a second. The line figures,
      Most changed and lines columns show skeletons with "Counting
      lines… N %", and the window scrolls, hovers and switches ranges
      while counting. Lines fill in together at the end. Switching to
      90 days after a full count shows lines at once.
- [ ] Narrow window (page < 560): figures in two columns, lines folded
      into the contributors' Meta line, and nothing clipped.
- [ ] Light and dark: flat fills only, no gradient or shadow, the
      hairline only under the toolbar and the page header, and the single
      accent (`primary`/`ring`) used only for selection and focus.
- [ ] Reduced motion: no rise on the tip, no bar morph, no glide. Every
      state lands at once.
