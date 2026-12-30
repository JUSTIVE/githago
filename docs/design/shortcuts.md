# Shortcuts you can change

One change, and only this one: every key binding githago has moves into
one **keymap** (a command id → its keys). The user can override it in
**Settings ▸ Shortcuts** or by hand in `keymap.json`. The menu bar, the
command palette and every tooltip that names a key follow the keymap, and
a change applies at once, without a restart.

Code it touches: `src/commands.rs` (the menu's `shortcut` comes from the
keymap), a new `src/keymap.rs` (plain Rust: ids, defaults, the file,
conflicts), `src/prefs.rs` (the keymap signal, save, reload),
`src/settings.rs` (`Page::Shortcuts`), `src/shell/settings.rs` (the page),
`src/shell/menu_bar.rs`, `src/shell/palette.rs`, `src/shell/history.rs`,
`src/shell/diff.rs`, `src/shell/changes.rs`, `src/shell/sidebar.rs`,
`src/shell/dock.rs`, `src/shell/file_menu.rs`, `src/shell/toolbar.rs`,
`src/shell/rail.rs`, `src/shell/mod.rs`, `src/shell/scene.rs`, and
`src/ui/controls.rs` (two new controls, §3.2).

**Already done with this brief:** `Icon::Keyboard` in `src/ui/icons.rs`,
the page's glyph in the Settings list. `cargo build` passes. Nothing uses
the glyph yet. No token is added: the page is built from existing tokens
(§4).

Version: `Cargo.toml` (and `Cargo.lock`) 0.1.21 → **0.1.22**. The commit
title starts with `0.1.22: …`.

## 1. Goal

People who come from another git client, or whose hands already know
other keys, can make githago's keys theirs. They find a command, press
its shortcut, press the keys they want, and it works now, in the menu bar
and the palette too. Someone who keeps dotfiles can edit `keymap.json` by
hand, and githago picks the edit up while it runs.

What the user does:

- Opens Settings (⌘,) and chooses **Shortcuts**. A searchable list of
  every command shows, grouped like the menu bar, with its keys on the
  right.
- Types "palette" and presses ↓. Command Palette ⌘K is highlighted.
  They press Return. The key cell says *Type shortcut* and breathes.
  They press ⇧⌘P.
- ⇧⌘P is Pull's, so a line opens under the row: *⇧⌘P is Pull's
  shortcut.* with **Replace** and **Cancel**. They press Return
  (Replace). Command Palette now reads ⇧⌘P with *Reset to ⌘K* beside it.
  Pull reads *None* with *Reset to ⇧⌘P*. The View menu shows ⇧⌘P at
  once, and so does the palette.
- Presses ⌘⌫ on the Command Palette row (or clicks *Reset to ⌘K*). It
  goes back to ⌘K.
- Edits `~/Library/Application Support/githago/keymap.json` in an
  editor, saves it, and switches back. The new keys are in the menus.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | One column on the Settings page, no table rules, no frames. Rows are type on the page, and the only fills are the key cells. Nothing has a Save button: a recorded key is live the moment it is pressed, and a hand edit is picked up within 2 s. Conflicts are settled inline, in the row, not in a modal. Search filters on every keystroke and never animates the list, so typing is never held up (§7, row 12). |
| **Celebrate typography** | The hierarchy is all type. The page title is Hero (24 light). Groups are Eyebrows (`VIEW`, `REPOSITORY`). Command names are Body. Keys are Body with tabular figures. *Changed* is said in words (*Reset to ⌘K*, Meta) rather than with a dot or a badge, and a changed key is set in Medium. Fixed system keys are Meta, muted: they read as information, not as controls. No icon appears in a row. |
| **Alive in motion** | The key cell turns into a recorder (fill and ring wash in), and its *Type shortcut* breathes while it waits. Modifiers show live as they are held. The new key settles in with a rise. The conflict line rises open under its row as the row glides taller. A replaced row flashes the selection wash once so the eye sees what moved. Reset fades its button out. Reduced motion makes every one of these instant (§7). |
| **Content, not chrome** | The content of this page *is* the keys, so the key cells are the only filled shapes. There is no toolbar: one search field and one quiet *Reset all…* share a row. Fixed keys sit in the same list, unfilled, so a search for ⌘W says why it cannot move instead of hiding it. In the rest of the app, nothing new appears: existing menus, palette rows and tooltips just say the user's keys. |
| **Authentically digital** | The key cell is a flat `secondary` fill with `radius-md`. It is not a keycap: no bevel, no shadow, no 3-D edge, no key-shaped outline. Recording is a flat `background` fill and the 2 pt `ring` that every focused field in githago uses. Keys are written with Apple's real glyphs (⌃⌥⇧⌘), as the menu bar writes them. |

From the parked `metro` branch, take the principles, not the look: the
large light title, the type-led list and the quick, small motions. Do not
take its tiles, its boxed panels or the nsh-metro components. Every control
here is githago's own `src/ui`.

## 2. Layout

Sizes are in points at 100 %. The window draws them at `zoom::BASE` (0.9)
times the zoom, through `zpx` / `t::zf`. Screens are 1440 × 900.

### 2.1 Where it sits

Settings gains a fifth page, **Shortcuts**, after GitHub: `Page::ALL`
becomes `[Appearance, Repositories, Git, GitHub, Shortcuts]`, and its
glyph is `Icon::Keyboard`. The page list, the band, the version line and
the page's scroll are Settings' own, unchanged (docs/design/settings.md
§2). The page column is the same as every page's: at most 560 wide, 32 pt
side padding, 8 above, 48 below.

```
┌ rail ┬ SETTINGS ─────┬───────────────────────────────────────────────────────┐
│      │ ☼ Appearance  │  Shortcuts                                  (Hero 24) │
│      │ ▭ Repositories│  Press a shortcut to change it. Changes apply at once.│
│      │ ⑂ Git         │                                               (Meta)  │
│      │ ◯ GitHub      │                                                       │
│      │▐⌨ Shortcuts  ▌│  [⌕ Search shortcuts            ]  2 changed  Reset all… │
│      │               │                                                       │
│      │               │  FILE                                       (Eyebrow) │
│      │               │  Open Repository…                         [ ⌘O ]      │
│      │               │  VIEW                                                 │
│      │               │  Command Palette…        Reset to ⌘K   [ ⇧⌘P ]        │
│      │               │  Collapse Repositories                    [ ⌃⌘S ]     │
│      │               │  Zoom In                           [ ⌘= ] [ ⇧⌘= ]     │
│      │               │  …                                                    │
│      │               │  REPOSITORY                                           │
│      │               │  Pull                    Reset to ⇧⌘P   [ None ]      │
│      │               │  …                                                    │
│      │               │  FIXED                                                │
│      │               │  Settings…                                    ⌘,      │
│      │               │  Quit githago                                 ⌘Q      │
│      │               │                                                       │
│      │               │  Saved in ~/Library/…/githago/keymap.json  Reveal in Finder │
└──────┴───────────────┴───────────────────────────────────────────────────────┘
```

### 2.2 The page, top to bottom

Built with `settings_page("Shortcuts", note, [search, list, footer])`, so
the title, the 32 pt gap after the note, and the 24 pt gap between blocks
are the shared ones.

1. **Title**: Hero "Shortcuts".
2. **Note slot** (8 below the title, `gap 4` between its lines):
   - Always: Meta *Press a shortcut to change it. Changes apply at once.*
   - When needed, the file notes of §5.3, Meta (Body colour
     `foreground` for the first sentence, the rest muted), each line
     rising in.
3. **Search row**: a `flex_row`, `items_center`, `gap 8`.
   - `search_field_hinted` (MD 28, grows), placeholder *Search
     shortcuts*, hint *Finds commands by name, menu or keys*.
   - When anything is changed: Meta *N changed*, tabular, muted,
     `flex_shrink_0`.
   - `button("Reset all…", Ghost, Md)`, disabled when nothing is
     changed.
4. **The list**: the groups of §2.4, 24 between groups.
   - Each group is an Eyebrow heading (`h 28`, text on the spine,
     `justify_end`, 4 under it) and then its rows.
   - Rows are **32 tall** with no gap between them. Their fills bleed
     **8 pt** past the column on both sides (`mx -8`, `px 8`), so the
     text stays on the page's spine and lines up with the title, the
     Eyebrows and the search field's leading edge.
5. **Footer**: a `flex_row`, `items_center`, `gap 8`.
   - Meta *Saved in*, then Mono `~/Library/Application
     Support/githago/keymap.json` (truncating in the middle, selectable).
   - `button("Reveal in Finder", Ghost, Sm)`, which reveals the file, or
     its folder while there is no file yet.
   - In an ephemeral or test run (no file): Meta *Not saved in this
     run.* and no button.

### 2.3 A row

```
|<-8->|Command name (Body, truncates)  ……  Reset to ⇧⌘P  8  [⌘J] 4 [⌘K]|<-8->|
       ^ spine                              ^ XS ghost       ^ key cells, right-aligned
```

- Label: Body, `foreground`, `truncate`, `min_w 0`, `flex_1`. It is
  the stable name in §2.4, never the dynamic menu label (*Pull* and not
  *Pull (rebase)*; *Show Tab 1* and not *Show crepe*).
- Reset: only on a changed row. `button("Reset to ⇧⌘P", Ghost, Xs)`,
  or *Reset to None* when the default has no key. It sits 8 before the
  key cells and is not a Tab stop (§6).
- Key cells: `keycap` (§3.2), **4 apart**, right-aligned, with a
  `min_w 112` cell column so a recording cell (*Type shortcut*) never
  moves the label. A command with two keys shows two cells. An unbound
  command shows one cell reading *None*.
- **Fixed rows**: the same 32 pt row and label, but the keys are Meta
  text, muted, with no cell, no hover and no press. A Meta reason
  follows the label after 8 (*macOS*, *Text editing*, *Navigation*).
- **Conflict or blocked line** (§5.4): the row grows. Under the label
  line, 4 below, sits a Meta line. 8 below that sit the action buttons
  (SM 24: Primary *Replace*, Ghost *Cancel*), and 8 of padding close
  the row. All of it shares the row's `selection` fill. There is no box
  and no border.

### 2.4 Groups, ids and defaults

The ids are what `keymap.json` uses: `<group>.<name>`, lower kebab case,
and stable forever. Keys are in nsh keymap syntax (`mod` is ⌘). The order
is the page's order. **Scope** decides what conflicts (§5.4).

| Group | Id | Row label | Default keys | Scope | Today in |
|---|---|---|---|---|---|
| FILE | `file.open-repository` | Open Repository… | `mod+o` | Global | commands.rs |
| EDIT | `edit.undo` | Undo | `mod+z` | Global (not while editing) | commands.rs |
| | `edit.redo` | Redo | `mod+shift+z` | Global (not while editing) | commands.rs |
| VIEW | `view.command-palette` | Command Palette… | `mod+k` | Global | commands.rs |
| | `view.toggle-repositories` | Collapse or Expand Repositories | `ctrl+cmd+s` | Global | commands.rs |
| | `view.actual-size` | Actual Size | `mod+0` | Global (always, in fields too) | commands.rs |
| | `view.zoom-in` | Zoom In | `mod+=`, `mod+shift+=` | Global (always) | commands.rs, menu_bar.rs |
| | `view.zoom-out` | Zoom Out | `mod+-` | Global (always) | commands.rs |
| | `view.search-history` | Search History | `mod+f` | Global | commands.rs |
| | `view.filter-branches` | Filter Branches | `alt+mod+f` | Global | sidebar.rs |
| | `view.file-history` | File History | `mod+shift+h` | Global | commands.rs, file_menu.rs |
| | `view.blame` | Blame | `mod+shift+b` | Global | commands.rs, file_menu.rs |
| | `view.insights` | Insights | `mod+shift+i` | Global | commands.rs, dock.rs |
| | `view.refresh` | Refresh | `mod+r` | Global | commands.rs |
| REPOSITORY | `repository.fetch` | Fetch | `mod+shift+f` | Global | commands.rs |
| | `repository.pull` | Pull | `mod+shift+p` | Global | commands.rs |
| | `repository.push` | Push | `mod+p` | Global | commands.rs, dock.rs |
| | `repository.force-push` | Force Push with Lease… | `mod+alt+p` | Global | commands.rs, dock.rs |
| | `repository.commit` | Commit, or Continue | `mod+enter` | Global | changes.rs |
| | `repository.continue` | Continue Operation | none | Global | commands.rs |
| | `repository.skip` | Skip Commit | none | Global | commands.rs |
| | `repository.abort` | Abort Operation… | none | Global | commands.rs |
| | `repository.new-branch` | New Branch… | `mod+shift+n` | Global | commands.rs, dock.rs |
| | `repository.stash` | Stash Changes… | `mod+alt+s` | Global | commands.rs, dock.rs |
| | `repository.pop-stash` | Pop Newest Stash | `mod+alt+shift+s` | Global | commands.rs, dock.rs |
| WINDOW | `window.tab-1` … `window.tab-9` | Show Tab 1 … Show Tab 9 | `mod+1` … `mod+9` | Global | commands.rs |
| HELP | `help.git-docs` | Git Documentation | none | Global | commands.rs |
| | `help.gh-manual` | GitHub CLI Manual | none | Global | commands.rs |
| HISTORY | `history.next` | Next Commit | `down` | History | history.rs |
| | `history.previous` | Previous Commit | `up` | History | history.rs |
| | `history.page-down` | Page Down | `pagedown` | History | history.rs |
| | `history.page-up` | Page Up | `pageup` | History | history.rs |
| | `history.half-page-down` | Half Page Down | `d` | History | history.rs |
| | `history.half-page-up` | Half Page Up | `u` | History | history.rs |
| | `history.first` | First Commit | `mod+up`, `home`, `g g` | History | history.rs |
| | `history.last` | Last Commit | `mod+down`, `end`, `shift+g` | History | history.rs |
| | `history.open-details` | Open Commit's Files | `enter` | History | history.rs |
| | `history.whole-diff` | Show Whole Diff | `space` | History | history.rs |
| | `history.drop-stash` | Drop Stash… | `mod+backspace` | History | history.rs |
| DIFF | `diff.next-hunk` | Next Hunk | `alt+down` | Diff | diff.rs |
| | `diff.previous-hunk` | Previous Hunk | `alt+up` | Diff | diff.rs |
| | `diff.stage` | Stage Hunk or Lines | `s` | Diff | diff.rs |
| | `diff.unstage` | Unstage Hunk or Lines | `u` | Diff | diff.rs |
| | `diff.discard` | Discard Hunk or Lines… | `mod+backspace` | Diff | diff.rs |

**FIXED** (shown, cannot be changed; reason in Meta after the label):

| Row label | Keys | Reason shown |
|---|---|---|
| Settings… | ⌘, | macOS |
| Close Repository or Settings | ⌘W | macOS |
| Quit githago | ⌘Q | macOS |
| Hide githago / Hide Others | ⌘H / ⌥⌘H | macOS |
| Minimize | ⌘M | macOS |
| Enter Full Screen | ⌃⌘F | macOS |
| Cut / Copy / Paste / Select All | ⌘X / ⌘C / ⌘V / ⌘A | Text editing |
| Back, or Close | ⎋ | Navigation |
| Next / Previous Control | ⇥ / ⇧⇥ | Navigation |
| Open a Row's Menu | ⌃↩ | Navigation |
| Remove a Sidebar Row | ⌘⌫ | Navigation (in the sidebar list) |
| Move in a List | ↑ ↓ (and ← → in the sidebar divider) | Navigation (lists with the keyboard) |

The vim keys `g g`, `G`, `d` and `u` are history bindings (Move, not delete
or undo: `d` and `u` move the selection half the rows in view, at least
one, as less does). A key may be a sequence of two keystrokes written with
a space (`"g g"` in `keymap.json`, shown `G→G`): the first does nothing but
wait up to one second; the second runs the command; another bound key or the
time cancels. Both keys of a sequence belong to its command in its scope, so
`g g` and `g d` cannot both exist. The recorder records single keystrokes
only; sequences are written in `keymap.json`. Like every bare key they fire
only while no field is being typed in. Follow-up, not done: the same keys
in the commit's file list and other keyboard lists.

The in-list keys stay fixed: the file lists' ↑ ↓ ⇞ ⇟ Home End, a list's
Return, the page list's and segments' arrows, and the sidebar divider's
← → ⌥← ⌥→. These are the platform's list conventions, and VoiceOver users
depend on them. Only the history's own movement is rebindable, because it
is a window-wide binding (`When::NotEditing`), not a focused list's.

**Menu bar.** An item shows its command's **first** key. Any further key
is bound in the window and still works. Today's hidden ⌘+ (`mod+shift+=`)
becomes Zoom In's second key, so it is visible and editable here. A
command with no key shows none in the menu.

### 2.5 System and reserved keys (the designer's decision)

| Keys | What happens when recorded | Why |
|---|---|---|
| ⌘Q, ⌘H, ⌥⌘H, ⌘M, ⌃⌘F | **Blocked**: *⌘Q can't be used: macOS keeps it to quit apps.* The recorder keeps listening. | nsh's `Keystroke::reserved(Os::MacOs)` says the platform keeps them. The Hide, Quit, Minimize and Full Screen roles own them in every Mac app. |
| ⌘X, ⌘C, ⌘V, ⌘A | **Blocked**: *⌘C can't be used: it copies in every text field.* | The Edit roles own them. A binding would break copy and paste in githago's fields. |
| ⌘, | **Blocked**: *⌘, opens Settings in every Mac app.* Settings… is a fixed row. | This is the macOS convention. It is also the way back to this page if a keymap goes wrong (the rail's Settings row is the other). |
| ⌘W | **Blocked**: *⌘W closes the repository or Settings, as in every Mac app.* Close is a fixed row. | Close window or tab is a convention, and ⌘W is Settings' own exit. |
| ⎋, ⇥, ⇧⇥, ⌫, ⌦ (no modifiers) | **Not recordable.** They run the recorder: ⎋ cancels, ⇥ / ⇧⇥ cancel and move the focus on, ⌫ / ⌦ remove the shortcut. | The keyboard user must always be able to leave the recorder. |
| ⌃↩ | **Blocked**: *⌃↩ opens a row's menu everywhere in githago.* | It is a fixed row. |
| ⌘Tab, ⌘Space, ⌃Space, ⌘`, ⇧⌘3 / 4 / 5, Mission Control keys | **Never reach githago.** The recorder keeps waiting. Its hint says so (§5.4). | macOS takes them before any app. |
| A key with no ⌘ or ⌃ (`k`, `⇧/`, F5) for a **Global** command | **Allowed, with a note** under the row: *K alone works only while you aren't typing in a field.* | Global bindings are `When::Auto`, so typing is never stolen. The note is information, not a warning. |
| ⌘Z, ⇧⌘Z moved away from Undo or Redo | **Allowed, with a note**: *⌘Z still undoes typing in text fields.* | The Edit menu gives Undo and Redo to the field while editing (`Role::Undo`). Only githago's own Undo moves. |
| ⌘⌫ given to a Global command | **Blocked** by the fixed row: *⌘⌫ removes a row in the sidebar.* | Otherwise the menu would take the key before the focused sidebar row. |

Blocked keys come from one function in `src/keymap.rs`
(`fn blocked(k: Keystroke) -> Option<&'static str>`). It checks
`Keystroke::reserved(Os::MacOs)` first, then the fixed table above. The
page and the file loader both use it.

## 3. Components

### 3.1 Existing controls used

| Control | Where |
|---|---|
| `settings_page`, `page_list`, `setting` rhythm | the page, the fifth list row |
| `search_field_hinted` | the search row |
| `button(…, Ghost, Md)` | Reset all… |
| `button(…, Ghost, Xs)` | Reset to ⌘K in a row |
| `button(…, Primary, Sm)` / `button(…, Ghost, Sm)` | Replace / Cancel in the conflict line; Reveal in Finder |
| `selection_fill`, `focus_ring`, `focus_ring_inset` | the focused row; a focused key cell |
| `field_error` | the blocked line (destructive Meta, `Alert` role) |
| `Type::{Hero, Eyebrow, Body, Meta, Mono}` | everything |
| `nsh_base::alert_dialog` | Reset all's confirmation |
| `motion::{rise, fade, breath}`, `glide`, `fade_out` | §7 |

### 3.2 New controls (add to `src/ui/controls.rs`)

#### `keycap(keys: impl Fn() -> KeyCell + 'static, on_press) -> View`

One key cell. `KeyCell` is `Rest { label, spoken, changed: bool }`,
`Unbound`, `Recording { held: Option<String> }` (modifiers held so far,
`⇧⌘`), or `Fixed { label }`. It is **not a Tab stop** (the row is, §6),
so its states follow the row's. `h 24` (SM), `px 8`, `min_w 40`,
`radius-md`, text centred.

| State | Fill | Text | Notes |
|---|---|---|---|
| Rest | `secondary` | Body, `foreground`, tabular; **Medium** when `changed` | |
| Unbound | `secondary` | Body *None*, `muted_foreground` | |
| Hover (pointer on the cell or its row) | `input` | as rest | `transition_colors` `INSTANT` |
| Pressed | `input`, scale `PRESS` 0.97 | as rest | soft settle |
| Focused (its row has the keyboard) | as rest | as rest | the row carries the ring (`selection_fill`), not the cell |
| Recording, nothing held | `background` + `focus_ring` (2 pt `ring` outline) | Meta *Type shortcut*, breathing (`motion::breath`) | `min_w 112` |
| Recording, modifiers held | `background` + ring | Body Medium `foreground`, `⇧⌘` and a muted `…` | no breath |
| Disabled | n/a | n/a | a cell is never disabled: a failed save keeps the change for the run (§5.3), and fixed rows use `Fixed` |
| Selected | n/a | n/a | the row is what is selected |
| Fixed | none | Meta, muted | no hover, no press, `cursor` default |

#### `shortcut_row(…) -> View`

```rust
pub struct ShortcutRow {
    pub label: SharedString,             // "Command Palette…"
    pub reason: Option<&'static str>,    // fixed rows: "macOS"
    pub cells: Memo<Vec<KeyCell>>,       // one per key, or one Unbound / Recording
    pub default_label: Option<SharedString>, // Some("⌘K") while changed ("None" for no key)
    pub spoken: Memo<SharedString>,      // "Command Palette, Shift Command P, changed from Command K"
}
pub fn shortcut_row(row: ShortcutRow, focused: impl Fn() -> bool + Copy + 'static,
    line: impl Fn() -> Option<RowLine> + Copy + 'static,
    on_record: impl Fn() + 'static, on_reset: impl Fn() + 'static,
    on_replace: impl Fn() + 'static, on_cancel: impl Fn() + 'static) -> View
```

`RowLine` is `Conflict { text }` (Meta `foreground`, Replace and Cancel),
`Blocked { text }` (`field_error`, no buttons: the recorder keeps
listening), or `Note { text }` (Meta muted, no buttons, clears on the next
recording).

| State | Look |
|---|---|
| Rest | no fill; label Body `foreground` |
| Hover | `secondary` wash on the whole 32 pt row (`INSTANT`), and the cell goes to `input` |
| Pressed | the row's press starts recording; the cell scales (`PRESS`) |
| Focused | `selection_fill(selected: focused, focused: true)`: the `selection` fill and the inset 2 pt ring |
| Recording | as focused, and the cell in Recording |
| With a line | as focused; the row grows (§2.3); the ring wraps the whole grown row |
| Changed | the Reset button shows; the cell text is Medium |
| Disabled | not used (every editable command can be recorded at any time, even if its menu item is dimmed now) |
| Fixed | no hover or fill, not focusable, `accessibility_hint` *Can't be changed* |

The row is `role(Button)`. Its label is `spoken`, its hint is *Press to
record a new shortcut*, and it has two `accessibility_actions`: *Reset to
default* (when changed) and *Remove shortcut*.

### 3.3 Non-UI pieces (for the implementer; listed so the page can rely on them)

- `src/keymap.rs`:
  - `CommandId` (the table of §2.4), `Scope { Global, History, Diff }`
    and `defaults()`.
  - `Keymap { keys: BTreeMap<CommandId, Vec<Keystroke>> }` with
    `keys_of(id)`, `first(id)`, `owner(k, scope) -> Option<CommandId>`,
    `blocked(k)`, and `assign(id, k) -> Result<(), Clash>`.
  - `load(path) -> (Keymap, Vec<Skipped>, Option<Broken>)` and
    `save(path, &Keymap)`.
- `spoken(k: Keystroke) -> String`: *Control Option Shift Command P*;
  keys *Return*, *Escape*, *Delete*, *Forward Delete*, *Up Arrow*,
  *Space*, *Page Down*, *F5*, *Equals*, *Minus*, *Comma*.
- `Prefs` gains `keymap: Signal<Keymap>`, `recording: Signal<bool>` and
  `keymap_note: Signal<Vec<KeymapNote>>`.

## 4. Tokens

No new token, and no raw colour. Everything uses `theme.json` roles that
already exist.

| Token | Use |
|---|---|
| `background` | page; a recording cell's fill |
| `foreground` | labels, keys, the conflict sentence |
| `muted-foreground` | Meta, Eyebrows, *None*, fixed keys, *Type shortcut* |
| `secondary` | key cell at rest; row hover; Ghost button hover |
| `input` | key cell hover and press |
| `selection` | the focused row (and its grown line); the one-shot flash on a replaced row |
| `ring` | the focused row's inset ring; the recording cell's outline |
| `primary` / `primary-foreground` | Replace (the one primary action in a conflict) |
| `destructive` | the blocked line; *Couldn't save shortcuts* |

All of these follow the shown repository's accent (`ring`, `primary`,
`selection`) as the rest of Settings does. Both appearances come from the
same roles, so light and dark need no extra values.

## 5. States

### 5.1 Empty and search

- The list is never empty: it holds every command.
- **Search** matches, case-insensitively and as a substring, any of: the
  row label, the group name (*repository*), the keys' label (`⇧⌘P`), the
  canonical text (`shift+cmd+p`), and the modifier words *cmd*,
  *command*, *shift*, *option*, *alt*, *ctrl* and *control*, each
  matched against what the row's keys hold. So "shift p", "⇧⌘P" and
  "cmd p" all find Pull. A group whose rows all filter out loses its
  Eyebrow too. Fixed rows are searched as well.
- **No match**: a Meta line on the spine, 8 under the search row:
  *No shortcut matches “zz”.* The footer stays.
- ↓ in the field goes into the first matching row. ⎋ in a non-empty
  field clears it. ⎋ in an empty field closes Settings, as on every page.

### 5.2 Loading

None is shown. The file is small and is read before the window is built
(as `settings.json` is). A reload after a hand edit is parsed off the main
thread; the old keys stay live until the new keymap replaces them in one
step, so nothing flashes.

### 5.3 The file (`keymap.json`)

Location: `~/Library/Application Support/githago/keymap.json`, beside
`settings.json`. Ephemeral and test runs keep it in memory, by the same
rule as `settings::file_for`.

```json
{
  "view.command-palette": "shift+cmd+p",
  "repository.pull": null,
  "history.first": ["cmd+up", "home"]
}
```

- A flat object of **only what differs** from the defaults: id → a key, a
  list of keys, or `null` / `[]` for no key. When githago writes it, the
  ids are sorted, the keys are in nsh's canonical text (`Keystroke`'s
  `Display`: `ctrl+alt+shift+cmd+key`), and it is pretty-printed, so a
  hand edit diffs cleanly. Reading accepts any nsh keystroke text (`mod`,
  `cmd`, `option`, any case).
- **Skipped entries**, each reported in the page's note and the default
  kept: an unknown id, text that does not parse (`Keystroke::parse` fails),
  a blocked key (§2.5), and a key already claimed by an **earlier user
  entry** in an overlapping scope (page order decides). A user entry
  *does* take a key from another command's **default**, as Replace would.
  That other row then shows *None, Reset to …*.
  - Note: *keymap.json: 2 entries were skipped: “view.palete” isn't a
    command; “cmd+shft+f” for Fetch isn't a key.* At most three reasons
    are listed, then *and 4 more*.
- **Broken JSON**: the file is left alone (it may be mid-edit). The keys
  in use stay the last good ones, or the defaults at launch. Note:
  *keymap.json couldn't be read (line 4, column 3: expected “,”). The last
  shortcuts read are in use.* If the user then records a key on the page,
  githago first moves the broken file to `keymap.json.bak`, writes a fresh
  one, and the note says *Your keymap.json had an error, so it was kept as
  keymap.json.bak.*
- **Save failed**: the change stays for this run. Note in `destructive`:
  *Couldn't save shortcuts: <reason>.*
- **Reload**: the file's modification time is checked every 2 s and as
  the window becomes key. A file whose content equals what githago last
  wrote is not reloaded. Changed keys cross-fade in (§7, row 14).
- **Deleted file**: back to the defaults, with no note.

### 5.4 Recording

| Step | What shows |
|---|---|
| Start (Return / Space on the row, or a click on the row or its cell) | The cell becomes Recording. A polite live announcement: *Recording a shortcut for Fetch. Press keys, or Escape to cancel, Delete to remove.* While recording, every app shortcut stands down (§9): menu key equivalents and window bindings do not fire. |
| Modifiers held | Shown live in the cell (`⌃⌥⇧⌘` order). |
| A key pressed | It is recorded as the physical key's US-layout character (KeyEvent `code`, as nsh menus match keys), so ⌥P records `alt+p` and not `π`. |
| Free | Assigned and saved. The cell settles to the new key. Announcement: *Fetch is now Command J.* Recording ends and the row keeps the focus. |
| Same as now | Recording ends with no change. |
| Conflict | The row grows: *⇧⌘P is Pull's shortcut.* (for a scoped clash: *⇧⌘P is Next Hunk's shortcut in the diff.*), then **Replace** (focused, Return) and **Cancel** (⎋). Replace gives the key to this command and removes it from the other one. The other row (scrolled into view if needed) flashes its `selection` wash once, then shows *None* and *Reset to ⇧⌘P*. Cancel restores both. |
| Blocked | `field_error` line under the label with the §2.5 sentence. The cell stays Recording, so the user can simply press another key. |
| Note-worthy (bare key on a Global command; ⌘Z moved) | Assigned. The note line shows under the row until the next recording or until the focus leaves the row. |
| ⌫ or ⌦ | The command's keys are removed (*None*). The row is now changed if it had a default. |
| ⎋ | Cancelled. Nothing changes. |
| ⇥ / ⇧⇥, a click elsewhere, the window losing focus, Settings closing | Cancelled. |

Conflicts are by **scope**: two bindings clash when they share a
keystroke and either is Global or both have the same scope. History and
Diff never clash with each other: their bindings are never live at the
same time (`browsing()` excludes an open diff). That is why
`history.drop-stash` and `diff.discard` can both be ⌘⌫.

A command with two keys: recording replaces **both** with the one key
recorded, and *Reset to ⌘↑ Home* brings both back. More than one key is
set only by default or in the file.

### 5.5 Long text and many items

- Labels truncate with an ellipsis; key cells and the Reset button never
  shrink. At the narrowest Settings column (the window's minimum) a row
  with a long label, a Reset button and two cells still shows at least
  ten characters of its label.
- Keys use the label nsh writes (`keystroke_label`); the longest,
  `⌃⌥⇧⌘F12`, fits a cell (~72 pt).
- About 55 editable and 12 fixed rows, roughly 2 300 pt. The page
  scrolls as Settings pages do. Moving the keyboard to a row outside the
  view scrolls it just into view (nearest edge), with no animation.
- The conflict and blocked sentences wrap within the row and never
  truncate.

### 5.6 Elsewhere in the app (every place a key is named follows the keymap)

| Place | Today | With a keymap |
|---|---|---|
| Menu bar items | `commands.rs` literals | first key of the command, or none |
| Palette rows' trailing key, its tab rows (⌘1…), the HISTORY row's ⌘F hint | literals / `key_label` | the keymap's labels |
| Dock tooltips: Undo ⌘Z, Redo ⇧⌘Z, Fetch, Pull, Push, Refresh | hard-coded | from the keymap; the parenthesis is dropped when unbound (*Push · right-click for Force push*) |
| Dock Push and More menus, file row menu (File History, Blame) | `.shortcut("mod+…")` | from the keymap; no shortcut when unbound |
| Toolbar tooltips: Insights, Search history | hard-coded | from the keymap |
| Rail: Open repository (⌘O), fold toggle (⌃⌘S); Settings (⌘,) stays fixed | hard-coded | from the keymap |
| Sidebar Filter tooltip (⌘⌥F) | hard-coded | from the keymap. Write it as nsh does, `⌥⌘F`; today's `⌘⌥F` is out of Apple's order |
| Diff header buttons: *File history ⇧⌘H*, *Blame ⇧⌘B* | hard-coded | from the keymap |
| Empty window's *⌘O* | hard-coded | from the keymap; hidden when unbound |
| Operation banner *Continue (⌘↩)*, *Done (⌘↩)* | hard-coded | `repository.commit`'s key |
| Settings ▸ Appearance ▸ Zoom description *⌘+ and ⌘− … ⌘0* | hard-coded | written from the three zoom commands' first keys |

All of them read one tracked function, `shortcut_label(id) ->
Option<String>`, so a change re-renders them at once.

## 6. Keyboard and accessibility

### 6.1 Keys on the page

| Keys | Where | Action |
|---|---|---|
| ↑ / ↓ | list | previous / next editable row (fixed rows are skipped; VoiceOver reaches them) |
| ⇞ / ⇟, Home / End | list | a page up / down, first / last row |
| Return, Space | row | start recording |
| ⌘⌫ | row | reset the row to its default (as *Reset to …*) |
| typing a character | list | goes to the search field (`KeyCapture::Text`) |
| ⎋ | recording | cancel |
| ⌫ / ⌦ | recording | remove the shortcut |
| Return / ⎋ | conflict line | Replace / Cancel |
| ↓ | search field | into the first matching row |
| ⎋ | search field | clear; then (empty) close Settings |

### 6.2 Tab order

1. The Settings page list (the *Shortcuts* row; existing).
2. Close settings (the band; existing).
3. The search field.
4. Reset all… (skipped while disabled).
5. The list: **one Tab stop**, the last focused row, else the first
   editable row in view. In a conflict, Tab moves from the row to
   Replace, then to Cancel.
6. Reveal in Finder.

Opening the page by the list gives the keyboard to the list row, as
other pages do. A row's Reset button is not a Tab stop. ⌘⌫ and the row's
accessibility action reach it.

### 6.3 Names and roles

| Element | Role and name |
|---|---|
| Page | `Region` "Shortcuts"; Hero is `Header` |
| Search | text field "Search shortcuts", hint *Finds commands by name, menu or keys* |
| Changed count | plain text "2 shortcuts changed" |
| Reset all | `Button` "Reset all shortcuts…" |
| Group | `Group` named by its Eyebrow in sentence case ("Repository") with a `Header` |
| List | `List` "Shortcuts" |
| Row | `Button` "Fetch, Shift Command F"; when changed: "…, changed from Command P"; unbound: "Fetch, no shortcut". Hint *Press to record a new shortcut*. Actions *Reset to default*, *Remove shortcut* |
| Fixed row | text "Quit githago, Command Q, can't be changed, macOS" |
| Reset in a row | `Button` "Reset Fetch to Shift Command F" (not focusable) |
| Recording | live region, polite (§5.4) |
| Conflict line | `Alert`: "Shift Command P is Pull's shortcut. Replace or cancel." Buttons "Replace Pull's shortcut", "Cancel" |
| Blocked line | `Alert` (`field_error`) |
| Footer | "Saved in ~/Library/Application Support/githago/keymap.json"; `Button` "Reveal keymap.json in Finder" |

Test selectors: `label:Shortcuts` (the page tab), `role:button[Fetch,
Shift Command F]`, `label:Search shortcuts`, `text:Reset all…`,
`text:Replace`, `text:Type shortcut`.

### 6.4 Scenes for screenshots (`src/shell/scene.rs`, `scripts/shot.sh`)

| Scene | State |
|---|---|
| `settings-shortcuts` | Page shown, defaults, scrolled to top |
| `settings-shortcuts-changed` | Command Palette ⇧⌘P, Pull unbound, Fetch ⌘J; and the skipped-entries note |
| `settings-shortcuts-recording` | Fetch recording, ⇧⌘ held |
| `settings-shortcuts-conflict` | Command Palette after recording ⇧⌘P (conflict with Pull) |
| `settings-shortcuts-blocked` | Fetch after recording ⌘Q |
| `settings-shortcuts-search` | query "push", two matches; and query "zz" in a second shot is the no-match line |
| `palette-changed` | the palette open with the keymap of `-changed` (Command Palette is no longer listed, by design; Fetch shows ⌘J) |

## 7. Motion inventory

Tokens are `ui::theme::motion`'s. **Reduced motion: every row is
instant**, unless the row says otherwise. Each motion is made once, in its
component body.

| # | Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|---|
| 1 | Choosing the Shortcuts page | existing page list fill slide; page cross-fade (`motion::fade`) | `BASE` ease-in-out; `FAST` ease-out | instant |
| 2 | Hover on a row / cell / button | `transition_colors` | `INSTANT` ease-out | instant |
| 3 | Keyboard moves between rows | `selection_fill` wash out / in | `FAST` ease-out | instant |
| 4 | Press on a row or cell | scale `PRESS` | `INSTANT`, soft settle | no scale |
| 5 | Recording starts | cell fill `secondary` → `background`, ring outline in (`transition_colors`); the cell widens to `min_w 112` with `glide` | `INSTANT`; `FAST` ease-in-out | instant |
| 6 | Waiting for keys | *Type shortcut* breathes (`motion::breath`, opacity 1 ↔ 0.55) | `SLOWER`×2 per half, alternate, until a key | static, full opacity |
| 7 | Modifiers held / released | text swap | none: feedback to a key must be immediate | n/a |
| 8 | Key captured | new label enters with `motion::rise` (opacity, y `RISE`); cell back to rest colours; cell width `glide` | `FAST` ease-out | instant |
| 9 | Reset button appears / goes | appears with `rise`; goes with `fade_out` then `glide` | `FAST` | instant |
| 10 | Conflict / blocked / note line opens | the row grows with `glide`; the line and buttons `rise`; the focus moves to Replace after the glide starts (not after it ends) | `BASE` ease-in-out; `FAST` ease-out | instant |
| 10b | The line closes (Replace, Cancel) | `fade_out` the line, then `glide` the row shut | `FAST`; `FAST` (leaving is quicker than entering) | instant |
| 11 | Replace: the other row | its label cross-fades (`rise`); a one-shot `selection` wash that fades out | `FAST`; wash held 0, faded over `SLOWER` ease-out | no wash; label changes at once |
| 12 | Search filters rows / groups | **none**: rows and Eyebrows show or hide at once | n/a: per-keystroke motion would make typing feel slow | n/a |
| 13 | A note under the title appears | existing `note()` (`rise`) | `FAST` ease-out | instant |
| 14 | A hand edit or Reset all changes keys | every changed cell's label `rise`s in together, no stagger (a 50-row wave would read as lag) | `FAST` ease-out | instant |
| 15 | Reset all confirmation | `alert_dialog` (platform sheet) | platform | platform |
| 16 | Menu bar and palette updating | none (platform menus; the palette is rebuilt the next time it opens) | n/a | n/a |
| 17 | Scrolling a focused row into view | none (`scroll_to`, not animated), as the history's row focus does | n/a | n/a |

## 8. Acceptance criteria

Check each on screenshots in **light and dark** (`scripts/shot.sh <repo>
<out.png> <scene> light|dark`, scenes in §6.4), at 100 %, and where noted
at 150 % (`GITHAGO_ZOOM=1.5`).

### Layout and alignment
- [ ] Settings' list shows a fifth row, **Shortcuts**, with the keyboard glyph, under GitHub.
- [ ] The page title *Shortcuts* is Hero (24 light) at the same x and y as *Appearance* on its page.
- [ ] The title, the Meta description, the search field's leading edge, every Eyebrow and every row label share one left edge (the spine).
- [ ] Row fills (hover, focus, recording) extend 8 pt past that edge on both sides; rows are 32 pt tall with no gap.
- [ ] Key cells are right-aligned in one column; two-key rows (Zoom In, First Commit, Last Commit) show two cells 4 apart.
- [ ] The footer shows *Saved in*, the Mono path and *Reveal in Finder* on one line under the list.

### Typography
- [ ] Only Hero, Eyebrow, Body, Meta and Mono are used; no size outside the ramp.
- [ ] Group headings are upper-case Eyebrows (`FILE`, `VIEW`, `REPOSITORY`, `WINDOW`, `HELP`, `HISTORY`, `DIFF`, `FIXED`).
- [ ] A changed key reads in Medium, with *Reset to <default>* in muted XS text before it; an unchanged key is Regular with no Reset.
- [ ] Keys are written with Apple glyphs in ⌃⌥⇧⌘ order, as the menu bar writes them.
- [ ] Fixed rows show their keys as muted Meta text with no cell, and a Meta reason (*macOS*, *Text editing*, *Navigation*).

### Flat and chrome
- [ ] No border, rule, shadow or gradient anywhere on the page; the only filled shapes at rest are the key cells (`secondary`).
- [ ] The recording cell is a `background` fill with the 2 pt accent ring and *Type shortcut* in muted text.
- [ ] The conflict line sits inside the focused row's `selection` fill with one Primary *Replace* and one Ghost *Cancel*; no box around it.
- [ ] The blocked sentence is in `destructive` Meta, and no buttons show.
- [ ] No icons in rows.

### Behaviour visible on screen
- [ ] `settings-shortcuts-changed`: the View menu (and the palette in `palette-changed`) shows ⇧⌘P for Command Palette, ⌘J for Fetch, and no key for Pull; the dock's Pull tooltip has no parenthesis.
- [ ] `settings-shortcuts-changed`: the note under the title lists the skipped file entries.
- [ ] `settings-shortcuts-conflict`: *⇧⌘P is Pull's shortcut.* with Replace and Cancel; after Replace, Pull shows *None* and *Reset to ⇧⌘P*.
- [ ] `settings-shortcuts-blocked`: *⌘Q can't be used: macOS keeps it to quit apps.* and the cell still records.
- [ ] `settings-shortcuts-search` ("push"): only Push and Force Push with Lease… under REPOSITORY, the other groups' headings gone; "zz": *No shortcut matches “zz”.*
- [ ] *N changed* and an enabled *Reset all…* show only while something is changed.
- [ ] At 150 % zoom, nothing clips: the key column and Reset button keep their size, and long labels truncate.
- [ ] Every tooltip, menu and banner listed in §5.6 shows the keymap's key, not a hard-coded one.

### Motion (on screen, then with Reduce motion on)
- [ ] Starting a recording washes the cell to the ring, and *Type shortcut* breathes; under reduced motion it is static.
- [ ] A captured key rises in; the conflict line glides open and the replaced row flashes once; under reduced motion all of it is instant.
- [ ] Typing in the search field never animates the list.

### Keyboard and accessibility (headless)
- [ ] The tab order is: search → Reset all… (when enabled) → list (one stop) → Reveal in Finder.
- [ ] ↓ from the search field focuses the first match; ↑ / ↓ skip fixed rows; Return records; ⎋ cancels; ⌫ removes; ⌘⌫ resets.
- [ ] While recording, ⌘K and ⇧⌘F record instead of opening the palette or fetching.
- [ ] Rows are named with spoken keys ("Fetch, Shift Command F") and expose *Reset to default* and *Remove shortcut*.
- [ ] A hand-edited `keymap.json` (a valid change, an unknown id, a bad key, then broken JSON) is picked up within 2 s with no restart: the valid key works, the bad ones are listed, and broken JSON keeps the last keys and leaves the file untouched.

## 9. Behaviour the design depends on (for the implementer)

- **Recording must see the keys first.** On macOS the menu's key
  equivalents run before a view's key down. While `prefs.recording` is
  true:
  - The menu bar effect re-sets the menu with **no** item shortcuts (the
    effect reads `recording`).
  - Every window binding built from the keymap checks `recording` and
    stands down (the zoom bindings and history keys included).
  - The cell's row mounts `capture_keys(KeyCapture::All)`, so ⌘A and the
    arrows run no native default.

  The roles' own keys (⌘Q, ⌘H, ⌘X ⌘C ⌘V ⌘A, ⌘M, ⌃⌘F) may still act if
  nsh gives the role items their shortcut regardless. If they do, that is
  acceptable: those keys are blocked anyway. Say so in the PR.
- **Window bindings are re-made when the keymap changes**: register them
  in an `effect` that reads the keymap (as `page_list` does for its
  arrows), so the old keys stop and the new ones start with no restart.
- `key_label` and `MenuItem::shortcut` panic on a bad keystroke. Only
  keys that passed `Keystroke::parse` and `blocked` ever reach them.
- `commands::menu_bar(&state)` takes the keymap (or a
  `Fn(Command) -> Option<String>`), and the existing
  `no_shortcut_clashes` test becomes a keymap test: the defaults clash
  nowhere within a scope.
- The palette's own row (`view.command-palette`) stays out of the
  palette, as today.
- Settings' Escape handler must not close Settings while a row records
  or shows a conflict. The recorder's ⎋ is newer, so it wins (the newest
  binding wins).
