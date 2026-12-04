---- MODULE StashLanes ----
\* The lanes of stash rows in the history graph (docs/design/stash-graph.md
\* section 2.3): `graph::layout_kinds` (src/graph.rs), which walks the woven
\* rows newest first and, row by row, gives each its lane, ends the lanes
\* that waited for it (`merges_in`), opens lanes for its other parents
\* (`forks_out`) and keeps `dashing`, the lanes that began at a stash and
\* have not reached its base. A row's `dashed` lanes are drawn as the grey
\* dashed connector (`graph::strokes`, `history::paint`).
\*
\* The history is not fixed: each step lays the next row and chooses, as it
\* does, its kind (a commit or a stash) and its parents among the rows below
\* it or ids past the loaded rows (N+1 .. N+Beyond: a page not loaded, the
\* line running to the bottom edge). Nothing waits for a stash (it is never
\* a parent), a stash has at most one parent (its base, a commit; none when
\* its base is unreachable and nothing more follows), a commit at most two.
\* So every topo-ordered history of N rows (with merges) is explored.
\*
\* Promise (what the user reads off the graph): a stash branches off the
\* commit it was made on on a lane of its own, and its dashed grey line runs
\* from its mark down to that commit's node, where it turns in.
\*   OwnLane: a stash is never on its base's lane.
\*   ReachesBase: at the base's row the stash's lane turns in (merges_in),
\*     dashed.
\*   AllTheWay: on every row between the stash and its base (or the bottom
\*     edge, its base not loaded) the stash's lane is dashed and no row's
\*     node sits on it.
\*   NoPlainDashed: a lane is dashed only where it carries a stash's line
\*     (a commit-to-commit line keeps its lane colour).
\*
\* Constants:
\*   Before: the layout before the review round (a commit takes the first
\*     lane waiting for it, stash or not; a stash opens the first free lane).
\*   ForkSkipsStash: a suggested fix: a merge's second parent opens its own
\*     lane instead of reusing a lane only a stash's line waits in (the code:
\*     `lanes.iter().position(|l| *l == Some(parent))`, any lane).
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS N, Beyond, Before, ForkSkipsStash

VARIABLES
    i,        \* the next row to lay (1..N; N+1 when all are laid)
    lanes,    \* `lanes`: lane -> the id it waits for, 0 for none
    dashing,  \* `dashing`: the lanes on their way down from a stash
    kind,     \* row -> "c" (commit) or "s" (stash), chosen as it is laid
    par,      \* row -> its parents (ids), chosen as it is laid
    rLane, rDashed, rMerges, rForks   \* the laid rows' `Row` fields

vars == <<i, lanes, dashing, kind, par, rLane, rDashed, rMerges, rForks>>

Rows == 1..N
Ids == 1..(N + Beyond)
MinOf(S) == CHOOSE x \in S : \A y \in S : x <= y

Free(L) == {l \in 1..Len(L) : L[l] = 0}
\* free_slot: the first free lane, else a new one.
FreeSlot(L) == IF Free(L) # {} THEN MinOf(Free(L)) ELSE Len(L) + 1
\* nth_free(lanes, 1): the second free lane, growing `lanes` to reach it.
SecondFree(L) ==
    LET F == Free(L) IN
    IF Cardinality(F) >= 2 THEN MinOf(F \ {MinOf(F)})
    ELSE IF Cardinality(F) = 1 THEN Len(L) + 1
    ELSE Len(L) + 2
Grow(L, k) == IF k <= Len(L) THEN L ELSE L \o [x \in 1..(k - Len(L)) |-> 0]
RECURSIVE Trim(_)
Trim(L) == IF Len(L) > 0 /\ L[Len(L)] = 0 THEN Trim(SubSeq(L, 1, Len(L) - 1)) ELSE L
Busy(L) == {l \in 1..Len(L) : L[l] # 0}

Parents(r, k) ==
    IF k = "s" THEN {<<>>} \cup {<<p>> : p \in (r + 1)..(N + Beyond)}
    ELSE {<<>>} \cup {<<p>> : p \in (r + 1)..(N + Beyond)}
               \cup {x \in {<<p, q>> : p \in (r + 1)..(N + Beyond), q \in (r + 1)..(N + Beyond)} : x[1] # x[2]}

Init ==
    /\ i = 1
    /\ lanes = <<>>
    /\ dashing = {}
    /\ kind = [r \in Rows |-> "c"]
    /\ par = [r \in Rows |-> <<>>]
    /\ rLane = [r \in Rows |-> 0]
    /\ rDashed = [r \in Rows |-> {}]
    /\ rMerges = [r \in Rows |-> {}]
    /\ rForks = [r \in Rows |-> {}]

\* One pass of layout_kinds' loop: the row `i`, of kind k with parents P.
Lay ==
    /\ i <= N
    /\ \E k \in {"c", "s"} :
       \E P \in Parents(i, k) :
        LET waiting == {l \in 1..Len(lanes) : lanes[l] = i}
            top == Busy(lanes)
            plainSet == IF Before THEN waiting ELSE {l \in waiting : l \notin dashing}
            unwaited == Len(P) >= 1 /\ ~\E l \in 1..Len(lanes) : lanes[l] = P[1] /\ l \notin dashing
            lane == IF plainSet # {} THEN MinOf(plainSet)
                    ELSE IF ~Before /\ k = "s" /\ unwaited THEN SecondFree(lanes)
                    ELSE FreeSlot(lanes)
            L1 == Grow(lanes, lane)
            merges == waiting \ {lane}
            L2 == [l \in 1..Len(L1) |-> IF l \in merges THEN 0 ELSE L1[l]]
            L3 == [L2 EXCEPT ![lane] = IF Len(P) >= 1 THEN P[1] ELSE 0]
            q == IF Len(P) = 2 THEN P[2] ELSE 0
            reuse == {l \in 1..Len(L3) : L3[l] = q /\ (ForkSkipsStash => l \notin dashing)}
            target == IF reuse # {} THEN MinOf(reuse) ELSE FreeSlot(L3)
            L4 == IF q = 0 THEN L3 ELSE [Grow(L3, target) EXCEPT ![target] = q]
            forks == IF q = 0 THEN {} ELSE {target}
            L5 == Trim(L4)
            bottom == Busy(L5)
            opens == IF k = "s" /\ lane \in bottom THEN {lane} ELSE {}
        IN
        \* Nothing waits for a stash: a row some line waits for is a commit.
        /\ (waiting # {} => k = "c")
        /\ lanes' = L5
        /\ dashing' = (dashing \ (waiting \cup forks \cup {lane})) \cup opens
        /\ kind' = [kind EXCEPT ![i] = k]
        /\ par' = [par EXCEPT ![i] = P]
        /\ rLane' = [rLane EXCEPT ![i] = lane]
        /\ rDashed' = [rDashed EXCEPT ![i] = (dashing \cap top) \cup opens]
        /\ rMerges' = [rMerges EXCEPT ![i] = merges \ {lane}]
        /\ rForks' = [rForks EXCEPT ![i] = forks \ {lane}]
        /\ i' = i + 1

Done == i > N /\ UNCHANGED vars

Next == Lay \/ Done

Spec == Init /\ [][Next]_vars

Laid == 1..(i - 1)
Stashes == {s \in Laid : kind[s] = "s" /\ Len(par[s]) = 1}
Base(s) == par[s][1]
\* The rows below stash s its line passes: to its base, or to the last laid.
Between(s) == IF Base(s) \in Laid THEN (s + 1)..(Base(s) - 1) ELSE (s + 1)..(i - 1)

TypeOK ==
    /\ i \in 1..(N + 1)
    /\ lanes \in Seq(0..(N + Beyond))
    /\ dashing \subseteq 1..(2 * N + 2)
    /\ kind \in [Rows -> {"c", "s"}]
    /\ \A r \in Rows : par[r] \in Seq(Ids) /\ Len(par[r]) <= 2

OwnLane == \A s \in Stashes : Base(s) \in Laid => rLane[s] # rLane[Base(s)]

ReachesBase ==
    \A s \in Stashes : Base(s) \in Laid =>
        rLane[s] \in rMerges[Base(s)] /\ rLane[s] \in rDashed[Base(s)]

AllTheWay ==
    \A s \in Stashes : \A r \in Between(s) :
        rLane[s] \in rDashed[r] /\ rLane[r] # rLane[s] /\ rLane[s] \notin rForks[r]

NoPlainDashed ==
    \A r \in Laid : \A l \in rDashed[r] :
        \E s \in Stashes : s <= r /\ rLane[s] = l /\ (r = s \/ r \in Between(s) \/ r = Base(s))
====
