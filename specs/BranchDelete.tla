---- MODULE BranchDelete ----
\* Delete of a local branch (src/shell/branch_menu.rs `confirm_delete`;
\* src/git.rs `merged_at`, `Confirmed::delete`, `BranchOp::Delete`;
\* src/store.rs `branch_op`). `confirm_delete` counts the commits only the
\* branch has (`git::merged_at`: not on HEAD nor its upstream, counted at
\* the commits the three are on, its `Tips`) on a blocking thread, then
\* waits for the user on a native alert (no busy gate held, for as long as
\* the user takes), then, on a count of 0, deletes; on a count above 0, a
\* second, red alert names the count and its "Delete anyway" deletes with
\* `force`.
\*
\* `unmerged` is the number of commits only the branch has on disk now.
\* While the alerts are open it can change: a terminal `git reset` of
\* HEAD's branch, a `git commit` on the branch made in a terminal (switch,
\* commit, switch back), a background fetch moving the upstream (a force
\* push rewinds it).
\*
\* The promise (ForceNamed): a delete that leaves commits unreachable has
\* had the user's explicit "Delete anyway" on an alert that named that
\* many commits.
\*
\* Recheck = TRUE is the code: `Confirmed::delete` reads the three
\* commits again in the delete's own work and refuses ("BRANCH changed
\* since you confirmed; try again.") when any differs from those counted,
\* then removes the ref with `git update-ref -d refs/heads/<name> <tip
\* counted>` (compare-and-delete: a commit landing on the branch after
\* the check still fails it), then its config section. The same three
\* commits give the same count, so `unmerged # counted` below is a
\* weaker test than the code's (which also refuses when they moved and
\* the count did not): the code refuses in more states, all "kept".
\* Recheck = FALSE (the first version: counted before the alerts,
\* `git branch -D` after them) is kept as a mutation.
EXTENDS Naturals

CONSTANTS MaxUnmerged, Recheck

VARIABLES
    unmerged,  \* commits only the branch has, on disk now
    phase,     \* "idle" | "counting" | "first" | "second" | "gone" | "kept"
    counted,   \* what git::merged returned
    named,     \* the count the red alert named, or 99 when none was shown
    lost,      \* commits left unreachable by the delete, 99 before it
    moves      \* external moves so far (bound)

vars == <<unmerged, phase, counted, named, lost, moves>>

None == 99

Init ==
    /\ unmerged \in 0..MaxUnmerged
    /\ phase = "idle" /\ counted = None /\ named = None /\ lost = None /\ moves = 0

TypeOK ==
    /\ unmerged \in 0..MaxUnmerged
    /\ phase \in {"idle", "counting", "first", "second", "gone", "kept"}
    /\ counted \in (0..MaxUnmerged) \cup {None}
    /\ named \in (0..MaxUnmerged) \cup {None}
    /\ lost \in (0..MaxUnmerged) \cup {None}

\* The menu's Delete or ⌘⌫ on the row: confirm_delete starts.
Ask == phase = "idle" /\ phase' = "counting" /\ UNCHANGED <<unmerged, counted, named, lost, moves>>

\* git::merged on its blocking thread, then the first alert opens.
Count ==
    /\ phase = "counting"
    /\ counted' = unmerged /\ phase' = "first"
    /\ UNCHANGED <<unmerged, named, lost, moves>>

\* Something outside the dialog moves HEAD, the branch or its upstream.
Move ==
    /\ phase \in {"counting", "first", "second"} /\ moves < 2
    /\ \E n \in 0..MaxUnmerged : n # unmerged /\ unmerged' = n
    /\ moves' = moves + 1
    /\ UNCHANGED <<phase, counted, named, lost>>

\* Store::branch_op(Delete { expect: Some(confirmed), .. }): with
\* Recheck, refused when the count is not the one confirmed, else the
\* compare-and-delete in the same step; without, `git branch -D`.
Delete ==
    IF Recheck /\ unmerged # counted
    THEN phase' = "kept" /\ UNCHANGED <<lost>>
    ELSE phase' = "gone" /\ lost' = unmerged

\* The first alert: Cancel, or its "Delete" (count 0: -D at once) /
\* "Continue…" (to the red alert, which names the count).
First ==
    /\ phase = "first"
    /\ \/ phase' = "kept" /\ UNCHANGED <<lost, named>>
       \/ counted = 0 /\ Delete /\ UNCHANGED named
       \/ counted > 0 /\ phase' = "second" /\ named' = counted /\ UNCHANGED lost
    /\ UNCHANGED <<unmerged, counted, moves>>

\* The red alert: Cancel, or "Delete anyway".
Second ==
    /\ phase = "second"
    /\ \/ phase' = "kept" /\ UNCHANGED lost
       \/ Delete
    /\ UNCHANGED <<unmerged, counted, named, moves>>

Next == Ask \/ Count \/ Move \/ First \/ Second

Spec == Init /\ [][Next]_vars

ForceNamed == (lost # None /\ lost > 0) => named = lost
====
