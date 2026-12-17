# Insights: a repository's commit statistics

The shown repository's history in numbers: how much, by whom, when. The
page takes the history's place (as the file view does); the sidebar and
the side pane stay. Code: `src/stats.rs` (the pass and its aggregates),
`src/store/insights.rs` (state, reads, cache), `src/shell/insights.rs`
(the page), `src/ui/charts.rs` and `src/ui/controls.rs` (`word_segment`,
`segments`, `figure`, `person_row`, `skeleton_block`).

## 1. Goal

See at a glance how active a repository is and who works on it, over a
chosen range, and go from a person to their commits in one press.

## 2. Opening and closing

| from | how |
|---|---|
| the dock | More ▸ Insights (⇧⌘I shown beside it) |
| the menu bar | View ▸ Insights, ⇧⌘I (a second ⇧⌘I closes it) |
| the palette | ⌘K lists it with the menu's commands |

Opening it closes a diff or the file view shown in the middle; a diff or
the file view opened from the side pane closes it in turn. Close (×, the
header's last control) and Escape (first in `Store::step_back`, after a
dialog) bring the history back with the keyboard in it. Reopened in the
session, it shows the range and scope it was left with, at once (cached).

## 3. Layout

Two bands, then a scrolled column at most 880 wide, 12 pt from the pane's
leading edge (the header's own inset, so the name, choosers and figures
share one edge), its end clear of the floating dock.

1. **Name band** (`PANE_HEADER`, 40): the repository's name in Title
   (truncating), "Insights" in Meta after it on the baseline; Close at the
   trailing edge.
2. **Chooser band**: two segment groups 16 apart (wrapping under each
   other when narrow), then the pane's one hairline:
   - Range: All time · 1 year · 90 days · 30 days.
   - Branches: Current branch · All branches.
3. **Totals**: six figures in three columns, Commits · Contributors ·
   Branches over First commit · Latest commit · Tags. Each a number in
   Hero (24 light, tabular) over its label in Meta. Branches and tags are
   the snapshot's (local branches; tags), not the range's.
4. **COMMITS OVER TIME** (Eyebrow), a Meta line, then the bar chart, 160
   tall across the column. One bar a week, or a month when the span is
   over 366 days (All time on an older repository); empty weeks are
   bars of nothing, so time reads evenly. The Meta line says the chart in
   a sentence ("412 commits over 53 weeks; the busiest was the week of
   3 Mar 2025, with 31.") and, while the pointer is over a bar, that bar
   ("Week of 3 Mar 2025: 12 commits").
5. **TOP CONTRIBUTORS**, a Meta line ("The 10 with the most commits, of
   382"), then up to ten `person_row`s 36 tall: solid avatar (24), name
   (Body), a 160 share bar in the avatar's lane colour on `secondary`,
   the count (Meta, tabular, right-aligned, 64).
6. **ACTIVITY**, a Meta line ("By weekday and hour, in each author's
   local time"), then a 7 × 24 heatmap: 16 pt cells 3 apart, Mon…Sun in
   Meta before the rows, 0:00 6:00 12:00 18:00 in Meta under them.
7. A Meta footnote: authors are merged by e-mail, after the repository's `.mailmap`.

Spacing: 36 between sections, 12 inside a section, 20 between the rows
of figures.

## 4. Components and tokens

- `word_segment` (new): `segment` without a glyph. SM (24), `radius-md`;
  rest: muted text; hover: foreground text; selected: `secondary` fill
  and foreground text, washing in over `BASE`; focus: the focus ring;
  `selected` state for screen readers. `segments` groups them as a radio
  group with a name ("Range", "Branches").
- `figure` (new), `person_row` (new: rest none, hover `secondary`,
  pressed `input` and `PRESS` scale, focus ring), `skeleton_block` (new:
  a skeleton bar of any height), `empty_state`, `icon_button`, `skeleton`.
- `charts::bar_chart`, `charts::heatmap`, `charts::share_bar` (new).
- Colour: the series is the shown repository's accent (`primary`, docs/design/repo-accent-and-sidebar-width.md); the hovered bar stays full while the
  others fall to 45 %; heatmap cells are that accent from 15 % (one commit)
  to 100 % (the busiest cell) along a square root of the count, so quiet
  hours still stand off empty ones, an empty cell `secondary`; an author's share
  bar uses the author's lane (`hue_of(email)`, the avatar's), a path's
  (Most changed) the accent; the baseline is
  `border`. No new token. No gradient, no shadow.

## 5. Data

One `git log --use-mailmap --format=%aN%x1f%aE%x1f%at%x1f%ad
--date=format:'%Y-%m-%d %u %H' [--since=@<ts>] (HEAD | --all) --` per
(tip, range, scope), off the engine thread (`blocking`), aggregated by
`stats::aggregate`:

- Authors are merged by e-mail (case aside) after `.mailmap`, named by
  their newest commit; most commits first, a tie by name.
- Weeks start on Monday; months on the 1st; both from the author's local
  date (`%ad`), so a commit at 23:30 in Tokyo counts on its own day.
- The heatmap counts the author's local weekday (`%u`) and hour.
- A range drops commits older than its start (`--since`, and again in
  Rust) and runs its bars to today.
- The tip: HEAD's commit (Current branch), or every ref's target (All
  branches). The key (tip, range, scope) caches the result for the
  session; a commit, checkout or fetch makes a new key, read when the page
  shows.
- A newer read stops the older one's git (`Stop`) and takes a new
  generation; only the newest generation's result lands, as the history
  search's runs (specs/HistorySearch.tla's pattern). A read that fails
  shows its first line with Try again.
- A repository with no commit has empty statistics (no error).

Measured (release, `cargo run --release --example insights --
../open-webui`, 8,326 commits on HEAD, 382 authors, 16 monthly bars):
median 76 ms for All time on the current branch, 82 ms on all branches;
the limited ranges 24–31 ms. The budget is 300 ms.

## 6. States

| state | shows |
|---|---|
| first read under way | after `REVEAL_DELAY`, a breathing skeleton: six figure blocks and 16 bars |
| another range or scope reading | the shown statistics at 60 % opacity (fading over `FAST`) until the new ones land |
| no commit at all | "No commits yet" (Title), "Statistics show once the repository has a commit." |
| none in the range | "No commits in the last 30 days", "Choose a longer range to see more." |
| read failed | "Couldn't read the statistics", git's line, Try again |
| one author | "One author by commits" |
| many authors | the top ten, the Meta line saying of how many |
| long name | truncates (Title in the header, Body in a row) |

## 7. Keyboard and accessibility

- ⇧⌘I toggles; Escape closes; Close has the keyboard as the page opens.
- Tab: Close, the range segments, the scope segments, the bar chart,
  then each contributor row; Space or Return presses. In the bar chart ←
  and → (Home, End) step the readout from bar to bar.
- Each chooser is a radio group whose segments say their selected state.
- Figures are read as one ("Commits, 8,123").
- The bar chart is an image named by its sentence ("Commits over time.
  …"), with one element per bar over it naming its week or month and
  count; the heatmap is an image named by its sentence ("Activity by
  weekday and hour. Most commits are made on Tuesdays at 14:00, …"), each
  day's label naming that day's commits, its busiest hour, then each hour
  with commits and its count ("Mon: 12 commits, most at 9:00 (4). 9:00 4,
  10:00 3, …").
- A contributor row is a button: "Ann Lee, 120 commits, 14 percent. Show
  their commits". Pressing it closes the page and opens the history's
  search with the author chip set to them (and the branch chip to the
  page's scope). The chip shows their name and matches their e-mail, the
  identity the page merged them by, so the history counts as many commits
  as the row.

## 8. Motion inventory

| change | tool | duration, easing | reduced motion |
|---|---|---|---|
| page opens | `motion::fade` entrance, and the panes' `glide` | `FAST` ease-out; glide `BASE` | the fade lands at rest (nsh), the glide is skipped (`glide`) |
| bars on first show | an `AnimatedValue` scaling the canvas's bars from the baseline (0 → 1) | `SLOW` ease-out, once per opening | drawn at full height |
| segment chosen | colour transition | `BASE` | none needed (a colour change) |
| reading another key | opacity transition to 60 % and back | `FAST` | as is (opacity only) |
| skeleton | `skeleton()`'s breath after `REVEAL_DELAY` | 1 s each way | still at 70 % |
| bar hovered | instant redraw (pointer tracking) | none: it follows the pointer | same |
| row hover / press | colour transition, `PRESS` scale | `INSTANT` | as the other rows |

## 9. Acceptance criteria

- [ ] More ▸ Insights, View ▸ Insights, ⇧⌘I and the palette open it; ×
      and Escape close it to the history.
- [ ] The header names the repository; both choosers show their choice.
- [ ] Totals: commits, contributors, first and latest dates, branches and
      tags, numbers in Hero over Meta labels, three columns.
- [ ] Bars by week (by month over a year), in the repository's accent, rising once;
      hovering a bar says its week and count in the line above.
- [ ] Top ten contributors with avatar, name, share bar and count; a
      press opens the history filtered to that author.
- [ ] A 7 × 24 heatmap in the authors' local time.
- [ ] Skeleton while the first read runs; the empty states read plainly.
- [ ] Every chart has its sentence and numbers in the accessibility tree.
- [ ] Flat in light and dark: no shadow, no gradient, hairline only under
      the header.
