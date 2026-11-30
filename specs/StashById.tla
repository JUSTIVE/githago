---- MODULE StashById ----
\* git::StashOp::run (src/git.rs): `stash_ref` lists the stashes and finds
\* the place of the selected stash's commit (`stash@{n}`), then a second
\* git process runs `git stash pop|apply|drop stash@{n}`. A `git stash
\* push` (a terminal, an editor, another githago tab on a worktree of the
\* same repository: the busy gate is per store) between the two shifts
\* the list, and the second process acts on another stash.
\*
\* ByCommit = FALSE is the code. ByCommit = TRUE: the act names the commit
\* (`git stash apply <id>`) or re-checks `stash@{n}` = id in the same step
\* (a suggested fix; for drop git takes only `stash@{n}`, so the re-check
\* narrows the window rather than closing it).
\*
\* Promise (Right): the stash an operation removed is the one the user chose.
EXTENDS Naturals, Sequences

CONSTANTS ByCommit, MaxPush

VARIABLES list, at, phase, removed, pushes

vars == <<list, at, phase, removed, pushes>>

Target == "chosen"

Init == /\ list = <<Target>> /\ at = 0 /\ phase = "idle" /\ removed = "none" /\ pushes = 0

TypeOK == phase \in {"idle", "looked", "done"} /\ at \in 0..(MaxPush + 1)

\* stash_ref: the place of the chosen stash now.
Lookup ==
    /\ phase = "idle"
    /\ at' = CHOOSE i \in 1..Len(list) : list[i] = Target
    /\ phase' = "looked"
    /\ UNCHANGED <<list, removed, pushes>>

\* A stash pushed outside this operation: it becomes stash@{0}.
Push ==
    /\ pushes < MaxPush /\ phase # "done"
    /\ list' = <<"other">> \o list
    /\ pushes' = pushes + 1
    /\ UNCHANGED <<at, phase, removed>>

\* `git stash drop stash@{n}` (or pop: the same removal when it applies).
Act ==
    /\ phase = "looked"
    /\ LET i == IF ByCommit THEN CHOOSE j \in 1..Len(list) : list[j] = Target ELSE at
       IN /\ removed' = list[i]
          /\ list' = SubSeq(list, 1, i - 1) \o SubSeq(list, i + 1, Len(list))
    /\ phase' = "done"
    /\ UNCHANGED <<at, pushes>>

Next == Lookup \/ Push \/ Act

Right == removed \in {"none", Target}
====
