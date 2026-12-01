# Everyday git, part 2: hunks and lines, merge, force push, remotes, conflicts

`docs/quality.md` A4, A8, A14 and A11 (order of work, item 5, the rest). Four
changes that share the diff viewer, the branch menus, the toolbar's Push and
one new surface, the in-progress banner:

1. **A4, hunk and line staging**: in the diff (unified and split), stage,
   unstage or discard one hunk from its header, or the lines selected on the
   line numbers.
2. **A8, merge**: "Merge X into main…" in a branch's menu (sidebar LOCAL and
   REMOTE rows, the history's commit menu). It fast-forwards when it can,
   otherwise it makes a merge commit. Undo takes it back.
3. **A14, force push with lease and remotes**: "Force push with lease…" in the
   Push button's menu, behind a red confirm. Settings ▸ Repositories lists the
   shown repository's remotes, with Add and Remove.
4. **A11, conflicts**: an operation that stops on conflicts stays in
   progress. A banner says what is in progress and how many files are
   conflicted, with Continue, Abort and, for a rebase, Skip. Conflicted files
   are listed first in Changes. Each one can take a side, open in an editor or
   be marked resolved, and its diff shows the conflicts side by side.

The display is locked for this change. No screenshots were taken for the brief,
and the design review works from code. Section 8 lists what to check on screen
later. Those checks are never blockers or major findings.

## 1. Goal

**Hunks and lines.** Commit part of a file without the terminal. The user opens
a changed file's diff. On each hunk's header they press **Stage** (or
**Unstage** in the staged diff, or **Discard**). To be finer, they press a line
number, shift-press another, and press **Stage 3 lines** in the diff's header.
From the keyboard, ⌥↓ and ⌥↑ move between hunks, S stages, U unstages and ⌘⌫
discards.

**Merge.** Bring a branch into the current one. The user right-clicks
`feature/x` (in LOCAL, REMOTE or on its commit in the history) and chooses
**Merge feature/x into main…**. A confirm says what will happen: main
fast-forwards 3 commits, or a merge commit joins 3 commits. Undo (⌘Z) takes it
back.

**Force push and remotes.** Replace a remote branch after a rebase without
losing someone else's push. The user right-clicks Push (or uses ⌥⌘P) and
chooses **Force push with lease…**. A red confirm names the branch and how many
remote commits it replaces. If the remote moved since the last fetch, git
refuses and nothing is lost. In Settings ▸ Repositories the user adds a remote
(name and URL, checked as they type) or removes one.

**Conflicts.** Finish what was started instead of having it undone. When a
merge, pull, cherry-pick, revert, rebase or stash pop stops on conflicts, the
window says so in a banner and lists the conflicted files first. For each file
the user takes main's side or feature/x's side (the whole file, or one conflict
at a time in its diff), opens it in an editor, or marks it resolved. Then they
press **Continue**, or **Abort** to go back to where they were. A repository
opened while it is mid-merge shows the same banner.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | No new pane and no new toolbar button. Hunk actions are words on the hunk header row that is already there. Line staging uses the diff header's one action, which changes its words. Merge and force push live in the menus where the branch and Push already are. Every action is one press, or one press and one confirm when work could be lost. Nothing waits: a stopped merge no longer runs an abort the user didn't ask for, and Continue is enabled as soon as the last conflict is resolved. In-progress detection reads only the files `git status` already touches, so loads stay at about 52 ms. |
| 2. Celebrate typography | The banner is a Heading sentence ("Merging feature/x into main") with a Meta count beside it. It has no icon wall and no badges. A hunk header is Meta "Lines 12–18" and the function in Mono. Its actions are 12 pt words, not glyphs. A conflict says which branch is which in words ("Take main", "Take feature/x"), never "ours/theirs". The ramp is unchanged: Title, Heading, Body, Meta, Eyebrow and Mono only. |
| 3. Alive in motion | The banner glides in and out (the panes below move), as the error bar does. The CONFLICTED group and the composer glide when an operation starts or ends. A hunk header's focus fill washes in. Rows the user's own staging moves glide between groups. Data the watcher brings plays nothing. Reduced motion makes all of it instant (section 7). |
| 4. Content, not chrome | The diff is where hunks are staged, and the hunk header carries the actions. A conflicted file's diff shows the two sides of each conflict, not raw `<<<<<<<` lines. The banner holds only the state and its three verbs. Push gets a menu, not a second button. Remotes are a list in Settings, not a sidebar panel. |
| 5. Authentically digital | Flat fills only: `muted` for the hunk band, `selection` for the focused hunk, `accent` (the accent's quiet tint) for the banner, `destructive` for the conflict glyph. No bevels or shadows. Conflicts in the diff use the existing `modified` hue on both sides, because neither side is "deleted". **No new colour**: `theme.json` is unchanged. |

## 2. Layout

The window's frame keeps its sizes: rail (184), toolbar (52), sidebar (236),
history or diff (flex), right pane (360). The only new full-width element is
the banner.

### The window, top to bottom

```
toolbar 52                                          (unchanged)
banner 44 (while an operation is in progress)       new, under the toolbar
error bar ≥36 (while there is an error)             unchanged, under the banner
sidebar | history or diff | right pane              flex
```

The banner sits above the error bar. The banner is a state that lasts. The
error bar is about the last action, and both can show (a Continue that git
refused). Neither overlaps the panes: the panes are pushed down and glide
(section 7).

### In-progress banner (`ui::controls::banner`, 44 pt, full width)

```
| 12 |◇14| 8 |Merging feature/x into main| 8 |3 files conflicted|  flex  |[Abort]| 8 |[Skip commit]| 8 |[Continue]| 12 |
```

- Fill `accent` (the accent's quiet tint), with no rule above or below. The
  toolbar's own `border_b` is the only line.
- Glyph `Icon::Conflict` 14 pt in `foreground`, on the 12 pt spine (`px_3`),
  as the error bar's glyph.
- Title `Type::Heading`, which truncates first. Then 8 pt and the detail in
  `Type::Meta`, tabular, which never truncates. Both sit on one baseline.
- Actions: `Size::Md` (28 pt), `gap_2`, ending 12 pt from the trailing edge.
  **Abort** `Variant::Ghost`, **Skip commit** `Variant::Default` (a rebase or
  a cherry-pick/revert sequence only), **Continue** `Variant::Primary`. The
  Primary is the trailing one, as in dialogs.
- Height: `min_h(size::BANNER)` 44, `py_2`. It grows only if the actions wrap
  (they don't at the minimum window width, about 1000 pt, and the title
  truncates first).

### Diff header (`shell/diff.rs`, 40 pt, unchanged frame)

`[Back] dir/name · origin` · flex · `[Unified|Split]` · trailing actions. The
trailing actions now depend on the source and on the line selection:

| Source | No lines selected | Lines selected |
|---|---|---|
| Unstaged / Untracked | `[Trash]` Discard file · `Stage file` (Primary Sm) | `[Trash]` Discard 3 lines · `Stage 3 lines` (Primary Sm) |
| Staged | `Unstage file` (Primary Sm) | `Unstage 3 lines` (Primary Sm) |
| Conflict | `[External]` Open in editor · `Take main` (Ghost Sm) · `Take feature/x` (Ghost Sm) · `Mark resolved` (Primary Sm) | (no line selection in a conflict diff) |
| Commit, stash, against work tree | nothing (as today) | nothing |

- The trailing group keeps `gap_2`. The path truncates (directory first, then
  the name) before any action does.
- The origin Meta for a conflict reads `Conflict · main left, feature/x right`
  (split) or `Conflict · main above, feature/x below` (unified).
- Branch names in buttons are cut to 24 characters with an ending `…`. The
  accessible name always holds the full name.

### Hunk header (`ui::controls::hunk_header`, one diff row, 20 pt)

nsh's `DiffView` draws one separator row for each `@@` line of a patch, and
the app draws it through `render_separator`. The app's renderer returns:

```
| 8 |Lines 12–18| 8 |fn load_snapshot(…)        flex …| 8 |[Discard]| 2 |[Stage]| 1 |
```

- Fill `muted` (nsh's own separator fill), with no rule. The hunk under it
  starts on the next row, so the band is the divider.
- `Lines 12–18`: Meta, tabular. This is the new file's range, or the old one's
  for a hunk that only deletes (`Line 12` for one line). For a conflict it
  reads `Conflict 1 of 3 · lines 40–52`.
- The function git names after `@@` (the hunk's context): Mono, `muted_
  foreground`, truncating at its end. It is empty when git names none.
- Actions: `Size::Xs` (18 pt, 12 pt text, `radius-sm`), `Variant::Ghost`,
  2 pt apart, 1 pt from the trailing edge so they centre in the 20 pt row.
  - Unstaged or Untracked diff: **Discard**, **Stage**.
  - Staged diff: **Unstage**.
  - Conflict diff: **Take main**, **Take feature/x**, **Take both**.
  - Commit, stash and against-work-tree diffs: none. The row shows only the
    range and the context.
- **Focused hunk** (the one S, U, ⌘⌫ and ⌥↓/⌥↑ act on): fill `selection`, and
  the range text `foreground`. One hunk at most.
- In a patch of several files ("All changes"), each file's hunks keep their
  own headers. nsh counts `gap` across files, so the app maps gap *n* to the
  *n*-th `@@` of the patch.

nsh's line selection is drawn by nsh itself (`line_selected`, a faint tint of
`primary`) and stays as it is.

### Changes pane (360 pt)

```
pane_header 40      Changes 7 files            [Path|Tree] [Trash]
CONFLICTED FILES 3                                      (new, first, open)
  ◇ src/  store.rs                               [⋯] [✓]
UNSTAGED FILES 2                                [Stage all]
STAGED FILES 2                                  [Unstage all]
composer (hidden while an operation is in progress)
```

- **CONFLICTED FILES**: a `file_group` like the others, shown only while at
  least one file is conflicted. It has a chevron, an Eyebrow title and a Meta
  count, and no action on all. Rows are `file_row_bound` with glyph
  `Icon::Conflict` in `destructive`. Their actions, revealed on hover, focus or
  selection as other rows' are: `[⋯]` `icon_button_bound(Icon::More, "More
  actions for store.rs")`, which opens the file's resolve menu, then `[✓]`
  `icon_button_bound(Icon::Check, "Mark store.rs resolved")`.
- Conflicted files are no longer listed in UNSTAGED (today they are, with a
  hidden Discard). A file is in one group or the other.
- **The composer is hidden while an operation is in progress.** Committing
  then is what Continue does (or would be wrong mid-rebase). The groups take
  the room, and the composer glides back when the operation ends. The summary
  and description the user typed before are kept.
- The pane header's Discard all stays, disabled while conflicts remain
  (`Discard all changes` would fight the operation). Its tooltip then reads
  `Finish or abort the merge first`.

### Settings ▸ Repositories (560 pt column, unchanged rhythm)

A new setting after "Open repositories", before the Reopen switch:

```
Remotes                                             Heading
Of open-webui, the repository shown.                Meta, mt_1
  ☁ origin       https://github.com/x/open-webui.git        [Remove]
  ☁ upstream     git@github.com:y/open-webui.git            [Remove]
[Add remote…]                                       Default Md, gap_2 after the list
```

- Rows are `ui::controls::remote_row` (new): a 24 pt `secondary` well with
  `Icon::Cloud`, the name (Body) over the URL (Mono, selectable, truncating,
  the full URL as a hint), and `Remove` (`Variant::Ghost`, `Size::Sm`, always
  shown) at the end. They are 44 pt tall, like `repository_row`, so the two
  lists share one rhythm.
- With no repository shown: Meta `No repository shown.` and the button is
  disabled. With no remotes: Meta `No remotes. Add one to fetch, pull and
  push.`, then the button.
- New rows rise in (`motion::rise()`), and removed rows glide out, as
  repository rows do.

### Menus (native, `popup_menu_at`)

**LOCAL row** (`branch_menu::items`), new item after New/Rename/Delete:

```
Checkout feature/x
──────
New branch from feature/x…
Rename feature/x…
Delete feature/x…
──────
Merge feature/x into main…      (disabled: current branch, detached HEAD, busy, in progress)
──────
Upstream                      ▸
```

**REMOTE row** (new menu, through `with_menu` as LOCAL rows; ⌃↩ opens it):

```
Merge origin/feature/x into main…
```

**History commit menu** (`commit_menu::items`): after the Checkout items, one
item per branch (local, then remote) pointing at the commit that is not HEAD's
branch, `Merge feature/x into main…`. With more than three, they go into a
submenu `Merge into main ▸`. A commit with no branch gets no merge item, because
merging a bare commit is not this feature.

**Push** (right-click or ⌃↩ on the toolbar's Push, menu bar Repository):

```
Push main to origin/main                   ⌘P
Force push with lease…                     ⌥⌘P   (disabled: no upstream, detached, busy, in progress)
```

**Conflicted file** (the `[⋯]` button, a right-click on the row, or ⌃↩):

```
Take main's version
Take feature/x's version
──────
Open in editor
──────
Mark resolved
Restore conflict          (only after a Take or Mark resolved in this operation)
```

## 3. Components

| Where | Control | Notes |
|---|---|---|
| Banner | **`banner`** (new, `src/ui/controls.rs`, added) | glyph `Icon::Conflict`; title and detail closures; actions are `button` |
| Banner actions | `button` (`Variant::Ghost` / `Default` / `Primary`, `Size::Md`) | disabled while `busy`; Continue disabled while conflicts remain |
| Hunk header | **`hunk_header`** (new, added) | returned by the `DiffView`'s `render_separator` |
| Hunk actions | `button(…, Variant::Ghost, Size::Xs, …)`, **`Size::Xs`** (new, added) | disabled while `busy` |
| Diff header actions | `button` Primary Sm, Ghost Sm; `icon_button` Trash, **`Icon::External`** (new) | as the table in section 2 |
| Line selection | nsh `DiffView`'s own (`on_line_selection_change`, `selected_lines`, `set_selected_lines`) | the app keeps the last range in a signal; nothing new is drawn |
| CONFLICTED FILES | `section_header`, `file_list`, `file_row_bound`, `icon_button_bound` with **`Icon::Conflict`**, **`Icon::More`** (new), `Icon::Check` | as the other two groups |
| Conflicted file menu, branch menus, Push menu | `popup_menu_at`, `MenuItem` | native, as today |
| Merge, force push, abort, take, remove remote confirms | `alert_dialog` | `.action` (plain) or `.destructive` (red) by the rule in "Dialog copy" |
| Add remote | the text dialog (`Prompt`), two fields | each field checked as typed (below) |
| Remotes list | **`remote_row`** (new, added), `button` | in `shell/settings.rs`'s `repositories` |

### `banner(glyph, title, detail, actions)` (new)

A state the repository is in until the user ends it. It is not an error.

| State | Look |
|---|---|
| Rest | `accent` fill; glyph and title `foreground`; detail `muted_foreground` |
| Hover, pressed | the banner itself doesn't respond (it is not pressable); its buttons do as `button` does |
| Focused | not focusable itself; Tab reaches its buttons (`focus_ring` on each) |
| Disabled | its buttons disable (busy; Continue while conflicts remain), each with `disabled_style` |
| Selected | not applicable |

Role `Alert`, so screen readers hear it as it arrives (the error bar does the
same). Its label is `title, detail` ("Merging feature/x into main, 3 files
conflicted"). The visible texts are hidden from screen readers so they are not
read twice.

### `hunk_header(lines, context, label, focused, actions)` (new)

| State | Look |
|---|---|
| Rest | `muted` band; range Meta `muted_foreground`; context Mono `muted_foreground` |
| Hover (row) | no change: the row is not pressable. Its buttons wash on hover |
| Pressed | the row doesn't respond. A button settles to `PRESS` 0.97 |
| Focused (the keys' hunk) | `selection` fill, washing in over `FAST` ease-out; the range in `foreground` |
| Disabled | buttons at the Ghost disabled opacity (0.35) while busy |
| Selected | same as Focused: the focused hunk *is* the selected hunk |

Role `Group`, labelled `Hunk 2 of 5, lines 12 to 18, in fn load_snapshot`
(`Conflict 1 of 3, lines 40 to 52`). Its buttons follow in reading order.

### `Size::Xs` (new variant of `Size`)

18 pt tall, 6 pt side padding, `text_xs` (12 pt), 12 pt glyph, `radius-sm`.

| State | Ghost (the only variant used at XS) |
|---|---|
| Rest | no fill, `muted_foreground` text |
| Hover | `input` fill, `foreground` text, over `INSTANT` (`secondary` wouldn't show on the `muted` band) |
| Pressed | `input` fill, scale `PRESS` 0.97 |
| Focused | `focus_ring` (2 pt `ring` outside) |
| Disabled | opacity 0.35 |
| Selected | not applicable |

Primary and Default at XS keep their Sm fills. The brief uses neither.

### `remote_row(name, url, actions)` (new)

| State | Look |
|---|---|
| Rest | `secondary` well with the cloud glyph; name Body `foreground`; URL Mono `muted_foreground` |
| Hover, pressed, focused | the row doesn't respond; its Remove button does as Ghost Sm |
| Disabled | Remove disabled while the shown repository is busy |
| Selected | not applicable |

Label `origin, https://github.com/x/open-webui.git`.

### Icons (new, `src/ui/icons.rs`, added)

- `Icon::Conflict`: two chevrons meeting (`> <`), a conflict. Used in the
  banner and on conflicted rows (replacing today's Minus, which said
  "deleted").
- `Icon::More`: three dots, the conflicted row's menu button.
- `Icon::External`: a box with an arrow leaving it, Open in editor.

### Line selection: what is staged

nsh selects lines on **one side** at a time: press a number, shift-press
another on the same side, or drag. In unified layout the old-number column
selects deleted lines and the new-number column selects added lines. In split,
each side selects its own.

- **What is tinted is what is staged.** A selection on the new side stages its
  *added* lines. A selection on the old side stages its *deleted* lines.
  Context lines in the range are ignored. A deleted line that the new side's
  range passes over is not tinted, so it is not staged.
- So a changed line (one deleted plus one added) takes two steps to stage
  whole: select the new line and press Stage, then the old line and press
  Stage. Staging the added half alone is valid git (the old line stays as
  context in the index). The hunk's Stage does both at once, and is the
  common path.
- The header's action counts the lines that would change: `Stage 3 lines`
  (`Stage 1 line`). A range with no changed lines in it (context only) leaves
  the header at `Stage file`, and S does nothing.
- The selection clears when the diff is read again (nsh's `texts_changed`),
  so after staging there is nothing stale to press.
- Escape clears the selection before it closes the diff (`step_back` gains a
  first step).
- A two-sided selection (both halves of a changed line at once) and keyboard
  line selection need nsh support. Both are follow-ups, noted for the nsh
  side. Until then, keyboard users stage by hunk (section 6).

### What partial staging refuses

| Case | Hunk actions | Line selection | What the user sees |
|---|---|---|---|
| Text file, modified | yes | yes | |
| New file (untracked) | Stage, Discard | Stage, Discard | Stage first runs `git add --intent-to-add`, so the file is tracked as empty; the hunk then applies |
| New file (staged), unstaging part | Unstage | Unstage | applies in reverse to the index; the file stays added |
| Deleted file | Stage, Unstage | yes | staging only part of a deletion keeps the file in the index with the other lines (the patch is rewritten as a modification) |
| No newline at end | yes | yes | the `\ No newline at end of file` marker goes with the last line it belongs to |
| CRLF lines | yes | yes | patches are built from the raw bytes of the diff, never re-encoded or trimmed; `--whitespace=nowarn`, never `--ignore-whitespace` |
| Renamed or copied (staged diff) | refused | refused | the hunk actions are hidden and the diff's origin says `Renamed: unstage the whole file to split it` |
| Binary | no hunks | no | `Binary file: stage or discard it whole` (notice line), with only the file actions |
| Mode change only | no hunks | no | `Only its mode changed: stage it whole` |
| Submodule | no hunks | no | the file actions only |
| Conflicted | not offered | not offered | its diff is the Conflict diff, with Take and Mark resolved |
| The file changed since the diff was read | the action runs nothing | same | error bar: `store.rs changed since its diff was read, so nothing was staged. The diff has been read again.` and the diff rereads |

## Dialog copy

The rule from `commit_menu::Risk` stays: red (`destructive`) only for real
loss, plain (`action`) when git keeps it safe or Undo can take it back.

**Discard a hunk or lines** (`Risk::Destructive`)
- Title `Discard lines 12–18 of store.rs?` (lines: `Discard 3 lines of
  store.rs?`)
- Description `They go back to how they are in the index. A copy of the file's
  changes goes on the stash list as “githago discard: store.rs (lines 12–18)”:
  apply it there to get them back.`
- Button `Discard`. The copy is made first, in the same operation. If the copy
  fails, nothing is discarded (as file Discard does today).

**Merge** (`Risk::Guarded`), counted before the alert opens (`rev-list --count
HEAD..feature/x`, `merge-base --is-ancestor HEAD feature/x`)
- Fast-forward: title `Merge feature/x into main?`. Description `main moves
  forward to feature/x: 3 commits, no merge commit. Undo moves it back.`
  Button `Fast-forward`.
- Merge commit: title `Merge feature/x into main?`. Description `A merge
  commit joins feature/x's 3 commits into main, with the message “Merge branch
  'feature/x'”. If they conflict, you resolve them here, or abort.` Button
  `Merge`.
- Nothing to merge: title `main already has feature/x`. Description `Every
  commit of feature/x is on main. Nothing to merge.` One button, `OK`.
- Uncommitted changes, fast-forward: add `Your 2 changed files come along. If
  the merge changes them too, git refuses and nothing changes.`
- Uncommitted changes, merge commit: refused before git runs. Title `Commit or
  stash your changes first`. Description `A merge that stops on conflicts
  can't be aborted cleanly over 2 uncommitted files.` Buttons `Cancel` and
  `Stash changes…` (opens the existing Stash dialog; the user merges again
  after).
- Runs `git merge --ff` (fast-forward when it can) or `git merge --no-edit
  <ref>`, with the ref after `--` where git allows it, and never typed by the
  user.

**Force push with lease** (`Risk::Destructive`), counted from the last fetch
(`rev-list --count main..origin/main` replaced, `origin/main..main` pushed)
- Title `Force push main to origin/main?`
- Description `origin/main has 3 commits that main doesn't. They are replaced
  by main's 5. If anyone pushed to origin/main since your last fetch, the push
  is refused and nothing is lost.`
- Button `Force push`. Runs `git push --force-with-lease --force-if-includes
  origin main` (explicit refspec to the upstream's remote and branch, never a
  bare `--force`).
- Remote has nothing main lacks: a plain alert, `Nothing on origin/main would
  be replaced: this is an ordinary push.` Button `Push`. Runs the ordinary
  push.
- Refused (stale lease): error bar `origin/main has moved since your last
  fetch, so nothing was pushed. Fetch, look at the new commits, then try
  again.` then git's message.

**Abort** (banner), `Risk::Guarded`, or `Risk::Destructive` once a file has
been resolved or edited in this operation
- Title `Abort the merge?` (`rebase`, `cherry-pick`, `revert`, `applying the
  stash`)
- Description `main goes back to where it was before the merge.` If a file was
  resolved: add `The 2 files you resolved lose their resolutions.`
- Button `Abort merge`. Runs `git merge --abort` (`rebase --abort`,
  `cherry-pick --abort`, `revert --abort`, `am --abort`). For a stash: `git
  reset --merge`, offered only when the index was clean before the apply (else
  the Abort button is hidden and the detail says `the stash is kept`).

**Skip** (rebase), `Risk::Guarded`, because Undo after the rebase brings the
branch back
- Title `Skip 1a2b3c4 “Fix the cache”?`
- Description `The rebased main won't have this commit. Undo after the rebase
  brings main back as it was.`
- Button `Skip commit`.

**Take a side, whole file**: no confirm while the file is as git wrote it.
Once the user has edited it (its hash differs from the one recorded when the
operation stopped), `Risk::Destructive`:
- Title `Replace your edits to store.rs with main's version?`
- Description `The file becomes main's version, and is marked resolved.`
- Button `Take main`.

**Mark resolved with markers left** (`Risk::Guarded`)
- Title `store.rs still has 2 conflicts. Mark it resolved?`
- Description `It is staged with the conflict markers in it.`
- Button `Mark resolved`.

**Add remote** (text dialog)
- Title `Add a remote to open-webui`
- Fields: `Name` (initial `origin` when the repository has no remote, else
  empty) and `URL` (empty). Return in either confirms.
- Checks, shown under the field they are about (`field_error`), confirm
  disabled while any fails:
  - Name: git's ref rules for `refs/remotes/<name>` (as `RefName` does), not
    starting with `-`, and `A remote named origin already exists.`
  - URL: one of `https://`, `http://`, `ssh://`, `git://`, `file://`,
    scp-style `user@host:path`, or an existing local folder. Refused: a
    leading `-`, whitespace or control characters, and any `<transport>::`
    form (`ext::` runs commands), with `githago adds https, ssh, git and file
    URLs.` `http://` is allowed with the note `Not encrypted.` under the field
    (Meta, not an error).
- Confirm `Add remote`. Runs `git remote add -- <name> <url>` with both as
  arguments. Nothing is typed into a shell. Does not fetch.
- *Needs a per-field `check`* (`PromptField.check: Option<Check>`), shown
  under its field. `Prompt.check` stays for the existing first-field callers.
  This is in `store.rs` and `shell/prompt.rs`, not `ui`.

**Remove remote** (`Risk::Guarded`: nothing on the server or on local branches
is lost)
- Title `Remove remote upstream?`
- Description `Its 12 remote branches leave the sidebar. main and dev stop
  tracking it. Nothing on the server changes.` (The tracking sentence only
  when some branch tracks it.)
- Button `Remove`. Runs `git remote remove -- <name>`.

## 4. Tokens

**No change to `theme.json`.** Existing colour tokens only:

| Token | Use |
|---|---|
| `accent` | the banner's fill (the accent's quiet tint, per accent and appearance) |
| `muted` | hunk header band |
| `selection` | the focused hunk's band |
| `input` | XS Ghost hover and press |
| `foreground`, `muted-foreground` | banner title / detail; hunk range and context |
| `primary`, `primary-foreground` | Continue; the diff header's Stage / Unstage / Mark resolved |
| `secondary` | Default buttons (Skip commit); the remote row's well; Ghost Sm hover |
| `destructive` | conflicted row glyph; the error bar (unchanged) |
| `modified` | conflict diff: both sides' line tint (10 %), word tint (25 %), bars and line numbers, through the `DiffView`'s `styles` for the conflict source only |
| `added`, `deleted` | unchanged in every other diff |
| `ring` | focus rings |

Sizes added to `ui::theme::size` (added with this brief):

| Token | Value | Use |
|---|---|---|
| `size::XS` | 18 | XS buttons on a hunk header |
| `size::BANNER` | 44 | the banner's minimum height |
| `size::DIFF_LINE` | 20 | a diff row, which is nsh's `DiffView` default line height; the hunk header's height |

Existing: `size::MD`, `size::SM`, `size::GLYPH_SM`, `size::PANE_HEADER`,
`size::LIST_ROW`, `t::CHANGES_W`. Motion: `motion::INSTANT`, `FAST`, `BASE`,
`SLOW`, `fade()`, `rise()`, `glide(ms)`. No new motion token.

## 5. States

### Hunk and line staging (A4)

| State | What shows |
|---|---|
| Diff loading | as today ("Loading…" after `REVEAL_DELAY`); no headers yet |
| Diff ready, one hunk | one header with its actions |
| Many hunks (100+) | nsh virtualises rows; headers come and go with their rows; the focused hunk is kept by index across scrolling |
| Long function context | truncates at its end; the range and actions never do |
| Very long range (`Lines 10240–10388`) | tabular figures; fits (about 110 pt) |
| Lines selected | nsh's tint on the chosen side; header action `Stage 3 lines`; Trash tooltip `Discard 3 lines` |
| Busy | hunk actions and the header's actions disabled; the selection stays |
| Last hunk staged | the unstaged diff is empty: the view follows the file to its staged diff (as `Stage file` does today), and focus goes to the diff's Back button |
| Not the last hunk | the diff rereads in place, the scroll is kept, and the focused hunk becomes the one now at the same index (the next) |
| Refused (rename, binary, mode, submodule) | section 3, "What partial staging refuses" |
| Changed underneath (watcher, terminal) | nothing is staged; the error bar's sentence; the diff rereads |
| `git apply` fails | error bar: `Couldn't stage lines 12–18 of store.rs.` then git's message; nothing changed (`apply` is all or nothing) |
| Untracked file, intent-to-add then apply fails | the intent-to-add is undone in the same operation (`git rm --cached`), so the file is untracked again |

### Merge (A8)

| State | What shows |
|---|---|
| Counting before the confirm | nothing for up to `REVEAL_DELAY`; the alert opens when the count is in |
| Fast-forward done | history moves (HEAD's row); toolbar Undo reads `Undo merge of feature/x` |
| Merge commit done | the new merge commit lands at the top (`CommitLanding`, as a Commit's does); Undo as above |
| Nothing to merge | the one-button alert; nothing runs |
| Conflicts | no error bar: the banner (A11) |
| Refused by git (changes in the way) | error bar: `Couldn't merge feature/x: your changes to these files are in the way.` then git's message |
| Detached HEAD / current branch / in progress / busy | the menu item is disabled |

### Force push and remotes (A14)

| State | What shows |
|---|---|
| Pushing | the toolbar's existing `· Pushing…` note; Push disabled |
| Done | note goes; the REMOTE rows and the lane (`↑0`) update from the reread |
| Stale lease | error bar sentence (above) |
| No upstream | `Force push with lease…` disabled; its menu label stays (native menus can't show a reason, so the Push tooltip says `Push (⌘P) · Force push needs an upstream`) |
| Remotes list, many (10+) | all listed; Settings scrolls |
| Long URL | truncates at its end; full URL in its hint and accessible name |
| Add with a bad URL | the field's inline error; confirm disabled |
| Add refused by git | error bar in the repository, `Couldn't add remote origin.` then git's message (Settings shows the error bar's sentence under the list as Meta in `destructive`, because the repository's bar is hidden under Settings) |
| Remote removed | its row glides out; its remote branches leave the sidebar on the reread |

### Conflicts and in-progress operations (A11)

| State | Banner title | Detail | Actions |
|---|---|---|---|
| Merge, conflicts | `Merging feature/x into main` | `3 files conflicted` | Abort · Continue (disabled) |
| Merge, all resolved | same | `No conflicts left · Continue commits the merge` | Abort · Continue |
| Pull (merge) | `Merging origin/main into main` | as merge | as merge |
| Rebase or pull (rebase) | `Rebasing main onto origin/main` | `Commit 2 of 5 · 1 file conflicted` | Abort · Skip commit · Continue |
| Rebase stopped with nothing to commit | same | `Commit 2 of 5 is empty now · Skip it or Continue` | Abort · Skip commit · Continue |
| Cherry-pick | `Cherry-picking 1a2b3c4 “Fix the cache” onto main` | `1 file conflicted` | Abort · (Skip commit when a sequence) · Continue |
| Revert | `Reverting 1a2b3c4 “Fix the cache”` | as cherry-pick | as cherry-pick |
| Stash pop/apply | `Applying stash “try the cache”` | `2 files conflicted · the stash is kept` | Abort (when safe) · Done (Primary, enabled at 0 conflicts) |
| `git am` (started outside) | `Applying patches onto main` | `Patch 2 of 4 · 1 file conflicted` | Abort · Skip patch · Continue |
| Conflicted files with no operation | `Files in conflict` | `2 files conflicted` | none (resolve them in Changes) |
| Continue refused by git | banner stays | unchanged | error bar with git's message |
| Continue stops again (next rebase commit) | banner stays | detail updates in place | unchanged |
| Operation finished (Continue, Abort, or in a terminal) | banner glides out | | |
| Busy | the banner stays | | every action disabled |
| Opened mid-merge (startup, a new tab, a tab shown) | the banner from the first read | | as above |

**Which operations stop instead of being aborted.** Every one the user started
as itself: Merge, Pull (merge or rebase), Cherry-pick, Revert, Rebase onto, and
stash Pop or Apply. They are left in progress with the banner, and **no
setting brings the abort back**. A setting would make the same command behave
two ways, and the banner always offers Abort, one press away.

githago's own history rewrites (Reword, Drop, Move up, Move down) are a `git
rebase -i` with a todo list the app wrote. They **still abort** on a conflict
and say so (`actions::abort`, unchanged). The user asked to change one
commit. They didn't start a rebase, and leaving them in the middle of a list
they never wrote would be the wrong place to stop.

**While an operation is in progress**, what conflicts with it is disabled,
with its reason in its tooltip (`… · finish or abort the merge first`): Pull,
Push (during a rebase only, because HEAD is detached), New branch, Stash, Pop,
Undo, Redo, Merge, Commit (hidden), and the commit menu's rewrite and
cherry-pick/revert/rebase items. Fetch stays enabled.

**Undo.**
- A fast-forward or a merge that completes at once is one step, `Kind::Keep`,
  labelled `Undo merge of feature/x` (`run_recorded`).
- An operation that stops records nothing yet. When **Continue** finishes it,
  one step is recorded from where the branch was before the operation started
  (merge: HEAD at the stop; rebase: `rebase-merge/orig-head`; cherry-pick and
  revert: HEAD at the stop) to where it ends. It is labelled `Undo merge of
  feature/x`, `Undo rebase onto origin/main`, `Undo pull`, and so on.
- **Abort** records nothing and leaves the existing steps valid, because HEAD
  is back where they expect it.

### Changes pane with conflicts

| State | What shows |
|---|---|
| First conflict appears | CONFLICTED FILES glides in at the top, open; the composer glides out |
| Row resolved (Take, Mark resolved) | the row glides from CONFLICTED to STAGED; the banner's count updates |
| Last conflict resolved | the CONFLICTED group glides out; Continue enables |
| Many conflicted (200+) | `first_files` and `show_all`, as other groups |
| Binary conflicted | the menu offers Take main's / feature/x's version and Mark resolved; the diff shows `Binary file in conflict: take one side.` |
| Delete/modify conflict | the Take for the deleting side removes the file (`git rm`); its label says so: `Take main's version (deleted)` |
| Open in editor | `$VISUAL`, else `$EDITOR`, when it is a known GUI editor (`code`, `cursor`, `zed`, `subl`, `mate`, `bbedit`, `nova`), run as a command with its own words and the path as one argument (never through a shell), with `--wait`-style flags left off; else `open -t <path>`. A terminal editor (`vi`, `vim`, `nvim`, `nano`, `emacs`, `hx`, `micro`) goes to `open -t`, because it can't run without a terminal |
| Editor fails to start | error bar: `Couldn't open store.rs in an editor.` then the reason |

### The conflict diff

`DiffSource::Conflict(path)`. The app builds a patch from the work-tree file:

- Each region between `<<<<<<<` and `>>>>>>>` becomes one hunk. Its "old" lines
  are the ours part, its "new" lines the theirs part. A diff3 base part
  (`|||||||`) is left out. Three lines of the file around each region are
  context.
- Line numbers are the work-tree file's own, so `Lines 40–52` matches the
  editor. Marker lines are not drawn, and their numbers are skipped.
- Split shows main on the left and feature/x on the right. Unified shows main
  above and feature/x below. The origin Meta says which.
- Both sides are tinted `modified` (10 %), changed words at 25 %, and bars
  and numbers in `modified`. Red and green would say "deleted" and "added",
  which a conflict is not.
- Each hunk header: `Conflict 1 of 3 · lines 40–52`, with **Take main**,
  **Take feature/x** and **Take both** (main's lines, then feature/x's). A Take
  rewrites only that region in the file, keeps its line endings (CRLF stays
  CRLF), and runs only if the file on disk is still the one the diff was built
  from (else the error bar's "changed since" sentence and a reread).
- No regions left, still unmerged: the notice `No conflicts left in this file.
  Mark it resolved to stage it.`, with `Mark resolved` in the header.

## 6. Keyboard and accessibility

### Shortcuts

| Keys | Does | Where |
|---|---|---|
| ⌥↓ / ⌥↑ | next / previous hunk: scrolls it to the top and focuses it | diff pane, not while editing; uses nsh's `go_to_hunk` on the hunk's first change |
| S | stage the selected lines, else the focused hunk, else the hunk at the top of the view | unstaged / untracked diff |
| U | unstage, same order | staged diff |
| ⌘⌫ | Discard (its confirm), same order | unstaged / untracked diff |
| Escape | clears the line selection, then the focused hunk, then closes the diff (then the dialog order stays as today) | `step_back` |
| ⌘↩ | Continue (when enabled) while an operation is in progress; Commit otherwise | the existing `mod+enter`, which now picks |
| ⌥⌘P | Force push with lease… | menu bar, Repository |
| ⌃↩ on focused Push | opens the Push menu at its leading bottom corner | toolbar |
| ⌃↩ on a focused REMOTE row | opens its menu | sidebar (`with_menu`) |
| ⌃↩ on a focused conflicted row | opens its resolve menu | changes |

S, U and ⌘⌫ are heard only while the diff pane is shown, Settings and dialogs
are closed, and no text field is being edited (`commands`' `not_editing`).
They act once per press (no key repeat).

Repository menu gains: `Force Push with Lease…` ⌥⌘P after Push, and, while an
operation is in progress, a group `Continue Merge` (⌘↩, as above), `Skip
Commit` (rebase only) and `Abort Merge…`, with the operation's name in each
label. Add them to `commands.rs`' every-menu and no-clash tests. ⌥⌘P is free
today.

### Tab order

Unchanged structure, with additions in place: rail, toolbar, **banner (Abort,
Skip commit, Continue)**, error bar (Copy, Dismiss), sidebar filter, sidebar
rows, history or diff (Back, Unified, Split, header actions, then **each
visible hunk header's actions** in document order), right pane (**CONFLICTED
rows** before UNSTAGED).

Focus after actions:
- After a hunk action from its button, focus stays on the same button of the
  hunk now at that index (the next one), else on the diff's Back button.
- After Continue or Abort ends the operation (the banner goes), focus moves
  to the history's selected row, else to Refresh. It is never lost to nothing.
- After a conflicted row's last action moves it out of the group, focus goes
  to the next conflicted row, else the first UNSTAGED row, else the Changes
  header.
- After Add remote or Remove remote in Settings, focus goes to the new row's
  Remove, or the next row's Remove, else Add remote…

### Accessible names

- Hunk header group: `Hunk 2 of 5, lines 12 to 18, in fn load_snapshot`.
  Buttons: `Stage lines 12 to 18`, `Discard lines 12 to 18`, `Unstage lines 12
  to 18`, `Take main for conflict 1`, `Take feature/x for conflict 1`, `Take
  both for conflict 1`.
- Diff header: `Stage 3 added lines` / `Stage 2 deleted lines` (the visible
  text is `Stage 3 lines`), `Discard 3 lines`, `Open store.rs in editor`, `Take
  main's version of store.rs`, `Mark store.rs resolved`.
- Banner: `Merging feature/x into main, 3 files conflicted`. Buttons `Abort
  merge`, `Skip commit 1a2b3c4`, `Continue merge` (disabled: also says
  `resolve 3 files first` in its tooltip).
- Conflicted rows: `store.rs, conflicted` (the path plus the state, so colour
  and glyph aren't the only signal).
- Remote rows: `origin, https://github.com/x/open-webui.git`; `Remove origin`.
- Push: `Push`, with the menu reachable by ⌃↩. Its tooltip names the menu:
  `Push (⌘P) · right-click for Force push`.
- Nothing depends on colour or motion: conflicts are a glyph, a group, words
  in the banner and the accessible name. The focused hunk is a fill plus the
  group's selected state (`AccessibilityState.selected`).
- Known gap, recorded for nsh: line selection is pointer-only. Keyboard users
  stage, unstage and discard by hunk, which covers the same lines in coarser
  steps.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Banner arrives (an operation stops; a tab opens mid-merge) | `glide(motion::BASE)` before the read that shows it: the panes move down; banner content `fade()` | `BASE` 240 ms ease-in-out; `FAST` ease-out | instant |
| Banner leaves (Continue, Abort, finished in a terminal) | `glide(BASE)` when the user's action ended it; **none** when the watcher found it ended | `BASE` | instant |
| Banner detail changes (count, `Commit 3 of 5`) | none: a count that updates | none | none |
| Banner buttons hover / press | `button`: wash, scale `PRESS` 0.97 | `INSTANT` | no scale |
| Continue enables | `disabled_style` to rest, `transition_colors` | `INSTANT` | instant |
| Hunk header focus moves | `selection` fill washes in on the new header and out on the old (`transition_colors`) | `FAST` 180 ms ease-out | instant |
| ⌥↓ / ⌥↑ scroll to a hunk | nsh's `go_to_hunk` (its own scroll) | nsh's | nsh's |
| XS button hover / press | `input` wash, scale `PRESS` | `INSTANT` | no scale |
| Line selection | nsh's tint, as today | nsh's | nsh's |
| Header action label `Stage file` → `Stage 3 lines` | none: the words change in place | none | none |
| Hunk staged: the diff rereads | none inside the diff. Virtual text rows that move would cost the reader their place, and the hunk going away is the feedback | none | none |
| A file moves between CONFLICTED, UNSTAGED, STAGED by the user's action | `glide(motion::BASE)` before the operation's read (as `Side::act`) | `BASE` | jump |
| CONFLICTED group appears / leaves; composer hides / returns | `glide(BASE)` with the operation's read | `BASE` | jump |
| Last hunk staged: diff follows the file to its staged side | `DiffMotion` as `Stage file` today | as today | as today |
| Conflict diff opens | `DiffMotion` entrance, unchanged | as today | as today |
| Merge commit lands | `CommitLanding` (as a Commit's) | as today | as today |
| Fast-forward | none: the history rereads (HEAD moves), as a pull does | none | none |
| Push menu, branch menus, resolve menu | native menus | system | system |
| Merge / force push / abort / skip / take / remove alerts | platform alert | system | system |
| Add remote dialog | the prompt card's rise (`SLOW` from 0.97, 8 pt) and fast exit | as today | instant |
| Remote row added / removed (Settings) | added: `rise()`; removed: `glide(BASE)` | `FAST`; `BASE` | instant |
| Toolbar `· Pushing…` note | the existing `rise()` | as today | instant |
| Anything the watcher or a fetch changes (a terminal `git merge --continue`, a conflict resolved elsewhere) | **none**: data updated, the user did not act here | instant | instant |

Every `glide` already goes through `controls::glide`, which does nothing under
reduced motion. `fade()` and `rise()` are bound through `motion()`, which jumps
under reduced motion as elsewhere. The hunk header's colour transition is a
`transition_colors`. Under reduced motion the fill changes at once
(`duration(0)` when `reduce_motion()`).

## 8. Acceptance criteria

The display is locked, so the design reviewer verifies **from code**. The
on-screen list at the end is for later and never a blocker or a major finding.

### From code (reviewer)

- [ ] The diff's `render_separator` returns `ui::controls::hunk_header`, and
      its actions are `button(…, Variant::Ghost, Size::Xs, …)`: Stage and
      Discard (unstaged, untracked), Unstage (staged), Take main / Take
      feature/x / Take both (conflict), none for commit, stash and
      against-work-tree diffs.
- [ ] The hunk header's range is `Lines a–b` / `Line a` / `Conflict i of n ·
      lines a–b`, made by one tested function (unit tests: one line, a range,
      deletion-only, a conflict).
- [ ] The diff header's Primary reads `Stage file`/`Unstage file` with no
      selection and `Stage N lines`/`Unstage N lines` with one, where N counts
      only changed lines on the selected side. The accessible name says `added`
      or `deleted`.
- [ ] Escape clears the line selection before it closes the diff
      (`step_back`).
- [ ] Partial staging builds its patch inside the operation (under
      `git::index_writer`), rereads the file's diff there, and runs nothing
      when that differs from the diff shown. Discard makes the stash copy
      before it changes the work tree, in the same operation.
- [ ] Renamed, copied, binary, mode-only and submodule entries get no hunk
      actions, and say why in the stated words.
- [ ] Merge appears in LOCAL rows' menus, REMOTE rows' menus (new, through
      `with_menu`) and the commit menu, with the counted copy of "Dialog copy".
      It is `alert_dialog().action(..)` (plain). A merge commit with
      uncommitted changes is refused before git runs, and offers `Stash
      changes…`.
- [ ] A completed merge pushes one undo step labelled `Undo merge of X`. A
      stopped one pushes none until Continue finishes it.
- [ ] Force push is `alert_dialog().destructive(..)` naming the branch, its
      upstream and the counted commits. It runs `--force-with-lease
      --force-if-includes` with an explicit refspec, never a bare `--force`.
- [ ] Settings ▸ Repositories lists the shown repository's remotes with
      `remote_row`, Add remote… (`Variant::Default`, `Size::Md`) and Remove
      (Ghost Sm). Add remote's URL check refuses `-…`, whitespace and
      `transport::` forms, and runs `git remote add -- name url` with no
      shell.
- [ ] `actions::abort` is called only by Reword, Drop, Move up and Move down.
      `git::pull`, Cherry-pick, Revert and Rebase onto no longer abort.
- [ ] The banner is `ui::controls::banner` under the toolbar and above the
      error bar. It has exactly one `Variant::Primary` (Continue / Done), Abort
      is Ghost, and Skip commit is Default and only for rebase, sequence and
      `am`. Continue is disabled while the conflicted count is not 0.
- [ ] Continue rechecks for unmerged paths inside its operation and refuses
      (error bar) if any remain.
- [ ] The composer is hidden while an operation is in progress, and `⌘↩` runs
      Continue then.
- [ ] Conflicted files are a CONFLICTED FILES group first in Changes,
      `Icon::Conflict` in `destructive`, and no longer in UNSTAGED. Rows offer
      `[⋯]` (the resolve menu) and `[✓]` (Mark resolved).
- [ ] Opening an already mid-merge or mid-rebase repository shows the banner
      from the first read. Detection is file checks in `Snapshot::load` (no
      new git process when nothing is in progress), and the watcher's
      signature includes `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`,
      `rebase-merge/`, `rebase-apply/` and `sequencer/`.
- [ ] Open in editor never passes the path through a shell.
- [ ] `theme.json` is unchanged, and there are no raw colours in the diff. The
      conflict diff's tints come from `t::modified()`. New sizes are
      `size::XS`, `size::BANNER`, `size::DIFF_LINE`. Motion uses `motion::`
      tokens and `glide` only.
- [ ] Menu bar: `Force Push with Lease…` ⌥⌘P, and Continue / Skip / Abort
      while in progress, in `commands.rs`' tests, with no clash.
- [ ] `cargo build`, `cargo clean -p githago && cargo test` pass. `cargo
      clippy` stays at 26 warnings or fewer (19 at this brief). Every
      `specs/README.md` everystate line exits as listed. `scripts/startup.sh`
      and `examples/snapshot.rs` on open-webui stay at about 52 ms, and
      ahead/behind still comes from `git::tracks`.

### On screen later (not blockers)

- [ ] A modified file's unified diff: each hunk has a 20 pt `muted` band with
      `Lines 12–18`, the function in Mono, and `Discard` `Stage` in 12 pt at
      its end, centred in the band; light and dark.
- [ ] Split: the band spans both sides; the actions sit at the trailing edge.
- [ ] ⌥↓ moves the `selection` fill to the next hunk with a short wash; S
      stages it and the next hunk takes the fill.
- [ ] Pressing line 14, shift-pressing 16 (new side) tints three lines and the
      header reads `Stage 3 lines`; after Stage the tint is gone.
- [ ] Merge of a branch ahead only: the alert says `Fast-forward` and the
      count; after it, Undo's tooltip reads `Undo merge of feature/x`.
- [ ] A conflicting merge: the banner on the accent tint reads `Merging
      feature/x into main  3 files conflicted`, with Continue disabled;
      CONFLICTED FILES is first in Changes; the composer is gone.
- [ ] The conflict diff (split): main left, feature/x right, both in the amber
      tint, each conflict under `Conflict 1 of 3 · lines 40–52` with three
      Take buttons.
- [ ] Take feature/x on every conflict, Mark resolved: the row glides to
      STAGED, Continue enables, and pressing it removes the banner (the panes
      glide up) and lands the merge commit.
- [ ] A rebase conflict shows `Commit 2 of 5` and Skip commit between Abort
      and Continue.
- [ ] Right-click Push: the native menu with `Force push with lease…`; its
      alert is red and names `origin/main` and the counts.
- [ ] Settings ▸ Repositories: the Remotes list in the same rhythm as Open
      repositories; Add remote… shows the inline URL error for `ext::sh -c
      x`.
- [ ] Reduced motion on: the banner and groups jump, the hunk fill changes at
      once, and everything is still readable.
- [ ] VoiceOver reads the banner as it arrives, `Hunk 2 of 5, lines 12 to 18`,
      and `store.rs, conflicted`.

## 9. Non-visual notes for the implementer

### Patches (A4)

- The diff a patch is cut from is read with `git diff --no-color --no-ext-diff
  --no-textconv -U3` (`--cached` for staged), the same as the one shown. If the
  shown diff uses other flags, read a second, raw one for staging. nsh's
  `DiffHunk` is a *change* (a run of changed lines). githago's hunk is git's
  `@@` hunk. Map a change to the `@@` hunk whose lines contain it (both count
  from 0 in the per-file texts nsh builds from the patch). `gap` of a
  separator is the global index of its `@@` across files.
- A hunk: that `@@` block with its header recounted. Lines: keep the chosen
  `+`/`-` lines. Turn unchosen `-` lines into context (staging) or drop them
  (unstaging, which applies in reverse), drop unchosen `+` lines (staging) or
  turn them into context (unstaging), then recount the header. Keep `\ No
  newline` markers with their line.
- Stage: `git apply --cached --whitespace=nowarn` (patch on stdin, `-`).
  Unstage: the same with `--reverse`. Discard: `git apply --reverse` on the
  work tree after the stash copy. All through `Store::run` (the busy gate)
  and `git::index_writer`.
- Recheck: inside the operation, read the file's diff again and compare it
  byte for byte with the diff the patch was cut from. If they differ, run
  nothing and return the "changed since" message, so the reread shows the new
  diff.

### Operations (A8, A11)

- `Snapshot` gains `operation: Option<Operation { kind, onto, subject, step,
  steps, stash }>`, read in `Snapshot::load` by `stat`ing the marker files
  under `git rev-parse --git-dir` (already known). The small files (`MERGE_MSG`
  first line, `rebase-merge/head-name`, `onto`, `msgnum`, `end`) are read only
  when their marker exists. The conflicted count is the status' existing
  `Change::Conflicted` entries.
- The stash case has no marker file: record it in the store when githago's
  own Pop or Apply stops, and drop it when no conflicted file remains or the
  user presses Done. A stash conflict from a terminal shows `Files in
  conflict`.
- Operations that stop return `Ok(Stopped)` from their work, not an error, so
  the error bar doesn't open. The banner is the message. The read after the
  operation shows it.
- Continue: `git commit --no-edit` (merge), `git -c core.editor=true rebase
  --continue`, `cherry-pick --continue`, `revert --continue`, `am --continue`,
  each with `GIT_EDITOR=true`. Recheck `git diff --name-only --diff-filter=U`
  is empty first, in the same operation.

### Headless tests (`tests/`)

- `stage_one_hunk_of_two`: a file with two separated changes; stage hunk 0;
  `git diff --cached` holds only it, `git diff` only the other.
- `stage_selected_lines`: three added lines; select the middle one (new side);
  the index has exactly that line added.
- `unstage_a_hunk`: stage the whole file, unstage hunk 1; the index keeps hunk
  0 only.
- `discard_a_hunk_keeps_a_copy`: discard hunk 0; the work tree lost it, hunk 1
  remains, and the newest stash message is `githago discard: a.txt (lines …)`
  and holds both hunks.
- `stage_refuses_after_external_change`: open the diff, change the file with
  `std::fs`, stage: nothing staged, the error bar's sentence.
- Edge files: untracked (intent-to-add), deleted, no newline at end, CRLF; a
  renamed staged file offers no hunk actions.
- `merge_fast_forward_then_undo` and `merge_commit_then_undo`: HEAD moves (two
  parents for the merge commit); Undo restores the old HEAD.
- `force_with_lease_refuses_when_remote_moved`: a bare "remote", a second
  clone pushes; githago force-pushes without fetching: refused, the remote's
  tip unchanged, the error bar's sentence.
- `remote_add_and_remove`: valid add; `ext::sh -c touch x` refused by the
  check (and nothing created); remove clears its remote branches.
- `merge_conflict_take_theirs_then_continue`: conflict on `a.txt`, the banner
  state (`Merging … 1 file conflicted`), Take theirs, Continue: merge commit
  with two parents, banner gone, `a.txt` has theirs.
- `rebase_conflict_skip_and_abort`: a two-commit rebase conflicting on the
  first; Skip: the rebase goes on to the second; a second run, Abort: the
  branch is back at its old tip.
- `reopen_mid_merge_shows_banner`: start a conflicting `git merge` with
  `std::process::Command`, then open the repository in a fresh store: its
  first read has `operation = Merge` and the conflicted count.
- `pull_conflict_is_left_in_progress`: a pull (merge) that conflicts leaves
  `MERGE_HEAD` and the banner, and doesn't abort.

### everystate models

**`specs/InProgress.tla`**, the in-progress state machine against the busy
gate and the watcher. Variables: disk (`none | stopped | resolved`, conflicted
count), `busy`, loads in flight (generation, watcher flag), shown banner,
pending user action (`continue | abort | skip`), and whether the operation was
started by the user.
- Invariants:
  - `NoAutoAbort`: an operation the user started that stopped is never
    aborted without an Abort press.
  - `ContinueClean`: Continue's git command never runs while the disk has a
    conflicted path.
  - `OneAtATime`: Continue, Abort, Skip and any other operation never overlap.
  - `BannerTrue`: with no load in flight and nothing pending, the banner is
    shown exactly when the disk has an operation in progress (including one
    ended in a terminal, through the watcher).
  - `NoStaleBanner`: an older load never applies over a newer one's banner.
- Must-fail configs, each exiting 12 on its named invariant:
  - `InProgressAutoAbort.cfg` (the code before: abort on stop): `NoAutoAbort`.
  - `InProgressNoRecheck.cfg` (Continue trusts the shown count, a terminal
    `git checkout -m` re-conflicts meanwhile): `ContinueClean`.
  - `InProgressUngated.cfg` (Continue outside `run`): `OneAtATime`.
  - `InProgressNoMarker.cfg` (the watcher's signature misses `MERGE_HEAD`):
    `BannerTrue`.

**`specs/PartialStage.tla`**, partial staging against a concurrent external
index or work-tree change. Variables: the index and work-tree versions, the
diff shown (built at version *v*), the patch chosen, `busy`, and the index
lock.
- Invariants:
  - `OnlyChosen`: an apply changes the index by exactly the chosen lines of
    the diff at the version it applies to.
  - `NoLostExternal`: an external index change is never reverted by a partial
    stage or unstage.
  - `DiscardCopied`: no hunk discard changes the work tree before its stash
    copy exists.
- Must-fail configs:
  - `PartialStageNoRecheck.cfg` (applies the patch cut from the shown diff
    without rereading): `OnlyChosen`.
  - `PartialStageRecheckOutsideLock.cfg` (rereads before taking
    `index_writer`): `NoLostExternal`.
  - `PartialStageCopyAfter.cfg` (discards, then stashes): `DiscardCopied`.

README: a row for each model (code, promise, run results) and its everystate
lines with expected exits. Rerun `UndoRun` (a Continue records a step at the
gate's Finish), `Watcher` (the in-progress markers join the signature) and
`IndexLock`/`IndexMutex` (partial staging writes the index through
`index_writer`). Their configs keep their expected exits.

### `ui` changes made with this brief

- `src/ui/controls.rs`: `Size::Xs` (18 pt, 12 pt text, `radius-sm`, Ghost
  hover `input`); `hunk_header`; `banner`; `remote_row`. Existing call sites
  are unchanged: `Size`'s match arms are exhaustive inside `controls.rs` only.
  The new items carry `#[allow(dead_code)]` until the feature uses them.
  Remove the allows then.
- `src/ui/icons.rs`: `Icon::Conflict`, `Icon::More`, `Icon::External`.
- `src/ui/theme.rs`: `size::XS` (18), `size::BANNER` (44), `size::DIFF_LINE`
  (20).
- `theme.json`: unchanged.
