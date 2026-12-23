---- MODULE HistorySearch ----
\* The history search's cancellation and ordering, against the repository's
\* reads (a refresh, the watcher) and the steps to a match
\* (docs/design/search-highlight.md, sections 5 and 9; src/store/search.rs
\* `Store::set_search_text`, `run_search`, `land`, `land_all`, `go_to`,
\* `read_for`, `match_landed`, `land_seek`, `rerun_search`, `close_search`,
\* `Search.run`; src/store.rs `refresh_focusing`'s apply, which calls
\* `rerun_search` and `match_landed`, and `load_upto`, which reads the
\* history up to a far match in one read; src/find.rs `Hits`;
\* tests/search.rs, tests/search_typing.rs).
\*
\* A search no longer replaces the history: it lights the commits it
\* matches (`lit`, the generation whose matches are lit, 0 for none) in the
\* whole list. A keystroke arms the debounce (`Type`); when it fires a run
\* starts with a new generation (`Fire`), and the older runs' git is stopped
\* (`Kill`). A run finishes in any order (`Finish`): its ids are lit only if
\* its generation is still the newest, checked as they are lit (`Guarded`).
\* A stopped git may still have read its ids before the stop: it is the
\* generation check, not the stop, that keeps them off the screen. A read
\* of the repository lands at any time (`LoadLand`): while the band is open
\* the lit matches stay and a rerun starts as a new generation
\* (`RefreshKeeps`). Esc with text clears the query and lights nothing
\* (`Clear`); closing the band stops the run and unlights everything
\* (`Close`).
\*
\* A step to a match (`Seek`) names a match of the query lit now (`q`) and
\* is the newest step. If its row is not loaded, the history reads up to it
\* (`load_upto`); the step lands, scrolling and selecting, when its row is
\* there (`SeekLand`) only if it is still the newest step, of the query
\* still lit, with the band open (`SeekGuard`). Several steps may be in
\* flight (a held key, a far match's read); `qv` is the version of the
\* query in the field and `litq` the version of the query lit.
\*
\* The promises:
\* - NewestLands: with no run in flight and no debounce armed, the matches
\*   lit are the last query's.
\* - NoStaleLand: no run's matches are lit over a newer run's.
\* - LitSurvivesRefresh: once matches are lit, a repository read never
\*   unlights them while the band is open (the old set stays until the
\*   rerun lands).
\* - NoStaleSeek: no step lands that is not the newest, or whose query is
\*   no longer the one lit, or after the band closed.
\* - ClosedUnlit: a closed band lights nothing.
\* - BoundedRunning: at most one run is not being stopped (the newest).
\*
\* Guarded, RefreshKeeps, SeekGuard and Kill all TRUE is the code. The
\* mutations, each of which must fail (exit 12):
\* - Guarded = FALSE (HistorySearchNoGen.cfg): whatever finishes is lit.
\* - RefreshKeeps = FALSE (HistorySearchRefreshUnlights.cfg): a read that
\*   lands unlights the matches.
\* - SeekGuard = FALSE (HistorySearchStaleSeek.cfg): a step lands whatever
\*   has happened since it was asked.
\* - Kill = FALSE (HistorySearchNoKill.cfg): superseded runs go on.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxGen, MaxLoads, Guarded, RefreshKeeps, SeekGuard, Kill

VARIABLES
    gen,        \* Search.run.generation: the newest run's
    armed,      \* a keystroke's debounce is waiting
    running,    \* the runs in flight: [g |-> generation, q |-> query version, killed |-> stopped]
    lit,        \* the generation whose matches are lit; 0: none
    litq,       \* the version of the query lit
    qv,         \* the version of the query in the field
    open,       \* the band is open with a query typed
    ever,       \* matches have been lit since the band last opened or cleared
    loads,      \* the repository reads in flight
    seeks,      \* the steps in flight: [s |-> step, q |-> query version lit when asked]
    nstep,      \* Search.run.step: the newest step
    stale,      \* a run's matches were lit over a newer run's
    seekBad     \* a step landed that should not have

vars == <<gen, armed, running, lit, litq, qv, open, ever, loads, seeks, nstep, stale, seekBad>>

Init ==
    /\ gen = 0 /\ armed = FALSE /\ running = {} /\ lit = 0 /\ litq = 0 /\ qv = 0
    /\ open = FALSE /\ ever = FALSE /\ loads = 0 /\ seeks = {} /\ nstep = 0
    /\ stale = FALSE /\ seekBad = FALSE

TypeOK ==
    /\ gen \in 0..MaxGen /\ armed \in BOOLEAN
    /\ running \subseteq [g : 1..MaxGen, q : 0..MaxGen, killed : BOOLEAN]
    /\ lit \in 0..MaxGen /\ litq \in 0..MaxGen /\ qv \in 0..MaxGen
    /\ open \in BOOLEAN /\ ever \in BOOLEAN /\ loads \in 0..MaxLoads
    /\ seeks \subseteq [s : 1..MaxGen, q : 0..MaxGen] /\ nstep \in 0..MaxGen
    /\ stale \in BOOLEAN /\ seekBad \in BOOLEAN

\* The older runs, stopped (Kill) or left going.
Stopped(rs) == IF Kill THEN {[r EXCEPT !.killed = TRUE] : r \in rs} ELSE rs

\* A new generation runs (the debounce firing, a rerun after a read).
Start ==
    /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ running' = Stopped(running) \cup {[g |-> gen + 1, q |-> qv, killed |-> FALSE]}

\* Store::set_search_text: a keystroke (re)arms the debounce, a new query.
Type ==
    /\ gen < MaxGen /\ qv < MaxGen
    /\ armed' = TRUE /\ open' = TRUE /\ qv' = qv + 1
    /\ UNCHANGED <<gen, running, lit, litq, ever, loads, seeks, nstep, stale, seekBad>>

\* The debounce fires: Store::run_search.
Fire ==
    /\ armed
    /\ Start
    /\ armed' = FALSE
    /\ UNCHANGED <<lit, litq, qv, open, ever, loads, seeks, nstep, stale, seekBad>>

\* Store::land, land_all: the run's ids, lit only if it is the newest's.
Finish(r) ==
    /\ r \in running
    /\ running' = running \ {r}
    /\ IF open /\ (~Guarded \/ r.g = gen)
          THEN /\ lit' = r.g /\ litq' = r.q /\ ever' = TRUE
               /\ stale' = (stale \/ r.g < lit)
          ELSE UNCHANGED <<lit, litq, ever, stale>>
    /\ UNCHANGED <<gen, armed, qv, open, loads, seeks, nstep, seekBad>>

\* Store::refresh (any starter): a read of the repository starts.
Refresh ==
    /\ loads < MaxLoads
    /\ loads' = loads + 1
    /\ UNCHANGED <<gen, armed, running, lit, litq, qv, open, ever, seeks, nstep, stale, seekBad>>

\* A read lands (refresh_focusing's apply, rerun_search): the matches stay
\* and the same query runs again, or, in the mutation, nothing is lit.
LoadLand ==
    /\ loads > 0
    /\ loads' = loads - 1
    /\ IF ~open
          THEN UNCHANGED <<gen, running, lit>>
          ELSE IF RefreshKeeps
               THEN IF gen < MaxGen THEN Start /\ UNCHANGED lit ELSE UNCHANGED <<gen, running, lit>>
               ELSE /\ lit' = 0 /\ UNCHANGED <<gen, running>>
    /\ UNCHANGED <<armed, litq, qv, open, ever, seeks, nstep, stale, seekBad>>

\* Store::go_to: a step to a match of the query lit, now the newest step;
\* its row is loaded or read for (load_upto), and lands in SeekLand.
Seek ==
    /\ open /\ lit > 0 /\ nstep < MaxGen
    /\ nstep' = nstep + 1
    /\ seeks' = seeks \cup {[s |-> nstep + 1, q |-> litq]}
    /\ UNCHANGED <<gen, armed, running, lit, litq, qv, open, ever, loads, stale, seekBad>>

\* Store::land_seek: the step's row is listed; it scrolls and selects only
\* if it is still the newest step, of the query lit, with the band open.
SeekLand(t) ==
    /\ t \in seeks
    /\ seeks' = seeks \ {t}
    /\ IF ~SeekGuard \/ (t.s = nstep /\ t.q = litq /\ open /\ lit > 0)
          THEN seekBad' = (seekBad \/ t.s # nstep \/ t.q # litq \/ ~open \/ lit = 0)
          ELSE UNCHANGED seekBad
    /\ UNCHANGED <<gen, armed, running, lit, litq, qv, open, ever, loads, nstep, stale>>

\* Esc with text (set_search_text of ""): the query is empty, nothing is lit,
\* the band stays open; a step waiting for its row is dropped with it.
Clear ==
    /\ open /\ qv < MaxGen /\ gen < MaxGen
    /\ gen' = gen + 1 /\ qv' = qv + 1
    /\ running' = Stopped(running)
    /\ armed' = FALSE /\ lit' = 0 /\ ever' = FALSE
    /\ UNCHANGED <<litq, open, loads, seeks, nstep, stale, seekBad>>

\* Store::close_search: a new generation stops the run; nothing is lit.
Close ==
    /\ open
    /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ running' = Stopped(running)
    /\ armed' = FALSE /\ open' = FALSE /\ ever' = FALSE /\ lit' = 0
    /\ UNCHANGED <<litq, qv, loads, seeks, nstep, stale, seekBad>>

Next ==
    \/ Type \/ Fire \/ Refresh \/ LoadLand \/ Seek \/ Clear \/ Close
    \/ \E r \in running : Finish(r)
    \/ \E t \in seeks : SeekLand(t)

Spec == Init /\ [][Next]_vars

\* With nothing in flight and no debounce armed, the last query's matches
\* are the ones lit.
NewestLands == (open /\ ever /\ running = {} /\ ~armed) => lit = gen
NoStaleLand == ~stale
LitSurvivesRefresh == (open /\ ever) => lit > 0
NoStaleSeek == ~seekBad
ClosedUnlit == ~open => lit = 0
BoundedRunning == Cardinality({r \in running : ~r.killed}) <= 1
====
