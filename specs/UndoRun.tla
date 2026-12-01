---- MODULE UndoRun ----
\* Store::run's busy gate and the undo record (src/store.rs, src/undo.rs).
\*
\* Store::run_then is the gate: ignored while `busy`; else busy is set and
\* the work runs in `blocking`; back on the engine thread, one batch clears
\* busy and runs `done`. Store::run_recorded wraps an operation that may
\* move HEAD (commit, amend, reset, rebase-based rewrites, cherry-pick,
\* revert, checkout, pull): on the blocking thread it reads HEAD
\* (Position::read) right before and right after the work, and `done`
\* pushes Step::of(before, after) onto History.undo (History::record, which
\* empties History.redo). Store::undo takes History.undo's last step on the
\* engine thread and runs Step::undo through the same gate: it reads HEAD,
\* refuses (Refused::Moved) unless HEAD is at the step's `after`, else
\* resets to `before`, which git may refuse (Refused::Blocked: changes in
\* the way, HEAD not moved). `done` moves the step to History.redo
\* (History::undone), forgets it on Moved (History::forget), keeps it on
\* Blocked. Store::redo is the mirror image. Something outside githago (a
\* terminal) can move HEAD at any time.
\*
\* An operation that stops on conflicts (A11) records no step: run_recorded
\* returns none while operation::in_progress, and Store::continue_op records
\* the step when Continue ends it, through the same gate (from where the
\* branch was before: HEAD at the stop, or a rebase's orig-head). Store::undo
\* and redo do nothing while an operation is in progress. The model leaves
\* stopping out: its `Work` either moves HEAD and records, or fails.
\*
\* The promises:
\* - OwnMove: a step recorded for an operation names exactly the move that
\*   operation made, unless HEAD was moved from outside during its blocking
\*   work (the two reads are microseconds from the work on one thread; the
\*   model lets the outside in anyway and marks the step `tainted`).
\* - NoBlindMove: Undo and Redo move HEAD only from where the step left it,
\*   so they never throw away a move they did not record.
\* - BusyExact: `busy` holds exactly while a task is in flight.
\*
\* Gated = FALSE (UndoRunUngated.cfg: must fail OwnMove) is run without
\* the busy check: two operations' reads interleave. Checked = FALSE
\* (UndoRunUnchecked.cfg: must fail NoBlindMove) is Step::go without the
\* HEAD check.
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS MaxMoves, MaxStarts, Gated, Checked

None == -1

VARIABLES
    head,     \* HEAD on disk
    nextPos,  \* the next fresh position a move goes to
    busy,     \* Store.busy
    tasks,    \* tasks in flight
    undoS,    \* History.undo (last = newest)
    redoS,    \* History.redo
    blind,    \* ghost: an undo/redo moved HEAD from somewhere its step did not leave it
    starts    \* how many tasks have started (the bound)

vars == <<head, nextPos, busy, tasks, undoS, redoS, blind, starts>>

Last(s) == s[Len(s)]
Pop(s) == SubSeq(s, 1, Len(s) - 1)

Init ==
    /\ head = 0 /\ nextPos = 1 /\ busy = FALSE /\ tasks = {}
    /\ undoS = <<>> /\ redoS = <<>> /\ blind = FALSE /\ starts = 0

CanStart == (Gated => ~busy) /\ starts < MaxStarts

\* An op task: kind "op"; pc "before" (about to read HEAD), "work", "after",
\* "done"; its reads, the move it made (`own`), whether it worked, and
\* whether HEAD was moved from outside between its reads.
\* Store::commit / act / sync / checkout_pull_request -> run_recorded -> run_then.
StartOp ==
    /\ CanStart
    /\ busy' = TRUE /\ starts' = starts + 1
    /\ tasks' = tasks \cup {[id |-> starts, kind |-> "op", pc |-> "before", before |-> None, after |-> None,
                             own |-> <<None, None>>, ok |-> FALSE, tainted |-> FALSE, step |-> None, outcome |-> "none"]}
    /\ UNCHANGED <<head, nextPos, undoS, redoS, blind>>

\* run_recorded's work, on the blocking thread: Position::read before.
ReadBefore(t) ==
    /\ t.kind = "op" /\ t.pc = "before"
    /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "work", !.before = head]}
    /\ UNCHANGED <<head, nextPos, busy, undoS, redoS, blind, starts>>

\* The operation's git command: it moves HEAD to a new commit, or fails.
Work(t) ==
    /\ t.kind = "op" /\ t.pc = "work"
    /\ \/ /\ nextPos <= MaxMoves
          /\ head' = nextPos /\ nextPos' = nextPos + 1
          /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "after", !.own = <<head, nextPos>>, !.ok = TRUE]}
       \/ /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "done", !.ok = FALSE]}
          /\ UNCHANGED <<head, nextPos>>
    /\ UNCHANGED <<busy, undoS, redoS, blind, starts>>

\* Position::read after.
ReadAfter(t) ==
    /\ t.kind = "op" /\ t.pc = "after"
    /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "done", !.after = head]}
    /\ UNCHANGED <<head, nextPos, busy, undoS, redoS, blind, starts>>

\* run_then's batch: busy cleared, `done` -> History::record(Step::of(..)).
FinishOp(t) ==
    /\ t.kind = "op" /\ t.pc = "done"
    /\ tasks' = tasks \ {t}
    /\ busy' = FALSE
    /\ IF t.ok /\ t.before /= t.after
         THEN /\ undoS' = Append(undoS, [before |-> t.before, after |-> t.after, own |-> t.own, tainted |-> t.tainted])
              /\ redoS' = <<>>
         ELSE UNCHANGED <<undoS, redoS>>
    /\ UNCHANGED <<head, nextPos, blind, starts>>

\* Store::undo / Store::redo: the step taken on the engine thread, then
\* run_then (Store::travel).
StartTravel(kind) ==
    /\ CanStart
    /\ LET side == IF kind = "undo" THEN undoS ELSE redoS IN
       /\ Len(side) > 0
       /\ busy' = TRUE /\ starts' = starts + 1
       /\ tasks' = tasks \cup {[id |-> starts, kind |-> kind, pc |-> "work", before |-> None, after |-> None,
                                own |-> <<None, None>>, ok |-> FALSE, tainted |-> FALSE, step |-> Last(side), outcome |-> "none"]}
    /\ UNCHANGED <<head, nextPos, undoS, redoS, blind>>

\* Step::go on the blocking thread: from `after` to `before` (undo) or back.
TravelWork(t) ==
    /\ t.kind \in {"undo", "redo"} /\ t.pc = "work"
    /\ LET from == IF t.kind = "undo" THEN t.step.after ELSE t.step.before
           to == IF t.kind = "undo" THEN t.step.before ELSE t.step.after IN
       IF Checked /\ head /= from
         THEN /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "done", !.outcome = "moved"]}
              /\ UNCHANGED <<head, blind>>
         ELSE \/ /\ head' = to /\ blind' = (blind \/ head /= from)
                 /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "done", !.outcome = "ok"]}
              \/ /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "done", !.outcome = "blocked"]}
                 /\ UNCHANGED <<head, blind>>
    /\ UNCHANGED <<nextPos, busy, undoS, redoS, starts>>

\* run_then's batch: History::undone / redone on success, forget on Moved.
FinishTravel(t) ==
    /\ t.kind \in {"undo", "redo"} /\ t.pc = "done"
    /\ tasks' = tasks \ {t}
    /\ busy' = FALSE
    /\ LET mine == IF t.kind = "undo" THEN undoS ELSE redoS IN
       IF Len(mine) > 0 /\ Last(mine) = t.step
         THEN CASE t.outcome = "ok" ->
                     IF t.kind = "undo"
                       THEN undoS' = Pop(undoS) /\ redoS' = Append(redoS, t.step)
                       ELSE redoS' = Pop(redoS) /\ undoS' = Append(undoS, t.step)
                [] t.outcome = "moved" ->
                     IF t.kind = "undo" THEN undoS' = <<>> /\ UNCHANGED redoS ELSE redoS' = <<>> /\ UNCHANGED undoS
                [] OTHER -> UNCHANGED <<undoS, redoS>>
         ELSE UNCHANGED <<undoS, redoS>>
    /\ UNCHANGED <<head, nextPos, blind, starts>>

\* A terminal moves HEAD. An op between its two reads is tainted.
Outside ==
    /\ nextPos <= MaxMoves
    /\ head' = nextPos /\ nextPos' = nextPos + 1
    /\ tasks' = {IF t.kind = "op" /\ t.pc \in {"work", "after"} THEN [t EXCEPT !.tainted = TRUE] ELSE t : t \in tasks}
    /\ UNCHANGED <<busy, undoS, redoS, blind, starts>>

Next ==
    \/ StartOp \/ StartTravel("undo") \/ StartTravel("redo") \/ Outside
    \/ \E t \in tasks : ReadBefore(t) \/ Work(t) \/ ReadAfter(t) \/ FinishOp(t) \/ TravelWork(t) \/ FinishTravel(t)

Spec == Init /\ [][Next]_vars

Steps == {undoS[i] : i \in 1..Len(undoS)} \cup {redoS[i] : i \in 1..Len(redoS)}

TypeOK ==
    /\ head \in 0..MaxMoves /\ nextPos \in 1..(MaxMoves + 1)
    /\ busy \in BOOLEAN /\ blind \in BOOLEAN
    /\ Cardinality(tasks) <= MaxStarts

\* A recorded step is its operation's own move.
OwnMove == \A s \in Steps : ~s.tainted => <<s.before, s.after>> = s.own

NoBlindMove == ~blind

BusyExact == Gated => (busy = (tasks /= {}))

\* With the gate, one task at a time.
OneAtATime == Gated => Cardinality(tasks) <= 1
====
