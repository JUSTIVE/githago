---- MODULE UndoGo ----
\* Step::go (src/undo.rs), run by Store::travel through run_then's busy gate
\* (src/store.rs): the HEAD check and the move are two git processes.
\*
\* Step::go first runs `Position::read` (git rev-parse HEAD, git
\* symbolic-ref HEAD) and refuses with Refused::Moved unless HEAD is at
\* the step's `from`; then, in a second git process, it moves HEAD to `to`
\* (`git reset --soft/--mixed/--keep <to>`, or `git checkout`). Nothing
\* makes the read and the move one step: a terminal, an editor's git
\* integration or a hook can move HEAD in between (Outside).
\*
\* The promise (NoBlindMove, as in UndoRun): Undo and Redo move HEAD only
\* from where the step left it, so they never throw away a move they did
\* not record. UndoRun models Step::go as one atomic action; this model
\* splits it.
\*
\* Atomic = FALSE (UndoGo.cfg: the code as written) must fail.
\* Atomic = TRUE (UndoGoAtomic.cfg: a suggested fix, not the code) does the
\* check and the move in one compare-and-swap: `git update-ref HEAD <to>
\* <from>` (refused when HEAD is not at <from>), then the index / work tree
\* step (`git read-tree -m -u` or `git reset` with HEAD already at <to>).
EXTENDS Integers

CONSTANTS MaxMoves, MaxTravels, Atomic

VARIABLES
    head,     \* HEAD on disk (a position number)
    nextPos,  \* the next fresh position a move goes to
    step,     \* the step Undo holds: [from, to] (undo: after -> before)
    pc,       \* the travel task: "idle", "check" (about to read HEAD), "move", "done"
    blind,    \* ghost: HEAD was moved from a position the step did not leave it at
    travels   \* how many Undo presses (the bound)

vars == <<head, nextPos, step, pc, blind, travels>>

\* A githago commit moved HEAD 0 -> 1 and recorded it; Undo goes 1 -> 0.
Init ==
    /\ head = 1 /\ nextPos = 2
    /\ step = [from |-> 1, to |-> 0]
    /\ pc = "idle" /\ blind = FALSE /\ travels = 0

\* Store::undo: the step taken on the engine thread, run_then starts the task.
Press ==
    /\ pc = "idle" /\ travels < MaxTravels
    /\ pc' = "check" /\ travels' = travels + 1
    /\ UNCHANGED <<head, nextPos, step, blind>>

\* Step::go's `Position::read(root) != Some(from)` check (a git process).
Check ==
    /\ pc = "check"
    /\ IF head /= step.from
         THEN pc' = "done" /\ UNCHANGED <<head, blind>>   \* Refused::Moved
         ELSE IF Atomic
                THEN /\ head' = step.to /\ pc' = "done"   \* the CAS moves at once
                     /\ UNCHANGED blind
                ELSE pc' = "move" /\ UNCHANGED <<head, blind>>
    /\ UNCHANGED <<nextPos, step, travels>>

\* Step::go's `git reset --keep <to>` (or --soft, --mixed, checkout): a
\* second git process, which moves HEAD from wherever it is now. Git may
\* refuse (Refused::Blocked), HEAD not moved.
Move ==
    /\ pc = "move"
    /\ \/ /\ head' = step.to /\ blind' = (blind \/ head /= step.from)
       \/ UNCHANGED <<head, blind>>
    /\ pc' = "done"
    /\ UNCHANGED <<nextPos, step, travels>>

\* run_then's batch: busy cleared; ready for another press.
Finish ==
    /\ pc = "done" /\ pc' = "idle"
    /\ UNCHANGED <<head, nextPos, step, blind, travels>>

\* Something outside githago commits (or checks out) at any time.
Outside ==
    /\ nextPos <= MaxMoves
    /\ head' = nextPos /\ nextPos' = nextPos + 1
    /\ UNCHANGED <<step, pc, blind, travels>>

Next == Press \/ Check \/ Move \/ Finish \/ Outside

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ head \in 0..MaxMoves /\ nextPos \in 2..(MaxMoves + 1)
    /\ pc \in {"idle", "check", "move", "done"}
    /\ blind \in BOOLEAN /\ travels \in 0..MaxTravels

NoBlindMove == ~blind
====
