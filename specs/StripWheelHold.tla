---- MODULE StripWheelHold ----
\* The round-2 fix of a wheel over a body strip (src/shell/history.rs
\* `col_resize_strip` on_wheel, `ListScroll`, commit_list's on_scroll):
\* - a strip wheel aims from `scrolled.offset`, writes its target back
\*   there and sets `holding` (`scrolled.replace(ListScroll { offset: to,
\*   holding: true, .. })`);
\* - while `holding`, commit_list's on_scroll keeps `offset` (it takes
\*   content and viewport only; since 0.1.30 `rows` is gone, the list's
\*   content size comes from `on_content_size_change`);
\* - `WHEEL_HOLD` (250 ms) after the last strip wheel a timer sets
\*   `holding = false` -- and nothing else: `offset` stays the last target.
\* StripWheel.tla's Settle resyncs (`known' = pos`); the code does not.
\* This model adds what can move the list while the hold stands besides
\* the strip's own ScrollTo: a wheel notch or gesture beside the strip
\* (nsh latches notches to a view only for WHEEL_LATCH = 200 ms, less
\* than WHEEL_HOLD; a new trackpad gesture beside is picked anew), or a
\* key step / reveal (`list.scroll_to_index`). Its report is dropped.
\*
\* nsh (0.9.0) facts as in StripWheel.tla: one channel platform -> engine,
\* ScrollTo applied in a later batch, a report at the next frame.
\* Offsets are row steps; every move is one step down (no clamping).
\*
\* Promise (Follows): once nothing is in flight, the list is where the
\* user's wheels and keys put it, over a strip as beside one.
\*
\* Mode = "code": as written (the timer only clears `holding`).
\* Mode = "resync": a suggested fix: on_scroll records the latest reported
\*   offset even while holding (`reported`), and the timer sets
\*   `offset = reported` when it lets go.
\* Mode = "land": a suggested fix: the hold ends when the list reports
\*   the last target (`(e.offset.y.0 - s.offset).abs() < 0.5`), so a move
\*   beside after it is taken; the timer stays as a fallback (a target the
\*   platform clamps) and lets go onto the latest report as in "resync".
\* Mode = "resyncNoHold": "resync" without the hold: must fail.
EXTENDS Naturals, Sequences

CONSTANTS MaxMoves, Mode

VARIABLES
    pos,       \* the list's offset on the platform
    want,      \* where the user's wheels and keys put it
    known,     \* scrolled.offset
    last,      \* the fix: the latest report taken by on_scroll
    hold,      \* scrolled.holding
    msgs,      \* platform -> engine: <<"wheel", 0>> or <<"report", offset>>
    cmds,      \* engine -> platform: ScrollTo targets not yet applied
    due,       \* the platform owes a report at its next frame
    beside,    \* a move beside the strip not yet reported back to the engine
    moves

vars == <<pos, want, known, last, hold, msgs, cmds, due, beside, moves>>

Max == MaxMoves + 2

TypeOK ==
    /\ pos \in 0..Max /\ want \in 0..Max /\ known \in 0..Max /\ last \in 0..Max
    /\ hold \in BOOLEAN /\ due \in BOOLEAN /\ beside \in BOOLEAN /\ moves \in 0..MaxMoves

Init ==
    /\ pos = 0 /\ want = 0 /\ known = 0 /\ last = 0 /\ hold = FALSE
    /\ msgs = <<>> /\ cmds = <<>> /\ due = FALSE /\ beside = FALSE /\ moves = 0

WheelPending == \E i \in 1..Len(msgs) : msgs[i][1] = "wheel"

\* A wheel notch or trackpad step over a strip: queued for the engine.
\* Not while a move beside is still on its way back (notches stay latched
\* to the list for WHEEL_LATCH, far longer than a frame): the model asks
\* only about the hold, not about that race.
WheelOverStrip ==
    /\ moves < MaxMoves /\ ~beside
    /\ moves' = moves + 1 /\ want' = want + 1
    /\ msgs' = Append(msgs, <<"wheel", 0>>)
    /\ UNCHANGED <<pos, known, last, hold, cmds, due, beside>>

\* A notch beside a strip (more than WHEEL_LATCH after the strip's last),
\* a new trackpad gesture beside, or a key step's scroll_to_index: the
\* list moves on the platform and reports at its next frame. Taken once
\* the strip's ScrollTos have landed and drawn a frame (the model leaves
\* out a native step overwritten by a ScrollTo still in the batch, and one
\* within the frame a ScrollTo lands in).
MoveBeside ==
    /\ moves < MaxMoves /\ cmds = <<>> /\ ~WheelPending /\ ~due
    /\ moves' = moves + 1 /\ want' = want + 1
    /\ pos' = pos + 1 /\ due' = TRUE /\ beside' = TRUE
    /\ UNCHANGED <<known, last, hold, msgs, cmds>>

\* The engine takes the next message.
\* A wheel: col_resize_strip's on_wheel (aim from known, write back, hold).
\* A report: commit_list's on_scroll.
EngineTakes ==
    /\ msgs # <<>>
    /\ LET m == Head(msgs) IN
       IF m[1] = "wheel"
       THEN /\ cmds' = Append(cmds, known + 1)
            /\ known' = known + 1
            /\ hold' = IF Mode = "resyncNoHold" THEN hold ELSE TRUE
            /\ UNCHANGED <<last, beside>>
       ELSE /\ known' = IF hold THEN known ELSE m[2]
            /\ last' = m[2]
            /\ hold' = IF Mode = "land" /\ hold /\ m[2] = known THEN FALSE ELSE hold
            /\ beside' = IF Len(msgs) = 1 /\ ~due THEN FALSE ELSE beside
            /\ UNCHANGED cmds
    /\ msgs' = Tail(msgs)
    /\ UNCHANGED <<pos, want, due, moves>>

PlatformApply ==
    /\ cmds # <<>>
    /\ pos' = Head(cmds) /\ cmds' = Tail(cmds) /\ due' = TRUE
    /\ UNCHANGED <<want, known, last, hold, msgs, beside, moves>>

Frame ==
    /\ due
    /\ msgs' = Append(msgs, <<"report", pos>>) /\ due' = FALSE
    /\ UNCHANGED <<pos, want, known, last, hold, cmds, beside, moves>>

\* The WHEEL_HOLD timer of the last strip wheel. 250 ms is more than the
\* round trip, so the strip's ScrollTos have landed and been reported.
\* "code": `s.holding = false`. "resync": also `s.offset = reported`.
Settle ==
    /\ hold /\ cmds = <<>> /\ ~WheelPending /\ ~due
    /\ \A i \in 1..Len(msgs) : msgs[i][1] = "report"
    /\ hold' = FALSE
    /\ known' = IF Mode = "code" THEN known ELSE last
    /\ UNCHANGED <<pos, want, last, msgs, cmds, due, beside, moves>>

Next == WheelOverStrip \/ MoveBeside \/ EngineTakes \/ PlatformApply \/ Frame \/ Settle

Spec == Init /\ [][Next]_vars

Quiet == msgs = <<>> /\ cmds = <<>> /\ ~due

Follows == Quiet => pos = want
====
