---- MODULE StashRows ----
\* Stash rows woven into the history (docs/design/stash-graph.md), against
\* the history paging under them: a key's step waiting for the next page
\* (src/store.rs `step_selection` -> `wait_for_page`, `Marks.pending`
\* `KeyWait { step, at, list }`, applied in `follow_pages` as
\* `reveal_row(at - 1 + n)`), and the sidebar's press revealing a stash
\* whose base is on a page not loaded (`reveal_stash`, `Marks.pending_scroll`,
\* paged on in `follow_pages`). The rows are `git::weave_stashes` /
\* `graph::weave`: a stash whose base is not listed while older rows may
\* follow is left out; once its base's page lands it is inserted by time,
\* which may be ABOVE rows already listed.
\*
\* History: c1 c2 | c3 | c4 (pages 1..3, page 1 holds c1 and c2). Stashes:
\* s1 made on c3 (page 2), s2 made on c4 (page 3), s3 on a base no ref
\* reaches ("gone": placed by time once nothing more follows). All three
\* are newer than c2 and older than c1, so `weave` puts them between c1 and
\* c2 (before the first row not newer: `b.min(by_time(time))`), in list
\* order.
\*
\* Promises:
\*   StepLands: a ↓ pressed on the last loaded row, applied once the page
\*     lands, selects the row right below the one it was pressed on (not
\*     the same row again, not a row above it).
\*   NoPagingForGone: the history is never paged on for a stash that is no
\*     longer on the stash list (each page is a read of `HISTORY_PAGE` more
\*     commits; with nothing to find it goes on to the end of the history).
\*   ScrollEnds (liveness): a sidebar press's wait for a stash row ends.
\*
\* ByAnchor = FALSE is the code: the waiting step keeps the row count `at`
\* and applies at index `at` of the new list. TRUE: a suggested fix, the
\* step applied from the row it was pressed on (its id), wherever it is now.
\* ScrollRecheck = FALSE is the code: `follow_pages` pages on for
\* `pending_scroll` while `more` and the rows are woven, without asking
\* whether the stash is still listed. TRUE: a suggested fix, it also checks
\* `snapshot.stashes` (as `reveal_stash` does before it starts).
EXTENDS Naturals, Sequences

CONSTANTS ByAnchor, ScrollRecheck

VARIABLES
    pages,    \* pages of the history loaded (Snapshot.commits, `more` while < 3)
    list,     \* the stash list (Snapshot.stashes), in stash@{n} order
    sel,      \* the selected row's id (Store.selected or Stashing.selected); "none" the work in progress
    pending,  \* Marks.pending: [from, at] (from: the row it was pressed on, model only), or NoStep
    scroll,   \* Marks.pending_scroll: a stash id, or "none"
    loading,  \* a load_more read is in flight
    badStep,  \* a waiting step landed elsewhere than the row below its own
    wasted    \* a page was asked for a stash no longer on the list

vars == <<pages, list, sel, pending, scroll, loading, badStep, wasted>>

MaxPages == 3
All == <<"c1", "c2", "c3", "c4">>
Stashes == {"s1", "s2", "s3"}
Base == [s1 |-> "c3", s2 |-> "c4", s3 |-> "gone"]
NoStep == [from |-> "none", at |-> 0]

Commits(p) == SubSeq(All, 1, p + 1)
InSeq(R, x) == \E i \in 1..Len(R) : R[i] = x
Index(R, x) == CHOOSE i \in 1..Len(R) : R[i] = x
Min(a, b) == IF a < b THEN a ELSE b

\* graph::weave: listed base -> placed; base not listed and more -> left
\* out; base not listed, nothing more (unreachable) -> by time.
Woven(p, s) == InSeq(Commits(p), Base[s]) \/ (Base[s] = "gone" /\ p = MaxPages)
Rows(p, L) == <<"c1">> \o SelectSeq(L, LAMBDA s : Woven(p, s)) \o SubSeq(Commits(p), 2, p + 1)

Remove(L, s) == SelectSeq(L, LAMBDA x : x # s)

\* follow_pages: the effect that runs whenever the listed rows change
\* (a page landing, any read landing). pending_scroll first, then the key.
Settle(p, L, selIn, loadIn) ==
    LET R == Rows(p, L)
        more == p < MaxPages
        sHit == scroll # "none" /\ InSeq(R, scroll)
        sWait == scroll # "none" /\ ~sHit /\ more /\ (~ScrollRecheck \/ InSeq(L, scroll))
        kApply == pending # NoStep /\ Len(R) > pending.at
        kWait == pending # NoStep /\ ~kApply /\ more
        anchored == InSeq(R, pending.from)
        below == IF anchored THEN R[Min(Index(R, pending.from) + 1, Len(R))] ELSE "none"
        target == IF ByAnchor /\ anchored THEN below ELSE R[pending.at + 1]
    IN
    /\ scroll' = IF sWait THEN scroll ELSE "none"
    /\ wasted' = (wasted \/ (sWait /\ ~InSeq(L, scroll)))
    /\ pending' = IF kWait THEN pending ELSE NoStep
    /\ sel' = IF kApply THEN target ELSE selIn
    /\ badStep' = (badStep \/ (kApply /\ anchored /\ target # below))
    /\ loading' = (loadIn \/ sWait \/ kWait)

Init ==
    /\ pages = 1
    /\ list = <<"s1", "s2", "s3">>
    /\ sel = "none"
    /\ pending = NoStep
    /\ scroll = "none"
    /\ loading = FALSE
    /\ badStep = FALSE
    /\ wasted = FALSE

TypeOK ==
    /\ pages \in 1..MaxPages
    /\ list \in Seq(Stashes) /\ Len(list) <= 3
    /\ sel \in {"none", "c1", "c2", "c3", "c4"} \cup Stashes
    /\ pending \in [from : {"none", "c1", "c2", "c3", "c4"} \cup Stashes, at : 0..7]
    /\ scroll \in {"none"} \cup Stashes
    /\ loading \in BOOLEAN /\ badStep \in BOOLEAN /\ wasted \in BOOLEAN

\* step_selection(1) (↓): from the selected row (selected_row; -1 when not
\* listed), to the next; on the last loaded row with more to follow,
\* wait_for_page keeps the step and the row count, and load_more reads.
KeyDown ==
    LET R == Rows(pages, list)
        i == IF InSeq(R, sel) THEN Index(R, sel) ELSE 0
    IN
    /\ pending = NoStep
    /\ IF i = Len(R)
          THEN /\ pages < MaxPages
               /\ pending' = [from |-> sel, at |-> Len(R)]
               /\ loading' = TRUE
               /\ UNCHANGED sel
          ELSE /\ sel' = R[i + 1]
               /\ UNCHANGED <<pending, loading>>
    /\ UNCHANGED <<pages, list, scroll, badStep, wasted>>

\* A press on a history row (select / select_stash_row): the waiting key
\* step goes.
Click(r) ==
    /\ InSeq(Rows(pages, list), r)
    /\ sel' = r /\ pending' = NoStep
    /\ UNCHANGED <<pages, list, scroll, loading, badStep, wasted>>

\* The sidebar's stash press: select_stash, then reveal_stash: its row in
\* view, or, its base not loaded and more to follow, pending_scroll and
\* load_more.
Press(s) ==
    LET R == Rows(pages, list) IN
    /\ InSeq(list, s)
    /\ sel' = s
    /\ IF InSeq(R, s)
          THEN scroll' = "none" /\ UNCHANGED loading
          ELSE IF pages < MaxPages
               THEN scroll' = s /\ loading' = TRUE
               ELSE UNCHANGED <<scroll, loading>>
    /\ UNCHANGED <<pages, list, pending, badStep, wasted>>

\* load_more's read lands (refresh_focusing's apply): a page more.
Land ==
    /\ loading
    /\ pages < MaxPages
    /\ pages' = pages + 1
    /\ Settle(pages + 1, list, sel, FALSE)
    /\ UNCHANGED list

\* A stash dropped or popped (the row's menu, the pane, a terminal: the
\* watcher's read lands): it leaves the list; its selection goes.
Drop(s) ==
    /\ InSeq(list, s)
    /\ list' = Remove(list, s)
    /\ Settle(pages, Remove(list, s), IF sel = s THEN "none" ELSE sel, loading)
    /\ UNCHANGED pages

Next ==
    \/ KeyDown \/ Land
    \/ \E r \in {"c1", "c2", "c3", "c4"} \cup Stashes : Click(r)
    \/ \E s \in Stashes : Press(s) \/ Drop(s)

Spec == Init /\ [][Next]_vars /\ WF_vars(Land)

StepLands == ~badStep
NoPagingForGone == ~wasted
ScrollEnds == (scroll # "none") ~> (scroll = "none")
====
