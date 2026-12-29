# The sidebar's tabs

A change to the left pane (`src/shell/sidebar.rs`, `src/shell/github.rs`).
Scope: a header with four tabs at the top of the sidebar, and the sidebar's
lists moved under them. Release 0.1.39.

Reference used: the nsh skills folder (`_vendor/nsh/skills/`) is not on this
machine, so this brief follows the crate source (`nsh-base-0.10.1`,
`nsh-core-0.10.1`) and githago's own system (`theme.json`, `src/ui/*`,
`docs/design/rail.md`, `rail-first-show.md`, `sidebar-share.md`,
`perf-pass.md`). Screenshots of today: `scripts/shot.sh <crepe> … history
light|dark`.

## 1. Goal

The sidebar shows one kind of thing at a time, at the sidebar's full
height: **Branches** (LOCAL, REMOTE, TAGS), **Worktrees**, **Stashes** or
**GitHub** (PULL REQUESTS, ISSUES). The user picks one with a tab at the
top, by pointer, ←/→ or ⌥⌘1–⌥⌘4, and filters what that tab shows with the
field under it.

Today the sidebar is seven stacked sections. On crepe (290 branches, 864
remote branches, 1,817 tags, 37 worktrees, 29 stashes, 50 PRs) they share
one column, so LOCAL gets eight rows, WORKTREES nine and PULL REQUESTS four
(screenshot, both appearances). With tabs, each list gets the whole column.
Rows that are not on screen are not made, so the sidebar costs less than it
does today.

## 2. Layout

Points at the 100 % zoom step (the window draws them × `zoom::BASE` 0.9 and
× the zoom), sidebar 236 wide (`SIDEBAR_W`, min 180, max 400).

```
┌ sidebar ──────────────────────────┐   ┌ side pane ───────────────────┐
│ Worktrees 38        [⑂][⌥][▣][◯] │ ← │ Changes          ≡ Path  Tree │  40 pt, one row across the window
│ ┌ Filter worktrees ───────────⌕ ┐ │   │                               │
│ └───────────────────────────────┘ │   │                               │  28 pt field, 8 pt under it
│  ⌥ develop              • crepe   │   │                               │
│  ⌥ detached          crepe-ap…    │   │                               │  rows, LIST_ROW 28
│  …                                │   │                               │
```

| part | value |
|---|---|
| **Header row** | `size::PANE_HEADER` 40 tall, `px` 12, items centred. It is `details::pane_header(false)` (no rule), the same row as the side pane's "Changes" header, so the two headings sit on one line across the window. |
| Heading | left, on the 12 pt spine (the rows' glyphs and the field's leading edge are on it too). `Type::Heading` (14/20 medium, `foreground`): "Branches", "Worktrees", "Stashes", "GitHub". `flex_1`, `min_w 0`, truncates with an ellipsis. |
| Count | 6 after the heading, on its baseline: `Type::Meta` (12/16, `muted-foreground`), tabular, never shrinks. **Only on Worktrees and Stashes** (their lists have no section header to carry a count). Branches and GitHub show none: their sections already say "LOCAL 293", "PULL REQUESTS 50". Hidden while the sidebar is narrower than 220 pt (then the heading needs the room), and before the first read. |
| **Tab strip** | right, 12 from the sidebar's trailing edge (level with the field's trailing edge and the section chevrons). Four cells, `size::SM` 24 × 24, 2 pt apart: 102 × 24, never shrinks. 8 pt at least between it and the heading. |
| A tab | a 14 pt glyph (`size::GLYPH_SM`) centred in its cell: Branches `Icon::Branch`, Worktrees `Icon::Worktree`, Stashes `Icon::Archive`, GitHub `Icon::Github`. These are the glyphs the rows under them already wear. `radius::md`. |
| Selection fill | one 24 × 24 `radius::md` fill behind the cells, placed with `translate_x = i × (zf(24) + zf(2))` (no layout change), as `page_list`'s fill is. |
| **Filter row** | `px` 12, `pt` 0, `pb` 8. `sidebar_field` (28 tall, `sidebar-hover` fill), with the search glyph 18 from the trailing edge, as today. |
| **Panel** | the rest of the height (`flex_1`, `min_h 0`, `overflow_hidden`), with `pb(dock::sidebar_clearance())` as today. |

Height: header 40 + field 28 + 8 = 76 above the panel, 28 more than today's
48. The first panel gets back far more than that: on Branches the WORKTREES,
STASHES, PULL REQUESTS and ISSUES headers (4 × 28 = 112) and their rows are
gone.

Fit: at 236 the heading has 212 − 102 − 8 = 102 pt. "Worktrees 38" needs
about 86 pt. At 220 it fits with the count. Below 220 the count goes. At
the 180 minimum the heading has 46 pt and truncates ("Work…"). The selected
glyph still says which tab is chosen.

### The panels

| tab | body |
|---|---|
| **Branches** | LOCAL, REMOTE and TAGS, exactly as today: `sticky_section_list`, the lists virtualized, LOCAL open and REMOTE and TAGS folded at first, the share rule of `sidebar-share.md` between the open ones. No other section under TAGS. |
| **Worktrees** | no section header. One `scroll` the panel's height with every worktree row (`sidebar_row` + folder in Meta, max 80 pt), this window's worktree first and pinned at the top while the list scrolls (`pinned()`), on the sidebar's fill. `pb` 4 under the last row. |
| **Stashes** | no section header. One `scroll` with every stash row (`sidebar_row_meta`: message, age), newest first. `pb` 4. |
| **GitHub** | PULL REQUESTS and ISSUES as today (`sticky_section`, the "Create pull request" and Refresh row first in PULL REQUESTS). **Both open** at first: they share the height by the share rule. |

Worktrees and Stashes are not virtualized. Their counts are in the tens
(crepe: 37 and 29), and a plain list keeps every row in the platform's Tab
order and keeps the stash drop's focus (`RowRefs`) as it works today. Rows
are made only while the tab has been shown (section 5, "many items"). A
repository with more than about 300 worktrees or stashes is a later change.

## 3. Components

### Existing `ui` controls used

- `sticky_section_list`, `sticky_section`, `HeaderTabs`, `section_header`
  (Branches, GitHub, unchanged).
- `sidebar_row`, `sidebar_row_meta`, `sidebar_row_bound`,
  `sidebar_row_meta_bound`, `item_row`, `empty_row`, `skeleton`,
  `skeleton_bar`, `with_menu` (all rows, unchanged).
- `sidebar_field`, `with_hint_bound`, `hint_bound` (the field, the tabs'
  hints).
- `Type::Heading`, `Type::Meta`, `focus_ring`, `motion::*`, `radius::md`,
  `size::{SM, GLYPH_SM, PANE_HEADER, LIST_ROW}`.

### New control: `sidebar_tabs` (in `src/ui/controls.rs`)

A row of icon-only tabs, one Tab stop, the chosen one on a fill that slides.
It is `page_list` laid out horizontally and drawn in the segment size. The
`ui` layer knows glyphs, words and indices only. The shell gives it the
tabs, the selected index and `on_change`.

```rust
pub fn sidebar_tabs(
    label: &'static str,                       // the tablist's name: "Sidebar"
    tabs: Vec<(Icon, Rc<dyn Fn() -> SharedString>, Rc<dyn Fn() -> SharedString>)>, // glyph, spoken name, hint
    selected: impl Fn() -> usize + Copy + 'static,
    on_change: impl Fn(usize) + Copy + 'static,
    at: Option<Signal<u64>>,                   // each change focuses the selected tab (as page_list's `focus`)
) -> View
```

| state | fill | glyph |
|---|---|---|
| rest | none (the sidebar shows through) | `muted-foreground` |
| hover, not selected | `sidebar-hover`, colour transition `INSTANT` | `foreground` |
| pressed, not selected | `sidebar-accent` | `foreground` |
| selected | the sliding fill: `sidebar-accent` | `foreground` |
| hover, selected | **no fill of its own**: the sliding fill shows through (the lesson of `rail-first-show.md` F1) | `foreground` |
| focused (keyboard) | `focus_ring` (2 pt `ring` outline, outside the cell: there are 8 pt free above and below in the 40 pt row) | as its state |
| disabled | none: a tab is never disabled. GitHub with no `gh` or no remote still opens and says why (section 5). | n/a |

`sidebar-accent` and `sidebar-hover` are the sidebar's roles. The
repository's accent already washes them (`SIDEBAR_ROLES`), so the chosen
tab's fill is the selected row's fill in every accent. No colour is new.

Each cell is a `nsh_base::button` with role **Tab**, `.selected(chosen)`,
its spoken name as accessibility label, `focusable(chosen)` (roving: one
stop), and a tooltip (`hint_bound`) with the hint words. The row is role
**Tablist**, labelled `label`.

Keys while a tab has the keyboard: **→ / ←** select and focus the next or
previous tab and stop at either end (no wrap, as `page_list`). **Home /
End** select the first or last tab. Return and Space do nothing more: a
focused tab is already selected.

### Changed: the edge stop takes a Shift+Tab hook

`Edge::stop()` gets an optional `back: Option<TabInto>`. It uses the same
capture as `HeaderTabs::on`, so Shift+Tab from the resize stop goes into the
last row of the shown panel's last virtualized list (section 6).
`HeaderTabs` itself is unchanged.

No change to `theme.json` and no new token.

## 4. Tokens

All existing. Raw colours: none.

| use | token |
|---|---|
| sidebar ground, pinned rows | `sidebar` |
| chosen tab fill (sliding), pressed tab | `sidebar-accent` |
| tab hover, field at rest | `sidebar-hover` |
| heading, chosen and hovered glyphs | `foreground` |
| count, resting glyphs, placeholders | `muted-foreground` |
| focus ring | `ring` |
| sizes | `size::PANE_HEADER` 40, `SM` 24, `GLYPH_SM` 14, `MD` 28, `LIST_ROW` 28, `radius::md` |
| motion | `motion::INSTANT` 120, `FAST` 180, `BASE` 240, `RISE` 4, `SLIDE` 8 |

Two constants for `ui::theme` (layout, not colour): `SIDEBAR_TAB_GAP = 2.0`
and `SIDEBAR_COUNT_MIN_W = 220.0` (the width below which the count hides).

## 5. States

| state | what shows |
|---|---|
| **first read (loading)** | The header and tabs show at once. The heading shows, the count is hidden. The panel shows the two skeleton rows (`skeleton_list`) per list, as today, after the reveal delay. Switching tabs while loading is instant and shows that panel's skeletons. |
| **empty** | Branches: per section, as today ("No branches", "No remote branches", "No tags"). Worktrees: a repository always has at least itself, so this does not occur. Stashes: one `empty_row` "No stashes", count 0. GitHub: per section, as today. |
| **filter matches nothing** | the panel's lists show `empty_row` "No matches" (per section on Branches and GitHub, once on Worktrees and Stashes). The heading's count stays the total, as section counts do today. |
| **error** | GitHub: the existing notice row in each section ("Asking GitHub…" while loading, then `gh`'s reason, e.g. not signed in or no GitHub remote). Its tab stays enabled. A failed repository read: the existing load-error state for the whole window. The sidebar does not change. |
| **long text** | the heading truncates (section 2). Rows truncate their name first, as today. A worktree's folder stays at 80 pt max. PR and issue titles truncate as today. |
| **many items** | Branches: virtualized as today, only rows near the viewport are made. **A tab not shown makes no rows**: a panel is made the first time its tab is shown, then kept and hidden (`ever_open`). A hidden virtualized list has no viewport and so no cells. Worktrees, Stashes and GitHub hold their rows (tens) once shown. At launch only Branches is made: 37 fewer worktree rows than today, whose WORKTREES section is open at launch. Each panel keeps its scroll position across switches. |
| **keyboard focus** | the chosen tab shows the 2 pt ring. Rows show their own ring as today. A panel being hidden while it holds the keyboard (⌥⌘n from a row) moves the keyboard to the newly chosen tab, so focus is never left on a hidden element. |
| **switching repository** | the repository's chosen tab, folded sections and queries come back as they were (they live on its `Store`, section 6). The fill starts on the chosen tab: no slide on mount. |
| **narrow sidebar (180)** | the tabs keep 102 pt. The count hides below 220. The heading truncates. Nothing wraps. |

### The filter

One field under the tabs, filtering **the shown tab**. Each tab keeps its
own query, so a query typed for branches never empties the Worktrees list.

| tab | placeholder | matches (case-insensitive, contains) | query lives in |
|---|---|---|---|
| Branches | "Filter branches" | ref name, as today (`Listing`) | `store.filter` (unchanged; the perf scene and tests set it) |
| Worktrees | "Filter worktrees" | branch name or folder name | new `Signal<String>` on `Store` |
| Stashes | "Filter stashes" | the stash's label (message) | new, on `Store` |
| GitHub | "Filter GitHub" | `#number`, title, head branch and author (PRs), `#number`, title and author (issues) | new, on `Store` |

Make one field per tab, with only the shown tab's field laid out. Each field
then keeps its own caret and undo, and ⌥⌘F always has a field to focus. The
hint on the Branches field stays "Filter branches (⌥⌘F)". The other fields
have no hint.

### Which tab, and remembering it

- The chosen tab is a `Signal<SidebarTab>` on the repository's `Store`
  (beside `filter`). Each repository remembers its own tab for the session,
  across switching repositories in the rail.
- It is **not** written to settings. A new launch opens every repository on
  Branches, the sidebar's home. Branches is where the checked-out branch is,
  and nothing loads before it.

## 6. Keyboard and accessibility

### Shortcuts (new rows in `keymap.rs`, group View, scope Global, rebindable on Settings ▸ Shortcuts, listed in the View menu)

| command id | label | default |
|---|---|---|
| `view.sidebar-branches` | Show Branches | ⌥⌘1 |
| `view.sidebar-worktrees` | Show Worktrees | ⌥⌘2 |
| `view.sidebar-stashes` | Show Stashes | ⌥⌘3 |
| `view.sidebar-github` | Show GitHub | ⌥⌘4 |
| `view.filter-branches` (existing) | Filter Branches | ⌥⌘F: **selects Branches, then focuses its field** |

These do not clash: ⌘1–⌘9 are the repository tabs, and ⌥⌘S, ⌥⌘P and ⌥⌘F
are taken but no ⌥⌘digit is. Like ⌥⌘F, they do nothing while Settings is
shown. Showing a tab does not move the keyboard, unless the keyboard was in
the panel that hides (then it goes to the chosen tab).

### Tab order

1. **The tab strip**: one stop, the chosen tab.
2. **The filter field** of the shown tab.
3. **The shown panel**:
   - Branches: LOCAL header → LOCAL rows (the `Walk`) → REMOTE header →
     REMOTE rows if open → TAGS header → TAGS rows if open. The
     `HeaderTabs` wiring is as today: LOCAL `forward`, REMOTE
     `forward`/`back`, TAGS `forward`/`back`. TAGS was the one before
     WORKTREES; now it is the last.
   - Worktrees and Stashes: each row in order (all are made).
   - GitHub: PULL REQUESTS header → Create pull request → Refresh → PR
     rows and their Check out buttons → ISSUES header → issue rows.
4. **The resize edge** (`edge.stop()`), then the history.

**Shift+Tab from the edge stop** goes into the shown panel's end. For
Branches that is `tags_walk.tabs_into(tags_open, true)`, the same `TabInto`
the WORKTREES header held, now on the edge stop's new `back`. It applies only
while Branches is shown and TAGS is open. Otherwise the platform's order
applies: the TAGS header, or the last made row of the other panels. **Tab
from the last tag** leaves the list to the edge stop: the walk captures Tab
only while a next row exists. Hidden panels are out of the order because
they are `hidden` (no layout).

### After a stash's Drop or Pop

- The row now at its place, else the last row, as today (`RowRefs`,
  `RowFocus::Stash`).
- **No stash left**: the **Stashes tab** takes the keyboard (it was the
  STASHES header). It is the strip's stop, so the next Tab goes to the
  field.
- The Stashes tab is not shown (a drop from the stash pane while on
  Branches): the chosen tab takes the keyboard. The sidebar never switches
  tabs by itself.

### Accessible names and roles

| element | role | name / state |
|---|---|---|
| the strip | Tablist | "Sidebar" |
| Branches tab | Tab | "Branches (293)": the count of local branches. selected true/false. |
| Worktrees tab | Tab | "Worktrees (38)", selected |
| Stashes tab | Tab | "Stashes (29)", selected. Same words as today's STASHES header, so tests that press `label:Stashes (n)` keep finding it. |
| GitHub tab | Tab | "GitHub (50)": open PRs plus issues once read, "GitHub" before. selected. |
| each tab's hint (tooltip) | n/a | `prefs::hinted("Worktrees", SidebarWorktrees)`, so "Worktrees (⌥⌘2)" |
| the heading and count | n/a | hidden from screen readers (the tab already says both) |
| a panel | TabPanel | "Branches", "Worktrees", "Stashes", "GitHub" |
| a field | text field | its placeholder ("Filter worktrees") |
| section headers, rows | unchanged | "Local (293)" expanded, "Tags (1817)", rows as today |

## 7. Motion inventory

| change | tool | duration, easing | reduced motion |
|---|---|---|---|
| **The selection fill moves to the chosen tab** (press, ←/→, ⌥⌘n) | `animated_value` bound to `translate_x` (no layout: nothing else moves, cheap on a busy frame) | `BASE` 240, ease-in-out | set at once |
| The fill on a zoom step | none: it moves with the cells | n/a | n/a |
| The fill on mount (switching repository, launch) | none: it starts on the chosen tab | n/a | n/a |
| A tab's glyph colour (rest ↔ chosen ↔ hover) | `transition_colors` | `INSTANT` 120 | 0 |
| A tab's hover and press fill | `transition_colors` | `INSTANT` 120 | 0 |
| **The heading's word changes** ("Branches" → "Worktrees") and its count | opacity 0 → 1 and a `RISE` (4 pt) up, on the new word only. The old word goes at once. | `FAST` 180, ease-out | swap at once |
| **The panel changes** | the incoming panel fades 0 → 1 and slides `SLIDE` (8 pt) in from the side of travel (from the right when the new tab is to the right of the old one, from the left otherwise). The outgoing panel hides at once: no crossfade, so two lists are never drawn together. Apply it as `opacity` and `translate_x` animated values on the panel's container, **not** a layout glide, so rows inside never fly from (0, 0). | `FAST` 180, ease-out | shown at once |
| A panel's first showing | the same entrance. Its skeleton, if not read yet, as today. | as above | as above |
| The filter's placeholder and field swap | none: it is chrome and it changes as the user reads the heading above. A moving field would draw the eye from the content. | n/a | n/a |
| Count or name updates (a refresh) | none: numbers change in place, as section counts do today | n/a | n/a |
| Sections fold in Branches and GitHub | unchanged: the chevron turns (`FAST`), the sections glide (`glide(BASE)`) | as today | as today |
| Rows: hover, selection, a stash leaving | unchanged (`INSTANT`, `selection_fill` `FAST`, `glide_next`) | as today | as today |
| Keyboard focus ring | none: it appears at once, as everywhere | n/a | n/a |
| The tab hint | nsh's tooltip, as every hint | as today | as today |

Every duration above reads `reduce_motion()` once, as the rail and
`page_list` do.

## 8. Acceptance criteria

Screenshots on crepe (`scripts/shot.sh /Users/biscuit/git/cookieplace/crepe
<out> <scene> light|dark`) in **both** appearances. The implementer adds the
scenes `sidebar-worktrees`, `sidebar-stashes`, `sidebar-github` (choose the
tab after the first read) and `sidebar-narrow` already exists.

Layout and look
- [ ] The sidebar's top row is 40 pt and level with the side pane's
      "Changes" header: the two headings share a baseline across the window.
- [ ] The heading is 14 pt medium in `foreground`, on the same 12 pt spine
      as the field's leading edge and the rows' glyphs.
- [ ] Worktrees and Stashes show a Meta count after the heading
      ("Worktrees 38"). Branches and GitHub show none.
- [ ] Four 24 pt glyph tabs (branch, worktree, archive, GitHub) at the
      trailing edge, 2 pt apart, flush with the field's trailing edge.
      Exactly one is on the `sidebar-accent` fill.
- [ ] No border, rule, shadow or gradient anywhere in the header. The only
      line in the sidebar is still its trailing pane hairline and the
      sections' existing faint top rules.
- [ ] The field sits under the header (28 pt, 8 pt under it), its
      placeholder naming the shown tab.
- [ ] Branches shows LOCAL, REMOTE and TAGS only. Nothing under TAGS.
- [ ] Worktrees fills the sidebar's height with rows and no section header.
      This window's worktree is first, accented and pinned while scrolling.
- [ ] Stashes fills the height with stash rows and their ages, no header.
- [ ] GitHub shows PULL REQUESTS and ISSUES, both open, sharing the height.
- [ ] In a custom or non-blue accent (`accent-teal`, `accent-sand`) the chosen
      tab's fill follows the accent's wash, as a selected row's does.
- [ ] At `sidebar-narrow` (180 pt) the tabs are whole, the count is gone,
      and the heading truncates with an ellipsis. Nothing overlaps.

Behaviour (verified in the running app or headless tests)
- [ ] Hovering a tab shows "Worktrees (⌥⌘2)". Hovering the chosen tab shows
      no second fill over the sliding one.
- [ ] ⌥⌘1 to ⌥⌘4 show the four tabs. ⌥⌘F from Worktrees shows Branches and
      puts the caret in its field.
- [ ] Tab from the history's start order: strip, field, panel, edge. ←/→ on
      the strip move the selection and stop at the ends.
- [ ] Shift+Tab from the edge stop with TAGS open reaches the last tag, made
      or not (as `sidebar_virtual` checks today for LOCAL).
- [ ] Each tab's filter is its own. A branch query does not empty
      Worktrees. "No matches" shows when nothing passes.
- [ ] Dropping the last stash puts the keyboard on the Stashes tab
      (selected, focused).
- [ ] Switching repositories and back keeps each repository's tab. A
      relaunch opens on Branches.
- [ ] With reduce motion on, the fill, heading and panel change at once.
      Without it, the fill slides (240 ms) and the panel slides in 8 pt and
      fades (180 ms), and no row flies in from the corner.

Performance (crepe)
- [ ] At launch no worktree, stash, PR or issue row is made until its tab is
      first shown. The launch's first-commit drain is no higher than today's
      (perf-pass.md §9.3: 130–144 ms).
- [ ] The `perf-sidebar` scene (REMOTE and TAGS open, scroll, filter
      keystrokes) is no slower than on 0.1.38.
- [ ] Switching tabs back to Branches does not remake its lists. Their
      scroll positions are where they were.

Tests kept and updated
- [ ] `stash.rs`, `row_focus.rs`: reach stashes by pressing `label:Stashes
      (n)` (now the tab). The "last drop" step checks the tab is selected
      and focused, instead of a header's `expanded`.
- [ ] `sidebar_virtual.rs`: `label:Tags (300)`, `Local (150)` and the walk
      from ⌥⌘F (field → LOCAL header → rows) pass unchanged. A new step
      covers Shift+Tab from the edge stop.
- [ ] `sidebar_share.rs`: the rule is checked where it still applies (LOCAL
      with 400 branches and REMOTE with two, both open: REMOTE's rows show
      whole). A second check shows both worktree rows whole on the
      Worktrees tab.
- [ ] `branches.rs`, `history_worktree.rs` and the rest pass. Any step that
      reached a worktree or GitHub row in the sidebar first shows its tab.
- [ ] `cargo build`, `cargo test`, `cargo clippy` clean. Cargo.toml is at
      0.1.39 and the commit title is "0.1.39: …".

## How the design serves the five principles

1. **Clean, light, open, fast.** One list at a time, at full height, where
   today seven sections are stacked. The header is one row of a heading and
   four small glyphs, with no frame. Tabs switch in one frame, with nothing
   to load: hidden panels are kept, and a panel makes its rows only when
   first shown, so launch does less than today.
2. **Celebrate typography.** The heading in Heading weight says where the
   user is. A Meta count beside it replaces a badge. Inside Branches and
   GitHub the Eyebrow section titles keep the hierarchy. Size, weight and
   colour carry it: there are no boxes around tabs and no underline.
3. **Alive in motion.** The chosen fill slides between tabs. The heading's
   word rises in. The panel slides in from the side it lies on. The motions
   are quick (120–240 ms), each says where the user went, and all of them
   are skipped under reduced motion.
4. **Content, not chrome.** The header costs 28 pt more than the old field
   row, and the removed section headers give back 112 pt. The tabs are
   glyph-only, 24 pt and quiet (muted until chosen). The glyphs are the
   ones the rows wear, so the strip previews the content.
5. **Authentically digital.** Flat fills from the sidebar's own roles
   (`sidebar-accent`, `sidebar-hover`), the one accent through its wash, no
   shadows, gradients or bevels. The fill moves in whole points on the
   pixel grid (`zf`), as the rail's does.

## Addendum (0.1.40): the section handles

A sticky section's header (LOCAL, REMOTE, TAGS, PULL REQUESTS, ISSUES) is
filled with `sidebar-hover`, a step off the sidebar's `sidebar` fill in the
shown repository's hue, so the folds read as handles apart from their rows.
The fill eases into the next repository's hue with the sidebar
(`motion::RECOLOUR`, ease-in-out, 0 under reduced motion).

## Addendum (0.1.49): a pull request's state and checks on its glyph

A PULL REQUESTS row's glyph says where the pull request stands, GitHub's
way, in the flat tones the app already has:

| State | Glyph | Tone |
|---|---|---|
| Open | `PullRequest` | `added` green |
| Draft | `PullRequestDraft` (the head's side dashed) | `muted-foreground` |
| Merged | `PullRequestMerged` (the head curving into the base) | `merged`, a new purple token (`#8250df` light, `#a983f5` dark) |
| Closed | `PullRequestClosed` (the head's side ends in a cross) | `deleted` red |

The list asks GitHub for open pull requests only, so merged and closed show
only if that changes. The meta line still starts "Draft ·" for a draft, so
the state never rests on colour alone.

A 6 pt dot on the glyph's top corner says the checks of the pull request's
last commit together, in the status tones the history's marks use: passed
`added`, failed `deleted`, running `modified`. No checks, or only neutral
ones, show no dot. A 1.5 pt ring in the row's own fill (`sidebar`,
`sidebar-hover` under the pointer, `sidebar-accent` when selected) parts the
dot from the glyph's strokes. The dot does not move: no running mark in the
app moves, and a list of fifty breathing dots would be noise.

The checks come after the list, in one GraphQL request of their own
(`gh api graphql`, one aliased `pullRequest(number:)` per listed pull
request, asking only `statusCheckRollup { state }`, to the repository the
list's URLs name). GitHub takes about 1.5 s over the rollups of 50 pull
requests and about 0.7 s over the list, and `gh pr list --json
statusCheckRollup` returns every check of every pull request (15 times the
bytes, 2.5 to 5 s): asked separately, the list shows as fast as before and
the dots fill in. A refresh keeps the dots until the new answer; an answer
of an older read never lands over a newer one; a failure leaves them as
they were, quietly, as the commits' marks do.

Screen readers hear the row as "#7 Cache the parsed config, Draft, checks
failed": the state always, the checks when there are any. The review
decision is left to the PR pane, to keep the row to one mark.
