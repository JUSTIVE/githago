---- MODULE StashStop ----
\* githago's own stash Pop / Apply that stops on conflicts
\* (docs/design/everyday-git-2.md, A11; Store::stash_op, Store::refresh_focusing,
\* Store::operation in src/store.rs; StashOp::run in src/git.rs).
\*
\* No marker file says a stash stopped, so the store keeps it in memory:
\* Store::stash_op's done callback (`Ok(true)`) sets `Progress.stash`, in
\* Store::start's batch, before the operation's own read starts, and keeps
\* `Loads.started` then (`Loads.stash_from`, the model's `since`). An
\* applied read (refresh_focusing) clears `Progress.stash` when its
\* snapshot has no conflicted file and (GenGuard, the code since the fix)
\* its generation is later than that. Store::operation shows the marker
\* operation, else `Progress.stash` ("Applying stash X", Abort when the
\* index was clean, the stash's sides), else a bare `Operation::conflicts`
\* ("Files in conflict": no Abort, no stash name).
\*
\* Reads are not behind the busy gate: run_then checks `busy` only, so a
\* read started before the pop (the toolbar's Refresh, the tab shown, the
\* read of the operation just before) can still be in flight. Its
\* generation is older than the pop's own read, but newer than the last
\* applied one, so Loads::finish applies it.
\*
\* The promise:
\* - StashBanner: once nothing is loading or running, while the stash's
\*   conflicts are still on disk and the user has not pressed Done or
\*   Abort, the banner is the stash's (Progress.stash is set).
\*
\* Configs: StashStopGen.cfg (the code since the fix: the flag keeps the
\* generation started when it was set, `Loads.stash_from`, and only a read
\* started after it clears it or the resolutions) passes; StashStop.cfg
\* (mutation, the code before: any read with no conflict clears the flag)
\* must exit 12.
EXTENDS Integers, FiniteSets

CONSTANTS MaxGen, GenGuard

VARIABLES
    conf,      \* the stash's conflicts are on disk
    stopped,   \* ghost: the pop stopped and its conflicts were not resolved or ended by the user
    busy,      \* Store.busy
    task,      \* the pop: "idle", "work", "done", "over"
    loads,     \* reads in flight: [gen, pc, conf]
    started,   \* Loads.started
    applied,   \* Loads.applied
    flag,      \* Progress.stash is Some
    since      \* (fix) the generation started when the flag was set

vars == <<conf, stopped, busy, task, loads, started, applied, flag, since>>

Init ==
    /\ conf = FALSE /\ stopped = FALSE /\ busy = FALSE /\ task = "idle"
    /\ loads = {} /\ started = 0 /\ applied = 0 /\ flag = FALSE /\ since = 0

\* Store::refresh: the toolbar's Refresh, Store::shown, a read already
\* started by an earlier operation; not behind the gate.
Refresh ==
    /\ started < MaxGen
    /\ started' = started + 1
    /\ loads' = loads \cup {[gen |-> started + 1, pc |-> "read", conf |-> FALSE]}
    /\ UNCHANGED <<conf, stopped, busy, task, applied, flag, since>>

\* Snapshot::load_signed: the status (conflicted files) read.
Read(l) ==
    /\ l.pc = "read"
    /\ loads' = (loads \ {l}) \cup {[l EXCEPT !.pc = "apply", !.conf = conf]}
    /\ UNCHANGED <<conf, stopped, busy, task, started, applied, flag, since>>

\* refresh_focusing's batch: applied when newer (Loads::finish); a
\* snapshot with no conflicted file clears Progress.stash.
Apply(l) ==
    /\ l.pc = "apply"
    /\ loads' = loads \ {l}
    /\ IF l.gen > applied
         THEN /\ applied' = l.gen
              /\ flag' = IF ~l.conf /\ (~GenGuard \/ l.gen > since) THEN FALSE ELSE flag
         ELSE UNCHANGED <<applied, flag>>
    /\ UNCHANGED <<conf, stopped, busy, task, started, since>>

\* Store::stash_op -> run_then: the gate.
StartPop ==
    /\ task = "idle" /\ ~busy
    /\ busy' = TRUE /\ task' = "work"
    /\ UNCHANGED <<conf, stopped, loads, started, applied, flag, since>>

\* StashOp::run: `git stash pop` stops on conflicts (Ok(true)).
Work ==
    /\ task = "work"
    /\ conf' = TRUE /\ stopped' = TRUE /\ task' = "done"
    /\ UNCHANGED <<busy, loads, started, applied, flag, since>>

\* Store::start's batch: busy cleared, the callback sets Progress.stash;
\* then the operation's own read starts (refresh_focusing).
Finish ==
    /\ task = "done" /\ started < MaxGen
    /\ busy' = FALSE /\ task' = "over"
    /\ flag' = TRUE /\ since' = started
    /\ started' = started + 1
    /\ loads' = loads \cup {[gen |-> started + 1, pc |-> "read", conf |-> FALSE]}
    /\ UNCHANGED <<conf, stopped, applied>>

\* The user's Done / Abort, or the last conflict resolved: the stash
\* banner may go (the promise no longer asks for it).
End ==
    /\ stopped
    /\ stopped' = FALSE /\ conf' = FALSE /\ flag' = FALSE
    /\ UNCHANGED <<busy, task, loads, started, applied, since>>

Next ==
    \/ Refresh \/ StartPop \/ Work \/ Finish \/ End
    \/ \E l \in loads : Read(l) \/ Apply(l)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ conf \in BOOLEAN /\ stopped \in BOOLEAN /\ busy \in BOOLEAN /\ flag \in BOOLEAN
    /\ task \in {"idle", "work", "done", "over"}
    /\ applied \in 0..MaxGen /\ started \in 0..MaxGen /\ since \in 0..MaxGen

Quiet == loads = {} /\ ~busy /\ task \in {"idle", "over"}

StashBanner == (Quiet /\ stopped /\ conf) => flag
====
