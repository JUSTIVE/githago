# Highlight authors from the AUTHOR header (0.1.30)

The history's AUTHOR column header opens a list of the people in the loaded
history, each with a checkbox. Rows by the people you tick stay as they are;
every other commit row fades well back. Nothing is hidden or reordered: this is
a **highlight, not a filter**. The search band's author chip remains the filter.

## 1. The header

- The AUTHOR cell is a button: the Eyebrow `AUTHOR`, then a 10 pt
  `ChevronDown` in `muted_foreground`. It has the pointer cursor, the `ring`
  focus outline and a tooltip, `Highlight authors`. Before this change a press
  cycled the author display mode. That choice now lives only in Settings ▸
  Appearance, where it already was.
- When some authors are picked, the chevron becomes a round count badge (16 pt,
  `primary` fill, Meta medium in `primary_foreground`), and the Eyebrow turns
  `foreground`. In a column narrower than 72 pt (the avatar-only column is
  32, avatar and letter 52), the header shows the word alone at rest and the
  badge alone once someone is picked; the word truncates before the badge
  does.
- Screen readers hear a button named `Highlight authors`, with the value
  `2 picked` when some are picked. It is expanded while the list is open.
- Keyboard: Tab reaches the header. Return or Space opens the list, and the
  keyboard moves into it. Escape closes the list and returns focus to the
  header.

## 2. The list

A popover anchored under the header, aligned to its trailing edge, 8 pt off.
The card is 320 wide and at most 420 tall, with the `popover` fill, a 1 pt
`border` and `radius-lg`. It is built on `nsh_base::Command` (as the palette
and the recents card are):

- **Heading**: the Eyebrow `HIGHLIGHT AUTHORS` on the 16 pt spine, 32 tall.
- **Filter**: shown only when there are more than 8 authors. It is a 40 pt
  band with a search glyph and Body text, matching a name or an e-mail.
- **Rows** (34 tall, inset 6, `radius-sm`; the highlighted row has the
  `selection` fill): a 16 pt checkbox (`input`, or `primary` with a check when
  ticked), 10, a 20 pt avatar (tint tone), 8, the name (Body, truncating),
  6, the e-mail (Meta, truncating first), then the commit count (Meta, tabular).
- **Order**: authors in the loaded history (stash and worktree rows excluded),
  grouped by e-mail (lower case), most commits first, then by name. A person's
  name is the one on their newest commit.
- **Footer** (a hairline `border` above, 40 tall, 8 pt inset): `Only me` (picks
  `git config user.email` alone; disabled when it is unset), then `Clear`
  (disabled when nothing is picked), both Ghost SM.
- Keyboard: ↑ and ↓ move the highlight, Return toggles the highlighted
  author, and Space does too when there is no filter field (with the field,
  Space types). Escape first clears the filter, then closes the list. Tab
  reaches the footer's buttons. A press on a row toggles it. The list stays
  open while you toggle.

## 3. The dimming

- A commit row whose author is not picked shows at **0.3** opacity, while at
  least one author is picked. 0.3 keeps the words legible in light and dark,
  yet reads clearly as "there, but not yours".
- What fades: the description, author, date and commit columns; the row's
  band and bar; and its node (the avatar, a merge's dot, HEAD's ring). What
  stays: the lanes, because they belong to every row they cross; the ref chips
  and their line, because a branch's name is a landmark whoever's commit it is
  on; and the selection fill and the hover wash, because the row still reacts.
  Stashes, other worktrees' work in progress and the work in progress row never
  fade. They are your own work.
- When picks change, the rows in view fade over `motion::FAST` (ease-out). Under
  Reduce Motion they change at once. A row scrolled into a recycled cell takes
  its look at once and never fades on the way in.
- The keyboard, selection, search and paging are unchanged. ↑ and ↓ still step
  through faded rows. Every row keeps its accessible label. A faded row adds
  `, faded` to it, so screen readers know which rows are not highlighted.

## 4. Persistence

Picks are saved per repository, in the settings file
(`repo_authors: { "<dir>": ["a@x", …] }`), and come back with the tab. Picking
nothing removes the entry. An author picked earlier who is not in the loaded
history still counts as picked; `Clear` drops them too.

## 5. Cost

The picks are one `HashSet<String>` signal in the store. Each row has one
memo that looks up its e-mail (its opacity and its fade duration). A change of
picks reruns that memo for the rows that exist (about 40 cells), plus the
canvas of each row whose node is drawn on the canvas. Nothing else is rebuilt.
The author list is counted only while the popover is open.

Measured on crepe (`perf-scroll`, `NSH_FPS=hidden`, a release build with
debug assertions, 120 Hz display, 2026-12-17; the machine was shared with
other builds, so single seconds vary widely). Over the seconds of scrolling in
three alternating launches each:

| Picks | Frames per second (mean of the seconds) | Frame time, mean of the per-second averages |
|---|---|---|
| none | 102 | 4.0 ms |
| the two authors with most commits | 109 | 3.3 ms |

The difference is within the noise: the highlight adds nothing measurable to
scrolling. A cell that comes to show another row takes its opacity at once
(no fade), so scrolling starts no transitions.
