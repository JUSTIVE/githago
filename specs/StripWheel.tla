---- MODULE StripWheel ----
\* A wheel over a body strip of the history (src/shell/history.rs
\* `col_resize_strip`'s on_wheel): it reads `scrolled` (a Stored
\* ListScroll that commit_list's on_scroll writes) and sends
\* `list.scroll_to_offset(scrolled.offset + by)`. The overlay is not inside
\* the list, so nsh sends the wheel only to the strip.
\*
\* nsh (0.9.0) facts the model takes:
\* - the engine runs on its own thread; the platform sends it wheels and
\*   scroll reports over one channel, in order (nsh-engine lib.rs
\*   `Message::Scroll`, `tx.send`);
\* - the engine's ScrollTo reaches the platform in a later batch
\*   (`PlatformApply`), and the platform reports the new offset at its next
\*   frame (nsh-platform-macos scroll.rs `report`, from `ensure_ticking`),
\*   so a report is the offset at that frame;
\* - a list made anew (the history's `dynamic` remounts `commit_list` when
\*   `shows` leaves Commits and comes back: a search with no match, then
\*   cleared) starts at offset 0 and reports nothing until it moves; the
\*   old list's reports are gone with it. `scrolled` lives in `history()`
\*   and outlives the list.
\* Offsets are row steps; every wheel is one step down (no clamping: the
\* content is long enough).
\*
\* Promise (Follows): once nothing is in flight, the list is where the
\* wheels the user gave it put it (each wheel moves it one step from where
\* it is), over a strip as beside one.
\*
\* Mode = "code": as written.
\* Mode = "aim": a suggested fix: the strip's wheel also writes its target
\*   to `scrolled` and holds it (on_scroll reports are not taken) until the
\*   list has had no strip wheel for a while (`Settle`, which the model lets
\*   happen only once its commands are applied and reported); a list mounts
\*   with `scrolled` reset.
\* Mode = "aimNoHold": the fix without the hold (reports always taken):
\*   must fail.
\* Mode = "aimNoReset": the fix without the reset on mount: must fail.
EXTENDS Naturals, Sequences

CONSTANTS MaxWheels, MaxRemounts, Mode

VARIABLES
    pos,       \* the list's offset on the platform
    want,      \* where the user's wheels put it
    known,     \* scrolled.offset (the engine's)
    hold,      \* the fix: reports are not taken
    msgs,      \* platform -> engine: <<"wheel", 0>> or <<"report", offset>>
    cmds,      \* engine -> platform: ScrollTo targets not yet applied
    due,       \* the platform owes a report at its next frame
    wheels,
    remounts

vars == <<pos, want, known, hold, msgs, cmds, due, wheels, remounts>>

Max == MaxWheels * 2 + 2

TypeOK ==
    /\ pos \in 0..Max /\ want \in 0..Max /\ known \in 0..Max
    /\ hold \in BOOLEAN /\ due \in BOOLEAN
    /\ wheels \in 0..MaxWheels /\ remounts \in 0..MaxRemounts

Init ==
    /\ pos = 0 /\ want = 0 /\ known = 0 /\ hold = FALSE
    /\ msgs = <<>> /\ cmds = <<>> /\ due = FALSE
    /\ wheels = 0 /\ remounts = 0

\* The user turns the wheel (or the trackpad sends a step) over a strip:
\* the platform queues the event for the engine.
WheelOverStrip ==
    /\ wheels < MaxWheels
    /\ wheels' = wheels + 1 /\ want' = want + 1
    /\ msgs' = Append(msgs, <<"wheel", 0>>)
    /\ UNCHANGED <<pos, known, hold, cmds, due, remounts>>

\* The user scrolls beside a strip: the list scrolls natively. nsh latches
\* a trackpad gesture to the view its first event chose (nsh-core input.rs
\* `WheelStep`, "its first event that moves decides where all of it
\* goes"), so a gesture beside a strip does not interleave with one over
\* it: a whole gesture beside, from rest to rest, its last report taken
\* (on_scroll: scrolled.replace) before the next gesture.
WheelBeside ==
    /\ wheels < MaxWheels /\ msgs = <<>> /\ cmds = <<>> /\ ~due /\ ~hold
    /\ wheels' = wheels + 1 /\ want' = want + 1
    /\ pos' = pos + 1 /\ known' = pos + 1
    /\ UNCHANGED <<hold, msgs, cmds, due, remounts>>

\* The engine takes the next message.
\* A wheel: col_resize_strip's on_wheel: to = scrolled.offset + by,
\* list.scroll_to_offset(to).
\* A report: commit_list's on_scroll: scrolled.replace(offset).
EngineTakes ==
    /\ msgs # <<>>
    /\ LET m == Head(msgs) IN
       IF m[1] = "wheel"
       THEN /\ cmds' = Append(cmds, known + 1)
            /\ known' = IF Mode = "code" THEN known ELSE known + 1
            /\ hold' = IF Mode \in {"aim", "aimNoReset"} THEN TRUE ELSE hold
       ELSE /\ known' = IF hold THEN known ELSE m[2]
            /\ UNCHANGED <<cmds, hold>>
    /\ msgs' = Tail(msgs)
    /\ UNCHANGED <<pos, want, due, wheels, remounts>>

\* The platform applies the next ScrollTo of a batch.
PlatformApply ==
    /\ cmds # <<>>
    /\ pos' = Head(cmds) /\ cmds' = Tail(cmds) /\ due' = TRUE
    /\ UNCHANGED <<want, known, hold, msgs, wheels, remounts>>

\* The platform's frame: it reports where the list is now.
Frame ==
    /\ due
    /\ msgs' = Append(msgs, <<"report", pos>>) /\ due' = FALSE
    /\ UNCHANGED <<pos, want, known, hold, cmds, wheels, remounts>>

\* The fix's hold ends (no strip wheel for a while): taken only once its
\* commands are applied and reported, and `known` is then the offset.
Settle ==
    /\ hold /\ cmds = <<>> /\ ~due /\ \A i \in 1..Len(msgs) : msgs[i][1] = "report"
    /\ hold' = FALSE /\ known' = pos
    /\ UNCHANGED <<pos, want, msgs, cmds, due, wheels, remounts>>

\* `shows` leaves Commits and comes back (a search with no match, then
\* cleared): commit_list mounts anew at the top. Taken at rest.
Remount ==
    /\ remounts < MaxRemounts /\ msgs = <<>> /\ cmds = <<>> /\ ~due /\ ~hold
    /\ remounts' = remounts + 1
    /\ pos' = 0 /\ want' = 0
    /\ known' = IF Mode \in {"aim", "aimNoHold"} THEN 0 ELSE known
    /\ UNCHANGED <<hold, msgs, cmds, due, wheels>>

Next == WheelOverStrip \/ WheelBeside \/ EngineTakes \/ PlatformApply \/ Frame \/ Settle \/ Remount

Spec == Init /\ [][Next]_vars

Quiet == msgs = <<>> /\ cmds = <<>> /\ ~due

Follows == Quiet => pos = want
====
