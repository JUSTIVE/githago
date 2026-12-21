---- MODULE StashDropFocus ----
\* Where the keyboard goes after a stash's Pop or Drop (docs/design/
\* sidebar-tabs.md, section 6 "After a stash's Drop or Pop"; 0.1.39).
\*
\* Code: `Store::stash_op_focusing` (src/store.rs) reads `at`, the stash's
\* place in `snapshot.stashes` (the whole list), when the user drops it;
\* the git runs; the read lands and `refresh_focusing` sets
\* `RowFocus::Stash(at)`. `stash_list`'s effect (src/shell/sidebar.rs)
\* then, after the answer, takes `keys` from `stashes`, the list the
\* Stashes filter (`stash_filter`, new in 0.1.39) lets through, and focuses
\* `at_or_last(&keys, at)`, else the Stashes tab.
\*
\* Promise (NextShown): the keyboard lands on the stash the user saw right
\* after the dropped one, if it is still listed and shown; else on the
\* last shown stash; else on the Stashes tab.
\*
\* Mode:
\* - "index": the code (keys[at] of the filtered list, at from the whole one).
\* - "skip": the rule `local_rows` uses for `RowFocus::LocalAt` (the first
\*   stash at or after `at` on the whole list that the filter shows).
\* - "byid": a fix: the shown ids at the drop are kept; the first of those
\*   after the dropped one still shown, else the last shown.
\* MaxPush: `git stash push` from another tab or worktree of the same
\* repository while the drop runs (the busy gate is per store).
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS N, MaxPush, MaxDrops, Mode

Ids == 1..(N + MaxPush)
Tab == 0

VARIABLES
    list,      \* the stashes on disk, newest first (what the next read lists)
    shownF,    \* the ids the Stashes filter lets through (fixed for a run)
    inflight,  \* the stash being dropped (0: none)
    at,        \* its place on the whole list when dropped (0-based)
    before,    \* the shown list when dropped (the user's view)
    pushed,    \* stashes pushed elsewhere so far
    drops,     \* drops so far
    bad        \* the keyboard went somewhere else than NextShown says

vars == <<list, shownF, inflight, at, before, pushed, drops, bad>>

Shown(s) == SelectSeq(s, LAMBDA x : x \in shownF)
IndexOf(s, x) == CHOOSE i \in 1..Len(s) : s[i] = x
Without(s, x) == SelectSeq(s, LAMBDA y : y # x)
Last(s) == IF s = <<>> THEN Tab ELSE s[Len(s)]
Elems(s) == {s[i] : i \in 1..Len(s)}

TypeOK ==
    /\ list \in Seq(Ids)
    /\ shownF \subseteq Ids
    /\ inflight \in {0} \cup Ids
    /\ at \in Nat
    /\ before \in Seq(Ids)
    /\ pushed \in 0..MaxPush
    /\ drops \in 0..MaxDrops
    /\ bad \in BOOLEAN

Init ==
    /\ list = [i \in 1..N |-> i]
    /\ shownF \in SUBSET Ids
    /\ inflight = 0
    /\ at = 0
    /\ before = <<>>
    /\ pushed = 0
    /\ drops = 0
    /\ bad = FALSE

\* The row's menu Drop / ⌘⌫ on a shown row: Store::stash_op ->
\* stash_op_focusing reads `at` from the snapshot (the whole list).
Drop(s) ==
    /\ inflight = 0
    /\ drops < MaxDrops
    /\ s \in Elems(list)
    /\ s \in shownF
    /\ inflight' = s
    /\ at' = IndexOf(list, s) - 1
    /\ before' = Shown(list)
    /\ drops' = drops + 1
    /\ UNCHANGED <<list, shownF, pushed, bad>>

\* `git stash push` elsewhere while the drop runs: a new stash@{0}.
Push ==
    /\ inflight # 0
    /\ pushed < MaxPush
    /\ list' = <<N + pushed + 1>> \o list
    /\ pushed' = pushed + 1
    /\ UNCHANGED <<shownF, inflight, at, before, drops, bad>>

\* The drop's git and its read land (run_then -> refresh_focusing with
\* RowFocus::Stash(at)); stash_list's effect focuses a row after the answer.
Land ==
    /\ inflight # 0
    /\ LET after == Without(list, inflight)
           keys == Shown(after)
           later == SelectSeq(before, LAMBDA x : IndexOf(before, x) > IndexOf(before, inflight) /\ x \in Elems(keys))
           expected == IF later # <<>> THEN later[1] ELSE Last(keys)
           tail == SelectSeq(after, LAMBDA x : IndexOf(after, x) > at /\ x \in shownF)
           code == CASE Mode = "index" -> (IF at + 1 <= Len(keys) THEN keys[at + 1] ELSE Last(keys))
                     [] Mode = "skip" -> (IF tail # <<>> THEN tail[1] ELSE Last(keys))
                     [] Mode = "byid" -> expected
       IN /\ list' = after
          /\ bad' = (bad \/ code # expected)
    /\ inflight' = 0
    /\ UNCHANGED <<shownF, at, before, pushed, drops>>

Next == (\E s \in Ids : Drop(s)) \/ Push \/ Land

Spec == Init /\ [][Next]_vars

NextShown == ~bad
====
