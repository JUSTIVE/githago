--------------------------- MODULE GraphInkBranch ---------------------------
(* Graph colors, Branch mode (docs/design/graph-colors.md, section 2.3):
   the strand each lane carries down the history in `graph::inks`
   (src/graph.rs), one row at a time, newest first.

   Promise: "every commit of the trunk (develop) is lane-0 blue, and no
   other branch is" - whatever lane the trunk runs in and whatever is
   newer than its tip.

   The real line a lane carries is the ghost `line`: which branch's
   first-parent chain the lane is walking. A strand is what the code
   colours it by: a name (its hue; the trunk's is lane-0) and a rank
   (0 the trunk, 1 a branch ref, 2 a merge subject's name, 3 unnamed).

   JoinBest: at a commit several lanes wait for, which strand goes on.
     FALSE  the code as written: the strand of the lane `layout` gave the
            commit (the lowest waiting lane), the others end.
     TRUE   a suggested fix: the best-ranking strand among the waiting lanes.
   TrunkByName: the trunk's name ranks 0 wherever it comes from.
     FALSE  the code: a strand named by a merge subject ranks 2, even when
            the subject names the trunk ("Merge branch 'develop' into x").
     TRUE   a suggested fix: the trunk's name is rank 0 from a subject too.
   RenameByRank: a ref at a commit renames the lane's strand only when it
     ranks higher (the code); FALSE is the mutation "always rename". *)
EXTENDS Naturals, FiniteSets

CONSTANTS Lanes, Trunk, Features, JoinBest, TrunkByName, RenameByRank

Names == {Trunk} \cup Features
Anon == "anon"
None == "none"
Strand(r, n) == [rank |-> r, name |-> n]
NoStrand == Strand(9, None)
RefRank(n) == IF n = Trunk THEN 0 ELSE 1

VARIABLES strand,    \* lane -> the strand `inks` carries in it (Lanes::strands)
          line,      \* ghost: lane -> whose first-parent chain it really is
          trunkSeen  \* ghost: the trunk's tip has been listed

vars == <<strand, line, trunkSeen>>

Live(l) == strand[l].rank # 9
Free == {l \in Lanes : ~Live(l)}
Lowest(S) == CHOOSE l \in S : \A k \in S : l <= k

TypeOK ==
  /\ strand \in [Lanes -> [rank : {0, 1, 2, 3, 9}, name : Names \cup {Anon, None}]]
  /\ line \in [Lanes -> Names \cup {Anon, None}]
  /\ trunkSeen \in BOOLEAN
  /\ \A l \in Lanes : Live(l) <=> line[l] # None

Init ==
  /\ strand = [l \in Lanes |-> NoStrand]
  /\ line = [l \in Lanes |-> None]
  /\ trunkSeen = FALSE

(* A tip: a commit no lane waits for, named by its best ref. `layout`
   gives it the lowest free lane (free_slot); `inks`: `state.live(lane)`
   is false, so `best(m.refs)`. The trunk's tip is listed once. *)
Tip(n) ==
  /\ Free # {}
  /\ n = Trunk => ~trunkSeen
  /\ LET l == Lowest(Free) IN
       /\ strand' = [strand EXCEPT ![l] = Strand(RefRank(n), n)]
       /\ line' = [line EXCEPT ![l] = n]
  /\ trunkSeen' = (trunkSeen \/ n = Trunk)

(* A tip with no branch ref: `Strand { rank: 3, ink: hues.other(m.id) }`. *)
TipUnnamed ==
  /\ Free # {}
  /\ LET l == Lowest(Free) IN
       /\ strand' = [strand EXCEPT ![l] = Strand(3, Anon)]
       /\ line' = [line EXCEPT ![l] = Anon]
  /\ UNCHANGED trunkSeen

(* A commit in lane l that carries the ref n (a branch sitting on top of
   another, or the trunk's tip on a feature's lane, or a stale backup/...
   branch into the trunk). `inks`: `best(m.refs).filter(|b| b.0 < strand.rank)`.
   From the trunk's tip down, the lane is the trunk's line. *)
Ref(l, n) ==
  /\ Live(l)
  /\ n = Trunk => ~trunkSeen
  /\ line[l] # Trunk \/ n # Trunk
  /\ IF ~RenameByRank \/ RefRank(n) < strand[l].rank
       THEN strand' = [strand EXCEPT ![l] = Strand(RefRank(n), n)]
       ELSE UNCHANGED strand
  /\ line' = IF n = Trunk THEN [line EXCEPT ![l] = Trunk] ELSE line
  /\ trunkSeen' = (trunkSeen \/ n = Trunk)

(* A commit several lanes S wait for (a branch point). `layout_kinds`
   gives it the lowest waiting lane and ends the others (merges_in);
   `inks` keeps `state.strands[lane]` and sets the merges_in lanes to
   NO_STRAND. Its real line is the trunk's if any waiting lane is the
   trunk's (the trunk's first parent chain reaches it); else the lane's. *)
Join(S) ==
  /\ Cardinality(S) >= 2
  /\ \A l \in S : Live(l)
  /\ LET l == Lowest(S)
         best == CHOOSE k \in S : \A j \in S : strand[k].rank < strand[j].rank \/ (strand[k].rank = strand[j].rank /\ k <= j)
         kept == IF JoinBest THEN strand[best] ELSE strand[l]
         real == IF \E k \in S : line[k] = Trunk THEN Trunk ELSE line[l]
     IN /\ strand' = [k \in Lanes |-> IF k = l THEN kept ELSE IF k \in S THEN NoStrand ELSE strand[k]]
        /\ line' = [k \in Lanes |-> IF k = l THEN real ELSE IF k \in S THEN None ELSE line[k]]
  /\ UNCHANGED trunkSeen

(* A merge in lane l forks its second parent into the lowest free lane:
   named by the parent's own ref (`by_id` + `best`: rank 0/1), else the
   merge subject (`merge_branch`: rank 2), else unnamed (3). A parent
   named the trunk is a trunk commit (develop merged into a feature):
   possibly before the trunk's tip is listed, and while the trunk's own
   lane runs elsewhere (both lanes meet at a later Join). A parent with
   the trunk's ref is its tip. *)
SubjectRank(n) == IF TrunkByName /\ n = Trunk THEN 0 ELSE 2

Fork(l, n, fromRef) ==
  /\ Live(l)
  /\ Free # {}
  /\ fromRef /\ n = Trunk => ~trunkSeen
  /\ LET j == Lowest(Free)
         r == IF fromRef THEN RefRank(n) ELSE SubjectRank(n)
     IN /\ strand' = [strand EXCEPT ![j] = Strand(r, n)]
        /\ line' = [line EXCEPT ![j] = IF n = Trunk THEN Trunk ELSE n]
  /\ trunkSeen' = (trunkSeen \/ (fromRef /\ n = Trunk))

ForkUnnamed(l) ==
  /\ Live(l)
  /\ Free # {}
  /\ LET j == Lowest(Free) IN
       /\ strand' = [strand EXCEPT ![j] = Strand(3, Anon)]
       /\ line' = [line EXCEPT ![j] = Anon]
  /\ UNCHANGED trunkSeen

(* A root: the lane ends (`row.bottom` has no bit for it). *)
End(l) ==
  /\ Live(l)
  /\ strand' = [strand EXCEPT ![l] = NoStrand]
  /\ line' = [line EXCEPT ![l] = None]
  /\ UNCHANGED trunkSeen

Next ==
  \/ \E n \in Names : Tip(n)
  \/ TipUnnamed
  \/ \E l \in Lanes, n \in Names : Ref(l, n)
  \/ \E S \in SUBSET Lanes : Join(S)
  \/ \E l \in Lanes, n \in Names, fromRef \in BOOLEAN : Fork(l, n, fromRef)
  \/ \E l \in Lanes : ForkUnnamed(l)
  \/ \E l \in Lanes : End(l)

Spec == Init /\ [][Next]_vars

(* The trunk's commits are lane-0: a lane walking the trunk is coloured
   by the trunk's name. *)
TrunkIsLaneZero == \A l \in Lanes : line[l] = Trunk => strand[l].name = Trunk

(* No other branch is lane-0. *)
OnlyTrunkIsLaneZero == \A l \in Lanes : strand[l].name = Trunk => line[l] = Trunk
=============================================================================
