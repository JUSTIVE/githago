# Models

TLA+ models of githago's concurrent and stateful logic, checked with
[everystate](https://github.com/mattzcarey/everystate), a TLC-compatible
model checker (no Java). The rigor reviewer (`.claude/agents/rigor-reviewer.md`)
writes and runs these; anyone changing the modelled code reruns them.

```sh
brew install mattzcarey/tap/everystate   # or: npm i -g everystate, cargo install everystate
cd specs && everystate StoreRefresh.tla  # each Foo.tla reads Foo.cfg next to it
everystate -config StoreRefreshUnguarded.cfg StoreRefresh.tla   # the mutation: must exit 12
everystate StoreRefreshCancel.tla
everystate -config StoreRefreshCancelAsWritten.cfg StoreRefreshCancel.tla   # mutation: must exit 12
everystate -config StoreRefreshCancelStuck.cfg StoreRefreshCancel.tla       # mutation: must exit 13
everystate StoreRefreshError.tla
everystate -config StoreRefreshErrorUnguarded.cfg StoreRefreshError.tla     # mutation: must exit 12
everystate -config StoreRefreshErrorDismissStale.cfg StoreRefreshError.tla  # mutation: must exit 12
everystate BusyGlyph.tla
everystate -config BusyGlyphReduced.cfg BusyGlyph.tla
everystate -config BusyGlyphUnchecked.cfg BusyGlyph.tla                     # mutation: must exit 12
```

Exit 0 is a pass at the `.cfg`'s bounds; 12 is an invariant violation, 13 a
liveness violation, 11 a deadlock (TLC's codes). `-json` prints one JSON
object with the trace on the last line.

Every model names, per action, the function it stands for, and keeps a
configuration that must fail (a mutation of the code), so a pass is known to
mean something.

| Model | Code | Promise | Last checked |
|---|---|---|---|
| `StoreRefresh` | `Store::refresh`, `Store::run`, `Loads` (`src/store.rs`) | with no load in flight, the window shows the repository as it is on disk; `loading` is true exactly while a load is in flight (the toolbar's Refresh glyph shows it: see `BusyGlyph`) | 2026-12-01, on `db03a20` plus the generation fix: `StoreRefresh.cfg` passes (1666 states), `StoreRefreshUnguarded.cfg` fails (exit 12), rerun after the owner fix |
| `StoreRefreshCancel` | `Store::refresh`, `Loads`, the toolbar's Refresh (`src/shell/toolbar.rs`), tab switch (`src/shell/mod.rs`) | `loading` is true exactly while a load task is alive, and goes off when the last one finishes | 2026-12-01, on `db03a20` plus the generation and owner fixes: `StoreRefreshCancel.cfg` (the code) passes (9253 states); the mutations `StoreRefreshCancelAsWritten.cfg` exit 12, `StoreRefreshCancelStuck.cfg` exit 13 |
| `StoreRefreshError` | `Store::refresh`, `Loads`, `load_error`, `Store::dismiss_error` (`src/store.rs`), the error bar's Dismiss (`src/shell/mod.rs`) | with no load in flight, the error line shows exactly when the newest-started load failed, and otherwise the window shows disk | 2026-12-01, on `db03a20` plus the generation and owner fixes: `StoreRefreshError.cfg` passes at `MaxChanges = 2` (5043 states; 61735 at 3); `StoreRefreshErrorUnguarded.cfg` (the code before the generation fix) exits 12: an older load's failure finishing last overwrote a newer success.; rechecked after Dismiss was made to refresh (`Gens` bumped by one): `StoreRefreshError.cfg` (`DismissRefreshes = TRUE`, the code) passes at `MaxChanges = 2` (41311 states), `StoreRefreshErrorUnguarded.cfg` still exits 12, and `StoreRefreshErrorDismissStale.cfg` (`DismissRefreshes = FALSE`, the code before) exits 12; in the rigor review of the Dismiss change, `NoSilentStale` (nothing in flight and no error line => the window shows disk, Dismiss's promise said directly) was added to all three configs: `StoreRefreshError.cfg` passes (41311 states; 571944 at `MaxChanges = 3`), `StoreRefreshErrorDismissStale.cfg` exits 12 (trace: a refresh after a change fails, Dismiss, the window shows the old repository with no error and nothing in flight), `StoreRefreshErrorUnguarded.cfg` exits 12 |
| `BusyGlyph` | `ui::controls::busy_icon_button` (`src/ui/controls.rs`): the spin, its effect, the settle tasks | while `loading` holds the glyph turns (under reduced motion it never does), and once `loading` is false and the settle tasks are done nothing animates it | 2026-12-01, rigor review of the indicator change: `BusyGlyph.cfg` (motion, 3 settle tasks) passes (106 states; 349 at 4 tasks), `BusyGlyphReduced.cfg` passes (54), `BusyGlyphUnchecked.cfg` (settle's timing started without `!busy()`) exits 12 on `TurnsWhileBusy`. Untimed: the "settles within `motion::BASE`" is not checked. Assumes the effect reruns in the commit that flips `loading`, before any task resumes; reduced motion is constant |

## Open findings

None.

## Resolved findings

- **StoreRefreshError: Dismiss left a stale window with nothing in flight**
  (found in the review of `090f5cc`, fixed after it). The error bar's
  Dismiss only cleared `error` and `load_error`. After a failed read, the
  window then showed an older snapshot, with no error and no load in
  flight, until something refreshed. Dismiss now clears both errors and
  calls `Store::refresh`. `StoreRefreshError` models it as `Dismiss`;
  `StoreRefreshError.cfg` (`DismissRefreshes = TRUE`, the code) passes,
  `StoreRefreshErrorDismissStale.cfg` (`DismissRefreshes = FALSE`, the code
  before) fails on `ErrorTruthful` (exit 12).

- **StoreRefreshCancel: a cancelled load left `loading` on for good**
  (found and fixed after `db03a20`). The toolbar's Refresh calls
  `Store::refresh` from a handler inside `repository()`, so its task was
  spawned under that view's owner. Showing another tab makes `repository()`
  again and cancelled the task before `Loads::finish` ran, so
  `Loads.in_flight` never came back down and every later load of that
  repository ended with `loading.set(true)`. `Store::refresh` now spawns
  under `Store.owner` (the workspace's root), as `Store::run` does.
  `StoreRefreshCancel.cfg` (`StoreOwner = TRUE`, the code) passes at
  `MaxChanges = 3`; the mutations (`StoreOwner = FALSE`, the code before the
  fix) fail: `StoreRefreshCancelAsWritten.cfg` on `LoadingInFlight` (exit 12),
  `StoreRefreshCancelStuck.cfg` on `OffAfterLastFinish` (exit 13).

- **StoreRefresh: a stale load applied after a newer one** (found at
  `edcef9f`, fixed after `db03a20`). A refresh started and read the
  repository; a commit landed and its refresh read the new state and was
  applied; then the first load finished and was applied too, so the window
  showed the state from before the commit until something refreshed again.
  The first finished load also cleared `loading` while the other still ran.
  `Store::refresh` now takes a generation from `Loads` when a load starts and
  applies a finished load only if no later-started load has been, and sets
  `loading` from the count in flight. `StoreRefresh.cfg` (`Guarded = TRUE`,
  the code) passes at `MaxChanges = 3`; `StoreRefreshUnguarded.cfg`
  (`Guarded = FALSE`, the code before the fix) violates both `ShowsDisk` and
  `LoadingInFlight`.
