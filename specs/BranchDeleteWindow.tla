---- MODULE BranchDeleteWindow ----
\* The confirmed delete's own work, step by step (src/git.rs
\* `Confirmed::delete`, run by `Store::start` under the busy gate):
\*   1. `Tips::read`: rev-parse of the branch, HEAD and the upstream,
\*      compared with the tips the alerts counted at (refused if any moved);
\*   2. `git worktree list` (refused if the branch is checked out);
\*   3. `git update-ref -d refs/heads/<name> <tip counted>`: compare-and-
\*      delete on the branch's tip ALONE.
\* BranchDelete.tla folds 1-3 into one step. Between 1 and 3 a git in a
\* terminal can still move HEAD (`git reset --hard HEAD~1` on main) or the
\* upstream (`git fetch` / `git push --force` from a terminal; githago's
\* own background fetch is held off by the gate), which changes how many
\* commits only the branch has without moving its tip; or it can commit
\* on the branch itself, which moves its tip.
\*
\* The promise (ForceNamed, as in BranchDelete.tla): a delete that leaves
\* commits unreachable from HEAD and the upstream has had the user's
\* "Delete anyway" on an alert that named that many commits.
\*
\* Atomic = TRUE: the suggested fix, steps 1 and 3 as one ref transaction
\* (`git update-ref --stdin`: `verify HEAD <oid>`, `verify <upstream>
\* <oid>`, `delete refs/heads/<name> <oid>`), so no move fits between.
\* Atomic = FALSE: the code.
EXTENDS Naturals

CONSTANTS MaxUnmerged, Atomic

VARIABLES
    unmerged,  \* commits only the branch has, on disk now
    tipMoved,  \* the branch's tip is no longer the one counted
    otherMoved,\* HEAD or the upstream is no longer the one counted
    phase,     \* "confirmed" | "checked" | "gone" | "kept"
    counted,   \* the count the alerts named (the user said yes to it)
    lost,      \* commits left unreachable, None before the delete
    moves

vars == <<unmerged, tipMoved, otherMoved, phase, counted, lost, moves>>

None == 99

Init ==
    /\ unmerged \in 0..MaxUnmerged
    /\ counted = unmerged
    /\ tipMoved = FALSE /\ otherMoved = FALSE
    /\ phase = "confirmed" /\ lost = None /\ moves = 0

TypeOK ==
    /\ unmerged \in 0..MaxUnmerged
    /\ tipMoved \in BOOLEAN /\ otherMoved \in BOOLEAN
    /\ phase \in {"confirmed", "checked", "gone", "kept"}
    /\ counted \in 0..MaxUnmerged
    /\ lost \in (0..MaxUnmerged) \cup {None}

\* A terminal git moves HEAD or the upstream (the branch's tip stays).
MoveOther ==
    /\ phase \in {"confirmed", "checked"} /\ moves < 2
    /\ \E n \in 0..MaxUnmerged : n # unmerged /\ unmerged' = n
    /\ otherMoved' = TRUE /\ moves' = moves + 1
    /\ UNCHANGED <<tipMoved, phase, counted, lost>>

\* A terminal commit on the branch (its tip moves).
MoveTip ==
    /\ phase \in {"confirmed", "checked"} /\ moves < 2
    /\ \E n \in 0..MaxUnmerged : unmerged' = n
    /\ tipMoved' = TRUE /\ moves' = moves + 1
    /\ UNCHANGED <<otherMoved, phase, counted, lost>>

\* Confirmed::delete: Tips::read and the compare (step 1). With Atomic,
\* the compare and the delete are one transaction.
Recheck ==
    /\ phase = "confirmed"
    /\ IF tipMoved \/ otherMoved
          THEN phase' = "kept" /\ UNCHANGED lost
          ELSE IF Atomic
                 THEN phase' = "gone" /\ lost' = unmerged
                 ELSE phase' = "checked" /\ UNCHANGED lost
    /\ UNCHANGED <<unmerged, tipMoved, otherMoved, counted, moves>>

\* `git update-ref -d refs/heads/<name> <tip>` (step 3; the worktree
\* list in between only widens the window).
Remove ==
    /\ phase = "checked"
    /\ IF tipMoved
          THEN phase' = "kept" /\ UNCHANGED lost
          ELSE phase' = "gone" /\ lost' = unmerged
    /\ UNCHANGED <<unmerged, tipMoved, otherMoved, counted, moves>>

Next == MoveOther \/ MoveTip \/ Recheck \/ Remove

Spec == Init /\ [][Next]_vars

\* `named` is the count confirmed when it was above 0 (the red alert).
ForceNamed == (lost # None /\ lost > 0) => (counted > 0 /\ counted = lost)
====
