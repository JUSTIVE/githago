---- MODULE SidebarTreeDeleteFocus ----
\* Where the keyboard goes after a branch's (or tag's) Delete once LOCAL
\* (TAGS) is a tree (docs/design/sidebar-tree-and-accent-selection.md,
\* 5 "ref deleted or renamed": "after a delete to the next shown row,
\* else the last, else the header, as today"; 0.1.51).
\*
\* Code (Mode "tree", 0.1.51): `Store::branch_op` (src/store.rs) keeps the
\* rows LOCAL showed (`listing.keys`) and the name, as
\* `RowFocus::LocalAfter`; `local_rows`' effect (src/shell/sidebar.rs),
\* after the answer, focuses `ref_tree::key_after`: the first key after the
\* name in the kept rows that is still shown, else the last key, else the
\* header. `RowFocus::TagAfter` does the same for TAGS. Mode "git" is the
\* earlier code (a place in git's order, `LocalAt`), kept as the model of
\* what failed.
\* `ref_tree::ref_rows` orders a level's folders first, then its loose
\* refs; a folder of one ref shows that ref loose (rule 1).
\*
\* Promise (NextRow): the keyboard lands on the row the user saw right
\* after the deleted one, if that row is still on the list; else on the
\* last row; else the header. Never on a row that is not shown.
\*
\* Refs, in git's order: a, b/x, b/y, b/z, z. Folder b ("b/") groups the
\* b/ refs while it holds two or more. The filter is left out (the code's
\* `shown.contains` handles it as before, see StashDropFocus).
\*
\* Mode: "git" is the code; "tree" is a fix (the next row of the tree as
\* it was at the delete, still listed, else the last).
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Mode, MaxDrops

Git == <<"a", "bx", "by", "bz", "z">>
InB == {"bx", "by", "bz"}
Folder == "b/"
Header == "header"

VARIABLES
    list,      \* the branches on disk
    open,      \* whether folder b is open (the user's choice)
    inflight,  \* the branch being deleted ("" none)
    at,        \* its place in git's order when deleted (0-based)
    before,    \* the rows when deleted
    drops,
    bad

vars == <<list, open, inflight, at, before, drops, bad>>

Elems(s) == {s[i] : i \in 1..Len(s)}
IndexOf(s, x) == CHOOSE i \in 1..Len(s) : s[i] = x
InGit(set) == SelectSeq(Git, LAMBDA x : x \in set)

\* ref_tree::ref_rows on `set`, b open or not.
Rows(set, o) ==
    LET members == set \cap InB
        grouped == Cardinality(members) >= 2
        folder == IF grouped THEN <<Folder>> \o (IF o THEN InGit(members) ELSE <<>>) ELSE <<>>
        loose == SelectSeq(Git, LAMBDA x : x \in set /\ (x \notin InB \/ ~grouped))
    IN folder \o loose

Last(s) == IF s = <<>> THEN Header ELSE s[Len(s)]

TypeOK ==
    /\ list \subseteq Elems(Git)
    /\ open \in BOOLEAN
    /\ inflight \in Elems(Git) \cup {""}
    /\ at \in Nat
    /\ drops \in 0..MaxDrops
    /\ bad \in BOOLEAN

Init ==
    /\ list = Elems(Git)
    /\ open \in BOOLEAN
    /\ inflight = ""
    /\ at = 0
    /\ before = <<>>
    /\ drops = 0
    /\ bad = FALSE

\* A press on b's folder row (folder_cell -> Store::set_folder).
Toggle ==
    /\ inflight = ""
    /\ open' = ~open
    /\ UNCHANGED <<list, inflight, at, before, drops, bad>>

\* ⌘⌫ / the menu's Delete on a shown branch row: branch_op reads `at`.
Delete(n) ==
    /\ inflight = ""
    /\ drops < MaxDrops
    /\ n \in Elems(Rows(list, open))
    /\ n # Folder
    /\ inflight' = n
    /\ at' = IndexOf(InGit(list), n) - 1
    /\ before' = Rows(list, open)
    /\ drops' = drops + 1
    /\ UNCHANGED <<list, open, bad>>

\* The delete's read lands; local_rows' effect focuses a row after the
\* answer.
Land ==
    /\ inflight # ""
    /\ LET after == list \ {inflight}
           keys == Rows(after, open)
           later == SelectSeq(before, LAMBDA x : IndexOf(before, x) > IndexOf(before, inflight) /\ x \in Elems(keys))
           expected == IF later # <<>> THEN later[1] ELSE Last(keys)
           local == InGit(after)
           tail == SelectSeq(local, LAMBDA x : IndexOf(local, x) > at /\ x \in Elems(keys))
           code == CASE Mode = "git" -> (IF tail # <<>> THEN tail[1] ELSE Last(keys))
                     [] Mode = "tree" -> expected
       IN /\ list' = after
          /\ bad' = (bad \/ code # expected \/ (code # Header /\ code \notin Elems(keys)))
    /\ inflight' = ""
    /\ UNCHANGED <<open, at, before, drops>>

Next == Toggle \/ (\E n \in Elems(Git) : Delete(n)) \/ Land

Spec == Init /\ [][Next]_vars

NextRow == ~bad
====
