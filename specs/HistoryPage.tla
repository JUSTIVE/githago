---- MODULE HistoryPage ----
\* The history loaded a page at a time, against refreshes (src/store.rs
\* `Store::load_more`, `Store::refresh`, `Loads`, `Loads.limit`;
\* src/git.rs `Snapshot::load_upto`, `Snapshot.more`; src/shell/history.rs
\* the list's `on_load_more`; tests/history_pages.rs).
\*
\* Counted in pages (HISTORY_PAGE commits each). `limit` is how many a load
\* reads; a load reads it as it starts (`refresh`) and reads the repository
\* to it: min(limit, Repo) pages, with `more` when it filled its limit.
\* `load_more` (the list near its end) asks only when the shown history
\* filled its page and the limit is not already past it; it raises the
\* limit to a page past the rows and starts a load. Any refresh (an
\* operation's, a tab shown, the toolbar's, a background fetch's) may start
\* at any time, and loads finish in any order; a finished load is applied
\* only if no later-started one has been (StoreRefresh's generations).
\* The repository may gain a page of history (a fetch, a commit) up to
\* MaxRepo; that the window then shows disk is StoreRefresh's promise.
\*
\* The promises:
\* - Settled: with no load in flight, the history shown was read with the
\*   limit asked for now (min(limit, repo) pages as the repository was
\*   then): a page asked for is never lost to an older, shorter load, and a
\*   refresh never cuts the history back to a page.
\* - NoShrink: the shown history was never read with more than the limit.
\*
\* Guarded = TRUE, MoreLoads = TRUE is the code. Mutations, which must fail:
\* - Guarded = FALSE (HistoryPageUnguarded.cfg): every finished load is
\*   applied; the first page's load landing after the second's shows one
\*   page with nothing in flight (exit 12 on Settled).
\* - MoreLoads = FALSE (HistoryPageNoLoad.cfg): load_more raises the
\*   limit and leaves the load to the next refresh (exit 12 on Settled).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxRepo, MaxLoads, Guarded, MoreLoads

Min(a, b) == IF a < b THEN a ELSE b

VARIABLES
    repo,      \* pages of history in the repository
    limit,     \* Loads.limit, in pages
    started,   \* Loads.started: the generation the last load got
    applied,   \* Loads.applied
    flight,    \* the loads in flight: <<generation, limit read, pages read>>
    shownLim,  \* the limit the snapshot shown was read with
    shown,     \* pages of the snapshot shown
    more       \* Snapshot.more of the snapshot shown

vars == <<repo, limit, started, applied, flight, shownLim, shown, more>>

\* A load reading with limit `lim`.
Read(gen, lim) == <<gen, lim, Min(lim, repo)>>

\* The first read (the tab shown) is in flight.
Init ==
    /\ repo \in 1..MaxRepo /\ limit = 1
    /\ started = 1 /\ applied = 0
    /\ flight = {Read(1, 1)}
    /\ shownLim = 0 /\ shown = 0 /\ more = FALSE

TypeOK ==
    /\ repo \in 1..MaxRepo /\ limit \in 1..MaxRepo + 1
    /\ started \in 0..MaxLoads /\ applied \in 0..MaxLoads
    /\ flight \subseteq (1..MaxLoads) \X (1..MaxRepo + 1) \X (1..MaxRepo)
    /\ shownLim \in 0..MaxRepo + 1 /\ shown \in 0..MaxRepo /\ more \in BOOLEAN

\* Store::refresh: a generation and the limit, read as it starts; what it
\* reads is fixed here too (a later change is a later load's to show).
Refresh ==
    /\ started < MaxLoads
    /\ started' = started + 1
    /\ flight' = flight \cup {Read(started + 1, limit)}
    /\ UNCHANGED <<repo, limit, applied, shownLim, shown, more>>

\* Store::load_more: only when the shown history filled its page and the
\* limit is not past it; a page more, and a load (MoreLoads).
More ==
    /\ more /\ limit <= shown
    /\ MoreLoads => started < MaxLoads
    /\ limit' = shown + 1
    /\ IF MoreLoads
          THEN /\ started' = started + 1
               /\ flight' = flight \cup {Read(started + 1, shown + 1)}
          ELSE UNCHANGED <<started, flight>>
    /\ UNCHANGED <<repo, applied, shownLim, shown, more>>

\* A load finishes: applied if it is newer than the last applied (Guarded).
\* git's `more`: the log filled the limit it was read with.
Finish(l) ==
    /\ l \in flight
    /\ flight' = flight \ {l}
    /\ IF ~Guarded \/ l[1] > applied
          THEN /\ applied' = IF l[1] > applied THEN l[1] ELSE applied
               /\ shownLim' = l[2] /\ shown' = l[3] /\ more' = (l[3] >= l[2])
          ELSE UNCHANGED <<applied, shownLim, shown, more>>
    /\ UNCHANGED <<repo, limit, started>>

\* A commit or a fetch: the repository gains a page (its refresh is a
\* Refresh).
Grow ==
    /\ repo < MaxRepo
    /\ repo' = repo + 1
    /\ UNCHANGED <<limit, started, applied, flight, shownLim, shown, more>>

Next == Refresh \/ More \/ Grow \/ \E l \in flight : Finish(l)

Spec == Init /\ [][Next]_vars

\* With no load in flight, the snapshot shown was read with the limit asked
\* for now: a page asked for is never lost to an older, shorter load.
Settled == flight = {} /\ applied > 0 => shownLim = limit
\* The limit only grows past what is shown (load_more's guard).
NoShrink == shownLim <= limit
====
