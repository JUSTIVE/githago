# Stashes in the history graph

Amends `docs/design/everyday-git-1.md` A12 (stashes) and
`docs/design/history-rows.md` (history rows). Code: `src/git.rs`
(`STASH_FORMAT`, `Stash`), `src/graph.rs` (`layout`, `Row`, `strokes`),
`src/store.rs` (`rows`, `with_listed`, `selected_row`, `select_stash`,
`step_selection`, `select_and_reveal`), `src/shell/history.rs`
(`commit_row`, `paint`, `graph_avatar_dot`, `row_info`), `src/shell/sidebar.rs`
(`stash_list`), `src/shell/stash.rs` (`menu_items`, `confirm_drop`),
`src/settings.rs`, `src/shell/settings.rs` (`appearance`).

## 1. Goal

Today a stash lives only in the sidebar's STASHES list, cut off from the
history it was taken from. After this change each stash on the stash list is
also a row in the history: placed by its time and branching off the commit it
was made on (its base), with a quiet node and a `stash@{n}` chip. The user can
see what they set aside and where, select it to read it in the stash pane, and
pop, apply or drop it from its row. A Settings switch hides the rows.

### Before (the reference)

Captured with `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> history light|dark`
(crepe has 29 stashes, one with a message of several thousand characters):

- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/1d36c8ee-2b10-4872-bcea-17322c881d15/scratchpad/hist-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/1d36c8ee-2b10-4872-bcea-17322c881d15/scratchpad/hist-dark.png`

The graph shows commits as filled avatar discs in their lane's colour, merges
as rings and HEAD with an outer ring. Ref chips sit in the refs column and a
1 pt line runs from each chip to its node. The stashes are only in the
collapsed STASHES section (29). Re-shoot these before implementing, since the
scratchpad is temporary.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | A stash row is the same 34 pt row as a commit, with no new band, header or box. Its node is a 12 pt hollow square drawn in the lighter neutral ink, so a history with 29 stashes still reads as commits first. Stashes are woven into rows that are already loaded: no extra git process (the base comes from `%P` on the existing `git stash list` read), and no page is fetched to place them. |
| **Celebrate typography** | The stash's message is the row's summary in Body, in `muted_foreground`. Colour, not a box, says "set aside". The branch it was made on follows in Meta. The chip says `stash@{n}` at the chip's existing 12 pt medium. There are no new sizes and no italic. |
| **Alive in motion** | A new stash lands in its row as a commit you just made does (fade and slide in). Selection washes in with `selection_fill`. A sidebar press scrolls its row to the centre. Reduced motion makes each of these instant (§7). |
| **Content, not chrome** | The stash is content, the work the user set aside, so it is placed in the history and not in a separate panel. Its decoration is minimal: neutral ink, no lane colour, no avatar, no checks mark. The ref line, the chip and the dashed connector all share one grey. |
| **Authentically digital** | It is a flat hollow square with a flat dashed line. It has no box or drawer imagery beyond the sidebar's existing Archive glyph on the chip, and no shadow, gradient or translucency. The dash is the WIP connector's dash (`graph::DASH`), drawn at whole pixels. |

---

## 2. Layout

Points throughout. Every measure below is an existing token unless §4 marks
it new.

### 2.1 Where a stash row sits (the weave)

A stash row is placed in the listed rows. It is not a separate list, and
it never sits above the work-in-progress row, which stays the first row
while it shows.

Read the base with the list: `STASH_FORMAT` becomes
`--format=%gd%x1f%H%x1f%ct%x1f%P%x1f%s`. `Stash` gains `base: String`, the
first id of `%P`. The index and untracked parents (the 2nd and 3rd ids) are
ignored, and are **never** rows.

Weave is one pure, unit-tested function (put it in `src/graph.rs` next to
`layout`, or in `src/store.rs`):

```rust
/// Where each stash goes among `commits` (newest first, topo order):
/// `(row index to insert before, stash index)`, in insertion order.
pub fn weave(commits: &[(&str, i64)], stashes: &[(&str /*base*/, i64 /*time*/)], more: bool) -> Vec<(usize, usize)>
```

For each stash, in stash-list order (`stash@{0}` first):

1. **The base is listed** at row `b`. Insert the stash before row
   `p = min(b, first row whose commit time ≤ stash time)`. The `min` keeps the
   stash above its base even when topo order puts an older commit higher.
2. **The base is not listed, and older rows may follow** (`more`). Leave the
   stash out. It appears when the page that holds its base lands (paging is
   unchanged and no page is fetched for it).
3. **The base is not listed, and nothing more follows** (its branch was
   deleted, so the base is unreachable from any ref). Insert the stash by time
   alone, at `first row whose time ≤ stash time` or else at the end. It has
   no connector: its node stands alone (§2.3). Its label says so (§6).

Stashes that land before the same row keep stash-list order, so
`stash@{0}` is above `stash@{1}`.

Stash rows are woven only into **the history itself**: not while a search's
results show (a message, author, path or branch search). The result list is
what matched, and a stash is not a commit of it. They are also not woven
when the setting is off (§3.4). In both cases the sidebar still lists every
stash.

### 2.2 The row

The row is 34 pt (`ROW_H`), with the same columns, widths and fit as a
commit row (`resolve_cols`). Its graph uses the listing's lane count.

| Column | A stash row shows |
|---|---|
| Refs | One stash chip (§3.1), right-aligned against the graph as a commit's chips are. |
| Graph | The stash mark on the stash's own lane, and its dashed connector (§2.3). There is no avatar dot (`graph_avatar_dot` draws nothing for a stash). |
| Summary | `Stash::label()` in **Body**, `muted_foreground` (`foreground` while selected), truncated to one line. Then 8 pt (`gap_2`) and `on <branch>` in **Meta**, hidden when `Stash::branch()` is `None` or starts with `(` (`(no branch)`). The Meta never shrinks the label below its own `min_w 0`, so when space is short the Meta is truncated first and then the label. |
| Author | Empty (keeps its width, so columns line up). The stash is the user's own work. |
| Date | `format_date(stash.time)` in Meta, shown under the same fit rule. |
| Id | The stash commit's short id in Mono. The checks mark is hidden, and GitHub is never asked about stash ids (filter them out of `want_checks`). |

### 2.3 The graph of a stash

`graph::layout` takes each item's kind. A stash is laid out as a commit
whose only parent is its base (case 1) or with no parent (case 3). Nothing
waits for a stash, so it always opens a lane (`free_slot`), and its lane
merges into the base's row like any branch tip.

`graph::Row` gains:

- `stash: bool`: this row is a stash.
- `dashed: u64`: lanes whose strokes at this row are a stash connector. The
  layout tracks a flag per lane. It is set when a stash's lane opens, carried
  while the lane waits, and cleared when the lane ends or is taken again.

Painting (`paint`):

- (Superseded by `graph-bands.md` §2.2: the mark is a dashed hollow
  circle, `STASH_MARK = NODE − STASH_INSET`, 15 pt since 0.1.53 (20 before).)
- **Stash mark.** A hollow rounded square centred on the lane at the row's
  middle. Its side is `graph::stash_mark(pitch)`: 12 pt at pitch 24, 10 pt
  at the least. Corner `STASH_RADIUS` 3, stroke `STASH_LINE` 1.5. The inside
  is filled `background` so nothing shows through. Ink is `muted_foreground`,
  or `foreground` while the row is selected. Lines on a stash row stop at
  `edge = stash_mark / 2`.
- **Connector.** Every stroke whose lane is in `dashed` is drawn
  `muted_foreground`, `LINE` 2, dashed `[DASH, DASH]` (3, 3), round caps.
  That covers the stub from the mark down to the row's bottom, every passing
  row, and the quarter-turn into the base's node. Strokes of other lanes keep
  their lane colour.
- **Ref line.** The 1 pt `REF_LINE` from the graph's leading edge to the mark
  is drawn in `muted_foreground`, not the lane's colour.
- **No HEAD ring and no merge ring.** A stash is neither.

The stash lane counts toward `lanes` (the graph's width), as any lane does.
The cap of 64 lanes (`MAX_LANES`) and the pitch rules are unchanged.

### 2.4 Alignment

The mark's centre is at the lane centre and the row's middle, as a commit
node's is, so a stash's connector meets its base's node on the same curve
geometry (`graph::strokes`). The chip's baseline and height (20 pt) match the
commit chips in the column. The summary starts at the same x as a commit's
summary.

---

## 3. Components

### 3.1 `ref_chip` with `RefKind::Stash` (**added in this change**, `src/ui/controls.rs`)

The variant already exists: `RefKind::Stash` and its look in `chip_body`. The
implementer only constructs it:
`ref_chip(RefKind::Stash, "stash@{3}", lane, false, false, selected)`.

| State | Look |
|---|---|
| Rest | 20 pt high, 6 pt padding, radius `sm`. Fill `secondary`. Glyph `Icon::Archive` 12 pt in `muted_foreground` (the same glyph as the sidebar's STASHES rows). Name `stash@{n}`, 12 pt medium, `foreground`. |
| Row hover | The chip is unchanged and the row's `muted` wash is behind it. |
| Row pressed | The chip is unchanged and the row's `secondary` press is behind it. The chip's fill is the same token as the press, so the chip's shape briefly merges with it for the press's 180 ms. That is acceptable: the glyph and name hold. |
| Row selected | Fill `background` (as every chip on a selected row), so its shape holds on `selection`. |
| Focused | The chip is not a focus stop. The row's inset ring shows while the list has the keyboard. |
| Disabled | n/a. |
| Double-click | Nothing (a stash is not checked out). `checkout_chip` already ignores `ChipKind::Stash`. |
| Tooltip | `stash@{n} · <full git subject>` (e.g. `stash@{3} · On (no branch): 🐛 [YO] …`), from `hint`. |

`stash@{n}` is the place on the list **as read**. It changes after a pop or
drop and is re-read with the list, so the chip always shows the current
place.

### 3.2 The row

Reuse `commit_row`'s structure (do not fork a second row component). Branch
on the entry's kind for the chip, graph, summary and press, so the list keeps
one row type and one key per entry. The key is the stash's commit id, which
cannot collide with a listed commit's id.

- Press: `store.select_stash_row(id)` (new, §3.3), then
  `store.focus().history.set(true)`.
- Context menu: select it as on press, then
  `popup_menu_at(stash::menu_items(store, &id), at)`. That gives **Pop, Apply,
  —, Drop…**, disabled while busy, with Drop's red confirm alert. This is
  `src/shell/stash.rs` unchanged.
- `selection_fill(selected, list_focused)`: selected while
  `store.stash().selected == Some(id)`.

### 3.3 Store

- `select_stash_row(id)`: as `select_stash(Some(id))`, but **without**
  `open_diff`. It sets the stash pane on the right and leaves the history in
  place. This is the commit row's model: pressing a commit shows its details
  and leaves the diff to Space or a file. Opening the whole diff on press, as
  the sidebar does, would replace the history under the pointer and break
  ↑ ↓ through the list, so the graph does not do it. Space opens it (§6).
- `selected_row`: the row of the selected commit, **or** of the selected
  stash. Only one of them is ever set (`select` and `select_stash` clear
  each other).
- Row-indexed helpers (`with_listed`, `commit_at`, `row_of`, `step_selection`,
  `select_end`, `reveal_row`, `head_at`, the virtual list's count and keys)
  work on the woven list. A step that lands on a stash row calls
  `select_stash_row`, and one that lands on a commit calls `select` as now.
- A sidebar press (`stash_list`): unchanged (the pane and its whole diff), and
  it **also reveals the row**. It sets `focus().reveal` to the stash's id, so
  the history (mounted under the diff) scrolls it to the centre, and Escape
  out of the diff lands on it. When the row is not woven yet because its base
  is on a later page, it waits as `select_and_reveal` does (`pending_reveal`,
  loading pages until it appears or nothing more follows). When rows are not
  woven (search shown, setting off), there is no reveal.
- Pop or Drop started from a graph row: as today, the pane goes and the
  selection returns to the work in progress. Pass `refocus = false`, so the
  keyboard stays in the history and is not moved to the sidebar's next stash
  row.

### 3.4 Setting: `switch` (existing, `controls::switch`)

`Settings.history_stashes: bool`, `true` in `Settings::default()` (the
struct is `#[serde(default)]`, so older settings files read it as on). In
**Settings ▸ Appearance**, directly under "Author column", in the same
`setting` stack:

`switch("Stashes in history", Some("Show each stash as a row off the commit it was made on."), on, set)`

The switch states (rest, hover, pressed, focused ring, disabled) are the
existing control's. Flipping it re-weaves at once (§7).

---

## 4. Tokens

No new colours, and no change to `theme.json`. A stash is deliberately neutral.

| Use | Token |
|---|---|
| Stash mark, connector, ref line | `muted_foreground` (light `#7a7a84`, dark `#8d8d97`); `foreground` for the mark on a selected row |
| Mark fill | `background` |
| Chip fill / glyph / name | `secondary` / `muted_foreground` / `foreground`; `background` fill on a selected row |
| Summary | Body in `muted_foreground` (rest), `foreground` (selected); branch in Meta |
| Row hover / press / selection | `muted` / `secondary` / `selection` (`selection_fill`) |
| Dash | `graph::DASH` = 3 |
| Lines | `graph::LINE` = 2, `graph::REF_LINE` = 1 |

**New geometry tokens, added in this change** (`src/ui/theme.rs`, `graph`):

| Token | Value |
|---|---|
| `STASH_INSET` | 6: the mark is this much smaller than a commit's `node(pitch)` |
| `STASH_MIN` | 10: the smallest mark |
| `STASH_RADIUS` | 3: corner |
| `STASH_LINE` | 1.5: stroke |
| `stash_mark(pitch)` | `(node(pitch) − 6).max(10)`: 12 at pitch 24, 10 at pitch 16 |

Contrast: `muted_foreground` against `background`, `muted` and `selection`
is above 3:1 in both appearances, which meets the non-text minimum for the
mark and the line. The label in `muted_foreground` Body is above 4:1 on
`background`, and turns `foreground` on selection.

---

## 5. States

| State | Behaviour |
|---|---|
| **Empty** (no stashes) | Nothing changes: no rows and no lanes. The sidebar's "No stashes" stays. |
| **Loading** (first read) | The skeleton rows are unchanged. Stash rows arrive with the first read (the stash list is read in the same snapshot) and take part in the entrance like commits in view. |
| **Error** | `git stash list` failing gives no stash rows and no error shown (it is already `unwrap_or_default`). The history still shows. A stash's files failing to load is the stash pane's existing "Try again". |
| **Base on a later page** | No row until that page lands. It then appears in place with no entrance (it is below the fold, as paged commits are). |
| **Base unreachable** (whole history loaded) | It is placed by time with no connector, and its mark stands alone. Its label adds "base commit not in the history". |
| **Long text** | The summary truncates to one line with a trailing ellipsis, and the full message is in the tooltip and in the pane's Title (crepe's `stash@{3}` holds a whole PR body). The chip name `stash@{n}` never truncates below `CHIP_NAME_MIN`. Branch names in Meta truncate first. |
| **Many items** | 29 stashes in crepe: 29 rows and up to as many concurrent lanes where they overlap in time. Lanes over 12 narrow the pitch as for branches, and the mark shrinks to 10 pt at pitch 16. Several stashes on one base are adjacent lanes, each with its own dashed turn into the base. |
| **Search / filter** | No stash rows while results show. Closing the search brings them back with the history, and the selected stash is revealed if it was selected. |
| **Setting off** | No stash rows anywhere in the history. The sidebar, the pane, toolbar Pop and ⌥⌘S are unchanged. |
| **Keyboard focus** | The selected stash row shows the inset `ring` while the list has the keyboard, the same as a commit row. |
| **Busy** | The menu's Pop, Apply and Drop… are disabled (existing). |

---

## 6. Keyboard and accessibility

The list stays one Tab stop. In the history list (when not editing, as now):

| Key | On a stash row |
|---|---|
| ↑ ↓ ⇞ ⇟ Home End ⌘↑ ⌘↓ | Move through stash rows as through commits. Landing on one selects it (pane on the right). Paging across the end is unchanged. |
| Space | Opens the stash's whole diff (`DiffSource::Stash { path: None }`, `from_history`). Space there closes it, as for a commit. |
| ↩ | Into the stash pane's files (as into a commit's details). |
| ⌘⌫ | Drop… (the confirm alert), as on the sidebar's stash row. |
| ⇧F10 / context-menu key | The row's menu (Pop, Apply, Drop…). |
| Escape | Leaves the stash (back to the work in progress), via the existing chain. |

The row's role is Button, `selected` in its accessibility state. Its **label** is

`Stash stash@{n}, <label>, on <branch>, <date>, made on <base short id>`

with `, base commit not in the history` instead of `made on …` in case 3.
`on <branch>` is omitted when there is no branch. The graph canvas stays
`accessibility_elements_hidden`. The chip's tooltip is not read twice,
because the label carries the name. The Settings switch's accessible name is
"Stashes in history" and its hint is the description.

---

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| A stash pushed (Stash ⌥⌘S, the watcher seeing one) lands in view | The row's `motion()`, opacity 0→1 and translateY −`SLIDE`(8)→0, as `commit_row`'s `landed` | `BASE` 240 ms, ease-out | Appears at once |
| Its connector, when it lands | none: it is drawn with the row as it fades in (a separate draw-down would fight the row's slide) | — | — |
| Rows below a new stash row move down one row | none: the virtual list re-lays out, as when a commit lands. Animating every row below would make the whole history slide. | — | — |
| A stash popped or dropped leaves | none: the row is removed and the list closes up. The meaningful change is elsewhere, and it already moves: the WIP row returns (Pop) and the pane fades out. | — | — |
| Row hover | `transition_colors` (existing) | `FAST` 180 ms | Instant |
| Selecting a stash row | `selection_fill` wash (existing); mark and summary ink swap with it | `FAST` 180 ms, ease-out | Instant |
| Stash pane in | `motion::fade()` for the pane, `motion::rise()` for its body (existing) | `FAST` 180 ms, ease-out | Instant |
| Sidebar press reveals the row | `scroll_to_index(.., 0.5, animated)` (existing reveal) | system scroll | Jump (`!reduce_motion()`) |
| Key step onto a stash row | `instant` reveal (existing): a held key never trails | none | — |
| First read entrance | the existing entrance (`entrance.rs`): lines draw down, the mark pops at its node, text fades | `ENTRANCE` 420 ms | None (existing) |
| Graph widens or narrows for stash lanes | the existing column fit: a jump glides, a listing change does not | per `history-rows.md` | Instant |
| Settings switch | the switch's thumb (existing) | `FAST` 180 ms | Instant |
| Rows appear or disappear on the switch | none: up to N rows are inserted across the whole history at once, which cannot be followed as motion. The history re-lays out in one frame, and the selection, kept by id, stays put. | — | — |

---

## 8. Acceptance criteria

Shoot crepe (`scripts/shot.sh /Users/biscuit/git/cookieplace/crepe …`) in
light and dark, at 1440 × 900 and at `GITHAGO_SIZE=1100x800`. A new scene,
`stash` (selects `stash@{0}`'s row), is worth adding to `src/shell/scene.rs`.

- [ ] Every stash on `git stash list` whose base is loaded has exactly one row in the history. No row exists for a stash's index or untracked parent commit (check with `git log -g refs/stash --format=%P`: the 2nd and 3rd ids are not listed).
- [ ] Each stash row sits above its base commit and branches off it on its own lane, and the connector meets the base's node with the same quarter-turn as a branch.
- [ ] The stash mark is a hollow rounded square, visibly smaller than a commit's disc (12 pt at pitch 24), with no avatar letter, in neutral grey and not a lane colour, in light and dark.
- [ ] The stash connector and the chip-to-node ref line are dashed or plain grey, not a lane colour. Other lanes crossing it keep their colours.
- [ ] The refs column shows one chip: the Archive glyph, `stash@{n}`, and a neutral (`secondary`) fill. On a selected row the chip's fill is the background.
- [ ] The summary is the stash message in grey Body, with `on <branch>` in Meta after it (none for `(no branch)`). crepe's `stash@{3}` truncates to one line with an ellipsis.
- [ ] A stash row has an empty author cell, a date, a short id, and no checks mark.
- [ ] `stash@{0}` is above `stash@{1}` where they share a place. Two stashes on one base are two adjacent lanes.
- [ ] Pressing a stash row selects it (selection wash), shows the stash pane on the right, and **keeps the history visible**. Space opens its whole diff.
- [ ] Right-clicking a stash row shows Pop, Apply, a separator and Drop…. Drop… shows the red "can't be undone" alert.
- [ ] Pressing a stash in the sidebar opens the pane and diff as before. After Escape the history shows that stash's row selected and in view (centred).
- [ ] ↑ ↓ walk through stash rows and commit rows alike, and the selected row shows the focus ring while the list has the keyboard.
- [ ] Making a stash (⌥⌘S) adds its row with a short fade and slide. Popping it removes the row and brings back the WIP row. Dropping removes it. A `git stash` in a terminal shows up through the watcher.
- [ ] With a search showing, no stash rows. Closing the search brings them back.
- [ ] Scrolling to load older pages brings in stashes whose bases were on those pages, at their places.
- [ ] Settings ▸ Appearance has the switch "Stashes in history", on by default. Turning it off removes every stash row and lane at once, and the sidebar still lists them.
- [ ] With reduced motion on, a new stash row appears without sliding, and the reveal scroll jumps.
- [ ] No gradient, shadow or new border appears. The colours are all existing tokens (`git diff theme.json` is empty).
- [ ] VoiceOver on a stash row reads "Stash stash@{n}, <message>, on <branch>, <date>, made on <id>".
