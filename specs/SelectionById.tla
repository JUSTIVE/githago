---- MODULE SelectionById ----
\* The history's selection across refreshes and tab switches
\* (src/store.rs `selected`, `selected_row`, `selected_commit`,
\* Store::refresh, select / select_row / select_and_reveal /
\* step_selection; src/shell/history.rs rows, src/shell/details.rs,
\* src/shell/mod.rs `window`, src/workspace.rs).
\*
\* Each tab's Store keeps `selected`, a commit id (`None`: the work in
\* progress), and the snapshot's history rows. A press on a row, a ref in
\* the sidebar or a parent in the details selects that row's commit
\* (Select); ↑ ↓ select the row next to the selected one (Step, through
\* `selected_row`). The details show `selected_commit`: the history's
\* commit with the selected id. Commits, fetches, pulls and rewrites (in
\* githago or outside it) change the history on disk (NewCommit, Replace);
\* Store::refresh applies a read of it (Apply: StoreRefresh covers the
\* order loads apply in) and, in the same batch, clears `selected` if the
\* history no longer has that id. A tab switch (Switch) makes the window's
\* views again from the shown tab's store and refreshes it; the other
\* tab's store, and its loads, live on (they run under the root owner).
\*
\* The promises:
\* - SameCommit: the details show the commit the user picked, while the
\*   shown history has it, and nothing else ever.
\* - NoBlankDetails: while a commit is selected, the details have one to
\*   show (the pane is open iff `selected` is Some).
\*
\* ByIndex = TRUE (SelectionByIdIndex.cfg: must fail SameCommit) is the
\* code before: `selected` a row index. Clear = FALSE
\* (SelectionByIdNoClear.cfg: must fail NoBlankDetails) is a refresh that
\* does not let go of a commit that went.
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Tabs, MaxIds, MaxLen, ByIndex, Clear

None == -1

VARIABLES
    disk,     \* per tab: the history on disk, newest first (ids)
    shown,    \* per tab: Store.snapshot's history
    sel,      \* per tab: Store.selected (an id; a row index when ByIndex)
    picked,   \* ghost, per tab: the commit the user last picked (None once let go)
    active,   \* the tab shown
    nextId

vars == <<disk, shown, sel, picked, active, nextId>>

Range(s) == {s[i] : i \in 1..Len(s)}

Init ==
    /\ disk = [t \in Tabs |-> <<0>>] /\ shown = [t \in Tabs |-> <<0>>]
    /\ sel = [t \in Tabs |-> None] /\ picked = [t \in Tabs |-> None]
    /\ active \in Tabs /\ nextId = 1

\* What `selected_commit` (the details) shows for tab t.
Shows(t) ==
    IF sel[t] = None THEN None
    ELSE IF ByIndex THEN (IF sel[t] \in 1..Len(shown[t]) THEN shown[t][sel[t]] ELSE None)
    ELSE (IF sel[t] \in Range(shown[t]) THEN sel[t] ELSE None)

\* The selected row (`selected_row`).
Row(t) ==
    IF sel[t] = None THEN None
    ELSE IF ByIndex THEN sel[t]
    ELSE CHOOSE i \in 1..Len(shown[t]) \cup {None} : (i /= None /\ shown[t][i] = sel[t]) \/ (i = None /\ sel[t] \notin Range(shown[t]))

\* Store::select_row / select_and_reveal on the shown tab: the row's commit.
Select(i) ==
    /\ i \in 1..Len(shown[active])
    /\ sel' = [sel EXCEPT ![active] = IF ByIndex THEN i ELSE shown[active][i]]
    /\ picked' = [picked EXCEPT ![active] = shown[active][i]]
    /\ UNCHANGED <<disk, shown, active, nextId>>

\* Escape, Back: the work in progress.
Deselect ==
    /\ sel' = [sel EXCEPT ![active] = None] /\ picked' = [picked EXCEPT ![active] = None]
    /\ UNCHANGED <<disk, shown, active, nextId>>

\* Store::step_selection(1): the row after the selected one.
StepDown ==
    /\ Row(active) /= None /\ Row(active) < Len(shown[active])
    /\ Select(Row(active) + 1)

\* A commit, fetch or pull: a new commit on top.
NewCommit(t) ==
    /\ nextId < MaxIds /\ Len(disk[t]) < MaxLen
    /\ disk' = [disk EXCEPT ![t] = <<nextId>> \o disk[t]] /\ nextId' = nextId + 1
    /\ UNCHANGED <<shown, sel, picked, active>>

\* A rewrite (reword, drop, reset): the commit at row i and those above it
\* are replaced by one new commit.
Replace(t, i) ==
    /\ nextId < MaxIds /\ i \in 1..Len(disk[t])
    /\ disk' = [disk EXCEPT ![t] = <<nextId>> \o SubSeq(disk[t], i + 1, Len(disk[t]))] /\ nextId' = nextId + 1
    /\ UNCHANGED <<shown, sel, picked, active>>

\* Store::refresh's apply: the snapshot, and (Clear) a gone selection let go.
Apply(t) ==
    /\ shown[t] /= disk[t]
    /\ shown' = [shown EXCEPT ![t] = disk[t]]
    /\ IF Clear /\ ~ByIndex /\ sel[t] /= None /\ sel[t] \notin Range(disk[t])
         THEN sel' = [sel EXCEPT ![t] = None] /\ picked' = [picked EXCEPT ![t] = None]
         ELSE IF ByIndex /\ sel[t] /= None /\ sel[t] > Len(disk[t])
                THEN sel' = [sel EXCEPT ![t] = None] /\ picked' = [picked EXCEPT ![t] = None]
                ELSE UNCHANGED <<sel, picked>>
    /\ UNCHANGED <<disk, active, nextId>>

\* The other tab shown: the window's views are made again from its store
\* (which kept `selected`); Workspace::show refreshes it (Apply follows).
Switch(t) ==
    /\ t /= active /\ active' = t
    /\ UNCHANGED <<disk, shown, sel, picked, nextId>>

Next ==
    \/ \E i \in 1..MaxLen : Select(i)
    \/ Deselect \/ StepDown
    \/ \E t \in Tabs : NewCommit(t) \/ Apply(t) \/ Switch(t) \/ \E i \in 1..MaxLen : Replace(t, i)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ active \in Tabs /\ nextId \in 1..MaxIds
    /\ \A t \in Tabs : Len(disk[t]) <= MaxLen /\ Len(shown[t]) <= MaxLen

\* The details show the picked commit while the history has it, else nothing.
SameCommit ==
    \A t \in Tabs :
        /\ Shows(t) \in {picked[t], None}
        /\ (picked[t] /= None /\ picked[t] \in Range(shown[t])) => Shows(t) = picked[t]

\* A selection always has a commit to show.
NoBlankDetails == \A t \in Tabs : sel[t] /= None => Shows(t) /= None
====
