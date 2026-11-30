# Refresh indicator, and dismissing a load error refreshes

Follow-up to the refresh-race review of `090f5cc` (`Store::refresh`: apply a
load only if no newer one has been). Four findings; two have something to see.

## 1. Goal

`Store.loading` is true exactly while a repository load is in flight, but
nothing reads it. Show it: the toolbar's Refresh glyph turns while the open
repository is being read, so a blank or stale window always comes with a
visible reason, and the user knows a press of Refresh (or the commit they just
made) is on its way. Dismissing the error bar starts a new read, so the window
never sits on a stale repository with no load in flight and no hint.

The user does nothing new: they see the glyph turn after Refresh, after every
operation (stage, commit, fetch, ...), on opening or switching to a tab, and
after dismissing an error; they read the window again once it rests.

The two findings with nothing to see (a headless test of `Store::refresh`,
and `|o| *o` in `Store::run`) are in section 9 so the implementer has one
document.

## 2. Layout

Nothing moves and nothing is added to the layout. The indicator is the
existing **Refresh** button at the toolbar's trailing edge
(`src/shell/toolbar.rs`, the `icon_button(Icon::Fetch, "Refresh", …)` before
Search):

- 24 × 24 pt square, `theme().radius`, 15 pt glyph centred: unchanged.
- Trailing cluster `[Refresh] [Search]`, `gap_1` (4 pt), toolbar `px_3`
  (12 pt) from the window's trailing edge, centred on the toolbar's 52 pt
  band: unchanged.
- Only the 15 pt glyph rotates, about its own centre. The button's frame,
  its hover fill and its focus ring do not move.

Why here and not beside the branch or on the tab:

- The branch line under the repository name already carries the remote
  status (`· Fetching…` in the accent). A second marker there would make that
  line flicker on every stage and unstage.
- The rail's tabs are for switching. Background tabs load only when they are
  opened or shown, and that load belongs to the tab coming into view, which
  the toolbar then shows. The rail is unchanged: no spinner, no dot.
- The glyph that turns is the control that starts a load, so the state
  explains itself and costs no space, and the layout cannot shift.

The error bar (`src/shell/mod.rs`) keeps its layout: full width under the
toolbar, `px_3 py_2`, `destructive` at 10 % fill, message `text_sm`
selectable and flexing, then the 24 pt Dismiss icon button.

## 3. Components

| Where | Control | Change |
|---|---|---|
| Toolbar, Refresh | **`busy_icon_button`** (new, `src/ui/controls.rs`, already added) | replaces `icon_button(Icon::Fetch, "Refresh", …)`: `busy_icon_button(Icon::Fetch, "Refresh", "Refreshing", move \|\| store.loading.get(), …)`, same press handler |
| Error bar, Dismiss | `icon_button(Icon::Close, "Dismiss", …)` | unchanged look; the handler clears both errors and then calls `store.refresh()` (section 5) |

### `busy_icon_button(glyph, label, busy_label, busy, on_press)`

It is `icon_button` plus a busy state. Same geometry, tokens and states:

| State | Look |
|---|---|
| Rest | no fill; glyph `muted_foreground`, upright |
| Hover | `secondary` fill; glyph `foreground` (as `icon_button`) |
| Pressed | opacity 0.6 (as `icon_button`) |
| Focused (keyboard) | 2 pt `ring` outline on the button; it does not rotate |
| Disabled | opacity 0.35. Refresh is never disabled |
| Selected | none: it is not a toggle |
| **Busy** | glyph turns clockwise, a half turn per `motion::SPIN_HALF_TURN` (450 ms, so a full turn in 900 ms), linear, looped. The colour is the same as at rest or on hover, so hover still works while busy |
| **Busy, reduced motion** | glyph does not turn; it takes `primary` (the one accent) while busy, and returns to `muted_foreground` when the load ends |
| Busy ends | the glyph eases on to the next half turn (ease-out, at most `motion::BASE`, 240 ms) and rests. `Icon::Fetch` looks the same at 180°, so resting at 0° or 180° is identical |

- Busy does not disable the button. Pressing Refresh while a load runs starts
  another load (the generation guard makes that safe), and the glyph keeps
  turning without restarting.
- Accessible name: `label` ("Refresh") at rest, `busy_label` ("Refreshing")
  while busy. `nsh_base::button` has no `busy` accessibility state, so the
  name carries it.
- `glyph` must have 180° rotational symmetry. Only `Icon::Fetch` is used here.

## 4. Tokens

Colours: existing tokens only. **No change to `theme.json`.**

| Token | Use |
|---|---|
| `muted-foreground` | glyph at rest and while turning |
| `foreground`, `secondary` | hover glyph and fill (as every icon button) |
| `primary` | glyph while busy under reduced motion |
| `ring` | focus outline |
| `destructive` (10 %) | error bar fill, unchanged |

Motion tokens are new. The app had none, so `src/ui/theme.rs` now has
`pub mod motion`, values from the design guides:

| Token | ms | For |
|---|---|---|
| `INSTANT` | 120 | hover wash, colour change |
| `FAST` | 180 | a press, a control's state |
| `BASE` | 240 | moving into place: the glyph's settle, the error bar's collapse |
| `SLOW` | 360 | reveals (menus, dialogs) |
| `SPIN_HALF_TURN` | 450 | the busy glyph's half turn |

## 5. States

| State | What shows |
|---|---|
| Idle (no load) | Refresh glyph upright, muted. Same as today's screenshot |
| One load in flight (Refresh pressed, a tab shown, an operation finished) | glyph turns until `loading` goes false |
| Overlapping loads (an operation's refresh while another runs) | one continuous turn. It does not restart or stutter when the second load starts, and it stops only when the last one finishes (`Loads.in_flight` reaches 0) |
| A fast load (tens of ms) | the glyph moves a few degrees, then eases back to rest within 240 ms. No minimum spin time, no start delay: "exactly while a load is in flight" stays true, and the settle comes after |
| A slow load (a large repository, seconds) | keeps turning. No extra text: the turning glyph is the explanation |
| First open of a repository (empty snapshot, blank name and history) | glyph turns, so the blank window reads as "reading" rather than broken |
| Load failed | glyph rests; the error bar shows the message (unchanged) |
| **Error dismissed** | both `error` and `load_error` cleared, the bar collapses, then `store.refresh()` runs and the glyph turns. If that read fails again, the bar comes back with the new message once the load finishes. If it succeeds, the window shows the repository as it is on disk |
| Dismissing an operation error (`error`, not `load_error`) | the same: it refreshes. That is harmless, and it shows the repository's state after the failed operation |
| A git operation running (`busy`) | Fetch, Pull and Push are disabled as today; Refresh stays enabled. The refresh that follows the operation turns the glyph |
| Switching tabs mid-load | the new `repository()` builds a new button. If that store is loading, its glyph turns from 0° |
| Long text | none new. The error message keeps flexing and wrapping in the bar |
| Many items | n/a: one indicator per window |
| Keyboard focus on Refresh while busy | the ring stays still around the turning glyph |

## 6. Keyboard and accessibility

- No new shortcuts. Refresh and Dismiss stay in the Tab order where they are
  now (toolbar order, then the error bar's Dismiss). Space or Return activates.
- Refresh's accessible name is "Refresh", and "Refreshing" while a load is in
  flight. Dismiss's name stays "Dismiss".
- After Dismiss is activated from the keyboard, its button goes away with the
  bar. If nsh lets the app move focus, put it on the toolbar's Refresh, which
  is now "Refreshing". If not, Tab must carry on from the toolbar and focus
  must not be lost to nothing. Note which one was done in the implementation
  report.
- Nothing depends on motion alone. Under reduced motion the busy state is the
  accent colour, and for screen readers it is the name.

## 7. Motion inventory

| Change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Hover on Refresh / Dismiss | style state, as every `icon_button` (no transition today) | unchanged | unchanged |
| Press on Refresh / Dismiss | opacity 0.6, as every `icon_button` | unchanged | unchanged |
| Load starts (`loading` false to true) | looped `Animation::timing` of an animated value, 0 to 180°, bound to the glyph's `Rotate` transform (native, no per-frame work on the engine thread) | `SPIN_HALF_TURN` 450 ms per half turn, linear (a constant rate reads as "working") | no turn; glyph colour becomes `primary` at once |
| More loads start while one runs | none: `loading` stays true, the turn continues | none | none |
| Load ends (`loading` to false) | a timing to the next half turn, then the value is set back to 0 (it looks the same) | up to `BASE` 240 ms, ease-out | colour back to `muted_foreground` at once |
| Load starts again during that settle | the value jumps to 0 and the loop starts (a rare jump within 240 ms of the last stop; accepted) | as above | as above |
| Error bar leaves because the user pressed Dismiss | `animate_layout` before clearing the errors: the panes below glide up by the bar's height. The user did this, so the layout change glides | `BASE` 240 ms, ease-in-out | instant |
| Error bar appears (a load or an operation failed) | none: it was not the user's doing, and it must show at once | instant | instant |
| Repository name, branch, history rows, counts update when a load is applied | none: a data update plays nothing | instant | instant |

Done in `busy_icon_button`: the spin, the settle, the reduced-motion swap.
The implementer adds the error bar's `animate_layout`, guarded by
`!reduce_motion()`.

## 8. Acceptance criteria

Screenshots with `scripts/shot.sh /Users/ben/git/personal/open-webui <out> <scene> light|dark`.
Two debug-only scenes are added to `src/shell/scene.rs` for this:
`loading` (sets `store.loading` true and leaves it on) and `load-error` (sets
`store.load_error` to an example message). Do not add `loading` to the release
build.

- [ ] `history` scene, light and dark: the toolbar matches today's screenshot
      to the pixel. Refresh glyph upright and muted, no new element anywhere,
      no layout shift in the toolbar or rail.
- [ ] `loading` scene, light and dark: two shots about 200 ms apart show the
      Refresh glyph at different angles. Button frame, Search button and
      toolbar spacing are the same as in `history`.
- [ ] `loading` scene with macOS Reduce motion on, light and dark: the Refresh
      glyph is upright and in the accent blue (`primary`); nothing else in the
      toolbar is accent-coloured apart from the `· Fetching…` label when it is
      present.
- [ ] Rail (repository tabs) is unchanged in every scene: no spinner, dot or
      tint added.
- [ ] Hovering Refresh while it turns shows the same `secondary` fill as on
      Search; the fill does not rotate.
- [ ] Keyboard focus on Refresh while it turns: the ring is still and
      concentric with the button.
- [ ] `load-error` scene, light and dark: the error bar looks as in today's
      `error` scene. Press Dismiss: the bar collapses (gliding, or instantly
      under Reduce motion) and the Refresh glyph turns, then rests; the bar
      does not come back for a readable repository.
- [ ] Dismiss with the repository made unreadable (for example a held
      `.git/index.lock`, or the folder renamed): the bar comes back with the
      new message after the read, and the glyph rests.
- [ ] Accessibility inspector: Refresh is named "Refresh" at rest and
      "Refreshing" in the `loading` scene; Dismiss is "Dismiss".
- [ ] No raw colours in the diff outside `theme.json`; the toolbar uses
      `busy_icon_button` from `ui`, not a hand-built spinner.
- [ ] Non-visual (rigor reviewer): the headless test in section 9 passes; the
      new `StoreRefreshError` dismiss config fails as stated and the code's
      config passes; `specs/README.md` updated; `Store::run` uses `|o| *o`;
      `cargo build`, `cargo test` and `cargo clippy` are clean of new warnings.

## 9. Non-visual findings (for the implementer)

### Promise wording (`specs/README.md`, `specs/StoreRefresh*.tla`)

The model's comment "The spinner shows exactly while a load is in flight" is
now backed by something you can see. Keep the README row's promise as "`loading` is true
exactly while a load is in flight", and add "the toolbar's Refresh glyph turns
while `loading` is true (and settles within `motion::BASE` after)". Do not
claim the glyph is upright at the very instant the load ends: the settle comes
after.

### Dismiss refreshes (`src/shell/mod.rs`, `specs/StoreRefreshError.tla`)

- Handler: `animate_layout` (unless reduced motion), then in one `batch`
  clear `store.error` and `store.load_error`, then `store.refresh()`.
- Model: add `Dismiss`, enabled when `err` is TRUE and `nextGen \in Gens`.
  It sets `err' = FALSE` and, when a new constant `DismissRefreshes` is TRUE,
  starts a load as `StartLoad` does. Bump `Gens` so a dismiss can still start
  one. `ErrorTruthful` stays as it is.
  - `StoreRefreshError.cfg`: `DismissRefreshes = TRUE` (the code), must pass.
  - New `StoreRefreshErrorDismissStale.cfg`: `DismissRefreshes = FALSE` (the
    code before this change), must exit 12 on `ErrorTruthful`. After a
    dismiss with no load in flight, `err` is FALSE while the newest load
    failed and `shown` may not be `disk`.
  - README: list the new config and its exit code, drop "Dismissing the
    error is not modelled", record it under Resolved findings.

### Headless test of `Store::refresh`

Two overlapping refreshes against a temporary repository, with a commit landing
between their reads, finishing in reverse order. The window must then show the
commit, and Refresh must be named "Refresh" again (`loading` off). Preferred
shape: a `#[cfg(test)]` hook in `src/store.rs` that holds a load after
`Snapshot::load` returns and before `Loads::finish`, released by the test. The
sequence: load A reads and is held; commit; load B reads and finishes; release
A; wait for the commit's subject; assert "Refreshing" is gone. The hook must
not exist in release builds (`#[cfg(test)]` or `#[cfg(debug_assertions)]`
if the test lives in `tests/` like `tests/tabs.rs`). While A is held, the test
can also assert `label:Refreshing` is present, which covers finding 1.

### `Store::run`

`let owner = self.owner.with(|o| *o);` as in `Store::refresh`: `Owner` is `Copy`.
