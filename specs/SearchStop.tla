---- MODULE SearchStop ----
\* One search field, no scopes (0.1.17): a newer keystroke stops the older
\* run's git (docs/design/search-without-scopes.md, section 5, "each under
\* the run's Stop, killed by a newer generation"; specs/HistorySearch.tla,
\* `Kill`, `BoundedRunning`). src/find.rs `Hits::begin` hands one `Stop`
\* to the message, author and path walks (and the id filter), each
\* `git_stream` on a thread of its own; src/git.rs `git_stream` records its
\* process group in the stop (`Stopping.group`, one slot) under the lock as
\* it spawns (`Spawn`) and clears it as it reaps (`Reap`); `Stop::stop`
\* sets `stopped` and terminates the recorded group, then its `children`
\* (`StopRun`, from `Search::next`). A terminated git ends (`Die`).
\*
\* The promise (StoppedEnds): once the run is stopped, none of its git
\* processes keeps running unsignalled to its natural end.
\*
\* Children: each walk runs under `stop.child()` (as src/lines.rs does for
\* its parts), so `Stop::stop` reaches every one. FALSE: the code.
EXTENDS Naturals, FiniteSets

CONSTANTS Procs, Children

VARIABLES
    st,       \* proc -> "idle" "running" "termed" "ended"
    group,    \* the shared stop's slot: a proc, or "none"
    cgroup,   \* proc -> its child stop's slot (Children): a proc or "none"
    stopped   \* Stopping.stopped

vars == <<st, group, cgroup, stopped>>

Init == st = [p \in Procs |-> "idle"] /\ group = "none" /\ cgroup = [p \in Procs |-> "none"] /\ stopped = FALSE

TypeOK ==
    /\ st \in [Procs -> {"idle", "running", "termed", "ended"}]
    /\ group \in Procs \cup {"none"} /\ cgroup \in [Procs -> Procs \cup {"none"}]
    /\ stopped \in BOOLEAN

\* git_stream: under the lock, a stopped stop spawns nothing; else the
\* group is recorded.
Spawn(p) ==
    /\ st[p] = "idle"
    /\ IF stopped
         THEN st' = [st EXCEPT ![p] = "ended"] /\ UNCHANGED <<group, cgroup>>
         ELSE /\ st' = [st EXCEPT ![p] = "running"]
              /\ IF Children THEN cgroup' = [cgroup EXCEPT ![p] = p] /\ UNCHANGED group
                             ELSE group' = p /\ UNCHANGED cgroup
    /\ UNCHANGED stopped

\* git_stream: git exits by itself (its walk done); reaped under the lock,
\* the slot cleared.
Reap(p) ==
    /\ st[p] = "running"
    /\ st' = [st EXCEPT ![p] = "ended"]
    /\ IF Children THEN cgroup' = [cgroup EXCEPT ![p] = "none"] /\ UNCHANGED group
                   ELSE group' = "none" /\ UNCHANGED cgroup
    /\ UNCHANGED stopped

\* Stop::stop (Search::next for a newer generation): the recorded group
\* terminated, and every child's.
StopRun ==
    /\ ~stopped
    /\ stopped' = TRUE
    /\ st' = [p \in Procs |->
                IF st[p] = "running" /\ (group = p \/ cgroup[p] = p) THEN "termed" ELSE st[p]]
    /\ group' = "none" /\ cgroup' = [p \in Procs |-> "none"]

\* A terminated git ends.
Die(p) ==
    /\ st[p] = "termed"
    /\ st' = [st EXCEPT ![p] = "ended"]
    /\ UNCHANGED <<group, cgroup, stopped>>

Next == StopRun \/ \E p \in Procs : Spawn(p) \/ Reap(p) \/ Die(p)

Spec == Init /\ [][Next]_vars

StoppedEnds == stopped => \A p \in Procs : st[p] # "running"
====
