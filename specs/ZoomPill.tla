---- MODULE ZoomPill ----
\* shell::zoom_indicator (src/shell/mod.rs), fed by Prefs::zoom_to
\* (src/prefs.rs): the pill that says the new percentage after a zoom step
\* (docs/design/ui-zoom.md, section 3.2).
\*
\* The promise: while the newest step's hold (INDICATOR_HOLD) is running,
\* the pill is on screen at rest or entering, never fading or gone
\* (`ShownDuringHold`); once every hold, fade and animation is over, the
\* pill is unmounted, not left at opacity 0 or at rest (`GoneWhenQuiet`);
\* it is not shown before the first step (`NotAtLaunch`).
\*
\* Steps that interleave, on the engine thread: a zoom step (the key, the
\* menu, Settings: `zoom_to` bumps `prefs.zoomed`, the effect runs), each
\* step's `set_timeout(INDICATOR_HOLD)` firing, the exit animation ending,
\* the spawned task after `end.await` resuming, the enter animation ending.
\* `m.reset()` in a later step stops a running exit; its `end` then
\* resolves and the task resumes (in any order with later steps).
\*
\* Checked = TRUE is the code (the timeout compares `step` with `mine`).
\* FadeChecked = TRUE is the code (the task after the fade compares too).
\* Either FALSE is a mutation that must fail.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSteps, ReduceMotion, Checked, FadeChecked

VARIABLES
    zoomed,   \* prefs.zoomed: steps taken
    step,     \* the effect's `step` (the newest step's `mine`)
    shown,    \* `shown`: the pill is mounted
    anim,     \* motion `m`: "rest", "enter", "exit" (running), "faded" (exit ended, opacity 0)
    holds,    \* `mine`s whose set_timeout has not fired yet
    fades     \* `mine`s whose spawned task awaits `end`

vars == <<zoomed, step, shown, anim, holds, fades>>

Steps == 1..MaxSteps

TypeOK ==
    /\ zoomed \in 0..MaxSteps
    /\ step \in 0..MaxSteps
    /\ shown \in BOOLEAN
    /\ anim \in {"rest", "enter", "exit", "faded"}
    /\ holds \subseteq Steps
    /\ fades \subseteq Steps

Init ==
    /\ zoomed = 0 /\ step = 0 /\ shown = FALSE /\ anim = "rest"
    /\ holds = {} /\ fades = {}

\* Prefs::zoom_to (batch: settings, zoomed += 1), then zoom_indicator's
\* effect: step += 1 (mine), m.reset(), play the entrance if not mounted
\* (and motion is on), shown.set(true), set_timeout(INDICATOR_HOLD).
Step ==
    /\ zoomed < MaxSteps
    /\ zoomed' = zoomed + 1
    /\ step' = step + 1
    /\ anim' = IF ~shown /\ ~ReduceMotion THEN "enter" ELSE "rest"
    /\ shown' = TRUE
    /\ holds' = holds \cup {step + 1}
    /\ UNCHANGED fades

\* The enter animation (motion::FAST) ends.
EnterEnd ==
    /\ anim = "enter"
    /\ anim' = "rest"
    /\ UNCHANGED <<zoomed, step, shown, holds, fades>>

\* set_timeout(INDICATOR_HOLD) for `mine` fires: `step != mine` returns;
\* under reduced motion shown.set(false); else m.play(exit) and spawn the
\* task that awaits its end.
HoldEnd(k) ==
    /\ k \in holds
    /\ holds' = holds \ {k}
    /\ IF Checked /\ step # k
          THEN UNCHANGED <<shown, anim, fades>>
          ELSE IF ReduceMotion
                  THEN /\ shown' = FALSE
                       /\ UNCHANGED <<anim, fades>>
                  ELSE /\ anim' = "exit"
                       /\ fades' = fades \cup {k}
                       /\ UNCHANGED shown
    /\ UNCHANGED <<zoomed, step>>

\* The exit animation runs to its end: opacity 0, still mounted.
ExitEnd ==
    /\ anim = "exit"
    /\ anim' = "faded"
    /\ UNCHANGED <<zoomed, step, shown, holds, fades>>

\* The task after `end.await` (the exit ended, or a later step's reset
\* stopped it): `step == mine` hides the pill.
FadeDone(k) ==
    /\ k \in fades
    /\ ~(anim = "exit" /\ step = k)   \* its exit is over or was reset
    /\ fades' = fades \ {k}
    /\ shown' = IF ~FadeChecked \/ step = k THEN FALSE ELSE shown
    /\ UNCHANGED <<zoomed, step, anim, holds>>

Next ==
    \/ Step
    \/ EnterEnd
    \/ ExitEnd
    \/ \E k \in Steps : HoldEnd(k) \/ FadeDone(k)

Spec == Init /\ [][Next]_vars

\* On screen: mounted and not fading or faded.
OnScreen == shown /\ anim \in {"rest", "enter"}

ShownDuringHold == step \in holds => OnScreen

GoneWhenQuiet ==
    (holds = {} /\ fades = {} /\ anim \in {"rest", "faded"}) => ~shown

NotAtLaunch == zoomed = 0 => ~shown
====
