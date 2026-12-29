---- MODULE SidebarFolders ----
\* Which folders of the sidebar's ref trees are open (docs/design/
\* sidebar-tree-and-accent-selection.md, 2.3 and 2.4; 0.1.51, fixed 0.1.52).
\*
\* Code (0.1.52): `SidebarState.folders` (the user's choices, by path) and
\* `SidebarState.query_closed` (folders closed while a query is in), one
\* signal each per list (`RefTree::index`), per repository (src/store.rs).
\* `Store::set_folder` reads, untracked, whether the list is under a query
\* (`Store::queried`: `worktree_filter` for Worktrees, `store.filter` for
\* LOCAL, REMOTE and TAGS) and writes that list's `query_closed` if so,
\* else its `folders`. `Store::follow_query` is two effects, one per query:
\* the one on `filter` empties LOCAL's, REMOTE's and TAGS' `query_closed`,
\* the one on `worktree_filter` empties Worktrees' (`Clear(l)` with
\* SharedClear = FALSE). `tree_rows` (src/shell/sidebar.rs) shows a folder
\* open under a query unless it is in the list's `query_closed`, else as
\* its `folders` says, else its default.
\*
\* 0.1.51 (SharedClear = TRUE, SidebarFoldersAsWritten.cfg): one effect
\* tracked BOTH queries and, when either changed, emptied the whole of
\* `query_closed`.
\*
\* Promise (FoldersRight), once the turn's effects have run: a list under
\* a query shows every folder open except those the user closed during
\* this very query of that list (brief 2.4: "a press closes it for this
\* query only; any change to the query clears that set"); a list with no
\* query shows each folder as the user (or a reveal) last left it, else
\* its default; emptying a query brings that back.
\*
\* Lists: "B" stands for LOCAL, REMOTE and TAGS (one query, `filter`),
\* "W" for Worktrees (`worktree_filter`).
\*
\* Modes:
\* - SharedClear: FALSE is the code (0.1.52: a change of a query empties
\*   only its lists' `query_closed`); TRUE is 0.1.51 (a change of either
\*   query emptied all of it).
\* - NoClear: mutation, `follow_query` removed.
\* - SetIgnoresQuery: mutation, `set_folder` always writes `folders`.
\* - EffectsLate: FALSE is nsh (effects run in the same turn as the write,
\*   so no press falls between a query's change and the clear; see
\*   PromptInert); TRUE lets a press in between.
EXTENDS Integers, FiniteSets

CONSTANTS Folders, MaxSteps, SharedClear, NoClear, SetIgnoresQuery, EffectsLate

Lists == {"B", "W"}
Keys == Lists \X Folders
Queries == 0..2          \* 0: the field is empty
Choice == {"none", "open", "closed"}

VARIABLES
    q,        \* each list's query
    folders,  \* SidebarState.folders
    qclosed,  \* SidebarState.query_closed
    head,     \* the folder the checked-out branch lies in ("" none)
    owed,     \* follow_query's run is owed (only with EffectsLate)
    choice,   \* ghost: the user's last choice outside a query
    gclosed,  \* ghost: what the user closed during each list's current query
    steps

vars == <<q, folders, qclosed, head, owed, choice, gclosed, steps>>

Default(k) == k[2] = head

Shown(k) ==
    IF q[k[1]] # 0 THEN k \notin qclosed
    ELSE IF folders[k] # "none" THEN folders[k] = "open" ELSE Default(k)

Expected(k) ==
    IF q[k[1]] # 0 THEN k \notin gclosed
    ELSE IF choice[k] # "none" THEN choice[k] = "open" ELSE Default(k)

TypeOK ==
    /\ q \in [Lists -> Queries]
    /\ folders \in [Keys -> Choice]
    /\ qclosed \subseteq Keys
    /\ head \in Folders \cup {""}
    /\ owed \in BOOLEAN
    /\ choice \in [Keys -> Choice]
    /\ gclosed \subseteq Keys
    /\ steps \in 0..MaxSteps

Init ==
    /\ q = [l \in Lists |-> 0]
    /\ folders = [k \in Keys |-> "none"]
    /\ qclosed = {}
    /\ head \in Folders \cup {""}
    /\ owed = FALSE
    /\ choice = [k \in Keys |-> "none"]
    /\ gclosed = {}
    /\ steps = 0

\* Store::follow_query: the effect on l's query (0.1.52), or 0.1.51's one
\* effect on both (SharedClear).
Clear(l) ==
    IF NoClear THEN qclosed
    ELSE IF SharedClear THEN {}
    ELSE {k \in qclosed : k[1] # l}

\* A keystroke in the Filter branches / Filter worktrees field
\* (sidebar_field on store.filter / worktree_filter).
Type(l, v) ==
    /\ steps < MaxSteps
    /\ ~owed
    /\ v # q[l]
    /\ q' = [q EXCEPT ![l] = v]
    /\ gclosed' = {k \in gclosed : k[1] # l}
    /\ IF EffectsLate
          THEN /\ owed' = TRUE /\ UNCHANGED qclosed
          ELSE /\ qclosed' = Clear(l) /\ UNCHANGED owed
    /\ steps' = steps + 1
    /\ UNCHANGED <<folders, head, choice>>

\* follow_query running late (EffectsLate only). Which list changed is
\* lost: the effect clears as the mode says for both.
Effect ==
    /\ owed
    /\ owed' = FALSE
    /\ qclosed' = IF NoClear THEN qclosed ELSE IF SharedClear THEN {} ELSE qclosed
    /\ UNCHANGED <<q, folders, head, choice, gclosed, steps>>

\* Store::set_folder(tree, path, open).
SetFolder(k, open) ==
    LET queried == q[k[1]] # 0 IN
    /\ IF queried /\ ~SetIgnoresQuery
          THEN /\ qclosed' = IF open THEN qclosed \ {k} ELSE qclosed \cup {k}
               /\ UNCHANGED folders
          ELSE /\ folders' = [folders EXCEPT ![k] = IF open THEN "open" ELSE "closed"]
               /\ UNCHANGED qclosed
    /\ IF queried
          THEN /\ gclosed' = IF open THEN gclosed \ {k} ELSE gclosed \cup {k}
               /\ UNCHANGED choice
          ELSE /\ choice' = [choice EXCEPT ![k] = IF open THEN "open" ELSE "closed"]
               /\ UNCHANGED gclosed

\* A press on a folder row (folder_cell / the Worktrees folder row:
\* set_folder(!open)), or → / ← on it (tree_keys).
Press(k) ==
    /\ steps < MaxSteps
    /\ SetFolder(k, ~Shown(k))
    /\ steps' = steps + 1
    /\ UNCHANGED <<q, head, owed>>

\* local_rows' RowFocus::Local effect after a Rename: reveal() opens the
\* folders of the new name (recorded as a choice, brief 2.3).
Reveal(k) ==
    /\ steps < MaxSteps
    /\ ~owed
    /\ k[1] = "B"
    /\ SetFolder(k, TRUE)
    /\ steps' = steps + 1
    /\ UNCHANGED <<q, head, owed>>

\* A checkout moves the default (the pinned branch's folders).
Checkout(f) ==
    /\ steps < MaxSteps
    /\ f # head
    /\ head' = f
    /\ steps' = steps + 1
    /\ UNCHANGED <<q, folders, qclosed, owed, choice, gclosed>>

Next ==
    \/ \E l \in Lists, v \in Queries : Type(l, v)
    \/ Effect
    \/ \E k \in Keys : Press(k) \/ Reveal(k)
    \/ \E f \in Folders \cup {""} : Checkout(f)

Spec == Init /\ [][Next]_vars

FoldersRight == ~owed => \A k \in Keys : Shown(k) = Expected(k)
====
