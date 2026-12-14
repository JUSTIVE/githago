# File history from a file's diff

The request: "파일 상세 보기할때 파일 히스토리도 볼 수 있게 해줘" ("when I look
at a file, let me see its history too"). Round two adds: "FILE HISTORY 목록을
오른쪽 패널이 아니라 diff 의 왼쪽에 둔다(사이드바와 diff 사이의 열). 오른쪽
패널에는 목록에서 고른 커밋의 상세(Commit)를 보여 준다." In English: put the
FILE HISTORY list in a column left of the diff, between the sidebar and the
diff, and use the right pane for the details of the commit chosen in that
list.

Round one (already in the work tree, uncommitted) put a History | Blame pair
in the single-file diff's header. Pressing it opens the file view on the
commit being read, and Back returns to that diff. That part stays as it is.
This round changes **where the file view's parts sit**: list on the left,
diff in the middle, the chosen commit on the right. That reads left to right
as *pick → read → about*, the same order as the history (list), the diff and
the details. The round also fixes six defects left by round one
(section 9).

Screens looked at: `scripts/shot.sh <crepe> … file-diff-history light|dark` at
1440 × 900. Today FILE HISTORY fills the right pane, with the
`backend/.dependency-cruiser.mjs` diff in the middle. The commit details the
user came from are gone, and the list sits far from the sidebar the user
navigates with.

## 1. Goal

While reading one file's diff, the user walks the commits that changed that
file in a list beside the diff, reads each commit's diff of the file, and
sees who made it and why without leaving the file.

What the user does:

1. In a commit's CHANGED FILES they press `inspect.rs`. The diff of
   `inspect.rs` in that commit shows, with the commit's details on the right.
2. They press **History** in the diff header (or ⇧⌘H). A **FILE HISTORY**
   column opens between the sidebar and the diff, with the commit they were
   reading already selected. The diff stays the same diff, scrolled where it
   was. The right pane keeps showing that commit as **Commit**, because it is
   the same commit. The keyboard is on the list.
3. They press ↓ ↓. The middle shows each older commit's diff of
   `inspect.rs`, and the right pane shows that commit's message, author,
   parents and changed files.
4. In the right pane's CHANGED FILES they press `store.rs`. The file view
   moves to `store.rs` at the same commit: the column lists `store.rs`'s
   history, the middle shows its diff, and Commit stays.
5. They press **Blame**, then **History**. The column and the Commit pane
   stay; only the middle changes.
6. They press ← (Back) or Esc. The column closes, and they are back on the
   diff they started from, with that commit's details on the right and the
   keyboard on History.

### How the five principles shape it

1. **Clean, light, open, fast.** Three panes, each with one job. There is no
   new header bar, toolbar or sheet, and the only new line is the column's
   one hairline (it is a pane divider). The list's read runs off the thread
   and shows its skeleton only after `REVEAL_DELAY`. The diff is already on
   screen, so the user reads while the list arrives. The Commit pane reads
   one commit's details, the same read the history's details do. When the
   window is too narrow for all three panes, the Commit pane gives way, never
   the diff (section 2).
2. **Celebrate typography.** The column carries its rank in type only:
   `FILE HISTORY` in Eyebrow, the count in Meta, rows in Body/Meta. The
   Commit pane is the details pane's typography (Title message, Heading
   author, Meta dates, Mono sha). The diff header's path keeps its folder in
   muted Body and its name in Heading, and the folder now shortens from the
   front with a real ellipsis (`…/[lang]/`), never to a lone letter.
3. **Alive in motion.** Opening and closing glide: the column fades in from
   the leading edge while the diff and Commit pane glide to their new frames
   (`glide(BASE)`), and the column leaves with the same glide. The list's
   selection washes (`selection_fill`). The Commit pane's body rises on each
   new commit. Content the user is already reading never moves except by the
   glide. Reduced motion makes every change a cut.
4. **Content, not chrome.** Every pane shows repository content: commits,
   a diff, a commit. The column has no close button (Back and Esc do that),
   no toolbar and no frame. Its header is two words and a number. The Commit
   pane drops the details' × and View all changes, which have nothing to do
   in a file's history.
5. **Authentically digital.** Flat `background` fills, the `selection` fill
   for the chosen row, `secondary` for the chosen segment, and hairlines
   only at pane edges. There are no shadows, no gradients and no new colour.
   The accent appears only in focus rings.

## 2. Layout

### The window while the file view is open

```
| rail 184 | sidebar 236 | FILE HISTORY 256 | diff (flex, ≥ 480) | Commit (side pane) |
                         ^ hairline         ^ hairline            ^ divider (existing)
```

- **Rail and sidebar:** unchanged.
- **FILE HISTORY column:** `t::FILE_HISTORY_W` = **256 pt**, scaled with the
  zoom (`zf`), not resizable in this round. Its fill is `background`, the
  same as the diff. A 1 pt `border` hairline on its **trailing** edge
  separates it from the diff. Its leading edge needs none, because the
  sidebar already ends in its own edge.
- **Diff (middle):** `flex_1`, never narrower than `t::FILE_DIFF_MIN` =
  **480 pt** (scaled) while the Commit pane can give way.
- **Commit (right pane):** the same side pane, divider and saved width
  (`side_pane_width`, default 360) the history's details use. Its width is
  held differently while the file view is open:
  - the room it shares is the window less the rail, the sidebar and the
    column;
  - it keeps the diff at `FILE_DIFF_MIN`, rather than the history's
    `HISTORY_MIN` (420), so it narrows first, down to `side_pane::FLOOR`
    (200);
  - when even `FLOOR` would push the diff under `FILE_DIFF_MIN`, the Commit
    pane is **not shown**. The rows still carry each commit's summary, sha,
    author and date, so nothing is unreachable.

  Dragging its divider still saves `side_pane_width`, so the history's
  details pane takes the new width too.

What that gives at 100 % zoom, rail expanded:

| Window | Column | Diff | Commit | Diff header |
|---|---|---|---|---|
| 1920 × 1080 | 256 | 884 | 360 | words |
| 1600 × 1000 | 256 | 564 | 360 | glyphs (< 640) |
| 1440 × 900 (shot.sh) | 256 | 480 | 284 | glyphs |
| 1280 × 800 | 256 | 604 | hidden | glyphs |

A collapsed rail (56) gives the diff 128 pt more.

- **The dock** centres over the diff: the area from the column's trailing
  edge to the Commit pane's divider. `dock::Placement` takes the column as
  part of the leading inset while the file view is open. The column's list
  ends `dock::CLEARANCE` above the window's bottom while the dock covers it
  (`pane_clearance`).

### FILE HISTORY column

```
| 12 | FILE HISTORY (Eyebrow) | 6 | 196 (Meta, tabular) |      flex      | 12 |   40 tall, no rule
| (not-listed line, Meta, 12 sides, 8 above and below, only when needed)       |
| commit_line rows, 44 tall, virtualized                                       |
| (skeleton rows under the listed ones while a page is read)                   |
```

- The header is `pane_header(false)`: 40 tall, with content on the 12 pt
  spine and no rule under it, as the side panes' headers. Its text sits on
  the same centre line as the diff header beside it, which is also 40 tall.
- It has **no ×**. The file view closes from the diff header's Back, or
  Esc.
- Rows are `commit_line` as today: 20 pt avatar, summary (Body) over sha ·
  author · date (Meta), with 12 at the sides. At 256 pt the summary
  truncates at the end. A work-in-progress row is first while the file is
  changed.

### Diff header (`file_view.rs::header`)

It is unchanged from round one: Back (hint `Back to diff`, or `Back to
history`), the path, the origin (`Commit 6d093e5`), the spacer, then
`[Unified|Split] [⚙] [History|Blame] [⋯]`. Its narrow rules (`Squeeze`)
apply to its own width. At 480 pt it shows glyphs only; under 440 it folds
the pair into [⋯].

The **folder** in both the diff's and the file view's headers
(`diff.rs::path_group`) follows this rule (defect 1, section 9):

| Room for the folder | Shown |
|---|---|
| its whole width | `yoshi/app/[lang]/` |
| less, but at least `FOLDER_MIN` = 40 pt (scaled) | cut **at its head**: `…/[lang]/` (`EllipsizeMode::Head`; the nearest folders are the ones that tell files apart) |
| under 40 pt, but at least the width of `…/` | `…/` in muted Body |
| under the width of `…/` | nothing, and no gap is left for it |

The room is worked out from the header's measurements, not from the
folder's own laid-out width. `Squeeze` already measures the header, the
name and the trailing buttons; it adds the origin's and the folder's natural
widths. The folder's room is then the header, less the fixed parts, the
name, the trailing buttons and the origin (none while folded). Measuring the
folder itself would lock it at `…/` once shown. While the folder is cut,
the path group's hint is the whole path (`yoshi/app/[lang]/Analytics.tsx`).

### Commit pane (the right pane in the file view)

It is the details pane's body (`details.rs::body`) for the commit selected in
FILE HISTORY (`inspect.at`), not for the history's selection. **The
history's selection (`store.selected`) is never changed by the file view**,
so Back finds the details as they were.

```
| 12 | Commit (Heading) |    flex    | 6d093e5 (Mono) | 4 | [⧉] | 12 |   40 tall, no rule
| 16 | message title (Title) / body (Body) / avatar 28 + author (Heading) + authored … (Meta) / Parents … | 16 |
| CHECKS (when GitHub knows them)                                              |
| CHANGED FILES 12 (Eyebrow + Meta)                                            |
| file rows, the open file's row selected                                      |
```

- Header: `Commit` in Heading on the 12 spine, the short sha in Mono and
  Copy commit sha. It has **no ×**: there is no history selection to go
  back to from here.
- CHANGED FILES: **View all changes is hidden**. The file whose history is
  open has its row selected (the `selection` fill). Pressing **another**
  file moves the file view to that file at the same commit (section 5).
  Pressing the open file does nothing.
- Parents: pressing one leaves the file view and selects it in the history,
  as a blame run does (`select_in_history`).
- **Work in progress selected:** the header reads `Work in progress` (no
  sha, no Copy). The body is one block with 16 pt padding:
  - `Not committed yet` in Title;
  - one Meta line saying how the file is changed: `Modified · not staged`,
    `Modified · staged` or `Modified · partly staged`, with `Added` or
    `Deleted` in place of `Modified` as git says;
  - 12 pt below, `button("Open in Changes", Ghost, Sm)`. It leaves the file
    view for the work in progress, with the file's diff open (unstaged,
    else staged).

## 3. Components

All from `src/ui`. Nothing from nsh-metro.

| Where | Control |
|---|---|
| Diff header pair (single-file diff) | `controls::segment_button` (round one) |
| File view header pair | `controls::segment_compact`, radio group "File view" (existing) |
| Column header | `pane_header(false)`, `Type::Eyebrow`, `Type::Meta` |
| Column rows | `commit_line` (existing) |
| Column loading | `after_delay(history_skeleton())` (existing) |
| Column failure | `file_view::failed` (Meta in `destructive`, Try again `button(Ghost, Sm)`) |
| Not-listed line | `Type::Meta` text |
| Commit pane | `details::body` made to take its commit and its detail `Load` as arguments (the history's details pass `store.selected_commit` / `store.detail`; the file view passes `inspect.selected()`'s commit and a detail read for `inspect.at`), plus `details::loading` |
| Commit pane, work in progress | `Type::Title`, `Type::Meta`, `button(Ghost, Sm)` |
| Folder cut | `Type::Body` with `.text_overflow(EllipsizeMode::Head)`; `controls::hint_bound` for the whole path |

There is no new control and no new variant. `segment_button` (round one) is
specified in its doc comment in `src/ui/controls.rs`: rest, hover, pressed,
focused, disabled and compact; never selected.

## 4. Tokens

No colour tokens change; `theme.json` is unchanged. Used:

- `background`: the column, the diff and the Commit pane
- `border`: the column's trailing hairline, the diff header's rule, and the
  side pane's divider
- `muted_foreground`: the folder, the origin, Meta lines, `…/`
- `foreground`: names, titles
- `selection`, `muted`, `secondary`: rows (selected, hover, pressed) and the
  chosen segment
- `skeleton`: loading
- `destructive`: failures
- `ring`: focus

Two size constants are added to `src/ui/theme.rs` (sizes, not colours, so
they belong there rather than in `theme.json`):

| Constant | Value (pt at 100 %) | Meaning |
|---|---|---|
| `FILE_HISTORY_W` | 256 | the FILE HISTORY column's width |
| `FILE_DIFF_MIN` | 480 | the narrowest the file view's diff is let be before the Commit pane narrows, then hides |

`FOLDER_MIN` (40) is a private constant of `shell/diff.rs`, next to
`FOLDER_SHRINK`.

## 5. States

| State | Column | Middle | Commit pane |
|---|---|---|---|
| **Opened from a commit's file** | glides in; `inspect.at` = that commit before the read, so the row is selected as the list lands | the same diff, scrolled where it was (applied on its first layout, section 9), no entrance | the same commit as the details: shown **without** its rise, so nothing changes |
| **Opened from a work-tree change** | work in progress selected (first row) | the file's work-in-progress diff; the body fades in place if it differs | Work in progress block (fade) |
| **Opened from a stash's file** | newest commit selected | that commit's diff enters from the trailing edge (content changed) | that commit (rise) |
| **Opened from the history** (file menu, palette) | newest selected | enters, as today | that commit (rise); Back goes to the history |
| **Loading the list** | header with an empty count; skeleton after 150 ms | readable and scrollable | the origin commit's details (it is known before the list) |
| **Loading a commit's details** | — | — | `details::loading` after `REVEAL_DELAY`; the header shows the sha at once |
| **Commit is old** (not in the first page) | pages on until it is listed, the skeleton under the listed rows, then scrolls it to the centre (not animated) | stays on that commit | that commit |
| **Commit not listed** (a merge's first-parent diff, a rename `--follow` misses) | no row selected; under the header: `Commit 6d093e5 is not in this file's log`. It shows **only once seeking has ended** (no flash while older pages are read). It goes when a row is selected. | stays on that commit | that commit (its details are read by id) |
| **List error** | git's line in `destructive` Meta, Try again; a list already shown stays, with the note | stays | stays |
| **Details error** | — | — | git's line in `destructive` Meta, Try again (reads this commit's details again) |
| **Empty** (cannot happen for a committed file) | count `0`, no rows | stays | origin commit |
| **One commit** | one row, selected, count `1` | — | — |
| **Many items** | virtualized 44 pt rows; ↑ ↓ ⇞ ⇟ Home End; count `2000+` while more may follow | — | the changed files capped at `FILES_SHOWN` with Show all (existing) |
| **Long path** | — | folder cut at its head, then `…/`, then gone; the name never cut; the hint has the whole path | file rows truncate as today |
| **Long summary** | rows truncate at the end at 256 pt | — | Title wraps; message body scrolls |
| **Narrow window** | 256 kept | ≥ 480 | narrows to 200, then hidden (section 2) |
| **Another file pressed in CHANGED FILES** | lists that file's history; the same commit selected (it changed that file, so it is listed) | that commit's diff of the new file, body `fade()` in place | stays (same commit), its new file row selected |
| **Hunk action** (work-in-progress row: Stage, Unstage, Discard) | — | the patch is read again, and the keyboard returns to the same button of the hunk now at that index, else to the header's Back | Work in progress line updates (`partly staged`…) |
| **Keyboard focus** | on open: the list, the selected row ringed | — | — |
| **Back** (← / Esc) | glides out | the origin diff: no motion when the selection is still on it (`Return::Still`), else its body fades | the history's details as they were (no motion when the same commit; else the details' rise) |

Notes for the implementer:

- The column replaces FILE HISTORY's place in `side_pane(…)`: pane 3 becomes
  the Commit pane. The column is a sibling between `sidebar::sidebar()` and
  the middle in `shell/mod.rs`, mounted while `file_open()`.
- The Commit pane's details read is keyed by `inspect.at` (a stop slot like
  `log_stop`, so a held ↓ only lands the last).
- Moving to another file at the same commit keeps `FileOpen::from` (Back
  still returns to the diff the user started from), and keeps `at`. It reads
  the new file's log with `seeking` set, as opening from a diff does. The
  column's one-time reveal must reset for the new list.

## 6. Keyboard and accessibility

### Shortcuts

| Keys | Where | Does |
|---|---|---|
| ⇧⌘H / ⇧⌘B | single-file diff of a committed file | opens the file view in History / Blame (round one) |
| ⇧⌘H / ⇧⌘B | the file view | switches lens |
| ↑ ↓ ⇞ ⇟ Home End | FILE HISTORY focused | moves the selection (existing) |
| Esc | anywhere in the file view outside a field | Back |
| ⌘C | Commit pane sha focused | copies it (existing Copy button) |

### Tab order

Sidebar, then **FILE HISTORY's list** (one Tab stop), then the diff header
(Back, Unified, Split, Diff options, History, Blame, More actions), then the
diff body (and its hunk buttons when shown), then the Commit pane (Copy
commit sha, Parents, CHECKS, the file rows, Show all). This is the visual
left-to-right order. On open the keyboard lands on the list; on Back, on the
diff's History button ([⋯] when folded).

### Accessible names

| Element | Name |
|---|---|
| Column | role Group, `File history` |
| Its list | `History of src/store/inspect.rs, 38 commits` (existing) |
| A row | `<summary>, <author>, <date>, commit 6d093e5` (existing), selected state |
| Not-listed line | role Text, as written; announced once as a status |
| Commit pane | role Group, `Commit 6d093e5`; work in progress: `Work in progress` |
| Open in Changes | `Open inspect.rs in Changes` |
| Back | `Back to diff of inspect.rs` (hint `Back to diff`) / `Back to history` |
| Path group (cut) | said as the whole path; its hint the whole path |

FILE HISTORY's × and its name `Close file history` are gone with the ×.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Diff → file view: **column arrives** | `glide(BASE)` for the layout (the diff and Commit pane glide to their new frames); the column itself `enter(FAST, EaseOut, opacity 0, TranslateX −slide)` | 240 ms ease-in-out / 180 ms ease-out | cut |
| Diff → file view: **middle, same content** | none beyond the glide: the same diff at the same scroll, applied on its first layout | — | — |
| Diff → file view: middle, new content (stash file, history) | existing `file_pane` entrance from the trailing edge | `BASE` ease-out | cut |
| Diff → file view: work-tree file | middle body `fade()` in place | `FAST` | cut |
| Diff → file view: **Commit pane, same commit** | **none**: identical content (built without `rise`) | — | — |
| Commit pane, another commit (↓, click) | body `rise()` (the details' own) | `FAST` ease-out | cut |
| Commit pane hides or shows (window resized) | none: follows the resize frame by frame | — | — |
| FILE HISTORY selection moves | `selection_fill` wash (existing); the middle diff replaces in place | `FAST` | cut |
| List lands | rows appear at once with the selection on; the skeleton (after `REVEAL_DELAY`) is replaced in place | — | — |
| Paging to an old commit, reveal | `scroll_to_index`, not animated (a glide through hundreds of rows would make the user wait) | — | — |
| Not-listed line appears / goes | `fade()` / gone at once | `FAST` | cut |
| History ↔ Blame | segment fill wash; middle body `fade()`; column and Commit pane unchanged | `BASE` / `FAST` | cut |
| Another file from CHANGED FILES | column list replaced in place (`fade()`); middle body `fade()`; Commit pane: none | `FAST` | cut |
| Hunk action, focus returns | none (focus ring moves) | — | — |
| File view → diff (Back, Esc) | `glide(BASE)`: the column goes and the diff glides back to its width. Middle: none if the same diff (`Still`), else body `fade()`. Right pane: none if the details' commit is the one shown, else the details' rise. | 240 / 180 ms | cut |
| File view → history (opened from the history) | existing `DiffMotion` close with the history fading back, plus `glide(BASE)` | as today | cut |
| Folder cut changes (`…/[lang]/` → `…/` → gone) | none: follows the resize | — | — |
| Diff header goes compact / folds | none (existing) | — | — |
| Watcher re-reads FILE HISTORY | none: the user did not act | — | — |
| Scroll restored (open, Back) | **none, and no hiding**: the offset is set on the diff's first layout, before its first frame is drawn. The fixed 50 ms timer and the `opacity 0` hold are removed in both `diff.rs` and `file_view.rs`. The column's centred reveal drops its 50 ms timer the same way (on the list's first layout). | — | — |

Every entrance goes through `motion()`; `glide` does nothing under
`reduce_motion()`.

## 8. Acceptance criteria

Scenes (in `src/shell/scene.rs` and `scripts/shot.sh`):

- `file-diff`, `file-diff-history`: kept. `file-diff-history` now shows the
  column layout.
- **`file-diff-deep`** (new): the newest commit's changed file with the
  most folders, its single-file diff open. Shoot it with
  `SHOT_SIZE=900x700` and `SHOT_SIZE=1100x800` to see the folder's
  cut.
- **`file-diff-history-wip`** (new): `wip`, the first tracked changed
  file's unstaged diff, then History pressed.

Shoot `file-diff-history` in light and dark at 1440 × 900, and at
`SHOT_SIZE=1920x1080` and `SHOT_SIZE=1280x800` (`scripts/shot.sh` sizes the window with `SHOT_SIZE`; `GITHAGO_SIZE` only sets the size it opens at), on crepe.

Checklist:

- [ ] `file-diff-history`: left to right: rail, sidebar, a 256 pt FILE
      HISTORY column, the diff, and the Commit pane. FILE HISTORY is **not**
      in the right pane.
- [ ] The column's header reads `FILE HISTORY` (Eyebrow) and the count
      (Meta) on the 12 pt spine, on the same centre line as the diff
      header's path. It has no ×, and no rule under it.
- [ ] The only new line is one 1 pt `border` hairline between the column
      and the diff. There is no line between the sidebar and the column
      other than the sidebar's own edge, and no shadow anywhere.
- [ ] The selected row (the `selection` fill) is the commit from
      `file-diff`, and it is in view.
- [ ] The right pane's header reads `Commit` (Heading) and the same short
      sha as the selected row (Mono), with Copy and no ×. Its body shows
      that commit's message, author and CHANGED FILES, with the open file's
      row selected and no View all changes button.
- [ ] Comparing `file-diff` with `file-diff-history` at 1920 × 1080: the
      right pane's content is identical (same commit, same text), and the
      middle shows the same diff with the same first lines.
- [ ] 1440 × 900: the diff is at least 480 pt wide and its header shows
      History and Blame as glyphs. The Commit pane is narrower than 360 but
      still shown.
- [ ] 1280 × 800: the Commit pane is not shown. The diff fills to the
      window's edge, and the column keeps 256 pt.
- [ ] The dock sits centred over the diff, not over the column.
- [ ] Dark: the column and the diff read as one flat surface split by a
      hairline. Rows are legible, the selected row's fill is visible, and
      nothing is brighter than the file name.
- [ ] `file-diff-deep` at 1100 × 800 and 900 × 700: the folder shows whole,
      or cut at its head (`…/[lang]/`), or as `…/`, or not at all. It is
      **never** a lone letter (no `y Analytics.tsx`). The file name is
      always whole.
- [ ] `file-diff-history-wip`: the first row is the work in progress,
      selected. The right pane reads `Work in progress`, `Not committed
      yet`, the change line and Open in Changes. The middle shows the hunk
      buttons.
- [ ] Pressing Stage on a hunk in `file-diff-history-wip` with the
      keyboard: after the patch is read again, the focus ring is on the
      same hunk's button (or Back), never on nothing.
- [ ] Opening (History) and Back recorded with motion on: the column fades
      in from the left while the diff glides right over about 240 ms. The
      diff is never blank and never drawn at the top first, then jumped.
      With Reduce motion on, both are cuts.
- [ ] Opened on a commit that is several pages old: no "not in this file's
      log" line appears while pages are read. The skeleton shows under the
      rows instead.
- [ ] Blame opened from an old commit's diff ends on that commit's blame,
      never stuck on its skeleton, even when a page read fails (the note
      shows).
- [ ] Back, or Esc, returns to `file-diff`'s screen: the column gone, the
      same diff, the commit's details on the right, and the keyboard on
      History.
- [ ] No raw colour in the change: `rg -n '#[0-9a-fA-F]{6}' src/shell`
      finds nothing new. (Use `rg` for this check: `bgrep` was seen to print
      matched text wrongly in this tree.)
- [ ] VoiceOver: the column is "File history, group". The Commit pane is
      "Commit 6d093e5, group". The list says "History of <path>, N
      commits".

## 9. Defects carried from round one

These are fixed in the same round. Each is in the criteria above.

1. **[major] The folder shrinks to a lone letter.** `diff.rs::path_group`
   lets `FOLDER_SHRINK` squeeze the folder to a few points, and the text
   draws one glyph without an ellipsis (`yoshi/app/[lang]/Analytics.tsx`
   shows as `y Analytics.tsx`). Apply the folder rule in section 2:
   whole, cut at its head, `…/`, or gone, worked out from `Squeeze`'s
   measurements.
2. **[minor] A 50 ms blank on History and Back.** `file_view.rs::history_body`
   and `diff.rs::diff_pane` (`Return::Still`) hold the diff at opacity 0 for
   a fixed 50 ms, then set the scroll. Instead, set the offset on the diff
   view's first layout with a height (or its first `on_scroll` that reports
   the content's height, if rows are not measured at layout), with no timer
   and no opacity hold.
3. **[minor] Blame stuck on Loading.** In `store/inspect.rs::read_file_log`,
   the `Err` landing with a list already shown returns without clearing
   `seeking`. `follow_file`'s Blame then waits for good
   (`specs/FileHistoryBlameAtStuck.cfg`). Clear `seeking` there, as the
   other ends of a seek do.
4. **[minor] "Not in this file's log" flashes while seeking.**
   `file_view.rs`'s `unlisted` must also require that seeking has ended
   (`!seeking`; expose it read-only from `Inspect`).
5. **[minor] Focus lost after a hunk button in the file view.** The diff
   pane's pressed-button refocus effect (`diff_pane`, `Shown::pressed`) does
   not exist for the file view's `hunk_separator`. Move that effect into a
   shared function of `Shown`, used by both, with the file view's Back as
   the fallback. The file view keeps its hunk actions, because its work in
   progress is the same diff the user stages from.
6. **[minor] Stale spec comments.** Bring the comments in line with the
   code:
   - `specs/FileHistorySeek.tla`: the `Err` landing with a list kept must
     say that `seeking` is cleared (after fix 3). The Blame invariant's
     comment must say the blame falls back to the commit the view is on
     (`blame_target`), not to HEAD, when no listed row is selected.
   - `specs/FileHistoryReturn.tla`: it must not mention FILE HISTORY's ×
     (gone). Its `Fix` note must match what `diff_pane` does on
     `Return::Still` now. The scroll restore is layout-driven, not a
     timer.
   - Re-run each `.cfg` and note the results in `specs/README.md`.

## 10. `ui` changes made with this brief

- `src/ui/theme.rs`: added `FILE_HISTORY_W` (256) and `FILE_DIFF_MIN`
  (480), with `#[allow(dead_code)]` until the file view uses them. No
  existing call site changes, and `cargo build` passes.
- `src/ui/controls.rs`: no change in this round (`segment_button` from
  round one stands).
- `theme.json`: unchanged.
