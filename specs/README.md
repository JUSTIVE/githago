# Models

TLA+ models of githago's concurrent and stateful logic, checked with
[everystate](https://github.com/mattzcarey/everystate), a TLC-compatible
model checker (no Java). The rigor reviewer (`.claude/agents/rigor-reviewer.md`)
writes and runs these; anyone changing the modelled code reruns them.

```sh
brew install mattzcarey/tap/everystate   # or: npm i -g everystate, cargo install everystate
cd specs && everystate StoreRefresh.tla  # each Foo.tla reads Foo.cfg next to it
everystate -config StoreRefreshAsWritten.cfg StoreRefresh.tla
```

Exit 0 is a pass at the `.cfg`'s bounds; 12 is an invariant violation, 13 a
liveness violation, 11 a deadlock (TLC's codes). `-json` prints one JSON
object with the trace on the last line.

Every model names, per action, the function it stands for, and keeps a
configuration that must fail (a mutation or the code as written), so a pass
is known to mean something.

| Model | Code | Promise | Last checked |
|---|---|---|---|
| `StoreRefresh` | `Store::refresh`, `Store::run` (`src/store.rs`) | with no load in flight, the window shows the repository as it is on disk | 2026-12-01, at `edcef9f` |

## Open findings

- **StoreRefresh, as written: violated** (`StoreRefreshAsWritten.cfg`, exit 12).
  A refresh starts and reads the repository; a commit lands and its refresh
  reads the new state and is applied; then the first load finishes and is
  applied too, so the window shows the state from before the commit until
  something refreshes again. `StoreRefresh.cfg` (a generation per load,
  applied only if newer than the last applied) passes at `MaxChanges = 3`.
