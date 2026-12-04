---- MODULE ZoomSettle ----
\* shell::history (src/shell/history.rs): the `settling` flag that keeps a
\* zoom step from gliding the history's columns, and the `on_layout` that
\* glides them on a width jump. The same pattern (a flag set by an effect
\* on `t::z()`, cleared by a set_timeout) is `settle` in
\* ui::controls::choice (100 ms, Settings' segmented fill).
\*
\* The promise (docs/design/ui-zoom.md, section 7): a zoom step moves the
\* columns with the window, never along the `row_fit::JUMP` glide
\* (`NoGlideOnZoom`).
\*
\* Time is in frames (about 16.7 ms). Steps that interleave: a zoom step
\* (⌘=, ⌘-, ⌘0, the menu; key repeat at most one per `Gap` frames): the
\* effect sets `settling` and arms a timer `Hold` frames on; the next
\* layout of the history (some frame up to `Lat` frames after the step;
\* layouts of steps not yet laid out coalesce) sees its new width; each
\* timer fires at its time and clears `settling`. In one frame the timer
\* and the layout run in either order.
\*
\* Mode = "code": any timer clears `settling` (the code).
\* Mode = "gen": a timer clears it only if no later step armed one (a
\*   generation, a suggested fix).
\* Mode = "zoom": on_layout compares t::z() with the zoom of the width it
\*   last saw and does not glide when it moved (a suggested fix, no timer).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSteps, Gap, Lat, Hold, MaxTime, Mode

VARIABLES
    now,       \* the frame
    steps,     \* zoom steps taken
    last,      \* the frame of the last step (for Gap), or none
    settling,  \* history's `settling`
    timers,    \* the frames armed timers fire at, with their step: <<at, step>>
    due,       \* the frame by which the pending layout lands, 0 if none
    from,      \* the frame the pending layout's first step came
    zoomSeen,  \* Mode "zoom": the steps the last laid-out width was at
    glided     \* a layout caused by a zoom step glided the columns

vars == <<now, steps, last, settling, timers, due, from, zoomSeen, glided>>

None == MaxTime + 100

TypeOK ==
    /\ now \in 0..MaxTime
    /\ steps \in 0..MaxSteps
    /\ last \in 0..MaxTime \cup {None}
    /\ settling \in BOOLEAN
    /\ timers \subseteq (0..(MaxTime + Hold)) \X (1..MaxSteps)
    /\ due \in 0..(MaxTime + Lat)
    /\ from \in 0..MaxTime
    /\ zoomSeen \in 0..MaxSteps
    /\ glided \in BOOLEAN

Init ==
    /\ now = 0 /\ steps = 0 /\ last = None /\ settling = FALSE
    /\ timers = {} /\ due = 0 /\ from = 0 /\ zoomSeen = 0 /\ glided = FALSE

\* Prefs::zoom_to, then history's effect on t::z(): settling.replace(true),
\* set_timeout(150 ms) (Hold frames). The window is laid out again within
\* Lat frames.
Step ==
    /\ steps < MaxSteps
    /\ last = None \/ now >= last + Gap
    /\ steps' = steps + 1
    /\ last' = now
    /\ settling' = TRUE
    /\ timers' = timers \cup {<<now + Hold, steps + 1>>}
    /\ due' = IF due = 0 THEN now + Lat ELSE due
    /\ from' = IF due = 0 THEN now ELSE from
    /\ UNCHANGED <<now, zoomSeen, glided>>

\* The timer `set_timeout` armed fires: settling.replace(false).
Fire(t) ==
    /\ t \in timers
    /\ t[1] = now
    /\ timers' = timers \ {t}
    /\ settling' = IF Mode = "gen" /\ t[2] # steps THEN settling ELSE FALSE
    /\ UNCHANGED <<now, steps, last, due, from, zoomSeen, glided>>

\* The history's on_layout with the new width: a jump of at least
\* zf(JUMP) glides unless `settling` (Mode "zoom": unless the zoom moved
\* since the width it last saw).
Layout ==
    /\ due # 0
    /\ now > from
    /\ due' = 0
    /\ zoomSeen' = steps
    /\ glided' = (glided \/ IF Mode = "zoom" THEN zoomSeen = steps ELSE ~settling)
    /\ UNCHANGED <<now, steps, last, settling, timers, from>>

\* The next frame: no timer due now is left, no layout past its frame.
Tick ==
    /\ now < MaxTime
    /\ \A t \in timers : t[1] > now
    /\ due = 0 \/ due > now
    /\ now' = now + 1
    /\ UNCHANGED <<steps, last, settling, timers, due, from, zoomSeen, glided>>

Next == Step \/ Layout \/ Tick \/ \E t \in timers : Fire(t)

Spec == Init /\ [][Next]_vars

NoGlideOnZoom == ~glided
====
