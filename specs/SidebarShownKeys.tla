---- MODULE SidebarShownKeys ----
\* The slot Delete reads its "rows as shown" from (0.1.51 fix round 2 of
\* SidebarTreeDeleteFocus): `Focusing.shown_local` (src/store.rs), filled
\* by `Store::note_shown_keys(tags, keys)`.
\*
\* Code: `local_rows` (src/shell/sidebar.rs) runs
\*   effect(|| store.note_shown_keys(false, listing.keys.get()))
\* and `ref_rows` runs
\*   effect(|| store.note_shown_keys(tags, listing.keys.get()))
\* for REMOTE with `tags = false` (sidebar(): `(true, false)`) and for
\* TAGS with `tags = true`. So LOCAL and REMOTE write the same slot; each
\* effect reruns whenever its own `listing.keys` memo changes, in no order
\* the code fixes. `Store::branch_op` (Delete) copies the slot into
\* `RowFocus::LocalAfter { keys, name }`; `local_rows`' effect, after the
\* answer, focuses `ref_tree::key_after(keys, name, listing.keys)`.
\*
\* Promise (NextRow): after a Delete of a LOCAL row the keyboard lands on
\* the row the user saw right after it if still listed, else the last
\* row, else the header.
\*
\* Mode "code": REMOTE's effect writes `shown_local`. Mode "fix": it does
\* not (its own slot, or none).
\*
\* LOCAL: m1 m2 m3 (flat; SidebarTreeDeleteFocus covers the tree order).
\* REMOTE: origin/ origin/r1 origin/r2 once its section has been opened
\* (`ever_open(remote_open)`, closed at start: no keys until then).
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Mode, MaxDrops

Local == <<"m1", "m2", "m3">>
RemoteRows == <<"origin/", "origin/r1", "origin/r2">>
Header == "header"

VARIABLES
    list,         \* local branches on disk
    remoteMade,   \* REMOTE's section has been opened (its keys exist)
    filtered,     \* a query that passes every row is typed (keys rebuilt)
    localDirty,   \* LOCAL's keys memo changed; its note effect is due
    remoteDirty,  \* REMOTE's keys memo changed; its note effect is due
    slot,         \* Focusing.shown_local
    inflight,     \* branch being deleted ("" none)
    before,       \* RowFocus::LocalAfter.keys
    drops,
    bad

vars == <<list, remoteMade, filtered, localDirty, remoteDirty, slot, inflight, before, drops, bad>>

Elems(s) == {s[i] : i \in 1..Len(s)}
LocalRows(set) == SelectSeq(Local, LAMBDA x : x \in set)
RemoteKeys == IF remoteMade THEN RemoteRows ELSE <<>>
Last(s) == IF s = <<>> THEN Header ELSE s[Len(s)]
Pos(s, x) == IF x \in Elems(s) THEN CHOOSE i \in 1..Len(s) : s[i] = x ELSE 0

\* ref_tree::key_after(before, name, now)
KeyAfter(b, n, now) ==
    LET from == Pos(b, n)
        later == SelectSeq(b, LAMBDA x : Pos(b, x) > from /\ x # n /\ x \in Elems(now))
    IN IF later # <<>> THEN later[1] ELSE Last(now)

TypeOK ==
    /\ list \subseteq Elems(Local)
    /\ remoteMade \in BOOLEAN /\ filtered \in BOOLEAN
    /\ localDirty \in BOOLEAN /\ remoteDirty \in BOOLEAN
    /\ inflight \in Elems(Local) \cup {""}
    /\ drops \in 0..MaxDrops
    /\ bad \in BOOLEAN

\* Mount: both effects ran at creation, LOCAL's then REMOTE's, on empty
\* keys (nothing read yet; REMOTE not made). The first read then fills
\* LOCAL's keys: its effect is due.
Init ==
    /\ list = Elems(Local)
    /\ remoteMade = FALSE
    /\ filtered = FALSE
    /\ localDirty = TRUE
    /\ remoteDirty = FALSE
    /\ slot = <<>>
    /\ inflight = ""
    /\ before = <<>>
    /\ drops = 0
    /\ bad = FALSE

Settled == ~localDirty /\ ~remoteDirty

\* local_rows' note effect.
NoteLocal ==
    /\ localDirty
    /\ slot' = LocalRows(list)
    /\ localDirty' = FALSE
    /\ UNCHANGED <<list, remoteMade, filtered, remoteDirty, inflight, before, drops, bad>>

\* ref_rows' note effect for REMOTE (tags = false).
NoteRemote ==
    /\ remoteDirty
    /\ slot' = IF Mode = "code" THEN RemoteKeys ELSE slot
    /\ remoteDirty' = FALSE
    /\ UNCHANGED <<list, remoteMade, filtered, localDirty, inflight, before, drops, bad>>

\* A press on the Remote header the first time (ever_open -> made).
OpenRemote ==
    /\ Settled /\ ~remoteMade
    /\ remoteMade' = TRUE
    /\ remoteDirty' = TRUE
    /\ UNCHANGED <<list, filtered, localDirty, slot, inflight, before, drops, bad>>

\* Typing in or clearing the Branches filter: every Listing's `at` memo
\* reruns; keys that are equal do not notify (a section never made stays []).
Filter ==
    /\ Settled
    /\ filtered' = ~filtered
    /\ localDirty' = TRUE
    /\ remoteDirty' = remoteMade
    /\ UNCHANGED <<list, remoteMade, slot, inflight, before, drops, bad>>

\* ⌘⌫ / Delete on a LOCAL row: branch_op copies shown_local.
Delete(n) ==
    /\ Settled
    /\ inflight = ""
    /\ drops < MaxDrops
    /\ n \in list
    /\ inflight' = n
    /\ before' = slot
    /\ drops' = drops + 1
    /\ UNCHANGED <<list, remoteMade, filtered, localDirty, remoteDirty, slot, bad>>

\* The delete's read lands; local_rows' focus effect after the answer.
Land ==
    /\ inflight # ""
    /\ LET shownThen == LocalRows(list)
           after == list \ {inflight}
           now == LocalRows(after)
           later == SelectSeq(shownThen, LAMBDA x : Pos(shownThen, x) > Pos(shownThen, inflight) /\ x \in after)
           expected == IF later # <<>> THEN later[1] ELSE Last(now)
           code == KeyAfter(before, inflight, now)
       IN /\ list' = after
          /\ bad' = (bad \/ code # expected)
    /\ localDirty' = TRUE
    /\ inflight' = ""
    /\ UNCHANGED <<remoteMade, filtered, remoteDirty, slot, before, drops>>

Next == NoteLocal \/ NoteRemote \/ OpenRemote \/ Filter \/ (\E n \in Elems(Local) : Delete(n)) \/ Land

Spec == Init /\ [][Next]_vars

NextRow == ~bad
====
