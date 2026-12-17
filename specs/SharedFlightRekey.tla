---- MODULE SharedFlightRekey ----
\* The leading group's re-key timer against the move it waits for (review of
\* 0.1.24, src/shell/flight.rs `life(true)`).
\*
\* `SharedFlight.tla` folds two events into one `Settle`: nsh's move ending
\* on screen and the app keying the lead again. In the code they are apart:
\*   - the app: `life` awaits `next_frame()` after the commit that made the
\*     lead, then `set_timeout(flight_ms() + 60 ms)` sets `rested` and
\*     `keyed` (the lead is a source again, in `SHOWN` and keyed for nsh);
\*   - nsh: the move is two `Frame` mount items with a layout animation;
\*     the main thread applies the batch some time after the engine's
\*     commit (`Lag`: the T4 run measured 75.5 ms ticks on crepe), and the
\*     view is drawn at rest `flight_ms` after that.
\* nsh's pairing takes the released view's *layout* frame
\* (`shared_leaving`'s `window_frame`), so a lead released while it is
\* keyed but still drawn moving starts the next flight from its target, not
\* from where it is drawn (the same harm as `StartsAtRest`).
\*
\* Time in 20 ms ticks: D = 12 (240 ms, BASE), M = 3 (the 60 ms margin).
\* Released at any tick by the user (Back, ⇧⌘H): `Release`.
EXTENDS Integers

CONSTANTS D, M, MaxLag

VARIABLES t, lag, keyed, released, drawnAtRest

vars == <<t, lag, keyed, released, drawnAtRest>>

Init ==
    /\ t = 0                   \* the engine commit that made the lead (a pair)
    /\ lag \in 0..MaxLag       \* when the main thread applies it
    /\ keyed = TRUE
    /\ released = "no"
    /\ drawnAtRest = FALSE

Horizon == 1 + D + M + MaxLag + 1

Tick ==
    /\ t < Horizon /\ released = "no"
    /\ t' = t + 1
    \* `life`: next_frame (tick 1) unkeys; the timer at 1 + D + M keys again.
    /\ keyed' = IF t' = 1 THEN FALSE ELSE IF t' = 1 + D + M THEN TRUE ELSE keyed
    \* nsh: the layer reaches its frame D ticks after the batch is applied.
    /\ drawnAtRest' = (t' >= lag + D)
    /\ UNCHANGED <<lag, released>>

\* The user leaves the pane (Back, Escape, ⇧⌘H): the lead is released. Input
\* after the first frame (SharedFlight's FrameFirst).
Release ==
    /\ released = "no" /\ t >= 1
    /\ released' = IF keyed THEN IF drawnAtRest THEN "pairs-at-rest" ELSE "pairs-from-target" ELSE "no-pair"
    /\ UNCHANGED <<t, lag, keyed, drawnAtRest>>

Next == Tick \/ Release

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ t \in 0..Horizon
    /\ lag \in 0..MaxLag
    /\ keyed \in BOOLEAN /\ drawnAtRest \in BOOLEAN
    /\ released \in {"no", "pairs-at-rest", "pairs-from-target", "no-pair"}

\* A flight never starts from a lead still drawn moving.
StartsAtRest == released /= "pairs-from-target"
====
