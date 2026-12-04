---- MODULE StashReach ----
\* Which stashes get a dashed line in the history graph, and how far it runs
\* (docs/design/graph-bands.md section 2.7). `git::weave_stashes`
\* (src/git.rs) gives a stash row its base as its only parent when the base
\* is listed (however many rows below the stash row); otherwise no parent, so
\* its mark stands alone. (An earlier version also cut a base more than
\* `STASH_REACH` rows below; on crepe that left none of 29 stashes connected,
\* so the cut is gone.) `graph::layout_kinds` (src/graph.rs, unchanged,
\* with the fork fix of e1f2c7f: ForkSkipsStash) then lays the rows.
\*
\* As in StashLanes.tla, each step lays the next row and chooses its kind
\* and, for a commit, its parents among the rows below or ids past the
\* loaded rows (N+1 .. N+Beyond: a page not loaded). For a stash it chooses
\* its real base (`Stash.base`): a row below, an id past the loaded rows, or
\* none (`stash.base` empty); `Rule` turns that into the parents
\* weave_stashes hands to layout_kinds. Every topo-ordered history of N rows
\* and every page boundary (the loaded rows are the first N; `More`: a page
\* may follow) is explored, since the relayout after a page landing is the
\* same function of a longer list.
\*
\* Promise (the user's complaint on crepe: 29 stashes, the graph column
\* shrank to 'G'): no stash holds a lane down to the bottom edge of the
\* loaded rows, and every stash whose base is listed branches off it; what
\* is drawn still reads right (StashLanes' four invariants).
\*   NoDashToBottom: once every row is laid, no lane still open at the
\*     bottom edge is a stash's dashed line.
\*   ListedDrawn: a stash whose base is listed keeps its base as its
\*     parent, so its dashed line is drawn, however far below the base is
\*     (the promise of e1f2c7f, kept by section 2.7).
\*
\* Constants:
\*   More: snapshot.more, older rows may follow.
\*   Rule: "code" (listed bases only); "before" (e1f2c7f: listed, or any
\*     base while More); "none" (mutation: every stash stands alone).
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS N, Beyond, Before, ForkSkipsStash, More, Rule

VARIABLES
    i,        \* the next row to lay (1..N; N+1 when all are laid)
    lanes,    \* `lanes`: lane -> the id it waits for, 0 for none
    dashing,  \* `dashing`: the lanes on their way down from a stash
    kind,     \* row -> "c" (commit) or "s" (stash), chosen as it is laid
    par,      \* row -> its parents (ids), chosen as it is laid
    real,     \* row -> a stash's real base (`Stash.base`), 0 for none / a commit
    rLane, rDashed, rMerges, rForks   \* the laid rows' `Row` fields

vars == <<i, lanes, dashing, kind, par, real, rLane, rDashed, rMerges, rForks>>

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

\* A commit's parents: none, one or two, among the rows below and the ids
\* past the loaded rows.
Parents(r, k) ==
    {<<>>} \cup {<<p>> : p \in (r + 1)..(N + Beyond)}
           \cup {x \in {<<p, q>> : p \in (r + 1)..(N + Beyond), q \in (r + 1)..(N + Beyond)} : x[1] # x[2]}

\* weave_stashes: the parents a stash at row r whose real base is b (0: none)
\* is laid with.
StashParents(r, b) ==
    CASE Rule = "code"   -> IF b \in Rows THEN <<b>> ELSE <<>>
      [] Rule = "before" -> IF b \in Rows \/ (More /\ b # 0) THEN <<b>> ELSE <<>>
      [] Rule = "none"   -> <<>>

\* The real bases a row of kind k may have (a commit: none).
RealBases(r, k) == IF k = "s" THEN {0} \cup (r + 1)..(N + Beyond) ELSE {0}
Choices(r, k, b) ==
    IF k = "s" THEN {StashParents(r, b)} ELSE Parents(r, k)

Init ==
    /\ i = 1
    /\ lanes = <<>>
    /\ dashing = {}
    /\ kind = [r \in Rows |-> "c"]
    /\ par = [r \in Rows |-> <<>>]
    /\ real = [r \in Rows |-> 0]
    /\ rLane = [r \in Rows |-> 0]
    /\ rDashed = [r \in Rows |-> {}]
    /\ rMerges = [r \in Rows |-> {}]
    /\ rForks = [r \in Rows |-> {}]

\* One pass of layout_kinds' loop: the row `i`, of kind k with parents P.
Lay ==
    /\ i <= N
    /\ \E k \in {"c", "s"} :
       \E b \in RealBases(i, k) :
       \E P \in Choices(i, k, b) :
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
        /\ real' = [real EXCEPT ![i] = b]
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
    /\ real \in [Rows -> 0..(N + Beyond)]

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
\* Once every loaded row is laid, the lanes still open at the bottom edge
\* (they run on to a page not loaded) carry no stash's dashed line.
NoDashToBottom == i > N => dashing \cap Busy(lanes) = {}

\* A stash whose base is listed keeps its base as its parent, so its dashed
\* line is drawn (OwnLane, ReachesBase and AllTheWay then say it reads right).
ListedDrawn ==
    \A s \in Laid : kind[s] = "s" /\ real[s] \in Rows => par[s] = <<real[s]>>
====
