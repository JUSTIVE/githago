---- MODULE SearchSeekOrder ----
\* The newest ask wins between a search step to a far match and a key step
\* (or a parent/ref press) waiting for a page.
\* src/store/search.rs `go_to`, `read_for`, `match_landed`, `land_seek`,
\* `drop_target`, `let_go_if_idle`; src/store.rs `select`, `wait_for_page`,
\* `select_and_reveal` (pending_reveal), `follow_pages`, `load_more`,
\* `load_upto`, `refresh_focusing_held`'s apply batch (match_landed inside,
\* follow_pages as an effect after the batch).
\*
\* Promise (NewestWins): a selection the user asked for is never replaced by
\* one they asked for before it. NoYank (step over a later key) and
\* NoLost (key over a later step) are its two halves.
\* StepClears: go_to lets a key step / reveal waiting for a page go
\* (the suggested fix; the code as written is FALSE).
EXTENDS Naturals

CONSTANTS MaxLoads, MaxSteps, StepClears

NoT == "none"

VARIABLES
    loads,      \* history reads in flight: set of [n, far]
    started, applied,
    listedFar,  \* the far match's row is listed
    nearGrown,  \* a page past the key step's row has been listed
    target,     \* Run.target: "none" / "index" / "loading"
    nstep,
    deferred,   \* marks.pending / pending_reveal: the user's key step waits for a page
    order,      \* which waiting ask is newer: "step" or "key" (both waiting)
    yank, lost

vars == <<loads, started, applied, listedFar, nearGrown, target, nstep, deferred, order, yank, lost>>

Init == loads = {} /\ started = 0 /\ applied = 0 /\ listedFar = FALSE /\ nearGrown = FALSE
        /\ target = NoT /\ nstep = 0 /\ deferred = FALSE /\ order = "none"
        /\ yank = FALSE /\ lost = FALSE

TypeOK == /\ loads \subseteq [n : 1..MaxLoads, far : BOOLEAN]
          /\ started \in 0..MaxLoads /\ applied \in 0..MaxLoads
          /\ target \in {"none", "index", "loading"} /\ nstep \in 0..MaxSteps
          /\ deferred \in BOOLEAN /\ order \in {"none", "step", "key"}
          /\ yank \in BOOLEAN /\ lost \in BOOLEAN

\* step_selection -> wait_for_page (or select_and_reveal, commit not listed):
\* the key step kept, drop_target, load_more (a page read unless one with
\* the raised limit is already asked for).
KeyWait ==
    /\ ~nearGrown /\ ~deferred
    /\ deferred' = TRUE
    /\ target' = NoT                  \* drop_target
    /\ order' = "none"
    /\ IF started < MaxLoads
          THEN /\ started' = started + 1
               /\ loads' = loads \cup {[n |-> started + 1, far |-> FALSE]}
          ELSE UNCHANGED <<started, loads>>
    /\ UNCHANGED <<applied, listedFar, nearGrown, nstep, yank, lost>>

\* step_match -> go_to, far row not listed: the newest step, read_for's
\* index lookup. As written it leaves marks.pending alone.
Step ==
    /\ ~listedFar /\ nstep < MaxSteps
    /\ nstep' = nstep + 1
    /\ target' = "index"
    /\ IF StepClears
          THEN deferred' = FALSE /\ order' = "none"
          ELSE deferred' = deferred /\ order' = IF deferred THEN "step" ELSE "none"
    /\ UNCHANGED <<loads, started, applied, listedFar, nearGrown, yank, lost>>

\* read_for after shas.ensure: load_upto starts the far read.
IndexDone ==
    /\ target = "index" /\ started < MaxLoads
    /\ started' = started + 1
    /\ loads' = loads \cup {[n |-> started + 1, far |-> TRUE]}
    /\ target' = "loading"
    /\ UNCHANGED <<applied, listedFar, nearGrown, nstep, deferred, order, yank, lost>>

\* refresh_focusing_held: finish; an applied good read lists its rows; in
\* the batch match_landed (land_seek -> select clears marks.pending) and
\* let_go_if_idle; after the batch follow_pages applies a waiting key step
\* (select -> drop_target).
LoadEnd(l) ==
    /\ l \in loads
    /\ \E ok \in BOOLEAN :
       LET apply == l.n > applied /\ ok
           rest == loads \ {l}
           lf == listedFar \/ (apply /\ l.far)
           ng == nearGrown \/ apply
           \* match_landed
           landed == apply /\ target # NoT /\ lf
           t1 == IF landed THEN NoT
                 ELSE IF target = "loading" /\ rest = {} THEN NoT ELSE target
           d1 == IF landed THEN FALSE ELSE deferred
           \* follow_pages
           keyLands == d1 /\ apply
        IN /\ loads' = rest
           /\ applied' = IF l.n > applied THEN l.n ELSE applied
           /\ listedFar' = lf /\ nearGrown' = ng
           /\ yank' = (yank \/ (landed /\ deferred /\ order = "key"))
           /\ lost' = (lost \/ (keyLands /\ t1 # NoT /\ order = "step"))
           /\ target' = IF keyLands THEN NoT ELSE t1
           /\ deferred' = IF keyLands THEN FALSE ELSE d1
           /\ order' = IF deferred' THEN order ELSE "none"
    /\ UNCHANGED <<started, nstep>>

Next == KeyWait \/ Step \/ IndexDone \/ \E l \in loads : LoadEnd(l)

Spec == Init /\ [][Next]_vars

NoLost == ~lost
NoYank == ~yank
====
