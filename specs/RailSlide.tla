---- MODULE RailSlide ----
\* STALE after the 0.1.18 review round (docs/design/rail-first-show.md §9,
\* "Review round 1"): the pane is no longer deferred to the slide's end
\* (`window()` makes it one frame after the press, for every tab), so the
\* `pane` variable, PaneMake and the pane half of NoStall describe the build
\* before; the slide ends at the first frame the fill is within a point of
\* its target (or AnimationEnd), not only at AnimationEnd; a close that
\* leaves the next tab at the same index begins no slide, and the aim there
\* ends it at once (the `0 -> 0` aim below no longer happens). The model
\* needs updating before it is run again; its read half (H) still holds.
\* The rail's slide and the first read held to its end (src/store.rs
\* `slide` module, `Store::shown` / `refresh_focusing_held`; src/shell/rail.rs
\* `selection()`; src/workspace.rs `Workspace::show` / `close` / `slides`;
\* src/shell/mod.rs `window()`'s pane deferral; docs/design/rail-first-show.md
\* §7.2 H and N).
\*
\* The promise (the change's own): while the fill slides to a tab just
\* pressed, a tab's first read does not land and the repository pane is not
\* made, so no long batch stops the slide (NoStall). And they are not held
\* for good: once presses stop, the slide ends, every started read lands
\* and every deferred pane is made (Settles).
\*
\* One animated value `y`. An aim (`y.timing` in `selection()`'s effect)
\* captures `slide::current()` and spawns a task that awaits the aim's
\* `AnimationEnd` and calls `slide::done(captured)`. nsh resolves an
\* AnimationEnd `true` at its end, `false` when another aim or a `y.set`
\* replaces it or its owner is gone (nsh-core element/animated.rs).
\* `done(n)` ends the running slide when `n` is the running press or 0.
\* The end task is spawned inside the effect, so nsh cancels it when the
\* effect runs again (`cleanup` runs "before the current owner runs again",
\* element/reactive.rs; `spawn` registers its cancel there, ambient.rs).
\*
\* Checked in a scratch copy (headless, probe lines in `begin`, the effect
\* and the end task): closing the shown first tab of three makes the next
\* tab take its index; the effect runs with `at` None, then aims at the
\* same index (`y.timing(0 -> 0)`), and that end resolves true after BASE:
\* the next tab's held read lands then, its pane a frame later. The fill
\* did not move, so nothing stalled, but the pane waited a slide.
\*
\* `begin`'s safety `set_timeout` lives "while the current owner lives"
\* (nsh-core element/ambient.rs): begun from the close button of the tab
\* being closed, or from the palette (shell/palette.rs) the press closes,
\* it is cancelled with that owner. Only a lost end needs it: an aim whose
\* owner goes (the fill made again, Remount; not seen, F3).
\*
\* Knobs. The code: Cancel = TRUE, Hold = TRUE, Safety = TRUE,
\* TimerRoot = FALSE, Remount = FALSE (RailSlide.cfg, passes).
\* - RailSlideRemount.cfg (the code with Remount): must exit 13; the
\*   cancelled safety leaves a held read and a deferred pane for good.
\* - RailSlideRemountRoot.cfg (TimerRoot: the timeout under the
\*   workspace's owner): passes.
\* Mutations, which must fail: Cancel = FALSE (NoStall: a replaced launch
\* aim's done(0) ends a press's slide), Hold = FALSE (NoStall: the code
\* before), Safety = FALSE with Remount (Settles).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxPress, MaxOther, MaxZoom, Cancel, Hold, Safety, TimerRoot, Remount

NoAim == [slid |-> 0, live |-> FALSE, press |-> FALSE]

VARIABLES
    running,  \* slide::State.running (0: none)
    last,     \* slide::State.last: presses so far
    aim,      \* the fill's in-flight animation: the press it captured
    ends,     \* spawned end tasks still to call done: <<captured, reached>>
    timers,   \* safety timeouts armed (`begin`) and not cancelled, by press
    read,     \* per press: the first read of the tab it showed
    pane,     \* per press: "wait" (deferred) / "made" / "none"
    others,   \* non-press aims and closes so far (bound)
    zooms,    \* zoom steps so far (bound)
    stall     \* ghost: a landing or a pane made while the fill slid to a press

vars == <<running, last, aim, ends, timers, read, pane, others, zooms, stall>>

Presses == 1..MaxPress
ReadStates == {"idle", "reading", "held", "landed"}

Init ==
    /\ running = 0 /\ last = 0
    \* The launch mount's first aim: `current()` is 0.
    /\ aim = [slid |-> 0, live |-> TRUE, press |-> FALSE]
    /\ ends = {} /\ timers = {}
    /\ read = [p \in Presses |-> "idle"]
    /\ pane = [p \in Presses |-> "none"]
    /\ others = 0 /\ zooms = 0 /\ stall = FALSE

TypeOK ==
    /\ running \in 0..MaxPress /\ last \in 0..MaxPress
    /\ aim \in [slid : 0..MaxPress, live : BOOLEAN, press : BOOLEAN]
    /\ ends \subseteq (0..MaxPress) \X BOOLEAN
    /\ timers \subseteq Presses
    /\ read \in [Presses -> ReadStates]
    /\ pane \in [Presses -> {"none", "wait", "made"}]
    /\ others \in 0..MaxOther /\ zooms \in 0..MaxZoom /\ stall \in BOOLEAN

\* The fill is moving to a pressed tab: a press's aim, or an aim that took
\* over one still moving (a re-aim mid-slide continues the slide).
Sliding == aim.live /\ aim.press

\* slide::done(n).
Done(n, r) == IF n = r \/ n = 0 THEN 0 ELSE r

\* The effect runs again: the tasks its last run spawned are cancelled
\* (Cancel); without that, the replaced aim's end resolves false and its
\* task calls done all the same.
Rerun == IF Cancel THEN {} ELSE IF aim.live THEN ends \cup {<<aim.slid, FALSE>>} ELSE ends

\* slide::begin's safety timeout for press p, `owned` by an owner that
\* outlives the press (a tab, Cmd-1, the recents task under the root) or
\* not (the closed tab's close button, a palette the press closes).
Arm(p, owned) == IF Safety /\ (owned \/ TimerRoot) THEN timers \cup {p} ELSE timers

\* Workspace::show of an unread tab at another index: `slides` ->
\* slide::begin, `active.set`; the rail's effect aims the fill (`slid =
\* current()` = this press); `window()`'s effect defers the pane (unread,
\* slide running); `Store::shown` starts the first read.
Press(owned) ==
    /\ last < MaxPress
    /\ LET p == last + 1 IN
       /\ last' = p /\ running' = p
       /\ timers' = Arm(p, owned)
       /\ ends' = Rerun
       /\ aim' = [slid |-> p, live |-> TRUE, press |-> TRUE]
       /\ pane' = [pane EXCEPT ![p] = "wait"]
       /\ read' = [read EXCEPT ![p] = "reading"]
    /\ UNCHANGED <<others, zooms, stall>>

\* Workspace::close of the shown tab from its close button; the next tab,
\* unread, takes its index. `repos.update` -> the effect runs with `at`
\* None (cancels its task); `slides` -> begin (the timer's owner, the
\* closed tab, goes); `active.set(next)` -> the effect aims at the same
\* index: the fill does not move, its end comes after BASE. Then
\* Store::shown, the pane deferred.
CloseSameIndex ==
    /\ others < MaxOther /\ last < MaxPress
    /\ others' = others + 1
    /\ LET p == last + 1 IN
       /\ last' = p /\ running' = p
       /\ timers' = Arm(p, FALSE)
       /\ ends' = IF Cancel THEN {} ELSE ends
       /\ aim' = [slid |-> p, live |-> TRUE, press |-> FALSE]
       /\ pane' = [pane EXCEPT ![p] = "wait"]
       /\ read' = [read EXCEPT ![p] = "reading"]
    /\ UNCHANGED <<zooms, stall>>

\* Workspace::close of the shown tab, the last one: `slides` begins a
\* slide (its timer's owner goes), `active` becomes None, the effect runs
\* with `at` None and returns: nothing aims. Every tab is gone: a read
\* still out is a closed tab's (`apply: false`, nothing on screen), and
\* window()'s effect, run again for None, cancels a deferred pane.
CloseLast ==
    /\ others < MaxOther /\ last < MaxPress
    /\ others' = others + 1
    /\ LET p == last + 1 IN
       /\ last' = p /\ running' = p
       /\ timers' = Arm(p, FALSE)
    /\ ends' = IF Cancel THEN {} ELSE ends
    /\ read' = [q \in Presses |-> IF read[q] = "landed" THEN "landed" ELSE "idle"]
    /\ pane' = [q \in Presses |-> IF pane[q] = "wait" THEN "none" ELSE pane[q]]
    /\ UNCHANGED <<aim, zooms, stall>>

\* selection()'s effect re-aims for a reason other than a press: a tab
\* above the shown one closed (Workspace::close, shown tab kept).
OtherAim ==
    /\ others < MaxOther
    /\ others' = others + 1
    /\ ends' = Rerun
    /\ aim' = [slid |-> running, live |-> TRUE, press |-> Sliding]
    /\ UNCHANGED <<running, last, timers, read, pane, zooms, stall>>

\* A zoom step: `y.set(to); slide::done(slide::current())`.
Zoom ==
    /\ zooms < MaxZoom
    /\ zooms' = zooms + 1
    /\ ends' = Rerun
    /\ aim' = NoAim
    /\ running' = Done(running, running)
    /\ UNCHANGED <<last, timers, read, pane, others, stall>>

\* The aim's AnimationEnd resolves true (it reached its tab).
Arrive ==
    /\ aim.live
    /\ ends' = ends \cup {<<aim.slid, TRUE>>}
    /\ aim' = NoAim
    /\ UNCHANGED <<running, last, timers, read, pane, others, zooms, stall>>

\* The aim's owner went away (nsh: it ends at once, unfinished; the task
\* spawned under it goes too).
Orphan ==
    /\ Remount /\ aim.live
    /\ aim' = NoAim
    /\ ends' = IF Cancel THEN {} ELSE ends \cup {<<aim.slid, FALSE>>}
    /\ UNCHANGED <<running, last, timers, read, pane, others, zooms, stall>>

\* The spawned task after `end.await`: `slide::done(slid)`.
EndTask(e) ==
    /\ e \in ends
    /\ ends' = ends \ {e}
    /\ running' = Done(e[1], running)
    /\ UNCHANGED <<last, aim, timers, read, pane, others, zooms, stall>>

\* begin's `set_timeout(BASE + SAFETY, done(n))`. Its 740 ms are wall
\* time, as is the slide's BASE (a stalled frame jumps, it does not
\* lengthen the slide): it fires after any slide in flight has reached its
\* tab (two re-aims at most, each BASE, stay inside it).
Timeout(p) ==
    /\ p \in timers
    /\ ~Sliding
    /\ timers' = timers \ {p}
    /\ running' = Done(p, running)
    /\ UNCHANGED <<last, aim, ends, read, pane, others, zooms, stall>>

\* The read's `blocking` returns: with `hold` and a slide running it waits
\* (`slide::ended()`); otherwise it lands now (one long batch).
ReadDone(p) ==
    /\ read[p] = "reading"
    /\ IF Hold /\ running # 0
          THEN /\ read' = [read EXCEPT ![p] = "held"] /\ UNCHANGED stall
          ELSE /\ read' = [read EXCEPT ![p] = "landed"] /\ stall' = (stall \/ Sliding)
    /\ UNCHANGED <<running, last, aim, ends, timers, pane, others, zooms>>

\* `slide::ended()` ready (running = 0 when polled): the held read lands.
HeldLand(p) ==
    /\ read[p] = "held" /\ running = 0
    /\ read' = [read EXCEPT ![p] = "landed"]
    /\ stall' = (stall \/ Sliding)
    /\ UNCHANGED <<running, last, aim, ends, timers, pane, others, zooms>>

\* window()'s deferral: `ended().await; next_frame().await; shown.set`.
\* Woken with the held read, it waits a frame more, so a held read lands
\* first. (The pane of a press no longer active is not made: modelled as
\* made, which only adds stalls.)
PaneMake(p) ==
    /\ pane[p] = "wait" /\ running = 0 /\ read[p] # "held"
    /\ pane' = [pane EXCEPT ![p] = "made"]
    /\ stall' = (stall \/ Sliding)
    /\ UNCHANGED <<running, last, aim, ends, timers, read, others, zooms>>

Next ==
    \/ \E owned \in BOOLEAN : Press(owned)
    \/ CloseSameIndex \/ CloseLast \/ OtherAim \/ Zoom \/ Arrive \/ Orphan
    \/ \E e \in ends : EndTask(e)
    \/ \E p \in Presses : Timeout(p) \/ ReadDone(p) \/ HeldLand(p) \/ PaneMake(p)

Fairness ==
    /\ WF_vars(Arrive)
    /\ \A p \in Presses : WF_vars(Timeout(p)) /\ WF_vars(ReadDone(p)) /\ WF_vars(HeldLand(p)) /\ WF_vars(PaneMake(p))
    /\ \A e \in (0..MaxPress) \X BOOLEAN : WF_vars(EndTask(e))

Spec == Init /\ [][Next]_vars /\ Fairness

NoStall == ~stall

\* (A slide with no tab, CloseLast, starts no read and defers no pane.)
Settles == <>[](\A p \in Presses : read[p] \in {"idle", "landed"} /\ pane[p] \in {"none", "made"})
====
