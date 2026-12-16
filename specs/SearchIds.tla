---- MODULE SearchIds ----
\* One search field, no scopes (0.1.17): a text search's first page lands
\* before its whole id list, and the list's end waits for that list
\* (src/store/search.rs `run_search_reading`, `land`, `land_ids`,
\* `fail_ids`, `search_page`, `Search::next`, `close_search`,
\* `rerun_search`; src/find.rs `search_first`, `Hits::all`,
\* `search_next`).
\*
\* A run starts as a new generation, stopping the older run's git and
\* clearing `want_page` and `paging` (`Start`, `Search::next`). Its first
\* page comes back whole, partial (the walks still going) or failed
\* (`FirstDone`), and lands only if the run is the newest (`Land`). A
\* partial page that showed starts `Hits::all` (`run_search_reading`), which
\* ends with the list or an error (`AllDone`); a stopped one may still have
\* read its list before the stop. `land_ids` applies the list to the shown
\* results of its generation and serves a page wanted meanwhile; `fail_ids`
\* shows the error and stops the list's end waiting. The list nearing its
\* end asks for a page (`AskPage`, `search_page`): with no id list yet it
\* only sets `want_page`.
\*
\* The promises:
\* - EndNotStuck: once no run, id list or page is in flight, the list's
\*   end is not left waiting for a page nothing will read (`want_page`).
\* - IdsOfShown: an id list is only ever applied to results of its own
\*   generation (the count and next pages are the shown query's).
\*
\* Constants: MaxGen; ReportFail (the code: an id list that fails, not
\* stopped, goes to `fail_ids`). FALSE: mutation, as 0.1.13's `sha_ids`
\* landing was written (`if let Ok(Ok(ids))`, a failure dropped).
\* CheckShown: `land_ids` applies only to results of its own generation
\* (the code). FALSE passes too: only a newer generation changes the
\* shown results, so `is_newest` already implies it (kept as a check of
\* that, not as a mutation that must fail).
\* ClearWant: `Search::next` clears `want_page` (the code); FALSE: mutation.
EXTENDS Naturals

CONSTANTS MaxGen, ReportFail, CheckShown, ClearWant

VARIABLES
    gen,      \* Search.run.generation
    open,     \* the band is open (close_search: shown None, a new generation)
    runs,     \* first reads in flight: [g, stopped, res ("" | "whole" | "partial" | "fail")]
    alls,     \* Hits::all in flight: [g, stopped, res ("" | "ok" | "err")]
    shownG,   \* the shown results' generation; 0: the history
    ids,      \* the shown results have their whole id list
    idsG,     \* the generation of the id list applied to them; 0: none
    more,     \* the shown results say more may follow
    want,     \* Run.want_page
    paging,   \* a page read in flight, of this generation; 0: none
    errLine   \* the error line shows

vars == <<gen, open, runs, alls, shownG, ids, idsG, more, want, paging, errLine>>

Init ==
    /\ gen = 0 /\ open = TRUE /\ runs = {} /\ alls = {} /\ shownG = 0
    /\ ids = FALSE /\ idsG = 0 /\ more = FALSE /\ want = FALSE /\ paging = 0 /\ errLine = FALSE

TypeOK ==
    /\ gen \in 0..MaxGen /\ open \in BOOLEAN
    /\ runs \subseteq [g : 1..MaxGen, stopped : BOOLEAN, res : {"", "whole", "partial", "fail"}]
    /\ alls \subseteq [g : 1..MaxGen, stopped : BOOLEAN, res : {"", "ok", "err"}]
    /\ shownG \in 0..MaxGen /\ ids \in BOOLEAN /\ idsG \in 0..MaxGen
    /\ more \in BOOLEAN /\ want \in BOOLEAN /\ paging \in 0..MaxGen /\ errLine \in BOOLEAN

StopAll(s) == {[x EXCEPT !.stopped = TRUE] : x \in s}

\* Store::run_search_reading (the debounce, a chip, rerun_search after a
\* read): Search::next stops the older git, clears paging and want_page.
Start ==
    /\ open /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ runs' = StopAll(runs) \cup {[g |-> gen + 1, stopped |-> FALSE, res |-> ""]}
    /\ alls' = StopAll(alls)
    /\ want' = (~ClearWant /\ want) /\ paging' = 0
    /\ UNCHANGED <<open, shownG, ids, idsG, more, errLine>>

\* close_search: a new generation, the history back.
Close ==
    /\ open /\ gen < MaxGen
    /\ gen' = gen + 1 /\ open' = FALSE
    /\ runs' = StopAll(runs) /\ alls' = StopAll(alls)
    /\ want' = FALSE /\ paging' = 0
    /\ shownG' = 0 /\ ids' = FALSE /\ idsG' = 0 /\ more' = FALSE /\ errLine' = FALSE

\* find::search_first returns (in `blocking`). A stopped run says Stopped.
FirstDone(r) ==
    /\ r \in runs /\ r.res = ""
    /\ \E res \in {"whole", "partial", "fail"} :
          runs' = (runs \ {r}) \cup {[r EXCEPT !.res = res]}
    /\ UNCHANGED <<gen, open, alls, shownG, ids, idsG, more, want, paging, errLine>>

\* Store::land, then (same task) Hits::all spawned when its page showed
\* and it is still the newest.
Land(r) ==
    /\ r \in runs /\ r.res # ""
    /\ runs' = runs \ {r}
    /\ IF r.g = gen /\ open
         THEN CASE r.res = "whole" ->
                     /\ shownG' = r.g /\ ids' = TRUE /\ idsG' = r.g /\ errLine' = FALSE
                     /\ \E m \in BOOLEAN : more' = m
                     /\ UNCHANGED alls
                [] r.res = "partial" ->
                     /\ shownG' = r.g /\ ids' = FALSE /\ idsG' = 0 /\ more' = TRUE /\ errLine' = FALSE
                     /\ alls' = alls \cup {[g |-> r.g, stopped |-> r.stopped, res |-> ""]}
                [] r.res = "fail" ->
                     \* Err(_) if stop.is_stopped() => {} ; else the error line
                     /\ errLine' = (~r.stopped \/ errLine)
                     /\ UNCHANGED <<shownG, ids, idsG, more, alls>>
         ELSE UNCHANGED <<shownG, ids, idsG, more, alls, errLine>>
    /\ UNCHANGED <<gen, open, want, paging>>

\* Hits::all returns: the list, or a walk's failure (Stopped. once stopped,
\* or a list read just before the stop).
AllDone(a) ==
    /\ a \in alls /\ a.res = ""
    /\ \E res \in {"ok", "err"} : alls' = (alls \ {a}) \cup {[a EXCEPT !.res = res]}
    /\ UNCHANGED <<gen, open, runs, shownG, ids, idsG, more, want, paging, errLine>>

\* land_ids / fail_ids, guarded by is_newest (and land_ids by the shown
\* generation).
AllLand(a) ==
    /\ a \in alls /\ a.res # ""
    /\ alls' = alls \ {a}
    /\ IF a.res = "ok" /\ a.g = gen /\ open /\ (~CheckShown \/ shownG = a.g)
         THEN /\ ids' = TRUE /\ idsG' = a.g
              /\ \E m \in BOOLEAN : more' = m
              \* want_page taken: search_page reads the next page.
              /\ IF want /\ more' THEN paging' = gen ELSE UNCHANGED paging
              /\ want' = FALSE
              /\ UNCHANGED <<shownG, errLine>>
         ELSE IF a.res = "err" /\ ~a.stopped /\ ReportFail /\ a.g = gen /\ open
         THEN /\ want' = FALSE /\ more' = FALSE /\ errLine' = TRUE
              /\ UNCHANGED <<shownG, ids, idsG, paging>>
         ELSE UNCHANGED <<shownG, ids, idsG, more, want, paging, errLine>>
    /\ UNCHANGED <<gen, open, runs>>

\* search_page: the shown generation, the newest, not paging.
AskPage ==
    /\ open /\ shownG = gen /\ gen > 0 /\ more /\ paging = 0 /\ ~want
    /\ IF ids THEN paging' = gen /\ UNCHANGED want ELSE want' = TRUE /\ UNCHANGED paging
    /\ UNCHANGED <<gen, open, runs, alls, shownG, ids, idsG, more, errLine>>

\* search_page's read lands (appended only if still the newest).
PageLand ==
    /\ paging # 0
    /\ IF paging = gen THEN \E m \in BOOLEAN : more' = m ELSE UNCHANGED more
    /\ paging' = 0
    /\ UNCHANGED <<gen, open, runs, alls, shownG, ids, idsG, want, errLine>>

Next ==
    \/ Start \/ Close \/ AskPage \/ PageLand
    \/ \E r \in runs : FirstDone(r) \/ Land(r)
    \/ \E a \in alls : AllDone(a) \/ AllLand(a)

Spec == Init /\ [][Next]_vars

Quiet == runs = {} /\ alls = {} /\ paging = 0

EndNotStuck == Quiet => ~want

IdsOfShown == ids => idsG = shownG
====
