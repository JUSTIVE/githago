---- MODULE BusyGlyph ----
\* ui::controls::busy_icon_button (src/ui/controls.rs): the toolbar's
\* Refresh glyph, which turns while Store.loading is true.
\*
\* The promise: while `busy` (Store.loading) holds, the glyph is turning
\* (no settle task stops it mid-load), and once `busy` is false and the
\* settle tasks are done, it rests (nothing left animating).
\*
\* Steps that interleave: `busy` flipping (its effect runs in the same
\* commit), and each settle task the effect spawns, which awaits
\* `angle.value()`, then may await `angle.timing(..)`, then may
\* `angle.set(0.0)`. A new animation on `angle` replaces the one running
\* (AnimationEnd false); `set` stops it.
\*
\* ReduceMotion is constant here: switching it while the glyph turns is
\* left out.
\*
\* Checked = TRUE is the code. Checked = FALSE is a mutation that drops the
\* `!busy()` test before the settle's `angle.timing` (BusyGlyphUnchecked.cfg):
\* a settle task from an earlier load's end that resumes after the next load
\* started replaces the spin. It must fail.
EXTENDS Naturals, FiniteSets

CONSTANTS Tasks, ReduceMotion, Checked

VARIABLES
    busy,      \* Store.loading, as busy() reads it
    spinning,  \* the looped `spin` animation runs on `angle`
    settling,  \* a settle's `angle.timing(180, ..)` runs on `angle`
    phase,     \* per settle task: "idle" (not spawned or done), "value",
               \* "timing" (awaiting its timing's end), "tail"
    timer,     \* the task whose timing is the one running on `angle`, or 0
    tilted     \* `angle` may be off rest (0 or 180): a spin or settle moved it

vars == <<busy, spinning, settling, phase, timer, tilted>>

Init ==
    /\ busy = FALSE /\ spinning = FALSE /\ settling = FALSE
    /\ phase = [t \in Tasks |-> "idle"] /\ timer = 0 /\ tilted = FALSE

\* A timing replaced or stopped: its task's await ends.
EndTiming(p) == [t \in Tasks |-> IF p[t] = "timing" THEN "tail" ELSE p[t]]

\* Store.loading goes true; the effect: angle.set(0.0) (stops any
\* animation), spin.start() (or, under reduced motion, the else branch).
BusyOn ==
    /\ ~busy
    /\ busy' = TRUE
    /\ IF ~ReduceMotion
          THEN /\ spinning' = TRUE /\ settling' = FALSE
               /\ phase' = EndTiming(phase) /\ timer' = 0 /\ tilted' = TRUE
          ELSE \* else branch: spin.stop(), spawn a settle task
               \E t \in Tasks :
                   /\ phase[t] = "idle"
                   /\ spinning' = FALSE
                   /\ phase' = [phase EXCEPT ![t] = "value"]
                   /\ UNCHANGED <<settling, timer, tilted>>

\* Store.loading goes false; the effect: spin.stop(), spawn a settle task.
BusyOff ==
    /\ busy
    /\ \E t \in Tasks :
         /\ phase[t] = "idle"
         /\ busy' = FALSE
         /\ spinning' = FALSE
         /\ phase' = [phase EXCEPT ![t] = "value"]
         /\ UNCHANGED <<settling, timer, tilted>>

\* The settle task resumes from `angle.value().await`: if the angle is
\* off rest (it may be, if `tilted`) and `!busy()`, `angle.timing(180, ..)`
\* replaces whatever runs on `angle`.
Resume(t) ==
    /\ phase[t] = "value"
    /\ \E offRest \in (IF tilted THEN BOOLEAN ELSE {FALSE}) :
         IF offRest /\ (~Checked \/ ~busy)
            THEN /\ spinning' = FALSE /\ settling' = TRUE
                 /\ phase' = [EndTiming(phase) EXCEPT ![t] = "timing"]
                 /\ timer' = t
            ELSE /\ phase' = [phase EXCEPT ![t] = "tail"]
                 /\ UNCHANGED <<spinning, settling, timer>>
    /\ UNCHANGED <<busy, tilted>>

\* The settle's timing reaches 180.
TimingDone ==
    /\ settling
    /\ settling' = FALSE
    /\ phase' = EndTiming(phase)
    /\ timer' = 0
    /\ tilted' = spinning
    /\ UNCHANGED <<busy, spinning>>

\* The task's tail: `if !busy() || reduce_motion() { angle.set(0.0) }`.
Tail(t) ==
    /\ phase[t] = "tail"
    /\ IF ~busy \/ ReduceMotion
          THEN /\ spinning' = FALSE /\ settling' = FALSE
               /\ timer' = 0 /\ tilted' = FALSE
               \* set stops a running timing: its task's await ends too
               /\ phase' = [EndTiming(phase) EXCEPT ![t] = "idle"]
          ELSE /\ phase' = [phase EXCEPT ![t] = "idle"]
               /\ UNCHANGED <<spinning, settling, timer, tilted>>
    /\ UNCHANGED busy

Next ==
    \/ BusyOn \/ BusyOff \/ TimingDone
    \/ \E t \in Tasks : Resume(t) \/ Tail(t)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ busy \in BOOLEAN /\ spinning \in BOOLEAN /\ settling \in BOOLEAN
    /\ phase \in [Tasks -> {"idle", "value", "timing", "tail"}]
    /\ timer \in Tasks \cup {0}
    /\ tilted \in BOOLEAN

\* While loading, the glyph turns (under reduced motion: never turns).
TurnsWhileBusy == busy => (spinning = ~ReduceMotion /\ ~settling)

\* Not loading and every settle task done: the glyph rests.
RestsWhenIdle ==
    (~busy /\ \A t \in Tasks : phase[t] = "idle") => (~spinning /\ ~settling)
====
