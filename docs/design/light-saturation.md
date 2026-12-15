# A more saturated light graph, second step

Amends `docs/design/graph-bands.md` (§ Tokens, band strengths),
`docs/design/redesign.md` (§2.6 lane colours, §2.7 ref chips, the token
table) and follows cc0b036 ("0.1.1: a more saturated graph in light").
Code: `theme.json` (`light.lane-0` to `light.lane-7`), `src/ui/theme.rs`
(`BAND`, `BAND_SELECTED`, `LANE_TINT`, `lane_tint`, `stash_band`),
`src/ui/controls.rs` (`ref_chip`, the `tint` line).

The user asked, after cc0b036: "라이트테마에서 채도 더 높여줘" (make the
light theme more saturated still). Dark is not touched.

## 1. Goal

In the light appearance, everything painted from the lane palette reads in
clearly saturated colour, not pastel: lines, node rings, row bands, the
row bar, ref chips, ref-stack edges and the Insights charts. The user reads
the history as before; they can tell branches apart at a glance from the
band colour alone, without looking at the lines.

### Before (shot today on crepe, 1440 × 900)

- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/now-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/now-dark.png`

What they show: in light, the lines and rings are already vivid, but the
row bands (18 % of the lane) and the chips (16 %) are pale washes. Blue,
orange and teal bands read as lavender, peach and mint. In dark, the same
alphas over `#161618` read as deep, saturated colour; dark is where the
user wants light to get to.

### Mock of this brief (values below applied temporarily, then reverted)

- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/mock-light.png`
- `/private/tmp/claude-501/-Users-biscuit-git-personal-githago/0e915815-e584-478f-8010-8ec8a03e4140/scratchpad/mock-insights-light.png`

(The mock raised `LANE_TINT` in both appearances for speed. The build
raises it in light only; see §4.) The scratchpad is temporary: re-shoot
before building if these are gone.

### Where the saturation can come from

The light lanes are at the sRGB gamut edge **for their current lightness**
(cc0b036). Their lightness is pinned by the 3:1 floor against `background`,
`muted` and `selection`. So there are two levers left, and this brief uses
both:

1. **Move each lane's lightness to its hue's chroma peak inside the 3:1
   floor.** Blue and violet peak darker (more chroma *and* more contrast);
   magenta, rose, gold, green and orange peak a little lighter, down to the
   floor. Measured in OKLCH: blue +17 %, magenta +15 %, violet +10 %, rose
   +6 %, gold +6 %, green +4 %, orange +2 %, teal +1 %. Teal and orange are
   gamut-bound at 3:1; they cannot go further without failing contrast.
2. **Raise the light alphas** of the band and the chip fill. This is the
   bigger visible change: the band is most of the coloured area on screen.

### How each principle is served

| Principle | In this design |
|---|---|
| Clean, light, open, fast | No new element, line or layer. Token values only; nothing is computed per frame (alphas are constants, colours come from `theme.json`). |
| Celebrate typography | Chip text stays `foreground` 12 pt medium; its contrast on the deepest chip fill stays above 6:1, so type still leads over colour. |
| Alive in motion | Unchanged: the band's colour transition on selection (`motion::FAST`, ease-out) now travels a larger step (26 % to 44 %), so the selection reads more clearly as it moves. |
| Content, not chrome | The colour sits on the content (the history's branches), not on toolbars or frames. Accents, sidebar, dock and the rest of the chrome keep their neutral greys. |
| Authentically digital | Flat colour at the gamut's edge: no gradients, bevels or shadows added. The one existing soft edge (the message column's shadow) is unchanged. |

## 2. Layout

Nothing moves. Every size, inset and position in `graph-bands.md` and
`history-rows.md` stays (bands 26 pt tall with 4 pt insets, 3 pt bar,
20 pt chips). Only colours change.

## 3. Components

No new control and no new variant.

- `ui::controls::ref_chip`: its fill becomes `t::lane_tint(lane, head)`
  (new signature, §4) in place of `t::lane(lane).opacity(tint)`. Its
  states are unchanged apart from the fill strength:

  | State | Fill | Glyph | Text |
  |---|---|---|---|
  | Rest | `lane_tint(L, false)`: light 24 %, dark 16 % | `lane(L)` | `foreground` |
  | HEAD | `lane_tint(L, true)`: twice rest (light 48 %, dark 32 %) | `Check` in `lane(L)` | `foreground` |
  | Hover / pressed | The row's own `muted` / `secondary` wash; the chip does not react on its own (unchanged) | | |
  | Selected row | `background` (unchanged) | `lane(L)` | `foreground` |
  | Focused | No ring (the row's selection marks it; unchanged) | | |
  | Stash | `secondary` (unchanged) | `muted_foreground` | `foreground` |
  | Disabled | n/a | | |

- `ref_stack` edges (`t::stack_edge`, 56 % / depth): unchanged alpha; they
  pick up the new lane values.
- History rows (`row_band`, `row_bar`, the canvas lines and rings): no code
  change beyond the token and constant values.
- Insights charts (`ui::charts`, `t::lane(0)` and lane hues per bar):
  no code change; they pick up the new lane values.

## 4. Tokens

### Changed in `theme.json` (light only; dark values stay as they are)

| Token | Light now | Light new | Min contrast vs `background` / `muted` / `selection` | Dark (unchanged) |
|---|---|---|---|---|
| `lane-0` blue | `#2866fe` | `#0145fe` | 5.60 | `#6b99ff` |
| `lane-1` orange | `#e15b00` | `#e75e03` | 3.07 | `#ff8815` |
| `lane-2` teal | `#00988a` | `#049a8c` | 3.06 | `#00c9b7` |
| `lane-3` magenta | `#d101a3` | `#fd05c6` | 3.06 | `#f062cb` |
| `lane-4` green | `#449300` | `#499b03` | 3.08 | `#81cd15` |
| `lane-5` violet | `#803aff` | `#7804fe` | 5.66 | `#a687ff` |
| `lane-6` gold | `#a87500` | `#b67f03` | 3.05 | `#e9b100` |
| `lane-7` rose | `#ec0553` | `#fe055a` | 3.42 | `#ff6e89` |

Method: for each lane's OKLCH hue, the lightness with the largest in-gamut
chroma whose colour holds at least 3.05:1 (a margin over the 3:1 floor for
rounding) against all three grounds, at 99.5 % of that gamut chroma. The
hue order (blue, orange, teal, magenta, green, violet, gold, rose) and so
the warm/cool alternation are unchanged. Magenta (341°), rose (14°) and
violet (292°) stay well apart in hue.

### Changed in `src/ui/theme.rs` (constants, `(light, dark)`)

| Constant | Now | New | Note |
|---|---|---|---|
| `BAND` | `(0.18, 0.16)` | `(0.26, 0.16)` | lane bands at rest |
| `BAND_SELECTED` | `(0.34, 0.32)` | `(0.44, 0.32)` | the selected row's band |
| `STASH_BAND` (new) | | `(0.18, 0.16)` | stash rows keep today's neutral strength: grey is not a hue and should stay quiet |
| `STASH_BAND_SELECTED` (new) | | `(0.34, 0.32)` | as above |
| `LANE_TINT` | `0.16` (both) | `(0.24, 0.16)` | becomes a pair; the HEAD chip still takes twice it |

`lane_tint(i)` becomes `lane_tint(i: usize, head: bool) -> AdaptiveColor`
returning the lane at `LANE_TINT` (twice that for HEAD), per appearance,
the same way `band_of` builds its pair. `ref_chip` calls it instead of
computing `tint` itself. `stash_band` reads the new stash constants instead
of `BAND` / `BAND_SELECTED`. Update the doc comments that quote the old
percentages, and the tables in `graph-bands.md` (§ Tokens and the state
table) and `redesign.md` (§2.6 measured range: light 3.05–5.66; §2.7 "lane
hue at 16 %"; the token table).

### Checked

- Chip text: `foreground` (`#1d1d20`) on the deepest light chip (HEAD, 48 %
  of the new lanes over white) is at least 6.49:1 (magenta); at rest
  (24 %) at least 10.7:1.
- Chip glyph on its own fill is decorative next to the chip's name; it was
  already under 3:1 (2.97 rest, 1.91 HEAD) and becomes 2.38 rest, 1.63
  HEAD. The name carries the meaning, so this is accepted; HEAD also has its
  `Check` shape.
- The selected band is 18 points of alpha above the resting band (was 16),
  so a selected row still steps clearly from its neighbours.
- No colour appears outside `theme.json`; the alphas are the existing
  `opacity()` pattern.

### Out of scope

The accents (`primary`, `accent-*`), `added` / `modified` / `deleted`,
`ref-chip` / `ref-chip-ink` and the avatar palette stay. Avatars carry white
initials whose contrast sets their lightness, and the accents are chrome,
which principle 4 keeps quiet.

## 5. States

| State | What it looks like |
|---|---|
| Empty (no commits) | Unchanged: no bands or chips to colour. |
| Loading (skeleton rows) | Unchanged: `skeleton` grey, no lane colour. |
| Error | Unchanged. |
| Long text | Unchanged: chip names truncate as before; the deeper fill does not change their width. |
| Many items (crepe, 17k commits, about 60 lanes) | Same as now with the new values; the eight hues repeat by `lane(i % 8)`. Constants only, so no cost per row. |
| Stash rows | Neutral grey band at today's strength (18 % / 34 %), now visibly quieter than the lane bands. |
| Work in progress row | Unchanged: hollow ring, no band. |
| Keyboard focus | Unchanged: no ring; the selection wash and the deeper (44 %) band mark the row. |
| Hover / press | The `muted` / `secondary` wash shows around the band as before. |
| Dark appearance | Pixel-identical to today. |

## 6. Keyboard and accessibility

No change to shortcuts, tab order or accessible names. Colour still never
carries meaning alone: lanes have position and lines, chips have names and
glyphs, HEAD has its `Check` glyph and its ring. Every lane keeps at least
3:1 against every ground it is drawn on, and chip text keeps at least
6.4:1. Increase contrast (if honoured elsewhere) is unaffected.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Row selected / deselected: band 26 % to 44 % (and back) | Existing colour transition on the band (`transition_colors`) | `motion::FAST`, ease-out (unchanged) | Jumps (unchanged) |
| Ref chip on a selected row: tint to `background` | None, as now: the chip follows the row's selection instantly | | |
| Appearance switch (light / dark) | None: the system swaps the palette in one frame, as every other token does | | |
| New token values at launch | None: static values, nothing animates | | |

Nothing new moves; the existing motion is honoured as before.

## 8. Acceptance criteria

Shoot `scripts/shot.sh /Users/biscuit/git/cookieplace/crepe <out> history light`
and `... dark`, plus `insights light`, and compare with the before shots.

- [ ] Light history: row bands read as clear colour (blue, orange, teal,
      green, magenta…), not pastel; sampled resting blue band is about
      `#c2d2ff` and resting orange about `#f9d8c3` (24–26 % of the new lane
      over white).
- [ ] Light history: the selected row's band is visibly deeper than its
      neighbours (about 44 %), and the transition still animates.
- [ ] Light lanes sample at the new `theme.json` values (blue line
      `#0145fe`, magenta `#fd05c6`, violet `#7804fe`, rose `#fe055a`, …).
- [ ] Light ref chips are a deeper tint of their lane (24 %); the HEAD
      branch's chip is deeper again (48 %) with its `Check`; chip names stay
      crisp dark text.
- [ ] A stash row's band (stash scene) is neutral grey at today's strength,
      quieter than lane bands.
- [ ] Dark history and dark chips are pixel-identical to the before shot
      (same lanes, 16 % / 32 % bands, 16 % chips).
- [ ] Insights (light): the commits chart and contributor bars use the new
      lane colours; nothing else in the pane changes.
- [ ] Sidebar, rail, dock, toolbar, accents and avatars are unchanged in
      both appearances.
- [ ] No raw colour in Rust; `theme.json` holds every new value;
      `graph-bands.md` and `redesign.md` tables quote the new numbers.
- [ ] Scrolling and selection on crepe feel as before (constants only).
