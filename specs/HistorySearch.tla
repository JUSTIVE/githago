---- MODULE HistorySearch ----
\* The history search's cancellation and ordering, against the repository's
\* reads (a refresh, the watcher) and paging (docs/design/finding-things.md,
\* sections 5 and 9; src/store/search.rs `Store::set_search_text`,
\* `run_search`, `land`, `land_count`, `search_page`, `rerun_search`,
\* `close_search`, `Search.run`; src/store.rs `refresh_focusing`'s apply,
\* which calls `rerun_search`, and `load_more`, which pages the results;
\* src/find.rs `search`, `count`; tests/search.rs, tests/search_typing.rs).
\*
\* A keystroke arms the debounce (`Type`); when it fires a run starts with
\* a new generation (`Fire`), and the older runs' git is stopped (`Kill`).
\* A run finishes in any order (`Finish`): its first page is applied only if
\* its generation is still the newest, checked as it is applied (`Guarded`).
\* A stopped git may still have read its page before the stop: it is the
\* generation check, not the stop, that keeps it off the screen. A read of
\* the repository (a refresh, the watcher, an operation's own) lands at any
\* time (`LoadLand`): while the band filters, the shown results stay and a
\* rerun starts as a new generation (`RefreshKeeps`). A page of the shown
\* results is asked of the shown generation while it is the newest
\* (`AskPage`) and appended only if it still is as it lands (`PageGuard`).
\* Closing the band stops the run and shows the history (`Close`).
\*
\* The promises:
\* - NewestLands: with no run in flight and no debounce armed, the results
\*   shown are the last query's.
\* - NoStaleLand: no run's results are applied over a newer run's.
\* - FilterSurvivesRefresh: once results showed, the list never goes back
\*   to the unfiltered history while the band filters.
\* - PageOfSameQuery: every page appended to the results is of their query.
\* - BoundedRunning: at most one run is not being stopped (the newest).
\*
\* Guarded, RefreshKeeps, PageGuard and Kill all TRUE is the code. The
\* mutations, each of which must fail (exit 12):
\* - Guarded = FALSE (HistorySearchNoGen.cfg): whatever finishes is applied.
\* - RefreshKeeps = FALSE (HistorySearchRefreshUnfilters.cfg): a read that
\*   lands replaces the results with the unfiltered history.
\* - PageGuard = FALSE (HistorySearchPageAcrossQuery.cfg): a page asked
\*   under the old query is appended to the new results.
\* - Kill = FALSE (HistorySearchNoKill.cfg): superseded runs go on.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxGen, MaxLoads, Guarded, RefreshKeeps, PageGuard, Kill

VARIABLES
    gen,        \* Search.run.generation: the newest run's
    armed,      \* a keystroke's debounce is waiting
    running,    \* the runs in flight: [g |-> generation, killed |-> stopped]
    shown,      \* the generation of the results shown; 0: the history
    filtered,   \* the band narrows the history (a query or a chip)
    ever,       \* results have shown since the band last filtered
    pages,      \* the generations of the pages in flight
    loads,      \* the repository reads in flight
    stale,      \* a run's results were applied over a newer run's
    pageBad     \* a page was appended to results of another query

vars == <<gen, armed, running, shown, filtered, ever, pages, loads, stale, pageBad>>

Init ==
    /\ gen = 0 /\ armed = FALSE /\ running = {} /\ shown = 0
    /\ filtered = FALSE /\ ever = FALSE /\ pages = {} /\ loads = 0
    /\ stale = FALSE /\ pageBad = FALSE

TypeOK ==
    /\ gen \in 0..MaxGen /\ armed \in BOOLEAN
    /\ running \subseteq [g : 1..MaxGen, killed : BOOLEAN]
    /\ shown \in 0..MaxGen /\ filtered \in BOOLEAN /\ ever \in BOOLEAN
    /\ pages \subseteq 1..MaxGen /\ loads \in 0..MaxLoads
    /\ stale \in BOOLEAN /\ pageBad \in BOOLEAN

\* The older runs, stopped (Kill) or left going.
Stopped(rs) == IF Kill THEN {[r EXCEPT !.killed = TRUE] : r \in rs} ELSE rs

\* A new generation runs (the debounce firing, a scope or chip changed, a
\* rerun after a read).
Start ==
    /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ running' = Stopped(running) \cup {[g |-> gen + 1, killed |-> FALSE]}

\* Store::set_search_text: a keystroke (re)arms the debounce.
Type ==
    /\ gen < MaxGen
    /\ armed' = TRUE /\ filtered' = TRUE
    /\ UNCHANGED <<gen, running, shown, ever, pages, loads, stale, pageBad>>

\* The debounce fires: Store::run_search.
Fire ==
    /\ armed
    /\ Start
    /\ armed' = FALSE
    /\ UNCHANGED <<shown, filtered, ever, pages, loads, stale, pageBad>>

\* Store::land: the run's first page, applied only if it is the newest's.
Finish(r) ==
    /\ r \in running
    /\ running' = running \ {r}
    /\ IF filtered /\ (~Guarded \/ r.g = gen)
          THEN /\ shown' = r.g /\ ever' = TRUE
               /\ stale' = (stale \/ r.g < shown)
          ELSE UNCHANGED <<shown, ever, stale>>
    /\ UNCHANGED <<gen, armed, filtered, pages, loads, pageBad>>

\* Store::refresh (any starter): a read of the repository starts.
Refresh ==
    /\ loads < MaxLoads
    /\ loads' = loads + 1
    /\ UNCHANGED <<gen, armed, running, shown, filtered, ever, pages, stale, pageBad>>

\* A read lands (refresh_focusing's apply): the results stay and the same
\* query runs again (rerun_search), or, in the mutation, the history shows.
LoadLand ==
    /\ loads > 0
    /\ loads' = loads - 1
    /\ IF ~filtered
          THEN UNCHANGED <<gen, running, shown>>
          ELSE IF RefreshKeeps
               THEN IF gen < MaxGen THEN Start /\ UNCHANGED shown ELSE UNCHANGED <<gen, running, shown>>
               ELSE /\ shown' = 0 /\ UNCHANGED <<gen, running>>
    /\ UNCHANGED <<armed, filtered, ever, pages, stale, pageBad>>

\* Store::search_page: the list near its end asks the shown generation for
\* its next page, while it is the newest and none is in flight.
AskPage ==
    /\ filtered /\ shown > 0 /\ shown = gen /\ pages = {}
    /\ pages' = {shown}
    /\ UNCHANGED <<gen, armed, running, shown, filtered, ever, loads, stale, pageBad>>

\* The page lands: appended only if its generation is still the newest and
\* the one shown (PageGuard).
PageLand(p) ==
    /\ p \in pages
    /\ pages' = pages \ {p}
    /\ IF filtered /\ (~PageGuard \/ (p = gen /\ p = shown))
          THEN pageBad' = (pageBad \/ p # shown \/ p # gen)
          ELSE UNCHANGED pageBad
    /\ UNCHANGED <<gen, armed, running, shown, filtered, ever, loads, stale>>

\* Store::close_search: a new generation stops the run; the history shows.
Close ==
    /\ filtered
    /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ running' = Stopped(running)
    /\ armed' = FALSE /\ filtered' = FALSE /\ ever' = FALSE /\ shown' = 0
    /\ UNCHANGED <<pages, loads, stale, pageBad>>

Next ==
    \/ Type \/ Fire \/ Refresh \/ LoadLand \/ AskPage \/ Close
    \/ \E r \in running : Finish(r)
    \/ \E p \in pages : PageLand(p)

Spec == Init /\ [][Next]_vars

\* With nothing in flight and no debounce armed, the last query's results
\* are the ones on screen.
NewestLands == (filtered /\ ever /\ running = {} /\ ~armed) => shown = gen
NoStaleLand == ~stale
FilterSurvivesRefresh == (filtered /\ ever) => shown > 0
PageOfSameQuery == ~pageBad
BoundedRunning == Cardinality({r \in running : ~r.killed}) <= 1
====
