# Everyday git, part 1: a live window, stashes, branches

`docs/quality.md` A2, A12 and A7 (order of work, item 5). Three changes that
share the sidebar, the toolbar's middle group and the existing dialogs:

1. **A2, watching**: the shown repository rereads itself when its work tree,
   index or refs change outside githago.
2. **A12, stashes**: the sidebar's STASHES rows become real: select one to see
   its diff, then Pop, Apply or Drop it. The toolbar's Stash and Pop buttons
   work.
3. **A7, branches**: LOCAL rows show ahead/behind and have a menu: rename,
   delete (with a second confirm when commits would be lost), set or unset the
   upstream, and new branch. The toolbar's Branch button works.

The display is locked for this change. No screenshots were taken for the brief,
and the design review works from code. Section 8 lists what to check on screen
later. Those checks are never blockers.

## 1. Goal

**Watching.** The window always shows the repository as it is on disk. After
`git commit` in a terminal, a save in an editor or a checkout in another tool,
the history, changes and sidebar catch up within about half a second, with
nothing to press. The user does nothing new. Refresh (⌘R) stays for doubt.

**Stashes.** Put work aside and bring it back without the terminal. The user
presses Stash (or ⌥⌘S), may type a message, and the working copy is clean.
Later they select the stash in the sidebar, read its diff, and Pop it (bring it
back and drop it), Apply it (bring it back and keep it) or Drop it (throw it
away, after a confirm).

**Branches.** Manage local branches where they are listed. Each LOCAL row
shows how far it is from its upstream (`↑2 ↓5`). A right-click (or ⌃↩ on a
focused row) opens Checkout, New branch, Rename, Delete and Upstream. The
toolbar's Branch button (⇧⌘N) creates a branch at HEAD and switches to it.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | Watching takes away a wait and a button press, and it never puts a spinner on screen (section 5). No new pane or toolbar control: Stash, Pop and Branch were already in the toolbar, disabled. Stash and branch actions are one press or one dialog. Pop, Apply, Rename and Upstream ask for no confirm because git keeps them safe. Only Drop and force-delete stop the user. |
| 2. Celebrate typography | Ahead/behind and a stash's age are Meta text in tabular figures in a trailing lane: no badges, pills or counters in boxes. In the stash pane, the stash's message is the Title (18 pt light) and its branch and age are a Meta line under it, as a commit's details are. No new size or weight: Title, Heading, Body, Meta, Eyebrow, Mono only. |
| 3. Alive in motion | The stash pane cross-fades in like the commit details. Rows that arrive or leave because of the user's action (a stash pushed, popped, dropped; a branch created, renamed, deleted) glide in or out. Dialogs rise as the existing prompt does. Data the watcher brings plays nothing, because it is not the user's doing (section 7). Reduced motion makes all of it instant. |
| 4. Content, not chrome | The diff viewer shows a stash's changes as it shows a commit's. Actions live on the content: the row's menu, the stash pane's buttons. No "watching" indicator, no live dot, no banner: the content changing is the signal. |
| 5. Authentically digital | Flat fills only (`sidebar_accent` selection, `secondary` hover). The arrows are text characters, not drawn chevrons. Drop and force-delete are the platform's alert, red for real loss. No new colour. |

## 2. Layout

Nothing moves in the window's frame. The rail (184 pt), toolbar (52 pt),
sidebar (236 pt), history or diff (flex) and right pane (360 pt) keep their
sizes and hairlines.

### Sidebar rows (236 pt pane)

Every row keeps `sidebar_row`'s geometry: 28 pt tall, 6 pt outer inset and
6 pt inner padding (so the glyph sits on the pane's 12 pt spine), a 14 pt glyph,
an 8 pt gap, then the name, which flexes and truncates.

New: a **trailing Meta lane** (`sidebar_row_meta`, section 3) between the name
and the 6 pt current-branch dot slot, 8 pt from each.

```
| 12 |glyph 14| 8 |name …………………………………| 8 |↑2 ↓5| 8 |•6| 6 |
```

- The lane is end-aligned, in tabular figures, and never shrinks: the name
  truncates first. Its widest form is `↑999+ ↓999+` (about 70 pt at 12 pt),
  so the name always has at least 100 pt.
- The dot slot stays reserved on every row, current or not, so the lanes of
  all rows end on one spine, 18 pt from the pane's trailing edge (6 + 6 + 6).
- **LOCAL** lane: `↑a ↓b`, one thin space between the arrow and its number and
  one space between the two parts. A side that is 0 is left out (`↑2`, `↓5`,
  `↑2 ↓5`). Nothing shows when the branch is in step with its upstream or has
  none. Counts above 999 show as `999+`. If the upstream is gone (deleted on
  the remote), the lane says `gone`.
- **STASHES** lane: the stash's age, compact: `now` (under a minute), `5m`,
  `3h`, `2d`, `3w`, then the date as the history writes it (`2026-03-04`).
- REMOTE, TAGS and WORKTREES rows are unchanged.

A stash row's name is its message with git's own prefix removed: `On main: try
the cache` shows as `try the cache`. A stash with no typed message is labelled
`WIP on main: 1a2b3c4 Fix it` by git. The row shows `Fix it`, and the branch is
given in the stash pane. One line, truncated at the end.

### Stash pane (right pane, 360 pt, while a stash is selected)

It replaces the changes (or the commit details) as `details` does: the same
`border_l_1` hairline, the same `background` and the same 360 pt width. The
middle pane opens the stash's whole diff at the same time (section 3, Diff).

```
┌ pane_header 40 ─────────────────────────────────────────────┐
│ [×] Stash                                       stash@{0}   │  Heading; Mono, selectable
├─────────────────────────────────────────────────────────────┤  (no rule: as details)
│ p_4 (16)                                                    │
│ try the cache                                               │  Title 18/28 light, selectable, wraps
│ on main · 3 hours ago                                       │  Meta, mt_1 (4)
│                                                             │
│ [Pop] [Apply]                                     [Drop]    │  mt_4 (16), Md buttons, gap_2 (8)
├ pane_header 40 ─────────────────────────────────────────────┤
│ CHANGED FILES 4                          View all changes   │  Eyebrow + Meta count; Ghost Sm
│ file rows 28 …                                              │  file_row_bound, as in details
└─────────────────────────────────────────────────────────────┘
```

- Header: `icon_button(Icon::Close, "Back to work in progress")` and
  `Type::Heading` "Stash" with `ml_1`, then a flexing gap, then `Type::Mono`
  `stash@{0}` (selectable). This is `details`' header with the copy button
  left out, because a stash's index is not an identifier worth copying.
- Body (`p_4`): the message as Title, with every line shown (a stash message
  is short). Under it a Meta line with `mt_1`: `on <branch> · <age in words>`.
  The age in words is `3 hours ago`, `yesterday`, or the date when older than a
  week.
- Actions (`mt_4`, `flex_row`, `gap_2`): **Pop** `Variant::Primary` `Size::Md`
  (the one primary action of this pane), **Apply** `Variant::Default`
  `Size::Md`, a flexing gap, then **Drop** `glyph_button(Some(Icon::Trash),
  "Drop", Variant::Ghost, Size::Md)` at the trailing edge. The trailing edge
  keeps it away from Pop.
- CHANGED FILES: as in `details`, with `pane_header(false)`, Eyebrow and a
  Meta count, then `button("View all changes", Ghost, Sm)`, then `file_list`,
  `first_files` and `show_all` (200 rows, then "Show all"). A file row's press
  opens that file's stash diff. Untracked files the stash holds are listed
  with the Added glyph.
- One `scroll` holds the message, the actions and the files, as in `details`.

### Toolbar (unchanged geometry)

The middle cluster stays `[Undo Redo] · [Fetch Pull Push] · [Branch Stash Pop]
· [Terminal GitHub]`, each an MD 28 pt `tool_button`, `gap_1` (4 pt) inside a
group and `gap_4` (16 pt) between groups. Branch, Stash and Pop change from
`later(...)` (disabled, no handler) to live buttons. Their glyphs and positions
do not change.

### Dialogs

All in the existing places: the text dialog (`shell/prompt.rs`, 400 pt card,
`p_5`, rising from 0.97) and the platform alert (`alert_dialog`, as
`commit_menu::confirm` and `changes::confirm_discard` use). No new dialog
surface.

## 3. Components

| Where | Control | Notes |
|---|---|---|
| LOCAL rows | **`sidebar_row_meta`** (new, `src/ui/controls.rs`, added) | glyph `Icon::Branch`, lane = ahead/behind; press selects the branch's commit (unchanged); right-click or ⌃↩ opens the branch menu |
| STASHES rows | **`sidebar_row_meta`** | glyph `Icon::Archive`, lane = age; press selects the stash (stash pane plus its diff); right-click or ⌃↩ opens the stash menu; `selected` while it is the selected stash |
| Other sidebar rows | `sidebar_row` | unchanged (it now calls the same private body as the variant) |
| Branch and stash menus | `popup_menu_at` with `MenuItem` (native) | as the history's commit menu (`shell/commit_menu.rs`) |
| Toolbar Branch, Stash, Pop | `tool_button_bound` | labels that follow state (below), disabled while `busy`, before the first read, or when there is nothing to act on |
| Stash pane | `pane_header`, `icon_button`, `button`, `glyph_button`, `file_list`, `file_row_bound`, `first_files`, `show_all`, `Type` roles | everything already exists (`shell/details.rs`) |
| Stash, New branch, Rename | the text dialog (`Prompt`) | one field each; the branch fields use `check` with `RefName::Branch` (F7) |
| Drop, Delete, Delete anyway | `alert_dialog` | `Risk::Guarded` (plain button) or `Risk::Destructive` (red button), as `commit_menu`'s rule: red only for real loss |
| Diff of a stash | `shell/diff.rs` as it is | a new `DiffSource::Stash { id, path }`; header title `Stash stash@{0}` (the index at open time); no stage/discard actions in its header |

### `sidebar_row_meta(glyph, label, current, meta, selected, on_press)` (new)

`sidebar_row` with the trailing lane. `meta` returns `RowMeta { shown, spoken
}`; both empty means the lane is hidden (it keeps no width). `label` is a
plain `SharedString` (rows are keyed by name, so a renamed branch is a new
row).

| State | Look |
|---|---|
| Rest | no fill; glyph and lane `muted_foreground`; name `foreground`, Body; current branch medium with the `primary` dot |
| Hover | `secondary` fill, `motion::INSTANT`, ease (as `sidebar_row`); the lane keeps its colour |
| Pressed | `sidebar_accent` fill |
| Focused (keyboard) | `focus_ring` (2 pt `ring` outside, as `sidebar_row`) |
| Disabled | not used: the rows never disable (actions inside the menu do) |
| Selected | `sidebar_accent` fill, which does not double with hover; the lane stays `muted_foreground` |

Accessible name: the label, then `spoken` when it is not empty (`main, 2
ahead, 5 behind`; `try the cache, 3 hours ago`; `old-thing, upstream gone`).
The lane itself is hidden from screen readers so it is not read twice. Role:
button (from `nsh_base::button`); `selected` state exposed.

If `ButtonElement` does not take `on_context_menu`, wrap the row in a `view()`
that does; the row's frame must not change.

### Toolbar labels (accessible name and tooltip)

| Button | Enabled when | Label (tooltip adds the shortcut) |
|---|---|---|
| Branch | loaded, not busy | `New branch` (⇧⌘N) |
| Stash | loaded, not busy, `change_count() > 0` | `Stash 3 changes` / `Stash 1 change`; disabled: `Nothing to stash` (⌥⌘S) |
| Pop | loaded, not busy, at least one stash | `Pop “try the cache”` (the newest, `stash@{0}`); disabled: `No stashes` (⇧⌥⌘S) |

### Branch menu (right-click or ⌃↩ on a LOCAL row)

```
Checkout main                       (disabled on the current branch)
──────
New branch from main…
Rename main…
Delete main…                        (disabled on the current branch)
──────
Upstream                          ▸ origin/main          ✓ (the one set)
                                    origin/feature/x
                                    ──────
                                    Unset upstream       (disabled when none)
```

- Checkout goes through `commit_menu`'s `checkout` path (its confirm when there
  are changes), so the rules stay the same.
- Upstream submenu: the remote branches whose name after `remote/` equals the
  branch's name come first, then a separator, then the rest alphabetically.
  With no remotes, the submenu has one disabled item, `No remote branches`.
  Selecting one runs `git branch --set-upstream-to=<remote branch> -- <name>`
  at once, with no confirm, because it is reversible and harmless. Unset runs
  `--unset-upstream`.
- Everything runs through `Store::run` (the busy gate), so the refresh after
  it updates the row's lane.

### Stash menu (right-click or ⌃↩ on a STASHES row)

```
Pop
Apply
──────
Drop…
```

The menu and the stash pane run the same handlers.

### Dialog copy (Interface language: say what happens, name the thing)

**Stash** (text dialog, from the toolbar, the menu bar or ⌥⌘S)
- Title: `Stash 3 changes` (`1 change`).
- Note: `Staged, unstaged and new files go on the stash list, and the working
  copy goes back to main. Pop brings them back.` When HEAD is detached, it
  says `goes back to 1a2b3c4` instead.
- One field, placeholder `Message (optional)`, empty, single line; Return
  confirms. Confirm: `Stash`, enabled while the field is blank. *Needs a
  `PromptField` flag* (for example `optional: bool`) so `card`'s `blank()`
  does not disable the confirm. This change is in `store.rs` and
  `shell/prompt.rs`, not in `ui`.
- Runs `git stash push --include-untracked [-m <message>]`, with the message
  passed as one argument (F7).

**New branch** (toolbar Branch, ⇧⌘N, or the menu's "New branch from X…")
- Title: `New branch from main` (detached: `New branch at 1a2b3c4`).
- Note: `It is checked out, and your changes come along.` (from the toolbar,
  where it switches). From a row's menu the note is left out and the branch is
  created without switching, as the commit menu's "Create branch here…" does.
- Field: `Branch name`, with `check` = `RefName::Branch.check` (the inline error
  and the disabled confirm already exist). Confirm: `Create branch`.
- From the toolbar: `git switch -c -- <name>`, which never touches the work
  tree, so there is no confirm.

**Rename** (menu)
- Title: `Rename main`. Field: `Branch name`, initial = the current name.
  `check` = `RefName::Branch.check`. Confirm: `Rename`.
- Note: `Its upstream stays origin/main.` when one is set, else none.
- An unchanged name or one that already exists: git refuses, and its message
  shows in the error bar. Better, recommended: let `Prompt.check` capture the
  snapshot (an `Rc<dyn Fn>`), then say `A branch named feature/x already
  exists` inline and keep the confirm disabled for the unchanged name.
- Runs `git branch -m -- <old> <new>`. If the renamed branch is selected, the
  selection follows it (by commit id, which does not change).

**Delete** (menu). Two steps, and the second only when commits would be lost.
- First, before any dialog, count the commits that only this branch has. That
  is what `git branch -d` refuses on: commits not in HEAD, and not in its
  upstream when one is set.
- Count 0, one alert, `Risk::Guarded`:
  - Title `Delete branch feature/x?`
  - Description `Its commits are all on main, so nothing is lost.` (or `on
    origin/feature/x` when only the upstream holds them, or `on main and
    origin/feature/x` when it takes both). Add `The remote branch
    origin/feature/x stays.` when it has an upstream.
  - Button `Delete` (plain). Runs `git branch -D -- <name>`: the count already
    proves nothing becomes unreachable, and `-d` would refuse a branch merged
    into main whose last commits were never pushed to its upstream (git's
    `-d` checks only the upstream when one is set), a dead end.
- Count n > 0: the same first alert, but its description says `It has 3
  commits that are not on main.` and its button reads `Continue…`. Then a
  second alert, `Risk::Destructive`:
  - Title `Delete feature/x and its 3 unmerged commits?`
  - Description `These 3 commits are on no other branch. They are left
    unreachable, and git deletes them in time. Undo can't bring them back.`
  - Button `Delete anyway` (red). Runs `git branch -D -- <name>`. Cancel on
    either alert does nothing.
  - "3 commits" is the counted number, singular for 1.
- The current branch cannot be deleted (the menu item is disabled). A branch
  checked out in another worktree: git refuses, and the error bar shows its
  message after the plain sentence `Couldn't delete feature/x: it is checked
  out in another worktree.`

**Drop** (stash pane, menu, or ⌘⌫ on a focused stash row), one alert,
`Risk::Destructive`
- Title `Drop stash “try the cache”?`
- Description `Its 4 changed files leave the stash list. This can't be undone.`
- Button `Drop` (red). Runs `git stash drop --quiet stash@{n}`, where `n` is
  looked up at run time from the stash's commit id (below).

### Pop, Apply: outcomes

- **Pop or Apply with no conflict**: the changes are back in the work tree.
  Pop also drops the stash; its row glides out and the stash pane gives way to
  the changes. Apply keeps the stash selected.
- **Pop or Apply that conflicts**: git writes conflict markers, the conflicted
  files show in the changes with the Conflicted glyph, and **git keeps the
  stash, Pop included**. The error bar says so in plain words, then git's
  output: `Pop stopped on conflicts in 2 files, so the stash is kept. Resolve
  the files, then drop the stash.` (Apply: `Apply stopped on conflicts in 2
  files. Resolve them; the stash is kept.`) The pane switches to the changes so
  the conflicts are in view. The stash row stays.
- **Refused** (local changes to files the stash touches, `already exists, no
  checkout`): nothing changes. The error bar shows `Couldn't pop “try the
  cache”: your uncommitted changes to these files are in the way. Commit or
  stash them first.` and git's message.

### Stashes are selected by commit id

`stash@{n}` shifts when another stash is pushed or dropped, including by the
watcher's reread after a terminal `git stash`. The selected stash, an open
stash diff and a pending Drop hold the stash's commit id, never its index.
Before running, the index is looked up from the id (`git stash list
--format=%gd%x1f%H`). If the id is no longer on the list, the operation does
not run, and the error bar says `That stash is no longer on the stash list.`
The same idea as `SelectionById`.

### Undo

`src/undo.rs` undoes githago's operations by HEAD's position. **No stash or
branch operation here moves HEAD**, except "New branch" from the toolbar,
which switches. So:

- Stash, Pop, Apply, Drop, Rename, Delete, Set or Unset upstream: **no undo
  step**. They must not clear the existing steps either: HEAD is where the last
  step left it, so Undo of the previous commit still works.
- New branch from the toolbar (it switches): one undo step, `Kind::Checkout`,
  labelled `Undo new branch “feature/x”`. It switches back to the previous
  branch and leaves the new one. Redo switches to it again.
- What makes up for it: Pop keeps the stash when it conflicts (git's own
  rule, said in the error bar). Drop and force-delete each have a red confirm
  that says `can't be undone`. A merged delete loses nothing, and its confirm
  says so.

### Diff of a stash

`DiffSource::Stash { id, path: Option<String> }`. The whole stash is
`stash^1..stash` (index and work tree) plus its untracked part (`stash^3`,
when present). Whole: `git stash show -p --include-untracked <id>`. One file:
the same with `-- <path>`. The header reads `Stash stash@{0}` and the file
path when narrowed. Unified and Split work as for commits. No stage or
discard actions. Escape closes the diff, then the stash selection
(`step_back`).

## 4. Tokens

**No change to `theme.json`.** Existing tokens only:

| Token | Use |
|---|---|
| `muted-foreground` | row glyphs, the Meta lane, the stash pane's Meta line, Eyebrows |
| `foreground` | names, the stash Title |
| `secondary` | row hover; Default button fill; Ghost hover |
| `sidebar-accent` | selected row, pressed row |
| `primary`, `primary-foreground` | the current-branch dot; the Pop button |
| `input` | Default button hover |
| `ring` | focus rings |
| `border` | the stash pane's leading hairline (as `details`) |
| `destructive` (10 %) | the error bar for refused or conflicting Pop/Apply and failed branch operations |
| `added`, `modified`, `deleted` | file glyphs in the stash's file list |

Sizes: `size::LIST_ROW` (28), `size::PANE_HEADER` (40), `size::MD`, `size::SM`,
`size::GLYPH_SM`, `t::CHANGES_W` (360), `t::SIDEBAR_W` (236). The lane's 8 pt
gaps are `gap_2`. No new size.

Motion: `motion::INSTANT`, `FAST`, `BASE`, `SLOW`, `ENTER`, `SLIDE`, `RISE`,
`fade()`, `rise()`, `glide(ms)`. No new motion token.

## 5. States

### Watching (A2)

| State | What shows |
|---|---|
| Idle, nothing changes | nothing. No indicator that it watches; the window is simply current |
| An external change (a terminal commit, an editor save, a `git checkout` elsewhere) | about 300 ms after the last write of the burst, one reread. History, changes, sidebar and counts update in place. **The Refresh glyph does not turn for a watcher read** (below). The selection is kept by id; the history's scroll stays; no wave; no commit drop-in (CommitLanding plays only for the user's own Commit) |
| A burst (a checkout of 1000 files, `npm install`, a rebase in a terminal) | one reread after the burst is quiet for 300 ms. If the burst lasts long, a read at most every 2 s while it continues (a ceiling, so a long build still shows progress), and always one after it ends |
| `.git/index.lock` present (another git is writing) | no read while it exists; a read once it is gone. Lock churn alone never causes a read |
| githago's own operation running (`busy`) | the watcher's events are dropped. The operation's own refresh reads afterwards, which also picks up anything external that happened meanwhile. The baseline the watcher compares against is taken again from that read, so githago's own writes cause no second read |
| A load already in flight (Refresh, tab shown, an op's refresh) | a watcher change starts another read through `Store::refresh`, and the generation guard keeps the newest. It never applies over a newer one (FetchLoadsRace stays true) |
| Tab hidden (another tab shown) or never shown (lazy) | not watched, and nothing runs for it. When it is shown, `Store::shown` reads it as today, then watching starts from that read |
| Tab closed | watching stops before the store is dropped; no read starts for it, and none in flight applies (`mark_closed`) |
| Settings open over the repository | still watched (the tab is shown); the panes update hidden |
| The app is not frontmost | still watched: a commit in the terminal beside it shows up live. That is the point |
| Watcher read fails (the folder moved, the repository deleted) | the error bar, as for any failed read (`load_error`). The watcher keeps checking. The bar updates in place if the message changes, and goes when a read succeeds |

**Why the Refresh glyph stays still for the watcher.** An editor that saves
every few seconds would make it turn every few seconds, which is ambient motion
(principle 3 forbids it, and the guides say data that updates plays nothing).
The glyph keeps its meaning: it turns for a read the user or an operation
started. `Store.loading` stays true while *any* load is in flight (the
`StoreRefresh` promise). The toolbar binds to a new predicate, true while a
load not started by the watcher is in flight. When the user presses Refresh
during a watcher read, the glyph turns.

### Stashes (A12)

| State | What shows |
|---|---|
| Before the first read | STASHES skeletons (unchanged) |
| No stashes | `No stashes` empty row (unchanged); toolbar Pop disabled, `No stashes` |
| Some stashes | rows newest first, message and age; the section count in the header |
| Many (50+) | every row in the section, scrolled with the sidebar (stash lists are short; no virtualization); the section stays collapsed by default as today |
| Long message | the row truncates at the end (the lane never yields); the stash pane wraps it in full as a Title |
| No typed message | `Fix it` from git's `WIP on main: 1a2b3c4 Fix it`; the pane's Meta line gives the branch |
| Selected | `sidebar_accent` fill; stash pane on the right; its whole diff in the middle |
| Stash's files loading | the stash pane shows `details`' skeleton (title bar, three rows) |
| Stash's files failed | Meta in `destructive` with `Try again` (as `details`) |
| Stash with 1000+ files | the first 200 rows, then `Show all N files` (`show_all`) |
| No changes to stash | toolbar Stash disabled, `Nothing to stash`; ⌥⌘S does nothing (the menu item disabled) |
| Busy | toolbar Stash and Pop disabled; the pane's Pop, Apply and Drop disabled (`store.busy`) |
| Pop or Apply conflicted, refused, stash gone | section 3, "Pop, Apply: outcomes" and "Stashes are selected by commit id" |

### Branches (A7)

| State | What shows |
|---|---|
| In step, or no upstream | no lane text |
| Ahead / behind / both | `↑2`, `↓5`, `↑2 ↓5` |
| Upstream gone | `gone`; spoken `upstream gone`; the Upstream submenu has no check, and Unset is enabled |
| Very far apart | `↑999+ ↓999+`; spoken with the exact numbers |
| Long name | truncates; the lane keeps its width |
| Many branches (200+) | the section scrolls with the sidebar as today; ahead/behind comes from the one `for-each-ref` call that lists them, so no per-row git |
| Ahead/behind after a fetch | updated by the fetch's reread (FetchNoReload compares refs, so a changed remote branch rereads) |
| Current branch | medium name, `primary` dot, the lane before the dot; Delete and Checkout disabled in its menu |
| Detached HEAD | no row is current; the Branch dialog says `New branch at 1a2b3c4` |
| Name refused while typing | the dialog's inline error under the field, confirm disabled (existing F7 path) |
| Rename or delete refused by git | the error bar with a plain sentence first, then git's message |
| Busy | toolbar Branch disabled; the menu opens, but its items are disabled |

## 6. Keyboard and accessibility

### Shortcuts

| Keys | Does | Where it is declared |
|---|---|---|
| ⇧⌘N | New branch (toolbar's) | menu bar, Repository ▸ `New Branch…` |
| ⌥⌘S | Stash changes… | Repository ▸ `Stash Changes…` |
| ⇧⌥⌘S | Pop newest stash | Repository ▸ `Pop “try the cache”` / disabled `Pop Stash` |
| ⌃↩ on a focused LOCAL or STASHES row | opens its menu at the row's leading bottom corner | row (`on_key` checked against the focused row) |
| ⌘⌫ on a focused stash row | Drop… (the confirm) | row |
| ⌘⌫ on a focused branch row (not current) | Delete… (the first confirm) | row |
| Return / Space on a row | its press (select the branch's commit; select the stash) | unchanged |
| Escape | closes a dialog, then the stash diff, then the stash selection | `step_back`, unchanged order |

Repository menu becomes: Fetch, Pull, Push, separator, New Branch… (⇧⌘N),
separator, Stash Changes… (⌥⌘S), Pop … (⇧⌥⌘S). The items take their enabled
state from `MenuState` (add `changes: usize`, `newest_stash: Option<String>`),
so the menu and the toolbar agree. Extend `commands.rs`' test of every menu
and shortcut.

### Tab order

Unchanged structure: rail, toolbar (Undo, Redo, Fetch, Pull, Push, **Branch,
Stash, Pop** (now focusable, because enabled), Terminal, GitHub, Refresh,
Search), sidebar filter, sidebar rows, history, right pane. In the stash
pane: Close, then Pop, Apply, Drop, View all changes, then the file rows.

Focus after actions:
- After a dialog or alert closes, focus goes back to the control that opened
  it (the toolbar button, the row, the pane's Drop), as the prompt does today.
- After Drop or Pop removes the focused or selected stash row, focus moves to
  the next stash row, else the previous one, else the STASHES header. It is
  never lost to nothing.
- After Rename, focus moves to the renamed row (a new row, keyed by its new
  name).
- After Delete, focus moves to the next LOCAL row.

### Accessible names

- Rows: `main, 2 ahead, 5 behind`; `feature/x` (in step); `old, upstream
  gone`; `try the cache, 3 hours ago` (from `RowMeta.spoken`).
- Toolbar: section 3's labels, which follow state.
- Stash pane: header Close `Back to work in progress`; actions `Pop “try the
  cache”`, `Apply “try the cache”`, `Drop “try the cache”` (the visible text
  is the verb; the name adds the object); the files header `Changed files (4)`.
- Dialogs: `Prompt.title` as the dialog's label (existing); alerts are the
  platform's.
- Nothing depends on colour or motion: the lane is text, the current branch is
  weight plus a dot plus (spoken) the row's `selected`/current state, and
  conflicts are words in the error bar.
- VoiceOver's "show menu" (VO-⇧-M): if nsh routes `AXShowMenu` to
  `on_context_menu`, the row menus are reachable that way too; say in the
  implementation report whether it does.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Hover on a sidebar row | `transition_colors`, `secondary` wash (as `sidebar_row`) | `INSTANT` 120 ms, ease | instant |
| Press on a row | `sidebar_accent` fill (rows deepen, they do not scale) | `INSTANT` | instant |
| Hover / press on Branch, Stash, Pop | `icon_frame`: wash, scale `PRESS_ICON` 0.95 | `INSTANT` | no scale |
| Branch / Stash / Pop enable or disable (busy, changes appear) | opacity via `disabled_style` | `INSTANT` (`transition_colors`) | instant |
| Toolbar label change (`Stash 3 changes` to `Stash 4 changes`) | none: tooltip and accessible name only, nothing drawn | none | none |
| Stash pane buttons hover / press | `button`: wash, scale `PRESS` 0.97 | `INSTANT` | no scale |
| Stash selected: right pane changes to the stash pane | `motion().entering(motion::fade())`, as `details` | `fade()` (`FAST`, ease-out) | instant |
| Another stash selected while one is shown | body made again, entering `motion::rise()` (4 pt, as a commit's details) | `rise()` | instant |
| Stash's diff opens in the middle | `DiffMotion`, unchanged (the history fades out, the diff in) | as today | as today |
| Selection moves between rows | the fill fades from one row to the next (per-row `transition_colors`). The sidebar's rows are in collapsible sections of different lengths, so one sliding fill would cross headers; a fade at `INSTANT` is the lighter tool | `INSTANT` | instant |
| A stash row arrives (the user stashed) | `glide(motion::BASE)` before the refresh that adds it (`LayoutAnimation`): rows below move down, the new row fades in | `BASE` 240 ms, ease-in-out | jump |
| A stash row leaves (Pop, Drop by the user) | `glide(motion::BASE)` before the refresh that removes it | `BASE` | jump |
| A branch row arrives, leaves or renames (user's New, Delete, Rename) | `glide(motion::BASE)` before that refresh | `BASE` | jump |
| Rows or counts change because of the watcher or a fetch | **none**: the data updated, and the user did not act. No glide, no wave, no drop-in | instant | instant |
| Ahead/behind text changes | **none**: a count in a dense list, which updates often | instant | instant |
| Stash dialog, branch dialogs open / close | the prompt's card: rise `SLIDE` 8 pt from `ENTER` 0.97, `SLOW` 360 ms ease-out; leaves at `FAST` ease-in to 0.97; scrim fades | as today | instant (existing) |
| Alerts (Drop, Delete, Delete anyway) | the platform's own | system | system |
| Row menus open / close | the platform's native menu | system | system |
| Error bar arrives for a conflict or refusal | the existing: panes glide down (`glide(BASE)`), icon and text `fade()` | as today | instant |
| Stash pane gives way to the changes after Pop (or a conflict) | the changes' existing entrance (cross-fade); the stash row's exit glides as above | `fade()`; `BASE` | instant |
| Watcher read in flight | **none**: the Refresh glyph does not turn (section 5); a read the user or an op started turns it as today | none | none |
| Section chevron (STASHES, LOCAL) | existing rotate, `FAST` ease-in-out | as today | instant |

Every `glide` call is already guarded by reduced motion in `controls::glide`;
the stash pane's `fade`/`rise` follow `motion()`'s reduced-motion handling as
`details` does.

## 8. Acceptance criteria

The display is locked, so the design reviewer verifies **from code**. The
on-screen list at the end is for later and never a blocker or a major
finding.

### From code (reviewer)

- [ ] LOCAL and STASHES rows use `ui::controls::sidebar_row_meta`. No row is
      hand-built in `shell/sidebar.rs`; REMOTE, TAGS and WORKTREES still use
      `sidebar_row`.
- [ ] The lane's text is exactly `↑a`, `↓b`, `↑a ↓b`, empty, `gone` or
      `999+`, and the age strings are `now`, `Nm`, `Nh`, `Nd`, `Nw` or the
      ISO date. Both are worked out in one tested function each (unit tests
      for 0, 1, 999, 1000, missing upstream, gone).
- [ ] `RowMeta.spoken` is filled for every non-empty lane (`2 ahead, 5
      behind`, `upstream gone`, `3 hours ago`).
- [ ] The stash pane is built from `pane_header`, `icon_button`, `button` /
      `glyph_button`, `file_list`, `file_row_bound`, `first_files`, `show_all`
      and `Type` roles, with no literal colour, font size or radius. It has
      exactly one `Variant::Primary` (Pop) and Drop is `Variant::Ghost` with
      `Icon::Trash` at the trailing edge.
- [ ] Toolbar Branch, Stash and Pop are `tool_button_bound` with the labels
      and disabled rules of section 3. No `later(...)` remains for them.
- [ ] Stash, New branch and Rename use `store.ask(Prompt { .. })`. Branch
      fields pass `check` with `RefName::Branch`. The Stash prompt's field is
      optional (its confirm is enabled while blank).
- [ ] Drop and Delete anyway are `alert_dialog().destructive(..)`. The merged
      Delete is `.action(..)` (plain). The force path needs two separate alert
      answers before `git branch -D` runs, and the second names the counted
      commits.
- [ ] Copy matches section 3: titles name the thing (branch name, stash
      message); "can't be undone" appears on Drop and Delete anyway only.
- [ ] Stash operations resolve `stash@{n}` from the stored commit id at run
      time and refuse with the stated message when it is gone.
- [ ] No stash or branch operation except toolbar New branch pushes or
      clears an undo step. New branch from the toolbar pushes
      `Kind::Checkout` with the stated label.
- [ ] `glide(motion::BASE)` is called before the refresh of every
      user-started stash or branch operation that adds, removes or renames a
      row, and never on a watcher- or fetch-started refresh.
- [ ] The toolbar's busy glyph binds to "a non-watcher load in flight". A
      watcher-started load never turns it.
- [ ] Menu bar: Repository has New Branch… ⇧⌘N, Stash Changes… ⌥⌘S and Pop …
      ⇧⌥⌘S, and `commands.rs`' shortcut test lists them. No shortcut clashes
      with an existing one.
- [ ] `theme.json` is unchanged. There are no raw colours in the diff. New
      motion uses `motion::` tokens only.
- [ ] `cargo build`, `cargo clean -p githago && cargo test` pass. `cargo
      clippy` stays at 26 warnings or fewer. Every `specs/README.md`
      everystate line exits as listed.

### On screen later (not blockers)

- [ ] LOCAL: a branch ahead and behind shows `↑2 ↓5` in muted Meta, ending on
      the same spine as the other rows' lanes, the dot after it on the current
      branch only; light and dark.
- [ ] A long branch name truncates before the lane; the lane is never clipped.
- [ ] STASHES: message and age, the age column end-aligned across rows.
- [ ] Selecting a stash: the right pane cross-fades to the stash pane (Title
      message, Meta `on main · 3 hours ago`, Pop / Apply / Drop), and the middle
      shows the whole stash diff with a `Stash stash@{0}` header.
- [ ] Pop is the only accent-filled button in the window apart from Commit
      (which is not shown with a stash selected).
- [ ] Stash dialog: `Stash 3 changes`, the note, an empty `Message (optional)`
      field, `Stash` enabled.
- [ ] Delete of an unmerged branch shows two alerts, the second red and naming
      the count.
- [ ] Pop with a conflict: the error bar's sentence, the conflicted files in
      the changes, and the stash row still listed.
- [ ] A `git commit` in a terminal next to the window appears in the history
      within about half a second, with the Refresh glyph still.
- [ ] A stash pushed or dropped by the user glides; one pushed in a terminal
      just appears.
- [ ] Reduced motion on: no glide, no rise, no pane fade; every state still
      readable.
- [ ] VoiceOver reads `main, 2 ahead, 5 behind` and `Stash 3 changes`; ⌃↩ on a
      focused row opens its menu; ⌘⌫ on a stash row opens the Drop alert.

## 9. Non-visual notes for the implementer

### Watcher (A2)

- nsh has no file-system watcher for apps: its `notify` use is inside the
  CLI's dev loop only. So poll. Per shown tab, one timer, cheap:
  - every 500 ms: `stat` (mtime and size) of `.git/HEAD`, `.git/index`,
    `.git/packed-refs`, `.git/FETCH_HEAD`, `.git/refs` walked shallowly
    (`heads`, `remotes/*`, `tags`, `stash`) and `.git/logs/refs/stash`, using
    `git rev-parse --git-dir` for worktrees. These are metadata only, with no
    git process.
  - the work tree: edits do not touch `.git`, so every 2 s run `git status
    --porcelain=v2 -z --untracked-files=normal` (no `--ignored`) on a blocking
    thread and hash it. Run it only when no load or op is in flight, and skip
    it while `index.lock` exists.
  - a change to either signature arms a 300 ms debounce. Each further change
    re-arms it, with a 2 s ceiling. It fires one `Store::refresh` marked as
    the watcher's.
- Gates, in this order: tab not shown or closed, stop; `busy`, drop the
  event; `index.lock` present, wait. A load's apply re-takes the baseline
  signature from what it read, so githago's own writes and a fetch's reread
  cause no second read.
- Start in `Store::shown` (after its read starts) and on the tab becoming
  active. Stop on the tab hidden and in `mark_closed`. Nothing runs for a tab
  never shown (LazyTabs `HiddenQuiet`).
- `Loads` gains a per-load "watcher" flag. `loading` stays "any load in
  flight". Add a `shown_loading` (or similar) for the toolbar: "a non-watcher
  load in flight".

### Headless tests (`tests/`)

- External commit: open a temp repository, show it, then `git commit` with
  `std::process::Command` (not through the store). Wait (with a timeout, no
  Refresh press) until the commit's subject is in the history, then assert
  `label:Refreshing` never appeared for that read.
- Burst: write 500 files in a loop with no sleeps. Count `Loads::start`
  calls marked as the watcher's (a `#[cfg(test)]` or debug counter) and
  assert exactly 1 after things settle, and that the changes list holds 500
  files.
- Stash: changes, then Stash with a message, then the stash row exists and
  the changes are empty. Pop with a conflict (stash a change to `a.txt`,
  commit another change to `a.txt`, pop): `a.txt` is Conflicted, the stash is
  still listed, and the error bar holds "stash is kept". Drop: the confirm is
  answered `ok` through the test's alert hook, and the stash leaves the list.
  A Drop cancelled leaves it.
- Branch: rename (the row under its new name, the upstream kept); delete
  merged (one alert); delete unmerged (two alerts, the second naming the
  count; cancelling the second leaves the branch); set and unset the upstream
  (`git rev-parse @{u}`); ahead/behind (two commits ahead, three behind a
  local "remote" gives `↑2 ↓3` and the spoken label). The validator refuses
  `-d x` inline.

### everystate model (`specs/Watcher.tla`)

Variables: tabs, each `hidden | shown | closed`; `busy`; loads in flight with
generation and a watcher flag; disk version; shown version; the watcher's
baseline; pending debounce.

- Invariants:
  - `NeverHidden`: no watcher load starts for a tab not shown.
  - `NeverClosed`: none starts or applies for a closed tab.
  - `NoStaleOverOp`: a watcher load never applies over a newer load,
    including an op's own refresh.
  - `QuietDuringOp`: no watcher load starts while `busy`.
  - `Fresh`: with no load in flight and no pending debounce, a shown tab
    shows disk.
  - `OneForBurst`: one burst with no read in between starts at most one
    watcher load.
- Must-fail configs, each exiting 12 on its named invariant:
  - `WatcherHidden.cfg` (watches every tab): `NeverHidden`.
  - `WatcherNoBusyGate.cfg` (fires during an op): `QuietDuringOp`.
  - `WatcherNoGeneration.cfg` (applies without the generation check):
    `NoStaleOverOp`.
  - `WatcherNoCloseStop.cfg` (keeps polling after close): `NeverClosed`.
  - `WatcherNoDebounce.cfg` (one read per write): `OneForBurst`.
- Rerun `LazyTabs`, `FetchNoReload`, `FetchLoadsRace` and `StoreRefresh` with
  the watcher's `refresh` as one more starter; their configs keep their
  expected exits.
- README: a row for `Watcher` (code, promise, run results) and its everystate
  lines with expected exits. In `FetchNoReload`'s row, drop "(no watcher:
  A2)". In `BusyGlyph`'s row, the predicate is now "a non-watcher load in
  flight".

### `ui` change made with this brief

`src/ui/controls.rs`: `RowMeta` and `sidebar_row_meta`. `sidebar_row` now
calls a shared private `row_of_sidebar` and is unchanged for its callers.
`#[allow(dead_code)]` on the new function until the sidebar uses it; remove
the allow then.
