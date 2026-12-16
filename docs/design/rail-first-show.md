# The rail's selection on a tab's first showing

A fix to the repository rail (`src/shell/rail.rs`, rail.md, redesign.md
2.2). Scope: the selection fill's slide when a tab is shown for the first
time, and nothing else. Version 0.1.18.

## 1. Goal

Pressing a tab that has not been read yet (its first showing this run)
must move the selection fill exactly as pressing a tab that has been read
does: one quick, even slide of `motion::BASE` that settles on the tab and
stays. The user does not have to wait longer for the repository to show
than they do now.

The user reports the slide **stutters or starts late, and flickers**, only
for a tab's first showing. Switching between tabs already read is smooth.

### What the code says today (to confirm, not assume)

- The fill (`selection()`) is one absolutely placed view behind the tabs.
  Its `translate_y` is an `animated_value` moved by
  `y.timing(to, motion::BASE, EaseInOut)` from an effect on `at` (the shown
  tab's index). The value moves on the UI thread with no engine work per
  frame, but **any long batch the UI thread applies during the slide still
  stops it**: frames are not drawn while a batch drains.
- `Workspace::show` sets `active`, then `Store::shown()` starts the tab's
  read. The window's `dynamic` (shell/mod.rs `window()`) makes the
  repository pane again on every switch, read or not. For a read tab it
  mounts the full history in the press's own commit; for an unread tab it
  mounts the skeletons, and the **first read lands later, in a second
  commit**: on crepe that is the history's first page, the sidebar's
  lists and the entrance's start (perf-pass.md §9.3: first-commit drain
  130–144 ms). If the read finishes inside the 240 ms slide, that drain
  lands mid-slide: the fill freezes, then jumps to catch up. That is the
  likely "stutters / late".
- Flicker candidates, none confirmed:
  - **F1, hover over the selection.** A tab's hover fill (`secondary`,
    drawn by the tab button, which sits *above* the selection fill)
    covers the selection fill. The pressed tab is under the pointer, so
    the white (light) / `#2c2c31` (dark) fill slides in and disappears
    under a grey one on arrival. Seen in today's screenshots in both
    appearances: the tab just pressed shows `secondary`, not
    `rail-selection`. This happens for read tabs too, but a stalled slide
    makes it read as a blink.
  - **F2, the branch line pops in.** An unread tab hides its branch line
    (`opacity 0` until `store.loaded`); the first read flips it to 1 with
    no transition, beside the arriving fill.
  - **F3, a remount.** `selection()` (or the tab list's `each`) made
    again during the first mount would restart the fill from its initial
    `y`.
  - **F4, two targets.** `at` changing twice (an old index, then the new
    one) would aim the fill twice.
  - **F5, the rail re-rendered** by something the first read sets.
  - **F6, a stall alone**: a 130 ms freeze and a jump can read as a blink.

## 2. Layout

Unchanged. For reference (points at the 100 % zoom step, before
`theme::zoom::BASE`'s 0.9):

| part | value |
|---|---|
| a tab | `TAB_H` 44 high, 2 pt (`TAB_GAP`) between tabs, 8 pt margin and 8 pt padding each side, `radius::md` |
| the selection fill | 44 high, 8 pt in from each side of the rail (40 wide folded), `radius::md`, `rail-selection` |
| fill position | `index × (TAB_H + TAB_GAP)` from the list's top, `translate_y` only (no layout change) |

Nothing moves horizontally, nothing changes size; the pane beside the
rail is not affected by the slide.

## 3. Components

No new control or variant. Changes to existing parts in `rail.rs`:

**Rail tab** (`tab()`, a `nsh_base::button`, role Tab):

| state | fill | text |
|---|---|---|
| rest | none (rail shows through) | name Body Regular, branch Meta `muted-foreground` |
| hover, not selected | `secondary`, `INSTANT` colour transition (as now) | as rest; Close shows |
| hover, **selected** | **none of its own: the selection fill shows through** (new; was `secondary`, which hid the selection) | name Medium; Close shows |
| pressed | as hover | as hover |
| selected | the selection fill under it | name Medium |
| keyboard focus | `focus_ring` (as now), on top of either fill | as above |
| disabled | not used | |
| unread (never shown) | as rest; branch line hidden, height kept | name Body |
| first read lands | branch line **fades in** `FAST` (new; was a jump) | |

Implement the selected-hover rule by giving the hover fill only to the
tab that is not active (for instance `style_when(active, …)` clearing the
hover background, or the hover background reading `active()`), not by a
new token.

**Selection fill** (`selection()`): unchanged look. It must be made
once per window and aimed once per change of the shown tab (see §8).

## 4. Tokens

Uses `rail`, `rail-selection`, `secondary`, `muted-foreground`,
`motion::INSTANT` / `FAST` / `BASE`, `radius::md`. No new token, no raw
colour. `theme.json` is unchanged.

## 5. States and how each behaves

| state | behaviour |
|---|---|
| **First showing of a tab** (press, ⌘1…⌘9, Open repository adding one, a close showing an unread neighbour) | The fill slides `BASE` at full frame rate. The pane beside it is made on the next frame (§7.2 N), with its skeleton (the skeleton's own `REVEAL_DELAY` rule unchanged). The first read's result of a **heavy** repository (weight 600 or more: commits + refs + changed files, `slide::HEAVY`) is applied **no earlier than the slide has settled** (the hold, §7: the first frame the fill is within a point of its stop, or its end); if it is ready earlier it waits, if later it lands as now. A light repository is not held: its drain is a frame or two, and it lands as soon as it is read. Then the history's entrance plays. |
| **Showing a tab already read** | The hold does not apply. The pane is made on the next frame too (N covers every tab; measured in §9). |
| **Closing the shown tab** | The next tab's pane is made at once (the old one is gone). If the next tab takes the closed one's place in the rail, the fill does not move and **no slide begins**: nothing is held; if it is the one above, the fill slides a step and the hold applies. |
| **Loading** | The skeleton rule is kept unchanged: it shows once `REVEAL_DELAY` has passed since the load began and until the rows land, held or not. A held read keeps its skeleton: the slide (240 ms) outlasts `REVEAL_DELAY` (150 ms), so hiding the skeleton for a read that finished early left the pane blank for most of the slide (see §9, mid-size). A light read is not held: the skeleton rule and the rows are as before the hold. |
| **Error** | A failed first read is held the same way and shows its error bar after the slide; nothing else changes. |
| **Rapid presses** (A → B → C inside 240 ms) | The fill retargets from where it is each time (one `timing` per press, from the current value). The hold follows the **latest** slide: a read for B lands when C's slide ends, into a pane that is no longer shown (cheap). |
| **Tab closed while held** | The held landing is dropped: `is_closed()` is checked after the wait, not before. |
| **Many tabs** (the list scrolls) | Unchanged; the fill lives in the scroll content and slides with it. |
| **Long names** | Unchanged (truncate). |
| **Settings shown** | Unchanged: the fill fades out `FAST`; a press leaves Settings and the fill fades back and slides. |
| **Folded rail** | Same behaviour, 40 pt wide fill. |
| **Zoom step** | Unchanged: the fill jumps with the tabs, no slide, so no hold. |
| **Reduced motion** | The fill jumps (`y.set`, as now) and **there is no hold**: the first read lands as soon as it is ready, exactly as today. |
| **Launch** | The shown tab's fill is placed, not slid; no hold. |

## 6. Keyboard and accessibility

Unchanged: tabs are `AccessibilityRole::Tab`, `selected` follows the shown
tab, ⌘1…⌘9 show tabs by position, ⌘W closes, Tab order is the rail's
top-to-bottom order (tabs, Open repository, Clone from GitHub, Settings,
the fold chevron). The fill stays `accessibility_elements_hidden`. The
selected state changes at the press, not at the slide's end; screen
readers hear it at once. Keyboard focus keeps its ring over the fill.

## 7. The fix, chosen by measurement

### 7.1 Measure first

Add a debug-only probe (`#[cfg(debug_assertions)]`, on only with
`GITHAGO_RAIL_TRACE=1`, in the style of `entrance::probe` and
`git::probe`), logging to stderr with milliseconds since the press:

1. `press` at `Workspace::show` (id, whether the tab was ever read).
2. `target` each time the selection effect aims the fill (`to`, and a
   running count per press: must be 1).
3. `mount` each time `selection()`'s body runs (must be 1 per window), and
   each time a rail `tab()` body runs (must not run on a first read).
4. `y` on every animation frame from the press until `BASE + 100 ms`
   (a `request_animation_frame` loop reading `y.value().await`): the
   gaps between samples are the slide's frames.
5. `land` when the first read's batch is applied, and `rows` when the
   history's entrance starts (`entrance::probe::started`).

Run it with `NSH_FPS=hidden` too, so the `nsh::fps` line of that second
gives `frame` max, `drain` max and `items`. `app.press` in an nsh test
waits for quiet, so mid-slide screenshots are impossible; the log is the
evidence. Drive the presses from a temporary `.nsh/` test (`nsh test -v`
shows the app's stderr), with:

- small: the scratch workspace (alpha / beta / gamma) under a fake
  `HOME`, start on gamma, press beta (unread) and alpha (read once
  before) in separate launches;
- large: a workspace of alpha + `/Users/biscuit/git/cookieplace/crepe`,
  start on alpha, press crepe (unread), relaunch, press crepe after
  having shown it once (read).

Five launches each; medians and worst. Record the cause each flicker
candidate F1–F6 turned out to be (yes / no, with the log line).

### 7.2 Fix by cause

| finding | fix |
|---|---|
| A long drain lands during the slide (the first read's commit) | **H, hold the landing.** `Workspace::show` notes when the slide it starts ends (`now + BASE`, latest press wins; none under reduced motion, at launch or on a zoom step). The **first** read of a store (never shown before) whose snapshot is heavy (`slide::HEAVY`, 600: commits + refs + changed files; light ones land at once, review round 2) applies its result no earlier than that time: the git read starts at the press as now, only the UI batch waits. Wait with a timer, not a busy loop; re-check `is_closed()` and the load generation after the wait (specs/LazyTabs.tla and specs/Watcher.tla still hold: the hold is only a later `Finish`). |
| The press's own commit is long (the pane swap), so the slide starts late or jumps at its start | **N, the slide goes out alone.** The press's commit carries only the rail's changes (`active`, the fill's `timing`, the name's weight); the repository pane (`shown` in `window()`) is made again on the next frame, for every tab. A closed tab's pane and every pane under reduced motion go at once. It delays the pane by one frame. |
| `target` > 1 per press, or `mount` > 1 | **R**: remove the double update or the remount (stable keys, `at` read once, no `when`/`dynamic` around the fill). |
| The rail's tabs re-render on the first read | Narrow what they read (memo the branch name; the tab reads `loaded` only for its branch line's opacity). |
| F1 (hover over the selection) | Always: the selected tab has no hover fill (§3). |
| F2 (the branch line pops) | Always: it fades in `FAST`. |

### 7.3 What it may cost

The hold can delay the history only when the read finished before the
slide ended, by at most the slide's remainder (≤ 240 ms from the press,
so the history never shows later than press + `BASE` + one frame for
that reason). On crepe the read and the slide overlap; record the
before/after numbers. If the screen-shown time (press → `rows`) gets later
by more than one frame (17 ms at 60 Hz) on crepe, say how much in §9 and
why it is worth it. Small repositories are not held at all (review round 2:
holding them left the pane empty for about 250 ms, with no skeleton and no
rows, which is worse than the cheap drain it avoided): they land when read.

## 8. Motion inventory

| change | tool | timing | reduced motion |
|---|---|---|---|
| Selection fill to the shown tab | `animated_value` `timing` on `translate_y`, one per press, from the current value | `BASE` 240 ms, ease-in-out | jumps (`set`) |
| First read's landing | none: held until the slide ends (H), so the slide is never interrupted | lands at max(read done, the fill's settling, about 0.9 `BASE` after it starts) | not held |
| History entrance on the first read | as now (`ENTRANCE`), starts at the landing, after the slide | `ENTRANCE` 420 ms | at once |
| Skeleton | as now, only while the read is running past `REVEAL_DELAY`; fades out `FAST` | `REVEAL_DELAY` 150 ms, `FAST` | as now |
| Branch line of a tab, first read | `transition_opacity` 0 → 1 | `FAST` 180 ms, ease-out | at once |
| Name weight Regular → Medium | none: weight does not interpolate; changes at the press | at once | at once |
| Hover fill on a tab not selected | `transition_colors` | `INSTANT` 120 ms | as now |
| Hover on the selected tab | none: no hover fill (the selection is the state) | | |
| Repository pane | as now (`motion().entering(fade())`), on the next frame after the press (N) | `FAST` | at once |
| Settings shown / left | fill opacity, as now | `FAST` | at once |
| Zoom step | fill jumps, as now | | |

Slide frame budget: every frame of the slide within two display
refreshes (no gap over 17 ms at 120 Hz, 34 ms at 60 Hz), the first
movement within one refresh of the press's commit, `y` monotonic from
start to target (never back, never restarting from 0).

## 9. Results

Measured on the `nsh test --target macos` host, a dev build (optimized,
debug assertions on), `GITHAGO_RAIL_TRACE=1` and `NSH_FPS=hidden`, five
launches each (`scripts` in the scratchpad, not kept: a temporary
`.nsh/` test that opens a fake `HOME` with a `workspace.json`, waits 5 s,
presses the tab, waits 3 s). "before" is the same build with
`GITHAGO_RAIL_NOHOLD=1` (no hold, no deferred pane: the slide as it was);
"after" is the default of round 0 (the build before the review, pane deferred to the slide's end; round 1's numbers are below). Small: alpha/beta/gamma (5 commits each), start on
gamma, press beta (unread). Crepe: alpha + `cookieplace/crepe`, start on
alpha, press crepe (unread). Crepe read: crepe, then alpha, then crepe
again (the numbers are of the last press). This host draws about 22
frames a second to the trace's sampler (a sample is a `request_animation_frame`
plus a read of `y` on the UI thread: about 45 ms apart even when nothing
stalls), so "gap" has a floor of about 45 ms here, not 17 ms; the rule
"within two display refreshes" is checked against that floor. Medians,
worst in brackets.

| measure | small, unread: before / round 0 | crepe, unread: before / round 0 | crepe, read: before / round 0 |
|---|---|---|---|
| fill targets per press | 1 / 1 | 1 / 1 | 1 / 1 |
| `selection()` mounts per press | 0 / 0 (one at launch) | 0 / 0 | 0 / 0 |
| rail `tab()` bodies run per press | 0 / 0 | 0 / 0 | 0 / 0 |
| press to first `y` change (ms) | 148 (166) / 94 (98) | 221 (820) / 90 (101) | stalled, see below |
| longest gap between `y` samples while sliding (ms) | 47 (51) / 50 (91) | 565 (704) / 49 (52) | one sample only |
| `y` samples during the slide | 6 / 6 | 3 (2 to 6) / 7 | 1 / 1 |
| `y` monotonic | yes / yes | yes / yes | yes / yes |
| `nsh::fps` frame max / drain max (ms) | 74 / 45 // 46 / 2 | 516 / 54 // 524 / 3 | 456 / 453 // 463 / 0 to 561 |
| press to `land` (ms) | 27 / 274 | 133 / 285 | 154 / 152 |
| press to `rows` (ms) | 28 / 300 | 146 / 318 | not traced |
| press to pane made (ms) | 1 / 300 | 1 / 317 | 1 / 1 |
| skeleton shown | no / no | no / no | no / no |

`rows` is when the entrance's effect ran, not when it was drawn: on crepe
the commit that follows it drains for about 500 to 650 ms in this build
(`frame` max). The first frame drawn after `rows` is a better proxy for
"the history shown": small 100 ms before, 360 ms after; crepe about 760 to
820 ms before (three of five runs sampled earlier, so no number), 830 to
915 ms after.

### Causes (F1 to F6)

- **F6, a stall: yes, and it is the whole stutter.** Before, crepe unread:
  `press` 0.0, `target` 0.2, `pane` 1.2 (the pane's skeletons), `y 0.00`
  at 115.9, `land` 133.3, `rows` 145.7, next `y 27.84` at **819.8 ms**.
  The slide is frozen from about 100 to 820 ms: the first read's landing
  (first page of the history, the sidebar lists, the entrance) is one
  UI batch of 500 to 650 ms in this build and no frame is drawn while it
  drains; the fill then jumps. On small repositories the same landing is
  27 ms, which only delays the first movement (148 ms median before).
- **F1, hover over the selection: yes.** Before, the pressed tab under the
  pointer showed `secondary` over the fill (both appearances). Fixed:
  the hover fill is clear on the shown tab; screenshots of a tab just
  pressed show the white (light) and `#2c2c31` (dark) selection fill.
- **F2, the branch line pops in: yes** (opacity 0 to 1 with no
  transition). Fixed: it fades in `FAST`.
- **F3, a remount: no.** `mount` is logged once, at launch; none after a
  press (`tests/rail_first_show.rs`, `mount` count 0 since the press).
- **F4, two targets: no.** One `target` line per press, in every run.
- **F5, the rail re-rendered: no.** No `tab` line (a `tab()` body) after a
  press, in every run.

### Fixes applied

- **H, the hold.** `Workspace::show` begins a slide (`store::slide`, the
  press's number; none under reduced motion or when the tab shown is
  already the active one); the rail ends it at the first frame the fill's
  `y` is within one point of its target, or when the fill's own animation
  ends (`y.timing(..)`'s `AnimationEnd`), or at once when the fill jumps or
  does not move, with a safety end at `BASE` + 500 ms. The first read of a
  store (`Store::shown`, never read before) reads at the press as before
  but applies its result only once no slide is running (`slide::ended()`, a
  waker, not a poll); `is_closed()` and the load generation are checked
  after the wait, as they were. The end is read from `y` itself, not
  timed from the press: the press's own commit delays the animation's
  start by about 30 to 100 ms here, and a timer from the press landed the
  drain at the slide's 50 to 60 %.
- **N, the pane goes one frame after the press, for every tab.** `shown`
  (the window's repository pane) follows `ws.active` on the next frame, so
  the press's commit carries only the rail's change. A closed tab's pane
  and the panes under reduced motion are not deferred. (Round 0 of this
  change deferred the pane of an unread tab to the slide's end plus a
  frame, about 300 ms; the review found the old repository's pane kept
  its toolbar title, its Store context and its keyboard input for that
  long, which the brief does not allow.)
- **No slide where nothing moves.** `Workspace::close` begins no slide
  when the tab after the closed one takes its place in the rail, and the
  selection effect ends the slide at once when the fill's target is where
  it already is. Before, closing the shown tab held the next tab's first
  read, and its pane, for a no-op 240 ms animation.
- **Skeleton.** A held read no longer sets `Store::quiet` (review round 3).
  On a mid-size repository (800 commits, 1 branch, dev build) the read was
  done at 56 ms and held to `land` at 278 ms; with the skeleton hushed the
  pane showed its toolbar and headers over empty lists for about 250 ms.
  Now the skeleton shows from `REVEAL_DELAY` (150 ms) until the rows land,
  as for any load past 150 ms. The price of the hold on such a repository
  is about 220 ms later rows (56 ms without the hold, 278 ms with it),
  behind a skeleton. `slide::HEAVY` (600) is not calibrated between 3
  commits and crepe; it is a guess, not a measurement.
- **Hover** (F1) and **branch fade** (F2) as above.

### Review round 1: numbers

Same host, same method (dev build with debug assertions, `GITHAGO_RAIL_TRACE=1`,
`NSH_FPS=hidden`, five launches each, medians, worst in brackets; the
y-gap is taken between samples up to the landing, since the sampler also
runs 100 ms past the slide's end and the freeze after the landing is
the drain, not the slide). "Round 0" is the build the review was
written against (pane deferred to the slide's end).

| measure | small, unread: round 0 / now | crepe, unread: round 0 / now | crepe, read: round 0 / now |
|---|---|---|---|
| press to pane made (ms) | 300 / 27 (30) | 317 / 29 (32) | 1 / 32 (36) |
| press to first `y` change, as sampled (ms) | 94 / 118 (128) | 90 / 161 (181) | stalled / 171 (182) |
| longest gap between `y` samples while sliding, up to the landing (ms) | 50 / 70 (87) | 49 / 49 (53) | one sample only / 48 (54) |
| `y` samples before the landing | 6 / 4 to 5 | 7 / 4 | 1 / 7 to 8 |
| press to `land` (ms) | 274 / 278 (280) | 285 / 268 (280) | n/a |
| press to `rows` (ms) | 300 / 279 (280) | 318 / 280 (293) | n/a |
| `nsh::fps` frame max (ms) | 46 / 39 (43) | 524 / 532 (552), after the landing | 463 / 73 to 77 (4 of 5 runs; 547 in one) |

What the table says:

- **Pane, A5 and the brief's N.** The pane is made 25 to 35 ms after the
  press (one frame of this host, 45 ms floor), where round 0 made it at
  300 ms. The toolbar title, the Store context and the keyboard follow the
  press; after a close the closed tab's pane is gone at once.
- **A5, crepe read.** With N applied to read tabs the swap no longer
  freezes the slide: frame max 73 to 77 ms (was 456 to 463 ms, one `y`
  sample), 7 to 8 samples with the longest gap 48 ms. One run in five had
  a 547 ms frame after the slide (not during it; the sampler's gaps were
  still at most 54 ms); I could not tie it to the press. Crepe unread now
  has the same gaps (49 ms), and its first movement is as late as the read
  tab's (161 against 171 ms), 70 ms later than round 0 for the unread tab:
  the pane's skeletons are made in the next frame, before the animation
  starts, and the sampler's 45 ms floor applies to both.
- **Crepe unread: the freeze is after the slide.** One run's trace:
  `y` 0.00 at 90, 11.80 at 132, 24.24 at 177, 34.04 at 224, 40.77 at 265 (the
  last sample within a point of 41.5), `land` at 265, `rows` at 277, next
  `y` (41.50) at 873. The drain of the first read's 17k items is one
  batch of about 530 to 550 ms; it now starts when the fill is a pixel
  from its stop, so no frame of the slide is lost to it, and the last
  sub-pixel of the fill waits for it.

### After the fix, against the criteria

- A5, crepe unread: one target, no remount, `y` monotonic, the longest gap
  between `y` samples before the landing 49 ms (53), the first movement
  161 ms (181) as sampled, against 565 ms (704) and 221 ms (820) before
  the whole change. Crepe read, with N applied: 48 ms (54), first movement
  171 ms (182). The two now match within the sampler's one 45 ms frame.
  Release builds were not traced (no probe there).
- A6, small repositories (review round 2): **no hold**. A read of weight
  under `slide::HEAVY` (600) is applied as soon as it is read, so the
  limit press + `BASE` + one frame is met trivially, and the pane is never
  empty behind the slide (round 1 held it to about 278 ms with no skeleton
  and no rows). Three launches (alpha, beta, gamma scratch workspace, beta
  pressed): pane made at 37, 35, 33 ms, `land` 56, 47, 47 ms, `rows` 57, 47,
  47 ms, against 28 ms before the whole change. **About 20 to 30 ms later
  than the parent**, because the pane is now made one frame after the press
  (N, §7.2; this host's frame floor is 45 ms): the price of the fill
  starting alone. The drawn time was not measured again; it moves with
  `rows` (the parent drew about 100 ms, round 1 about 360 ms). `y` samples
  on small: 83.00 (start) at 98, 72.30 at 147, 58.51 at 186, 47.16 at 234,
  42.02 at 273, 41.50 at 325 ms: one movement, monotonic. Test:
  `a_small_repository_lands_at_once_inside_the_slide`; the hold tests use
  a repository with 700 tags.
- A6 is **left unchecked**: crepe's number is the 80 ms in the next item,
  which is written as the criterion asks; the small-repository limit is met
  by not holding.
- A6, crepe: `rows` at 280 ms against 146 to 318 ms before; the entrance's
  first drawn frame, as before, comes after the one batch of about 530 ms
  that follows `rows`. Time to content on crepe in a **release** build,
  headless `examples/perf.rs tab_switch` (alpha shown, press crepe,
  unread, until crepe's newest commit is shown), six alternating runs:
  parent (HEAD 24f8aa0) 597, 598, 615, 631, 676, 677 ms, median 623;
  this change 670, 689, 689, 716, 744, 792 ms, median 702. **About 80 ms
  later** (runs of the same build differ by about 100 ms). Round 0, by the
  reviewer's runs, was 735 against 572, about 160 ms later: ending the
  hold at the fill's last pixel instead of `AnimationEnd` and making the
  pane one frame after the press halves it. In the dev build, round 0 measured about 90 ms against
  `NOHOLD`; not measured again. The remaining cost is the eye's own: a read that is done at
  125 to 160 ms in release waits for the fill to arrive at about 250 ms.
  It is worth it for a slide that no longer freezes for 500 ms and then
  jumps; the lever that would remove the cost is the 17k-item first mount
  of the repository pane, outside this change.
- A8, reduced motion: no hold and no deferral; `tests/rail_first_show.rs`
  `under_reduced_motion_the_read_is_not_held` (lands as released, before
  240 ms). Not run on the host.
- A9, rapid A to B to C: `rapid_presses_aim_once_each_and_end_on_the_last`
  (two targets for two presses, `y` never goes back, ends at the third
  tab's offset, the pane is gamma's). Not screenshotted mid-slide (the
  host waits for quiet); the end state is the test's.
- Close in place: `closing_the_shown_tab_in_place_waits_for_no_slide` (the
  next tab's first read lands before 240 ms, no slide begins). Reviewer's
  trace of the build before: `land` at 252 to 257 ms, `pane` at 253 to
  275 ms.
- The pane follows the press by a frame: `the_pane_follows_the_press_by_a_frame_not_the_slide`.

## 10. How it serves the five principles

1. **Clean, light, open, fast.** The fill moves at full frame rate the
   moment it is pressed; the git read starts at the press as before, and
   the only wait added is the eye's own travel time, measured and capped.
2. **Celebrate typography.** The shown tab is said by type (Medium name)
   and one fill; no extra box on hover over it, and the branch line
   arrives by fading rather than popping.
3. **Alive in motion.** One purposeful slide, then the history's
   entrance, in sequence instead of fighting for the same frames; reduced
   motion jumps and waits for nothing.
4. **Content, not chrome.** The repository's history lands whole after
   the fill settles; the rail stays quiet while it does.
5. **Authentically digital.** Flat fills only (`rail-selection`,
   `secondary`), no shadow or glow added to mask the stall.

## 11. Tests

- A new `tests/rail_first_show.rs`: with `store::load_hold` holding the
  first read of an unread tab and released within the slide, the landing
  is not applied before press + `BASE`; released after, it lands at
  once; under reduced motion it lands at once; a tab closed while held
  never applies its read; the selection fill is mounted once and aimed
  once across a first showing; the selected tab under the pointer shows
  no hover fill.
- Kept passing: `lazy_tabs`, `rail_fold`, `rail_recents`,
  `history_entrance`, `history_entrance_still`, `refresh`. Known flakes
  under load (unrelated): `branches_rename_delete_and_track`,
  `sidebar_virtual`, `index_lock`, `row_focus`.

## 12. Acceptance criteria

- [ ] A1. Light and dark, a tab just pressed with the pointer still on it
      shows the `rail-selection` fill (white in light, `#2c2c31` in dark),
      not `secondary` grey; its name is Medium, its branch line shown.
- [ ] A2. Light and dark, hovering a tab that is not selected still shows
      the `secondary` fill and its Close; the rail otherwise looks
      unchanged (sizes, eyebrow, rows below the tabs).
- [ ] A3. Unread tabs look as before the press (name, branch line hidden,
      height kept); after their first read the branch line is shown.
- [ ] A4. §9 is filled in from the probe and `NSH_FPS`, five launches
      each, for small unread, crepe unread and crepe read; the causes of
      the stutter and the flicker are named with log lines.
- [ ] A5. After the fix, crepe unread: one target and one mount per
      press, `y` monotonic, the longest gap between `y` samples within
      two display refreshes, first movement within one refresh, the same
      as crepe read (within 1 frame).
- [ ] A6. Press → history shown (`rows`) on crepe is no later than before
      by more than one frame, or the delay in ms is written in §9 with
      its reason (dev and release, §9); on the small repositories it is at
      most press + `BASE` + one frame.
- [ ] A7. A held first read never leaves the pane blank: the skeleton
      shows from `REVEAL_DELAY` until the rows land (probe line
      `ready read done, held`; small ones are not held).
- [ ] A8. Reduced motion: the fill jumps and the first read is not held
      (press → `land` equals before, within noise).
- [ ] A9. Rapid A → B → C: the fill ends on C (screenshot), one target per
      press, no restart from the top.
- [ ] A10. `tests/rail_first_show.rs` passes; `lazy_tabs`, `rail_fold`,
      `rail_recents`, `history_entrance*`, `refresh` pass; `cargo build`
      and `cargo clippy` clean.
- [ ] A11. `Cargo.toml` and `Cargo.lock` say 0.1.18; the commit title
      starts with `0.1.18: `.
