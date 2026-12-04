---- MODULE StashRowsByTime ----
\* Stash rows woven into the history by time (docs/design/stash-graph.md,
\* the review round after StashRows.tla), against the history's paging,
\* the loads that bring pages and stash lists in, and the selections the
\* user makes while a page is awaited.
\*
\* Code: `git::weave_stashes` / `graph::weave` (src/git.rs, src/graph.rs):
\* a stash whose base is listed goes before row min(base, first row not
\* newer than it); one whose base is not listed goes by time alone, but
\* while older rows may follow (`more`) only when a listed row is not newer
\* than it, else it is left out. `Store::step_selection` ->
\* `wait_for_page` (`KeyWait { step, at, anchor, list }`), `follow_pages`
\* (`pending_scroll`, then the key step, applied from `row_of(anchor)`
\* once `len > at`), `reveal_stash`, `select`, `select_stash` (the
\* sidebar's press), `select_stash_row`, `load_more` (`Loads.limit`), and
\* `refresh_focusing` (a load reads the limit and the disk as it starts,
\* and is applied when it lands if no later-started load was applied:
\* `Loads::finish`) (src/store.rs); the sidebar's stash press
\* (src/shell/sidebar.rs, select_stash then reveal_stash).
\*
\* History: c1 c2 | c3 | c4 (page 1 holds c1 and c2), times 8 3 6 1: topo
\* order is not time order (c3, on another line, is newer than c2).
\* Stashes on disk at first: s1 (base c3, time 7), s2 (base c4, time 2),
\* s3 (base gone, time 5). s4 (base c1, time 9) can be pushed in a terminal
\* and any stash dropped; the watcher then starts a load.
\*
\* Promises:
\*   PageAppends: a page landing (same stash list) only adds rows below the
\*     rows already listed (what lets the anchor stand in for the count).
\*   StepLands: a ↓ pressed on the last loaded row, once applied, selects
\*     the row right below the one it was pressed on; it is not used up
\*     while no row is below it yet and more may follow.
\*   NoPagingForGone: no page is asked for a stash no longer listed.
\*   RevealNoYank: a sidebar press's wait for its stash row never scrolls
\*     the history to that row after the user selected another row.
\*   StepNoOverride: a key step waiting for a page never replaces a
\*     selection the user made after it (the sidebar's stash press).
\*   ScrollEnds (liveness): a sidebar press's wait for its row ends.
\*
\* Constants (TRUE: a suggested fix or the fixed code; see the .cfgs):
\*   ByTime: the code's placement (FALSE: the previous hold-back placement,
\*     a stash left out until its base's page lands).
\*   ByAnchor, ScrollRecheck: as in StashRows.tla (both in the code now).
\*   BelowCheck: follow_pages applies the step only once its anchor has a
\*     row below it (the code: `len > at`).
\*   SelectClearsScroll: `select` / `select_stash_row` let `pending_scroll`
\*     go (the code: they do not).
\*   PressClearsStep: `select_stash` lets `Marks.pending` go (the code:
\*     it does not; `select` and `select_stash_row` do).
EXTENDS Naturals, Sequences

CONSTANTS ByTime, ByAnchor, ScrollRecheck, BelowCheck, SelectClearsScroll, PressClearsStep

VARIABLES
    pages,     \* pages applied (Snapshot.commits; `more` while < MaxPages)
    list,      \* the applied stash list (Snapshot.stashes), stash@{n} order
    disk,      \* the stash list on disk
    limit,     \* Loads.limit, in pages
    inflight,  \* loads started and not landed: [p, L, g]
    started,   \* Loads.started
    applied,   \* Loads.applied
    pushes,    \* terminal stash pushes / drops done (bound)
    sel,       \* the selected row: "wip", a commit, or a stash
    pending,   \* Marks.pending: [from, at] (anchor id, row count), or NoStep
    scroll,    \* Marks.pending_scroll: a stash, or "none"
    picked,    \* the user selected a row after the press that set scroll
    pressed,   \* the sidebar was pressed after the key step began to wait
    reorder, lost, wasted, yank, override

vars == <<pages, list, disk, limit, inflight, started, applied, pushes, sel,
          pending, scroll, picked, pressed, reorder, lost, wasted, yank, override>>

MaxPages == 3
MaxPushes == 2
All == <<"c1", "c2", "c3", "c4">>
Commit == {"c1", "c2", "c3", "c4"}
Stashes == {"s1", "s2", "s3", "s4"}
Time == [c1 |-> 8, c2 |-> 3, c3 |-> 6, c4 |-> 1, s1 |-> 7, s2 |-> 2, s3 |-> 5, s4 |-> 9]
Base == [s1 |-> "c3", s2 |-> "c4", s3 |-> "gone", s4 |-> "c1"]
NoStep == [from |-> "none", at |-> 0]
Ids == {"none", "wip"} \cup Commit \cup Stashes

Commits(p) == SubSeq(All, 1, p + 1)
InSeq(R, x) == \E i \in 1..Len(R) : R[i] = x
Index(R, x) == CHOOSE i \in 1..Len(R) : R[i] = x
Min(a, b) == IF a < b THEN a ELSE b
Remove(L, s) == SelectSeq(L, LAMBDA x : x # s)

\* graph::weave, 1-based: the row a stash goes before (Len + 1: the end).
ByT(C, t) == IF \E i \in 1..Len(C) : Time[C[i]] <= t
             THEN CHOOSE i \in 1..Len(C) : Time[C[i]] <= t /\ \A j \in 1..(i - 1) : Time[C[j]] > t
             ELSE Len(C) + 1
Placed(C, s, more) ==
    \/ InSeq(C, Base[s])
    \/ ~more
    \/ (ByTime /\ ByT(C, Time[s]) <= Len(C))
Pos(C, s) == IF InSeq(C, Base[s]) THEN Min(Index(C, Base[s]), ByT(C, Time[s])) ELSE ByT(C, Time[s])

RECURSIVE Build(_, _, _, _)
Build(C, L, more, k) ==
    IF k > Len(C) + 1 THEN <<>>
    ELSE SelectSeq(L, LAMBDA s : Placed(C, s, more) /\ Pos(C, s) = k)
         \o (IF k <= Len(C) THEN <<C[k]>> ELSE <<>>)
         \o Build(C, L, more, k + 1)

Rows(p, L) == Build(Commits(p), L, p < MaxPages, 1)

\* A load starts (refresh_focusing): it reads the limit and the disk now.
Start(p) == [p |-> p, L |-> disk, g |-> started + 1]

\* follow_pages, run as a load lands (rows `R`, `more`), the selection
\* `selIn` after the stash-selection check; `loadsIn` the loads in flight.
Settle(p, L, selIn, loadsIn) ==
    LET R == Rows(p, L)
        more == p < MaxPages
        sHit == scroll # "none" /\ InSeq(R, scroll)
        sWait == scroll # "none" /\ ~sHit /\ more /\ (~ScrollRecheck \/ InSeq(L, scroll))
        anchored == InSeq(R, pending.from)
        hasBelow == anchored /\ Index(R, pending.from) < Len(R)
        kApply == pending # NoStep /\ Len(R) > pending.at /\ (~BelowCheck \/ ~anchored \/ hasBelow \/ ~more)
        kWait == pending # NoStep /\ ~kApply /\ more
        rowAt == IF ByAnchor /\ anchored THEN Min(Index(R, pending.from) + 1, Len(R)) ELSE pending.at + 1
        target == R[rowAt]
        ask == (sWait \/ kWait) /\ more /\ limit <= p
    IN
    /\ scroll' = IF sWait THEN scroll ELSE "none"
    /\ wasted' = (wasted \/ (sWait /\ ~InSeq(L, scroll)))
    /\ yank' = (yank \/ (sHit /\ picked))
    /\ pending' = IF kWait THEN pending ELSE NoStep
    /\ sel' = IF kApply THEN target ELSE selIn
    /\ override' = (override \/ (kApply /\ pressed))
    /\ lost' = (lost \/ (kApply /\ anchored /\ more /\ ~hasBelow)
                     \/ (kApply /\ anchored /\ hasBelow /\ target # R[Index(R, pending.from) + 1]))
    /\ pressed' = IF kWait THEN pressed ELSE FALSE
    /\ picked' = IF sWait THEN picked ELSE FALSE
    /\ limit' = IF ask THEN p + 1 ELSE limit
    /\ inflight' = IF ask THEN loadsIn \cup {[p |-> p + 1, L |-> disk, g |-> started + 1]} ELSE loadsIn
    /\ started' = IF ask THEN started + 1 ELSE started

Init ==
    /\ pages = 1 /\ list = <<"s1", "s2", "s3">> /\ disk = <<"s1", "s2", "s3">>
    /\ limit = 1 /\ inflight = {} /\ started = 0 /\ applied = 0 /\ pushes = 0
    /\ sel = "wip" /\ pending = NoStep /\ scroll = "none"
    /\ picked = FALSE /\ pressed = FALSE
    /\ reorder = FALSE /\ lost = FALSE /\ wasted = FALSE /\ yank = FALSE /\ override = FALSE

TypeOK ==
    /\ pages \in 1..MaxPages /\ limit \in 1..MaxPages
    /\ list \in Seq(Stashes) /\ disk \in Seq(Stashes)
    /\ \A l \in inflight : l.p \in 1..MaxPages /\ l.L \in Seq(Stashes) /\ l.g \in 1..started
    /\ applied <= started
    /\ sel \in Ids \ {"none"}
    /\ pending \in [from : Ids, at : 0..8]
    /\ scroll \in {"none"} \cup Stashes
    /\ {picked, pressed, reorder, lost, wasted, yank, override} \subseteq BOOLEAN

\* The user's own selection: picked/pressed bookkeeping.
Chose == picked' = (scroll # "none")

\* step_selection(1) (↓) from the selected row; on the last loaded row with
\* more to follow: wait_for_page (anchor: the last row's id, at: the row
\* count) and load_more.
KeyDown ==
    LET R == Rows(pages, list)
        i == IF InSeq(R, sel) THEN Index(R, sel) ELSE 0
    IN
    /\ pending = NoStep
    /\ Len(R) > 0
    /\ IF i = Len(R)
          THEN /\ pages < MaxPages
               /\ pending' = [from |-> R[Len(R)], at |-> Len(R)]
               /\ pressed' = FALSE
               /\ IF limit <= pages
                     THEN /\ limit' = pages + 1
                          /\ inflight' = inflight \cup {Start(pages + 1)}
                          /\ started' = started + 1
                     ELSE UNCHANGED <<limit, inflight, started>>
               /\ UNCHANGED <<sel, picked, scroll>>
          \* reveal_row -> select_and_reveal -> select / select_stash_row
          ELSE /\ sel' = R[i + 1]
               /\ Chose
               /\ scroll' = IF SelectClearsScroll THEN "none" ELSE scroll
               /\ UNCHANGED <<pending, pressed, limit, inflight, started>>
    /\ UNCHANGED <<pages, list, disk, applied, pushes, reorder, lost, wasted, yank, override>>

\* A press on a history row (commit_row's on_press -> select_row ->
\* select / select_stash_row): the waiting key step goes.
Click(r) ==
    /\ InSeq(Rows(pages, list), r)
    /\ sel' = r /\ pending' = NoStep /\ pressed' = FALSE
    /\ Chose
    /\ scroll' = IF SelectClearsScroll THEN "none" ELSE scroll
    /\ UNCHANGED <<pages, list, disk, limit, inflight, started, applied, pushes,
                   reorder, lost, wasted, yank, override>>

\* The sidebar's stash press: select_stash, then reveal_stash.
Press(s) ==
    LET R == Rows(pages, list) IN
    /\ InSeq(list, s)
    /\ sel' = s
    /\ pending' = IF PressClearsStep THEN NoStep ELSE pending
    /\ pressed' = (pending' # NoStep)
    /\ picked' = FALSE
    /\ IF InSeq(R, s)
          THEN scroll' = "none" /\ UNCHANGED <<limit, inflight, started>>
          ELSE IF pages < MaxPages
               THEN /\ scroll' = s
                    /\ IF limit <= pages
                          THEN /\ limit' = pages + 1
                               /\ inflight' = inflight \cup {Start(pages + 1)}
                               /\ started' = started + 1
                          ELSE UNCHANGED <<limit, inflight, started>>
               ELSE UNCHANGED <<scroll, limit, inflight, started>>
    /\ UNCHANGED <<pages, list, disk, applied, pushes, reorder, lost, wasted, yank, override>>

\* A `git stash` / `git stash drop` in a terminal (or Pop/Drop in githago),
\* then the watcher starts a load with the limit now.
Push ==
    /\ pushes < MaxPushes /\ ~InSeq(disk, "s4")
    /\ disk' = <<"s4">> \o disk
    /\ pushes' = pushes + 1
    /\ inflight' = inflight \cup {[p |-> limit, L |-> disk', g |-> started + 1]}
    /\ started' = started + 1
    /\ UNCHANGED <<pages, list, limit, applied, sel, pending, scroll, picked, pressed,
                   reorder, lost, wasted, yank, override>>

DropS(s) ==
    /\ pushes < MaxPushes /\ InSeq(disk, s)
    /\ disk' = Remove(disk, s)
    /\ pushes' = pushes + 1
    /\ inflight' = inflight \cup {[p |-> limit, L |-> disk', g |-> started + 1]}
    /\ started' = started + 1
    /\ UNCHANGED <<pages, list, limit, applied, sel, pending, scroll, picked, pressed,
                   reorder, lost, wasted, yank, override>>

\* A load lands (refresh_focusing's apply): applied only if newer than the
\* last applied (Loads::finish); a selected stash no longer listed is let
\* go (StashById); then follow_pages.
Land(l) ==
    /\ l \in inflight
    /\ IF l.g > applied
          THEN /\ pages' = l.p /\ list' = l.L /\ applied' = l.g
               /\ reorder' = (reorder \/ (l.p > pages /\ l.L = list
                                 /\ SubSeq(Rows(l.p, l.L), 1, Len(Rows(pages, list))) # Rows(pages, list)))
               /\ Settle(l.p, l.L, IF sel \in Stashes /\ ~InSeq(l.L, sel) THEN "wip" ELSE sel, inflight \ {l})
          ELSE /\ inflight' = inflight \ {l}
               /\ UNCHANGED <<pages, list, applied, reorder, limit, started, sel, pending, scroll,
                              picked, pressed, lost, wasted, yank, override>>
    /\ UNCHANGED <<disk, pushes>>

Next ==
    \/ KeyDown \/ Push
    \/ \E l \in inflight : Land(l)
    \/ \E r \in Commit \cup Stashes : Click(r)
    \/ \E s \in Stashes : Press(s) \/ DropS(s)

Spec == Init /\ [][Next]_vars /\ \A g \in 1..8 : WF_vars(\E l \in inflight : l.g = g /\ Land(l))

PageAppends == ~reorder
StepLands == ~lost
NoPagingForGone == ~wasted
RevealNoYank == ~yank
StepNoOverride == ~override
ScrollEnds == (scroll # "none") ~> (scroll = "none")
====
