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
everystate PromptClose.tla                                                  # a suggested fix
everystate -config PromptCloseAsWritten.cfg PromptClose.tla                 # the code: exits 12 (open finding)
everystate -config PromptCloseAsWrittenTwice.cfg PromptClose.tla            # the code: exits 12 (open finding)
everystate DiffClose.tla                                                    # a suggested fix
everystate -config DiffCloseAsWritten.cfg DiffClose.tla                     # the code: exits 12 (open finding)
everystate -config DiffCloseAsWrittenFaded.cfg DiffClose.tla                # the code: exits 12 (open finding)
everystate PromptDismiss.tla                                                # the code (after the dialog fix)
everystate -config PromptDismissNoGuard.cfg PromptDismiss.tla               # mutation: must exit 12
everystate -config PromptDismissClearAlways.cfg PromptDismiss.tla           # mutation: must exit 12
everystate DiffReopen.tla                                                   # the code (after the diff fix)
everystate -config DiffReopenNoReplay.cfg DiffReopen.tla                    # mutation: must exit 12
everystate -config DiffReopenNoBumpSame.cfg DiffReopen.tla                  # mutation: must exit 12
everystate -config DiffReopenNoFinish.cfg DiffReopen.tla                    # mutation: must exit 12
everystate CommitLanding.tla                                                # the code (landing holds the id the Commit made)
everystate PromptInert.tla                                                  # the code (nsh effects in the same turn)
everystate -config PromptInertLate.cfg PromptInert.tla                      # the code before (inert = store empty), effects late: must exit 12
everystate -config PromptInertMine.cfg PromptInert.tla                      # the code (inert = not mine), effects late: passes
everystate -config PromptInertNever.cfg PromptInert.tla                     # mutation (never inert, the code before): must exit 12
everystate -config CommitLandingAsWritten.cfg CommitLanding.tla             # the code before: must exit 12
```

Exit 0 is a pass at the `.cfg`'s bounds; 12 is an invariant violation, 13 a
liveness violation, 11 a deadlock (TLC's codes). `-json` prints one JSON
object with the trace on the last line.

Every model names, per action, the function it stands for, and keeps a
configuration that must fail (a mutation of the code), so a pass is known to
mean something.

| Model | Code | Promise | Last checked |
|---|---|---|---|
| `StoreRefresh` | `Store::refresh`, `Store::run`, `Loads` (`src/store.rs`) | with no load in flight, the window shows the repository as it is on disk; `loading` is true exactly while a load is in flight (the toolbar's Refresh glyph shows it: see `BusyGlyph`) | 2026-12-01, on `db03a20` plus the generation fix: `StoreRefresh.cfg` passes (1666 states), `StoreRefreshUnguarded.cfg` fails (exit 12), rerun after the owner fix; rerun in the redesign review: same results (the apply branch now also sets `loaded` and `wave`, which the model leaves out) |
| `StoreRefreshCancel` | `Store::refresh`, `Loads`, the toolbar's Refresh (`src/shell/toolbar.rs`), tab switch (`src/shell/mod.rs`) | `loading` is true exactly while a load task is alive, and goes off when the last one finishes | 2026-12-01, on `db03a20` plus the generation and owner fixes: `StoreRefreshCancel.cfg` (the code) passes (9253 states); the mutations `StoreRefreshCancelAsWritten.cfg` exit 12, `StoreRefreshCancelStuck.cfg` exit 13; rerun in the redesign review: same results |
| `StoreRefreshError` | `Store::refresh`, `Loads`, `load_error`, `Store::dismiss_error` (`src/store.rs`), the error bar's Dismiss (`src/shell/mod.rs`) | with no load in flight, the error line shows exactly when the newest-started load failed, and otherwise the window shows disk | 2026-12-01, on `db03a20` plus the generation and owner fixes: `StoreRefreshError.cfg` passes at `MaxChanges = 2` (5043 states; 61735 at 3); `StoreRefreshErrorUnguarded.cfg` (the code before the generation fix) exits 12: an older load's failure finishing last overwrote a newer success.; rechecked after Dismiss was made to refresh (`Gens` bumped by one): `StoreRefreshError.cfg` (`DismissRefreshes = TRUE`, the code) passes at `MaxChanges = 2` (41311 states), `StoreRefreshErrorUnguarded.cfg` still exits 12, and `StoreRefreshErrorDismissStale.cfg` (`DismissRefreshes = FALSE`, the code before) exits 12; in the rigor review of the Dismiss change, `NoSilentStale` (nothing in flight and no error line => the window shows disk, Dismiss's promise said directly) was added to all three configs: `StoreRefreshError.cfg` passes (41311 states; 571944 at `MaxChanges = 3`), `StoreRefreshErrorDismissStale.cfg` exits 12 (trace: a refresh after a change fails, Dismiss, the window shows the old repository with no error and nothing in flight), `StoreRefreshErrorUnguarded.cfg` exits 12; rerun in the redesign review: same results (Dismiss unchanged; the history's "Try again" also calls `dismiss_error`) |
| `BusyGlyph` | `ui::controls::busy_icon_button` (`src/ui/controls.rs`): the spin, its effect, the settle tasks | while `loading` holds the glyph turns (under reduced motion it never does), and once `loading` is false and the settle tasks are done nothing animates it | 2026-12-01, rigor review of the indicator change: `BusyGlyph.cfg` (motion, 3 settle tasks) passes (106 states; 349 at 4 tasks), `BusyGlyphReduced.cfg` passes (54), `BusyGlyphUnchecked.cfg` (settle's timing started without `!busy()`) exits 12 on `TurnsWhileBusy`. Untimed: the "settles within `motion::BASE`" is not checked. Assumes the effect reruns in the commit that flips `loading`, before any task resumes; reduced motion is constant; rerun in the redesign review: `busy_icon_button` unchanged, same results |
| `PromptClose` | `PromptMotion::close`, the card's `confirm`, Cancel, Escape via `Store::step_back` (`src/shell/prompt.rs`, `src/shell/mod.rs`), `Store::run`'s busy guard, tab switch | a dialog the user confirmed or cancelled goes and stays gone; one opening acts once | 2026-12-01, rigor review of the redesign (uncommitted on `c876815`): `PromptCloseAsWritten.cfg` (`Fixed = FALSE`, the code) exits 12 on `DismissedGoes`; `PromptCloseAsWrittenTwice.cfg` (the code) exits 12 on `ActsOnce`; `PromptClose.cfg` (`Fixed = TRUE`, a `closing` flag and the task under `Store.owner`: a suggested fix, not the code) passes (56 states) at `MaxTasks = 3`, `MaxAsks = 3`. **Superseded by `PromptDismiss`**: the code no longer matches either variant (the prompt now leaves the store at once); `PromptCloseAsWritten*.cfg` model the code before the fix, and all three were rerun with the same results |
| `PromptDismiss` | `PromptMotion::close` (returns false once the prompt is gone), the card's `confirm`, Cancel, the scrim, Escape via `Store::step_back`, `prompt_layer`'s effect and `shown`, `Store::ask` / `close_prompt`, `Store::run`'s busy guard, tab switch (`src/shell/prompt.rs`, `src/shell/mod.rs`, `src/store.rs`) | a dialog the user confirmed or cancelled leaves the store at once and its card goes once its exit has played; one opening makes git act at most once; the open dialog is the card on screen | 2026-12-01, review of the dialog fix (uncommitted on `c876815`): `PromptDismiss.cfg` (the code) passes (849 states) at `MaxAsks = 3`, `MaxTasks = 4`; 4397 states at 4 / 6; `PromptDismissNoGuard.cfg` (close does not return false for a gone dialog) exits 12 on `ActsOnce`; `PromptDismissClearAlways.cfg` (the exit clears `shown` without looking at the store) exits 12 on `OpenShown`. Effects may run late (any action may come between a write and the effect); a superseded exit may resolve early or never |
| `DiffClose` | `DiffMotion::close`, `diff_pane`'s entrance, `Store::open_diff` / `close_diff` (`src/shell/diff.rs`, `src/store.rs`), tab switch | once no exit plays, the middle pane shows the diff the user last asked for, and an open diff's pane is visible | 2026-12-01, rigor review of the redesign: `DiffCloseAsWritten.cfg` (`Fixed = FALSE`, the code) exits 12 on `ShowsAsked`; `DiffCloseAsWrittenFaded.cfg` (the code) exits 12 on `VisibleWhenOpen`; `DiffClose.cfg` (`Fixed = TRUE`, a suggested fix) passes (142 states) with 2 sources and 3 close tasks. Untimed: an exit is taken to land at its end when it starts. **Superseded by `DiffReopen`**: the code now has `diff_opens` and `closing`; `DiffCloseAsWritten*.cfg` model the code before the fix; rerun, same results |
| `DiffReopen` | `DiffMotion::close` / `enter` / `finish`, `diff_pane`'s effect on `diff_opens`, `Store::open_diff` / `close_diff` / `select`, repository()'s `cleanup`, Escape and the Back button's owners (`src/shell/diff.rs`, `src/shell/mod.rs`, `src/store.rs`) | once no exit plays, the middle pane shows the diff the user last asked for, an open diff's pane can be seen, and Escape / Back on an open diff is not ignored | 2026-12-01, review of the diff fix: `DiffReopen.cfg` (the code) passes (775 states) with 2 sources, `MaxOpens = 4`, 3 close tasks; 9482 states at 3 / 6 / 4; mutations exit 12: `DiffReopenNoReplay.cfg` (entrance only on mount) on `VisibleWhenOpen`, `DiffReopenNoBumpSame.cfg` (no count for the diff already open) on `ShowsAsked`, `DiffReopenNoFinish.cfg` (no cleanup on a tab switch) on `ShowsAsked`. Assumes effects run before the next input event (a task may resume first); untimed |
| `CommitLanding` | `Store::commit`'s `newest`, `Store.landing`, `Store::landed`, `commit_row`'s effect (`src/shell/history.rs`), `Store::refresh` | the drop-in plays only for a commit the user's Commit made | 2026-12-01, rigor review of the redesign: `CommitLandingAsWritten.cfg` (`Exact = FALSE`, the code) exits 12 on `LandsOwn`; `CommitLanding.cfg` (`Exact = TRUE`, `landing` holds the id the op made: a suggested fix) passes (342658 states) at `MaxCommits = 3`, `MaxLoads = 4`; rerun in the review of the dialog and diff fixes: `Store::landed` unchanged (`before != id`), same results, **fixed after the run**: `Store::commit` now reads `HEAD` after the commit and `landing` holds that id; `landed` compares equal, so `CommitLanding.cfg` (`Exact = TRUE`) is the code and `CommitLandingAsWritten.cfg` the code before |
| `PromptInert` | the card's `leaving` (`accessibility_elements_hidden`, `pointer_events`, the fields' blur), its `confirm` and Cancel, `PromptMotion::close`, `prompt_layer`'s effect, `Store::ask` / `close_prompt` / `step_back` (`src/shell/prompt.rs`, `src/store.rs`, `src/shell/mod.rs`) | a dialog the user confirmed or cancelled can no longer be reached (screen reader, pointer, keyboard) while its exit plays; a press on a card acts for that card's dialog only; one opening acts at most once | 2026-12-01, review of the inert-card round (uncommitted on `c876815`): `PromptInert.cfg` (`Inert = "storeNone"`, the code; `Sync = TRUE`, an effect runs in the turn of its write, as nsh-core 0.6.1 does outside a `batch`) passes (279 states) at `MaxAsks = 3`, `MaxTasks = 4`; `PromptInertLate.cfg` (the code, `Sync = FALSE`) exits 12 on `LeavingInert`; `PromptInertMine.cfg` (`Inert = "notMine"`, a hardening) passes with effects late (524 states); `PromptInertNever.cfg` (the card never inert, the code before) exits 12 on `LeavingInert`. `PromptDismiss` rerun: same results (its actions still match). **Hardened after the run**: the card's `leaving` is now "the store's dialog is not mine" (`Rc::ptr_eq` on `on_confirm`), and Confirm and Cancel act only while it is mine, so `PromptInertMine.cfg` is the code |

## Open findings

- **PromptInert: the leaving card is inert only while the store has no
  dialog** (minor; found in the review of the inert-card round). The card's
  `leaving` is `store.prompt.with(Option::is_none)`, not "the store's
  dialog is not this card's". If a new dialog B is asked while A's card
  is still leaving and `prompt_layer`'s effect has not yet swapped the
  card, A's card is live again: its Confirm would close B and run A's
  `on_confirm` (`PromptInertLate.cfg`, exit 12 on `LeavingInert`). nsh-core
  0.6.1 runs the effect in the same turn as `Store::ask` (outside a
  `batch`), so no input can land in between and the code passes
  (`PromptInert.cfg`); the guard rests on that ordering. Hardening: compare
  the card's prompt with the store's (`Rc::ptr_eq` on `on_confirm`, or an
  id on `Prompt`) for `leaving` and in `confirm` (`PromptInertMine.cfg`
  passes with effects late).

- **Revealing the same row twice does nothing** (minor). `Store.reveal`
  is a `signal` (equal writes notify no one) and is never cleared, so a
  second press on the same ref in the sidebar (or the same parent in the
  details) after scrolling away does not scroll the history back. Fix:
  `signal_with(None, SignalEquals::Never)`, or clear it after the scroll.

- **CommitLanding: the drop-in can play for a commit the user did not
  make** (minor; found in the review of the redesign). `landing` holds the
  newest commit *before* the Commit and plays for any other id at row 0.
  If row 0 does not change after it is set (a load that read the new
  commit was applied before `done` ran, or row 0 is scrolled out of the
  virtual list), it lingers, and a later pull or commit made elsewhere
  plays the drop-in (`CommitLandingAsWritten.cfg`, exit 12). Fix: record
  the id the op made and play on equality (`CommitLanding.cfg` passes),
  or clear `landing` when the load after the Commit is applied.

## Resolved findings

- **The menu test failed most runs: the leaving dialog's field satisfied
  its wait** (found in the review of the dialog fix; fixed in the next
  round). The leaving card is now hidden from accessibility, takes no
  pointer presses and blurs its fields while its exit plays
  (`PromptInert`). `cargo test --test menu` passed in each rerun of this
  review.

- **PromptClose: a confirmed dialog comes back, and confirms twice**
  (found in the review of the redesign; fixed after it, see `PromptDismiss`). The card's `confirm` used to set
  `Store.prompt` to `None` before `on_confirm`; now it runs `on_confirm`
  and `PromptMotion::close`, which clears the prompt only after a 180 ms
  exit, in a task spawned under repository()'s owner. (1) Confirm "Create
  branch", then ⌘2 within the exit: the task is cancelled, `Store.prompt`
  stays `Some`, and showing the tab again shows the dialog the branch was
  already made from (`PromptCloseAsWritten.cfg`, exit 12 on
  `DismissedGoes`). (2) Confirm twice inside the exit (double click, a
  second Return): the first `git branch` finishes in a few ms, `busy` is
  false again, and the second runs it again: "a branch named ... already
  exists" in the error bar (`PromptCloseAsWrittenTwice.cfg`, exit 12 on
  `ActsOnce`). Fix: clear `Store.prompt` at once and let the layer keep
  the card only for its exit, or a `closing` flag that makes Confirm,
  Cancel and Escape inert plus the task under `Store.owner`
  (`PromptClose.cfg` passes).

- **DiffClose: a diff opened during the close exit is invisible, or is
  closed** (found in the review of the redesign; fixed after it, see `DiffReopen`). `DiffMotion::close`
  plays the pane's exit (it rests at opacity 0) and closes only if the
  same source is still open. Opening another file B during the exit
  keeps the pane mounted (`when` sees Some -> Some), so its entrance never
  replays: the middle pane is blank, the history hidden
  (`DiffCloseAsWrittenFaded.cfg`, exit 12). Pressing the same file A
  again during the exit is a no-op in `Store::open_diff`, then the task
  closes A (`DiffCloseAsWritten.cfg`, exit 12); a tab switch during the
  exit cancels the task and the diff is open again on return. Fix: a
  close generation that `open_diff` bumps (the task checks it), an
  entrance replayed on any open, and the task under `Store.owner`
  (`DiffClose.cfg` passes).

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
