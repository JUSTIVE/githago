# File display: Diff, Full, File

Builds on `docs/design/finding-things.md` (A16, the file view),
`docs/design/file-history-from-diff.md` and
`docs/design/markdown-rendering.md` (§4, Rendered / Source).

Code it touches (for the implementer):

- `src/shell/file_view.rs`: `header`, `history_body`, `file_pane`.
- `src/settings.rs` (`Settings`), `src/prefs.rs`: the new saved choice.
- `src/store.rs`: the History lens's patch read (`patch`, `patch_extra`),
  and a new read of the file's text at a revision.
- `src/diff_options.rs`: `Context::WholeFile` (already `-U<i32::MAX>`),
  `PatchFacts` (large).
- `src/keymap.rs`: three new commands. `src/shell/file_menu.rs`: the [⋯]
  items.
- `src/shell/scene.rs`, `scripts/shot.sh`: new scenes (§8).
- Test: `tests/file_display.rs` (new, headless).

## 1. Goal

In the file view's History lens, the user chooses how much of the file
the selected commit's diff shows. **Diff** shows the changed lines and the
context around them, as today. **Full** shows the whole file with that
commit's added and removed lines marked. **File** shows the file as it was
at that commit (the work tree's text for Work in progress), with line
numbers and no change marks. They use it to read a change in the context
of the whole file, or to read the file itself at any point in its history
while stepping through FILE HISTORY with ↑ ↓.

The choice is saved for the app (every tab, every file) until changed.

## 2. Layout

Nothing moves except the middle header's trailing group, which gains one
control. The file view's columns, FILE HISTORY, the right pane and the
dock stay as they are.

### 2.1 The header's trailing group (History lens)

From the trailing edge leftwards, the bigger the choice the further right
it sits:

```
[←] src/app/ ContractDeadlineModify.tsx  Commit e3520c2     [≡|⊞] [⚙]  [Diff Full File]  [◷|☰]  [⋯]
                                                           └ sub-options ┘ └ display ──┘ └ lens┘
```

| Slot | Diff | Full | File | File, Markdown file |
|---|---|---|---|---|
| Unified / Split (`layout_segments`, or `layout_toggle` when folded) | shown | shown | hidden | hidden |
| Diff options [⚙] (`options_menu`) | shown, whitespace + context | shown, whitespace only (§3.3) | hidden | hidden |
| Rendered / Source (`segments("Markdown", …)`) | hidden | hidden | hidden | **shown** |
| **Diff / Full / File** (new, `segments("Display", …)`) | shown | shown | shown | shown |
| History / Blame | shown | shown | shown | shown |
| [⋯] | shown | shown | shown | shown |

- Gap: 8 pt between every slot (4 pt while the header is folded), as now.
  Inside a segment group: 4 pt.
- The display segments are `word_segment`s: 24 pt tall (`size::SM`), 8 pt
  side padding, 14/20 text. About 40 pt each; the group is about 128 pt.
- The header's tail is right-anchored (the spacer is before it). The
  display segments and everything to their right therefore never move when
  the mode changes. Only the sub-options to their left appear or vanish.
  The control under the pointer stays where it was pressed.
- On the Blame lens the display group is hidden, as Unified / Split is
  now. The Blame lens keeps its own Rendered / Source exactly as today.

### 2.2 Squeeze (narrow middle pane)

`diff::Squeeze` measures the tail (`watch_tail`). In order, as the pane
narrows:

1. The folder in the path gives way, then the origin (as now).
2. **Compact**: Unified / Split and History / Blame drop their words for
   their glyphs (as now). The display segments keep their words. They are
   four letters each, and a glyph would not say them.
3. **Fold**: Unified / Split becomes the one `layout_toggle`. History /
   Blame **and the display segments** go into [⋯] (§2.3). Rendered /
   Source stays, as it does on Blame.

At 1440 × 900 with the default sidebar and right pane, the display words
show. At 1100 × 800 the header folds without overlap and the file name
stays readable.

### 2.3 [⋯] in the file view (History lens)

The file view's [⋯] menu always lists the display modes at its top, even
when the header is not folded. A menu costs no width, and its items carry
the shortcuts:

```
✓ Diff                 ⌃⌘1
  Full File            ⌃⌘2
  File                 ⌃⌘3
─────────────
  File History         ⇧⌘H
  Blame                ⇧⌘B
─────────────
  Open in Editor
  Copy Path
```

They are checked `MenuItem`s, and the chosen one has the check. On Blame,
the three items are left out.

### 2.4 The body

All three modes fill the middle below the header, as the diff does now,
with the dock's clearance at the bottom (`diff_clearance`).

- **Diff**: `diff_view` exactly as today (13 pt mono text, 20 pt lines
  `size::DIFF_LINE`, hunk separators "Lines 16–22 …").
- **Full**: the same `diff_view`, read with `Context::WholeFile`. One
  hunk covering the whole file. **No hunk separator row**: the
  whole-file hunk's separator (first, gap 0) renders nothing, so line 1
  sits at the top with no "Lines 1–N" bar. The change tints, the gutter's
  added and removed bar and the line numbers are the diff's own. Unified
  or Split follows the saved layout.
- **File**: a read-only code view of the file's text (§3.2): one line
  number column, then the code. 13 pt mono, 20 pt lines, the same top
  padding as the diff's first row, and syntax colours from the path. No
  tints, bars, separators or headers. The background is `background`,
  like the diff's unchanged lines.
- **File, Markdown** (`.md`, `.markdown`, `.mdown`, `.mkd`): Rendered
  shows the document through `rendered_body`'s page layout (a column of at
  most 760 pt centred, 24 pt side padding, 20 pt top). It is built from
  the File text, not the blame. Source shows the code view.
  `markdown_source` is the same saved choice as Blame's, so one choice
  covers both lenses.

The origin text after the name follows the mode. It reads `Commit
e3520c2` in Diff and Full, and `At e3520c2` in File, as Blame does,
because it is the file at that point, not a change. Work in progress
stays `Work in progress`. A rename keeps its `· was old/path`.

## 3. Components

### 3.1 Existing controls used

- `controls::segments("Display", [...])` with three
  `controls::word_segment`s, each wrapped in `controls::with_hint` (the
  hint names the mode and its key):
  - `Diff`, hint `Diff · changed lines and their context  ⌃⌘1`
  - `Full`, hint `Full · the whole file, changes marked  ⌃⌘2`
  - `File`, hint `File · the file at this commit  ⌃⌘3`
  
  States are `word_segment`'s own, unchanged:
  - **Rest**: no fill, `muted_foreground`.
  - **Hover**: `foreground` text.
  - **Pressed**: nsh's base button press.
  - **Focused**: `focus_ring`.
  - **Selected**: `secondary` fill and `foreground` text. The fill washes
    in over `motion::BASE`.
  - **Disabled**: never. A mode the file cannot show is still chosen, and
    the body says why (§5).
- `segments("Markdown", …)` and `word_segment`s Rendered / Source, as
  today, now also shown in History + File.
- `diff::layout_segments`, `layout_toggle`, `options_menu`: as today,
  hidden in File.
- `button(…, Variant::Default, Size::Sm)` "Show anyway" and
  `button(…, Variant::Ghost, Size::Sm)` for the large-file notice. Use
  the existing `failed` for errors and `notice` for one-line states.
- `skeleton`, `skeleton_bar`, `after_delay` for loading.
- `MenuItem::checked` and `keys::menu_shortcut` in [⋯].

No new `ui` control and no new variant. The selected-segment pattern,
hints, notices and skeletons all exist.

### 3.2 The File code view (a body, not a control)

Use nsh-base's `Editor` (feature `editor`, already on by default and
already pulled in by `DiffView`) with these props:

| Prop | Value |
|---|---|
| `value` | the file's text |
| `read_only` | true (it can be selected and copied, ⌘C) |
| `language` | the file's path |
| `line_numbers` | true |
| `font_family` | the diff's mono |
| `font_size` | `zpx_text(13.0)` |
| `line_height` | `zpx(size::DIFF_LINE)` |
| `folding` | false |
| `active_line` | false |
| `indent_guides` | false |
| `show_whitespaces` | false |
| `scroll_beyond_last_line` | false (the dock's clearance pads the end instead) |
| `soft_wrap` | false (scrolls sideways, as the diff) |
| `accessibility_label` | `<path> at <short sha>` / `<path>, work in progress` |

Styled through `classes`/`styles` with theme tokens only:
- Line numbers: `muted_foreground`, right-aligned, the same width and
  right inset as the diff's new-side number column.
- Text: `foreground` on `background`.
- Selection: `selection`.

Its search, completion and diagnostics stay off. ⌘F stays Search History.

If the implementer finds `Editor` too slow to build at 20,000 lines
(§5.5), the fallback is a virtualized `list` of 20 pt rows (number + code)
built like `blame_list`, without the gutter. The look specified here does
not change.

### 3.3 The diff options in Full

Full fixes the context to the whole file. The [⚙] menu in Full lists the
whitespace items only, and its context items are left out rather than
shown disabled, because a menu item has no hint to say why. The saved
`diff.context` is not changed by Full. Diff goes on using it (3 lines by
default). If the saved context is already Whole file, Diff and Full show
the same lines. That is the user's own choice and needs no special case.

### 3.4 The diff panel (`src/shell/diff.rs`): no toggle

The diff panel gets no display segments:
- Its Whole file already exists in its [⚙] menu (`Context::WholeFile`),
  which is Full.
- File is a lens of a file's history, which the panel's own History
  button opens in one press, landing on the same commit with the chosen
  display.
- The panel stages hunks and lines, and those work only at 3 lines of
  context (`stages_parts`). A Full toggle there would mostly switch
  staging off.

This keeps the panel's header as it is.

## 4. Tokens

No new tokens, and no change to `theme.json`. All of these already
exist:

| Token | Where |
|---|---|
| `background` | the body, the code view |
| `foreground` | code text, a selected segment's text, a hovered segment |
| `muted_foreground` | unselected segments, line numbers, notices, Meta |
| `secondary` | the selected segment's fill |
| `ring` (`focus_ring`) | focused segment, focused code view |
| `selection` | selected text in the code view |
| `added`, `deleted` (through the diff's existing classes) | Full's change tints and bars |
| `skeleton` | loading bars |
| `destructive` | a failed read |
| `border` | the existing hairline between FILE HISTORY and the middle (unchanged) |

## 5. States

Each state is listed per mode. "Notice" means the file view's existing
`notice`: one line of Body in `muted_foreground`, centred in the body.

### 5.1 Loading

- The text already shown stays until the new read lands. Changing mode
  or commit never blanks the pane first.
- After the read lands, the body changes with the fade in §7.
- A read that takes longer than `REVEAL_DELAY` (150 ms) with nothing to
  show yet shows a skeleton through `after_delay`. That happens on the
  first open, or when switching to a mode never read for this commit.
  The skeleton is twelve 20 pt rows: a 24 pt number bar, 12 pt gap, a
  code bar of 28–62 % width (the pattern of `blame_skeleton`, without the
  gutter). It carries the accessible label "Loading file".
- Each read is kept for the open file and commit, so a mode already
  shown comes back at once (no git read, no skeleton): the Diff patch,
  the Full patch and the File text. That is three strings at most, and
  they are dropped when the file or commit changes.

### 5.2 Empty and special files

| Case | Diff | Full | File |
|---|---|---|---|
| No change to the file in this commit (a merge's other side) | notice `No changes to this file in this commit` (as now) | same notice | the file's text (it exists) |
| New in this commit | all lines added (as now) | the same (the whole file is the change) | the file's text |
| Deleted in this commit | all lines removed (as now) | the same | notice `Deleted in this commit`. Under it, in Meta: `Diff and Full show what it held` |
| Deleted in the work tree (WIP) | as now | the same | notice `Deleted in the work tree` |
| Empty file | as now | notice `Empty file` | notice `Empty file` |
| Binary | as now (git's "Binary files differ" notice) | notice `Binary file: no text to show` | the same notice |
| Image | as the History lens shows it now | the same as Diff | the same as Diff (an image has no text) |

### 5.3 Error

A failed read shows the existing `failed` view: git's line in Meta,
`destructive`, with Try again (Ghost, SM) below it at the top-left, 16 pt
padding. Try again rereads only the current mode.

### 5.4 Long text

- **Long lines**: no wrap in any mode. The body scrolls sideways, as the
  diff does now.
- **Long path**: the header's squeeze gives way as in §2.2. The display
  words are never truncated; they fold whole into [⋯].
- **Line numbers past 9,999**: the number column grows to fit the widest
  number. It is tabular, so digits line up.

### 5.5 Large files (many items)

- **Full**: the patch is the whole file, so `PatchFacts::large` applies
  (over 20,000 lines or 2 MB). The notice reads `This file is large (3.1
  MB, 45,210 lines).`. Two buttons follow, 8 pt apart and centred:
  **Show anyway** (Default, SM) and **Changes only** (Ghost, SM). Changes
  only switches the saved mode to Diff.
- **File**: the same limits on the text, with the same notice and Show
  anyway. The second button is **Show the diff** (Ghost, SM), which
  switches to Diff.
- **Under the limits**: Full uses `DiffView`, which is virtualized. File
  uses `Editor` (or the list fallback in §3.2). Target: a 5,000-line file
  is drawn within 100 ms of its read landing, and scrolls at p95 within a
  120 Hz frame. Measure this with a `perf-file-display` run of the
  `perf-scroll` kind (§8), and record the numbers in this document.
- **Reads off the engine thread**: Full is `git show`/`git diff` with
  `-U<max>`. File is `git show <sha>:<path>` (WIP: the work-tree file).
  An older read that lands after a newer one is dropped (`still_asked`).

### 5.6 Where it lands (scroll)

| Event | Diff | Full | File |
|---|---|---|---|
| File view opens, or another commit is chosen in FILE HISTORY | the top (as now; `restore_scroll` from the diff as now) | the **first added or removed line**, with 3 lines above it (where Diff would place it); the top if there is none | line 1, or for a commit step the **same scroll offset**, clamped, so ↑ ↓ through FILE HISTORY reads one place in the file across versions |
| Mode switched | the line that was at the top of the viewport stays at the top, matched by its new-side line number. If that line is not in the Diff, Diff starts at the hunk nearest to it | same rule | same rule |
| ⌥↓ / ⌥↑ (Next / Previous Hunk) | next / previous hunk (as now) | next / previous **run of changed lines**, placed with 3 lines above it | does nothing (there are no changes to go to) |

All of these scrolls are instant, never animated (§7).

### 5.7 Keyboard focus

- The display segments are three Tab stops inside the header, after
  Unified / Split and [⚙] and before History / Blame. That is the header's
  visual order. Space or Return chooses a segment.
- Choosing a mode keeps the keyboard on the segment, so a keyboard user
  can try all three in a row.
- The File code view is one Tab stop in the body, where the diff is
  today. It shows `focus_ring` when focused by the keyboard. Its arrows
  move nothing visible, because it is read-only and has no caret line;
  they scroll.

## 6. Keyboard and accessibility

### 6.1 Shortcuts

Three new commands in `keymap.rs`, in the **Diff** group, in scope while
the file view shows the History lens. They are listed in Settings ▸
Shortcuts and can be rebound there:

| Command id | Name | Default |
|---|---|---|
| `diff.display-diff` | Show Diff | ⌃⌘1 |
| `diff.display-full` | Show Full File | ⌃⌘2 |
| `diff.display-file` | Show File | ⌃⌘3 |

⌃1–⌃3 are avoided because macOS uses them to switch Spaces. ⌘1–9 are
the tabs and ⌥⌘1–4 are the sidebar tabs. ⌃⌘S is the only ⌃⌘ key in use.
The keys show in the segments' hints and in [⋯] (§2.3). ⌥↓ / ⌥↑ work in
the file view's Diff and Full as §5.6 says. Bind them there if they are
not bound yet.

### 6.2 Accessible names

- The group is a radio group named `Display`, and each segment is a
  radio: `Diff`, `Full`, `File`, with the selected one checked. Its hint
  text is its description.
- The Full body is `diff_view`, as now, labelled `<path>, commit <sha>,
  whole file`.
- The File body (`Editor`) is labelled `<path> at <sha>`, or `<path>,
  work in progress`.
- A rendered Markdown file in File is labelled `<path>, rendered`, as on
  Blame.
- Notices are `Text`. The large-file notice is read with its buttons:
  "Show the large file anyway", "Show changes only".
- When the mode changes, VoiceOver hears the radio's new state. Nothing
  else is announced.

## 7. Motion inventory

`reduce_motion()` turns every timed motion below into an instant change.

| Change | Tool | Duration, easing | Why |
|---|---|---|---|
| Segment chosen: fill washes in on the new one, out on the old one | colour transition (`word_segment`'s `transition_colors`) | `motion::BASE` 240 ms, default ease. Under reduced motion: instant | the existing segment behaviour, the same as Rendered / Source and Insights' ranges |
| Segment hover, pressed | colour transition, nsh press | as `word_segment` | unchanged control |
| Body content after a mode switch (new text lands) | opacity fade in, `motion().entering(motion::fade())`, on the new body only | `motion::FAST` 180 ms, EaseOut. Under reduced motion: none | a quick cue that the content changed in place. No slide, because the content is the same file at the same scroll line |
| Body after choosing another commit in FILE HISTORY | the same fade (as today's History lens) | FAST, EaseOut | unchanged behaviour |
| A mode shown before for this commit (cached) | the same fade | FAST | consistent; there is no load wait to hide |
| Sub-options appearing (Unified / Split, [⚙] or Rendered / Source) | opacity fade in | `motion::FAST`, EaseOut. Under reduced motion: none | they appear to the left of an anchored control, so a fade is enough and nothing slides under the pointer |
| Sub-options vanishing | none (hidden at once) | — | an exit fade would leave two groups overlapping while the other group fades in |
| Header folding or unfolding with width | none (as now) | — | a layout response to window size, not a state the user chose |
| Skeleton | `after_delay` reveal (as everywhere) | `REVEAL_DELAY` 150 ms, then the existing fade | a fast read never flashes a skeleton |
| Scroll to the first change (Full) / keep line / ⌥↓ ⌥↑ | none (instant scroll) | — | a glide through thousands of lines would make the user wait (the same rule as FILE HISTORY's reveal) |
| Large-file notice and its buttons | `motion::fade()` like the other notices | FAST | — |
| Mode chosen from [⋯] or a shortcut | the same as pressing the segment | — | one path for every input |

There are no springs, because nothing is dragged or flung.

## 8. Scenes and tests (for the implementer)

### 8.1 Scenes

Add these scenes to `src/shell/scene.rs` and to the list in
`scripts/shot.sh`. Each is `file-diff-history` with the display mode
forced for the run and nothing written to the settings file:
- `file-full`
- `file-plain`
- `file-plain-markdown` (`GITHAGO_SCENE_FILE`, default README.md, opened
  from its newest commit, Rendered)
- `file-plain-deleted` (the newest commit that deletes a file, if any; in
  the test fixture repository)
- `perf-file-display` (File and Full on `GITHAGO_SCENE_FILE`, timed and
  scrolled as `perf-markdown` does)

### 8.2 Test

Add `tests/file_display.rs` (headless, the pattern of
`tests/file_history_from_diff.rs`). It needs a repository whose last
commit changes line 20 of a 30-line file. The test:
1. **Diff** (the default): the diff shows the hunk around line 20, and
   line 1's text is not shown.
2. **Full**: press `Full`. Line 1's text and line 30's text are in the
   diff, line 20 is marked added or removed, and there is no `Lines`
   separator text.
3. **File**: press `File`. Line 1's text shows, no diff view is mounted,
   no `+`/`-` line exists, and the origin reads `At <sha>`.
4. Settings now hold `file_display = "file"`. Close and reopen the file
   view: it opens in File.
5. A `.md` file in File shows the rendered document (`markdown-file`
   test id); Source shows the code view.
6. ⌃⌘1 brings back Diff.

The test must fail without the feature.

### 8.3 Settings

`Settings::file_display: FileDisplay` (`"diff"`, `"full"`, `"file"`),
default `Diff`. An unknown value reads as Diff.

## 9. How the design follows the five principles

1. **Clean, light, open, fast.** It adds one row of three words and no
   bar, panel or line. The sub-options that do not apply leave the header
   instead of being greyed out. Each read is cached per mode, so flipping
   back costs nothing. The old text stays until the new one lands, and
   skeletons wait 150 ms. Large files are held behind one press instead
   of freezing the window.
2. **Celebrate typography.** The modes are words in 14/20 rather than
   icons. Selection is shown by weight of colour (`foreground` on a fill
   against `muted_foreground`), not a frame. The origin text changes from
   `Commit` to `At` so the type says what is shown. Rendered Markdown
   uses the page's type ramp.
3. **Alive in motion.** A segment's fill washes in, the body fades in
   place, and the sub-options fade in where they appear. Everything is
   180–240 ms with ease-out. Scrolls are instant so nothing waits, and
   reduced motion makes all of it instant.
4. **Content, not chrome.** Full is the file with its changes marked in
   the diff's own colours. File is the file and nothing else: no tints,
   no hunk bars, no separator row. The display control sits with the
   other header controls and adds nothing to the body.
5. **Authentically digital.** It uses flat fills (`secondary` for the
   selected segment), theme tokens only, no shadows or gradients, and
   real 20 pt code lines on the pixel grid.

## 10. Open

- A change overview along the scrollbar in Full (where the changes are
  in a long file) was left out to keep the chrome quiet. ⌥↓ / ⌥↑ cover
  finding them.
- File for an image could show the picture alone. Today it shows the
  History lens's image view in all three modes.

## 11. Acceptance criteria

Shots: `scripts/shot.sh <repo> <out> <scene> light|dark` at 1440 × 900
unless noted, each in both appearances.

- [ ] `file-diff-history`: the header's tail reads, left to right,
      [Unified|Split] [⚙] [Diff Full File] [History|Blame] [⋯]. Diff has
      the `secondary` fill and the other two are `muted_foreground`
      without a fill. The body is today's diff, unchanged.
- [ ] `file-full`: the same header with Full filled. The body starts at
      line 1 (both number columns from 1) with no "Lines …" separator row,
      unchanged lines in `background`, and the commit's added and removed
      lines tinted and barred as in Diff. The view is scrolled so the
      first changed line has 3 lines above it.
- [ ] `file-plain`: File filled. Unified / Split and [⚙] are gone and
      the display segments sit at the same x as in the other two shots
      (compare the right edges). The body has one line number column,
      13 pt mono code with syntax colours, no tints, bars or separators,
      starting at line 1. The origin reads `At <sha>`.
- [ ] `file-plain-markdown`: Rendered | Source appears left of the
      display segments (Rendered filled), and the body is the rendered
      document in a centred column of at most 760 pt.
- [ ] `file-plain-deleted`: a centred `Deleted in this commit` in Body
      `muted_foreground` with the Meta line under it. No error colour.
- [ ] `SHOT_SIZE=1100x800 … file-diff-history`: the header folds (the
      display and lens segments are gone, `layout_toggle` and [⋯] are
      shown) with no overlap or clipped words. [⋯] (open it in a scene
      or by hand) lists Diff / Full File / File with a check and ⌃⌘1–3.
- [ ] No borders, shadows or gradients were added anywhere. The only
      line is the existing hairline between FILE HISTORY and the middle.
      There are no raw colours in code (`bgrep -n '#[0-9a-fA-F]{6}'
      src/shell/file_view.rs` finds nothing new).
- [ ] Dark and light shots match: the selected segment is `secondary`
      in both and the code is legible on `background` in both.
- [ ] Settings ▸ Shortcuts lists Show Diff ⌃⌘1, Show Full File ⌃⌘2 and
      Show File ⌃⌘3 under Diff.
- [ ] `tests/file_display.rs` passes, and fails on `main` without the
      feature.
- [ ] Blame, its Rendered / Source, and FILE HISTORY look and behave as
      before (`file-markdown`, `file-markdown-source` shots unchanged).
      The diff panel's header (`file-diff` shot) is unchanged.
- [ ] With Reduce Motion on, switching modes changes the fill and the
      body at once, with no fade.
