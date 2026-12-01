---- MODULE HistoryKeyStep ----
\* A key's step past the last loaded row of the history, waiting for the
\* next page, against what the list shows changing under it: the search's
\* results landing, a query typed, the band closed, a refresh's rerun
\* (docs/design/finding-things.md, C4 and section 5; src/store.rs
\* `step_selection` / `select_end` -> `wait_for_page` (`Marks.pending`),
\* `follow_pages` (the effect that applies it), `load_more`, `select`;
\* src/store/search.rs `search_page`, `run_search`, `land`, `close_search`,
\* `rerun_search`; tests/history_keys.rs).
\*
\* The list shows either the history (list id 0) or a query's results (the
\* query's id). Lengths are counted in pages (1..MaxPages); more may follow
\* while a list is shorter than MaxPages. `follow_pages` is an effect: it
\* runs as part of every step that changes the listed rows (`Settle`).
\*
\* The promise (`StepInOwnList`): a key's step moves the selection only in
\* the list the key was pressed in; it never lands on a row of another list
\* (the selection never jumps to a commit the user did not step to).
\*
\* The second promise (`ResultsNotCut`): a refresh or watcher read while
\* results show never cuts them back to their first page.
\*
\* ListGuard = TRUE is the code: `pending` (`KeyWait`) keeps the list it
\* was pressed in (`None` the history, else the results' query), and
\* `follow_pages` drops it when the list shown is another. ListGuard =
\* FALSE is the code before, which kept only the row count.
\*
\* RerunKeepsLen = TRUE is the code: `rerun_search` reads as many rows as
\* the query's results show (at least a page). FALSE is the code before,
\* which read the first page only.
EXTENDS Naturals

CONSTANTS MaxGen, MaxPages, ListGuard, RerunKeepsLen

VARIABLES
    gen,        \* Search.run.generation
    query,      \* the band's query id; 0: nothing typed (the history)
    nextQ,      \* the next query id typed
    runs,       \* runs in flight: [g, q]
    shownQ,     \* the query of the results shown; 0: the history shows
    shownG,     \* the generation of the results shown
    resLen,     \* pages of results shown
    histLen,    \* pages of the history loaded (Snapshot.commits)
    histLoad,   \* a history page (load_more's refresh) is in flight
    page,       \* a results page in flight: its generation, 0 none
    pending,    \* Marks.pending: [list, at], or the empty record NoStep
    bad,        \* a step landed in a list other than its own
    cut         \* a rerun of the query shown landed fewer rows than shown

vars == <<gen, query, nextQ, runs, shownQ, shownG, resLen, histLen, histLoad, page, pending, bad, cut>>

NoStep == [list |-> 99, at |-> 0]

Len(sq, rl, hl) == IF sq = 0 THEN hl ELSE rl

\* follow_pages, run as the listed rows change: a pending step whose list
\* is no longer shown is let go (ListGuard); one whose list has grown past
\* where it was asked is applied; one with no more to come is let go. (The
\* code also asks load_more again for a step still waiting with more to
\* come, after a rerun replaced its list: a liveness matter this safety
\* model leaves out.)
Settle(sq, rl, hl) ==
    LET len == Len(sq, rl, hl) IN
    IF pending = NoStep THEN UNCHANGED <<pending, bad>>
    ELSE IF ListGuard /\ pending.list # sq THEN pending' = NoStep /\ UNCHANGED bad
    ELSE IF len > pending.at
         THEN /\ pending' = NoStep
              /\ bad' = (bad \/ pending.list # sq)
    ELSE IF len >= MaxPages THEN pending' = NoStep /\ UNCHANGED bad
    ELSE UNCHANGED <<pending, bad>>

Init ==
    /\ gen = 0 /\ query = 0 /\ nextQ = 1 /\ runs = {}
    /\ shownQ = 0 /\ shownG = 0 /\ resLen = 1 /\ histLen = 1
    /\ histLoad = FALSE /\ page = 0 /\ pending = NoStep /\ bad = FALSE
    /\ cut = FALSE

TypeOK ==
    /\ gen \in 0..MaxGen /\ query \in 0..MaxGen /\ nextQ \in 1..MaxGen + 1
    /\ runs \subseteq [g : 1..MaxGen, q : 1..MaxGen]
    /\ shownQ \in 0..MaxGen /\ shownG \in 0..MaxGen
    /\ resLen \in 1..MaxPages /\ histLen \in 1..MaxPages
    /\ histLoad \in BOOLEAN /\ page \in 0..MaxGen
    /\ pending \in [list : 0..MaxGen, at : 1..MaxPages] \cup {NoStep}
    /\ bad \in BOOLEAN /\ cut \in BOOLEAN

\* step_selection(1) / select_end(true) at the last loaded row while more
\* may follow: wait_for_page keeps the step and calls load_more, which
\* pages the results (search_page: only the newest generation, one page at
\* a time) or raises the history's limit (a refresh).
KeyAtEnd ==
    LET len == Len(shownQ, resLen, histLen) IN
    /\ len < MaxPages
    /\ pending' = [list |-> shownQ, at |-> len]
    /\ IF shownQ # 0
          THEN /\ page' = IF shownG = gen /\ page = 0 THEN gen ELSE page
               /\ UNCHANGED histLoad
          ELSE /\ histLoad' = TRUE /\ UNCHANGED page
    /\ UNCHANGED <<gen, query, nextQ, runs, shownQ, shownG, resLen, histLen, bad, cut>>

\* select (a click, any other selection): the waiting step is let go.
Select ==
    /\ pending' = NoStep
    /\ UNCHANGED <<gen, query, nextQ, runs, shownQ, shownG, resLen, histLen, histLoad, page, bad, cut>>

\* set_search_text + the debounce firing: run_search as a new generation
\* (Search::next stops the older run and forgets a page in flight).
TypeQuery ==
    /\ gen < MaxGen /\ nextQ <= MaxGen
    /\ gen' = gen + 1 /\ query' = nextQ /\ nextQ' = nextQ + 1
    /\ runs' = {[g |-> gen + 1, q |-> nextQ]}
    /\ page' = 0
    /\ UNCHANGED <<shownQ, shownG, resLen, histLen, histLoad, pending, bad, cut>>

\* land: the newest run's first read replaces the results shown. A rerun
\* of the query shown (rerun_search after a read) reads as many rows as
\* shown (RerunKeepsLen = TRUE, the code); the code before read one page
\* from the top like any run.
Land(r) ==
    /\ r \in runs
    /\ runs' = runs \ {r}
    /\ IF r.g = gen
          THEN LET n == IF RerunKeepsLen /\ r.q = shownQ THEN resLen ELSE 1 IN
               /\ shownQ' = r.q /\ shownG' = r.g /\ resLen' = n
               /\ cut' = (cut \/ (r.q = shownQ /\ n < resLen))
               /\ Settle(r.q, n, histLen)
          ELSE UNCHANGED <<shownQ, shownG, resLen, pending, bad, cut>>
    /\ UNCHANGED <<gen, query, nextQ, histLen, histLoad, page>>

\* search_page's landing: appended only while its generation is the newest
\* and shown.
PageLand ==
    /\ page # 0
    /\ page' = 0
    /\ IF page = gen /\ shownG = page /\ shownQ # 0 /\ resLen < MaxPages
          THEN resLen' = resLen + 1 /\ Settle(shownQ, resLen + 1, histLen)
          ELSE UNCHANGED <<resLen, pending, bad>>
    /\ UNCHANGED <<gen, query, nextQ, runs, shownQ, shownG, histLen, histLoad, cut>>

\* The list near its end (on_load_more): load_more, the same as a key's
\* but with no step kept.
Scroll ==
    /\ Len(shownQ, resLen, histLen) < MaxPages
    /\ IF shownQ # 0
          THEN /\ shownG = gen /\ page = 0 /\ page' = gen /\ UNCHANGED histLoad
          ELSE /\ ~histLoad /\ histLoad' = TRUE /\ UNCHANGED page
    /\ UNCHANGED <<gen, query, nextQ, runs, shownQ, shownG, resLen, histLen, pending, bad, cut>>

\* The history's page lands (refresh_focusing's apply); a search shown
\* reruns (rerun_search: same query, new generation, results stay).
HistLand ==
    /\ histLoad
    /\ histLoad' = FALSE
    /\ histLen' = IF histLen < MaxPages THEN histLen + 1 ELSE histLen
    /\ IF shownQ # 0 /\ gen < MaxGen
          THEN /\ gen' = gen + 1 /\ runs' = {[g |-> gen + 1, q |-> query]} /\ page' = 0
          ELSE UNCHANGED <<gen, runs, page>>
    /\ Settle(shownQ, resLen, histLen')
    /\ UNCHANGED <<query, nextQ, shownQ, shownG, resLen, cut>>

\* A watcher or refresh read lands while the band filters: rerun_search.
Rerun ==
    /\ shownQ # 0 /\ query # 0 /\ gen < MaxGen
    /\ gen' = gen + 1 /\ runs' = {[g |-> gen + 1, q |-> query]} /\ page' = 0
    /\ UNCHANGED <<query, nextQ, shownQ, shownG, resLen, histLen, histLoad, pending, bad, cut>>

\* close_search (Escape, Escape; ⌘F in the field): the history shows.
Close ==
    /\ query # 0 \/ shownQ # 0
    /\ gen < MaxGen
    /\ gen' = gen + 1 /\ runs' = {} /\ page' = 0
    /\ query' = 0 /\ shownQ' = 0 /\ shownG' = 0 /\ resLen' = 1
    /\ Settle(0, 1, histLen)
    /\ UNCHANGED <<nextQ, histLen, histLoad, cut>>

Next ==
    \/ KeyAtEnd \/ Select \/ TypeQuery \/ PageLand \/ Scroll
    \/ HistLand \/ Rerun \/ Close
    \/ \E r \in runs : Land(r)

Spec == Init /\ [][Next]_vars

StepInOwnList == ~bad

\* A read of the repository never cuts the results shown back (the
\* search's counterpart of specs/HistoryPage.tla's NoShrink): rows the user
\* paged to, and the selection among them, stay listed.
ResultsNotCut == ~cut
====
