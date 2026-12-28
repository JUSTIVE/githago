# Tag menu: a tag's own context menu

A tag gets its own menu, the way a branch already has one. It opens from the
tag's chip in the history's refs column and from its row in the sidebar's
TAGS list. This brief also closes the open item where a chip inside a ref
stack opened the commit's menu: every branch or tag chip, alone or stacked,
now opens its own ref's menu.

Builds on `docs/design/everyday-git-1.md` (A7, the branch menu),
`docs/design/branch-solo.md` (Solo), `docs/design/history-rows.md` §3.1 (the
ref stack) and `docs/design/everyday-git-2.md` (remote work in the dock).

Code it touches:

- `src/shell/tag_menu.rs` (new): the menu, its facts, the delete alert.
- `src/shell/history.rs` `chips_view`: a single chip uses
  `controls::ref_chip_menu`, a stack uses `controls::ref_stack_with_menu`.
- `src/shell/sidebar.rs` `ref_rows`: TAGS rows get `with_menu` (⌃↩, ⌘⌫).
- `src/git.rs`: `TagOp` (delete, push, delete on a remote), `tag_facts`,
  `remote_tags`; `Solo` learns tags.
- `src/actions.rs`: `CommitAction::CheckoutTag`.
- `src/undo.rs`, `src/store.rs`: an undo step that restores a deleted tag.
- `src/ui/controls.rs`: **already changed by this brief** (section 3.1).

## 1. Goal

Do with a tag what you can already do with a branch, from the tag itself.
Today the only way to act on `v1.2.0` is to find its commit and use the
commit's menu, which does not know about the tag. With this change the user
right-clicks the `v1.2.0` chip in the history, or presses ⌃↩ on its TAGS row,
and can:

- check it out (detached HEAD),
- solo its history ("what went into this release"),
- start a branch from it,
- compare it with the working tree,
- push it to a remote, or see that the remote already has it,
- delete it here, or here and on the remote. Undo brings back a tag deleted
  here.
- copy its name, or the message of an annotated tag.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | The feature adds no button, pane or badge. It is a native menu on things already on screen. The menu opens as soon as one local `git for-each-ref` (a few ms) answers, as the commit menu does. It never waits on the network: whether a remote has the tag comes from a cache that warms in the background (§5.3). Remote work runs in the dock like Push and does not block the window. |
| 2. Celebrate typography | The menu speaks in words that name the tag: "Checkout v1.2.0", "Push v1.2.0 to origin", "Delete v1.2.0…". It uses no icons. An annotated tag's subject heads the menu as a quiet, disabled line in quotes, so the menu reads like a title over its verbs. Alerts are a sentence for the title and a sentence for what happens. |
| 3. Alive in motion | The chip whose menu is open deepens to HEAD's tint and eases back when the menu closes (INSTANT, 120 ms). A stack's popover stays up while one of its chips has its menu open. A deleted tag's row glides out of TAGS, and Undo glides it back. Push shows the dock's existing spinner. Reduced motion makes every change instant (§7). |
| 4. Content, not chrome | The tag in the history is the control: the chip the user reads is the one they right-click. The menu is the system's menu, not githago's own frame. Status shows as a tick on the menu item (pushed) instead of a new indicator in the rows. |
| 5. Authentically digital | Flat fills only: the held chip uses `lane_tint(lane, true)` (the HEAD strength that already exists). No new colour, no shadow, no ring. **`theme.json` is unchanged.** |

## 2. Layout

Nothing moves in the window's frame. The feature lives in four places that
already exist:

| Where | What the user right-clicks (or ⌃↩) | Where the menu opens |
|---|---|---|
| History, refs column, one ref on the row | The tag chip (20 pt high, 6 pt padding, 12 pt glyph, name up to 160 pt) | At the pointer |
| History, refs column, ref stack (2+ refs) | The top card, or any chip in the stack's popover (the floating column, 6 pt padding, 4 pt between chips) | At the pointer |
| Sidebar ▸ Branches tab ▸ TAGS, a row | The row (full sidebar width, the row height every sidebar list uses) | At the pointer, or for ⌃↩ at the row's leading bottom corner (as `with_menu` does for LOCAL and REMOTE) |
| Delete alert | - | A native alert, centred on the window |

- A right-click on a chip opens **only** the chip's menu. The commit's menu
  opens from anywhere else on the row (the graph, the description, the author,
  the empty part of the refs column), as before.
- This applies to **Local, Remote and Tag** chips, alone or stacked. Stash and
  worktree chips keep the row's menu (the stash's actions, the worktree's).
  Before this brief, a stack's chips had no menu of their own and the stack
  opened the commit's menu. That part of `branch-solo.md` §3 ("A ref stack
  keeps the commit's menu") is replaced here. The commit's menu keeps its
  `Solo branch` submenu.
- A right-click on a chip does **not** select its row. Branch chips already
  behave this way. The deepened chip shows which ref the menu belongs to.
- New branch from a tag uses the existing prompt (`Store::ask`), unchanged in
  size and place.

## 3. Components

### 3.1 Controls (`src/ui/controls.rs`, done in this brief)

`cargo build` passes. Existing call sites are unchanged: `ref_chip`,
`ref_chip_interactive` and `ref_stack` keep their signatures and behaviour.
The two new functions give dead-code warnings until the implementer calls
them.

- **`ChipMenu { kind, name, at, done }`**: a chip's menu is being asked for.
  `at` is in window coordinates. `done: Rc<dyn Fn()>` must be called once
  the native menu has closed. It is safe to call after the chip is gone
  (its row scrolled away).
- **`ref_chip_menu(kind, name, lane, head, remote_too, on_double_click, on_menu)`**:
  `ref_chip_interactive` plus the chip's own menu. A right-click calls
  `on_menu(ChipMenu)` and does not reach the row. The chip stays *held*
  until `done`.
- **`ref_stack_with_menu(labels, lane, open, rest, room, area, on_checkout, menu_for, on_menu)`**:
  `ref_stack` whose top card and popover chips open their own ref's menu,
  for the kinds `menu_for` accepts (pass Local, Remote and Tag). A held
  popover chip keeps the popover shown until `done`.
- `chip_body` gained a `held` predicate. Every older call passes `|| false`,
  so they look exactly as before.

States of a ref chip with a menu (same for alone, top card and popover chip):

| State | Look |
|---|---|
| Rest | `lane_tint(lane, head)` fill (light 0.24 / dark 0.30 of the lane hue), 12 pt glyph in the lane hue, name 12 pt medium `foreground` |
| Hover | Unchanged (the row's hover wash shows under it); pointer cursor |
| Pressed | Unchanged (a single press does nothing; a double-press checks out a branch, as before) |
| Held (its menu open) | Fill at `lane_tint(lane, true)`, the HEAD strength (0.48 / 0.48), eased in over INSTANT. A HEAD chip is already at that strength, so it does not change. |
| Focused | Chips are not keyboard stops. The keyboard route is the TAGS row (§6). |
| Disabled | Not applicable. The menu opens while busy, with its items disabled. |
| Selected (row) | Unchanged: a selected row keeps its chips' lane tint |

### 3.2 Sidebar TAGS row

The existing `sidebar_row_bound` with `Icon::Tag`, now wrapped in `with_menu`
with an `open` and a `remove`, as LOCAL does. The row's look is unchanged
(rest, hover `sidebar-hover`, pressed, focused ring, selected
`sidebar-accent`). A press still selects the tag's commit and scrolls the
history to it.

> Note for the implementer: `Ref.target` of an **annotated** tag is the tag
> object, not the commit (`%(objectname)` in `REFS_FORMAT`). The menu's facts
> peel it (`%(*objectname)`). Every command below names the tag by its full
> ref `refs/tags/<name>` (git peels it), never by `target`. Check that the
> row press's `select_and_reveal(target)` finds annotated tags. If it does
> not, peel there too.

### 3.3 The menu (native, `popup_menu_at`)

Wording follows `branch_menu.rs` ("Checkout X", "New branch from X…",
"Delete X…") and `commit_menu.rs` ("Copy commit sha", "Compare commit against
working directory"). `…` marks items that ask something first. For tag
`v1.2.0`, annotated, with one remote `origin`:

```
“Release 1.2.0”                               disabled: the annotated tag's subject
──────────
Checkout v1.2.0
Solo v1.2.0                                   ticked while soloed
──────────
New branch from v1.2.0…
Compare v1.2.0 against working directory
──────────
Push v1.2.0 to origin                         ✓ and disabled when origin has it
Delete v1.2.0…
──────────
Copy tag name
Copy tag message                              annotated tags only
```

Item by item:

| Item | Enabled when | Does |
|---|---|---|
| `“<subject>”` | Never (information) | Only for an annotated tag: its message's first line in curly quotes, cut to 60 characters with `…`. It is followed by a separator. A lightweight tag has neither. |
| `Checkout <name>` | Not busy, the tag is on a commit, and HEAD is not already detached at that commit | `commit_menu::checkout(store, commit, name, CommitAction::CheckoutTag(name))`. A clean tree checks out at once. With changes, the existing guarded confirm shows ("Check out v1.2.0 with uncommitted changes?" / "Your 3 changed files come along to v1.2.0. If v1.2.0 changes any of them too, git refuses the checkout and nothing changes." / Check out). Undo: "Undo checkout of v1.2.0". |
| `Solo <name>` | Loaded, the tag is on a commit | `Store::solo(Solo::tag(name))`. The history lists what `git log refs/tags/<name>` walks. It is ticked while soloed, and choosing it again leaves solo. The band's chip reads `Solo: v1.2.0` with the 12 pt **tag** glyph. Everything else follows `branch-solo.md` (the work in progress row is hidden, as it is for any branch other than HEAD's). |
| `New branch from <name>…` | Not busy, the tag is on a commit | The branch menu's prompt: title "New branch from v1.2.0", field "Branch name", button "Create branch", the same name check. `BranchOp::Create { from: "refs/tags/v1.2.0", switch: false }`. The branch is created but not checked out, as from a branch's menu. |
| `Compare <name> against working directory` | The tag is on a commit | `store.open_diff(DiffSource::AgainstWorkTree(commit))` |
| `Push <name> to <remote>` | Not busy, and the remote is not known to have it | `git push <remote> refs/tags/<name>`, in the dock (§5.3). With 2+ remotes it becomes a `Push <name> to` submenu with one item per remote: the push remote first (HEAD's upstream's remote, else `origin`), then the rest alphabetically. Each item is in one of three states: **unknown or absent** (plain, enabled), **has it** (✓, disabled), or **has a different one** (disabled, reads `<remote> has a different <name>`). With no remote the item is `Push <name>`, disabled. |
| `Delete <name>…` | Not busy | The delete alert (§3.4) |
| `Copy tag name` | Always | `set_clipboard_text(name)`. Nothing else happens, as with Copy commit sha. |
| `Copy tag message` | Annotated tags only (absent otherwise) | The whole message (`%(contents)`), without the signature block |

While busy the menu still opens and every item is disabled except the two
Copy items. A tag on a tree or blob (rare, like git.git's
`junio-gpg-pub`) never has a chip. Its TAGS row's menu disables Checkout,
Solo, New branch and Compare.

### 3.4 The delete alert (native `alert_dialog`)

Delete removes the ref only if it still points at the object read when the
menu opened (compare-and-delete: `git update-ref -d refs/tags/<name> <oid>`),
as branch delete does (`git::Confirmed`). Deleting a tag never loses
commits, and Undo restores the local tag. So the local button is plain
(`.action`), not red.

- **No remote may have it** (the cache knows every remote lacks it, or there
  is no remote):
  - Title: `Delete tag v1.2.0?`
  - Description: `It points at a1b2c3d “Fix the login race”. Undo brings it back.`
  - Buttons: `Cancel` · `Delete`
- **The push remote has it, or the cache does not know yet**:
  - Title: `Delete tag v1.2.0?`
  - Description, when known: `It points at a1b2c3d “Fix the login race”. origin has it too: deleting it there affects everyone who fetches from origin, and Undo can't bring it back there.`
  - Description, when unknown: `It points at a1b2c3d “Fix the login race”. If origin has it too, it can be deleted there as well; Undo brings back only the tag here.`
  - Buttons: `Cancel` · `Delete here` · `Delete here and on origin` (destructive)
- Only the push remote is offered. Other remotes (a fork's `upstream`) are
  left alone, and the terminal handles them.
- "Here and on origin" runs the remote delete **first**
  (`git push <remote> --delete refs/tags/<name>`), then the local delete.
  If the remote refuses (authentication, protection), nothing local
  changes and the error bar says why. If the remote turns out not to have
  the tag ("remote ref does not exist"), that counts as success. The local
  delete still runs, and the cache is updated.

## 4. Tokens

- Used: `lane-0…7` through `t::lane_tint` (rest `LANE_TINT`, held
  `LANE_TINT_HEAD`), `foreground`, `muted-foreground`, `popover`, `border`
  (the existing stack popover), `sidebar-hover`, `sidebar-accent`, `ring`,
  `destructive` (the system's red button, by the alert's role).
- **No new token. `theme.json` is unchanged.** No raw colour is added
  anywhere.
- Motion: `motion::INSTANT` (120 ms, the held tint), `motion::FAST` (the
  stack popover's existing entrance), `motion::BASE` (row glides).

## 5. States

### 5.1 Content

| State | What shows |
|---|---|
| Empty | No tags: TAGS shows "No tags" as now, and there is no menu to open |
| Loading | The menu needs one local read (`for-each-ref refs/tags/<name>` with `%(objecttype)`, `%(*objectname)`, `%(contents:subject)`, `%(contents)`, plus `git remote`). It runs `blocking` and the menu opens when the read answers (a few ms, as the commit menu does). Nothing shows in the meantime, and nothing needs to. |
| Error (read) | If the tag vanished since the list was read, the menu does not open and the next refresh removes the row. |
| Error (action) | The existing error bar under the toolbar, starting with a plain sentence and then git's message: `Couldn't push v1.2.0 to origin.`, `Couldn't delete v1.2.0 on origin. Nothing was deleted here.`, `v1.2.0 moved since the menu opened. Nothing was deleted.` For a push rejected because the remote has another `v1.2.0`: `origin already has a different v1.2.0. Nothing was pushed.` |
| Long text | Tag names are never cut in menu items (the system widens the menu, as for branches). The annotated subject is cut at 60 characters. The chip keeps its 160 pt name cap with `…` and the tooltip shows the whole name. TAGS rows truncate as now. |
| Many items | crepe has 1,852 tags: TAGS stays virtualized. The remote cache holds names and object ids, read with one `ls-remote` per remote, and a set lookup answers each menu. With many remotes, Push becomes a submenu. |
| Keyboard focus | A TAGS row with keyboard focus shows the existing inset ring. ⌃↩ opens the menu, and when it closes the focus is back on the row. After Delete, the focus moves to the row now in its place (the next one, else the last one, else the TAGS header), as LOCAL does after a branch delete (`RowFocus::TagAt`). |

### 5.2 Busy and operations

While busy (`store.busy`), every item except Copy is disabled, as in the
branch menu. While an operation is in progress (a merge or rebase), Checkout
waits for it to end (disabled), as in the commit menu.

### 5.3 Remote work and the "has it" cache

- Push and the remote delete set `store.remote().running = Some(Remote::Push)`
  as `force_push` does. The dock's Push shows its spinner and "Pushing"
  tooltip, and the history stays usable. They run through `Store::run`, so
  a failure reaches the error bar and the refresh follows.
- **Which tags a remote has** (`Store::remote_tags: remote → Load<map name →
  oid>`) is read with `git ls-remote --tags --refs <remote>`. It is never
  read while the user waits:
  - The first tag menu opened in a repository tab starts the read in the
    background. That menu opens without it, so its Push items are in the
    unknown state.
  - After that, every fetch (the user's, Pull, or the background fetch)
    reads it again once the fetch succeeds.
  - githago's own tag push and remote delete update it directly.
  - A failed read leaves the state unknown, with no error bar. Unknown
    means plain, enabled items, and git decides.

### 5.4 Undo

- **Delete here** records an undo step: `Undo delete of tag v1.2.0`. It
  restores `refs/tags/v1.2.0` to the saved object id with
  `git update-ref refs/tags/v1.2.0 <oid> ""` (create only). An annotated
  tag's object stays in the object store until git prunes it, so its
  message, tagger and signature come back unchanged.
- Undo is refused, and the step is forgotten, when a tag of that name
  exists again (`v1.2.0 exists again; nothing was restored.`) or when the
  object is gone (`git has cleaned up v1.2.0's object; it can't be
  restored.`).
- Redo deletes it again, but only if it still points at the saved object.
- Undo never touches a remote.
- `undo.rs` holds HEAD steps only today. This step is a new step kind beside
  `Step`, and it must not move HEAD. Its label shows in the dock's Undo
  tooltip and in the Edit menu.
- Push has no undo, the same as branch push. Checkout's undo is the existing
  `Kind::Checkout` undo.

## 6. Keyboard and accessibility

- **⌃↩ on a TAGS row** opens its menu at the row's leading bottom corner.
  This is githago's fixed "Open a Row's Menu" key (`docs/design/shortcuts.md`).
- **⌘⌫ on a TAGS row** opens the delete alert (§3.4). This is the fixed
  "Remove a Sidebar Row" key.
- **Return / press** on a TAGS row selects the tag's commit and reveals it,
  as now. The menu adds no new global shortcut.
- **Tab order** is unchanged. A TAGS row is one stop, and Tab and Shift+Tab
  walk the rows as the virtual list does now (`Walk`). History chips are not
  stops: the history's rows are not focusable buttons, and the sidebar row is
  the keyboard route to every tag. The filter at the top of the Branches
  tab finds a tag by name.
- **Alerts**: Return activates the default button (`Delete`, or
  `Delete here` when the remote option is shown, so the safe choice is the
  default), Escape cancels. The destructive `Delete here and on origin` is
  never the default.
- **Accessible names**:
  - A TAGS row reads `v1.2.0, tag` (role Button). VoiceOver's VO-Shift-M
    opens the same menu, because it is the row's context menu.
  - Menu items are native and VoiceOver reads their titles as written. The
    annotated subject reads as a dimmed item.
  - A history row's accessible label is unchanged. Its chips stay hidden
    from VoiceOver as now (`accessibility_elements_hidden` on the stack).
  - The solo chip for a tag reads `Solo tag: v1.2.0`, and its ✕ reads
    `Leave solo v1.2.0`.

## 7. Motion inventory

`reduce_motion()` makes every row below instant. Colour changes snap and
glides jump.

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Menu opens or closes | None of ours: the native menu (the system animates it) | System | System |
| Chip held (its menu open) and released | Colour transition on the chip's fill (`transition_colors`) | INSTANT 120 ms, ease-out, both ways | Instant |
| Stack popover kept up while a chip in it has its menu open | None (it stays). Its entrance is the existing FAST fade with a 3 pt rise. | - | Existing: no entrance motion |
| Alert opens or closes | Native | System | System |
| New branch prompt | The existing prompt's motion | Existing | Existing |
| Checkout | The existing checkout read (HEAD's lane and chip move with the read's glide) | BASE 240 ms | Instant |
| Solo / leave solo | The existing solo band fade and history glide (`branch-solo.md` §4) | FAST / BASE | Instant |
| Tag deleted: its TAGS row leaves, rows below close up | Glide on the read (`marks.glide_next`, as branch delete) | BASE 240 ms, ease-out | Instant |
| Tag deleted: its chip leaves the history row | None of its own. It goes with the read, and the refs column's refit glides with the list. A chip fading out next to rows that do not move would be noise. | - | - |
| Undo restores it: the row comes back | Glide on the read | BASE 240 ms | Instant |
| Push or remote delete running | The dock Push glyph's existing spin | SPIN_HALF_TURN 450 ms per half turn | Still glyph (existing) |
| Push done: ✓ on the item next time | None. The menu is rebuilt on every open. | - | - |
| Copy | None. The clipboard is the result, and no toast is shown (as Copy commit sha). | - | - |
| Focus after delete | None. The ring appears on the next row. | - | - |

## 8. Acceptance criteria

The menus and alerts are native, so screenshots cannot show them. The
reviewer checks those items in the headless test's logs or a manual run.
The rest can be checked on screenshots. Add a scene `history-tag-held`
(`src/shell/scene.rs`, `GITHAGO_SCENE`) that reveals the newest tagged
commit in the history and holds its chip as if its menu were open (no native
menu), and look at it in light and dark.

**On screenshots (`history`, `history-fanned`, `history-tag-held`; light and dark)**

- [ ] History rows, chips and TAGS rows look exactly as in 0.1.45 at rest
      (compare `history` light and dark before and after).
- [ ] In `history-tag-held` the held tag chip's fill is visibly deeper (the
      HEAD strength) than the other chips on its lane. There is no ring,
      border or shadow, and the glyph and text colours are unchanged.
- [ ] The row under the held chip is **not** selected (no selection wash).
- [ ] `theme.json` has no diff, and no raw colour appears in the change.

**Behaviour (headless tests and manual run)**

- [ ] Right-clicking a tag chip in the history opens the tag menu (first
      item "Checkout v…" or the quoted subject), **not** the commit menu.
      Right-clicking the description on the same row still opens the
      commit menu.
- [ ] In a ref stack, right-clicking the top card or a chip in the popover
      opens that ref's own menu (tag, local branch or remote branch). The
      popover stays up until the menu closes.
- [ ] ⌃↩ on a focused TAGS row opens the same menu under the row, and ⌘⌫
      opens the delete alert.
- [ ] Item order and wording match §3.3 exactly. A lightweight tag has no
      subject line and no Copy tag message.
- [ ] Checkout gives a detached HEAD at the tag's commit. With changes, the
      guarded confirm shows first. Undo reads "Undo checkout of v…".
- [ ] Solo lists only the tag's history. The band reads `Solo: v…` with the
      tag glyph, and choosing the item again leaves solo.
- [ ] New branch from creates the branch at the tag's commit and does not
      check it out.
- [ ] Push sends `refs/tags/<name>` to the chosen remote while the dock shows
      Pushing. The next menu shows that remote's item ticked and disabled.
- [ ] Delete (no remote copy) shows Cancel · Delete. The row glides out and
      the focus moves to the next row. Undo brings the tag back with the
      same object id, so an annotated tag keeps its message.
- [ ] Delete with the remote option: "Delete here and on origin" removes the
      tag on the remote first, then here. If the remote refuses, the tag is
      still here and the error bar says so.
- [ ] Copy tag name and Copy tag message put exactly the name or the message
      on the clipboard.
- [ ] While busy, only the Copy items are enabled.
- [ ] Opening the menu never waits on the network. With the remote cache
      cold, the menu opens at once and its Push items are plain.
- [ ] Under reduced motion the held tint and the row glides are instant.
- [ ] Tests: a headless integration test (`tests/tag_menu.rs`) opens a tag
      chip's menu and a TAGS row's menu, and checks Copy, Delete (with its
      alert and Undo) and Push to a bare local remote. It fails without the
      feature. Unit tests in `src/git.rs` cover `TagOp` delete
      (compare-and-delete), push, remote delete (including "does not exist"
      counted as success) and restore.
- [ ] Release: `Cargo.toml` 0.1.46 and commit title `0.1.46: …`.
