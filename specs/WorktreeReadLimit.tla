---- MODULE WorktreeReadLimit ----
\* Which time limit each worktree's status gets (R2; src/git.rs
\* `read_worktree_wips_timed`, `read_worktree_wips_with`, `status_limit`;
\* src/store.rs `WipPass.read`, `WipPass::land`, the pass's task in
\* `Store::worktree_pass`; docs/design/worktree-wip.md 2.6).
\*
\* Steps:
\*   Start(c): `worktree_pass` starts a pass over the listed candidates c
\*     (`git::listed_worktrees`: a worktree whose HEAD is off the listed
\*     commits, or that `git worktree list` missed, is not among them) with
\*     `read = m.wip_pass.read.clone()`. A path in `read` gets 5 s, any
\*     other 20 s.
\*   Finish(o): each candidate's status is read to the end ("done"),
\*     failed ("fail": counted as read) or killed at its limit ("timeout").
\*     The reader returns `WipRead.read` = the candidates in `read` or done
\*     (the code), and `land` stores it.
\*   Lost: the task's `blocking` failed (`found` is Err): `read` is kept.
\*
\* Promise (FirstOnly, the brief's "a first read gets 20 s, once per
\* path"): a worktree whose status some earlier pass read to the end never
\* gets 20 s again. `ever` is a ghost: every path any pass read to the end.
\*
\* PruneToCandidates = TRUE: the code (and the brief's "pruned to the
\* current candidates when a pass lands"). FALSE: a suggested fix that
\* keeps the earlier paths (pruned to the worktree list instead, which the
\* model does not shrink).
EXTENDS FiniteSets

CONSTANTS P, PruneToCandidates

VARIABLES readSet, ever, running, cand, startRead, broken

vars == <<readSet, ever, running, cand, startRead, broken>>

TypeOK ==
    /\ readSet \subseteq P /\ ever \subseteq P /\ running \in BOOLEAN
    /\ cand \subseteq P /\ startRead \subseteq P /\ broken \in BOOLEAN

Init ==
    /\ readSet = {} /\ ever = {} /\ running = FALSE
    /\ cand = {} /\ startRead = {} /\ broken = FALSE

Start ==
    /\ ~running
    /\ \E c \in SUBSET P :
        /\ c # {}
        /\ running' = TRUE /\ cand' = c /\ startRead' = readSet
        \* `status_limit(limit, read.contains(&w.path))`: 20 s off `read`.
        /\ broken' = (broken \/ \E p \in c : p \in ever /\ p \notin readSet)
    /\ UNCHANGED <<readSet, ever>>

Finish ==
    /\ running
    /\ \E o \in [cand -> {"done", "fail", "timeout"}] :
        LET finished == {p \in cand : o[p] # "timeout"}
        IN /\ readSet' = IF PruneToCandidates
                         THEN {p \in cand : p \in startRead \/ p \in finished}
                         ELSE startRead \cup finished
           /\ ever' = ever \cup finished
    /\ running' = FALSE
    /\ UNCHANGED <<cand, startRead, broken>>

Lost ==
    /\ running
    /\ running' = FALSE
    /\ UNCHANGED <<readSet, ever, cand, startRead, broken>>

Next == Start \/ Finish \/ Lost

Spec == Init /\ [][Next]_vars

FirstOnly == ~broken
\* The other half: a path never read to the end always gets 20 s.
NeverReadGetsLong == readSet \subseteq ever
====
