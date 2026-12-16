# Settings, the menu bar and ⌘,

docs/quality.md G9, and the menu bar and ⌘, from G8. This is the default set the
user approved.

The display was locked while this brief was written. It is based on the code,
`docs/screenshot.png` and `docs/diff.png`. Section 8 lists what to check on
screen once screenshots are possible again.

## 1. Goal

Settings is one quiet page where the user sets how githago looks (light, dark
or system, and an accent), which repositories it keeps open, how it pulls and
fetches, and whether GitHub is signed in. Every change applies the moment it is
made and is remembered between launches. A real macOS menu bar makes each
command reachable from the menus, with its shortcut shown.

What the user does:

- Presses ⌘, (or githago ▸ Settings…, or Settings at the bottom of the rail).
  Settings takes the place of the repository, to the right of the tabs.
- Picks Light, Dark or System. The window changes at once, with no restart.
  Picks an accent swatch, and the accent changes everywhere at once: buttons,
  focus rings, the selection, the current-branch dot and switches.
- Reviews the open repositories, reveals one in Finder, removes one, or opens
  another. Chooses whether the tabs come back at launch.
- Chooses how Pull works (Fast-forward only, Merge or Rebase), and whether the
  shown repository is fetched in the background every 5, 15 or 30 minutes.
  Sees which git githago runs.
- Sees whether `gh` is signed in, and as whom. If not, copies the one command
  to run in Terminal and presses Check again.
- Leaves with Escape, ⌘W, the close button, or a press on any repository tab.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | One centred column, 560 pt wide. Four sections and nine settings in total, with no cards, no boxes and no rules between rows. Space does the grouping: 4, 8, 24 and 40 pt as the relationships widen. Every control takes effect when it is changed. There is no Save button, no "Saved" toast and no restart. The only waits are the git version and `gh auth status`, read off the engine thread. They show "Checking…" only after `REVEAL_DELAY`, so a fast answer never flashes it. |
| **Celebrate typography** | The ramp carries the hierarchy. **Hero** 24 light is the page name. **Title** 18 light names each section. **Heading** 14 medium names a setting. **Meta** 12 muted explains it. **Body** 14 shows values. **Mono** 12 shows commands and paths. No section has an icon or a box. Only the three appearance segments carry glyphs, and those are glyphs a user recognises (sun, moon, laptop). |
| **Alive in motion** | Settings cross-fades in, and its four sections rise as a short wave. The appearance and fetch choices use one sliding fill. A switch's thumb glides. A radio's dot grows in. The rail's selection hands over from the tab to Settings. A removed repository's row leaves and the list glides closed. A copied command's glyph swaps to a check. All of it is instant under reduced motion (section 7). |
| **Content, not chrome** | The page has no toolbar. Its title bar band holds one close button. The settings are the content: real paths, the real git version, the real signed-in login. The repository stays mounted under Settings, so leaving returns the user to exactly where they were. |
| **Authentically digital** | Flat fills only. A swatch is a flat disc of its colour. A switch is a flat track and a flat thumb, with no shadow; the thumb is told apart by its fill, not by depth. A selected radio is a filled disc with a dot. The accent palette is in `theme.json`, five flat colours with light and dark values. |

---

## 2. Layout

> **Since then: Settings is in pages.** The one long column became two:
> a 200 pt list of pages on the leading side (eyebrow SETTINGS, then
> Appearance, Repositories, Git and GitHub rows, each a glyph and a name,
> `controls::page_list`) and the chosen page beside it, one at a time
> (`controls::settings_page`: the page's title in Hero, a region named by
> it, then its settings). The four sections below are now the four pages;
> their settings are unchanged. One `rail_selection` fill slides to the
> chosen row (`motion::BASE`); the page cross-fades in (`motion::fade`,
> FAST), instant under reduced motion. The page shown is kept in
> `Prefs::page` for the session, and ⌘, opens it with the keyboard on its
> row: ↑ and ↓ move between pages (stopping at the ends), Tab goes into
> the page. ⌘1 … ⌘9 stay the repository tabs'. The list is a `tablist`
> ("Settings pages") of `tab`s with their selected state.

Points throughout, with the window at 1440 × 900. The rail stays at 184 pt. The
content area (1256 pt) shows **either** the repository **or** Settings.

### 2.1 Where it sits

- **The content area** (`shell::window`, right of the rail) holds two layers:
  - The repository view, which stays mounted while Settings is shown. It is
    hidden (`Styled::hidden`), out of the accessibility tree, and takes no
    pointer or keys. Its scroll, diff and selection survive, just as the
    history stays mounted under the diff today.
  - The Settings page, filling the content area on `background`.
- **No repository open:** Settings sits over the empty window in the same way.
  Closing Settings shows the empty window again.
- **State:** a `Settings` context made at the root holds the values (section
  9) and `shown: Signal<bool>`. The workspace's `active` tab is unchanged
  while Settings is shown.

### 2.2 The page

```
┌ rail 184 ┬───────────────────────── content 1256 ─────────────────────────┐
│          │ band 52 (window drag)                                     [×]  │ ← MD close, 12 from trailing edge
│ REPOS    │            ┌──────── column 560, centred ────────┐             │
│  tabs…   │            │ Settings                    (Hero)  │  8 below band
│          │            │                                     │  32
│          │            │ Appearance                 (Title)  │
│          │            │                                     │  16
│          │            │ [☀ Light][☾ Dark][▭ System]  choice │
│          │            │                                     │  24
│          │            │ Accent                              │
│          │            │ ● ● ● ● ●                  swatches │
│          │            │                                     │  40
│          │            │ Repositories               (Title)  │
│          │            │ …                                   │
│ + Open…  │            └─────────────────────────────────────┘             │
│ ⚙ Settings│                                                    scrollbar → │
└──────────┴────────────────────────────────────────────────────────────────┘
```

- **Band:** 52 tall (`TOOLBAR_H`), `background`, `window_drag(true)`, with no
  hairline. It holds one control: the close button, an MD icon button
  (`tool_button(Icon::Close, "Close settings", …)`, 28 square with a 16 pt
  glyph). It sits 12 pt from the content area's trailing edge, the same spine
  as the toolbar's Search, centred on the band. Its tooltip is
  `Close settings (Esc)`.
- **Scroll:** one `scroll()` below the band, filling the rest of the content
  area. Its scrollbar sits at the content area's trailing edge. The scroll view
  is not padded; its content is.
- **Column:** `w_full`, `max_w(560)`, centred (`mx_auto`), with `px_8`
  (32) so the column keeps 32 pt of air when the window is narrow. The top is
  `pt_2` (8 below the band) and the bottom `pb_12` (48). Every heading, label,
  description, control and list row in the column starts on **one leading
  spine**, the column's leading edge. Its trailing spine is the column's
  trailing edge (the repository rows' buttons end there).
- **Window narrower than 560 + 64:** the column takes the content area minus
  32 on each side. Nothing wraps sideways: rows truncate paths, and choices
  stay one row. The four auto-fetch segments are about 300 pt wide in total,
  and the column's minimum is 352 at the narrowest content area of 536 pt.

### 2.3 Vertical rhythm, one scale

| Between | Gap | Why |
|---|---|---|
| Setting label (Heading) → its description (Meta) | 4 (`gap_1`) | parts of one control |
| Description (or label) → the control | 8 (`gap_2`) | closely related |
| Control → its status line (Meta) | 8 | closely related |
| Setting → next setting in a section | 24 (`gap_6`) | separate groups |
| Section title (Title) → first setting | 16 (`gap_4`) | the section's own group |
| Section → next section | 40 (`gap_10`) | separate sections, one step past 32 so the page reads open; the Title above each also separates |
| Page title (Hero) → first section | 32 (`gap_8`) | major boundary |

These come from one owner, the `ui` form controls in section 3. Feature code
writes none of them.

### 2.4 The sections, top to bottom

> **Since then: the accent is per repository.** Item 2 of Appearance below,
> the one global Accent of five swatches, is gone. Each repository has its
> own accent, one of ten, picked in Settings ▸ Repositories (Auto, which is
> the colour its name gives, or a swatch), and the app's accent and the
> sidebar's wash follow the repository shown. A saved global `accent` is
> ignored and dropped on the next save. See
> `docs/design/repo-accent-and-sidebar-width.md`.

**Appearance** (Title)

1. **Light, Dark or System**: a `choice` of three segments (MD, 28), `Sun`
   *Light*, `Moon` *Dark*, `Laptop` *System*, directly under the section
   title. It has no Heading of its own, because "Appearance" would only repeat
   the section, and no description, because the labels say it all. The group
   takes the section's name, "Appearance", for screen readers. The default is
   *System*.
2. **Accent** (Heading). The control is a row of five `swatch` radios, 12 pt
   apart (`gap_3`): Blue (the default, today's `primary`), Violet, Pink, Teal
   and Graphite. Below them is one Meta line naming the chosen one ("Blue").
   A colour must not be the only cue, and the name is the label screen readers
   also hear.

**Repositories** (Title)

3. **Open repositories** (Heading). Meta: "Removing one closes its tab. The
   folder stays where it is." This line is there because it changes the
   decision (section 5 of the guide: say the scope).
   - **List**, full column width, one `repository_row` per open tab in tab
     order, with no gap and no dividers between rows. Each row is 44 tall
     (the rail tab's `TAB_H`):
     - The monogram (24, as in the rail), then 8 pt.
     - Two lines 2 pt apart, flexing: the name in Body, and the path in Mono
       12 muted, with the home folder written `~`. The path truncates at its
       end and is selectable. The name is already the leaf, so cutting the
       end is safe.
     - Two Ghost SM buttons (24 tall), 4 pt apart and always visible, ending
       on the trailing spine: **Reveal in Finder** and **Remove**. Their
       accessible names add the repository: "Reveal open-webui in Finder" and
       "Remove open-webui".
     - The row itself is not pressable, so it has no hover and no press.
   - 8 pt below the list: **Open repository…**, a Default MD button. The
     ellipsis is there because it opens the folder picker.
4. **Reopen repositories at launch** (a `switch`, on by default). Meta beside
   it: "Opens the tabs you had when githago last quit." When it is off, githago
   opens only the repository it was started in (its argument or working
   directory), or the empty window.

**Git** (Title)

5. **Pull** (Heading). A vertical `radio` group, 12 pt between radios. Each
   radio has its label in Body and its explanation in Meta, starting on the
   label's leading edge, 24 pt past the spine (16 indicator + 8):
   - **Fast-forward only** (the default, as today): "Moves your branch
     forward only. Stops if it has commits the remote doesn't."
   - **Merge**: "Joins in the remote's commits with a merge commit when both
     sides have new work."
   - **Rebase**: "Replays your commits on top of the remote's."
6. **Fetch automatically** (Heading). Meta: "Fetches the shown repository in
   the background. Skipped while another git command runs." The control is a
   `choice` of four text-only segments: *Off* (the default), *5 min*,
   *15 min*, *30 min*. Below it, while a value other than Off is chosen, there
   is a **status line** in Meta about the shown repository:
   - `open-webui · Last fetched 4 minutes ago`. This is relative time, updated
     once a minute with no motion. It counts any successful fetch, the user's
     or the background's.
   - `open-webui · Not fetched yet`.
   - `open-webui · Couldn't fetch: <git's first line>`, after a failed
     background fetch. A 12 pt `Alert` glyph in `destructive` leads it, and
     the words carry the meaning. It clears on the next successful fetch.
   - `No repository shown`, when no tab is open.
7. **Git** (Heading). A value, not a control: Body `git version 2.47.1`, then
   in Mono muted, selectable, `/usr/bin/git` (the path githago runs).

**GitHub** (Title)

8. **Account** (Heading). One of these:
   - **Signed in:** for each host `gh auth status` reports, one 28 tall line:
     an avatar of the login's initials (`avatar`, 20, `Tone::Tint`), 8 pt, the
     login in Body medium, then in Meta "github.com". The host
     that is not github.com shows its own name. Below, Meta: "githago uses
     the GitHub CLI's sign-in. It never sees a token."
   - **Not signed in:** Body "Not signed in". Meta: "Pull requests and issues
     come from the GitHub CLI. Run this in Terminal, then check again." Then
     a `command_line("gh auth login")` and, 8 pt after it on the same row, a
     Ghost SM **Check again**.
   - **gh not installed:** Body "GitHub CLI not installed". Meta: "Install
     it, then sign in." Then `command_line("brew install gh")` and Check
     again.
   - **Sign-in no longer valid** (gh reports a failed or expired token for an
     account): Body "Sign-in for <login> has expired". Then
     `command_line("gh auth login")` and Check again.

   Nothing is typed into githago, and no token is read or shown.

### 2.5 The rail

The rail gains one row and changes no geometry:

- **Settings**, a new `rail_item`, sits below **Open repository** with 2 pt
  between them (the tabs' `TAB_GAP`). `mb_3` moves from Open repository to
  Settings, so the pair keeps the 12 pt bottom inset. It is 36 tall, `mx_2`,
  `px_2`, with a 24 square `secondary` well holding the 14 pt `Settings`
  glyph, 8 pt, then the Body label "Settings". This is the same geometry as
  Open repository today, which moves onto `rail_item` with no visible change.
- **While Settings is shown:**
  - The tabs' selection fill fades out (it does not slide; Settings is not in
    the tab list).
  - The active tab's name drops from medium to regular, and its `selected`
    state is false.
  - The Settings row takes the `rail_selection` fill and a medium label, the
    same look as a selected tab.
- A press on any tab closes Settings and shows that tab, the active one
  included.

---

## 3. Components

### 3.1 Existing controls used

| Control | Where |
|---|---|
| `tool_button` (MD icon button), `with_hint` | Close in the band |
| `button(…, Variant::Ghost, Size::Sm, …)` | Reveal in Finder, Remove, Check again |
| `button(…, Variant::Default, Size::Md, …)` | Open repository… |
| `icon_button` (SM) | the Copy inside `command_line` |
| `monogram`, `avatar` (`Tone::Tint`) | repository rows, GitHub account |
| `after_delay` | "Checking…" for git and gh |
| `glide(motion::BASE)` | a repository row removed |
| `Type::{Hero, Title, Heading, Body, Meta, Mono}` | all text |
| `icon(Icon::Alert, 12)` | the failed-fetch note |
| `Icon::Settings`, `Icon::Laptop`, `Icon::Close`, `Icon::Copy`, `Icon::Check`, **`Icon::Sun`**, **`Icon::Moon`** | Sun and Moon were added with this brief |

### 3.2 New controls (to add to `src/ui/controls.rs` before the page)

Every one takes its look from tokens and its size from `ui::theme::size`. It
takes only layout from its caller. Under reduced motion, every transition
below has duration 0.

#### `settings_section(title, children) -> View`

- Title in `Type::Title`, `role(Header)`, then children with `gap_6` (24)
  between them and 16 below the title. `settings_page` places sections 40
  apart.

#### `setting(label, description: Option<…>, control) -> View`

- Label in `Type::Heading` (foreground), the description in `Type::Meta` 4 pt
  under it, then the control 8 pt under that.
- The label names the control for screen readers: the caller's control takes
  `accessibility_label(label)` (a radio group or choice takes it as its group
  label).

#### `choice(options: &[(Option<Icon>, &'static str)], selected: Fn() -> usize, on_change: Fn(usize), label) -> View`

A segmented choice of a few options. It is built on `nsh_base::radio_group` and
`radio`, so the keyboard and roles are the platform's: one Tab stop, arrows move
and choose.

| State | Look |
|---|---|
| Rest | Segments MD: 28 tall, `px_3` (12), `gap_1p5` (6) between a 14 pt glyph and `text_sm` regular. Segments are 2 pt apart. The container has no fill. Unselected text and glyph are `muted_foreground` |
| Selected | **One** `secondary` fill, `radius::md()`, behind the chosen segment. Its x and width are animated values that slide to the chosen segment (redesign row 11). The chosen segment's text and glyph are `foreground`, with **no weight change**, so widths never shift |
| Hover | text and glyph `foreground` (`INSTANT`). An unselected segment also gets a `muted` wash under the pointer. It is weaker than the selected `secondary` fill in both appearances |
| Pressed | the segment's content scales `PRESS` 0.97 (`FAST`, `soft()`). The fill under it deepens to `input` |
| Focused | `focus_ring` (2 pt `ring`) around the focused segment, `radius::md()` |
| Disabled | 0.35 opacity, no hover or press |
| Accessibility | `Radiogroup` named by its label ("Appearance", "Fetch automatically"). Each segment is a `Radio` named by its text, with `checked` exposed |

The existing `segment` (diff and changes headers) stays as it is.

#### `swatch(accent: Accent, selected: Fn() -> bool, on_choose)` inside a `radio_group`

| State | Look |
|---|---|
| Rest | a 20 pt disc (`rounded_full`) filled with `Accent::swatch()`. Its hit area is 28 (`hit_slop(4)`) |
| Hover | a 2 pt `input` outline, offset 2 (a flat ring, not a shadow), `INSTANT` |
| Pressed | scale 0.9, `FAST`, `soft()` |
| Selected | a 12 pt `Check` glyph in `Accent::swatch_foreground()`, centred. It grows in from 0.6 and fades (`BASE`, ease-out). Selection is never colour alone |
| Focused | `focus_ring` with offset 2. It uses `ring` (the current accent), which is distinct from hover's grey `input` ring |
| Disabled | 0.35 opacity (not used now) |
| Accessibility | `Radio` named by `Accent::name()` ("Teal"), `checked` exposed. The group is named "Accent" |

#### `switch(label, description, on: Fn() -> bool, on_change)`

Built on `nsh_base::switch`. The track comes first, then the label, so the
control sits on the leading spine.

| State | Look |
|---|---|
| Rest, off | track 28 × 16, `rounded_full`, `input` fill, padding 2. Thumb 12, `rounded_full`, `muted_foreground` fill, at the start. A flat thumb with no shadow: it is told apart by its fill |
| Rest, on | track `primary`, thumb `primary_foreground`, moved 12 pt to the end |
| Hover | off: the thumb takes `foreground`. On: the track takes `primary` at 0.9, as the Primary button. `INSTANT` |
| Pressed | the thumb scales 0.85 (`FAST`, `soft()`) |
| Focused | `focus_ring` around the track, `rounded_full` |
| Disabled | 0.35 opacity, no hover or press |
| Label | 12 pt after the track (`gap_3`). Heading label, with the Meta description 4 pt under it. The track is centred on the label's first line (20 pt line box) |
| Accessibility | `Switch` role, named by the label, with its value exposed |

#### `radio(label, description, checked, on_change)` inside a `radio_group` (vertical)

| State | Look |
|---|---|
| Rest | a 16 pt disc, `input` fill, centred on the label's first line. Then 8 pt and the label in Body. The description in Meta sits under the label on the label's leading edge |
| Checked | the disc takes `primary`, with a 6 pt `primary_foreground` dot centred. The dot grows from 0 (`FAST`, ease-out) |
| Hover | the disc fill becomes `muted_foreground` at 0.35 opacity (unchecked) or `primary` at 0.9 (checked), `INSTANT` |
| Pressed | the disc scales `PRESS_ICON` 0.95, `soft()` |
| Focused | `focus_ring` around the whole radio (disc and texts), `radius::sm()`, offset 2 |
| Disabled | 0.35 opacity |
| Accessibility | `Radio` named by its label. The description is its hint (`accessibility_hint`). The group is named "Pull" |

#### `command_line(command: &'static str)`

A command to run in Terminal, with Copy.

| State | Look |
|---|---|
| Rest | inline (`self_start`), 28 tall, `secondary` fill, `radius::md()`, `pl_2` (8). The command in `Type::Mono` in `foreground` (not muted, because it is the content), selectable. Then 4 pt and an SM `icon_button(Icon::Copy, "Copy command", …)`, inset 2 from the trailing end |
| Copy hover, press, focus | `icon_button`'s own |
| Copied | the glyph swaps Copy → Check (shrink to 0.6 and fade out, then the new glyph grows in; `BASE`). The label and tooltip become "Copied". After 1.5 s it swaps back |
| Accessibility | group label "Command: gh auth login". Copy is named "Copy command" |

#### `rail_item(glyph, label, selected: Fn() -> bool, on_press) -> ButtonElement`

The rail's footer rows (Open repository, Settings). It replaces the
hand-styled button in `rail.rs`.

| State | Look |
|---|---|
| Rest | 36 tall, `mx_2`, `px_2`, `radius::md()`, `gap_2`. A 24 square `secondary` well with a 14 pt glyph, then a Body label in `muted_foreground` |
| Hover | `secondary` fill, text `foreground` (`INSTANT`) |
| Pressed | fill `sidebar_accent`, no scale (a row) |
| Focused | `focus_ring` |
| Selected | `rail_selection` fill (washes in `FAST`), label `foreground` medium |
| Disabled | 0.35 opacity (not used) |
| Accessibility | `Button` named by its label. `selected` is exposed for Settings |

#### `repository_row(name, path, actions)`

Geometry as in 2.4. It is not pressable. Its trailing actions are ordinary
buttons in tab order. Accessible name: `<name>, <full path>`.

---

## 4. Tokens

### 4.1 Existing tokens used

`background`, `foreground`, `muted_foreground`, `secondary`, `muted`, `input`,
`sidebar_accent`, `rail`, `rail_selection` (`t::rail_selection`), `primary`,
`primary_foreground`, `ring`, `destructive` (the failed-fetch glyph only),
radius `sm` and `md`, `size::{SM, MD, GLYPH_SM, GLYPH_TOOL}`,
`TOOLBAR_H`, and every motion token in `ui::theme::motion`.

### 4.2 New tokens, already added with this brief

**Accent palette** in `theme.json`. There are four keys per accent, in both
`light` and `dark`. `ui::theme::install_accent(accent)` copies the chosen
accent's keys into the roles it drives (`ACCENT_ROLES`): `primary` and `ring`
from `accent-<name>`, `primary-foreground` from `-foreground`, `selection` from
`-selection`, and `accent` from `-tint`. `install()` keeps working and installs
Blue, whose values are exactly today's, so the default look does not change. A
unit test in `src/ui/theme.rs` checks every key of every accent in both
appearances.

| Accent | light `accent-*` / `-foreground` / `-selection` / `-tint` | dark |
|---|---|---|
| Blue (default) | `#3b6cf6` / `#ffffff` / `#eaf0fe` / `#eef2fe` | `#6e8ff7` / `#0f1220` / `#222a42` / `#232a40` |
| Violet | `#7650e0` / `#ffffff` / `#f0ebfd` / `#f3effe` | `#a28af6` / `#140f24` / `#2c2545` / `#2a2440` |
| Pink | `#cc3d84` / `#ffffff` / `#fbe9f2` / `#fcedf4` | `#ec7cb5` / `#250d1a` / `#3d2132` / `#38202e` |
| Teal | `#0b7f76` / `#ffffff` / `#e2f3f1` / `#e8f6f4` | `#3ec2b3` / `#04201c` / `#173431` / `#18302d` |
| Graphite | `#55555e` / `#ffffff` / `#e9e9ee` / `#efeff2` | `#b4b4bd` / `#161618` / `#2e2e34` / `#2a2a2f` |

Contrast was computed with the WCAG formula:

| Pair | Lowest | Notes |
|---|---|---|
| `primary-foreground` on `primary` (button labels) | 4.50 | Blue light, today's value; the others are 4.60–8.78 |
| `primary` on `background` (focus rings, the dot, the `· Fetching…` text) | 4.50 | Blue light; the others are 4.60–8.78 |
| `foreground` on `selection` | 11.3 | |
| `selection` against `muted` (selected versus hover) | 1.05 | Blue light, today's; every other accent is at least as distinct (1.07–1.23) |

The accents avoid the status hues: there is no green (`added`), amber
(`modified`) or red (`destructive`).

**`Icon::Sun` and `Icon::Moon`**: line glyphs on the 24 grid, at the set's
2 stroke.

No other token is needed. The `command_line` fill is `secondary`. The hover
rings use `input`. The swatches read `Accent::swatch()`. No raw colour appears
outside `theme.json`.

---

## 5. States

| State | What shows |
|---|---|
| **First open** | Every value is already in memory, so the page renders complete at once, with no skeleton. Two values are read off the engine thread when Settings opens: the git version and `gh auth status`. Each shows "Checking…" (Meta), after `REVEAL_DELAY`, in place of its value. They resolve independently. |
| **Loading after Check again** | The GitHub value keeps its last content, dimmed to 0.55 (as a loading button keeps its size). Check again is disabled until the answer comes. Then the value cross-fades. |
| **Empty: no repositories** | Under "Open repositories": Meta "No repositories open." on the spine, then Open repository…. The switch still works. |
| **Empty: auto-fetch with no tab** | Status line `No repository shown`. |
| **Error: git missing** | Git value: Body "Git wasn't found" in `foreground`, then the Meta "githago runs the git on your PATH. Install Xcode's command line tools:" and `command_line("xcode-select --install")`. |
| **Error: settings.json broken** | It falls back to the defaults, and the broken file is kept as `settings.json.bak`. Settings shows one Meta line under the page title: "Your settings file couldn't be read, so defaults are in use. The old file is saved as settings.json.bak." It stays until a setting is changed, which writes a good file. No error bar. |
| **Error: saving fails** | The control keeps the user's value for this run, and the same Meta line spot says "Couldn't save settings: <reason>." It clears on the next good save. |
| **Error: background fetch failed** | Settings: the status line in 2.4 #6. Main window: the toolbar's branch line shows `· Couldn't fetch` in **`muted_foreground`** (not the accent, not the error bar), with a tooltip of git's message. It clears on the next successful fetch or when the user starts a remote command. |
| **Background fetch running** | The toolbar's branch line shows `· Fetching…` in **`muted_foreground`**. The user's Fetch shows it in `primary`; the quiet colour says nobody asked for this one. Fetch, Pull and Push are disabled, as during any busy operation, so the disabled buttons have a visible reason. |
| **Long text** | Paths truncate at the end (selectable, full path in the accessible name and a tooltip). Long repository names truncate, and the buttons never shrink. A long login truncates. Git's failure line truncates to one line, with the full message in a tooltip. Descriptions wrap: they are sentences. |
| **Many items** | Twenty or more repositories make the list long and the page scrolls. The list has no inner scroll. Many gh hosts give one line each. |
| **Larger text** | Rows grow from their minimum heights (44 and 28 are minimums, not fixed). The column keeps its 560 maximum, and descriptions wrap. |
| **Keyboard focus** | The first control (the Appearance choice) takes focus when Settings opens. Focus rings follow section 3. Leaving returns focus to what had it before (section 6). |
| **Reduced motion** | Every change is instant (section 7). |

---

## 6. Keyboard and accessibility

### 6.1 Shortcuts and the menu bar

Shortcuts are set once in `set_application_menu`, so they appear in the menus.
`on_key` bindings that duplicate a menu shortcut are removed, so each key has
one owner. Menu labels are in title case, the macOS convention. In-window text
stays in sentence case.

| Menu | Item | Keys | Enabled when |
|---|---|---|---|
| **githago** | About githago (`MenuRole::About`) | | always |
| | — | | |
| | Settings… | ⌘, | always. While Settings is shown, it brings focus back to Settings' first control |
| | — | | |
| | Hide githago, Hide Others, Show All (roles) | ⌘H, ⌥⌘H | always |
| | — | | |
| | Quit githago (`MenuRole::Quit`) | ⌘Q | always |
| **File** | Open Repository… | ⌘O | always. In Settings, the new tab appears in the list and Settings stays |
| | — | | |
| | Close Repository | ⌘W | a tab is open. **While Settings is shown the item reads "Close Settings"** and closes it |
| **Edit** | Undo / Redo | ⌘Z / ⇧⌘Z | While a text field is being edited, they act on the field (labels "Undo" / "Redo"). Otherwise they run githago's Undo and Redo, labelled `store.undo_label()` / `redo_label()` ("Undo commit “Fix it”"), and are disabled with nothing to undo or while busy |
| | — | | |
| | Cut, Copy, Paste, Select All (roles) | ⌘X ⌘C ⌘V ⌘A | the platform's |
| **View** | Refresh | ⌘R | a repository is shown and Settings is not |
| **Repository** | Fetch | ⇧⌘F | a repository is shown, Settings is not, and it is not busy |
| | Pull | ⇧⌘P | as Fetch |
| | Push | ⌘P | as Fetch |
| **Window** | Minimize, Zoom, Enter Full Screen (roles) | ⌘M, ⌃⌘F | the platform's |
| | — | | |
| | then ⌘1 … ⌘9 as "Show <repository>" items | ⌘1 … ⌘9 | one per open tab, the shown one checked |
| **Help** | Git Documentation (opens git-scm.com/docs), GitHub CLI Manual (opens cli.github.com/manual) | | always |

The menu is set in an `effect`, so labels and enabled states follow the
signals: the undo label, busy, Settings shown, and the tab list. The toolbar's
tooltips gain the new keys: `Fetch (⇧⌘F)`, `Pull (⇧⌘P)`, and `Push (⌘P)`.
Pull's tooltip and menu label also say the strategy when it is not the
default: `Pull (merge)` or `Pull (rebase)`. The result of the button is then
predictable from the button.

Inside Settings:

| Keys | Action |
|---|---|
| Escape | close Settings. Settings owns Escape while shown; the repository's Escape chain does not run |
| ⌘W | close Settings (through the File menu) |
| ⌘1 … ⌘9, a press on a tab | close Settings and show that tab |
| Tab / ⇧Tab | move through the controls in visual order |
| Arrows | within a choice, the swatches or the Pull radios (each group is one Tab stop) |
| Space / Return | toggle the switch, press a button |

While Settings is shown, the hidden repository's keys (Escape, ⌘Z, ↑↓, ⌘⌥F,
and so on) do nothing. Each handler checks `settings.shown` first.

### 6.2 Tab order

1. Rail tabs, Open repository, Settings (as today, plus Settings).
2. Close settings (the band).
3. Appearance choice (one stop), then the Accent swatches (one stop).
4. For each repository row, Reveal in Finder then Remove. Then Open
   repository…, then the Reopen switch.
5. The Pull radios (one stop), then the Fetch automatically choice (one stop).
6. Git: the Copy in `command_line`, only when git is missing.
7. GitHub: the Copy in `command_line`, then Check again (when shown).

Opening Settings moves focus to 3, the Appearance choice. Closing it returns
focus to the element focused before opening, if it still exists, else to the
rail's Settings row. Removing a repository moves focus to the next row's
Remove, else the previous row's, else Open repository….

### 6.3 Accessible names and roles

| Element | Role and name |
|---|---|
| Page | `Group` labelled "Settings". The Hero is `Header` |
| Section titles | `Header`: "Appearance", "Repositories", "Git", "GitHub" |
| Appearance | `Radiogroup` "Appearance", radios "Light", "Dark", "System" |
| Accent | `Radiogroup` "Accent", radios "Blue" … "Graphite" |
| Repository row | "open-webui, /Users/…/open-webui", with buttons "Reveal open-webui in Finder" and "Remove open-webui" |
| Reopen | `Switch` "Reopen repositories at launch", on or off |
| Pull | `Radiogroup` "Pull", radios "Fast-forward only", "Merge", "Rebase", each with its description as the hint |
| Fetch | `Radiogroup` "Fetch automatically", radios "Off", "5 minutes", "15 minutes", "30 minutes" (spelt out for the screen reader) |
| Fetch status | plain text. A failed one is announced once, politely (`Alert` role only when it first appears while Settings is shown) |
| Git value | "Git version 2.47.1, /usr/bin/git" |
| GitHub | "Signed in to github.com as octocat", or "Not signed in to GitHub", plus the command group and "Check again" |
| Close | `Button` "Close settings" |
| Rail row | `Button` "Settings", `selected` while shown |

### 6.4 Test selectors (for the headless tests)

`label:Settings` (the rail row), `label:Close settings`,
`role:radio[Dark]`, `role:radio[System]`, `role:radio[Teal]`,
`role:radio[Rebase]`, `role:radio[5 minutes]`,
`role:switch[Reopen repositories at launch]`, `label:Remove <name>`,
`label:Reveal <name> in Finder`, `text:Open repository…`, `text:Check again`.
Unchanged: `label:Open repository`, `label:Close repository`, `label:Refresh`.

---

## 7. Motion inventory

The tools and tokens are those of `ui::theme::motion`. **Reduced motion: every
line is instant**, unless its row says otherwise. Leaving is faster than
entering. Every motion is created once, in its component body.

| # | Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|---|
| 1 | Hover: every button, segment, swatch, switch, radio, rail row | `transition_colors` (the swatch's ring: `transition_colors` on the outline colour) | `INSTANT`, ease-out | instant |
| 2 | Press: buttons and segments | scale `PRESS` 0.97 plus a deeper fill | `FAST`, `soft()` | fill only |
| 3 | Press: icon buttons, radio disc | scale `PRESS_ICON` 0.95 | `FAST`, `soft()` | fill only |
| 4 | Press: swatch | scale 0.9 | `FAST`, `soft()` | none |
| 5 | Press: switch thumb | scale 0.85 | `FAST`, `soft()` | none |
| 6 | Press: rail rows | the fill deepens to `sidebar_accent`, no scale | `INSTANT` | instant |
| 7 | Focus ring | none: it must be immediate | — | — |
| 8 | **Settings opens** | The page enters via `motion().entering(motion::fade())`, as a tab switch does (sibling destinations cross-fade, they do not slide). Its four sections then rise as a wave: opacity 0 → 1, y `RISE` 4 → 0, `STAGGER` 40 ms apart. The wave plays once per opening | page `FAST` ease-out; sections `FAST` each, ease-out | page and sections appear at once |
| 9 | **Settings closes** (Escape, ⌘W, ×, a tab) | The page plays `motion::exit(FAST, EaseIn, opacity → 0)`, then unmounts. The repository below is already mounted, so it is simply there, with no re-entry flash | `FAST`, ease-in | closes at once |
| 10 | **Rail selection hands over** | The tabs' fill fades out (`transition_opacity` on the fill view). The Settings row's `rail_selection` fill washes in. On close, the reverse. The two do not slide into each other, because they are in different containers (the scroll and the footer) | `FAST`, ease-out | instant |
| 11 | **Appearance or fetch choice changes** | One `secondary` fill. Its x and width are animated values (`timing`) moving to the chosen segment. The text colours cross over with `transition_colors` | `BASE`, ease-in-out; text `INSTANT` | the fill jumps |
| 12 | **Appearance applied** | `set_color_scheme`: the platform redraws in the new appearance. There is **no cross-fade** of the window: nsh has no window snapshot to fade from, and macOS's own appearance switch is instant too. Controls whose colours already transition cross over in `INSTANT` | — | instant |
| 13 | **Accent chosen** | The swatch's check grows in (scale 0.6 → 1 and opacity, `BASE` ease-out) and the old one's fades (`FAST` ease-in). `install_accent` swaps the tokens: every control with `transition_colors` crosses to the new accent in `INSTANT`; others change at once. The Meta name below fades in rising `RISE` | check `BASE` / `FAST`; name `FAST` | check and name instant |
| 14 | **Switch toggled** | The thumb's `translate_x` 0 ↔ 12 with `transition_transform`, and the track colour with `transition_colors` | `FAST`, `soft()` | instant |
| 15 | **Radio chosen** (Pull) | The new disc's dot scales 0 → 1. The old disc's fill and dot fade (`transition_colors`) | `FAST`, ease-out | instant |
| 16 | **Repository removed** | `glide(BASE)` before the update: the row goes and the rows below glide up. The rail's tab leaves the same way (it is the same update) | `BASE`, ease-in-out | jumps |
| 17 | **Repository added** (Open repository…) | `glide(BASE)`. The new row enters with `motion::rise()` | `BASE`; row `FAST` ease-out | instant |
| 18 | **Copy → Copied** | Glyph swap: Copy shrinks to 0.6 and fades out, Check grows in. It swaps back after 1.5 s | `BASE` | swaps at once |
| 19 | **"Checking…" → value** (git, gh) | "Checking…" only after `REVEAL_DELAY`. The value enters with `motion::fade()`; on Check again, the old value cross-fades to the new | `FAST`, ease-out | at once |
| 20 | **Fetch status line appears** (a value other than Off chosen) / goes (Off) | `glide(BASE)` for the line's height, and the line fades in rising `RISE` | `BASE`; fade `FAST` | jumps |
| 21 | **Fetch status text changes** ("Last fetched 4 minutes ago" each minute, a new failure) | **No motion** for the minute tick: it is a value that updates by itself. A new failure fades in rising `RISE` once | `FAST` | instant |
| 22 | **Toolbar remote status** `· Fetching…` / `· Couldn't fetch` (background) | As redesign row 31: fade, rising `RISE`. Only the colour differs (muted) | `FAST` | instant |
| 23 | Settings and GitHub notes (a broken file, a failed save) | fade in, rising `RISE` | `FAST` | instant |
| 24 | Menu bar | the system's own menus: no app motion | — | — |
| 25 | Drag or throw | none: there are no resizers or drags | — | — |
| 26 | Live or continuous | none: no spinner. Background fetches show only through the toolbar's text | — | — |

---

## 8. Acceptance criteria

**Deferred until the display is unlocked:** every item marked 📷 must be
checked on screenshots in **light and dark**, at 1440 × 900 and at a narrow
window (about 760 wide). Until then the design reviewer verifies them against
the code and this brief, and lists them as deferred. Missing screenshots are
not a blocker. The scenes to add to `src/shell/scene.rs` and `shot.sh`'s usage:

- `settings`: open-webui shown, Settings open, auto-fetch on 15 minutes,
  signed in.
- `settings-signed-out`: gh reported as not signed in, through a debug
  override of the gh answer.
- `settings-fetch-error`: a failed background fetch recorded.
- `settings-empty`: no repositories (with `empty-window`).

### Layout and alignment

- [ ] 📷 Settings fills the content area right of the rail. The rail stays
  visible and unchanged except for the new Settings row under Open repository.
- [ ] 📷 The band is 52 tall with no hairline. Close is an MD icon button
  whose trailing edge is 12 pt from the window's trailing edge, centred on the
  band.
- [ ] 📷 One centred column, at most 560 wide, with ≥ 32 pt on each side at
  narrow widths. Every title, label, description, control and row starts on
  its leading edge (measured equal to the rendered pixel).
- [ ] 📷 Gaps: 4 (label → description), 8 (→ control), 24 (setting →
  setting), 16 (section title → first setting), 40 (section → section), 32
  (Hero → first section). Equal relationships are equal.
- [ ] 📷 Repository rows are 44 tall with no dividers. Reveal in Finder and
  Remove end on the column's trailing edge and are always visible. Paths
  truncate at the end in Mono muted, with `~` for home.
- [ ] 📷 The scrollbar sits at the content area's trailing edge, not at the
  column's.

### Typography

- [ ] 📷 Only ramp roles: Hero "Settings" (24 light), Title section names (18
  light), Heading setting names (14 medium), Body values, Meta descriptions
  and status, Mono commands and paths. No other sizes, and no semibold or bold.
- [ ] 📷 No section has an icon or a box. Only the appearance segments carry
  glyphs.
- [ ] Copy: sentence case in the page, title case in the menus. "Settings…",
  "Open Repository…" and "Open repository…" have the ellipsis character. No
  final periods on labels; descriptions are full sentences with periods.

### Flat and chrome

- [ ] 📷 No borders around settings, sections or rows, no cards, no shadows and
  no gradients. The only fills are the `secondary` selected segment, the
  `input` switch track and radio disc, the `secondary` command well and the
  swatches.
- [ ] Every colour in the new code is a token (`theme()`, `ui::theme`,
  `Accent::swatch()`); `grep` finds no `#`, `rgb` or `hsl` in `src/shell/` or
  `src/ui/controls.rs`.
- [ ] 📷 Light and dark both balanced. The off switch's thumb (`muted_foreground`
  on `input`) is clearly visible in both.

### Behaviour visible on screen

- [ ] 📷 Choosing Dark or Light switches the whole window at once, with no
  restart. System follows macOS when its appearance changes while githago runs.
- [ ] 📷 Choosing each accent recolours: the Primary button (Commit), focus
  rings, the history's selection fill, the current-branch dot, the switch's on
  track and the radio's checked disc. Blue looks exactly as today
  (`docs/screenshot.png`).
- [ ] 📷 The selected swatch shows a check, not colour alone. Hover shows a grey
  ring, and keyboard focus shows the accent ring.
- [ ] 📷 While Settings is shown, the rail's tab fill is gone and the Settings
  row has the `rail_selection` fill and a medium label. A press on a tab
  returns to it with its scroll, selection and diff as they were.
- [ ] 📷 A background fetch shows `· Fetching…` muted in the toolbar, not in the
  accent. A failed one shows `· Couldn't fetch` muted, never the error bar.
- [ ] 📷 GitHub: each of signed in, not signed in, gh missing and expired shows
  its copy and, where needed, the command with Copy and Check again.
- [ ] 📷 "Checking…" never flashes for a fast answer (only after 150 ms).

### Motion (verify on screen, then with Reduce motion on)

- [ ] 📷 Rows 8–23 of the motion inventory, each seen: page cross-fade and
  section wave, the sliding choice fill, the switch glide, the radio dot, the
  swatch check, the row removal glide, and the Copy → Check swap.
- [ ] 📷 With macOS Reduce motion on, all of them are instant and nothing is
  lost.

### Keyboard and accessibility (headless-testable now)

- [ ] ⌘, and githago ▸ Settings… open Settings (headless test). Escape, ⌘W
  and Close settings close it. A tab press closes it and shows that tab.
- [ ] Focus lands on the Appearance choice when Settings opens and returns to
  the previous element on close. Each choice and radio group is one Tab stop
  that arrows move within.
- [ ] Every control has the role and name in 6.3. The Fetch radios say
  "5 minutes", not "5 min".
- [ ] While Settings is shown, Escape does not step back in the hidden
  repository (no deselect, no diff close), and ⌘Z does not undo.
- [ ] The menu bar has the menus and items of 6.1 with their shortcuts. Edit ▸
  Undo shows githago's undo label when no field is edited. Repository items
  are disabled while busy and while Settings is shown. File ▸ Close reads
  "Close Settings" while it is shown.

### Tests (from the task, owned by the implementer)

- [ ] Headless: opening with ⌘, and with the menu item, switching appearance,
  changing the pull strategy and its persistence in a temp settings file, and
  the auto-fetch timer firing a fetch against a local bare remote.
  `GITHAGO_EPHEMERAL` writes no settings file.
- [ ] The everystate model of auto-fetch against `Store::run`'s busy gate,
  user operations and tab switches/closes, with its must-fail mutations and
  README rows (section 9).
- [ ] `cargo build` and all existing tests pass. Clippy stays at ≤ 26
  warnings.

---

## 9. Behaviour the design depends on (for the implementer)

This section is not visual, but the screens above assume it.

- **Settings file:** `~/Library/Application Support/githago/settings.json`,
  next to `workspace.json` and separate from it. Serde with `#[serde(default)]`
  on every field, and unknown fields tolerated (no `deny_unknown_fields`), so
  newer and older builds share a file. A file that fails to parse is renamed
  to `settings.json.bak` (replacing an older `.bak`) before defaults are used,
  and the note in section 5 shows. Each change writes the whole file
  atomically (write a temp file, then rename). With `GITHAGO_EPHEMERAL`, or
  under `open_repository` (tests), settings live in memory unless a test sets
  a temp path. Fields:
  - `appearance` (`"system"`, `"light"` or `"dark"`)
  - `accent` (`ui::theme::Accent`, serialised lowercase)
  - `reopen_at_launch` (true)
  - `pull` (`"ff-only"`, `"merge"` or `"rebase"`)
  - `auto_fetch_minutes` (`null`, 5, 15 or 30)
- **Appearance at launch:** `main.rs` reads the settings before `run_app` and
  passes `AppOptions.appearance`, so the first frame is already right, with no
  flash. `GITHAGO_APPEARANCE` still wins for that run (screenshots) and is not
  saved. At run time `set_color_scheme(..)` switches live.
- **Accent at launch:** the root calls `ui::theme::install_accent(settings.accent)`
  in place of `install()`. A change calls it again.
- **Pull:** `Remote::Pull` takes the strategy: `git pull --ff-only`,
  `git pull --no-rebase --no-edit` (merge; `--no-edit` so no editor waits), or
  `git pull --rebase`. Explicit flags override the user's `pull.rebase` git
  config, so the button always does what Settings says. A merge or rebase that
  stops on conflicts reports through the error bar, as today. Undo records a
  pull as today.
- **Auto-fetch:**
  - It is one app-level timer, not one per store. It checks about every 30 s,
    and on tab switch and on change of the setting.
  - It fetches only the **shown** tab, and only when `now − last_fetch ≥
    interval`.
  - It goes through `Store::run`'s busy gate: if busy, it is skipped until
    the next check. There is no queue, and no user operation is ever delayed
    by a fetch that has not started.
  - It runs `Remote::Fetch` with `remote = Some(Fetch)` and marks the run as
    background (so the toolbar text is muted).
  - On failure it writes `fetch_note` instead of `store.error`, so there is
    no error bar.
  - It never starts for a tab that is closed, or no longer shown, at the
    moment the gate is taken (both are checked in the same engine-thread
    turn).
  - A tab closed while its fetch runs lets git finish and drops the result
    quietly: no note and no refresh.
  - A user's Fetch, Pull or Push also counts as `last_fetch`.
- **The model** (`specs/AutoFetch.tla`):
  - Variables: busy, the shown tab, the set of open tabs, a running
    background fetch (its tab), and user operations.
  - Invariants:
    - a background fetch never overlaps a user operation on the same store;
    - it never starts for a closed or unshown tab;
    - the gate is released on every path;
    - a fetch result is never applied to a closed tab.
  - Must-fail mutations: start without checking busy; start without
    re-checking that the tab is open/shown; apply the result after close.
  - Rows in `specs/README.md`, as for the others.
- **Menus:** one `set_application_menu` in an `effect` at the root, reading
  the workspace, the shown store and `settings.shown`. It replaces the
  `on_key` bindings for ⌘O, ⌘W, ⌘R, ⌘Z and ⇧⌘Z, so each key has one owner. ⌘1
  to ⌘9 move into Window.
