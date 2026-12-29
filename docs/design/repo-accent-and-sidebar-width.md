# A colour for each repository, and a sidebar you can resize

Two changes, and only these two:

1. **Repository accent.** Each open repository has one of ten curated
   accents. By default it is picked from the repository's name. The app's
   accent and the sidebar's fill follow the repository on screen, and each
   rail monogram shows its own repository's colour.
2. **Sidebar width.** Drag the boundary between the sidebar and the
   history to resize the sidebar. A double-click returns it to 236 pt.

It replaces the global accent picker in Settings ▸ Appearance
(docs/design/settings.md §2.4 item 2) and the fixed `SIDEBAR_W`. Code it
touches: `src/settings.rs`, `src/prefs.rs`, `src/lib.rs`, `src/shell/mod.rs`
(`follow_settings`, `window`, `repository`), `src/shell/sidebar.rs`,
`src/shell/dock.rs`, `src/shell/rail.rs`, `src/shell/settings.rs`,
`src/shell/scene.rs`, `src/ui/controls.rs` (`monogram`, `repository_row`,
`row_of_sidebar`, `item_row`, `rail_item`, a new `swatch_auto`, a new sidebar
field variant), and `src/ui/theme.rs`.

**Already done with this brief** (in `theme.json` and `src/ui/theme.rs`;
`cargo build` and the theme unit tests pass):

- The ten accents' palettes, in light and dark (§4).
- `Accent` grows to ten. It adds `Accent::auto(name)`, `Accent::key()`,
  `SIDEBAR_ROLES` and `t::sidebar_hover()`.
- Two unit tests guard the curation: contrast floors, a one-way ramp,
  hues kept apart, and a stable hash.

Nothing reads the new keys yet, so the app looks as it did. The one
exception is the old Appearance picker, which now lists ten swatches
until the implementer removes it.

Version: `Cargo.toml` (and `Cargo.lock`) 0.1.19 → **0.1.20**. The commit title
starts `0.1.20: …`.

## 1. Goal

With several repositories open, you can tell which one you are in from
the colour, without reading. Each repository brings its own hue: on its
rail monogram, across the sidebar as a faint wash, and in the accent
(selection, focus ring, primary buttons, current-branch glyph, switches).
The user can keep the colour the name gives, or pick one of ten in
Settings ▸ Repositories. The user can also widen the sidebar for long
branch names, or narrow it to give the history more room. The width is
remembered.

What the user does:

- Opens alpha, beta and gamma. Each rail mark already has its own colour
  (violet, sky and sand by name). Pressing beta's tab: the selection fill
  slides as in 0.1.18, the sidebar's wash turns from violet to sky, and
  the accent follows.
- Opens Settings ▸ Repositories. Under each repository there is a row of
  **Auto** and ten swatches. Picking Teal for beta recolours beta's
  monogram at once. Because beta is the repository on screen, it also
  recolours the whole accent. Picking Auto again returns to the name's
  colour.
- Puts the pointer on the sidebar's trailing hairline, sees the
  column-resize cursor and a 2 × 14 pt accent pill, and drags. The
  sidebar follows the pointer between 180 and 400 pt. A double-click
  glides it back to 236.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | No new chrome. The colour is a wash on a surface that already exists (the sidebar). The resize handle draws nothing at rest; the hairline already marks the edge. Picking a colour applies at once, with no Save. A drag follows the pointer frame by frame and is saved once, on drop. The colour swap is in the same commit as the pane change 0.1.18 already defers by one frame, so a tab press still carries only the rail's slide (§7.2). |
| **Celebrate typography** | The repository's name stays the main identification (Body in the rail, Title in the toolbar). Colour supports it and never replaces it. In Settings each row reads in the ramp: name in Body, path in Mono, and the chosen colour's name in Meta beside the swatches ("Auto · Violet"). A wider sidebar exists to show more of the branch names. |
| **Alive in motion** | Switching repository makes the sidebar's wash cross from one hue to the next (`FAST`) under the pane's existing fade, after the rail's fill has started to slide. A picked swatch's check grows in. The monograms recolour over `INSTANT`. The resize pill lights over `INSTANT`, and a reset glides (`BASE`). Under reduced motion all of it happens at once (§7). |
| **Content, not chrome** | The repository's own colour marks it, so no label, badge or frame is added. The wash is light (OKLCH L 0.978 in light), so the branches read as before (contrast floors in §4.3). The history, diff and changes panes stay on `background`. The colour stays in the side surface and never enters the content. |
| **Authentically digital** | Flat fills from one OKLCH ramp per hue. There is no gradient across the sidebar: the "gradient" is a set of flat steps, each used whole by one surface or state. No shadow and no glow on the drag pill. Swatches are flat discs. |

## 2. Layout

Sizes are in points at 100 %. The window draws them at `zoom::BASE` 0.9
times the zoom (`t::zf`). Screens are 1440 × 900.

```
┌ rail 184 ┬ sidebar W (236) ┬┬──────── history ────────────┬ side pane 360 ┐
│ ■ alpha  │ [Filter       ] ││ REFS ┆ GRAPH ┆ DESCRIPTION  │               │
│ ■ beta ◀ │ LOCAL 12        ●│  ← the pill (2 × 14), lit only while hot
│ ■ gamma  │  ⎇ main         ││                             │               │
│          │  (wash: beta's) ││                             │               │
└──────────┴─────────────────┴┴─────────────────────────────┴───────────────┘
                              ↑ 8 pt hit strip, centred on the 1 pt hairline
```

### 2.1 Repository accent: where the colour goes

| Surface | Token (role) | Driven by |
|---|---|---|
| Sidebar fill, its section headers, the sticky current row | `sidebar` | the shown repository: `accent-<k>-wash` |
| A sidebar row's hover, and the sidebar's Filter field fill | `sidebar-hover` (new role) | `accent-<k>-wash-hover` |
| A sidebar row pressed or selected | `sidebar-accent` | `accent-<k>-wash-strong` |
| Primary button, focus ring, current-branch glyph, switch track on, caret, lit match text | `primary`, `ring` | `accent-<k>` (as today's `ACCENT_ROLES`) |
| Text on primary | `primary-foreground` | `accent-<k>-foreground` |
| History selected row | `selection` | `accent-<k>-selection` |
| Quiet tint (in-progress banner, a running dock action) | `accent` | `accent-<k>-tint` |
| A rail monogram, a Settings row's monogram, a palette or recents monogram | read directly: `Accent::swatch()` and `swatch_foreground()` | **that** repository's accent, not the shown one |

The history, diff, changes and details panes, the toolbar, the dock and
the rail keep their neutral fills. The rail's selection fill stays
`rail_selection`. The colour is in one side surface, and the accent is
where it already was.

### 2.2 Sidebar width

- **Width** `W`: default **236** (`SIDEBAR_W`, kept as the default),
  minimum **180**, maximum **400**, at 100 %. It is drawn at `zf(W)`.
  - 180 is enough for the Filter field, "LOCAL 337 ⌄" and a row with a
    glyph, an 8-character name and its meta ("↓47 ●").
  - At 400, most branch names in crepe show whole. Wider than that, the
    space is better spent on the history.
- **Held by the window.** The width shown is
  `min(W, max(180, row − side_pane::MIN − side_pane::HISTORY_MIN))`,
  where `row` is the panes row's width at 100 % (the content area less the
  rail, ÷ `z`). The side pane and the history keep their least.
  - The saved `W` is not changed by a narrow window. Widening the window
    gives it back, as the side pane already does.
  - At 1440 × 900 the cap is 400. At 900 wide it is 180.
- **Handle.** One overlay on the sidebar's trailing edge, child of the
  sidebar (which becomes `relative`):
  - **Hit strip:** 8 pt wide (`zpx(8)`), from x = W − 4 to W + 4, the
    full height of the sidebar (from under the toolbar to the window's
    bottom; the dock stays on top and keeps its presses). The strip's
    trailing 4 pt lies over the history's leading edge, where the refs
    column's padding is. It is above the sidebar's rows, which end 6 pt
    short of the edge (`mx(6)`), so it never covers a row's text.
  - **Pill:** 2 × 14 pt, `rounded_full`, centred on the hairline (x = W − 1
    to W + 1). Its top is 7 pt below the panes row's top, so it sits on
    the centre line of the history's 28 pt column header, level with the
    REFS / GRAPH grips.
  - **Focus line:** 2 pt wide, the full height, on the hairline. It is
    shown only for keyboard focus (§3.4).
- **Everything that read `SIDEBAR_W` reads the width shown**, through one
  `Memo<f32>` the window provides in context (`sidebar_w()`, at the
  zoom): `sidebar.rs:641`, `mod.rs:642` and `:662` (`room`, the dock's
  placement), and `dock.rs:107` and `:114`.
- **App-wide, not per repository.** It is kept as one `sidebar_width` in
  `settings.json`, like `side_pane_width` and `history_columns`. Why:
  - A per-repository width would reflow the history on every tab switch.
    That is the commit 0.1.18 keeps clear for the rail's slide (§7.2),
    and the columns would jump under the pointer.
  - Every repository's sidebar holds the same kind of thing. The width
    is a preference about how the user reads branch names, not about one
    repository.
  - The other pane sizes (side pane, history columns) are app-wide
    already. One rule for all panes is easier to predict.

### 2.3 Settings ▸ Repositories

Each open repository is a block in "Open repositories", in tab order:

```
■ alpha                                           [Reveal in Finder] [Remove]
  ~/src/alpha
  (● Auto) ● ● ● ● ● ● ● ● ● ●   Auto · Violet
```

- **Row 1** is today's `repository_row`: a 24 pt monogram, 8, name (Body)
  over path (Mono), and two Ghost SM buttons, with a minimum height of
  44.
- **Row 2**, 4 pt under it, starts on the name's spine (32 pt in: monogram
  24 + gap 8). It holds a `radio_group` of **Auto** then the ten swatches
  in `Accent::ALL` order: Blue, Sky, Teal, Moss, Sand, Pink, Plum,
  Violet, Slate, Graphite.
  - Swatches are 20 pt discs with 8 pt gaps, so each 28 pt hit area
    (20 + `hit_slop(4)`) meets the next with no dead zone and no overlap.
  - Then, 12 pt after the last swatch, one Meta line naming the choice:
    "Auto · Violet" on Auto, else "Teal". It truncates, and it is hidden
    when fewer than 40 pt are left.
  - Row 2 is 28 tall and about 350 wide (Auto ≈ 62 + 8 + 10 × 20 + 9 × 8),
    inside the 560 column's 528.
- **After the group, 8 pt:** the custom colour swatch (§3.8): a 20 pt
  disc, `secondary` with a plus until a colour is set, then that colour
  with a check. It opens a popover with a colour picker. The Meta line
  reads "Custom · #e0592a" while it is the choice.
- **Between blocks: 12 pt** (`gap_3`). Today's rows have no gap, but two
  rows per repository need one to keep each repository's pair together.
- The Appearance page loses its Accent setting. Its other settings move
  up as they are; nothing else on that page changes.

## 3. Components

### 3.1 Existing, reused

- `swatch(accent, selected, on_choose)`: unchanged. The ten swatches of
  each repository's row 2 use it.
- `radio_group()` (nsh_base): one per repository, named
  "Accent of {name}".
- `repository_row`: unchanged. Row 2 is a sibling under it, built in
  `shell/settings.rs` (`repo_row`).
- `controls::glide(motion::BASE)`: the width reset.
- `ui::theme::install_accent` grows into `install_repo_accent(accent)`: it
  copies `ACCENT_ROLES` **and** `SIDEBAR_ROLES` (§4) from `accent`'s
  palette. `themed()` takes the role lists.
  - With no repository open the app installs Blue: the theme as written,
    with the sidebar roles at Blue's wash. No sidebar is shown then.

### 3.2 Changed: `monogram`

`monogram(name, size)` becomes `monogram(name, accent, size)`, with
`accent: impl Fn() -> Accent + 'static` (tracked, so a pick recolours it).

| State | Look |
|---|---|
| Rest | A `size` rounded square (`radius::md`), filled `accent().swatch()`. The letter (12/16 medium) is in `accent().swatch_foreground()`: white in light, the hue's dark ink in dark. Today it is `t::lane(hash % 8)` with `primary_foreground`. |
| Accent changed | The fill and the letter cross over `INSTANT` (`transition_colors`). They are instant under reduced motion. |
| Other states | None: the mark is not interactive. Its tab, row or card row owns hover, press, focus and selection. |

Callers pass the repository's resolved accent (§3.6):
- the rail tab (`rail.rs:153`);
- `repository_row`, which gets an `accent` argument;
- the palette's `PaletteGlyph::Monogram`, and the recents card, which
  resolve by path, so a repository that is not open keeps its pick.

### 3.3 New: `swatch_auto(resolved, selected, on_choose)` in `ui::controls`

The first radio of each accent group. `resolved: impl Fn() -> Accent` is
what Auto gives this repository (`Accent::auto(name)`).

| State | Look and behaviour |
|---|---|
| Rest (not chosen) | A pill 20 tall, `rounded_full`, `px(8)`, gap 6. Inside: a 10 pt disc of `resolved().swatch()`, then "Auto" (12/16 medium, `muted_foreground`). Fill `secondary`. |
| Hover | A 2 pt outline in `input`, offset 2: the swatches' hover. The text turns `foreground`. Cursor: pointing hand. |
| Pressed | Scale `motion::PRESS` (0.97). The discs press to 0.9; a wider pill would visibly jump at 0.9. |
| Focused (keyboard) | A 2 pt outline in `ring`, offset 2 (the swatches' `focus_visible`). |
| Selected | Fill `resolved().swatch()`, text `resolved().swatch_foreground()`. The disc gives way to a 12 pt `Check` in the same foreground, which grows from 0.6 and fades in (`BASE` ease-out), as the swatch's check does. Selection is not shown by colour alone: there is the check, and the Meta line says "Auto · …". |
| Disabled | Opacity 0.35 (not used today). |
| Accessibility | Role `Radio`, named "Auto, {resolved name}" ("Auto, Violet"), with `checked` exposed. |

### 3.8 New: `swatch_custom` and its popover (`colour_card`) in `ui::controls`

A colour of the user's own, after the offered hues. It is **not** a radio
of the group: a radio reports a press only while unchecked and takes
the choice on an arrow key, so a checked custom swatch could not reopen
its popover and arrowing through the group would pop it open. It is a
button (the popover's trigger) right after the group; while a custom
colour is set, no radio of the group is checked and this swatch shows
the check.

| State | Look and behaviour |
|---|---|
| None set | A 20 pt disc, `secondary`, a 12 pt `Plus` in `muted_foreground`. |
| Set | The disc is the colour's derived base (`Accent::Custom(c).swatch()`), a 12 pt `Check` in its `-foreground`. |
| Hover, pressed, focused | As the hue swatches: a 2 pt `input` outline, scale 0.9, a 2 pt `ring` outline offset 2. Cursor: pointing hand. |
| Pressed (or Return, Space) | Opens the popover under it (`Placement::Bottom`, `Align::Start`, offset 8); the keyboard goes to its hex field. Pressing it again closes it. |
| Accessibility | Role `Button` "Custom colour", value the colour set (`#e0592a`), and the popover's `expanded` / `has_popup`. |

**The popover** (`colour_card`): `popover` with a 1 pt `border`,
`radius-lg`, 12 inside, 224 wide, no shadow; a `Dialog` "Custom colour".
Inside, 10 apart, nsh_base's `ColorPicker` parts:

- `ColorArea` 200 × 140, `radius::md`: saturation and brightness of the
  hue ("Saturation and brightness"; arrows step it, Shift by ten).
- `ColorSlider` of HSB's hue, 200 × 16, its track 10 tall and round
  ("Hue"). Both thumbs are 14 pt white-ringed discs.
- A row: the colour as hex in a `ColorField` (the flat field's look,
  mono, "Hex colour"; Return or leaving it applies what was typed, any
  CSS form read), then `ColorEyeDropper` (a 28 pt `Eyedropper` glyph
  button, "Pick a colour on the screen"; hidden where the platform has
  none).

The picker shows the colour set, else the colour the repository shows
now (its light base), so opening it changes nothing. Every change (a drag
on the area or the slider, a key, the field, the eyedropper) saves
`Accent::Custom(rgb)` for the repository at once: its marks recolour,
and the whole app when it is the shown one (live, as a hue pick does).
What is saved is the colour picked; what shows is its derived palette
(§4.5), which keeps its hue but may move its lightness and chroma.
Escape or a press outside closes it; Escape closes only the popover, not
Settings, and the keyboard goes back to the swatch. Picking Auto or a hue
afterwards replaces the custom colour (it is not remembered).

### 3.4 New: the sidebar's resize edge (`sidebar_edge`, private to `shell/sidebar.rs`)

It follows 0.1.19's column grip (`history.rs` `grip_frame`,
`col_resize_handle`, `ColumnEdges::wire`) for its look, cursor and pointer
rules. It follows `pane_divider` for the keyboard. The 0.1.19 column
handle is the model for the pointer, and `pane_divider` for the keyboard.

| State | Look | Behaviour |
|---|---|---|
| Rest | Nothing beyond today's 1 pt hairline (`seam` since 0.1.50, docs/design/rail.md §4 "Seams"). The pill is clear. | — |
| Hover | Cursor `ColResize`, never the pointing hand: no `.cursor_pointer()` after it (0.1.19 §3.4). The pill turns `primary` over `INSTANT`. | `hovered = true` on enter, `false` on leave |
| Pressed / dragging | Cursor stays col-resize. The pill stays `primary`. The sidebar's width follows the pointer live; the history and side pane reflow in the same layout pass. | `claim_touches(TouchClaim::on_start())`, `keep_touches(true)`. Grant → grab (from = width shown). Move → `live = hold(from + delta.x / z)`. Release or terminate → drop: save `live` if it moved ≥ 0.5 pt, then clear `live`. Rows under the strip get no press. |
| Double-click | The width glides back to 236. | `on_press` with `clicks == 2` → `glide(BASE)`, clear `live`, save `DEFAULT` |
| Focused (keyboard) | The pill and a full-height 2 pt `primary` line on the hairline. A 14 pt pill alone is too small to be the only focus indicator, and a ring round an 8 pt strip does not read (as `pane_divider`). | → widens by `STEP` 16 and ← narrows (the edge moves the way the arrow points); with ⌥, by `STEP_LARGE` 64. Each press saves. Screen-reader increment and decrement do the same. |
| Disabled | Not rendered while the repository has no sidebar (the empty window, Settings over it). | — |
| Selected | n/a | — |

Accessibility: role `Adjustable`, label "Resize the sidebar", value
"{W} points" with min and max. The strip takes no wheel. At the edge it
sits over the sidebar rows' 6 pt margin and the refs column's padding,
where a wheel scrolls nothing useful. Forwarding, as 0.1.19's body strips
do, is not needed here (§5, "Wheel").

`test_id`s: `sidebar-edge` (strip), `sidebar-edge-pill`, `sidebar-edge-line`.

### 3.5 Changed: sidebar fills

These are the only call-site changes the tokens need:

- `row_of_sidebar` and `item_row`: `.hover(bg(theme().secondary))` →
  `.hover(bg(t::sidebar_hover))`. Pressed and selected stay
  `sidebar_accent`, which is now the wash-strong step.
- The sidebar's Filter field: a variant `field(...)` → `sidebar_field(...)`
  (in `ui::controls`) with fill and border `t::sidebar_hover()` at rest.
  Focused, it is as `field`: `background` fill with a `ring` frame. On a
  tinted wash a grey field would read as a hole; the next step of the
  same hue reads as part of the surface.
- `rail_item` (Open repository, Clone, Settings): `.active(bg(sidebar_accent))`
  → `.active(bg(theme().input))`. The rail stays neutral, so it must not
  flash the shown repository's wash on press. `input` is one step past
  its `secondary` hover, which is the same "pressed deepens" rule.

### 3.6 State: where the accent comes from

- `Settings::repo_accents: BTreeMap<String, Accent>`, keyed by the
  repository's path as the workspace file keeps it (`store.dir`, the top
  level). A missing key is **Auto**. Choosing Auto removes the key.
  - `#[serde(default, deserialize_with = …)]`: one entry with an unknown
    name (a newer build's hue) is dropped and reads as Auto, so one bad
    value never breaks the file, as with `graph_colors_or_default`.
  - A hue is saved as its lower-case key (`"teal"`), as before; a custom
    colour as the colour picked, `"#rrggbb"` (`Accent::saved`; read in
    either case by `Accent::parse`). A broken colour (`"#e0592"`) reads
    as Auto. Older builds read a custom entry as an unknown hue: Auto.
  - Why `settings.json`: githago has no per-repository store yet.
    `settings.json` is where the user's choices are, with its serial saves
    and the `GITHAGO_EPHEMERAL` and test handling. A pick there outlives
    the tab: close alpha, reopen it, and it is still violet. That is the
    recents card's promise too. `workspace.json` is the session (tabs and
    recents), rewritten on every tab change, and a closed tab leaves it.
- `Prefs::accent_of(dir: &Path, name: &str) -> Accent` (tracked):
  `repo_accents[dir]`, else `Accent::auto(name)`. `name` is the folder
  name the rail tab shows (`rail.rs:96`). It is known before the first
  read, so the wash is right while the skeleton shows.
- **The old global `accent` is ignored.** Remove `Settings::accent`; serde
  drops the key on the next save. It is not migrated, because copying one
  colour onto every repository would hide the feature.
  - Today's five accents keep their names and values. A user who liked
    Teal picks it once per repository.
- `follow_settings` installs `install_repo_accent(accent_of(shown))` in
  the moment §7.2 gives. It also reinstalls when the shown repository's
  pick changes in Settings. Launch (`lib.rs:246`) installs the shown
  repository's accent before the first view.

### 3.7 New scenes (`src/shell/scene.rs`, debug)

These are for the acceptance shots:

| Scene | Shows |
|---|---|
| `accent-<key>` (ten: `accent-blue` … `accent-graphite`) | the history, with the shown repository's accent forced to `<key>` (no file write) |
| `settings-repos` | Settings ▸ Repositories with the open tabs |
| `settings-repos-custom` | the same, the shown repository on `#e0592a` and its custom popover open |
| `accent-custom-<rrggbb>` | the history with the accent forced to that custom colour |
| `sidebar-hot` | the history with the sidebar edge held hot (pill lit) |
| `sidebar-narrow`, `sidebar-wide` | `W` held at 180 and at 400 for the run |

## 4. Tokens

No colour is written outside `theme.json`. Every value below is in it
already, and `ui::theme`'s unit tests check them.

### 4.1 New role

| Token | Light | Dark | Use |
|---|---|---|---|
| `sidebar-hover` | `#f2f2f4` | `#232327` | A sidebar row's hover and the Filter field's fill. Its default is today's `secondary`, so the theme as written looks unchanged. `t::sidebar_hover()`. |

Driven roles: `ACCENT_ROLES`, unchanged (`primary`, `primary-foreground`,
`ring`, `selection`, `accent`), and **`SIDEBAR_ROLES`** (new):

| Role | ← palette key |
|---|---|
| `sidebar` | `accent-<k>-wash` |
| `sidebar-hover` | `accent-<k>-wash-hover` |
| `sidebar-accent` | `accent-<k>-wash-strong` |

### 4.2 The ten accents

All ten are built in OKLCH.
- **Base.** One lightness per appearance: L ≈ 0.555 light, ≈ 0.715
  dark. Chroma is as high as the hue allows, up to 0.175 in light and
  0.14 in dark. Slate, Sand and Graphite are the quiet three, at about a
  third of that chroma or less.
- **Ramp steps** have fixed lightness and chroma: wash, then hover, then
  strong.
  - Light: L 0.978 / 0.960 / 0.943, C 0.017 / 0.024 / 0.034.
  - Dark: L 0.220 / 0.252 / 0.280, C 0.030 / 0.034 / 0.042. Dark gets
    more chroma because a low-lightness tint reads fainter. It was
    calibrated on screen: at C 0.020 the dark wash was not visible.
- **Kept as they were.** Today's five accents keep their base,
  `-foreground`, `-tint` and `-selection` exactly, so Blue is still the
  theme's `primary`. Graphite's wash steps are today's neutral sidebar
  (`#fafafb` / `#f2f2f4` / `#efeff2`).
- **Hues avoid the status colours.** None of the seven saturated hues is
  within 25° of `deleted` (h 27), `modified` (h 76) or `added` (h 153).
  Moss sits at 112, between amber and green. Sand (h 68) is the one
  exception. It is near amber's hue, but at a third of its chroma and
  darker, so it reads as a taupe, not as "modified": ΔE 0.14 light,
  0.10 dark.
- **Lane colours are not avoided by hue.** The eight lanes cover the
  wheel. The accents are kept apart from them by role, since an accent
  never draws a graph line. Most lanes are also more saturated
  (C 0.18 to 0.29 against 0.05 to 0.21).

**Light**

| Accent | base `accent-<k>` (OKLCH L C h) | `-foreground` | `-tint` | `-selection` | `-wash` | `-wash-hover` | `-wash-strong` |
|---|---|---|---|---|---|---|---|
| Blue | `#3b6cf6` (0.58 0.214 265) | `#ffffff` | `#eef2fe` | `#eaf0fe` | `#f4f8ff` | `#ecf2fe` | `#e4ecfe` |
| Sky (new) | `#027caf` (0.55 0.119 236) | `#ffffff` | `#e8f5fd` | `#e1f2fd` | `#f1f9ff` | `#e5f5ff` | `#d9f0ff` |
| Teal | `#0b7f76` (0.54 0.092 186) | `#ffffff` | `#e8f6f4` | `#e2f3f1` | `#ecfcf9` | `#e1f7f4` | `#d4f4ef` |
| Moss (new) | `#757903` (0.55 0.122 112) | `#ffffff` | `#f2f4e6` | `#eff1df` | `#f8f9ec` | `#f2f4e2` | `#ecefd5` |
| Sand (new) | `#856e56` (0.55 0.046 68) | `#ffffff` | `#f5f2ef` | `#f2eeeb` | `#faf7f5` | `#f5f1ed` | `#f0ebe6` |
| Pink | `#cc3d84` (0.59 0.190 354) | `#ffffff` | `#fcedf4` | `#fbe9f2` | `#fff5f9` | `#ffecf3` | `#ffe4ee` |
| Plum (new) | `#9e49b1` (0.56 0.174 320) | `#ffffff` | `#f8effa` | `#f7eaf9` | `#fdf5ff` | `#f9edfc` | `#f7e5fb` |
| Violet | `#7650e0` (0.55 0.208 290) | `#ffffff` | `#f3effe` | `#f0ebfd` | `#f8f7ff` | `#f2f0ff` | `#ece9ff` |
| Slate (new) | `#5a7693` (0.56 0.056 250) | `#ffffff` | `#f0f3f6` | `#ebf0f4` | `#f5f8fb` | `#eef2f7` | `#e7edf3` |
| Graphite | `#55555e` (0.45 0.015 286) | `#ffffff` | `#efeff2` | `#e9e9ee` | `#fafafb` | `#f2f2f4` | `#efeff2` |

**Dark**

| Accent | base `accent-<k>` (OKLCH L C h) | `-foreground` | `-tint` | `-selection` | `-wash` | `-wash-hover` | `-wash-strong` |
|---|---|---|---|---|---|---|---|
| Blue | `#6e8ff7` (0.67 0.158 269) | `#0f1220` | `#232a40` | `#222a42` | `#141a29` | `#1a2233` | `#1f283e` |
| Sky (new) | `#30afee` (0.71 0.140 236) | `#03121c` | `#132d3c` | `#102f40` | `#0c1d27` | `#112530` | `#122c3b` |
| Teal | `#3ec2b3` (0.74 0.114 184) | `#04201c` | `#18302d` | `#173431` | `#071f1d` | `#0c2724` | `#0a302c` |
| Moss (new) | `#a6ab32` (0.72 0.140 112) | `#111203` | `#2b2c12` | `#2c2e10` | `#1b1c0b` | `#222410` | `#292b11` |
| Sand (new) | `#b39f8b` (0.71 0.037 67) | `#13100c` | `#2e2924` | `#302b25` | `#1d1a17` | `#25211e` | `#2d2823` |
| Pink | `#ec7cb5` (0.73 0.152 350) | `#250d1a` | `#38202e` | `#3d2132` | `#25151c` | `#2f1b24` | `#39202b` |
| Plum (new) | `#c984d9` (0.71 0.141 320) | `#160c19` | `#332337` | `#36243b` | `#211623` | `#291d2c` | `#322236` |
| Violet | `#a28af6` (0.70 0.155 292) | `#140f24` | `#2a2440` | `#2c2545` | `#1b1827` | `#221f31` | `#29253c` |
| Slate (new) | `#8ea6bf` (0.72 0.045 250) | `#0d1115` | `#252b31` | `#262d33` | `#171b1f` | `#1e2327` | `#24292f` |
| Graphite | `#b4b4bd` (0.77 0.013 286) | `#161618` | `#2a2a2f` | `#2e2e34` | `#19191c` | `#232327` | `#26262b` |

### 4.3 What the palette holds (checked by `every_accent_reads_in_both_appearances_and_none_is_another`)

| Pair | Floor | Measured (worst of ten) | Today, for reference |
|---|---|---|---|
| `-foreground` on base (primary button, monogram letter) | 4.5 | 4.50 (Blue light, today's) | 4.50 |
| base on `background` (ring, glyph) | 3.0 | 4.50 light / 5.97 dark | 4.50 / 5.97 |
| base on `-wash` (current-branch glyph on the sidebar) | 3.0 | 4.23 light / 5.73 dark | 4.32 |
| `foreground` on `-wash-strong` (selected sidebar row) | 7.0 | 14.1 light / 12.1 dark | 14.7 / 12.8 |
| `muted_foreground` on `-wash` (eyebrows, counts) | 3.95 light / 5.0 dark | 3.98 / 5.23 | 4.07 / 5.34 |
| `muted_foreground` on `-wash-strong` (meta in a selected row) | 3.5 light / 4.3 dark | 3.55 / 4.34 | 3.70 / 4.58 |
| ramp runs one way (wash → hover → strong) | OKLab L monotone | yes | — |
| any two bases (ΔE OKLab) | ≥ 0.06 | 0.066 (Sky and Slate, light) | — |
| a base and `added` / `modified` / `deleted` (ΔE OKLab) | ≥ 0.07 | 0.070 (Teal and `added`, dark: today's Teal, kept); next, 0.098 (Moss and `added`, dark) | — |

The muted-text floors are today's grey sidebar less 0.1. The wash costs
at most that much contrast, and the sidebar's grey text was already
below 4.5 before this change.

### 4.5 A custom colour's palette (`ui::custom_accent`)

A custom accent has no entry in `theme.json`: its seven colours are
derived from the colour picked, per appearance, in OKLCH
(`custom_accent::derive_with`, cached per colour in `theme::custom_palette`),
and `themed()` installs them where a hue's keys would be read; a monogram
or swatch computes its `AdaptiveColor` from them directly. The steps were
measured off the ten curated palettes:

| | Light | Dark |
|---|---|---|
| Base: hue | the pick's | the pick's |
| Base: chroma | the pick's, at most 0.21 | the pick's, at most 0.16 |
| Base: lightness, start | the pick's L held to 0.55–0.60 | the pick's L + 0.16 held to 0.70–0.75 |
| `-selection` L / C | 0.952 / 0.15 × C ≤ 0.024 | 0.291 / 0.33 × C ≤ 0.048 |
| `-tint` | 0.962 / 0.12 × C ≤ 0.019 | 0.285 / 0.30 × C ≤ 0.042 |
| `-wash` | 0.978 / 0.09 × C ≤ 0.014 | 0.220 / 0.21 × C ≤ 0.030 |
| `-wash-hover` | 0.960 / 0.14 × C ≤ 0.022 | 0.252 / 0.24 × C ≤ 0.034 |
| `-wash-strong` | 0.943 / 0.20 × C ≤ 0.032 | 0.280 / 0.30 × C ≤ 0.042 |

(C is the base's chroma. The curated L sit within ±0.005 of these; their
C runs 0.1–0.2 × the base's in light and 0.2–0.35 × in dark, the caps
their largest.) Each colour out of sRGB keeps its L and hue and loses
chroma until it fits.

The base's lightness is then solved: from the start, out a step of
0.0025 at a time each way, the nearest L whose base, as 8-bit sRGB,

- carries its `-foreground` at ≥ 4.5 : 1, the foreground being white or
  a near-black in the hue (L 0.18), whichever reads better there;
- reads on `background` and on its own `-wash` at ≥ 3 : 1;
- keeps the rail's floors (rail.md §3; `theme::rail_reads`);

each floor with a small margin, so no rounding drops under it. Failing
every lightness, the same search runs with less chroma (0.8, 0.6, … 0 of
it), a grey always reading somewhere; a neutral is the last guard. A
grey pick (no chroma) gives a neutral palette; a near-white or near-black
one gives a mid grey (its lightness is held to the band).

It is not kept apart from the status colours or the other hues: the user
chose it. The tests (`a_custom_colour_reads_in_both_appearances_as_the_curated_ones_do`,
`a_custom_colour_installs_its_palette_and_its_rail`) run 232 picks
(greys, primaries and secondaries, near-white, near-black, the curated
bases and 200 from a fixed seed) through every floor of §4.3 but the two
ΔE rows, the one-way ramp, and the rail's.

### 4.4 Other tokens used (existing)

- Colours: `border` (hairline), `primary` (pill, focus line), `input`
  (swatch hover outline, rail press), `secondary` (Auto at rest), `ring`.
- Motion: `motion::INSTANT` 120, `FAST` 180, `BASE` 240.
- Sizes: `size::SM` 24 (monogram), `size::LIST_ROW` 28, `TOOLBAR_H` 52.
- New constants, in `settings::sidebar`: `DEFAULT` 236 (=
  `t::SIDEBAR_W`), `MIN` 180, `MAX` 400, `STEP` 16, `STEP_LARGE` 64, and
  `clamp(w, row)`, with a non-finite `w` → `DEFAULT`.

### 4c. The toolbar

The toolbar (the repository's name, its branch, Insights and Search)
takes the sidebar's fill (`sidebar`, the accent's `-wash`), so the
window's top edge reads with the sidebar in the shown repository's hue;
its bottom border stays `border`.

Later it takes the rail's fill (`rail`) instead, with no bottom
border, so the rail and the title bar make one frame around a content
panel with a rounded top leading corner (docs/design/rail.md §4).

## 5. States

| State | Accent | Sidebar width |
|---|---|---|
| **Empty window** (no repository) | Blue installed: the theme as written. Settings ▸ Repositories shows "No repositories open." and no swatches. | No sidebar and no handle. |
| **Loading** (skeleton) | Already the repository's colour: Auto needs only the folder name. | Handle works. The skeleton keeps its look on the wash. |
| **Load error / git error bar** | Same colour. The error bar stays `destructive` and neutral, never the accent. | Unchanged. |
| **Settings shown** | The accent is the shown repository's (the one under Settings). A pick for it recolours Settings itself (controls with `transition_colors` cross over `INSTANT`). | Hidden under Settings. |
| **Two repositories, one hue** | Expected with ten hues: names and letters still tell them apart. The user can pick another. | — |
| **Same name, two clones** | Same Auto colour (same name). A pick is per path. | — |
| **Folder moved or renamed** | Its pick is keyed by the old path, so it reads as Auto again. A rename can change the Auto hue. Documented, not fixed. | — |
| **Custom colour** | Its derived palette in both appearances (§4.5). The rail, the sidebar, the monograms, Insights' series (through `primary`) and the recents card all take it as they take a hue. | — |
| **Unknown accent in the file** (a newer build) | That entry reads as Auto. The rest of the file is kept. | `sidebar_width` not a number → 236; out of range → clamped on load. |
| **Long repository name** | The Settings row's name truncates. Row 2 has a fixed width. The Meta name truncates, then hides under 40 pt. | — |
| **Many repositories** (12+) | The Settings list grows and the page scrolls. Each block is about 84 tall (44 + 4 + 28 + gap). | — |
| **Narrow window** | — | The sidebar is held at `max(180, row − 700)` and the saved width is kept. The history and side pane keep their least. |
| **Zoom** (67 to 150 %, 90 % base) | — | `W` is in points at 100 % and drawn at `zf(W)`. The drag delta is divided by `z`. The strip is `zpx(8)` and the pill `zpx(2) × zpx(14)`. At 150 %, W = 400 draws as 540 px-points. |
| **Narrow and wide sidebar** | — | At 180: the Filter field narrows (its glyph stays 6 pt from its end), names truncate before meta, and the eyebrows keep their counts. At 400: no change other than more of each name. |
| **Rail folded** | Monograms keep their colours (folded, the mark is the tab). | Unchanged: the handle is relative to the sidebar. |
| **Keyboard focus** | Settings: Tab goes to the selected radio of each group. | The edge is one Tab stop after the sidebar's last section and before the history. |
| **Wheel over the sidebar edge** | — | Not taken (§3.4). Within 4 pt of the hairline a wheel scrolls nothing. Beyond that the sidebar or history scrolls as before. |

## 6. Keyboard and accessibility

- **Settings ▸ Repositories**, per repository, Tab order: Reveal in
  Finder → Remove → that repository's accent group → the next
  repository's Reveal.
  - In a group, ← / → move the choice and apply it at once (radio
    semantics), and Tab leaves.
  - Group: `Radiogroup` "Accent of alpha". Radios: "Auto, Violet",
    "Blue", "Sky", … "Graphite", with `checked`.
  - The Meta line is `accessibility_elements_hidden`, because the
    checked radio already says it.
  - After the group, one more Tab stop: the button "Custom colour"
    (value: the colour set). Return or Space opens its popover with the
    keyboard in the hex field; Tab and Shift-Tab reach the area, the hue
    slider (arrows step both) and the eyedropper; Escape closes it and the
    keyboard returns to the button.
- **Rail tab**: its name is unchanged ("alpha", folded "alpha, on main").
  The colour is not spoken. It is a visual aid, and the name is the
  identity.
- **Sidebar edge**: role `Adjustable` "Resize the sidebar".
  - Value "236 points" (min 180, max 400 or the window's cap).
  - Keys: → +16, ← −16, ⌥→ +64, ⌥← −64. Increment and decrement do the
    same.
  - Double-click is pointer-only. There is no keyboard reset: ⌥← down to
    the minimum and back is quick, and the side pane's divider has no
    reset key either.
- **No new shortcut.** ⌘1…⌘9, ⌃⌘S and ⌘, are unchanged.
- `test_id`s: `sidebar-edge`, `sidebar-edge-pill`, `sidebar-edge-line`,
  `accent-group-{name}`, `swatch-auto-{name}`, `swatch-custom-{name}`,
  `custom-colour-hex`.

## 7. Motion inventory

### 7.1 Table

| # | Change | Tool | Duration, easing | Reduced motion | Why |
|---|---|---|---|---|---|
| 1 | Tab press: the rail's selection fill slides | as 0.1.18 (unchanged) | `BASE` | at once | — |
| 2 | Tab press: the accent tokens swap (`install_repo_accent`) | token swap in the **same commit as the pane** (frame N, §7.2), never in the press's commit | — | in the press's commit, with the pane (as today) | Keeps the slide's first frames clear (0.1.18 N) |
| 3 | Tab press: the sidebar wash, old hue → new | `transition_colors` on a **wash underlay** (§7.2), and on the toolbar's band under the title bar (0.1.32) | `RECOLOUR` 240, ease-in-out (0.1.34; was `FAST` ease-out) | 0 ms | A short colour change under the pane's fade, not a flash of `background` where the sidebar was |
| 4 | Tab press: the new pane appears | as now: `motion().entering(fade())` | `FAST` | at once | — |
| 5 | Accent swap: the rail (its strip, eyebrow, selection fill, the footer rows' icon squares) and controls outside the pane (rail monograms do not change; Settings' controls when it is shown) | `transition_colors` (§7.3) | rail: `RECOLOUR` 240, ease-in-out (0.1.34); others `INSTANT` | at once | Every surface that keeps living through the switch eases with the wash |
| 6 | Settings: a swatch or Auto is picked | the check grows from 0.6 and fades in, the old one shrinks out (existing `swatch`; `swatch_auto` the same) | in `BASE` ease-out, out `FAST` ease-in | at once | Acknowledges the choice where the pointer is |
| 7 | Settings: that repository's monograms (row, rail) recolour | `transition_colors` on `monogram` | `INSTANT` | at once | — |
| 8 | Settings: the Meta name changes ("Auto · Violet" → "Teal") | text replaced, `motion::fade` | `FAST` | at once | — |
| 9 | Sidebar edge hovered or left: pill clear ↔ `primary` | `transition_colors` | `INSTANT` | 0 ms (read `reduce_motion()` as `col_resize_handle` does) | A quiet sign that the edge is live |
| 10 | Edge focused or blurred: focus line clear ↔ `primary` | `transition_colors` | `INSTANT` | 0 ms | — |
| 11 | Drag: width follows the pointer | none (direct) | every frame | same | Animating direct manipulation would lag the hand |
| 12 | Double-click reset to 236 | `glide(motion::BASE)` before the change | 240, ease-in-out | at once (`glide` is a no-op) | A jump of up to 164 pt reads better as a glide, as the column reset does |
| 13 | Keyboard ← / → | none | — | — | Small steps; a glide per key would queue up |
| 14 | The window narrows the sidebar (held width) | none | — | — | Layout follows the window |
| 15 | Rail fold | as now | — | — | — |

### 7.2 The tab switch, frame by frame

0.1.18 split a tab press into two commits so the rail's fill starts at
once. That split is kept, and the colour rides in the second commit:

- **P (the press):** only the rail changes: `active`, the fill's timing,
  the name's weight. No tokens are installed.
- **N (next frame, `window()`'s spawn):** in one `batch`:
  `install_repo_accent(accent_of(id))`, then `shown.set(id)`. The new pane
  is built reading the new tokens, so it never shows the old repository's
  colour for a frame.
- **The wash underlay:** an absolute view in `window()`'s content area,
  behind the repository pane:
  - left 0, bottom 0, width `sidebar_w()`;
  - top = the sidebar's laid-out top. The sidebar writes its frame's y
    (`on_layout`) into the same context that holds `sidebar_w`. The
    underlay therefore never shows under the toolbar or under the error
    bar, which is translucent (`destructive` at 0.1) and would otherwise
    tint over it;
  - `bg(theme().sidebar)` with `transition_colors`, `FAST`, ease-out
    (0 under reduced motion);
  - `accessibility_elements_hidden`, `PointerEvents::None`;
  - shown only while a repository is shown.

  While the new pane fades in (opacity 0 → 1, `FAST`), the sidebar area
  shows the underlay crossing from the old wash to the new one. The rest
  of the pane fades in from `background` as it does today. The toolbar
  and bars above have their own fills and cover the underlay.
- **Reduced motion:** P and N are one commit (as today), and the
  underlay's duration is 0.

**Measure before and after** with the method of
`docs/design/rail-first-show.md` §9 (`rail_probe`, crepe, a light and a
heavy tab). Report in §10:

- the press → first slide movement;
- the slide's longest frame;
- N's commit time with and without the token swap.

The swap must not move the slide's first movement, and must not add more
than one frame (17 ms) to the slide's longest frame. If it does, do not
move the swap into P. Report the numbers; the reviewer decides.

### 7.3 The colour eases (0.1.34)

Until 0.1.33 only the wash underlay eased on a switch: the rail, which
stays mounted, jumped to the new hue in frame N while the wash beside it
crossed over 180 ms. Now every surface that lives through the switch
eases from the old hue to the new one together, over `motion::RECOLOUR`
(240 ms, = `BASE`), ease-in-out, 0 under reduced motion:

- the rail's strip (`rail`) and its REPOSITORIES eyebrow (`rail-muted`);
- the rail's selection fill: its colour is a child of the sliding pill,
  so the pill's own opacity transition (it fades out over Settings) keeps
  working; one view takes one transition set;
- the footer rows' icon squares (`rail-hover`, the glyph in `primary`);
- the wash underlay and the toolbar's band (`window()`).

The new pane still fades in over `FAST` from opacity 0, so its own
surfaces (sidebar, toolbar, history) arrive in the new hue over the
crossing underlays; they need no transition of their own. The rail's
tabs keep their `INSTANT` colour transition (hover must stay quick), so
their text crosses in 120 ms.

## 8. Acceptance criteria

Shots: `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out>
<scene> light|dark` at 1440 × 900.

**Multi-repository shots** (rail colours, switching) are taken in the
fake home. There, `HOME=…/scratchpad/fakehome
RUSTUP_HOME=/Users/biscuit/.rustup CARGO_HOME=/Users/biscuit/.cargo`
opens alpha, beta and gamma from its `workspace.json`.

- Use a temporary `.nsh/*.test.tsx`: `open("../..")`, `app.press` on the
  rail tabs, `app.screenshot(path)`, with `GITHAGO_APPEARANCE`.
- Do not set `GITHAGO_EPHEMERAL`, which would open one tab only.

Check every criterion in light **and** dark.

- [ ] A1. **Ten hues on screen.** `accent-<key>` for each of the ten keys,
      on crepe, in light and dark: 20 shots. In each:
  - the sidebar's fill is that key's `-wash` (±1 per channel at a
    pixel inside the sidebar);
  - the selected branch row and the selected history row are its
    `-wash-strong` and `-selection`;
  - the current branch's glyph and the Pull count badge are its base.
- [ ] A2. **Legibility on the wash.** In every A1 shot, the sidebar's
  text is as legible as in 0.1.19's `history` shot: names in
  `foreground`, eyebrows and counts in `muted_foreground`, the meta of
  the selected row. The unit test in §4.3 passes. No row, eyebrow or
  hairline is lost.
- [ ] A3. **Graphite is today.** `accent-graphite`: the sidebar is
  pixel-identical to 0.1.19's `history` shot, except where the accent
  shows (the glyph, the badge and the selection are graphite).
- [ ] A4. **Rail monograms.** In the fake home with alpha, beta and
  gamma, the three marks are violet, sky and sand (their Auto colours),
  each in its own palette's base with the letter in its `-foreground`.
  They are the same whichever tab is shown. The shown tab's fill is
  still the neutral `rail_selection`.
- [ ] A5. **Switching.** Shots after pressing beta, then gamma: the
  sidebar wash and the accent are sky, then sand. A frame captured
  mid-switch (`app.wait(90)` after the press, motion on) shows the
  sidebar area between the two washes, not `background` white or black.
  With reduce motion it lands in one frame.
- [ ] A6. **Settings ▸ Repositories** (`settings-repos`, fake home).
      Each repository has row 2 under its name: Auto then ten 20 pt
      discs, 8 apart, starting at the name's x (±0.5 pt). Auto is
      selected (filled in its Auto colour with a check) and the Meta
      line reads "Auto · Violet" for alpha. Blocks are 12 pt apart.
- [ ] A7. **Picking.** Pressing Teal for beta while beta is shown:
  - beta's rail mark and row mark turn teal;
  - the app's accent and sidebar turn teal;
  - `settings.json` holds `"repo_accents": { "<beta's path>": "teal" }`.

  Pressing Auto removes the key and beta returns to sky. Pressing Plum
  for gamma while beta is shown changes only gamma's marks.
- [ ] A8. **The global picker is gone.** Settings ▸ Appearance has no
  Accent setting. A `settings.json` with `"accent": "pink"` loads
  without error, every repository shows its Auto colour, and the next
  save has no `accent` key.
- [ ] A9. **Sidebar edge, hot.** `sidebar-hot`: a 2 × 14 pt `primary`
  pill on the sidebar's hairline, its centre level with the REFS / GRAPH
  header grips (±0.5 pt). Nothing else is lit. `history`: no pill, and
  the edge looks as in 0.1.19.
- [ ] A10. **Widths.** `sidebar-narrow` (180) and `sidebar-wide` (400) in
  light and dark:
  - the Filter field, the eyebrows with counts and the branch meta all
    fit;
  - names truncate with an ellipsis;
  - the history's columns give way in their usual order
    (`row_fit`).
- [ ] A11. **Drag.** In a test with `use_scale(1.0)`, a drag on
  `id:sidebar-edge` of +80 widens the sidebar by 80 (±0.5). It clamps at
  400 and at 180. `settings.json` `sidebar_width` is unchanged
  mid-drag (`drag_and_hold`) and holds the new width after the drop. A
  press on the strip selects no branch and moves no history row.
- [ ] A12. **Reset.** A double-click on the edge returns to 236 and saves
  it. A mid-glide frame is between the two widths, and with reduced
  motion it lands in one frame.
- [ ] A13. **Zoom.** At 125 % and 75 % (`GITHAGO_ZOOM`), the sidebar is
  `zf(W)` wide, a +60 drag stores `60 / z`, and the dock's position and
  the side pane's room follow the shown width (no fixed 236 left; `rg
  SIDEBAR_W src/shell` finds only the default's use).
- [ ] A14. **Narrow window.** At `SHOT_SIZE=900x800` with W saved as 400,
  the sidebar shows 180 and the history keeps at least 420.
  `settings.json` still says 400, and widening the window to 1440
  shows 400.
- [ ] A15. **Keyboard.** Tab reaches the edge after the sidebar's last
  section, and its focus line shows. → / ← change W by 16 and ⌥ by 64,
  each saved. A screen reader hears "Resize the sidebar, 236 points".
- [ ] A16. **Cursor.** The edge's style has `Cursor::ColResize` and no
  pointing hand. Verify it on the view's style in a test; cursors are
  not in shots.
- [ ] A17. **Motion numbers.** §10 holds the measurements of §7.2. The
  slide's first movement is unchanged, and its longest frame is at most
  one frame worse than 0.1.19.
- [ ] A18. **Build.** `cargo build` and `cargo test` pass, apart from the
  known flakes (`branches_rename_delete_and_track`, `sidebar_virtual`,
  `index_lock`, `row_focus`). `tests/settings.rs` presses Teal under
  Repositories, not Appearance, and expects `repo_accents`. Version
  0.1.20, commit `0.1.20: …`. docs/design/settings.md gets a "Since
  then" note pointing here.

## 9. Tests to add

- Unit (`settings.rs`):
  - `repo_accents` round-trips;
  - an unknown hue reads as Auto, and the rest of the file is kept;
  - the old `accent` key is ignored and not written back;
  - `sidebar_width` defaults, is clamped, and a non-number is 236;
  - `sidebar::clamp(w, row)` at 1440 and 900 wide.
- Unit (`ui::theme`, done): `every_accent_reads_in_both_appearances_and_none_is_another`,
  `auto_spreads_names_over_the_ten_and_never_moves`.
- `tests/repo_accent.rs`:
  - pick, Auto and the file (A7);
  - the shown repository's `primary` and `sidebar` tokens after a tab
    switch;
  - a monogram's fill per repository.
- `tests/sidebar_width.rs`: A11, A12, A13 (zoom), A14, A15.

## 10. Results (the implementer fills this in)

Method of `rail-first-show.md` §9: `nsh test --target macos`, a dev build
(unoptimized, debug assertions on), a fake `HOME` whose `workspace.json` is
restored before every launch, `GITHAGO_RAIL_TRACE=1`, `NSH_FPS=hidden`, a
launch, 6 s, one press on the tab, 3.5 s. 0.1.19 is a `git worktree` at
`6f677a2` built the same way. Five launches each (0.1.19 crepe has six: the
cold first run is kept); medians, worst in brackets. Crepe: alpha plus
`cookieplace/crepe`, start on alpha, press crepe (unread, heavy: its first
read is held for the slide). Light: alpha/beta/gamma (5 commits each),
start on gamma, press beta (unread, not held). This host's sampler
(`request_animation_frame` plus a read of `y`) is about 45 ms apart, so the
floors are those of `rail-first-show.md` §9.

| Measure | crepe 0.1.19 | crepe 0.1.20 | light 0.1.19 | light 0.1.20 |
|---|---|---|---|---|
| press to the slide's first movement (first `y` that differs, ms) | 177 (200) | 163 (193) | 168 (173) | 135 (139) |
| N's commit: press to pane made, pane only on 0.1.19 / pane + token swap on 0.1.20 (ms) | 34 (38) | 38 (46) | 35 (48) | 36 (40) |
| slide's longest gap between `y` samples, up to the landing (ms) | 54 (87) | 48 (56) | n/a (lands at once) | n/a (lands at once) |
| longest gap between `y` samples in the whole trace, the first read's drain after the landing (ms) | 627 (658) | 649 (660) | 61 (77) | 44 (49) |
| press to `land` (ms) | 282 (287) | 289 (295) | 49 (74) | 49 (55) |

A17, read from the numbers:

- The slide's first movement is not later on 0.1.20 (163 against 177 ms on
  crepe, 135 against 168 ms on the light tab; the host's 45 ms sampler
  floor is larger than these differences, so "unchanged", not "earlier").
- Moving the token swap into N adds 4 ms at the median on crepe (34 to 38)
  and 1 ms on the light tab (35 to 36), well under a frame (17 ms), so the
  swap stays in N.
- The slide's own longest gap is no worse (48 against 54 ms on crepe). The
  longest gap in the whole trace is the first read's landing, which
  `rail-first-show.md` §9 already describes for an unread crepe (the
  drain of 500 to 650 ms after the landing): 627 on 0.1.19 and 649 on 0.1.20,
  22 ms apart, inside the spread of the runs themselves (604 to 658 and
  610 to 660); it is after the slide ends, in both builds.

Differences from the criteria, found while building:

- A13: at 125 % on a 1440 pt window the sidebar is held to 268 pt at 100 %
  (the side pane and the history keep 700), so a drag of +60 from 236 stops
  at 268; the +60 / zoom rule holds below the cap (tested with +30 at 125 %,
  +60 at 75 %).
- A14: at 900 wide the sidebar shows 180 as written, but the history keeps
  322, not 420: the side pane's own rule (it takes 280 / 700 of what the
  sidebar leaves when the room is under 700) is unchanged.
- A1: colours sampled from screenshots drift by up to 7 per channel on the
  saturated hues (display colour management); the tokens installed are exact
  (`tests/repo_accent.rs`, the theme unit tests).
- The edge is two views: the Tab stop in the sidebar (`sidebar-edge-stop`,
  the adjustable heard by screen readers) and the 8 pt `sidebar-edge` over
  the panes row, which draws above the history. Raising the sidebar with
  `z_index` would have moved it in the Tab order.
- Tab stops: `tests/blame_keys.rs` counts one more Shift-Tab (the edge).
