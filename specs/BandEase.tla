---- MODULE BandEase ----
\* One history row's band colour transition across layouts and selections
\* (docs/design/branch-lead-lane.md section 10; src/shell/history.rs
\* `row_band`: `seen`, `at`, the `duration` closure, `.bg`; src/store.rs
\* `Weaving.laid`, bumped each time the `rows` memo runs, read by
\* `Store::layouts`; nsh-core `StyleRefinement::resolved`, which reads
\* every bound part of the style in one computation).
\*
\* The band's style is one computation over its bound parts: it runs again
\* when any of them changes (`at`, `selected`, `fit`, the zoom), and every
\* run calls the `duration` closure, which compares `seen` with `laid` and
\* stores `laid` in `seen`. A colour change takes the duration of the run
\* that made it.
\*
\* Steps:
\* - LayoutMoves: the `rows` memo runs (a lead change, a page, a refresh)
\*   and this row's lane or ink changes: `at` changes, the style runs.
\* - LayoutKeeps: the `rows` memo runs and this row's `RowInfo` is equal:
\*   `info` and `at` keep their value, the style does not run.
\* - Select: the row is selected or let go (a history press, an arrow key,
\*   a sidebar press whose lead is unchanged): `selected` changes, the
\*   style runs.
\*
\* Promise (EaseRule, section 10): a band colour the layout changed does
\* not ease (0); one only the selection changed eases (FAST), as before.
\*
\* Fix = FALSE is the code (BandEaseAsWritten.cfg: must exit 12).
\* Fix = TRUE is a suggested fix (BandEase.cfg: passes): the closure
\* returns 0 only in a run where `at` itself changed and `laid` moved
\* since the last run (it keeps the last `at` beside `seen`).
EXTENDS Integers

CONSTANTS Fix, MaxLaid, FAST

VARIABLES
    laid,    \* Weaving.laid
    seen,    \* row_band's `seen`
    at,      \* the band's lane colour, from `at` (0 or 1 here)
    lastAt,  \* (fix) the `at` of the last style run
    sel,     \* `selected`
    dur,     \* the duration the last colour change took
    cause    \* ghost: what changed the colour in the last run

vars == <<laid, seen, at, lastAt, sel, dur, cause>>

Init ==
    /\ laid = 0 /\ seen = 0 /\ at = 0 /\ lastAt = 0 /\ sel = FALSE
    /\ dur = FAST /\ cause = "none"

TypeOK ==
    /\ laid \in 0..MaxLaid /\ seen \in 0..MaxLaid
    /\ at \in {0, 1} /\ lastAt \in {0, 1} /\ sel \in BOOLEAN
    /\ dur \in {0, FAST} /\ cause \in {"none", "layout", "select", "both"}

\* The style's run: the `duration` closure with `at'` and `laid'`.
Duration(newAt, newLaid) ==
    IF Fix
    THEN IF newAt # lastAt /\ seen # newLaid THEN 0 ELSE FAST
    ELSE IF seen = newLaid THEN FAST ELSE 0

Run(newAt, newLaid) ==
    /\ dur' = Duration(newAt, newLaid)
    /\ seen' = newLaid
    /\ lastAt' = newAt

\* The rows memo reruns; this row's ink or lane changes.
LayoutMoves ==
    /\ laid < MaxLaid
    /\ laid' = laid + 1
    /\ at' = 1 - at
    /\ Run(1 - at, laid + 1)
    /\ cause' = "layout"
    /\ UNCHANGED sel

\* The rows memo reruns; this row's RowInfo is equal: no style run.
LayoutKeeps ==
    /\ laid < MaxLaid
    /\ laid' = laid + 1
    /\ UNCHANGED <<seen, at, lastAt, sel, dur, cause>>

\* select_row / step_selection / select_and_reveal: `selected` flips.
Select ==
    /\ sel' = ~sel
    /\ Run(at, laid)
    /\ cause' = "select"
    /\ UNCHANGED <<laid, at>>

\* Store::select_branch on this row's tip with a new lead: both in one batch.
Both ==
    /\ laid < MaxLaid
    /\ laid' = laid + 1
    /\ at' = 1 - at
    /\ sel' = ~sel
    /\ Run(1 - at, laid + 1)
    /\ cause' = "both"

Next == LayoutMoves \/ LayoutKeeps \/ Select \/ Both

Spec == Init /\ [][Next]_vars

EaseRule ==
    /\ cause = "select" => dur = FAST
    /\ cause = "layout" => dur = 0
====
