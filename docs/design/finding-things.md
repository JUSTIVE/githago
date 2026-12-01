# Finding things: ⌘K, keys in the history, search and filters, file history and blame

`docs/quality.md` G6, C4, A16 and C5 (order of work, item 6). Four changes
that share the history list and one new kind of surface, the window overlay:

1. **G6, the command palette (⌘K)**: one field over everything the user can
   name: menu commands (from `src/commands.rs`, enabled state respected,
   shortcuts shown), open repositories (switch tab), local and remote branches
   (check out) and recent commits by summary or sha (select in history).
2. **C4, the keyboard in the history**: ↑ ↓, ⇞ ⇟, Home and End move the
   selection and keep it in view, across the page boundary of a paged history.
   ↩ goes into the commit's details. Space opens and closes its diff.
3. **A16 and C5, search and filters**: the toolbar's Search button (disabled
   today) and ⌘F open a search band at the top of the history. It searches
   message, author, sha prefix or path, off the engine thread, cancelled as
   the user types. Two filter chips set the branch scope and the author.
   Results show in the same list, with a count and an empty state.
4. **A16, file history and blame**: from a file's menu (in Changes, in a
   commit's file list, on the diff header), **File history** lists the commits
   that touched the file, following renames. Selecting one shows that commit's
   diff of the file. **Blame** shows the file with each line's commit, author
   and age in a gutter. Pressing a line's commit selects it in the history.

The display is locked for this change. No screenshots were taken for the brief,
and the design review works from code. Section 8 lists what to check on screen
later. Those checks are never blockers or major findings.

## 1. Goal

**Palette.** Reach anything by name without the pointer. The user presses ⌘K,
types `pul`, and ↩ pulls. They type `feat log` and ↩ checks out
`feature/login`, or `webui` and ↩ shows that tab, or `a1b2c3` or `fix cache`
and ↩ selects that commit in the history. Esc leaves, and the keyboard is back
where it was.

**Keys in the history.** Read the history from the keyboard. With the history
focused, ↓ walks down commit by commit and the details follow. ⇟ moves a page.
At the last loaded commit, ↓ loads the next page and keeps going. ↩ moves into
the commit's files, and Space shows the commit's diff, then hides it again.

**Search and filters.** Find the commit the user half remembers. ⌘F, type
`cache`, and the history shows only commits whose message mentions it, with
"14 commits" beside the filters. Change *Message* to *Author*, *Sha* or *Path*
to search there instead. Set **Current branch** or an author to narrow the
list without typing. Esc clears the search, then closes the band, and the
selected commit stays selected in the full history.

**File history and blame.** Answer "when did this file change, and who wrote
this line?". The user right-clicks `src/store.rs` (in Changes, in a commit's
files, or on the diff's header) and chooses **File history**. The right pane
lists the 212 commits that touched it, including those from before it was
renamed. Each one selected shows that commit's diff of the file in the middle.
**Blame** (the segment beside History, or ⇧⌘B) shows the file at that commit,
with a gutter naming the commit, author and age of every run of lines.
Pressing a run's commit selects it in the history.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | No new pane or permanent chrome. The palette is one field and a list over the window. It appears with the field already focused and leaves in 180 ms. The search band exists only while searching. File history and blame reuse the middle and right panes the diff and details already occupy. Nothing waits: the palette's matching is in-process over data the window already holds. A search keeps the previous results on screen until the new ones land, never a blank list. Git runs off the engine thread, and a superseded search's git is killed. Arrow keys scroll the history at once, not with an eased scroll that trails a held key. |
| 2. Celebrate typography | The palette's query is set in **Title** (18 light), the largest live text in the window. What the user types is the subject. Matches are shown in the accent's ink inside the label, not with boxes or pills. Results are told apart by type alone: label in Body, where it lives (menu, remote, sha and date) in Meta, the shortcut in Meta. Group headings are Eyebrow. The blame gutter is three columns of Mono and Meta with no fills or rules. A run's commit is named once, on its first line, so the rest of the gutter is quiet. The ramp is unchanged. |
| 3. Alive in motion | The palette drops 8 pt into place from 0.97 while the scrim fades, and leaves faster. The search band glides the history down when it opens and up when it closes. The highlight and the history's selection wash in. File history enters from the trailing edge, as the diff does, and the History/Blame switch cross-fades. Results that land, counts that change and blame lines play nothing: that is data, not the user moving something. Reduced motion makes all of it instant (section 7). |
| 4. Content, not chrome | Search results are the history list itself, with the same rows, chips, avatars and ids. A message match is lit in the summary and a sha match in the id. File history puts the file's diff in the middle and its commits on the right, the layout the user already knows from the details. Blame is the file's text with a narrow gutter. The palette has no footer, tabs or "tips": its rows say what ↩ will do. |
| 5. Authentically digital | Flat fills only: `popover` for the palette card, `selection` for the highlight, the selected row and the selected commit's blame runs, `secondary` for a filter chip that is set, `muted` for hover. The scrim is the prompt's (`background` at 0.55). No shadows or gradients, and the palette card is edged by the existing 1 pt `border`, as the dialog card is. One accent: matched characters take `primary`'s ink. **No new colour**: `theme.json` is unchanged. |

## 2. Layout

The window's frame keeps its sizes: rail (184), toolbar (52), sidebar (236),
history or diff (flex, 660 at the default 1440 width), right pane (360).

### The palette (`ui::controls::palette`, an overlay over the whole window)

```
window (rail included)
 ┌──────────────────────────────────────────────────────────┐
 │ scrim: background at 0.55, full window                     │
 │            top = TOOLBAR_H + 24 = 76                       │
 │        ┌───────────── 560 ──────────────┐                  │
 │        │ 16 ⌕16 12 Query in Title…       │ 52 field band    │
 │        │ 16 COMMANDS                     │ 28 group header  │
 │        │ 6 ▕10 ⎇ 12 Pull  Repository   ⇧⌘P 10▏6 │ 32 row  │
 │        │ …                                │                 │
 │        └─────────────────────────────────┘ max 480 tall     │
 └──────────────────────────────────────────────────────────┘
```

- **Card.** `w = min(560, window − 48)`, horizontally centred on the window
  (rail included: it covers the whole window). Top edge 76 pt from the window's
  top, which is the toolbar's bottom plus 24, so the toolbar's title stays
  readable through the scrim. Height hugs the content, at most
  `min(480, window height − 76 − 48)`. The list scrolls inside it. Fill
  `popover`, 1 pt `border`, radius `radius-lg` (10), clipped. This is the
  prompt card's surface, so the window has one overlay look.
- **Field band**, 52 tall: the content spine is 16 pt from the card's edge.
  `Icon::Search` 16 pt in `muted_foreground`, 12 pt, then the input, flex, set
  in `Type::Title` (18 light) with no fill and no border: the card is the
  frame. The placeholder is "Search commands, branches, commits…", in
  `muted_foreground`. There is no rule under the band; the first group header's
  4 pt top space separates them.
- **List.** `pb(6)`. Rows are inset 6 pt each side (`mx(6)`), so a row's fill
  sits inside the card's 10 pt corners. Their radius is `radius-sm` (4), which
  is concentric: 10 − 6 ≈ 4.
- **Group header**, 28 tall: `Type::Eyebrow` on the 16 pt spine, `pt(4)`.
  Headings: `RECENT`, `COMMANDS`, `REPOSITORIES`, `BRANCHES`, `COMMITS`,
  `HISTORY`.
- **Row**, 32 tall (`t::ROW_H`), `px(10)` inside its 6 pt inset, so its
  content starts on the same 16 pt spine as the field's glyph:

```
| 6 | 10 |glyph 16| 12 |Label (Body, matches in primary)| 8 |detail (Meta)|  flex  |trailing (Meta)| 10 | 6 |
```

  - Glyph slot 16 × 16, always present, so labels line up whether or not a
    glyph is drawn: `size::GLYPH_SM` (14) centred in it.
  - Label `Type::Body`, `foreground`, one line, truncating at its end. It
    shrinks only after the detail has gone to zero.
  - Detail `Type::Meta`, truncating first. A sha in it is `Type::Mono`.
  - Trailing `Type::Meta`, tabular, never truncating: a command's shortcut
    (`⇧⌘P`, written as `keymap.label` gives it, with no keycap boxes). On the
    **highlighted** row of a repository, branch or commit, the verb ↩ will
    perform: `Show`, `Check out`, `Select`, `Search`. Other rows have no
    trailing text.

What each kind of row shows:

| Group | Glyph | Label | Detail | Trailing | ↩ does |
|---|---|---|---|---|---|
| COMMANDS | none (slot kept) | the menu item's label, as the menu bar shows it now (`Pull (rebase)`, `Undo commit “Fix it”`) | its menu: `Repository` | shortcut | runs `menu_bar::run(command)` |
| REPOSITORIES | `monogram(name, 16)` | repository name | its branch; `shown` for the current tab | `⌘2` (its tab key), or `Show` while highlighted | shows the tab (leaving Settings) |
| BRANCHES | `Icon::Branch` (local), `Icon::Cloud` (remote) | branch name | `current` (HEAD's); `↑2 ↓5`; the remote's name | `Check out` while highlighted | checks it out (a remote one: its local tracking branch, created if missing) |
| COMMITS | `Icon::Commit` | commit summary | `a1b2c3d · 2026-11-30` (sha in Mono) | `Select` while highlighted | selects and reveals it in the history (closing a diff or file view) |
| HISTORY | `Icon::Search` | `Search history for “cache”` | none | `⌘F` | opens the search band with that query |
| RECENT | as its kind | as its kind | as its kind | as its kind | as its kind |

### History search band (`shell/history.rs`, top of the history pane)

```
history pane (flex)
| 12 |[Message ▾]| 8 |[⌕ cache…………………………… ⊗]| 8 |[✕]| 12 |     row 1: 28
| 12 |[All branches ▾]| 4 |[Anyone ▾]|   flex   |14 commits| 12 |      row 2: 24
(WIP row hidden while a query or author is set)
commit rows…
```

- Band: `px_3` (the panes' 12 pt spine), `pt_2`, `pb_2`, `gap_2` between rows,
  so it is 8 + 28 + 8 + 24 + 8 = **76 pt** tall. Fill `background`, the same as
  the list. There is no rule under it: the field's `secondary` fill and the
  8 pt below are the separation, and the only hairlines stay between panes.
- **Row 1** (`items_center`, `gap_2`):
  - **Scope chip** (`filter_chip`, SM 24): `Message ▾`, `Author ▾`, `Sha ▾`,
    `Path ▾`. It is never "set": it qualifies the query rather than filtering
    by itself, so it always rests quiet.
  - **Field** (`search_field`, MD 28, flex, `min_w(120)`). Its placeholder
    follows the scope: `Search messages`, `Search authors`, `Commit sha, 4 or
    more characters`, `Path, like src/store.rs`.
  - **Close** `icon_button(Icon::Close, "Close search")`, SM 24, at the
    trailing edge.
- **Row 2** (`items_center`, `gap_1`, `flex_wrap`):
  - **Branch chip**: `All branches` (rest), `Local branches` (set, hides
    remote-only commits), `Current branch` (set).
  - **Author chip**: `Anyone` (rest), or the chosen author's name (set).
  - Flex.
  - **Count** `Type::Meta`, tabular, never truncating: `14 commits`, `1
    commit`, `2000+ commits` until the count lands, `Searching…` (only once a
    search has run 150 ms, `after_delay`), `No commits`.
- At the narrowest middle pane (about 220 pt with the window at 1000) row 1
  keeps scope, field (shrinking to 120) and close, and row 2 wraps its chips
  onto a second line before the count truncates. The band then grows; it
  never clips.

**Rows while searching.** They keep the history row's columns and sizes
(`ROW_H` 32, the author, date and id columns) with two differences:

- **Graph column.** When the listed commits are *closed under their parents*
  (a branch scope only, with no query and no author), the real graph is
  computed over them and drawn as usual. When the commits are *limited* (any
  query, an author, a path), parentage between rows is not real, so the column
  narrows to one lane (`g::width(1)`, 32 pt). Each row draws only its mark:
  a disc in `lane(0)`, a ring for a merge, and HEAD's ring as always. No lines
  join them. Ref chips sit after the column as usual.
- **Match lit.** In Message scope the first match in the summary is drawn in
  `primary` ink, with the same weight so nothing reflows. In Sha scope the
  matched prefix of the short id is drawn in `foreground` (the id is
  otherwise `muted_foreground` Mono). Author and Path scopes light nothing,
  because the match is not in a visible string.

### File history and blame (middle and right panes)

A file view replaces the middle pane (where the diff goes) and the right pane
(where the details go). The sidebar stays.

```
| sidebar 236 | middle: header 40 + diff or blame (flex) | right: FILE HISTORY (360) |
```

**Middle header** (`pane_header(true)`, 40, as the diff's):

```
| 12 |[←]| 8 |src/ (Body muted) store.rs (Heading)| 8 |Meta origin|  flex  |[History|Blame]| 8 |[⋯]| 12 |
```

- `[←]` `icon_button(Icon::Back, "Back to history")`.
- Origin Meta: History mode reads `Commit a1b2c3d`, or `Commit a1b2c3d ·
  was src/state.rs` when the file had another name in that commit. Blame mode
  reads `At a1b2c3d` (the commit selected on the right), or `At HEAD`.
- Segments: `segment(Icon::Clock, "History", …)` and
  `segment(Icon::List, "Blame", …)`, the diff's Unified/Split control.
- `[⋯]` is the file menu (below).
- History mode: the body is the diff pane's body, `diff_view` of
  `DiffSource::Commit { id, parent, path: Some(path_at_that_commit) }`, with
  Unified/Split kept in the same header (it sits before History/Blame).

**Right pane, `FILE HISTORY`** (360, `border_l_1`, as the details):

- `pane_header(false)`: `icon_button(Icon::Close, "Close file history")`, 8,
  `Type::Eyebrow("FILE HISTORY")`, 6, the count in Meta (`212`).
- Then a `virtual_list` of **`commit_line` rows**, 44 tall:

```
| 12 |avatar 20| 8 |Summary (Body, truncates)                    |  12 |
|    |         |   |a1b2c3d (Mono) · Ben Ito · 2026-11-30 (Meta)  |     |
```

  - Line 1 is the summary in `Type::Body`. Line 2 is Meta, with the sha in
    Mono and truncating at its end. A rename shows on line 2 as `· renamed
    from src/state.rs`.
  - `gap(2)` between the lines, vertically centred in 44.
  - The 20 pt avatar is `Tone::Tint`, as in the history, centred on the
    two-line block.

**Blame body** (`blame_line` rows in a `virtual_list`, 20 tall, `size::DIFF_LINE`):

```
| 12 |sha 56 (Mono)| 8 |author 96 (Meta, truncates)| 8 |age 36 (Meta, right)| 12 |line no. 40 (Mono, right)| 12 |code (Mono, foreground)…
 └────────────── gutter 240, pinned ──────────────┘                         └─ scrolls horizontally ─┘
```

- The gutter is 12 + 56 + 8 + 96 + 8 + 36 + 12 = 228 pt, with the 12 pt gap
  to the line numbers making 240. It is pinned while the code column scrolls
  horizontally. Code never wraps, because wrapped code misleads.
- **Runs.** Consecutive lines from one commit form a run. Only a run's first
  line shows the sha, author and age. The other lines of the run have an empty
  gutter, so a long run reads as one block without a rule.
- A run's first line is a button over the whole gutter width (`blame_run`
  part): hover is a `muted` wash over the gutter cells of *every* line of the
  run. Pressing it selects the commit in the history (section 5).
- **The selected commit's lines**: the runs of the commit selected on the right
  take the `selection` fill across their gutter cells, so selecting a commit in
  FILE HISTORY shows at a glance which lines it still owns.
- Code: `Type::Mono` in `foreground` (not muted, because it is what is read),
  line numbers Mono `muted_foreground`. Tab stops follow the diff's.
- Age: `now`, `5m`, `3h`, `2d`, `3w`, `4mo`, `2y`, made by one tested function.

### The file menu (native, `popup_menu_at`)

From a change row in Changes (right-click, ⌃↩), a file row in a commit's
details (right-click, ⌃↩), and the diff header's new `[⋯]`
(`icon_button(Icon::More, "More actions for store.rs")`, SM, before the
trailing actions). The order is:

```
File History          ⇧⌘H
Blame                 ⇧⌘B
──────────
Open in Editor
Copy Path
```

- For an untracked or newly added file (never committed), File History and
  Blame read `File History · not committed yet` and `Blame · not committed
  yet`, disabled. A menu item has no tooltip, so the reason is in its words,
  as Push's is.
- A conflicted file's existing resolve menu gains the same four items after a
  separator.

### Toolbar

The Search button becomes live. It is `tool_toggle(Icon::Search, "Search
history", open, …)`, holding the `secondary` fill while the band is open, with
the tooltip `Search history (⌘F)`. There is no new button and no geometry
change.

## 3. Components

Existing controls used: `button`, `glyph_button`, `icon_button`,
`icon_button_bound`, `segment`, `flat_input`, `field_error`, `selection_fill`,
`focus_ring`, `focus_ring_inset`, `glide`, `hint` / `with_hint`, `avatar_bound`,
`monogram`, `ref_chip`, `empty_state`, `empty_row`, `after_delay`, `skeleton`,
`skeleton_bar`, `section_header`-style Eyebrow headings, and `pane_header` (shell).
The prompt's overlay layer pattern (`shell/prompt.rs`: scrim plus card,
`PromptMotion`) is the model for the palette's layer.

New controls in `src/ui/controls.rs`, each with every state:

### `palette(query, items, rows, on_choose, on_close)` (new)

The card, field and list, on `nsh_base::Command` with **`filterable(false)`**:
the app answers the query (fuzzy, section 9), and `Command` gives the keyboard
model, virtualization, highlight projection and listbox semantics. Feature code
passes `CommandItem`s (id, label, group, shortcut, disabled, checked) and a
side table of `(match ranges, detail, glyph)` by id that `renderItem` reads.

| State | Look |
|---|---|
| Field rest | Title-size text in `foreground`, placeholder `muted_foreground`, caret `primary`. No fill and no ring: the field is the only control in the card and always has the keyboard. |
| Row rest | No fill. Label `foreground`, detail and trailing `muted_foreground`. |
| Row highlighted (keyboard or pointer; `Command` projects it as `focus:`) | `selection` fill, washing in (`transition_colors`, `INSTANT`). The trailing verb appears. No ring: the highlight *is* the focus indicator, and the keyboard stays in the field. |
| Row hover | Moving the pointer highlights the row (Command's behaviour), so hover and highlight are one look. There is no separate wash, which avoids a doubled fill. |
| Row pressed | `secondary` fill (deeper than `selection`'s tint in both appearances), with no scale: rows deepen, they do not shrink. |
| Row disabled | Label, detail and shortcut `muted_foreground` at 0.6 opacity. The keys pass over it, a press does nothing, and screen readers hear "dimmed". A disabled command stays listed so the user learns it exists. |
| Row checked (the shown tab) | Detail reads `shown`; there is no checkmark glyph. |
| Group header | `Type::Eyebrow`, not focusable, read as a group label. |
| Empty | Shown when no item matches. A 64 pt block on the 16 pt spine: `Type::Body` in `muted_foreground`, `No matches for “xyz”`. The HISTORY row (`Search history for “xyz”`) is still listed under it, so there is always one thing to do. |
| Loading | None. Everything matched is in memory. The sha lookup row (section 5) appears when its answer comes back. |

### `search_field(placeholder, value, on_submit)` (new; `flat_input` variant)

`flat_input`'s look (MD 28, `secondary` fill, `ring` border and `background`
fill while focused) with a leading `Icon::Search` 14 pt in `muted_foreground`
(`pl(28)`, the glyph at 8) and a trailing clear button
(`icon_button(Icon::Close, "Clear search")`, 12 pt glyph in a 20 pt square,
2 pt from the field's end), shown only while the value is not empty.

| State | Look |
|---|---|
| Rest | `secondary` fill, glyph muted. |
| Hover | Unchanged: a field is not a button. The pointer is the I-beam. |
| Focused | `ring` 1 pt border, `background` fill (`flat_input`'s), glyph `foreground`. |
| Disabled | Never: the band only exists while it can search. |
| Invalid (Sha scope with non-hex characters, or fewer than 4) | Unchanged frame. Under the band, `field_error` says `A sha is 4 to 40 characters 0–9 and a–f` once something is typed. No search runs. |

### `filter_chip(label, set, open, on_press)` (new)

A SM button that opens a menu: the label, 4 pt, `Icon::ChevronDown` 12 pt.
`h(24)`, `px(8)`, `gap_1`, `radius::md()`, `text_sm`, `FontWeight::NORMAL`.

| State | Look |
|---|---|
| Rest (default value: `All branches`, `Anyone`, and the scope chip always) | No fill, `muted_foreground` text and chevron. |
| Set (a non-default value) | `secondary` fill, `foreground` text: the one cue that a filter narrows the list. |
| Hover | Rest gets the `secondary` wash and `foreground` text. Set goes to `input`. `transition_colors`, `INSTANT`. |
| Pressed | `input` fill, scale `motion::PRESS` (0.97, soft settle). |
| Open (its menu is up) | Holds the pressed fill (`input`) until the menu closes. |
| Focused | `focus_ring` (outline 2, `ring`). |
| Disabled | 0.35 opacity, no hover or press (while the repository has not been read). |

The accessible name is `"<what>: <value>"` (`Branches: Current branch`), role
button, `expanded` while its menu is open.

### `tool_toggle(glyph, label, selected, on_press)` (new; `icon_frame` variant)

The toolbar's MD icon button, with a selected look: `secondary` fill and
`foreground` glyph while `selected` (hover over it keeps the fill, press scales
to `PRESS_ICON`). It exposes `selected` to screen readers. Rest, hover,
pressed, focused and disabled are `icon_frame`'s.

### `matched_text(text, ranges, ty)` (new)

A `Text` in role `ty` whose `ranges` (byte ranges, sorted and disjoint) are
nested spans in `primary` ink, with no change of weight, so typing never
reflows the row. It is used by palette labels and by the search results'
summary and id. Screen readers hear the plain text. Under `Type::Mono` the lit
range takes `foreground` instead of `primary` (the sha case), because a lit
prefix in the accent would look like a link.

### `commit_line(summary, meta, initials, hue, selected, focused, on_press)` (new)

The two-line 44 pt row of FILE HISTORY (section 2).

| State | Look |
|---|---|
| Rest | No fill. |
| Hover | `muted`, `INSTANT`. |
| Pressed | `secondary`. |
| Selected | `selection_fill`, washing in (`FAST`), with the inset ring while the list has the keyboard (`selection_fill`'s `focused`). |
| Focused | One Tab stop for the list (as the history). The ring is the selection's inset ring. |
| Disabled | n/a. |

### `blame_line(…)` and its run button (new)

One 20 pt line of the blame (section 2). The run button on a run's first line:

| State | Look |
|---|---|
| Rest | No fill. Sha Mono `muted_foreground`, author and age Meta. |
| Hover | `muted` wash on the gutter cells of every line in the run (the run's lines read one shared `hovered_run` signal). |
| Pressed | `secondary` on the same cells. |
| Focused (keyboard, ↑ ↓ move by run) | `focus_ring_inset` around the run's gutter (first to last line). |
| Selected (its commit is selected in FILE HISTORY) | `selection` fill on the run's gutter cells. Hover over a selected run keeps `selection`. |
| Disabled | Uncommitted lines (`0000000`, "Not committed yet") are text, not a button: sha shown as `·······`, author `You`, age `now`. |

### Icons

No new glyphs: `Search`, `Clock`, `List`, `More`, `Branch`, `Cloud`, `Commit`,
`Close`, `ChevronDown` and `Back` exist.

### Interface language

- Menu bar and palette labels use title case (`Command Palette…`, `Search
  History`, `File History`, `Blame`). In-window labels use sentence case (`File
  history`, `Search history for “cache”`).
- Never "grep", "pickaxe", "porcelain", "HEAD~3" or "ours/theirs" in the
  window. Say `Message`, `Author`, `Sha`, `Path`.
- Counts are tabular: `1 commit`, `14 commits`, `2000+ commits`.
- Empty states name the query and what limited it (section 5).

## 4. Tokens

**No new tokens.** `theme.json` is unchanged. Used:

| Role | Token |
|---|---|
| Palette card | `popover`, `border` (1 pt), `radius-lg` |
| Scrim | `background` at 0.55 (the prompt's) |
| Highlight, selected rows, the selected commit's blame runs | `selection` |
| Matched characters | `primary` (ink only) |
| Hover | `muted` (rows), `secondary` (chips, toggles) |
| Pressed | `secondary` (rows), `input` (chips) |
| Filter chip set, toolbar toggle selected | `secondary` |
| Field | `secondary`, focused `background` and `ring` |
| Text | `foreground`, `muted_foreground` |
| Graph marks in limited results | `lane(0)`, HEAD ring `foreground` |
| Errors | `destructive` (via `field_error`) |
| Skeletons | `skeleton` |

Sizes: `t::ROW_H` (32: palette and history rows), `size::LIST_ROW` (28: group
headers), `size::PANE_HEADER` (40), `size::DIFF_LINE` (20: blame lines),
`size::SM`, `size::MD`, `size::GLYPH_SM`. Two app sizes are new and belong in
`ui::theme` when built: `PALETTE_W = 560.0`, `PALETTE_FIELD_H = 52.0`, and in
`shell` the blame gutter's column widths (56, 96, 36, 40) as named constants
beside the history's `ID_W` and `DATE_W`.

The search's debounce (150 ms) is behaviour, not motion. It is a store constant
(`SEARCH_DEBOUNCE`) and equals `motion::REVEAL_DELAY` only by coincidence.

## 5. States

### Palette

| State | What shows |
|---|---|
| Opens, empty query | `RECENT` (up to 5 things chosen from the palette before, newest first, dropping ones that no longer exist), then all `COMMANDS` in menu order. With no recents, `COMMANDS` only. The first enabled row is highlighted. |
| Typing | Groups ordered by their best match's score (ties: Commands, Repositories, Branches, Commits), and rows within a group by score. At most 8 rows each for Branches and Commits. Commands and Repositories show all their matches. The HISTORY row is last. The first enabled row is highlighted. |
| A sha-looking query (4–40 hex) not among loaded commits | After `rev-parse` answers off the thread (cancelled by the next keystroke), a `COMMITS` row `Go to a1b2c3d4` appears. ↩ opens the history search in Sha scope with it. |
| No repository open | Commands that apply (Open Repository…, Settings…, Help) only. No repository groups. |
| Settings shown | Commands as the menu bar has them. Repository groups are listed, and choosing a branch or commit leaves Settings first. |
| Busy, or an operation in progress | The commands are disabled as in the menu bar. Branch rows are disabled (`Check out` waits), with the detail `· finish or abort the merge first` in Meta. |
| No matches | The empty line and the HISTORY row (section 3). |
| Long text | Labels truncate at their end, after the detail has shrunk to nothing. A commit summary of 300 characters stays on one line. |
| Many items | 200 branches and 2000 commits: the matcher runs over the indexes built when the palette opens (section 9), well under a frame. The list is virtualized by `Command`. |
| Keyboard focus | Always in the field. The highlight is projected and announced. |
| A dialog is open | ⌘K does nothing: overlays never stack. |

### Keyboard in the history

| State | Behaviour |
|---|---|
| ↓ on the last loaded commit with `more` | Calls `load_more` and records a **pending step** of +1. When the next page lands, the step is applied (row 2000, the first of the new page) and revealed. A second ↓ meanwhile adds to the pending step (at most one page ahead). The footer's `Loading older commits…` stays as it is. |
| ↓ on the last commit with no `more` | Nothing. The selection stays and nothing scrolls. |
| ⇟ / ⇞ | Moves by the rows wholly in view minus one (one row of context kept). It clamps at the ends, and ⇟ at the end behaves as ↓ at the end. |
| Home / ⌘↑ | The first row: the work in progress when it shows, else the newest commit. |
| End / ⌘↓ | The last *loaded* commit. A second End there with `more` loads the next page and goes to its end (never the whole history in one key). |
| ↩ | Moves the keyboard into the details pane's first file row (or its `View all changes` with no files). Esc there brings the keyboard back to the history on the same row, and only a second Esc clears the selection. |
| Space | Opens the selected commit's whole diff (`DiffSource::Commit { path: None }`) and puts the keyboard on the diff's Back. Space again presses Back, closing it, and the keyboard returns to the history on the same row. Space on the work in progress opens `All changes`. |
| Scrolling | Steps from the keyboard reveal the row at the nearest edge **instantly** (`animated = false`): a held key never trails. Reveals from outside (palette, sidebar, blame) keep the animated scroll. |
| During a search | The same keys act on the result list, with paging of the result list in the same way. |
| A refresh replaces the rows | The selection follows its commit id. A selected commit gone from the list (rewritten) leaves no selection, as today. |

### Search and filters

| State | What shows |
|---|---|
| Opened (⌘F, Search button, palette) | The band glides in with the field focused. The scope is the last one used this session (`Message` first). The list stays as it was until a query or a chip is set. |
| Typing | Each keystroke restarts a 150 ms debounce. When it fires, a new search generation starts and the previous one's git is killed. The previous results stay on screen until the new ones land. Only the newest generation's results are ever applied. |
| Searching more than 150 ms | Count reads `Searching…` (`after_delay`, fading in). The list keeps the previous results, not dimmed: dimming them would flash on every keystroke. |
| Results | Only matching commits, in history order, paged by `HISTORY_PAGE`. The count is exact once `rev-list --count` answers (`14 commits`), `2000+ commits` until then. The WIP row hides while a query, an author or a path limits the list, and shows for a branch scope alone. |
| Selection | Kept by commit id. If the selected commit is among the results, it stays selected and is revealed. Otherwise the details stay on the right and no row is lit: ↓ selects the first result. |
| No matches | `empty_state("No commits match", Type::Title, hint, action)`. The hint names the query and scope: `Nothing in messages matches “cache” on the current branch.` The action is `Clear filters` (`Variant::Default`, `Size::Md`) when a chip is set, else none. |
| Git error (a bad path, a repository gone) | `field_error` under the band with git's first line. The list keeps the last results and the count says `Search failed`. |
| Refresh or watcher while filtered | The snapshot reloads as usual, then the **same** query, scope and chips run again as a new generation. The list never shows the unfiltered history in between: the shown results stay until the rerun lands. |
| Paging results | `load_more` on the result list asks the *shown* generation for its next page. A page that comes back for an older generation is dropped. |
| Close (Esc, ✕, the Search button, ⌘F while the field is focused) | Query cleared, chips reset to their defaults, the band glides out, and the full history returns with the selected commit revealed. The keyboard goes to the history list. |
| Long query | The field scrolls its text. The empty-state hint cuts the quoted query at 40 characters with `…`. |
| Many results | Virtualized and paged as the history. |
| Keyboard focus | ↓ or ↩ in the field moves the keyboard to the result list, selecting the first result when none is selected. ⇧Tab from the list returns to the band's last chip. |

Chip menus:

- **Branches**: ✓ `All branches`, `Local branches`, `Current branch (main)`.
- **Author**: ✓ `Anyone`, `You (Ben Ito)`, separator, the 10 most frequent
  authors in the loaded history (name, with Meta-like count `· 412` written in
  the label), separator, `Type a name…`. That last item switches the scope to
  Author and focuses the field.
- **Scope**: ✓ `Message`, `Author`, `Sha`, `Path`. Changing scope with a query
  typed runs the query again in the new scope at once (no debounce).

### File history and blame

| State | What shows |
|---|---|
| Opening (File History) | The middle pane enters with the newest commit that touched the file selected on the right and its diff of the file. If the file is changed in the work tree, the first row is the work in progress, with the unstaged diff. |
| Loading the list | The right pane shows `details::loading()`-style skeleton rows after 150 ms. The middle header is up at once, so Back works immediately. |
| Loading blame | Skeleton lines after 150 ms: gutter bars of 48 and 72 pt and code bars of varying length, 12 lines. Then the lines fade in once (`fade()`), only for the first load of that file and revision. |
| Renamed file | The list follows renames (`--follow`). A commit where the name changed says `renamed from …` on line 2, and its diff uses the path at that commit (the origin Meta says `was …`). |
| Binary file | History works and the diff says `Binary file`, as today. Blame shows the notice `Binary file: no blame`, centred, Body `muted_foreground`. |
| Empty file | Blame: `Empty file`. |
| Never committed | The menu items are disabled (section 2). Through ⇧⌘H on such a diff, nothing happens and the menu bar item is disabled. |
| Error | The pane's notice in `destructive` Meta, with git's line and `Try again` (`Variant::Ghost`, `Size::Sm`), as the details pane does. |
| Long lines | The code column scrolls horizontally, and the gutter stays. |
| Many lines (50k) | `virtual_list` of 20 pt rows, made only near the viewport. Blame is read once per file and revision, off the thread. |
| Many commits (thousands) | `virtual_list` of 44 pt rows. `--follow` is read in pages of `HISTORY_PAGE`. |
| Pressing a blame run's commit | The file view closes (its exit plays), the history shows with that commit selected and revealed (animated). A commit not in the loaded pages: pages load until it is found, up to 5 pages. Past that, the history search opens in Sha scope with its id, which finds it. |
| Keyboard focus | Opening puts the keyboard on the FILE HISTORY list (its selected row). Blame's list is the next Tab stop. |

## 6. Keyboard and accessibility

### Shortcuts

| Keys | Where | Does | Menu |
|---|---|---|---|
| ⌘K | window (also in text fields) | Opens the palette; again closes it | View ▸ Command Palette… |
| ⌘F | window | Opens the search band and focuses its field; in the field, closes it | View ▸ Search History |
| ⇧⌘H | a single-file diff, a file view, a focused file row | File history | View ▸ File History |
| ⇧⌘B | the same | Blame | View ▸ Blame |
| ↑ ↓ | history list, results, FILE HISTORY, blame (by run) | Move the selection | none |
| ⇞ ⇟ Home End, ⌘↑ ⌘↓ | history list, results, FILE HISTORY | Page, first, last loaded | none |
| ↩ | history list | Into the details' files | none |
| ↩ | blame (focused run) | Selects its commit in the history | none |
| Space | history list | Opens the commit's diff (Space on Back closes it) | none |
| ↓ ↩ | search field | Into the results | none |
| ⌃↩ | file rows, diff header's [⋯] | The file menu | none |
| Esc | palette | Clears the query, then closes | none |
| Esc | search field | Clears the query, then closes the band | none |
| Esc | window | Dialog → line selection → hunk → diff → file view → search band (query, then band) → selection | none |
| ↑ ↓ ⇞ ⇟ ↩ | palette | `Command`'s: move the highlight past disabled rows and around the ends, page, choose | none |

`commands.rs` gains `Command::Palette` (`mod+k`), `Command::SearchHistory`
(`mod+f`), `Command::FileHistory` (`mod+shift+h`) and `Command::Blame`
(`mod+shift+b`) in the View menu, above Refresh with a separator. File History
and Blame are enabled when `MenuState` says a file is the subject (new field
`file: Option<FileSubject>`, with `committed: bool`). They are tested in
`no_shortcut_clashes` (none of them is ⌥⌘F).

The palette lists every `Item::Action` of `menu_bar(state)` except
`Command::Palette` itself, with the same labels, shortcuts and enabled state.
Roles (Cut, Copy, Quit…) are left to the platform and not listed.

### Tab order

Rail → toolbar → sidebar → **search band** (scope chip, field, close, branch
chip, author chip) → history list → right pane. This is the visual
left-to-right, top-to-bottom order. In the file view: rail → toolbar → sidebar
→ middle header (Back, Unified/Split in History mode, History/Blame, [⋯]) →
diff or blame list → FILE HISTORY header (Close) → FILE HISTORY list.

The palette is modal: Tab stays in the field (`Command` keeps the keyboard
there). Focus **returns** on close to the element that had it when ⌘K was
pressed. The window root keeps the last focused region's element
(`on_focus_in` on the sidebar, history list, diff, right pane and toolbar
roots, recorded in a `LastFocus` context) and focuses it again, unless the
chosen command moved the focus itself (a dialog opened, the search field, the
history after `Select`).

### Accessible names

| Element | Role | Name |
|---|---|---|
| Palette card | Dialog | `Command palette` |
| Palette field | search field (`Command`'s), controls the listbox | `Search commands, repositories, branches and commits` |
| Palette row | option (`Command`'s) | `Pull, Repository menu, ⇧⌘P`; `open-webui, repository, on main, shown`; `Check out feature/login, 2 ahead`; `Select commit Fix the cache, a1b2c3d, 2026-11-30`; disabled rows say dimmed |
| Group headers | group label | `Commands`, `Branches`… (sentence case) |
| Search band | Group | `Search history` |
| Search field | text field | `Search messages` / `Search authors` / `Search shas` / `Search paths` |
| Scope, branch, author chips | button, `expanded` | `Search in: Message`, `Branches: All branches`, `Author: Anyone` |
| Count | live region (polite) | `14 commits`, announced when a search settles, not on every keystroke |
| History list while searching | List | `History, 14 matching commits` |
| Search button | toggle button, selected | `Search history` |
| File menu trigger | button | `More actions for store.rs` |
| File view segments | radio-like segments | `History`, `Blame` |
| FILE HISTORY list | List | `History of src/store.rs, 212 commits` |
| FILE HISTORY row | button, selected | `Fix the cache, Ben Ito, 2026-11-30, commit a1b2c3d, renamed from src/state.rs` |
| Blame list | List | `Blame of src/store.rs at a1b2c3d` |
| Blame run | button | `Lines 12 to 40, commit a1b2c3d, Ben Ito, 3 days ago: select in history` |
| Blame line text | text | the code. The gutter cells are hidden from screen readers (the run says it) |

Match highlighting is never the only cue: the rows shown *are* the matches, and
the count says how many.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Palette opens | Scrim: `motion::enter(FAST, EaseOut, opacity 0)`. Card: `motion::enter(BASE, EaseOut, opacity 0, scale ENTER 0.97, translateY −SLIDE)`, so it drops 8 pt from the toolbar it hangs from. The field is focused in the same commit, so typing never waits for the motion. | 180 / 240 ms | appears at once |
| Palette closes (Esc, choice, scrim press, ⌘K) | Card `motion::exit(FAST, EaseIn, opacity 0, scale 0.97)`, scrim fades `FAST`. A chosen command runs at once, not after the exit. | 180 ms | gone at once |
| Highlight moves (keys, pointer) | Row fill `transition_colors`, `INSTANT` ease-out. There is no sliding fill: a held key would make a slide trail. | 120 ms | instant |
| Palette rows change as the user types | **none**: results update on every keystroke | none | none |
| Palette row pressed | `secondary` fill, no scale (rows deepen, they do not shrink) | instant | instant |
| Trailing verb appears on the highlighted row | `fade()` | `FAST` | instant |
| `Go to a1b2c3d4` row arrives (sha lookup) | `rise()`, once | `FAST` ease-out | instant |
| Search band opens / closes (the user's) | `glide(motion::BASE)` before the change: the history moves down or up. Band content `fade()` on entry. | 240 ms ease-in-out | jump |
| Search results land, count changes | **none**: data; the list swaps in place | none | none |
| `Searching…` | `after_delay` + `fade()` | after 150 ms, `FAST` | appears after 150 ms, no fade |
| Graph column narrows or widens (limited ↔ full) | **none**: it changes with the result set it belongs to, in the same frame | none | none |
| Filter chip hover / press / set | `transition_colors` `INSTANT`; press scale `PRESS` on the soft settle | 120 ms | no scale |
| Toolbar Search toggle selected | `transition_colors` `INSTANT` | 120 ms | instant |
| History selection moves by key | `selection_fill`'s wash (`FAST`); the scroll to reveal is instant | 180 ms | instant |
| History reveal from outside (palette, blame) | `scroll_to_index(…, animated)` (existing) | nsh's | not animated |
| Next page lands under a pending ↓ | **none** beyond the selection wash | none | none |
| Space opens / closes the diff | `DiffMotion` (existing enter/close) | as today | as today |
| File view opens | Middle: `DiffMotion` entrance (from the trailing edge). Right pane: `fade()`, as details. | as today; `FAST` | instant |
| File view closes | `DiffMotion` close; history fades back as today | as today | instant |
| History ↔ Blame | Segment fill `transition_colors` `BASE` (existing `segment`). Body cross-fades with `fade()`. | 240 / 180 ms | instant |
| FILE HISTORY selection moves | `selection_fill` wash `FAST`; the middle diff replaces in place (as a details file row's) | 180 ms | instant |
| Blame first load | Skeleton breathes (existing `skeleton`), then lines `fade()` once | `SLOWER` breath; `FAST` | still skeleton; no fade |
| Blame run hover / press | `muted` / `secondary` wash on the run's gutter cells, `INSTANT` | 120 ms | instant |
| Blame selected-commit runs | `selection` wash `FAST` | 180 ms | instant |
| Blame scrolled, file history scrolled | **none**: dense data, virtualized | none | none |
| File menu, chip menus | native menus | system | system |
| Watcher or refresh changes the results | **none**: the user did not act | none | none |

Every `glide` goes through `controls::glide` and every entrance through
`motion()`, both of which jump under reduced motion. Transitions on fills take
`duration(0)` under `reduce_motion()`, as `hunk_header` does.

## 8. Acceptance criteria

The display is locked, so the design reviewer verifies **from code**. The
on-screen list at the end is for later and never a blocker or a major finding.

### From code (reviewer)

- [ ] The palette is `ui::controls::palette` on `nsh_base::Command` with
      `filterable(false)`. Feature code does not style `Command`'s parts.
- [ ] Palette card: `popover` fill, 1 pt `border`, `radius::lg()`, 560 wide
      (`min` with window − 48), top 76 pt from the window top, max 480 tall.
      Rows `ROW_H` 32, `mx(6)`, `px(10)`, `radius::sm()`. Field band 52 with
      the query in `Type::Title`.
- [ ] Palette groups and order follow section 2, with fixed tie order and at
      most 8 branches and 8 commits. The HISTORY row is always last for a
      non-empty query. With an empty query, RECENT (≤ 5) then COMMANDS.
- [ ] Commands come from `commands::menu_bar(state)`. Disabled items are
      `CommandItem.disabled`. Shortcuts come from the same items. Choosing one
      calls the same `menu_bar::run`.
- [ ] Repository rows show the tab, branch rows check out (disabled while busy
      or with an operation in progress), and commit rows `select_and_reveal`.
- [ ] Matched characters are drawn by `matched_text` in `primary` ink, with
      the same weight. In Mono they take `foreground`.
- [ ] ⌘K is ignored while a dialog is open and toggles the palette otherwise.
      Esc clears and then closes. Focus returns to the recorded element unless
      the command moved it.
- [ ] Fuzzy scoring is a plain Rust module with unit tests: subsequence,
      word-start and prefix bonus, consecutive bonus, case-insensitive,
      `feat log` matches `feature/login`, and the empty query matches all.
- [ ] History keys: ↑ ↓ ⇞ ⇟ Home End ⌘↑ ⌘↓ ↩ Space as in section 5. Key
      steps reveal with `animated = false`. ↓ past the last loaded row with
      `more` calls `load_more` and applies a pending step when the page lands.
- [ ] ↩ moves the keyboard into the details' first file row. Esc there
      returns it to the history without clearing the selection.
- [ ] Space opens `DiffSource::Commit { path: None }` and focuses Back. Back
      returns the keyboard to the history row.
- [ ] Toolbar Search is `tool_toggle` (enabled), selected while the band is
      open, with the tooltip `Search history (⌘F)`.
- [ ] The search band is 76 pt: row 1 has the scope chip, `search_field` and
      close; row 2 has the branch chip, author chip and count. It uses
      `px_3`/`pt_2`/`pb_2`/`gap_2`, has no rule and no new colour, and opens
      and closes through `glide(motion::BASE)`.
- [ ] `filter_chip` has rest (no fill, muted), set (`secondary`, foreground),
      hover, pressed (scale `PRESS`), open (held fill), focused (`focus_ring`)
      and disabled, each as in section 3.
- [ ] Search runs off the engine thread. Message: `--grep -i -F`. Author:
      `--author -i -F`. Path: `-- ':(literal,icase)<q>'`. Sha: 4–40 hex,
      resolved to commits. The branch scope is `--all` / `--branches --tags` /
      `HEAD`. Arguments are passed with no shell, and the query never becomes
      an option (`--end-of-options`, or the `=` forms).
- [ ] A new keystroke restarts a 150 ms debounce. A new generation kills the
      previous git child. Only the newest generation's results and pages are
      applied (generation check at apply).
- [ ] A refresh or watcher read while filtered reruns the same search, and
      the list never shows unfiltered rows in between.
- [ ] Limited results draw a one-lane graph column (mark only, `lane(0)`, no
      lines). Branch scope alone draws the real graph.
- [ ] Count text: `N commits` / `1 commit` / `2000+ commits` / `Searching…`
      (after 150 ms) / `Search failed`. The empty state is `empty_state` with
      `No commits match`, the scoped hint and `Clear filters` only when a chip
      is set.
- [ ] Closing the band clears the query and chips and reveals the selected
      commit in the full history.
- [ ] File menu (File History ⇧⌘H, Blame ⇧⌘B, Open in Editor, Copy Path) on
      change rows, details file rows, conflict rows and the diff header's
      `[⋯]`. It is disabled with `· not committed yet` for never-committed
      files.
- [ ] File view: the middle header has Back, path, origin, Unified/Split
      (History mode), the History/Blame `segment`s and `[⋯]`. The right pane
      is FILE HISTORY with `commit_line` rows at 44 pt in a `virtual_list`.
- [ ] File history uses `git log --follow` with name-status for the path at
      each commit, and each diff uses that commit's path.
- [ ] Blame uses `git blame --porcelain <rev> -- <path>` off the thread, in a
      `virtual_list` of 20 pt `blame_line`s. The gutter is 240 and pinned,
      the code scrolls horizontally without wrapping, and only a run's first
      line names the commit. The selected commit's runs take `selection`.
- [ ] A blame run press selects the commit in the history (loading up to 5
      pages, then falling back to Sha search) and closes the file view.
- [ ] Escape order: dialog → line selection → hunk → diff → file view →
      search query → search band → selection (`step_back`, tested).
- [ ] `commands.rs`: View ▸ Command Palette… (⌘K), Search History (⌘F), File
      History (⇧⌘H) and Blame (⇧⌘B), with `no_shortcut_clashes` covering them.
- [ ] `theme.json` unchanged. No raw colours outside it. Motion uses
      `motion::` tokens, `glide`, `fade()`, `rise()` and `after_delay` only,
      and every line of section 7 is reachable in code with its
      reduced-motion branch.
- [ ] Accessible names and roles as in section 6, including the polite count
      announcement once a search settles.
- [ ] Headless tests (section 9) exist and pass. `cargo clean -p githago &&
      cargo test` passes, every `specs/README.md` everystate line exits as
      listed, `cargo clippy` warnings ≤ 25, and `examples/snapshot.rs` on
      open-webui stays about 52 ms (the search adds nothing to
      `Snapshot::load`).

### On screen later (not blockers)

- [ ] Palette in light and dark: the card reads against the scrim, the
      highlight `selection` is clearly stronger than the card, and the matched
      `primary` characters stay legible on `selection` (target 4.5:1 for 14 pt;
      flag it if lower).
- [ ] The query's Title size and the 16 pt spine shared by the field glyph,
      group headers and row glyphs line up to the pixel.
- [ ] The palette drops 8 pt and fades in; the close is faster. With reduced
      motion both are instant.
- [ ] Holding ↓ in a 2000+ commit history: the selection moves every repeat,
      the row stays in view without lag, and crossing row 2000 continues
      after the page lands.
- [ ] The search band's two rows sit on the 12 pt spine. Rest chips are quiet
      and set chips are visibly filled. The band glides in and out, and the
      count does not jump the row's height.
- [ ] Limited results' one-lane column, chips and summary align with the
      normal rows' columns (author, date, id unchanged).
- [ ] The middle pane at its narrowest (window 1000): row 2 wraps and
      nothing clips.
- [ ] File view: FILE HISTORY's two-line rows read cleanly at 44 pt. Blame's
      gutter is quiet, with runs readable without rules. Hover washes the
      whole run, and selected-commit runs show at a glance in both appearances.
- [ ] Blame's horizontal scroll keeps the gutter pinned.

## 9. Non-visual notes for the implementer

### Palette data and matching

- `src/palette.rs`, plain Rust like `commands.rs`: `Entry { id, kind, label,
  detail, shortcut, enabled, keywords }`, `score(query, text) -> Option<(i32,
  Vec<Range>)>` (subsequence with bonuses for prefix, word starts after
  `/ - _ .` and space, and consecutive characters; queries split on spaces
  must each match, in any order), and `results(query, entries, recents) ->
  Vec<Group>`. Unit-tested.
- Indexes are built when the palette opens, from what the store already holds:
  menu items from `commands::menu_bar(state)`, tabs from the workspace,
  `snapshot.local` and `snapshot.remote`, and the first `HISTORY_PAGE` commits
  (summary and short and full id). The palette reads no git, except the sha
  lookup (`git rev-parse --verify --quiet <q>^{commit}` off the thread,
  dropped when the query changes).
- Recents: `prefs` gains `palette_recent: Vec<String>` (ids like
  `command:fetch`, `tab:<path>`, `branch:<name>`, `commit:<id>`), at most 5,
  pruned of ids that no longer resolve.

### Search engine

- The store gains `search: Search { open, query, scope, branches, author,
  generation, shown: Option<Results { generation, commits, rows, more, count
  }>, error }`. The list reads `shown` when it is set, else the snapshot.
- Each run takes a fresh generation, holds the `Child` so a newer generation
  can kill it, and applies only `if generation == search.generation`. Pages
  carry their generation. `rev-list --count` with the same arguments runs
  alongside and lands under the same check.
- After any snapshot refresh while `search.open` with a query or chip set, a
  rerun starts (new generation). The shown results are not cleared first.
- Searching never takes the busy gate (it writes nothing), so it never blocks
  an operation and an operation never waits for it.

### History keys

- `Store::step_selection` gains a pending step: `pending_step: Option<isize>`
  set when the step passes the last loaded row with `more`, applied by the
  effect that sees the next page land, and cleared by any other selection.
- `select_end(false)` selects the WIP row when it shows. A second End with
  `more` raises the limit and selects the new end on landing.

### File history and blame

- `git log --follow --name-status --format=… -- <path>`, paged. For a
  directory, no `--follow`. Blame: `git blame --porcelain <rev> -- <path>`,
  parsed into runs (`Run { commit, author, time, lines: Range }`) and lines,
  off the thread, cached per (path, rev) while the view lives.
- `store.file_view: Option<FileView { path, mode, at }>` drives the panes.
  `step_back` closes it before the search band.

### Headless tests (`tests/`)

- `palette.rs`: ⌘K opens with the field focused; typing `fetch` and ↩ runs
  Fetch (spy on `sync`); typing a second tab's name and ↩ shows that tab;
  typing a branch name and ↩ checks it out (HEAD moves); a disabled command
  (Pop Stash with no stash) is skipped by ↓ and ↩ does nothing; Esc twice
  closes and the history list has the keyboard again.
- `history_keys.rs`: with `HISTORY_PAGE` lowered for the test (or a repo of
  page + 5 commits), selecting the last loaded row and ↓ selects the first
  commit of the next page once it lands. ⇟ ⇞ Home End move as specified.
  Space opens the diff and Space on Back closes it.
- `search.rs`: search by subject, author, sha prefix and path each give the
  right commits and count on a fixture repository. Typing `a`, `ab`, `abc`
  within the debounce, with the first search held (`load_hold`-style hook),
  lands only `abc`'s results and generation. A refresh while filtered keeps
  the filter. Closing restores the full history with the selection revealed.
- `file_history.rs`: a file renamed in the fixture (`git mv`) lists commits
  from both names. Selecting the older one shows its diff under the old path.
- `blame.rs`: the fixture's line 3, last changed by commit C, is blamed to C.
  Pressing its run selects C in the history.

### everystate model: `specs/HistorySearch.tla`

The search's cancellation and ordering against refresh/watcher reads and
paging. Variables: the query generation issued (`gen`), the debounce (`armed`
query), searches in flight (set of generations, each `running | killed`), the
shown results' generation (`shown`), pages in flight (generation, page),
snapshot loads in flight (from `StoreRefresh`'s generations), and whether the
band is filtering (`filtered`).

- Invariants:
  - `NewestLands`: with nothing in flight and no debounce armed, `shown =
    gen`: the last query's results are the ones on screen.
  - `NoStaleLand`: `shown` never decreases. A result or page of a generation
    older than `shown` is never applied.
  - `FilterSurvivesRefresh`: while `filtered`, the list never shows the
    unfiltered snapshot (a snapshot load landing does not clear `shown`, and
    starts a rerun).
  - `PageOfSameQuery`: every page appended to the shown results carries the
    shown generation.
  - `BoundedRunning`: at most two searches are `running` at once (the newest,
    and one being killed).
- Must-fail configs, each exiting 12 on its named invariant:
  - `HistorySearchNoGen.cfg` (apply whatever finishes): `NoStaleLand`.
  - `HistorySearchRefreshUnfilters.cfg` (a snapshot load replaces the rows
    with the unfiltered log): `FilterSurvivesRefresh`.
  - `HistorySearchPageAcrossQuery.cfg` (a page asked under the old query is
    appended to the new results): `PageOfSameQuery`.
  - `HistorySearchNoKill.cfg` (superseded searches are left running):
    `BoundedRunning`.
- README: a row for the model (code, promise, run results) and its everystate
  lines with expected exits. Rerun `HistoryPage` (the history's paging and the
  pending ↓ step must keep `Settled` and `NoShrink`) and `StoreRefresh`
  (search reruns hang off its loads). Their configs keep their expected exits.

### `ui` changes made with this brief

None. `theme.json` and `src/ui/` are unchanged by the brief. The implementer
adds `palette`, `search_field`, `filter_chip`, `tool_toggle`, `matched_text`,
`commit_line` and `blame_line` to `src/ui/controls.rs` as specified in
section 3, before the feature code uses them. The constants `PALETTE_W` and
`PALETTE_FIELD_H` go in `src/ui/theme.rs`.
