# The dock

The repository's actions float at the bottom centre of the window in one
pill. The top bar keeps the window's drag area, the repository's name, its
branch and remote status, and Search. Read alongside
`docs/design/redesign.md` (§2.3 is superseded by this page) and
`src/shell/dock.rs`.

This page replaces the first dock. The user's verdict on it was that it
looked really bad. The rest of this page says why and what replaces it.

## 0. What was wrong (before)

Screenshots of the first dock, open-webui at 1440 × 900 (scaled to 1600 px):

- `/Users/ben/git/personal/githago/target-dock2/shots/before-history-dark.png`
- `/Users/ben/git/personal/githago/target-dock2/shots/before-history-light.png`
- `/Users/ben/git/personal/githago/target-dock2/shots/before-split-dark.png`
- `/Users/ben/git/personal/githago/target-dock2/shots/before-split-light.png`
- crops of the dock: `before-history-dark-dock.png`, `before-history-light-dock.png`,
  `before-split-dark-dock.png`, `before-split-light-dock.png` in the same folder.

What they show:

1. **A dead row of glyphs.** Thirteen 28 pt icon-only buttons in one strip.
   On a detached HEAD with a clean tree, five of them (Undo, Redo, Stash,
   Pop, Terminal) are pale at 35 %, and the rest are muted grey too. Nothing says
   which actions matter. Fetch and Refresh even share one glyph (the two
   circling arrows), so the strip holds two identical icons.
2. **A red shadow.** `shadow_md` in `t::elevation()` drew a salmon-red glow
   under the pill in both themes. The cause: `theme.json`'s `#0000001a` /
   `#00000073` parse fine (probed: light α 0.10, dark α 0.45). But
   `install_accent` calls `set_tokens`, which nsh applies as a deferred
   `Action::Tokens` *after* the pass that builds the first view, and
   `dock_bar` read `t::elevation()` once, eagerly, in that pass. At that
   moment `theme()` is nsh's default theme, which has no `elevation`, and
   `token()` fell back to `theme().destructive`. Every other surface reads
   its colours inside closures, so they re-resolved once the tokens landed.
   The shadow did not.
3. **Weak edge over content.** `popover` on `background` is #ffffff on
   #ffffff in light and #202024 on #161618 in dark, separated only by the
   `border` hairline (#ededf0 / #252529). Over the graph's lanes and the
   selected row the pill dissolves (light) or reads as a smudge (dark).
4. **Rules as grouping.** Four 1 × 16 pt rules carried the grouping. They
   are lines doing what space should do.

Fixed already on this branch (`src/ui`, `theme.json`): the shadow and the
`elevation` token are gone, `dock_bar` is flat, and `token()` now falls back
to the neutral `muted_foreground`, so a token read too early shows as grey,
never as an alarm red. Its doc comment says to read custom tokens inside
the styling closure. With the shadow gone, the old pill is white on white
with only a faint edge
(`/Users/ben/git/personal/githago/target-dock2/shots/noshadow-history-light-dock.png`).
That shot is why §4.1 moves the pill to `secondary` with an `input` edge.

## 1. Goal

The dock is clearly the place for the repository's actions. It leads with
syncing: **Fetch, Pull and Push are written out**, and the commits waiting
on each side are counted beside them, so it reads at a glance "3 to pull,
2 to push". Undo and Redo sit at its leading end as a pair. The occasional
actions (New branch, Stash, Pop, Open on GitHub) wait one press away in a
**More** menu. The user presses Pull when it shows a count, and Push when it
shows one. They undo from the leading end and reach the rest through More or
the shortcuts they already know.

## 2. How it serves the principles

| Principle | In the dock |
|---|---|
| 1. Clean, light, open, fast | 7 targets instead of 13, grouped by space and not by rules. Nothing dead: Terminal, which had no handler, is not shown until it is built. Every action runs at once; the sync that runs says so in place. |
| 2. Celebrate typography | The primary group is words: "Fetch", "Pull", "Push" in Body (14/20 regular, `foreground`), one step above the muted icon buttons. Words and weight carry the hierarchy, so the sync group needs no glyphs. The count is a number set in medium weight, tabular. It sits on a small accent badge only because accent text on the grey pill fails contrast (§8). |
| 3. Alive in motion | Presses settle, a running sync breathes, counts rise in as they change, and the pill glides to its new width (§7). |
| 4. Content, not chrome | One quiet grey pill, 42 pt tall, no separators and no shadow. Accent appears only where there is something to do: a count badge, or a running sync's tint. With nothing to pull or push the dock is entirely grey. |
| 5. Authentically digital | A flat `secondary` fill with a 1 pt `input` hairline. No shadow, gradient or blur. The edge comes from a real pixel of colour, not from simulated depth. |

## 3. Layout

```
╭──────────────────────────────────────────────────────────────╮
│ (↶)(↷)   Fetch   Pull (3)   Push (2)   (⟳)(⋯) │
╰──────────────────────────────────────────────────────────────╯
  └ undo ┘ 12  └──────── sync ───────┘ 12  └ tools ┘
```

- **Area, place, layers, visibility: unchanged.** Centred over the
  repository's area, `dock::MARGIN` (16) above the window's bottom edge,
  moved left of the side pane's divider or centred over everything by
  `dock::place` (unit tested, unchanged). Above the panes, under the dialog
  and the palette. Not shown over Settings or in the empty window.
  `PointerEvents::BoxNone` outside the pill.
- **Pill.** `dock::H` = 42 pt: a 32 pt button (`size::LG`), `dock::PAD`
  4 pt above and below, and the 1 pt hairline on each side. Height and
  clearance are the same as before (`dock::CLEARANCE` = 58 stays), so the
  panes' end-of-scroll room does not change. Radius `H / 2` (21), fully
  round. Leading and trailing padding are `dock::PAD` (4), so the end
  buttons sit concentric in the pill's round ends: 21 − 4 − 1 = 16, the
  32 pt button's own radius.
- **Groups, in order:**
  1. **Undo, Redo**: two 32 × 32 circular icon buttons, 16 pt glyph
     (`size::GLYPH_TOOL`), 2 pt apart.
  2. **Fetch, Pull, Push**: three text actions, 32 tall, `min-width` 64,
     14 pt horizontal padding, 2 pt apart. A count, when there is one,
     follows the label 6 pt after it.
  3. **Refresh, More**: two 32 × 32 circular icon buttons, 2 pt apart.
     Refresh is the `busy_icon_button` (the reading indicator,
     docs/design/refresh-indicator-and-dismiss.md). More is `Icon::More`.
- **Between groups:** 12 pt of space (`dock::GROUP_GAP`) and no rule.
  `dock_separator` is no longer used and is removed with the old dock.
- **Width.** About 362 pt with no counts (5 + 66 + 12 + 196 + 12 + 66 + 5),
  and about 390 with two one-digit counts (each badge adds 6 + 18 and the
  action outgrows its 64 minimum). That is narrower than the first dock
  (~430), so it fits left of the divider at more window widths.
- **Text alignment.** Labels and count badges are vertically centred on
  the button. The badge's number and the label share a centre line.

New constants in `ui::theme::dock` (the implementer adds them; `H` and
`CLEARANCE` keep their formulas, with `size::LG` replacing `size::MD`):

| Constant | Value | For |
|---|---|---|
| `PAD` | 4 | pill padding round the buttons |
| `BUTTON` | `size::LG` (32) | every dock button's height (and icon buttons' width) |
| `GAP` | 2 | between items of a group |
| `GROUP_GAP` | 12 | between groups |
| `ACTION_MIN_W` | 64 | a text action's least width (Fetch, Pull, Push line up) |
| `ACTION_PX` | 14 | a text action's horizontal padding |
| `COUNT_GAP` | 6 | label to count badge |
| `COUNT_H` | 18 | the count badge's height and least width (radius 9) |
| `COUNT_PX` | 5 | the count badge's horizontal padding |
| `MARGIN` | 16 | unchanged |
| `H` | `BUTTON + 2·PAD + 2` = 42 | unchanged value |
| `CLEARANCE` | `H + MARGIN` = 58 | unchanged value |

## 4. Components

All in `src/ui/controls.rs`. The dock uses no `nsh_base` styling of its
own.

### 4.1 `dock_bar(label, groups)` (changed)

The surface: `secondary` fill, `border_1` in `input`, radius `H/2`,
`PAD` inset, `GROUP_GAP` between its children (the groups),
`AccessibilityRole::Toolbar` named `label`. No shadow.

| Theme | Fill `secondary` | Hairline `input` | Under it `background` |
|---|---|---|---|
| Light | #f2f2f4 | #e6e6ea | #ffffff |
| Dark | #232327 | #2e2e33 | #161618 |

In light the pill reads as a grey stone on white, with a crisp darker edge.
In dark it reads as a lifted grey on near-black, with a lighter edge. Both
stay legible over lanes and over `selection` rows (#eaf0fe / #222a42),
because the pill is opaque and its hairline differs from both.

### 4.2 `dock_icon_button(glyph, label, on_press)` (new; replaces `tool_button` in the dock)

The `icon_frame` geometry at `dock::BUTTON` (32), fully round, glyph 16.
The `busy_icon_button` used for Refresh and the `tool_button_why` used for
Undo and Redo take the same frame. Add an `IconSize::Dock` (32 box, 16
glyph, radius 16, hover `input`) so all three take one path, and keep
`IconSize::Md` for every other caller.

| State | Look |
|---|---|
| Rest | no fill; glyph `muted_foreground` |
| Hover | `input` fill (the `secondary` wash would vanish on the pill), glyph `foreground` |
| Pressed | `input` fill, scale `PRESS_ICON` (0.95), soft settle |
| Focused (keyboard) | `focus_ring`: 2 pt `ring` outline, following the circle |
| Disabled | opacity 0.4, no hover, no press; the tooltip still opens and says why |
| Selected | n/a |
| Busy (Refresh only) | glyph turns as today; under reduced motion it takes `primary` |

### 4.3 `dock_action(label, count, running, disabled, on_press)` (new)

A text action for Fetch, Pull and Push.
`label: &'static str`, `count: impl Fn() -> Option<usize>`,
`running: impl Fn() -> bool`, `disabled: impl Fn() -> bool`.
It is a `base_button` 32 tall, `min_w ACTION_MIN_W`, `px ACTION_PX`, radius
16 (a pill), `flex_row items_center justify_center gap COUNT_GAP`.

- The label is `Type::Body` (14/20 regular), one line, in `foreground`.
- The count, when `Some(n)` with `n > 0`, is a badge: `COUNT_H` (18) tall,
  at least 18 wide, `COUNT_PX` (5) side padding, radius 9, `primary` fill.
  Its number is 12 pt (`text_xs`) `FontWeight::MEDIUM`, `tabular_nums`, in
  `primary_foreground`, written `n`, or `999+` above 999. With `None` or 0
  there is no badge, and no space is kept for one. It is the only solid
  accent in the dock: one flat dot of colour that says "there is something
  here". Accent *text* on the grey pill would fail contrast (§8).

| State | Look |
|---|---|
| Rest | no fill; label `foreground`; count badge `primary` / `primary_foreground` |
| Hover | `input` fill |
| Pressed | `input` fill, scale `PRESS` (0.97), soft settle |
| Focused (keyboard) | `focus_ring` round the pill |
| Disabled | opacity 0.4, no hover, no press; the tooltip opens and says why |
| Running (this sync is the one in flight) | `accent` fill (the accent's quiet tint, #eef2fe / #232a40 for Blue); label stays `foreground` (accent text on the tint fails contrast) and breathes (`motion::breath`); its badge, if any, is unchanged; not pressable (disabled for input, but not dimmed); accessible label "Fetching" / "Pulling" / "Pushing" (`Remote::label`) |
| Selected | n/a |

Why the text is `foreground` and not muted: these are the dock's primary
actions, and muted text was half of what made the first dock read as
disabled. The icon buttons stay muted, which puts them one step below the
words.

### 4.4 The More menu

`dock_icon_button(Icon::More, "More actions", …)` opens a native popup menu
(`popup_menu_at`, anchored at the button's bottom-left as Push's menu is).
It also opens on ⌃↩ and on a right-click. Items, each disabled with its
reason in its words as `push_menu` does (a menu item has no tooltip):

1. **New Branch…** ⇧⌘N. Disabled while busy or while an operation is in
   progress ("New Branch… · finish or abort the merge first").
2. **`stash_label`…** ("Stash 3 Changes…") ⌥⌘S. Disabled as "Nothing to
   Stash" with no changes, and while busy or an operation is in progress.
3. **`pop_label`** ("Pop “WIP login”") ⇧⌥⌘S. Disabled as "No Stashes" with
   none, and while busy or an operation is in progress.
4. separator
5. **Open on GitHub**. As today's GitHub button (`store.browse_github()`).

Open in Terminal is left out until it has a handler. Today it is a disabled
placeholder, which is chrome with no content.

### 4.5 Push's menu: unchanged

Right-click or ⌃↩ on Push opens Push and Force push with lease…, as today.

### 4.6 What goes

`dock_separator`, `tool_button` in the dock, the Fetch glyph on Fetch (the
action is words now, and the circling arrows belong to Refresh alone), the
Branch, Stash, Pop, Terminal and GitHub buttons, the shadow, and the
`elevation` token (both gone already).

## 5. Tokens

No new tokens. Everything is in `theme.json` already:

| Token | Use |
|---|---|
| `secondary` | the pill's fill |
| `input` | the pill's hairline; the hover and press wash of every dock button |
| `foreground` | text actions' labels (a running one's too); icon glyphs on hover |
| `muted_foreground` | icon glyphs at rest |
| `primary` | the count badge's fill; Refresh's glyph while busy under reduced motion |
| `primary_foreground` | the count badge's number |
| `accent` | a running action's fill (the accent's tint) |
| `ring` | focus rings |

Removed: `elevation` (light `#0000001a`, dark `#00000073`). The app has no
shadows now.

Every colour above follows the user's accent where it is an accent role
(`primary`, `accent`, `ring`). Read every one inside a styling closure
(`.bg(move || theme().secondary)`), never once at build time (§0, point 2).

## 6. States

The counts come from HEAD's branch:
`snapshot.local.find(name == head).track` (`git::Track { ahead, behind,
gone }`), read reactively from `store.snapshot`.

| State | Dock |
|---|---|
| Up to date with its upstream | "Fetch  Pull  Push", no counts |
| Behind by 3 | "Pull" with a 3 badge; Push plain |
| Ahead by 2 | "Push" with a 2 badge; Pull plain |
| Diverged | both counts |
| No upstream, upstream gone, or detached HEAD | no counts. Enabled exactly as today (git explains a failed pull or push in the error bar). Push's tooltip keeps "Force push needs an upstream" |
| Counts over 999 | `999+` |
| A remote command running (`remote().running == Some(r)`) | r's action is **Running** (§4.3). The other two are disabled (busy), as today. The word does not change, so the pill does not resize mid-run. The top bar's "· Fetching…" is unchanged |
| Background fetch | nothing in the dock (the top bar says it quietly) |
| Another git command running (`busy`) | Undo, Redo, Fetch, Pull and Push disabled at 0.4. Refresh and More stay enabled (More's items disabled with reasons) |
| An operation in progress (merge, rebase…) | Undo, Redo and Pull disabled; Push disabled during a rebase. Tooltips and menu items say "finish or abort the … first" (unchanged rules, A11) |
| Not loaded yet (first read) | everything disabled but Refresh (turning) and More |
| Nothing to undo / redo | that button disabled at 0.4; tooltip "Nothing to undo (⌘Z)" |
| Error | the error bar as today; Dismiss still hands the focus to Refresh, which is still in the dock |
| Empty window, Settings | no dock (unchanged) |
| Narrow window | `dock::place` as today; the narrower pill means it covers the side pane less often |
| Keyboard focus | 2 pt ring on the focused button; the pill itself takes no focus |

Long text cannot occur: labels are fixed words. Undo's and Stash's
descriptive labels ("Undo commit “Fix it”", "Stash 3 changes") live in
tooltips, accessible names and the More menu, never in the pill.

## 7. Motion inventory

| Change | Tool | Tokens | Reduced motion |
|---|---|---|---|
| Hover on any dock button | transition (colours) | `INSTANT` 120, ease-out | instant |
| Press on an icon button | transition (transform) | scale 0.95, `FAST` 180, `soft()` | no scale; wash only |
| Press on a text action | transition (transform) | scale 0.97, `FAST`, `soft()` | no scale; wash only |
| Enabled ↔ disabled | transition (opacity) | `FAST`, ease-out | instant |
| A sync starts (Rest → Running) | transition (colours) for the fill and ink; a motion (`motion::breath`, opacity 1 ↔ 0.55, 1 s each way) on the label | `FAST` ease-out, then `SLOWER × 2` ease-in-out, infinite | fill and ink change at once; no breath |
| A sync ends | breath stops and the opacity returns to 1 over `FAST`; fill washes out | `FAST`, ease-out | instant |
| A count badge appears or disappears (after a fetch, commit or pull) | `glide(motion::BASE)` for that update (the pill grows or shrinks and stays centred), and the badge enters by fading in from scale `ENTER` (0.97) | glide `BASE` 240 ease-in-out; badge `FAST` 180, ease-out | jumps |
| A count changes value (3 → 5) | the badge's number re-enters with `motion::rise`, keyed by its value | 4 pt, `FAST`, ease-out | instant |
| Refresh reading | `busy_icon_button` spin (unchanged) | half turn `SPIN_HALF_TURN` 450, linear; eases to rest within `BASE` | no turn; glyph `primary` |
| The dock arrives (repository opened, Settings closed) | `motion::rise` (unchanged) | 4 pt, `FAST`, ease-out | instant |
| The dock leaves (Settings opens) | none: Settings covers the window, so an exit would never be seen | | |
| More menu or Push menu opens | none of ours: an AppKit menu, with the system's own appearance | | system |
| Place changes (divider dragged, window resized) | none: it follows the drag 1:1; the guides keep glides for the user's discrete actions | | |
| Focus ring moves | none: the ring is drawn at once (platform convention) | | |

## 8. Keyboard and accessibility

- **Toolbar** `AccessibilityRole::Toolbar`, named "Repository actions"
  (unchanged).
- **Tab order:** after the main content and before a dialog (unchanged).
  Inside the dock: Undo, Redo, Fetch, Pull, Push, Refresh, More.
- **Accessible names** (VoiceOver reads the count, which the eye gets from
  colour and position):
  - Undo / Redo: their descriptive labels as today ("Undo commit “Fix it”",
    "Nothing to undo").
  - Fetch: "Fetch"; while running, "Fetching".
  - Pull: "Pull" or "Pull, 3 commits behind"; while running, "Pulling".
  - Push: "Push" or "Push, 2 commits ahead" ("1 commit"); while running,
    "Pushing".
  - Refresh: "Refresh" / "Refreshing" (unchanged).
  - More: "More actions", with the menu opened by press, Space, Enter, ⌃↩,
    or a right-click.
- **Tooltips** (unchanged words): "Fetch (⇧⌘F)", "Pull (rebase) (⇧⌘P)",
  "Push (⌘P) · right-click for Force push", "Refresh (⌘R)", and "More
  actions" for More. The reasons "· finish or abort the … first" follow while
  disabled.
- **Shortcuts:** all unchanged and all in the menu bar (⌘Z, ⇧⌘Z, ⇧⌘F, ⇧⌘P,
  ⌘P, ⌥⌘P, ⇧⌘N, ⌥⌘S, ⇧⌥⌘S, ⌘R). Open on GitHub has none; it is in More.
  The implementer may also add it to the menu bar's Repository menu.
- **Every action stays reachable:** Undo, Redo, Fetch, Pull, Push and
  Refresh in the dock, menu bar and shortcut; New branch, Stash and Pop in
  More, menu bar and shortcut; Force push in Push's menu, menu bar and ⌥⌘P;
  Open on GitHub in More.
- **Contrast** (computed from `theme.json`, WCAG relative luminance):
  label `foreground` on `secondary` is 15.0:1 in light and 13.3:1 in dark,
  and on a running action's `accent` tint at least 11.9:1. The badge's
  `primary_foreground` on `primary` is at least 4.5:1 for every accent in
  both themes: light Blue is the lowest at 4.5, then Pink 4.6, Teal 4.9,
  Violet 5.3 and Graphite 7.4; dark is 6.2 to 8.8. Accent *text* on
  `secondary` was rejected because light Blue is 4.03:1 and Pink 4.11:1,
  both under 4.5:1 for 14 pt text. Accent text on the tint is 4.03:1 for the
  same reason. Icon glyphs in `muted_foreground` on `secondary` are
  non-text UI (3:1 needed).

## 9. Tests to update (implementer)

- `tests/dock.rs`: the dock holds `Fetch`, `Pull`, `Push`, `Refresh`,
  `More actions`, `Undo…` and `Redo…` once each. `New branch`, `Terminal`
  and `GitHub` are no longer in it. Check that More's menu lists New
  Branch, Stash, Pop and Open on GitHub, if the headless menu API allows it.
  Otherwise check the menu bar's commands. Keep the placement, clearance,
  Fetch-from-bare-remote and Settings checks.
- New: a branch one ahead of its bare remote shows "Push, 1 commit ahead"
  as Push's accessible name, and "Pull, 1 commit behind" after the remote
  moves on and a Fetch.
- `dock::tests` (placement) is unchanged.

## 10. Screenshots the reviewer checks

The implementer adds two debug scenes in `src/shell/scene.rs`.
`dock-counts` sets HEAD's branch to `main` with a `Track { ahead: 2, behind:
3 }` in the snapshot. `dock-running` is `dock-counts` with `remote.running =
Some(Remote::Fetch)`. Shots for every one of `history`, `split`,
`dock-counts` and `dock-running`, in dark and light:

```
CARGO_TARGET_DIR=…/target-dock2 sh scripts/shot.sh /Users/ben/git/personal/open-webui \
  …/target-dock2/shots/after-<scene>-<dark|light>.png <scene> <dark|light>
```

and a crop of the dock in each (`sips -c 90 520 --cropOffset <y> <x>`),
compared with the before crops in §0.

## 11. Acceptance criteria

- [ ] No shadow, glow or tint of red anywhere round the dock, in both themes
      (compare the before crops).
- [ ] The pill is a flat `secondary` fill with a 1 pt `input` edge, clearly
      separated from the history behind it in light (grey on white) and dark
      (lighter grey on near-black).
- [ ] 42 pt tall, fully round ends, end buttons concentric with them.
- [ ] Exactly seven targets, left to right: Undo, Redo, Fetch, Pull, Push,
      Refresh, More. No rules between groups: 12 pt gaps instead.
- [ ] Fetch, Pull and Push are words in 14 pt regular `foreground`, with no
      glyphs, and are equal-width (64) without counts.
- [ ] `dock-counts`: Pull with a 3 badge and Push with a 2 badge: 18 pt round
      `primary` badges with medium `primary_foreground` numbers, centred
      on the labels' line, 6 pt after the word. Nothing else in the dock is
      accent-coloured.
- [ ] `dock-running`: Fetch on the accent tint with its label still in
      `foreground`. Pull and Push dimmed. The pill is the same width as in
      `dock-counts`.
- [ ] Undo and Redo, disabled on a clean open, are visibly dimmed (0.4) and
      are the only dimmed controls in `history`.
- [ ] Only one circling-arrows glyph in the dock (Refresh).
- [ ] The dock still clears the side pane's divider in `split` at 1440 wide,
      and the history's last row scrolls above it.
- [ ] Same look in both themes, apart from the theme's own greys and accent.
- [ ] Hover on a dock button shows the `input` wash (check by hand, or with a
      hover scene if one exists). A keyboard focus ring shows round the pill
      or circle.
- [ ] The More menu lists New Branch…, Stash…, Pop…, and Open on GitHub, with
      disabled items saying why.
- [ ] Under reduced motion (System Settings ▸ Accessibility ▸ Display ▸
      Reduce motion): no breath, no rise, no glide, no press scale; every
      state stays readable.
