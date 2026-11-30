---- MODULE FetchLoadsRace ----
\* The background fetch's `fetched` against repository reads already in
\* flight (src/store.rs `Store::background_fetch`: `fetched` = the refs
\* after the fetch differ from `this.snapshot`'s; `Store::refresh` and
\* `Loads::start` / `apply`: a load is applied only if no later-started one
\* has been; src/git.rs `Snapshot::load_upto` reads the refs on a blocking
\* thread at some point after the load started).
\*
\* FetchNoReload lets no load be in flight while a fetch runs. Here up to
\* MaxLoads `refresh` calls (a tab shown, an action done, Dismiss) start
\* while the fetch runs; each load reads the refs (`Read`) and later lands
\* (`Land`) in any order. The fetch: `git fetch` (`Fetch`), `fetched_refs`
\* (`After`), then on the engine thread `Finish`, which starts a load when
\* it says changed.
\*
\* InFlight = FALSE is the code; InFlight = TRUE is a suggested fix (also
\* read again while a load is in flight).
\*
\* Promise Fresh: once the fetch has finished and no load is in flight, the
\* window shows the refs on disk (only githago's fetch changes them here).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxLoads, InFlight

Unread == 9
VARIABLES disk, shown, applied, loads, nstarted, pc, after
vars == <<disk, shown, applied, loads, nstarted, pc, after>>

\* loads: gen -> [read: value or Unread, live: in flight]
Init == disk = 0 /\ shown = 0 /\ applied = 0 /\ nstarted = 0
        /\ loads = [g \in 1..MaxLoads + 1 |-> [read |-> Unread, live |-> FALSE]]
        /\ pc = "fetch" /\ after = 0

TypeOK == disk \in 0..1 /\ shown \in 0..1 /\ applied \in 0..MaxLoads + 1
          /\ nstarted \in 0..MaxLoads + 1 /\ pc \in {"fetch", "after", "finish", "idle"}
          /\ after \in 0..1

Busy == \E g \in 1..nstarted : loads[g].live

StartLoad == /\ nstarted' = nstarted + 1
             /\ loads' = [loads EXCEPT ![nstarted + 1] = [read |-> Unread, live |-> TRUE]]

\* Store::refresh from anything else (bounded).
Refresh == nstarted < MaxLoads /\ StartLoad /\ UNCHANGED <<disk, shown, applied, pc, after>>

\* Snapshot::load_upto's for-each-ref, on its blocking thread.
Read(g) == g <= nstarted /\ loads[g].live /\ loads[g].read = Unread
           /\ loads' = [loads EXCEPT ![g].read = disk]
           /\ UNCHANGED <<disk, shown, applied, nstarted, pc, after>>

\* Back on the engine thread: applied if no later-started load has been.
Land(g) == g <= nstarted /\ loads[g].live /\ loads[g].read # Unread
           /\ loads' = [loads EXCEPT ![g].live = FALSE]
           /\ (IF g > applied THEN shown' = loads[g].read /\ applied' = g
                              ELSE UNCHANGED <<shown, applied>>)
           /\ UNCHANGED <<disk, nstarted, pc, after>>

\* git fetch --all --prune moves a remote branch.
Fetch == pc = "fetch" /\ disk' = 1 /\ pc' = "after"
         /\ UNCHANGED <<shown, applied, loads, nstarted, after>>

\* fetched_refs.
After == pc = "after" /\ after' = disk /\ pc' = "finish"
         /\ UNCHANGED <<disk, shown, applied, loads, nstarted>>

\* `fetched` and `if fetched && !own && !closed { this.refresh() }`.
Finish == pc = "finish" /\ pc' = "idle"
          /\ (IF after # shown \/ (InFlight /\ Busy)
                 THEN StartLoad ELSE UNCHANGED <<loads, nstarted>>)
          /\ UNCHANGED <<disk, shown, applied, after>>

Next == Refresh \/ Fetch \/ After \/ Finish \/ \E g \in 1..MaxLoads + 1 : Read(g) \/ Land(g)
Spec == Init /\ [][Next]_vars

Fresh == (pc = "idle" /\ ~Busy) => shown = disk
====
