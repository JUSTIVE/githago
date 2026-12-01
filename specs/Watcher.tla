---- MODULE Watcher ----
\* The file-system watcher (A2) against the busy gate, lazy tabs and tab
\* close (src/store.rs `Store::watch` / `tick` / `checked`, `refresh_as`,
\* `Loads::start` / `finish`, `Store::start` (the busy gate's own read);
\* src/shell/mod.rs `repository()` (the watcher lives with the shown tab's
\* view); src/workspace.rs `show` / `close`; src/git.rs `signature`, which
\* also hashes the in-progress markers (MERGE_HEAD, CHERRY_PICK_HEAD,
\* REVERT_HEAD, rebase-merge/, rebase-apply/, sequencer/: A11), one more
\* part of `disk` here; InProgress.tla checks that they are needed).
\*
\* Each tab has a repository on disk (`disk`, a version that writes bump)
\* and the version its window shows (`view`). A load reads `disk` as it
\* starts (its `.git` signature is taken right before the read) and lands
\* later, in any order; it is applied only when no later-started load has
\* been, and never for a closed tab. The watcher of the shown tab, once it
\* has had a read, compares the disk with `baseline` (the signature the
\* newest applied load read under) when no load is in flight (`Check`,
\* `checked`); a difference arms the debounce (`pending`). It fires one
\* watcher load once the burst is quiet (`Settle`, WATCH_QUIET), unless a
\* load started after the change was seen (it reads it). While an
\* operation holds the gate (`busy`), what was seen is dropped (`Drop`,
\* `tick`) and nothing fires: the operation's own read (`OpEnd`) reads
\* after its writes, so its writes are in the new baseline.
\*
\* The 2 s ceiling (a read every WATCH_CEILING while a long burst goes on)
\* is left out: OneForBurst is about bursts shorter than it.
\*
\* The promises:
\* - NeverHidden: no watcher load starts for a tab not shown.
\* - NeverClosed: no watcher load starts for a closed tab, and no load
\*   applies to one.
\* - NoStaleOverOp: no load applies over a newer one (an operation's own
\*   read included).
\* - QuietDuringOp: no watcher load starts while an operation runs.
\* - Fresh: a shown tab whose watcher has checked since the last write,
\*   with no load in flight, nothing pending and no operation, shows the
\*   disk.
\* - OneForBurst: one burst of writes with no quiet in it starts at most
\*   one watcher load.
\*
\* WatchAll = FALSE, BusyGate = TRUE, Generation = TRUE, CloseStop = TRUE,
\* Debounce = TRUE is the code. Mutations, each exits 12:
\* - WatchAll = TRUE (WatcherHidden.cfg): hidden tabs watched too, on
\*   NeverHidden.
\* - BusyGate = FALSE (WatcherNoBusyGate.cfg): fires during an operation,
\*   on QuietDuringOp.
\* - Generation = FALSE (WatcherNoGeneration.cfg): every finished load
\*   applied, on NoStaleOverOp.
\* - CloseStop = FALSE (WatcherNoCloseStop.cfg): keeps polling after
\*   close, on NeverClosed.
\* - Debounce = FALSE (WatcherNoDebounce.cfg): one read per write, on
\*   OneForBurst.
EXTENDS Naturals, FiniteSets

CONSTANTS Tabs, MaxDisk, MaxGen, WatchAll, BusyGate, Generation, CloseStop, Debounce

None == 99

VARIABLES
    tab,        \* "hidden" | "shown" | "closed"
    busy,       \* Store.busy: an operation holds the gate
    disk,       \* the repository on disk
    view,       \* what the window shows (Store.snapshot)
    baseline,   \* Watch.baseline: what the newest applied load read
    started,    \* Loads.started
    applied,    \* Loads.applied
    read,       \* what load g read
    live,       \* the loads in flight
    pending,    \* Watch.pending: a change seen, not read yet
    armedAt,    \* Pending.started: Loads.started when it was seen
    quiet,      \* no write for WATCH_QUIET
    checked,    \* ghost: the watcher has checked since the last write
    burst,      \* ghost: watcher loads started in the current burst
    bad         \* ghost: the broken promises

vars == <<tab, busy, disk, view, baseline, started, applied, read, live, pending, armedAt, quiet, checked, burst, bad>>

First == CHOOSE t \in Tabs : \A u \in Tabs : t <= u

\* Workspace::new: the first tab shown and its read started (the others
\* lazy); nothing read yet.
Init ==
    /\ tab = [t \in Tabs |-> IF t = First THEN "shown" ELSE "hidden"]
    /\ busy = [t \in Tabs |-> FALSE]
    /\ disk = [t \in Tabs |-> 0]
    /\ view = [t \in Tabs |-> 0]
    /\ baseline = [t \in Tabs |-> None]
    /\ started = [t \in Tabs |-> IF t = First THEN 1 ELSE 0]
    /\ applied = [t \in Tabs |-> 0]
    /\ read = [t \in Tabs |-> [g \in 1..MaxGen |-> 0]]
    /\ live = [t \in Tabs |-> IF t = First THEN {1} ELSE {}]
    /\ pending = [t \in Tabs |-> FALSE]
    /\ armedAt = [t \in Tabs |-> 0]
    /\ quiet = [t \in Tabs |-> TRUE]
    /\ checked = [t \in Tabs |-> FALSE]
    /\ burst = [t \in Tabs |-> 0]
    /\ bad = {}

TypeOK ==
    /\ tab \in [Tabs -> {"hidden", "shown", "closed"}]
    /\ busy \in [Tabs -> BOOLEAN] /\ disk \in [Tabs -> 0..MaxDisk] /\ view \in [Tabs -> 0..MaxDisk]
    /\ baseline \in [Tabs -> (0..MaxDisk) \cup {None}]
    /\ started \in [Tabs -> 0..MaxGen] /\ applied \in [Tabs -> 0..MaxGen]
    /\ live \in [Tabs -> SUBSET (1..MaxGen)] /\ pending \in [Tabs -> BOOLEAN]
    /\ bad \subseteq {"hidden", "closed", "busy", "stale"}

\* A load of tab t starts (Store::refresh_as, Loads::start): it reads the
\* disk as it is now. `watcher`: the watcher started it.
Start(t, watcher) ==
    /\ started[t] < MaxGen
    /\ started' = [started EXCEPT ![t] = @ + 1]
    /\ read' = [read EXCEPT ![t][started[t] + 1] = disk[t]]
    /\ live' = [live EXCEPT ![t] = @ \cup {started[t] + 1}]
    /\ bad' = bad \cup (IF watcher /\ tab[t] = "hidden" THEN {"hidden"} ELSE {})
                  \cup (IF watcher /\ tab[t] = "closed" THEN {"closed"} ELSE {})
                  \cup (IF watcher /\ busy[t] THEN {"busy"} ELSE {})

\* The watcher runs: the tab is the shown one (its repository view is
\* mounted: Store::watch) and has had a read (`loaded`).
Watching(t) ==
    /\ applied[t] > 0
    /\ \/ tab[t] = "shown"
       \/ WatchAll /\ tab[t] = "hidden"
       \/ ~CloseStop /\ tab[t] = "closed"

Gate(t) == ~BusyGate \/ ~busy[t]

\* The toolbar's Refresh, the error bar's Dismiss.
Refresh(t) ==
    /\ tab[t] = "shown"
    /\ Start(t, FALSE)
    /\ UNCHANGED <<tab, busy, disk, view, baseline, applied, pending, armedAt, quiet, checked, burst>>

\* Workspace::show: the old tab's view goes (its watcher stops: the
\* `cleanup` in Store::watch), the new one is shown, Store::shown reads it
\* and its watcher starts afresh.
Show(t) ==
    /\ tab[t] = "hidden"
    /\ tab' = [u \in Tabs |-> IF u = t THEN "shown" ELSE IF tab[u] = "shown" THEN "hidden" ELSE tab[u]]
    /\ Start(t, FALSE)
    /\ pending' = [u \in Tabs |-> IF u = t \/ tab[u] = "shown" THEN FALSE ELSE pending[u]]
    /\ checked' = [checked EXCEPT ![t] = FALSE]
    /\ UNCHANGED <<busy, disk, view, baseline, applied, armedAt, quiet, burst>>

\* Workspace::close (Store::mark_closed): its view goes with it, so its
\* watcher stops (CloseStop); the next tab, if it was shown, is shown and
\* read (LazyTabs' CloseStarts).
Close(t) ==
    /\ tab[t] # "closed"
    /\ LET next == {u \in Tabs : u # t /\ tab[u] = "hidden"}
       IN IF tab[t] = "shown" /\ next # {}
          THEN \E u \in next :
                  /\ tab' = [tab EXCEPT ![t] = "closed", ![u] = "shown"]
                  /\ Start(u, FALSE)
                  /\ checked' = [checked EXCEPT ![u] = FALSE]
          ELSE /\ tab' = [tab EXCEPT ![t] = "closed"]
               /\ UNCHANGED <<started, read, live, bad, checked>>
    /\ pending' = IF CloseStop THEN [pending EXCEPT ![t] = FALSE] ELSE pending
    /\ UNCHANGED <<busy, disk, view, baseline, applied, armedAt, quiet, burst>>

\* Store::run_then: an operation takes the gate.
OpStart(t) ==
    /\ tab[t] = "shown" /\ ~busy[t]
    /\ busy' = [busy EXCEPT ![t] = TRUE]
    /\ UNCHANGED <<tab, disk, view, baseline, started, applied, read, live, pending, armedAt, quiet, checked, burst, bad>>

\* The operation's git writes the repository (githago's own write).
OpWrite(t) ==
    /\ busy[t] /\ disk[t] < MaxDisk
    /\ disk' = [disk EXCEPT ![t] = @ + 1]
    /\ checked' = [checked EXCEPT ![t] = FALSE]
    /\ UNCHANGED <<tab, busy, view, baseline, started, applied, read, live, pending, armedAt, quiet, burst, bad>>

\* Store::start: the gate opens and the operation's own read starts.
OpEnd(t) ==
    /\ busy[t]
    /\ busy' = [busy EXCEPT ![t] = FALSE]
    /\ Start(t, FALSE)
    /\ UNCHANGED <<tab, disk, view, baseline, applied, pending, armedAt, quiet, checked, burst>>

\* A write outside githago (a terminal, an editor) to any tab's
\* repository: after a quiet spell, a new burst.
Write(t) ==
    /\ disk[t] < MaxDisk
    /\ disk' = [disk EXCEPT ![t] = @ + 1]
    /\ quiet' = [quiet EXCEPT ![t] = FALSE]
    /\ burst' = [burst EXCEPT ![t] = IF quiet[t] THEN 0 ELSE @]
    /\ checked' = [checked EXCEPT ![t] = FALSE]
    /\ UNCHANGED <<tab, busy, view, baseline, started, applied, read, live, pending, armedAt, bad>>

\* WATCH_QUIET passes with no write.
Settle(t) ==
    /\ ~quiet[t]
    /\ quiet' = [quiet EXCEPT ![t] = TRUE]
    /\ UNCHANGED <<tab, busy, disk, view, baseline, started, applied, read, live, pending, armedAt, checked, burst, bad>>

\* Store::tick starts a check, Store::checked compares (no load in flight,
\* nothing started meanwhile, not busy): a change from the baseline arms
\* the debounce; a further change while armed arms it again (`again`:
\* `last` and `started` from now).
Check(t) ==
    /\ Watching(t) /\ Gate(t) /\ live[t] = {}
    /\ ~checked[t] \/ (disk[t] # baseline[t] /\ ~pending[t])
    /\ checked' = [checked EXCEPT ![t] = TRUE]
    \* Seen anew (a first change, or a further one while pending): armed
    \* from now, so only a load started after this sees it.
    /\ IF disk[t] # baseline[t] /\ (~pending[t] \/ ~checked[t])
          THEN /\ pending' = [pending EXCEPT ![t] = TRUE]
               /\ armedAt' = [armedAt EXCEPT ![t] = started[t]]
          ELSE UNCHANGED <<pending, armedAt>>
    /\ UNCHANGED <<tab, busy, disk, view, baseline, started, applied, read, live, quiet, burst, bad>>

\* Store::tick while busy: what was seen is dropped.
Drop(t) ==
    /\ BusyGate /\ busy[t] /\ pending[t]
    /\ pending' = [pending EXCEPT ![t] = FALSE]
    /\ UNCHANGED <<tab, busy, disk, view, baseline, started, applied, read, live, armedAt, quiet, checked, burst, bad>>

\* Store::tick: a quiet burst is read by one watcher load, unless a load
\* started since it was seen reads it already.
Fire(t) ==
    /\ Watching(t) /\ Gate(t) /\ pending[t]
    /\ quiet[t] \/ ~Debounce
    /\ pending' = [pending EXCEPT ![t] = FALSE]
    /\ IF started[t] > armedAt[t]
          THEN UNCHANGED <<started, read, live, bad, burst>>
          ELSE /\ Start(t, TRUE)
               /\ burst' = [burst EXCEPT ![t] = @ + 1]
    /\ UNCHANGED <<tab, busy, disk, view, baseline, applied, armedAt, quiet, checked>>

\* Loads::finish and the apply in Store::refresh_as: only the newest
\* started of those applied (Generation), never for a closed tab; the
\* signature it read under becomes the baseline.
Finish(t, g) ==
    /\ g \in live[t]
    /\ live' = [live EXCEPT ![t] = @ \ {g}]
    /\ LET apply == (~Generation \/ g > applied[t]) /\ tab[t] # "closed"
       IN IF apply
          THEN /\ view' = [view EXCEPT ![t] = read[t][g]]
               /\ baseline' = [baseline EXCEPT ![t] = read[t][g]]
               /\ applied' = [applied EXCEPT ![t] = g]
               /\ bad' = bad \cup (IF g < applied[t] THEN {"stale"} ELSE {})
          ELSE UNCHANGED <<view, baseline, applied, bad>>
    /\ UNCHANGED <<tab, busy, disk, started, read, pending, armedAt, quiet, checked, burst>>

\* Writes and operations come to the first tab's repository only: the
\* other tabs are there to be shown instead, or after it closes (their
\* own writes are the same story again), which keeps the state space
\* small.
Next == \E t \in Tabs :
    \/ Refresh(t) \/ Show(t) \/ Close(t)
    \/ t = First /\ (OpStart(t) \/ OpWrite(t) \/ OpEnd(t) \/ Write(t) \/ Settle(t))
    \/ Check(t) \/ Drop(t) \/ Fire(t)
    \/ \E g \in 1..MaxGen : Finish(t, g)

Spec == Init /\ [][Next]_vars

NeverHidden == "hidden" \notin bad
NeverClosed == "closed" \notin bad
NoStaleOverOp == "stale" \notin bad
QuietDuringOp == "busy" \notin bad
Fresh == \A t \in Tabs :
    (tab[t] = "shown" /\ live[t] = {} /\ ~pending[t] /\ ~busy[t] /\ checked[t]) => view[t] = disk[t]
OneForBurst == \A t \in Tabs : burst[t] <= 1
====
