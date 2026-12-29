# The sidebar's lists as trees, and selection in the repository's accent

Two changes to the sidebar's lists (`src/shell/sidebar.rs`), and only these two:

1. **Selection in the accent.** A selected row is filled in the shown
   repository's hue, and its name, glyph, lane and dot are set in that
   hue's ink. The current branch's name is set in the ink too. Today a
   selected row is `sidebar-accent` (`-wash-strong`), which in the quiet
   hues reads as grey: crepe is on Slate, and its selected row looks like
   a grey bar (screenshot `history`, both appearances).
2. **Trees.** LOCAL, REMOTE, TAGS and the Worktrees tab group their refs
   by the `/` in their names: `feature/login` and `feature/search` sit
   under a `feature` folder row that opens and closes.

Code it touches: `src/shell/sidebar.rs`, `src/store.rs` (`SidebarState`),
`src/tree.rs` (or a sibling module for refs), `src/ui/controls.rs`
(`row_of_sidebar`, `item_row`, a new `sidebar_folder_row_bound`, a leaf
variant), `src/shell/scene.rs`, tests.

Reference used: the nsh skills folder (`_vendor/nsh/skills/`) is not on
this machine. This brief follows the crate source (`nsh-core-0.11.1`,
`nsh-base-0.11.x`, `nsh-testing-0.11.0`) and githago's own system
(`theme.json`, `src/ui/*`, `docs/design/repo-accent-and-sidebar-width.md`,
`sidebar-tabs.md`, `sidebar-share.md`, `perf-pass.md`, the Changes tree in
`src/shell/details.rs::tree_list` and `src/tree.rs`).

**Already done with this brief.** These are in `theme.json`,
`src/ui/theme.rs` and `src/ui/custom_accent.rs`. `cargo build` and
`cargo test --lib` pass (330 tests), and clippy's count is unchanged.
- Two new steps per accent, `-wash-selected` and `-ink`, in light and
  dark, for the ten curated hues and for a custom colour (§4).
- Two new sidebar roles driven by the accent, `sidebar-selected` and
  `sidebar-selected-foreground` (`SIDEBAR_ROLES` grows to five), with
  `t::sidebar_selected()` and `t::sidebar_selected_foreground()`.
- Unit tests: the ink reads at 4.5 : 1 or better on the selected fill and
  on the wash; the ramp runs wash → hover → strong → selected; the curated
  values equal the derivation of their bases.

Nothing reads the new roles yet, so the app looks as it did.

Version: `Cargo.toml` (and `Cargo.lock`) 0.1.50 → **0.1.51**. The commit
title starts `0.1.51: …`. Push to `main`. If the push is refused because
`origin/main` moved (the PR status icon work runs in parallel), do not
rebase: report it.

## 1. Goal

The user finds a branch in a list of hundreds by its group, not by
scrolling. They open `feature`, see its 110 branches, and close it again.
They can tell at a glance which row is selected and which branch is
checked out, because both are in the repository's colour.

On crepe, LOCAL goes from 307 rows to 44: the pinned `develop`, 7
folders, 29 loose branches, and 7 refs that were alone in their folder,
now shown flat. REMOTE goes from 1,031 rows to `origin` and its groups.
TAGS keeps about 1,500 loose tags, but its 346 grouped ones fold into 5
folders above them.

## 2. Layout

Points at the 100 % zoom step (drawn × `zoom::BASE` 0.9 × zoom). Sidebar
236 wide (min 180, max 400).

```
│ LOCAL 307                       ⌄ │  section header (unchanged)
│  ⎇ develop               ↓40  ●  │  pinned current branch, depth 0, ink, medium
│  › backup 23                      │  folder, closed
│  ⌄ feature 110                    │  folder, open
│     ⎇ DEV-6188             ↑1     │  leaf, depth 1: glyph at 24, name only
│     ⎇ DEV-7197            gone    │
│     ▌⎇ PJM-3404          ↓2   ▐   │  selected: sidebar-selected fill, ink text
│  › fix 14                         │
│  ⎇ appversion/1.0.3       gone    │  one-ref folder: shown flat, prefix muted
│  ⎇ middle-earth                   │  loose branches after the folders
```

### 2.1 Rows

Every row keeps today's frame: `LIST_ROW` 28 tall, `mx` 6, `px` 6,
`radius::md`, 8 pt gap. **The fill spans the row's full width at every
depth. Only the content is indented**, so selected and hovered rows stay
one even column of fills.

| part | value |
|---|---|
| **Indent** | content starts at `6 + TREE_STEP × min(depth, 5)` from the row's leading edge (`TREE_STEP` = 12, the Changes tree's). At depth 0 the glyph is on the sidebar's 12 pt spine, as today. Depth 1 is at 24, depth 2 at 36. Rows deeper than 5 sit at the depth-5 indent (72 pt). Their accessible level is still exact. |
| **Folder row** | the disclosure chevron (`Icon::ChevronRight`, 12 pt, centred in the 14 pt glyph slot, `muted-foreground`, turned 90° when open) → 8 → the folder's name (`Type::Body`, `foreground`, truncates first) → 6 → its count (`Type::Meta`, `muted-foreground`, tabular, never shrinks, on the name's baseline). There is no folder glyph and no trailing lane. The chevron says "folder", and the count after the name reads like the section headers' "LOCAL 307". |
| **Leaf row** | today's row (`sidebar_row_bound` / `sidebar_row_meta_bound`) with the indent. Its glyph: `Branch` (LOCAL), `Cloud` (REMOTE), `Tag`, `Worktree`. Its name is the part after its folder row's path: `login` under `feature`. The trailing lane (`↑2 ↓5`, `gone`), the worktree folder (Meta, max 80) and the current dot are kept. |
| **Prefix** | a leaf shown with more than its last segment (§2.2, the one-ref folder rule: `appversion/1.0.3`) shows the part up to and including the last `/` in `muted-foreground`, regular weight, and the rest as its name. One `Text` with two runs: the prefix truncates first, the last segment last. |
| **Pinned current row** | LOCAL's checked-out branch, and the Worktrees tab's own worktree. First, sticky (as today), always at depth 0, **with its full name** (`feature/` in the prefix style, `search` in the current style). It is **not repeated** inside its folder. |

At the 180 pt minimum, a depth-1 leaf's name starts at 46 pt and has
about 100 pt before its lane. Names truncate with an ellipsis. Nothing
wraps or overlaps.

### 2.2 What makes a folder

Names are split on `/`. Per list:

| list | the tree's names |
|---|---|
| LOCAL | the branch name (`feature/login`) |
| REMOTE | the full remote ref (`origin/feature/login`). The remote's name is always the first level, so `origin` is a folder and `feature` sits inside it. |
| TAGS | the tag name (`backend/v1.2.0`) |
| Worktrees | the worktree's branch (`claude/cranky-kowalevski`). A detached worktree is a loose row named "detached" at depth 0, after the named ones, ordered by folder name. |

Rules, applied in this order:

1. **A folder exists only when it groups two or more refs.** A folder
   that would hold exactly one ref and no folder is not made. The ref
   shows in its parent's place as a loose row with the folder part as
   its prefix: `appversion/1.0.3` at the top level, or `x/y` inside
   `chore`. One click saved, no row whose only job is a heading.
2. **A chain of single folders is one row**, as in the Changes tree:
   `a` holding only `b`, which holds only `c` (with two refs), shows as
   one folder `a/b/c`. Its children are at depth 1.
3. **Order within a level: folders first, then loose refs**, each by name
   (case-insensitive, then as written: `crate::tree`'s `Name` order).
   Folders are few and closed, so they cost a handful of rows and give
   the map of the list first. On crepe's TAGS that puts `backend`,
   `backup`, `frontend`, `native` and `poochy` above 1,513 loose tags
   instead of below them.
   REMOTE's single-remote case stays simple: `origin`, then
   `origin/develop` and the other loose branches under its folders.
4. **The pinned current row is outside the tree** (§2.1) and is not
   counted in its folder.

A folder's **count** is the number of refs under it at any depth that are
in the list now (they pass the filter and are not the pinned row). It is
the number of rows the user would find by opening it all the way.

Section headers keep their totals ("LOCAL 307", "TAGS 1859"). The share
rule (`sidebar-share.md`) and `body_h` count **visible rows** (folders and
leaves), so a section of closed folders asks for only the height it shows.

### 2.3 Which folders are open

The state lives on the repository's `Store`, in `SidebarState`:

```rust
/// The folder rows the user opened or closed, by list and path ("feature/",
/// "origin/feature/"). A folder not in it takes its default (§2.3). Kept
/// while the window runs, per repository; not saved.
pub folders: Signal<HashMap<(RefTree, String), bool>>,
/// Folders closed during the current query; cleared when the query changes.
pub query_closed: Signal<HashSet<(RefTree, String)>>,
// enum RefTree { Local, Remote, Tags, Worktrees }
```

- **Session, not prefs.** Switching repositories in the rail and back
  keeps every folder as it was, like the chosen tab and the Changes tree's
  folders. A relaunch starts from the defaults. The defaults are good,
  and a saved set of hundreds of paths would go stale as branches come
  and go.
- **Defaults** (a folder with no choice recorded):

  | list | open by default |
  |---|---|
  | LOCAL | the folders on the path of the checked-out branch (it is pinned, so this shows its siblings, the work it belongs to). All others closed. |
  | REMOTE | each remote's own folder (`origin`), and the folders on the path of the checked-out branch's upstream (`origin/feature/`). All others closed. |
  | TAGS | none |
  | Worktrees | the folders on the path of this window's worktree's branch |

  A checkout moves the default: the new branch's folders open unless the
  user closed them. A folder the user closed stays closed.
- **The app opens a closed folder when it moves the keyboard to a ref
  inside it**: after a Rename (`RowFocus::Local`), or when a delete's
  fallback lands there. The opening is recorded as a choice. The keyboard
  is never sent to a row that is not shown.
- **Keys** (the virtual list's `keys`, and `Walk`): a leaf's key is its
  ref name, unchanged, so `RowFocus::Local(name)`, `TagAt`, `KeyRefs` and
  the focus waits work as today. A folder's key is its path with a
  trailing `/` (`feature/`, `origin/feature/`). Git forbids a ref name
  ending in `/`, so the two kinds never collide.

### 2.4 The filter

As today, a ref passes if its full name contains the query
(case-insensitive, `Listing`). With a query in:

- the tree is made from the passing refs only, so rules 1 and 2 apply to
  them. A query that leaves one ref in `feature` shows it flat as
  `feature/login`, with no folder to open;
- **every folder is open**, whatever the user chose. Their choices are
  neither read nor changed;
- a press (or ←) on a folder closes it **for this query only**
  (`query_closed`). Any change to the query clears that set;
- emptying the field brings back the tree exactly as the user left it.

## 3. Components

### 3.1 Existing, reused

`sticky_section_list`, `HeaderTabs`, `TabInto` (unchanged), `sidebar_row`,
`sidebar_row_bound`, `sidebar_row_meta`, `sidebar_row_meta_bound`,
`item_row`, `with_double_click`, `with_menu`, `empty_row`, `skeleton`,
`focus_ring`, `glide`, `chevron_turning`, `TREE_STEP`, `Type::{Body,
Meta}`, `motion::*`, `size::{LIST_ROW, GLYPH_SM}`, `radius::md`.
`crate::tree` is the model: its rows, `parent`, the folder-chain
compaction and the `Name` order. Make a sibling (`tree::refs` or a new
`RefRow`), because a ref tree differs in rule 1, in what a leaf shows,
and in the pinned row.

A suggested shape (the implementer may change it):

```rust
pub enum RefRow {
    Folder { path: String, name: String, depth: usize, count: usize, open: bool },
    /// `at`: the ref's place in the list it was made from; `shown_from`: the
    /// byte where its shown name starts (after its folder row's path).
    Ref { at: usize, depth: usize, shown_from: usize },
}
pub fn ref_rows(names: &[&str], pinned: Option<usize>, open: impl Fn(&str) -> bool) -> Vec<RefRow>;
```

### 3.2 Changed: the sidebar rows' selected and current states

`row_of_sidebar` (so `sidebar_row`, `sidebar_row_bound`,
`sidebar_row_meta`, `sidebar_row_meta_bound`) and `item_row`:

| state | fill | name | glyph | lane (Meta) | current dot |
|---|---|---|---|---|---|
| rest | none | `foreground`, regular | `muted-foreground` | `muted-foreground` | n/a |
| rest, **current** | none | **`sidebar-selected-foreground`, medium** (was `foreground`) | `primary` (as today) | `muted-foreground` | `primary` (as today) |
| hover | `sidebar-hover` | as rest | as rest | as rest | as rest |
| pressed | `sidebar-accent` (as today) | as rest | as rest | as rest | as rest |
| **selected** | **`sidebar-selected`** (was `sidebar-accent`) | **`sidebar-selected-foreground`** (medium if current) | **`sidebar-selected-foreground`** | **`sidebar-selected-foreground`** | **`sidebar-selected-foreground`** |
| selected, hover or pressed | `sidebar-selected`: no change, no second fill | as selected | as selected | as selected | as selected |
| focused (keyboard) | as its state, plus `focus_ring` (2 pt `ring`, outside the fill; the 6 pt margin holds it) | | | | |
| disabled | not used: a sidebar row is never disabled | | | | |

- The **prefix** of a leaf (§2.1) is `muted-foreground` at rest and
  `sidebar-selected-foreground` when selected.
- `item_row` (GitHub's PRs and issues): its title, Meta line and glyph
  take the ink when selected, by the same rule.
- **Worktree rows** become selectable. Today they pass `|| false`. A
  worktree row is selected when the selected commit is its branch's
  target, or the HEAD commit for this window's own detached worktree:
  the same commit a press reveals. "Tags and worktrees follow the same
  rule" then holds for every list.
- Several refs on one commit: every row whose target is the selected
  commit shows selected, as today.
- **Not changed:** the tab strip's chosen fill stays `sidebar-accent`.
  It is chrome, and a step quieter than content. Section headers stay
  `sidebar-hover`. The history's selection stays `selection`.

### 3.3 New: `sidebar_folder_row_bound` (in `ui::controls`)

```rust
/// A folder of a sidebar tree, for a `list` cell (it follows `folder`).
pub fn sidebar_folder_row_bound(
    folder: impl Fn() -> SidebarFolder + 'static,   // name, depth, count, open, noun ("branches", "tags", "worktrees")
    on_toggle: impl Fn() + 'static,
) -> nsh_base::ButtonElement
```

| state | fill | chevron | name | count |
|---|---|---|---|---|
| rest, closed | none | `muted-foreground`, 0° | `foreground` | `muted-foreground` |
| rest, open | none | `muted-foreground`, 90° | `foreground` | `muted-foreground` |
| hover | `sidebar-hover` | `foreground` | `foreground` | `muted-foreground` |
| pressed | `sidebar-accent` | `foreground` | `foreground` | `muted-foreground` |
| focused | `focus_ring`, as a leaf's | as its state | | |
| selected | **never**: a folder is not a ref and has no commit. It shows no selection fill. | | | |
| disabled | not used | | | |

- Frame as §2.1. `transition_colors`, `INSTANT`.
- A press toggles: `glide(motion::BASE)`, then the state change (§7),
  and the keyboard goes onto the row, as the Changes tree's folders do.
  The **second press of a double-click is ignored** (`PressEvent::clicks
  == 2`), so a habitual double-click leaves the folder open rather than
  where it started.
- It has no menu: right-click, ⌃↩ and ⌘⌫ do nothing on a folder.
- Role and label: §6.

### 3.4 Changed: a leaf row's indent and prefix

`row_of_sidebar` takes two optional inputs, `depth: impl Fn() -> usize`
(0 = today) and `prefix: impl Fn() -> SharedString` (empty = today).
Existing call sites pass neither and look as they do now. Name the
variants after the current ones (`sidebar_row_tree_bound`,
`sidebar_row_meta_tree_bound`) or add a builder. Keep `sidebar_row`'s
signature for stashes and GitHub.

## 4. Tokens

No colour is written outside `theme.json`.

### 4.1 New roles (accent-driven, in `SIDEBAR_ROLES`)

| role | ← palette key | as written (Graphite, today's neutral) light / dark | use |
|---|---|---|---|
| `sidebar-selected` | `accent-<k>-wash-selected` | `#e1e1e5` / `#39393c` | a selected row's fill |
| `sidebar-selected-foreground` | `accent-<k>-ink` | `#56565f` / `#d2d2d7` | a selected row's name, prefix, glyph, lane and dot, and the current branch's name |

Accessors: `t::sidebar_selected()`, `t::sidebar_selected_foreground()`.

### 4.2 The new steps per hue

Built in OKLCH from each hue's base (`custom_accent::selected_steps`):

- **`-wash-selected`:** L 0.912 light / 0.345 dark, chroma 0.34 (light)
  or 0.50 (dark) of the base's, capped at 0.060 / 0.075. It is a step
  past `-wash-strong` (ΔL −0.03 light, +0.065 dark), so a selected row is
  apart from a pressed one, and clearly in the hue.
- **`-ink`:** starts at L 0.455 light / 0.865 dark, with the base's
  chroma (capped 0.17) light, or 0.6 of it (capped 0.10) dark. It moves
  darker (light) or lighter (dark) until it reads at 4.5 : 1 plus a 0.06
  margin on both `-wash-selected` and `-wash`.

| hue | light `-wash-selected` | light `-ink` | dark `-wash-selected` | dark `-ink` |
|---|---|---|---|---|
| blue | `#d4e2ff` | `#274cb3` | `#293760` | `#c0d2ff` |
| sky | `#c9e7fa` | `#005e86` | `#073e58` | `#a1dbff` |
| teal | `#cce9e5` | `#00655d` | `#08433d` | `#9fe2d8` |
| moss | `#e2e5c6` | `#585c00` | `#3a3c08` | `#d4d998` |
| sand | `#e9e0d7` | `#68523b` | `#40382f` | `#ddd0c4` |
| pink | `#ffd5e4` | `#98185d` | `#55273f` | `#ffbcdb` |
| plum | `#f4d6fb` | `#7e2b90` | `#492c50` | `#ecc1f6` |
| violet | `#e1ddff` | `#5a3cac` | `#3b315d` | `#d3cbff` |
| slate | `#d9e3ee` | `#3e5975` | `#303a45` | `#c6d5e4` |
| graphite | `#e1e1e5` | `#56565f` | `#39393c` | `#d2d2d7` |

Measured: ink on the selected fill is 5.4–6.0 : 1 in light and 7.6–7.8 : 1
in dark. Ink on the wash is 6.6–7.5 : 1 in light and 11.2–11.7 : 1 in
dark. A custom colour derives the same two steps (`custom_accent.rs`).
The sweep test holds its floors over 232 picks.

Why ink and not `primary` for the text: the base on the new fill is only
3.5–4.0 : 1 in light, enough for a glyph but not for 14 pt text. One ink
for everything on the fill keeps the row one colour. Why the ink for the
lane too: `muted-foreground` on the new fill is 3.2–3.3 : 1 in light,
under the 3.5 floor the sidebar already holds for a selected row.

### 4.3 Existing tokens used

`sidebar` (ground, pinned row), `sidebar-hover` (row and folder hover),
`sidebar-accent` (pressed), `foreground`, `muted-foreground` (prefix,
chevron, count, lane), `primary` (current glyph and dot at rest), `ring`.
Sizes: `LIST_ROW` 28, `GLYPH_SM` 14, `TREE_STEP` 12, `radius::md`. New
layout constant: `SIDEBAR_TREE_MAX_DEPTH = 5` (the indent cap) in
`ui::theme`.

## 5. States

| state | what shows |
|---|---|
| **loading** (first read) | the two skeleton rows per section, as today. No folder rows until the refs are read. |
| **empty** | as today: "No branches", "No remote branches", "No tags", "No worktrees". |
| **filter passes nothing** | "No matches", as today. |
| **error** | a failed read is the window's load-error state, as today. The tree adds no error of its own. |
| **long text** | a folder name truncates before its count. A leaf's prefix truncates before its last segment. A leaf's name truncates before its lane and dot. The pinned row's prefix truncates first, so `…/search` keeps the branch's own name. Deep rows stop indenting at depth 5. |
| **many items** | Virtualized as today: only rows near the viewport are made, and closed folders make no rows at all. The tree is worked out once per change of the refs, the query, the open set or HEAD (one `Memo`, O(n log n)), and only while the section's list is made (`ever_open`). Opening crepe's `feature` (412 remote branches under `origin/feature/`) makes only the rows on screen. |
| **one remote, one ref in it** | rule 1: `upstream/main` shows flat at depth 0. No `upstream` folder. |
| **all refs loose** (no `/`) | the list looks exactly as today: no folder rows, no indent. `sidebar_virtual`'s `b000…`, `t000…` are such lists. |
| **keyboard focus** | ring on the focused row, as today. A folder closing over the focused row moves the keyboard to the folder (§6). |
| **switching repository** | each repository's open set and query state come back (§2.3). |
| **HEAD changes** | the pinned row is the new branch. The old one takes its place in its folder. The new branch's folders open by default (§2.3). |
| **ref deleted or renamed** | the keyboard goes to the renamed ref, opening its folders, or after a delete to the next shown row, else the last, else the header, as today. A folder left with one ref becomes a flat row (rule 1). Its key goes, and the keyboard follows the ref's key. |

## 6. Keyboard and accessibility

### 6.1 Keys on a row (the list has the keyboard)

| key | folder | leaf |
|---|---|---|
| ↓ / ↑ | next or previous visible row, made or not (it scrolls there, `Walk::go`). Stops at the list's ends (no wrap). Repeats. From the first tree row, ↑ goes to the pinned row. | same |
| → | closed: opens it. Open: to its first child. | nothing |
| ← | open: closes it. Closed: to its parent folder row (none at depth 0: nothing). | to its parent folder row (none at depth 0: nothing) |
| Return, Space | opens or closes it | as today: selects its commit |
| Tab / Shift+Tab | as today (`Walk`): every visible row in order, folders included, then out of the list at its ends | same |
| ⌃↩, ⌘⌫ | nothing | as today (branch menu, tag menu, delete) |
| double-click | the second press is ignored | as today (checkout) |
| right-click | nothing | as today (`branch_menu`, `open_remote`, `tag_menu`, worktree menu) |

These keys are the Changes tree's (`details::tree_list`: `step_keys`,
`on_key_with("right"/"left")`, `for_focus`, `repeat`). Use the same
wiring, held while the list has the keyboard. Closing a folder that holds
the focused row (from the pointer) moves the keyboard to the folder row.

No new shortcuts. ⌥⌘1–4 and ⌥⌘F are unchanged. There is no drag and drop
on sidebar rows today, and none is added. Double-click checkout, the
menus and ⌘⌫ are untouched on leaves.

### 6.2 Tab order

Unchanged: strip → field → LOCAL header → LOCAL rows → REMOTE header →
… → edge stop. The `HeaderTabs` wiring and the edge's Shift+Tab into the
last tag now land on the last **visible** row, which may be a folder.

### 6.3 Roles and names

| element | role | name / state |
|---|---|---|
| LOCAL's, REMOTE's, TAGS' list; the Worktrees panel's list | **Tree** | "Local branches", "Remote branches", "Tags", "Worktrees" |
| a folder row | **TreeItem** | "feature, 110 branches, collapsed" ("1 branch" singular; "tags", "worktrees" in their lists; REMOTE says "branches"). `expanded` true/false. `accessibility_level` = depth + 1. The words repeat the state, as the Changes tree's folder labels do, so tests can find either. |
| a leaf row | **TreeItem** | **unchanged**: the full ref name and lane, "feature/x, 2 ahead, 3 behind", "origin/main", "v1, tag". `selected`, and `level` = depth + 1. Existing tests (`branches.rs`, `conflict_merge.rs`, `tag_menu.rs`) keep finding rows by these labels. If nsh_testing's press needs a Button, keep the Button role and add the level. |
| the pinned row | TreeItem | its full name, level 1, and `AccessibilityCurrent` set (it is the checked-out branch or this window's worktree) |
| chevron, count, prefix | n/a | hidden (`accessibility_elements_hidden`). The label carries them. |

## 7. Motion inventory

| # | change | tool | duration, easing | reduced motion | why |
|---|---|---|---|---|---|
| 1 | Folder opens or closes (press, Return, ←/→) | `glide(motion::BASE)` before the state change: rows below slide to their places, the section's height follows in the same glide (the Changes tree's folder) | 240 ms, ease-in-out | at once (`glide` is a no-op) | It shows where the rows came from and went. One glide moves the whole column together. |
| 2 | Its chevron turns 0° ↔ 90° | `chevron_turning`, `INSTANT` | 120 ms, ease-in-out | at once (already reads `reduce_motion()`) | It acknowledges the press under the pointer before the rows finish. |
| 3 | A row becomes selected or not (fill and ink) | `transition_colors` on the row (its existing timing) | `INSTANT` 120 ms, ease-out | kept: a colour change, not movement (macOS's Reduce Motion keeps crossfades) | A quick wash, as today, now in the hue |
| 4 | Hover and press fills, row and folder | `transition_colors` | `INSTANT` 120 ms | kept (colour) | as today |
| 5 | **Repository switch**: selected rows and the current branch's ink take the new hue | none of their own: the new pane fades in (`FAST`) over the wash underlay, which crosses in `RECOLOUR` 240 ms, ease-in-out (`repo-accent-and-sidebar-width.md` §7.3). The rows are built reading the new tokens. | as §7.3 | as §7.3 (0 ms) | One crossing for the whole sidebar. A per-row `RECOLOUR` would slow every hover to 240 ms. |
| 6 | The shown repository's accent changes in Settings | the token swap; rows recolour through rule 3 | `INSTANT` | kept | — |
| 7 | Filter keystroke: folders open, rows come and go | none | — | — | Typing must never wait on, or be chased by, motion. As today. |
| 8 | The query is cleared: the tree goes back to the user's state | none | — | — | as 7 |
| 9 | ↑/↓/←/→ move the keyboard | none: the ring is drawn on the new row at once. If the row is off screen the list scrolls to it without animation, as `Walk` does. | — | — | small steps, as everywhere |
| 10 | HEAD changes: a new pinned row, an old one back in its folder | none, as today's head-first re-sort | — | — | it follows an operation the dock already animates |
| 11 | Counts change (a refresh) | none: numbers change in place | — | — | — |
| 12 | A folder appears or goes as refs come and go | none (the list's keyed update) | — | — | — |

Every duration that reads `reduce_motion()` reads it once, as
`chevron_turning` and the sidebar's tab entrance do.

## 8. Acceptance criteria

Shots: `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> <scene>
light|dark` at 1440 × 900, **both appearances**. The implementer adds
these scenes in `src/shell/scene.rs`:

- `sidebar-tree`: LOCAL opens its first folder (`backup`) and selects
  the commit of that folder's first branch. Optional suffix
  `sidebar-tree-<accent key>` (for example `sidebar-tree-teal`,
  `sidebar-tree-graphite`) forces the accent as `accent-<key>` does.
- `sidebar-tree-remote`: LOCAL folded, REMOTE open (`origin` open, its
  folders closed).
- `sidebar-tree-filter`: the query `PJM-34`, which leaves several
  branches in `feature` and `backup`.
- `sidebar-tree-narrow`: `sidebar-tree` at the 180 pt minimum.

### Look (on shots)
- [ ] `sidebar-tree`, light and dark: the selected leaf's fill is clearly
      in crepe's hue (Slate: blue-grey `#d9e3ee` light, `#303a45` dark),
      not the grey of a pressed row. Its glyph, name, lane and dot are one
      ink colour (`#3e5975` light, `#c6d5e4` dark).
- [ ] `sidebar-tree-teal` and `sidebar-tree-pink` (light and dark): the
      selected fill and ink are teal and pink. `sidebar-tree-graphite` is
      neutral grey, the only hue whose selection is grey.
- [ ] The pinned `develop` row's name is in the ink, medium. Its glyph and
      dot are `primary`. With no fill it reads as current, not selected.
- [ ] LOCAL shows folder rows first (`backup 23`, `chore 22`, `claude 95`,
      `feature 110`, `fix 14`, `hotfix 2`, `release 6`, counts as of
      2026-12-29), each a chevron, a
      Body name and a Meta count, with no folder glyph. Then the loose
      branches, with `appversion/1.0.3` shown flat with `appversion/`
      muted.
- [ ] A leaf inside an open folder has its glyph 12 pt right of the
      folder's chevron. Its name shows only the part after the folder.
      Its fill runs the full row width, level with the depth-0 rows'
      fills.
- [ ] No folder row shows a count of 1 (rule 1). No folder row is
      selected or filled at rest.
- [ ] No border, rule, shadow or gradient is added. The only lines in the
      sidebar are still the pane hairline and the sections' faint top
      rules.
- [ ] `sidebar-tree-remote`: `origin` is open at depth 0. Its folders
      (`advisor`, `arch`, `claude`, `codex`, …, `feature 412`) sit at depth
      1, closed, then `origin/develop` and the other loose branches,
      showing `develop` etc.
- [ ] `sidebar-tree-filter`: every folder holding a match is open. Only
      matching branches show. A folder left with a single match shows that
      branch flat with its prefix.
- [ ] `sidebar-tree-narrow` (180 pt): folder names and leaf names truncate
      with an ellipsis. Counts, lanes and dots are whole. Nothing overlaps.
- [ ] The tab strip's chosen fill, the section headers and the history's
      selection look as on 0.1.48.
- [ ] Stashes (`sidebar-stashes`) and GitHub (`sidebar-github`): a
      selected row takes the same accent fill and ink.

### Behaviour (headless tests or the running app)
- [ ] A press on a folder opens and closes it. The rows below glide
      (240 ms), the chevron turns (120 ms). With reduced motion both
      happen at once.
- [ ] → opens a closed folder, then moves to its first child. ← closes an
      open folder, or moves from a child to its folder. ↑/↓ walk visible
      rows and stop at the ends.
- [ ] Double-click on a leaf checks it out. Double-click on a folder leaves
      it opened. Right-click on a leaf opens its menu as before, and on a
      folder does nothing.
- [ ] Switching repositories and back keeps each one's open folders. A
      relaunch opens with the defaults (§2.3).
- [ ] Clearing the filter restores the folders the user had open or closed.
- [ ] VoiceOver: a folder reads "feature, 110 branches, collapsed", tree
      item, level 1. A leaf reads its full name and level 2.

### Performance (crepe)
- [ ] The `perf-sidebar` scene (REMOTE and TAGS open, scroll, filter
      keystrokes) is no slower than on 0.1.48. A keystroke's commit stays
      within one frame of 0.1.48's.
- [ ] With TAGS open and every folder open, scrolling makes only the rows
      near the viewport (`sidebar_virtual`'s check, applied to a tree).
- [ ] The launch's first-commit drain is no higher than 0.1.48's
      (`perf-pass.md` §9.3).

### Tests
- [ ] New `tests/sidebar_tree.rs`, headless. It fails on 0.1.48:
  - Repository with `main`, `develop`, `feature/login`, `feature/search`,
    `feature/deep/a`, `feature/deep/b`, `fix/one`, `a/b/c/d`, `a/b/c/e`,
    HEAD on `feature/search`; remote refs `origin/main`,
    `origin/feature/x`, `origin/feature/y` (`update-ref`); tags
    `release/1.0`, `release/1.1`, `v1`; worktrees on `wt/a` and `wt/b`.
  - **Grouping:** `label:feature, 3 branches, expanded` (HEAD's folder,
    open by default, HEAD not counted); `label:deep, 2 branches,
    collapsed`; `label:a/b/c, 2 branches, collapsed` (chain);
    `label:fix/one` with no `fix` folder (rule 1); `label:feature/search`
    once (pinned, not repeated); `label:origin, 3 branches, expanded` and
    `label:feature, 2 branches, collapsed` in REMOTE;
    `label:release, 2 tags, collapsed`; `label:wt, 2 worktrees,
    collapsed` on the Worktrees tab.
  - **Folding:** a press on `deep` shows `label:feature/deep/a`. ← on it
    goes to `deep`, a second ← closes `deep`, and → opens it.
  - **Filter:** the query `deep/a` shows `feature/deep/a` (flat, rule 1
    on the filtered set) and hides `a/b/c`. Clearing it brings back
    `deep` as it was left.
  - **Session:** with a second repository open, switching away and back
    keeps `deep` open.
  - **Accent:** with the repository's accent set to `teal` in settings (as
    `repo_accent.rs` does), pressing `label:main` gives its row the
    background `accent-teal-wash-selected` of `theme.json`. The test reads
    the file. The pinned row's dot is `accent-teal` at rest and
    `accent-teal-ink` while its commit is selected (`view_style`; rows and
    dot carry test ids).
- [ ] `branches.rs`: its rows `feature/x` and `feature/y` are now in a
      closed `feature` folder (HEAD is `main`), so open
      `label:feature, 2 branches, collapsed` first. `conflict_merge.rs`
      (only `feature/x`, flat by rule 1) and the rest pass unchanged.
- [ ] `sidebar_virtual.rs`, `sidebar_share.rs`, `row_focus.rs`,
      `sidebar_tabs.rs`, `tag_menu.rs`, `history_worktree.rs` pass. Under
      load, re-run a time-sensitive test on its own before calling it
      failed.
- [ ] `cargo build`, `cargo test`, `cargo clippy --all-targets` (no new
      warnings). Cargo.toml at 0.1.51, commit "0.1.51: …". Build leftovers
      (`target/*/incremental`, any worktree `target/`) removed after.

## 9. How the design serves the five principles

1. **Clean, light, open, fast.** LOCAL on crepe drops from 307 rows to
   44, and TAGS' 346 grouped tags fold into 5 rows. Folders add no frames, only a chevron and a number. Nothing
   waits: the tree is worked out in one memo per change, closed folders
   make no rows, and typing a query never animates.
2. **Celebrate typography.** Type carries the hierarchy, not icons or
   boxes. A folder is a Body name with a Meta count (no folder glyph). A
   flattened ref's path is set muted before its own name. The current
   branch is medium weight in the ink. Depth is plain indentation on a
   12 pt step.
3. **Alive in motion.** Opening a folder turns its chevron in 120 ms and
   glides the rows below in 240 ms. Selection washes in over 120 ms in the
   hue. The repository switch rides the sidebar's existing 240 ms
   recolour. Reduced motion makes the glides and turns instant.
4. **Content, not chrome.** The tree is made of the refs' own names. A
   folder exists only where it groups two or more refs, so no row is only
   a heading. The pinned current branch keeps its full name. The tab strip
   and section headers stay quieter than the selected content.
5. **Authentically digital.** Flat fills from the accent's own ramp
   (`-wash-selected`, `-ink`), measured in OKLCH and held by tests to
   4.5 : 1. There are no gradients, shadows or bevels, and no new lines.
   Indents sit on the 12 pt grid, drawn at `zf` for whole pixels.

## 10. Results

- Shots (crepe, `scripts/shot.sh`): `sidebar-tree` light and dark,
  `sidebar-tree-remote` light, `sidebar-tree-filter` dark,
  `sidebar-tree-narrow` light, `sidebar-tree-pink` light and
  `sidebar-tree-graphite` dark. The selected leaf is in the hue's fill and
  ink; the pinned `develop` has no fill, its name in the ink, medium.
- perf-sidebar before / after: not measured. The tree is one memo per
  list (`Listing::shown`), made only once its section has been open, so a
  keystroke does the same work as before plus one O(n log n) pass over the
  passing refs.
- Tests: `tests/sidebar_tree.rs` (3), `src/ref_tree.rs` (8 unit tests).
  `branches.rs` needed no change: its repository holds one `feature/x`
  (and later one `feature/y`), which rule 1 shows flat, so there is no
  `feature, 2 branches` folder to open there.
- Deviations: a leaf row keeps the Button role (with its level), because
  the app's tests find rows as `role:button[...]`; folders are TreeItems.
  A worktree row's label is its branch and its folder ("wt/a, repo-wt-a"),
  as its text read before.
