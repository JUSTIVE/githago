---- MODULE StripWheelHoldFrame ----
\* Round 3 of the strip wheel's hold (src/shell/history.rs): what
\* StripWheelHold leaves out. The code now:
\* - col_resize_strip's on_wheel aims from `scrolled.offset`, writes the
\*   target back and sets `holding` (`ListScroll { offset: to, holding:
\*   true, wheels, .. }`);
\* - commit_list's on_scroll always records `reported`; while `holding` it
\*   keeps `offset` unless the report is within 0.5 pt of it (`landed`),
\*   which ends the hold;
\* - the WHEEL_HOLD timer (250 ms after the last strip wheel) sets
\*   `holding = false` and `offset = reported`.
\* What can move the list in the same frame as a strip's ScrollTo: a key
\* step or reveal (the `reveal` effect's `list.scroll_to_index`), which goes
\* engine -> platform after the ScrollTo, in the same batch or the next,
\* before the platform draws a frame. The frame then reports only the
\* final offset, never the strip's target, so `landed` stays false. (A
\* notch beside the strip within a frame of a strip notch is latched to the
\* strip by nsh's WHEEL_LATCH; a new trackpad gesture beside within a frame
\* is left out.)
\*
\* nsh (0.9.0): one channel platform -> engine (wheels, reports), one
\* engine -> platform (ScrollTo, scroll_to_index), applied in order; the
\* platform reports at its next frame (coalesced: one report of the
\* current offset).
\* Offsets are row steps, one direction, no clamping.
\*
\* Promise (Follows): once nothing is in flight, the list is where the
\* user's wheels and keys put it, over a strip as beside one.
\*
\* Mode = "code": as written (round 3).
\* Mode = "keyEnds": suggested fix: the reveal effect, before it calls
\*   scroll_to_index, ends the hold (`holding = false`, `wheels += 1` so a
\*   pending timer does nothing), and on_scroll takes reports again.
EXTENDS Naturals, Sequences

CONSTANTS MaxMoves, Mode

VARIABLES
    pos,       \* the list's offset on the platform
    want,      \* where the user's wheels and keys put it
    known,     \* scrolled.offset
    last,      \* scrolled.reported
    hold,      \* scrolled.holding
    msgs,      \* platform -> engine: <<"wheel", 0, FALSE>> or <<"report", offset>>
    cmds,      \* engine -> platform: <<"to", offset>> or <<"step", 0>>
    due,       \* the platform owes a report at its next frame
    moves,
    keying,    \* a key's step not yet reported back to the engine
    stepped    \* a step applied since the platform's last frame

vars == <<pos, want, known, last, hold, msgs, cmds, due, moves, keying, stepped>>

Max == MaxMoves + 2

TypeOK ==
    /\ pos \in 0..Max /\ want \in 0..Max /\ known \in 0..Max /\ last \in 0..Max
    /\ hold \in BOOLEAN /\ due \in BOOLEAN /\ moves \in 0..MaxMoves /\ keying \in BOOLEAN /\ stepped \in BOOLEAN

Init ==
    /\ pos = 0 /\ want = 0 /\ known = 0 /\ last = 0 /\ hold = FALSE
    /\ msgs = <<>> /\ cmds = <<>> /\ due = FALSE /\ moves = 0 /\ keying = FALSE /\ stepped = FALSE

WheelPending == \E i \in 1..Len(msgs) : msgs[i][1] = "wheel"

\* A wheel notch over a strip: queued for the engine. Not while a key's
\* step is on its way and back: a strip wheel aims at an absolute offset
\* and overwrites any relative step not yet reported, hold or no hold
\* (left out here; this model asks only whether the hold loses a step that
\* lands in the frame of a strip's ScrollTo).
WheelOverStrip ==
    /\ moves < MaxMoves /\ ~keying
    /\ moves' = moves + 1 /\ want' = want + 1
    /\ msgs' = Append(msgs, <<"wheel", 0, FALSE>>)
    /\ UNCHANGED <<pos, known, last, hold, cmds, due, keying, stepped>>

\* A key press (↓ past the view): queued for the engine on the same
\* channel as wheels and reports.
KeyStep ==
    /\ moves < MaxMoves
    /\ moves' = moves + 1 /\ want' = want + 1
    /\ msgs' = Append(msgs, <<"key", 0, FALSE>>) /\ keying' = TRUE
    /\ UNCHANGED <<pos, known, last, hold, cmds, due, stepped>>

\* The engine takes the next message.
\* A wheel: col_resize_strip's on_wheel. A key: the `reveal` effect's
\* `list.scroll_to_index`, relative to where the list is when the platform
\* applies it. A report: commit_list's on_scroll.
EngineTakes ==
    /\ msgs # <<>>
    /\ LET m == Head(msgs) IN
       IF m[1] = "key"
       THEN /\ cmds' = Append(cmds, <<"step", 0>>)
            /\ hold' = IF Mode = "keyEnds" THEN FALSE ELSE hold
            /\ UNCHANGED <<known, last>>
       ELSE IF m[1] = "wheel"
       THEN /\ cmds' = Append(cmds, <<"to", known + 1>>)
            /\ known' = known + 1
            /\ hold' = TRUE
            /\ UNCHANGED last
       ELSE /\ LET landed == hold /\ m[2] = known IN
               /\ known' = IF hold /\ ~landed THEN known ELSE m[2]
               /\ hold' = hold /\ ~landed
            /\ last' = m[2]
            /\ UNCHANGED cmds
    \* The report of a frame drawn after the step: the step is known.
    /\ keying' = IF (Head(msgs)[1] = "report") /\ Head(msgs)[3]
                     /\ (~\E i \in 1..Len(cmds) : cmds[i][1] = "step")
                     /\ (~\E i \in 2..Len(msgs) : msgs[i][1] = "key")
                     /\ ~stepped
                  THEN FALSE ELSE keying
    /\ msgs' = Tail(msgs)
    /\ UNCHANGED <<pos, want, due, moves, stepped>>

\* The platform applies the next command (ScrollTo or scroll_to_index).
PlatformApply ==
    /\ cmds # <<>>
    /\ LET c == Head(cmds) IN
       pos' = IF c[1] = "to" THEN c[2] ELSE pos + 1
    /\ cmds' = Tail(cmds) /\ due' = TRUE
    /\ stepped' = (stepped \/ Head(cmds)[1] = "step")
    /\ UNCHANGED <<want, known, last, hold, msgs, moves, keying>>

\* The platform draws a frame and reports where the list is.
Frame ==
    /\ due
    /\ msgs' = Append(msgs, <<"report", pos, stepped>>) /\ due' = FALSE
    /\ stepped' = FALSE
    /\ UNCHANGED <<pos, want, known, last, hold, cmds, moves, keying>>

\* The WHEEL_HOLD timer of the last strip wheel: `holding = false`,
\* `offset = reported`. 250 ms outlasts the round trip.
Settle ==
    /\ hold /\ cmds = <<>> /\ ~WheelPending /\ ~due
    /\ \A i \in 1..Len(msgs) : msgs[i][1] = "report"
    /\ hold' = FALSE /\ known' = last
    /\ UNCHANGED <<pos, want, last, msgs, cmds, due, moves, keying, stepped>>

Next == WheelOverStrip \/ KeyStep \/ EngineTakes \/ PlatformApply \/ Frame \/ Settle

Spec == Init /\ [][Next]_vars

Quiet == msgs = <<>> /\ cmds = <<>> /\ ~due

Follows == Quiet => pos = want
====
