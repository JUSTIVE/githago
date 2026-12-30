# The commit's head stays: a sticky top for the commit details

The right pane's Commit details (`src/shell/details.rs` `body`, used by
`details()` and by the file view's Commit pane `commit_pane()` through
`InFile`) scroll as one: title, message, author, parents, CHECKS, CHANGED
FILES. Scroll into a long file list or a long message and the commit's
identity is gone: in `commit` on crepe the pane can show nothing but paths,
and in `commit-markdown` the author sits under a screenful of Markdown and
is not on screen at all at rest.

## 1. Goal

The commit's **head** (its title, its author and date, its parents) stays at
the top of the details while the message, the checks and the files scroll
under it, so the user always knows which commit they are reading. The user
scrolls through thousands of files, or a long PR-style message, and
still sees the commit's title and author.

## 2. Layout

The details pane, top to bottom (widths are the pane's; nothing changes
sideways):

```
┌ pane header 40 ─ × Commit ··········· 4c5b4c1 ⧉ ┐   (unchanged, no rule)
│ HEAD (does not scroll)                           │
│   16                                             │
│   Title, ≤ 3 lines                               │   Type::Title 18/28 light
│   12                                             │
│   (avatar 28) Author name                        │   Heading 14/20 medium
│               authored Dec 29, 2026              │   Meta 12/16 muted
│   8                                              │
│   Parents  a1b2c3d  e4f5a6b                      │   Meta + SM ghost mono
│   12                                             │
├─ 1 pt `border` rule, only while scrolled ────────┤
│ SCROLL                                           │
│   message body (Body / Markdown), px 16, pt 4    │   scrolls away
│   CHECKS header 40      ← sticks at the top      │
│   check rows                                     │
│   CHANGED FILES header 40 ← sticks at the top    │
│   file rows (virtualized)                        │
│   Show all … files                               │
│   dock clearance                                 │
└──────────────────────────────────────────────────┘
```

### 2.1 The head is outside the scroll

"Sticky" here is a head that never scrolls: a non-scrolling band between
the pane header and the pane's `scroll()`, in a column:
`view().flex_1().min_h(0).flex_col()` holding `[head, scroll().flex_1()]`.
It reads the same as a sticky that is always stuck. It is better than a
`position: sticky` head in the scroll for these reasons:

- A focused file row, `scroll_to_index` and the platform's focus reveal can
  never put a row under it: the scroll's viewport starts below it.
- It is not part of the scroll's content, so a sticky range never has to
  be worked out again when the message reflows, and the scroll's content
  is shorter.
- It needs only the `Commit` the pane already has (`summary`, `author`,
  `email`, `time`, `parents`), not the loaded `CommitDetail`. So it shows
  **at once**, while the details load or after they fail (§5).

### 2.2 What is in the head, and what is not

| part | where | why |
|---|---|---|
| Title (summary) | head | identity |
| Author avatar, name, "authored <date>" | head | identity |
| Parents / Root commit | head | short (one 24 pt row); where the user goes next |
| Message body (plain or Markdown, trailers) | scroll, first | can be any length; it must never cover the files |
| CHECKS | scroll, header sticks | §2.4 |
| CHANGED FILES | scroll, header sticks | §2.4 |

The body moves from between the title and the author to **under the
parents**. This is the mail order: subject, sender, then the text. The
author is now on screen at rest whatever the message's length.

### 2.3 Sizes

- Head padding: 16 leading, 16 trailing, 16 top, 12 bottom. Its text
  starts on the same 16 pt inset as today's title.
- Title: `Type::Title` (18/28, light), `selectable(true)`, at most
  **3 lines** (`number_of_lines(3)`, the last line cut with an ellipsis).
  Its text is the message's first line once loaded, else `commit.summary`,
  as today. Most summaries take 1 or 2 lines.
- Title to author row: 12. Avatar 28 (`Tone::Solid`), 8 gap, name
  `Heading` truncating, "authored …" `Meta` under it (36 tall together).
- Author row to Parents row: 8. The Parents row: `Meta` "Parents" (or "Root
  commit"), 4 gap, one SM ghost button per parent in the mono family (24).
- Head height: 108 + 28 × title lines, so **136 / 164 / 192 pt** for 1 / 2 / 3
  lines. That is less than a quarter of a 900 pt window's pane at its
  largest.
- The rule under the head: 1 pt (`t::seam_w()`, the zoom-aware hairline
  width), `border` colour, full pane width, drawn as the head's last 1 pt
  (overlaid, so it takes no height and nothing moves when it shows).
- Message body in the scroll: px 16, pt 4 (so it sits 16 under the
  parents: 12 + 4), pb 16. No body: no block. The scroll then starts with
  the CHECKS or CHANGED FILES header, whose 40 pt band carries its own air.

No compact mode. The head does not shrink while scrolling. Shrinking it
would change the layout on every scroll frame. That means engine work per
frame (principle 1), and rows would jump under the pointer as it shrinks.
The cap of 3 title lines and moving the body out keep it short instead.

### 2.4 Section headers stick under it

Inside the scroll, the CHECKS header (`checks_list`'s `pane_header`) and
the CHANGED FILES header take `.sticky().top(px(0.0)).z_index(1)
.bg(background)`, which is the sidebar's current-branch row pattern
(`sidebar.rs`). Since the head is outside the scroll, `top` 0 is right
under the head.

- Each header's containing block is its own section: the checks' `view()`
  (header + rows) and a new files section wrapping the CHANGED FILES header,
  the list and Show all. So CHECKS stays up only while its rows pass. The
  end of its section takes it away and CHANGED FILES arrives in its place.
  The files header then stays for the whole file list, however long.
- The header's fill is opaque `background` (the pane's fill), so rows go
  under it cleanly. It gets no rule of its own: the head's rule already
  marks the cut, and a second line would be one line too many.
- In the file view's Commit pane (`in_file`) the CHANGED FILES header sticks
  the same way, with View all changes still hidden.

The files list keeps `ListViewport::Parent` against the same `scroll()`.
Virtualization, `scroll_to_index`, `focus_row`, `perf_files` (it is given
the scroll's ref, as now) and `pane_clearance` (the scroll content's
`pb`) are unchanged.

**Keyboard reveal under the stuck header.** ↑ from the top visible row
focuses a row above the viewport. The reveal must put that row's top at or
below the stuck CHANGED FILES header's bottom (40 pt under the scroll's
top), not under the header. Today's `focus_row` asks for
`scroll_to_index(i, 50 %)` when the row is not made yet, which is
already clear. A row that is made but sits under the header needs the
same: on ↑ / ↓ / ← / → from `step_keys` and `tree_list`, scroll it to
`scroll_to_index(i, percentage(0.0), px(PANE_HEADER), false)` when its top
is less than `PANE_HEADER` below the viewport's top, then focus it. The
implementer picks the mechanism, and the test in §8 checks the result.

## 3. Components

No new control and no new variant. It uses:

- `avatar(&author, &email, 28.0, Tone::Solid)`, `button(.., Variant::Ghost,
  Size::Sm, ..)` for parents (as `parents()` does now), `Type::Title /
  Heading / Meta / Body / Eyebrow`, `pane_header(false)`, `skeleton`,
  `skeleton_bar`, `fact_line`, `check_row`, `file_row_at` and the
  `file_list` / `tree_list` helpers, all unchanged.
- `Styled::sticky()` with `.top(px(0.0))` for the two section headers.
- `ScrollableElement::scroll_value(&AnimatedValue)` on the pane's scroll,
  and `AnimatedValue::interpolate(&[0.0, 8.0], &[0.0, 1.0])`, clamped, bound
  to the rule's opacity. The rule follows the scroll on the main thread
  with no engine work per frame, the way the file view's horizontal
  `scroll_value` already works.

New in `details.rs` (private helpers, not `ui` controls): `commit_head(store,
in_file, &commit, message) -> View` (title, author row, `parents()`) and
`head_rule(scroll: &AnimatedValue)`. Test ids: `commit-head`,
`commit-title`, `commit-head-rule`, `changed-files-header`. The existing
`commit-message` stays.

States of the parts that take input (unchanged controls, listed for the
reviewer):

| part | rest | hover | pressed | focused | disabled | selected |
|---|---|---|---|---|---|---|
| Parent button (SM ghost) | mono text, no fill | `secondary` fill | `secondary` fill, darker as the ghost button does | focus ring | n/a | n/a |
| Title text | Title, `foreground` | none (text cursor) | starts a selection | n/a (not a tab stop) | n/a | system text selection |
| View all changes (SM ghost, in the stuck header) | as today | as today | as today | focus ring, stays visible while stuck | hidden in `in_file` | n/a |
| File row | as today | as today | as today | as today, never under the stuck header | n/a | `store.diff` row as today |

## 4. Tokens

Existing only. **No change to `theme.json` and none to `src/ui`.**

| token | use |
|---|---|
| `background` | the pane, the head, the stuck section headers' fill |
| `border` | the 1 pt rule under the head while scrolled. Same fill on both sides, so it is a `border` and not a `seam` (rail.md §4, "Not seams") |
| `foreground` | title, author name |
| `muted-foreground` | "authored …", "Parents", counts (via `Type::Meta`) |
| `destructive` | the load error line (unchanged) |

Light: `background` `#ffffff`, `border` `#ededf0`. Dark: `background`
`#161618`, `border` `#252529`.

## 5. States

| state | head | scroll |
|---|---|---|
| Loading | shown at once from `Commit` (summary, author, date, parents) | skeleton after a moment: the two message bars and three file bars. **Drop the title bar** from `loading()`: the real title is already up |
| Ready | title takes the message's first line (the same text in practice, so nothing moves) | body, CHECKS, CHANGED FILES |
| Failed | shown | error line + Try again, as today |
| Empty message (summary only) | shown | starts with the section headers |
| Root commit | "Root commit", no buttons | as Ready |
| Merge (2+ parents) | one button per parent on the one row. Pane too narrow: the row wraps (`flex_wrap`) under "Parents" with 4 gaps, never clipped | as Ready |
| Long title | 3 lines, then an ellipsis. The full summary stays the text's accessible value and is what selection copies | — |
| Long author name | truncates with an ellipsis | — |
| Long message | scrolls away under the head; the rule shows | — |
| No files | CHANGED FILES 0 and View all changes, sticks while its section shows | — |
| Many files (thousands, crepe) | head unchanged | list virtualized as today. Only two sticky views in the scroll, pinned on the main thread. Scrolling must stay as smooth as today (`perf_files` scene) |
| No checks / GitHub not asked | — | no CHECKS section |
| Keyboard in the files | — | the focused row is never under the stuck header (§2.4) |
| Dock covering the pane | — | the last row clears the dock (`pane_clearance`), as today |
| Zoom | all sizes `zpx`, the rule `seam_w` | — |

## 6. Keyboard and accessibility

- No new shortcuts. ↩ in the history still puts the keyboard on the first
  file row (or View all changes). Escape back to the history, ↑ / ↓ / ← / →
  in the lists and ⌃↩ for a file's menu are unchanged.
- Tab order follows the reading order, so it changes only in that the
  parents come before the message's links: pane header (Back, Copy commit
  sha) → parent buttons → links in the message → check rows → View all
  changes → file rows → Show all.
- Accessible names: parents keep "Select parent <short>". The head is a
  group labelled "Commit <summary>, by <author>". The rule is decorative,
  hidden from screen readers and lets the pointer through. Section headers
  keep "Checks (n), <state>" and "Changed files (n)".
- VoiceOver reads the head first, then the scroll, so the commit is named
  before its files.

## 7. Motion inventory

| change | tool | duration / easing | reduced motion |
|---|---|---|---|
| A commit's details arrive (history selection) | existing `motion::rise()` entrance, now bound on the **column** (head + scroll) so head and files arrive as one | `FAST` 180 ms, ease-out | `motion()` gives opacity only, at once, as today |
| The file view's first Commit body (`InFile.rise == false`) | none: it is the body already on show | — | — |
| The pane arrives from Changes | existing `motion::fade()` on the pane | as today | as today |
| The rule under the head shows or hides | scroll-linked opacity: `scroll_value` → `interpolate([0, 8], [0, 1])`, clamped | follows the scroll over its first 8 pt, no clock | the same: it is direct manipulation, not an animation, and it never moves |
| CHECKS / CHANGED FILES stick, and CHANGED FILES pushes CHECKS out | `position: sticky`, pinned by the platform on each scroll | follows the scroll | the same |
| Title goes from summary to the message's first line | none: the same text in practice. A swap must not reflow the head mid-read | — | — |
| Skeleton → content | existing skeleton delay, no extra motion | as today | as today |
| Keyboard reveal of a file row | `scroll_to_index(.., animated false)` | instant, as today | instant |
| Show all files | none (rows appear in place) | — | — |

## 8. Acceptance criteria

Screens: `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> <scene>
light|dark` for `commit`, `commit-markdown` and `flight-file` (scrolled
to the end). Add a scene `commit-scrolled`: `commit-markdown`'s commit,
scrolled about 900 pt so the files are under a stuck CHANGED FILES header.

- [ ] `commit`, light and dark: under the pane header, the title (Title,
      light weight), then the 28 pt avatar with the name and "authored …",
      then Parents, all on the 16 pt inset. No rule under the head at rest.
- [ ] `commit-markdown`: the author and Parents are on screen at rest, above
      the Markdown body (today they are below it, off screen).
- [ ] `commit-scrolled` and `flight-file`, light and dark: the title, the
      author row and Parents are at the top of the pane, unchanged. A 1 pt
      `border` rule (`#ededf0` light, `#252529` dark) runs the pane's full
      width under them. CHANGED FILES with its count (and View all
      changes) is stuck right under the rule, with file rows under it.
- [ ] Nothing in the head has a box, card, shadow or gradient. The stuck
      header has the pane's own `background` fill and no rule of its own.
- [ ] A title longer than 3 lines ends in an ellipsis on line 3. The head
      is never taller than 192 pt at 100 % zoom.
- [ ] While a commit loads, the head shows at once and the skeleton below it
      has no title bar. After a failure the head stays and the error with
      Try again shows under it.
- [ ] In the file view's Commit pane (`file-diff-history`): the same head,
      no View all changes, the open file's row selected, and no rise on the
      first body.
- [ ] Merge commit: both parent buttons show, and wrap rather than clip in a
      narrow pane.
- [ ] Headless test (new, e.g. `tests/commit_head.rs`): a commit with a
      40-line message and 300 files. Select it, scroll the details down by
      1500 pt. Then `layout("test:commit-title")` and the author's name are
      on screen, not clipped, and within the pane's top 200 pt, and
      `test:changed-files-header` sits right under `test:commit-head`. The
      test fails on 0.1.55, where the title scrolls away.
- [ ] Headless test: after that scroll, ↑ from the top visible file row
      focuses a row whose top is at or below the stuck header's bottom.
- [ ] Keyboard: ↩ from the history still focuses the first file row. ↑ / ↓
      walk the whole list in both looks (Path, Tree) and stop at its ends.
      The focused row is never hidden under the stuck header.
- [ ] Scrolling a crepe commit with thousands of files (the `perf_files` /
      `flight-scroll` scenes) is as smooth as on 0.1.55: no added work per
      frame, and the same rows made.
- [ ] Reduced motion: the details appear without the rise. The rule and
      the sticky headers still follow the scroll.
- [ ] `cargo build`, `cargo test` pass. Time-sensitive tests that fail under
      load pass when run alone.

## 9. How it serves the five principles

1. **Clean, light, open, fast.** There is one added line, and it shows only
   while content is under it. The head shows from the `Commit` before the
   details load, so the user never waits to see which commit it is.
   Stickiness costs no engine work: the head is outside the scroll, and
   the two headers and the rule are pinned or driven on the main thread.
2. **Celebrate typography.** The head is three levels of type from the ramp
   and nothing else: Title 18 light, Heading 14 medium, Meta 12 muted. No
   frame marks it as a header. Its place and the type do.
3. **Alive in motion.** The details still rise in as one piece. The rule
   and the sticking headers follow the user's own scroll, so they respond
   to the hand without ever playing an animation, and reduced motion
   costs nothing.
4. **Content, not chrome.** The head is the commit's own content (its
   title, author and parents), not a toolbar. The section headers stick
   only to keep counts and View all changes in reach.
5. **Authentically digital.** Flat `background` fill, a 1 pt `border`
   rule, no shadow under the stuck parts to fake height. The cut is a
   real pixel line.

## 10. Release (for the implementer)

Patch 0.1.57 in `Cargo.toml`, commit "0.1.57: the commit's title, author and
parents stay at the top of its details", push to `main`. Then remove
worktree `target/`, any separate `CARGO_TARGET_DIR` and
`target/*/incremental`, keeping the main `target/debug` and
`target/release`.
