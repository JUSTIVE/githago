---- MODULE AutoFetch ----
\* The background fetch (Settings > Fetch automatically) against
\* Store::run's busy gate, the user's operations, and tab switches and
\* closes (src/shell/mod.rs `auto_fetch`, src/store.rs, src/workspace.rs).
\*
\* One app-level check (`auto_fetch`'s `check`: every FETCH_CHECK, on a
\* tab switch, on a change of the setting) reads the shown tab
\* (`ws.active`) and looks it up among the open ones (`ws.get`) in the
\* same engine-thread turn, then calls Store::background_fetch, which
\* returns at once while `busy` (a user operation runs or waits), while
\* another background fetch runs (`background`), once the tab is `closed`
\* or before its first read (`loaded`, left out here: it only skips more),
\* else sets `background` (not `busy`: nothing is disabled) and runs
\* `git fetch` in `blocking`. A user operation (Store::run_then: commit,
\* stage, Fetch, Pull, Push, ...) is refused while busy; otherwise it
\* takes busy at once, and if a background fetch runs it is queued
\* (`Remoting.queued`) and the fetch is stopped (git::Stop, SIGTERM).
\* Back on the engine thread the fetch's turn clears `background`; unless
\* the tab was closed meanwhile it applies the result (`last_fetch` or
\* `fetch_note`; nothing when stopped) and starts the queued operation;
\* on a closed tab it drops both, releasing busy. Stopping only makes the
\* fetch end sooner, so it is not a step here: `Finish` may come at any
\* time. Whether the interval has passed is a nondeterministic choice
\* here: the check may find it due at any time.
\*
\* The promises:
\* - NoOverlap: a background fetch never runs together with a user
\*   operation on the same store, and operations run one at a time.
\* - StartsShownOpen: a background fetch starts only for the tab shown,
\*   while it is open.
\* - BusyExact: `busy` holds exactly while a user operation runs or
\*   waits: the gate is released on every path (success, failure, a
\*   closed tab).
\* - QueuedBehindFetch: an operation waits only behind a running fetch,
\*   whose end starts it (or drops it, the tab closed): none is left
\*   waiting, and none is dropped on an open tab.
\* - NoApplyClosed: a fetch result is never applied to a closed tab.
\*
\* Mutations (each must fail):
\* - Gated = FALSE (AutoFetchUngated.cfg): start without checking busy;
\*   fails NoOverlap.
\* - Recheck = FALSE (AutoFetchUnchecked.cfg): start for the tab a check
\*   captured earlier, without looking again that it is open and shown
\*   (a per-store timer would); fails StartsShownOpen.
\* - DropClosed = FALSE (AutoFetchApplyClosed.cfg): apply the result
\*   after the tab closed; fails NoApplyClosed.
\* - Wait = FALSE (AutoFetchNoWait.cfg): stop the fetch and start the
\*   operation at once, without waiting for git to end; fails NoOverlap.
EXTENDS Naturals, FiniteSets

CONSTANTS Tabs, Gated, Recheck, DropClosed, Wait

None == 0

VARIABLES
    open,      \* the tabs listed (Workspace.repos)
    closed,    \* Store.closed, per tab (set by Workspace::close)
    shown,     \* Workspace.active
    busy,      \* Store.busy, per tab
    ops,       \* user operations in flight, per tab
    queued,    \* Remoting.queued holds an operation, per tab
    bg,        \* a background fetch in flight (Remoting.background), per tab
    target,    \* the tab a check read (None: no check pending)
    badStart,  \* ghost: a fetch started for a tab not shown or not open
    badApply   \* ghost: a result applied to a closed tab

vars == <<open, closed, shown, busy, ops, queued, bg, target, badStart, badApply>>

Init ==
    /\ open = {} /\ closed = [t \in Tabs |-> FALSE] /\ shown = None
    /\ busy = [t \in Tabs |-> FALSE] /\ ops = [t \in Tabs |-> 0] /\ queued = [t \in Tabs |-> FALSE]
    /\ bg = [t \in Tabs |-> FALSE]
    /\ target = None /\ badStart = FALSE /\ badApply = FALSE

TypeOK ==
    /\ open \subseteq Tabs /\ shown \in Tabs \cup {None} /\ target \in Tabs \cup {None}
    /\ \A t \in Tabs : busy[t] \in BOOLEAN /\ bg[t] \in BOOLEAN /\ queued[t] \in BOOLEAN
                    /\ ops[t] \in 0..2 /\ closed[t] \in BOOLEAN

\* Workspace::open (a new tab; ids are never reused), and it is shown.
Open(t) ==
    /\ t \notin open /\ ~closed[t]
    /\ open' = open \cup {t} /\ shown' = t
    /\ UNCHANGED <<closed, busy, ops, queued, bg, target, badStart, badApply>>

\* Workspace::show: a tab press, Cmd-1 ... Cmd-9.
Show(t) ==
    /\ t \in open /\ shown' = t
    /\ UNCHANGED <<open, closed, busy, ops, queued, bg, target, badStart, badApply>>

\* Workspace::close: Store::mark_closed, the tab leaves the list, the next
\* one (or none) is shown. A fetch running for it is stopped (which only
\* hastens its Finish, as below).
Close(t) ==
    /\ t \in open
    /\ open' = open \ {t}
    /\ closed' = [closed EXCEPT ![t] = TRUE]
    /\ shown' = IF shown = t THEN (IF open' = {} THEN None ELSE CHOOSE u \in open' : TRUE) ELSE shown
    /\ UNCHANGED <<busy, ops, queued, bg, target, badStart, badApply>>

\* Store::run_then: a user operation on the shown tab, refused while busy.
\* It takes busy; behind a background fetch it is queued and the fetch
\* stopped (Wait), else it starts.
UserStart(t) ==
    /\ t \in open /\ t = shown /\ ~busy[t]
    /\ busy' = [busy EXCEPT ![t] = TRUE]
    /\ IF bg[t] /\ Wait
          THEN /\ queued' = [queued EXCEPT ![t] = TRUE] /\ UNCHANGED ops
          ELSE /\ ops' = [ops EXCEPT ![t] = ops[t] + 1] /\ UNCHANGED queued
    /\ UNCHANGED <<open, closed, shown, bg, target, badStart, badApply>>

\* run_then's batch: busy cleared with the result, on success or failure.
UserFinish(t) ==
    /\ ops[t] > 0
    /\ ops' = [ops EXCEPT ![t] = ops[t] - 1]
    /\ busy' = [busy EXCEPT ![t] = queued[t] \/ ops'[t] > 0]
    /\ UNCHANGED <<open, closed, shown, queued, bg, target, badStart, badApply>>

\* auto_fetch's check reads the shown tab (the interval found due).
Check ==
    /\ target = None /\ shown # None
    /\ target' = shown
    /\ UNCHANGED <<open, closed, shown, busy, ops, queued, bg, badStart, badApply>>

\* Store::background_fetch for the checked tab. The code reads `ws.active`
\* and `ws.get` in the turn it starts (Recheck); it returns while busy
\* (Gated), while a background fetch runs, or once the tab is closed. A
\* skipped check queues nothing. It sets `background`, not `busy`.
StartFetch ==
    /\ target # None
    /\ LET t == target
           go == /\ (Recheck => (t = shown /\ t \in open))
                 /\ (Gated => ~busy[t])
                 /\ ~bg[t]
                 /\ ~closed[t]
       IN /\ target' = None
          /\ IF go
                THEN /\ bg' = [bg EXCEPT ![t] = TRUE]
                     /\ badStart' = (badStart \/ t # shown \/ t \notin open)
                ELSE UNCHANGED <<bg, badStart>>
    /\ UNCHANGED <<open, closed, shown, busy, ops, queued, badApply>>

\* The fetch's turn (it ended, failed or was stopped): `background`
\* cleared; the result applied unless the tab was closed meanwhile
\* (DropClosed); the queued operation started, or on a closed tab
\* dropped with busy released.
Finish(t) ==
    /\ bg[t]
    /\ bg' = [bg EXCEPT ![t] = FALSE]
    /\ badApply' = (badApply \/ (closed[t] /\ ~DropClosed))
    /\ queued' = [queued EXCEPT ![t] = FALSE]
    /\ IF queued[t] /\ ~closed[t]
          THEN /\ ops' = [ops EXCEPT ![t] = ops[t] + 1] /\ UNCHANGED busy
          ELSE /\ busy' = [busy EXCEPT ![t] = ops[t] > 0] /\ UNCHANGED ops
    /\ UNCHANGED <<open, closed, shown, target, badStart>>

Next ==
    \/ \E t \in Tabs : Open(t) \/ Show(t) \/ Close(t) \/ UserStart(t) \/ UserFinish(t) \/ Finish(t)
    \/ Check \/ StartFetch

Spec == Init /\ [][Next]_vars

NoOverlap == \A t \in Tabs : ~(bg[t] /\ ops[t] > 0) /\ ops[t] <= 1
StartsShownOpen == ~badStart
BusyExact == \A t \in Tabs : busy[t] = (queued[t] \/ ops[t] > 0)
QueuedBehindFetch == \A t \in Tabs : queued[t] => bg[t]
NoApplyClosed == ~badApply
====
