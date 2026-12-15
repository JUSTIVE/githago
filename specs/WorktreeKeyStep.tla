---- MODULE WorktreeKeyStep ----
\* A key's step past the last loaded row of the history, waiting for the
\* next page, while a worktree status pass adds or removes a worktree's
\* work-in-progress row (docs/design/worktree-wip.md; src/store.rs
\* `step_selection` -> `wait_for_page` (`Marks.pending`: the step, the
\* listed length `at`, the anchor id), `follow_pages` (the effect that
\* applies it when `len > at`), `skip_worktree_rows`, `worktree_pass`).
\*
\* The history lists commits 1..C (a page is one commit here) and, when a
\* worktree's row is woven (`wip`), one more row directly above that
\* worktree's HEAD, which is a listed commit: always above the last one.
\* `follow_pages` runs as part of every step that changes the listed rows
\* (a page landing, a pass landing).
\*
\* The promise (`StepMoves`): Down pressed on the last loaded commit with
\* more to come ends, once the step is applied, on the commit after it:
\* the press is never used up without a move.
\*
\* ByLength = TRUE is the code: the step is applied once the listed length
\* (worktree rows included) passes `at`. FALSE is a fix: applied once a
\* commit follows the anchor (row_of(anchor) + 1 < len, past worktree
\* rows), else it keeps waiting.
EXTENDS Naturals

CONSTANTS MaxC, ByLength

NoWait == [at |-> 0, anchor |-> 0]

VARIABLES
    c,        \* commits loaded (Snapshot.commits)
    wip,      \* a worktree's row is woven (0 or 1)
    sel,      \* the selected commit
    pending,  \* Marks.pending: [at, anchor], NoWait for none
    loading,  \* load_more's read in flight
    lost      \* ghost: a step applied without moving

vars == <<c, wip, sel, pending, loading, lost>>

Len(cc, w) == cc + w

TypeOK ==
    /\ c \in 1..MaxC
    /\ wip \in 0..1
    /\ sel \in 1..MaxC
    /\ pending \in [at : 0..(MaxC + 1), anchor : 0..MaxC]
    /\ loading \in BOOLEAN
    /\ lost \in BOOLEAN

Init ==
    /\ c = 1
    /\ wip = 0
    /\ sel = 1
    /\ pending = NoWait
    /\ loading = FALSE
    /\ lost = FALSE

\* follow_pages over the rows now listed (cc commits, w worktree rows).
Due(cc, w) ==
    IF ByLength THEN Len(cc, w) > pending.at ELSE cc > pending.anchor

Settle(cc, w) ==
    IF pending # NoWait /\ Due(cc, w)
    THEN \* from the anchor's row, one down, past worktree rows
         LET to == IF cc > pending.anchor THEN pending.anchor + 1 ELSE pending.anchor
         IN /\ sel' = to
            /\ lost' = (lost \/ to = pending.anchor)
            /\ pending' = NoWait
    ELSE IF pending # NoWait /\ cc = MaxC /\ ~loading'
    THEN \* nothing more to come: let go
         /\ pending' = NoWait
         /\ lost' = TRUE
         /\ UNCHANGED sel
    ELSE UNCHANGED <<sel, pending, lost>>

\* step_selection: Down on the last commit with more to come: wait_for_page
\* (the listed length, the anchor) and load_more.
PressDown ==
    /\ pending = NoWait
    /\ sel = c
    /\ c < MaxC
    /\ pending' = [at |-> Len(c, wip), anchor |-> c]
    /\ loading' = TRUE
    /\ UNCHANGED <<c, wip, sel, lost>>

\* The page's read applied (a commit more), follow_pages in the same batch.
PageLands ==
    /\ loading
    /\ loading' = FALSE
    /\ c' = c + 1
    /\ UNCHANGED wip
    /\ Settle(c + 1, wip)

\* A worktree status pass lands: a worktree's row comes or goes.
PassLands ==
    /\ wip' = 1 - wip
    /\ UNCHANGED <<c, loading>>
    /\ Settle(c, 1 - wip)

\* The user selects the last loaded commit (a press, End).
SelectLast ==
    /\ pending = NoWait
    /\ sel' = c
    /\ UNCHANGED <<c, wip, pending, loading, lost>>

Next == SelectLast \/ PressDown \/ PageLands \/ PassLands

Spec == Init /\ [][Next]_vars

StepMoves == ~lost
====
