---- MODULE SearchSeek ----
\* The search's step to a far match and the lit set across a rerun
\* (docs/design/search-highlight.md, sections 5, 7 and 9; src/store/search.rs
\* `go_to`, `read_for`, `match_landed`, `land_seek`, `land`, `land_all`,
\* `drop_stale_target`, `rerun_search`, `close_search`; src/store.rs
\* `load_upto`, `refresh_focusing_held`'s apply (which calls `rerun_search`
\* and `match_landed` only for an applied, successful read), `Loads::finish`;
\* the history row's press, `Store::select_row`, src/shell/history.rs).
\*
\* One query's matches; one far match whose row is not loaded until a read
\* with a limit past it lands (`listedFar`). The repository does not change:
\* every run of the same query finds the same matches, so a rerun has no
\* reason to unlight any of them.
\*
\* The promises:
\* - NoYank: a step's landing never replaces a selection the user made
\*   (a row pressed, a key) after the step was asked.
\* - LoadingEnds: the band reads `Loading…` only while the read it waits
\*   for (the index, the history up to the match) is still under way.
\* - LitNoShrink: while the query and the repository stay the same, a
\*   match once lit stays lit: a rerun never lights a part of the list in
\*   the whole list's place.
\*
\* The code is GuardUser = KeepFull = DropClears = FailSettles = TRUE
\* (`Search::drop_target` from `select` / `select_stash_row` / `select_stash`
\* / `wait_for_page` / `select_and_reveal`; `land` keeping a complete `Lit`
\* of the same query; `drop_stale_target` clearing `loading`;
\* `Store::let_go_if_idle` after every applied or dropped read).
\* The *AsWritten*.cfg files are the mutations: the code before these fixes.
\* - GuardUser: a selection by the user lets the waiting step go.
\* - FailSettles: a read that fails or is dropped also lets a step go that
\*   waits on it when nothing else is in flight.
\* - DropClears: drop_stale_target (a new query's ids landing) clears
\*   `Search.loading` with the step it lets go, as match_landed does.
\* - KeepFull: a rerun's first ids do not replace a whole list of the same
\*   query; the whole list stays until the rerun's whole list lands.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxGen, MaxQ, MaxSteps, MaxLoads, GuardUser, FailSettles, KeepFull, DropClears

NoT == [s |-> 0, q |-> 0, st |-> "none"]

VARIABLES
    gen,        \* Search.run.generation
    runs,       \* runs in flight: [g, q, ph] ph "first" (Hits::first) or "all" (Hits::all)
    qv,         \* the query in the field (a version; 0 none typed)
    open,       \* the band is open
    litq,       \* the query whose matches are lit (0 none)
    full,       \* the lit ids are the whole list (Lit.complete)
    loads,      \* history reads in flight: [n, far] (far: its limit reaches the far row)
    started,    \* Loads.started
    applied,    \* Loads.applied
    limitFar,   \* Loads.limit reaches the far row
    listedFar,  \* the far row is listed
    target,     \* Run.target: [s, q, st] st "index" (read_for's ensure) or "loading" (load_upto's read)
    nstep,      \* Run.step
    timer,      \* read_for's REVEAL_DELAY timer, for step `timer` (0 none)
    loadingShown, \* Search.loading: the count reads Loading…
    userAfter,  \* the user selected a row after the waiting step was asked
    yank,       \* a step landed over the user's later selection
    shrink      \* a whole lit list of a query was replaced by a part of it

vars == <<gen, runs, qv, open, litq, full, loads, started, applied, limitFar, listedFar,
          target, nstep, timer, loadingShown, userAfter, yank, shrink>>

Init ==
    /\ gen = 0 /\ runs = {} /\ qv = 0 /\ open = FALSE /\ litq = 0 /\ full = FALSE
    /\ loads = {} /\ started = 0 /\ applied = 0 /\ limitFar = FALSE /\ listedFar = FALSE
    /\ target = NoT /\ nstep = 0 /\ timer = 0 /\ loadingShown = FALSE
    /\ userAfter = FALSE /\ yank = FALSE /\ shrink = FALSE

TypeOK ==
    /\ gen \in 0..MaxGen /\ qv \in 0..MaxQ /\ litq \in 0..MaxQ
    /\ runs \subseteq [g : 1..MaxGen, q : 1..MaxQ, ph : {"first", "all"}]
    /\ open \in BOOLEAN /\ full \in BOOLEAN
    /\ loads \subseteq [n : 1..MaxLoads, far : BOOLEAN]
    /\ started \in 0..MaxLoads /\ applied \in 0..MaxLoads
    /\ limitFar \in BOOLEAN /\ listedFar \in BOOLEAN
    /\ target \in [s : 0..MaxSteps, q : 0..MaxQ, st : {"none", "index", "loading"}]
    /\ nstep \in 0..MaxSteps /\ timer \in 0..MaxSteps
    /\ loadingShown \in BOOLEAN /\ userAfter \in BOOLEAN /\ yank \in BOOLEAN /\ shrink \in BOOLEAN

HasT == target.st # "none"

\* A new run of the field's query (run_search_settling: Search::next).
StartRun(q) ==
    /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ runs' = runs \cup {[g |-> gen + 1, q |-> q, ph |-> "first"]}

\* set_search_text + the debounce firing (run_search): a new query.
Type ==
    /\ qv < MaxQ
    /\ qv' = qv + 1 /\ open' = TRUE
    /\ StartRun(qv + 1)
    /\ UNCHANGED <<litq, full, loads, started, applied, limitFar, listedFar, target, nstep,
                   timer, loadingShown, userAfter, yank, shrink>>

\* The run's first ids land (`land`), complete or not; only the newest's.
\* drop_stale_target lets a step of another query go.
RunFirst(r) ==
    /\ r \in runs /\ r.ph = "first"
    /\ \E complete \in BOOLEAN :
        /\ runs' = (runs \ {r}) \cup (IF complete THEN {} ELSE {[r EXCEPT !.ph = "all"]})
        /\ IF open /\ r.g = gen
              THEN LET keep == KeepFull /\ full /\ litq = r.q
                       nf == complete \/ keep
                   IN /\ litq' = r.q /\ full' = nf
                      /\ shrink' = (shrink \/ (full /\ litq = r.q /\ ~nf))
                      /\ target' = IF HasT /\ target.q # r.q THEN NoT ELSE target
                      /\ loadingShown' = IF DropClears /\ HasT /\ target.q # r.q THEN FALSE ELSE loadingShown
              ELSE UNCHANGED <<litq, full, shrink, target, loadingShown>>
    /\ UNCHANGED <<gen, qv, open, loads, started, applied, limitFar, listedFar, nstep, timer,
                   userAfter, yank>>

\* `land_all`: the whole list, if still the newest run's.
RunAll(r) ==
    /\ r \in runs /\ r.ph = "all"
    /\ runs' = runs \ {r}
    /\ full' = IF open /\ r.g = gen /\ litq = r.q THEN TRUE ELSE full
    /\ UNCHANGED <<gen, qv, open, litq, loads, started, applied, limitFar, listedFar, target,
                   nstep, timer, loadingShown, userAfter, yank, shrink>>

\* `step_match` -> `go_to` to the far match (row not listed): the newest
\* step, read_for starts the index's ensure. With the row listed it lands
\* at once (land_seek), selecting it.
Step ==
    /\ open /\ litq > 0 /\ nstep < MaxSteps
    /\ nstep' = nstep + 1
    /\ loadingShown' = FALSE
    /\ userAfter' = FALSE
    /\ IF listedFar
          THEN target' = NoT
          ELSE target' = [s |-> nstep + 1, q |-> litq, st |-> "index"]
    /\ UNCHANGED <<gen, runs, qv, open, litq, full, loads, started, applied, limitFar, listedFar,
                   timer, yank, shrink>>

\* read_for after `shas.ensure`: the step is still the newest; the index
\* failed or lacks the id (target let go), or `load_upto` reads up to it.
IndexDone ==
    /\ target.st = "index"
    /\ \E ok \in BOOLEAN :
        IF ~ok
           THEN /\ target' = NoT
                /\ UNCHANGED <<loads, started, limitFar, timer>>
           ELSE IF limitFar
                THEN \* load_upto: the limit is there already; a read in flight?
                     IF loads # {}
                        THEN /\ target' = [target EXCEPT !.st = "loading"] /\ timer' = target.s
                             /\ UNCHANGED <<loads, started, limitFar>>
                        ELSE /\ target' = NoT
                             /\ UNCHANGED <<loads, started, limitFar, timer>>
                ELSE /\ started < MaxLoads
                     /\ limitFar' = TRUE
                     /\ started' = started + 1
                     /\ loads' = loads \cup {[n |-> started + 1, far |-> TRUE]}
                     /\ target' = [target EXCEPT !.st = "loading"] /\ timer' = target.s
    /\ UNCHANGED <<gen, runs, qv, open, litq, full, applied, listedFar, nstep, loadingShown,
                   userAfter, yank, shrink>>

\* read_for's timer after REVEAL_DELAY: Loading… if the step still waits.
Timer ==
    /\ timer > 0
    /\ timer' = 0
    /\ loadingShown' = (loadingShown \/ (HasT /\ target.s = timer))
    /\ UNCHANGED <<gen, runs, qv, open, litq, full, loads, started, applied, limitFar, listedFar,
                   target, nstep, userAfter, yank, shrink>>

\* Store::refresh_as from anywhere else (the watcher, load_more paging):
\* the read takes the limit as it starts.
Refresh ==
    /\ started < MaxLoads
    /\ started' = started + 1
    /\ loads' = loads \cup {[n |-> started + 1, far |-> limitFar]}
    /\ UNCHANGED <<gen, runs, qv, open, litq, full, applied, limitFar, listedFar, target, nstep,
                   timer, loadingShown, userAfter, yank, shrink>>

\* The step lets go when nothing that could bring its row is in flight.
LetGo(rest) ==
    IF HasT /\ target.st = "loading" /\ rest = {}
       THEN target' = NoT /\ loadingShown' = FALSE
       ELSE UNCHANGED <<target, loadingShown>>

\* refresh_focusing_held's end: Loads::finish; an applied good read sets the
\* snapshot, then rerun_search (a new run of the field's query while the
\* band is open) and match_landed. A failed or dropped read calls neither.
LoadEnd(l) ==
    /\ l \in loads
    /\ \E ok \in BOOLEAN :
        LET apply == l.n > applied
            rest == loads \ {l}
            nowFar == listedFar \/ l.far
        IN
        /\ loads' = rest
        /\ applied' = IF apply THEN l.n ELSE applied
        /\ IF apply /\ ok
              THEN /\ listedFar' = nowFar
                   /\ IF open /\ qv > 0 /\ gen < MaxGen
                         THEN StartRun(qv)
                         ELSE UNCHANGED <<gen, runs>>
                   \* match_landed -> land_seek
                   /\ IF HasT /\ nowFar
                         THEN /\ target' = NoT /\ loadingShown' = FALSE
                              /\ yank' = (yank \/ (userAfter /\ target.q = litq /\ open))
                         ELSE /\ LetGo(rest) /\ UNCHANGED yank
              ELSE /\ UNCHANGED <<listedFar, gen, runs, yank>>
                   /\ IF FailSettles THEN LetGo(rest) ELSE UNCHANGED <<target, loadingShown>>
    /\ UNCHANGED <<qv, open, litq, full, started, limitFar, nstep, timer, userAfter, shrink>>

\* The user presses a row or steps with a key (select_row / step_selection):
\* the selection is theirs. With GuardUser the waiting step is let go.
UserSelect ==
    /\ userAfter' = HasT
    /\ IF GuardUser
          THEN target' = NoT /\ loadingShown' = FALSE
          ELSE UNCHANGED <<target, loadingShown>>
    /\ UNCHANGED <<gen, runs, qv, open, litq, full, loads, started, applied, limitFar, listedFar,
                   nstep, timer, yank, shrink>>

\* wait_for_page / select_and_reveal's pending_reveal: the user's key step
\* or press waits for a page, so `select` is not called yet; the selection is
\* still theirs. With GuardUser the waiting step is let go (`drop_target`).
UserDeferred ==
    /\ userAfter' = HasT
    /\ IF GuardUser
          THEN target' = NoT /\ loadingShown' = FALSE
          ELSE UNCHANGED <<target, loadingShown>>
    /\ UNCHANGED <<gen, runs, qv, open, litq, full, loads, started, applied, limitFar, listedFar,
                   nstep, timer, yank, shrink>>

\* close_search: a new generation, nothing lit, the step let go.
Close ==
    /\ open /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ open' = FALSE /\ litq' = 0 /\ full' = FALSE /\ qv' = qv
    /\ target' = NoT /\ loadingShown' = FALSE
    /\ UNCHANGED <<runs, loads, started, applied, limitFar, listedFar, nstep, timer, userAfter,
                   yank, shrink>>

Next ==
    \/ Type \/ Step \/ IndexDone \/ Timer \/ Refresh \/ UserSelect \/ UserDeferred \/ Close
    \/ \E r \in runs : RunFirst(r) \/ RunAll(r)
    \/ \E l \in loads : LoadEnd(l)

Spec == Init /\ [][Next]_vars

NoYank == ~yank
LoadingEnds == loadingShown => (HasT /\ (loads # {} \/ target.st = "index"))
LitNoShrink == ~shrink
====
