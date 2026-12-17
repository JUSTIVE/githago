---- MODULE SharedFlightTwins ----
\* Twins as destinations (review of 0.1.24's shared element flights,
\* src/shell/flight.rs `twin`, src/ui/controls.rs `flight_twin`).
\*
\* nsh (nsh-core 0.9.0 core/shared.rs) pairs, in one commit, every view
\* *keyed in that commit* (made with a key, or whose key changes:
\* `set_shared_element` pushes it on `entering`) with a keyed view taken out
\* in that commit. A twin is keyed from the commit it is made in, so a twin
\* is a destination as well as a source: when one twin keyed `open/{path}`
\* is released as another keyed the same is made, the new twin "flies"
\* (invisibly, opacity 0) and nsh lifts it and the views it is in above
\* their siblings (`lift_shared`, zIndex i32::MAX-1, a native restack) for
\* the default 300 ms (the twin has no `shared_transition`).
\*
\* Where twins live, and their keys (one repository; `side_of`):
\*   the commit pane's body  (details.rs `commit_file`): open/{path}
\*   the stash pane           (stash.rs `stash_file`):    open/{path}
\*   Insights' Files rows     (insights.rs `changed_row`): open/{path}
\*   the changes              (changes.rs): open/{path}@unstaged etc.
\* A commit's body is "made again for each commit" (details.rs
\* `commit_pane`'s `dynamic`): selecting another commit releases the old
\* body's rows and makes the new one's in one commit. Its rows are there at
\* once when the commit's detail is already read (`cached`), else when it
\* loads.
\* Twins of the side pane are mounted only while no diff, file view or
\* Insights is open (`twin`'s `idle`); Insights' only while no diff or file
\* view is open.
\* Since review round 2 a row holds its twin only while the pointer or the
\* keyboard's focus is on it (`flight::arming`, `file_row_at`, `path_row`);
\* the model lets every row of the pane hold one, a superset of that.
\*
\* The promise: a flight only ever moves a header's view (the diff's or
\* file view's name or leading group) from a row: never into a row
\* (`NoFlightIntoTwin`). A twin that flies is invisible, but it lifts the
\* side pane / Insights page above the views beside it and costs a native
\* re-insert on the main thread, on plain history browsing.
\*
\* `KeyLate` is a suggested fix: a twin carries no key in the commit it is
\* made in (nor in one where its key changes) and is keyed from the next
\* frame, as `life` does for the header's views in reverse. It is then a
\* source only.
EXTENDS Integers, FiniteSets

CONSTANTS Paths, Files1, Files2, StashFiles, KeyLate

\* Two commits: c1 lists Files1, c2 lists Files2 (subsets of Paths).
Commits == {"c1", "c2"}
Files == [c \in Commits |-> IF c = "c1" THEN Files1 ELSE Files2]

VARIABLES
    side,      \* what the side pane shows: a commit, or "stash"
    cached,    \* the commits whose detail has been read
    loaded,    \* the side pane's rows are there
    insights,  \* Insights is open
    diff,      \* a diff is open over the history
    st,        \* twins mounted: [where, path, keyed]
    flights    \* moves running: [into, key]

vars == <<side, cached, loaded, insights, diff, st, flights>>

InsightsFiles == (UNION {Files[c] : c \in Commits}) \cup StashFiles

SideFiles(s) == IF s = "stash" THEN StashFiles ELSE Files[s]

\* The twins of the side pane and of Insights for a given state.
SideTwins(s, ld, ins, df) ==
    IF ld /\ ~ins /\ ~df
    THEN {[where |-> <<"side", s>>, path |-> p, keyed |-> ~KeyLate] : p \in SideFiles(s)}
    ELSE {}
InsTwins(ins, df) ==
    IF ins /\ ~df
    THEN {[where |-> <<"insights">>, path |-> p, keyed |-> ~KeyLate] : p \in InsightsFiles}
    ELSE {}

\* One commit: `old` released, `new` made. nsh pairs each keyed new view
\* with a keyed released one of the same key; `samePlace` says whether the
\* two frames happen to be equal (no move then).
Pair(old, new, samePlace) ==
    {[into |-> "twin", key |-> n.path] :
        n \in {m \in new : m.keyed /\ \E o \in old : o.keyed /\ o.path = m.path
                                        /\ ~(o.where = m.where /\ samePlace)}}

Swap(newSide, ld, ins, df) ==
    LET old == st
        kept == st \cap (SideTwins(newSide, ld, ins, df) \cup InsTwins(ins, df))
        made == (SideTwins(newSide, ld, ins, df) \cup InsTwins(ins, df)) \ kept
    IN /\ st' = kept \cup made
       /\ \E same \in BOOLEAN : flights' = flights \cup Pair(old \ kept, made, same)

Init ==
    /\ side \in Commits
    /\ cached = {}
    /\ loaded = FALSE
    /\ insights = FALSE
    /\ diff = FALSE
    /\ st = {}
    /\ flights = {}

\* A history row selected (click, up/down): the commit pane's body is made
\* again (details.rs commit_pane's dynamic), with its rows at once when the
\* detail was read before.
Select(c) ==
    /\ ~insights /\ ~diff /\ c /= side
    /\ side' = c
    /\ loaded' = (c \in cached)
    /\ Swap(c, c \in cached, insights, diff)
    /\ UNCHANGED <<cached, insights, diff>>

\* A stash selected: the side pane shows the stash pane.
SelectStash ==
    /\ ~insights /\ ~diff /\ side /= "stash"
    /\ side' = "stash" /\ loaded' = TRUE
    /\ Swap("stash", TRUE, insights, diff)
    /\ UNCHANGED <<cached, insights, diff>>

\* The selected commit's detail arrives (store read off the thread).
Load ==
    /\ ~loaded /\ side /= "stash"
    /\ loaded' = TRUE /\ cached' = cached \cup {side}
    /\ Swap(side, TRUE, insights, diff)
    /\ UNCHANGED <<side, insights, diff>>

\* Insights opened / closed (store/insights.rs open_insights,
\* close_insights: one batch). Its rows are taken as read (the session's
\* cache).
OpenInsights ==
    /\ ~insights /\ ~diff
    /\ insights' = TRUE
    /\ Swap(side, loaded, TRUE, diff)
    /\ UNCHANGED <<side, cached, loaded, diff>>

CloseInsights ==
    /\ insights
    /\ insights' = FALSE
    /\ Swap(side, loaded, FALSE, diff)
    /\ UNCHANGED <<side, cached, loaded, diff>>

\* A row's diff opened, and closed (Back): every twin goes, and comes back.
\* The header's name is a flight from a twin (not into one) and is
\* unkeyed after its first frame (`SharedFlight.tla` covers it).
OpenDiff ==
    /\ ~diff /\ ~insights /\ loaded
    /\ diff' = TRUE
    /\ st' = {}
    /\ UNCHANGED <<side, cached, loaded, insights, flights>>

CloseDiff ==
    /\ diff
    /\ diff' = FALSE
    /\ Swap(side, loaded, insights, FALSE)
    /\ UNCHANGED <<side, cached, loaded, insights>>

\* The next frame: twins made in the last commit are keyed (KeyLate).
Frame ==
    /\ \E t \in st : ~t.keyed
    /\ st' = {[t EXCEPT !.keyed = TRUE] : t \in st}
    /\ UNCHANGED <<side, cached, loaded, insights, diff, flights>>

Settle ==
    /\ flights /= {}
    /\ flights' = {}
    /\ UNCHANGED <<side, cached, loaded, insights, diff, st>>

\* Input comes after the frame that made a view (as SharedFlight's
\* FrameFirst).
Quiet == \A t \in st : t.keyed

Next ==
    \/ Quiet /\ (\/ \E c \in Commits : Select(c)
                 \/ SelectStash \/ Load \/ OpenInsights \/ CloseInsights
                 \/ OpenDiff \/ CloseDiff)
    \/ Frame
    \/ Settle

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ side \in Commits \cup {"stash"}
    /\ cached \subseteq Commits
    /\ loaded \in BOOLEAN /\ insights \in BOOLEAN /\ diff \in BOOLEAN
    /\ \A f \in flights : f.into \in {"twin", "name", "lead"} /\ f.key \in Paths

\* The promise: rows are sources only, never moved into.
NoFlightIntoTwin == \A f \in flights : f.into /= "twin"
====
