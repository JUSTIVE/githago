---- MODULE AutoFetchReopen ----
\* The background fetch and the user's operations per *repository*, not
\* per store: a tab closed while its background fetch runs, and the same
\* folder opened again (src/workspace.rs `Workspace::close` -> 
\* `Store::mark_closed`, `Workspace::open` -> `Workspace::add` -> a new
\* `Store::new`; src/store.rs `Store::background_fetch`, `run_then`).
\*
\* `mark_closed` sets `closed` and stops the store's background fetch
\* (`Stop`), but a user operation (a Pull) is not stoppable, and a stopped
\* git still takes a moment to end: the closed store's task runs to
\* completion under the workspace's owner, and its `Finish` comes when it
\* will (here, at any time). `Workspace::open` looks for an open tab with
\* the same `dir` among `repos`; the closed one has left that list, so a
\* new Store is made, with `busy = false` and `background = false` of its
\* own.
\*
\* Promise (RepoNoOverlap): a background fetch of a repository never runs
\* together with a user operation on that repository, nor with another
\* background fetch of it (git takes the same ref and FETCH_HEAD locks).
\*
\* PerRepo = TRUE: the code. src/store.rs keeps a gate per repository
\* path (`RepoGate`: `fetching`, `ops`, `waiting`), which every store of
\* the path consults: `background_fetch` starts only while the path has
\* no fetch and no operation running; `run_then` queues behind the
\* path's fetch; the fetch's `Finish` starts the queued operations of the
\* path's open stores and drops those of its closed ones.
\* PerRepo = FALSE: the code before (busy, background, queued per store),
\* the must-fail mutation.
EXTENDS Naturals

CONSTANTS Tabs, PerRepo

\* Every tab is the same folder: the first, then its reopenings.
RepoOf == [t \in Tabs |-> 1]

None == 0

VARIABLES open, closed, shown, busy, ops, queued, bg

vars == <<open, closed, shown, busy, ops, queued, bg>>

Same(t) == {u \in Tabs : RepoOf[u] = RepoOf[t]}
\* What a user operation on t would have to wait for.
FetchFor(t) == IF PerRepo THEN \E u \in Same(t) : bg[u] ELSE bg[t]

Init ==
    /\ open = {} /\ closed = [t \in Tabs |-> FALSE] /\ shown = None
    /\ busy = [t \in Tabs |-> FALSE] /\ ops = [t \in Tabs |-> 0]
    /\ queued = [t \in Tabs |-> FALSE] /\ bg = [t \in Tabs |-> FALSE]

TypeOK ==
    /\ open \subseteq Tabs /\ shown \in Tabs \cup {None}
    /\ \A t \in Tabs : busy[t] \in BOOLEAN /\ ops[t] \in 0..2 /\ queued[t] \in BOOLEAN
                    /\ bg[t] \in BOOLEAN /\ closed[t] \in BOOLEAN

\* Workspace::open: no open tab has this dir, so Workspace::add makes a
\* new Store (ids never reused: a new tab id).
Open(t) ==
    /\ t \notin open /\ ~closed[t]
    /\ \A u \in open : RepoOf[u] # RepoOf[t]
    /\ open' = open \cup {t} /\ shown' = t
    /\ UNCHANGED <<closed, busy, ops, queued, bg>>

\* Workspace::close -> Store::mark_closed; the git fetch carries on.
Close(t) ==
    /\ t \in open
    /\ open' = open \ {t}
    /\ closed' = [closed EXCEPT ![t] = TRUE]
    /\ shown' = IF shown = t THEN (IF open' = {} THEN None ELSE CHOOSE u \in open' : TRUE) ELSE shown
    /\ UNCHANGED <<busy, ops, queued, bg>>

\* Store::run_then on the shown tab: refused while busy; queued behind a
\* background fetch (its own store's, or with PerRepo any of the path's).
UserStart(t) ==
    /\ t \in open /\ t = shown /\ ~busy[t]
    /\ busy' = [busy EXCEPT ![t] = TRUE]
    /\ IF FetchFor(t)
          THEN /\ queued' = [queued EXCEPT ![t] = TRUE] /\ UNCHANGED ops
          ELSE /\ ops' = [ops EXCEPT ![t] = ops[t] + 1] /\ UNCHANGED queued
    /\ UNCHANGED <<open, closed, shown, bg>>

\* run_then's batch.
UserFinish(t) ==
    /\ ops[t] > 0
    /\ ops' = [ops EXCEPT ![t] = ops[t] - 1]
    /\ busy' = [busy EXCEPT ![t] = queued[t] \/ ops'[t] > 0]
    /\ UNCHANGED <<open, closed, shown, queued, bg>>

\* auto_fetch's check -> Store::background_fetch on the shown, open tab:
\* skipped while busy, while it fetches, once closed. (Check and start in
\* one turn, as AutoFetch.tla shows they may be.)
StartFetch(t) ==
    /\ t = shown /\ t \in open /\ ~busy[t] /\ ~bg[t] /\ ~closed[t]
    /\ PerRepo => \A u \in Same(t) : ~bg[u] /\ ops[u] = 0
    /\ bg' = [bg EXCEPT ![t] = TRUE]
    /\ UNCHANGED <<open, closed, shown, busy, ops, queued>>

\* The fetch's turn: background cleared; its store's queued operation
\* starts (open) or is dropped (closed). With PerRepo, the path's other
\* stores' queued operations (`RepoGate::waiting`) start too, or are
\* dropped if their tab has closed meanwhile.
Finish(t) ==
    /\ bg[t]
    /\ bg' = [bg EXCEPT ![t] = FALSE]
    /\ LET starts(u) == queued[u] /\ ~closed[u] /\ (u = t \/ PerRepo) /\ u \in Same(t)
           drops(u) == queued[u] /\ closed[u] /\ (u = t \/ PerRepo) /\ u \in Same(t)
       IN /\ queued' = [u \in Tabs |-> IF starts(u) \/ drops(u) THEN FALSE ELSE queued[u]]
          /\ ops' = [u \in Tabs |-> IF starts(u) THEN ops[u] + 1 ELSE ops[u]]
          /\ busy' = [u \in Tabs |-> IF drops(u) THEN ops[u] > 0 ELSE busy[u]]
    /\ UNCHANGED <<open, closed, shown>>

Next == \E t \in Tabs :
    Open(t) \/ Close(t) \/ UserStart(t) \/ UserFinish(t) \/ StartFetch(t) \/ Finish(t)

Spec == Init /\ [][Next]_vars

RepoNoOverlap ==
    \A t, u \in Tabs : RepoOf[t] = RepoOf[u] =>
        /\ ~(bg[t] /\ ops[u] > 0)
        /\ (t # u => ~(bg[t] /\ bg[u]))
BusyExact == \A t \in Tabs : busy[t] = (queued[t] \/ ops[t] > 0)
====
