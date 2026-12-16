---- MODULE SidebarEdge ----
\* The sidebar's resize edge (0.1.20, src/shell/sidebar.rs `Geometry`,
\* `Edge::wire` / `end` / `nudge` / `stop` / `handle`;
\* docs/design/repo-accent-and-sidebar-width.md §3.4):
\* - `Geometry` is the WINDOW's (made in `window()`): `live` (the drag's
\*   width) outlives a repository pane; `shown` = live, else the saved
\*   width, clamped.
\* - `Edge` is the repository pane's (`repository()`, made again for each
\*   shown tab): `from` (a Stored) and the handle's listeners die with it.
\* - grant: from := shown, live := shown. move: live := clamp(from + dx).
\*   release / terminate -> end(): if live is set, save it when it moved
\*   (|live - from| >= 0.5) and clear it. A double-click's second press
\*   (on_press, clicks = 2): live := None, save DEFAULT. ← / → while the
\*   stop is focused: save clamp(shown ± step).
\*
\* nsh 0.9 (core/touch.rs): release and terminate go to the responder's
\* element found by (node, host) in `instances[host].responders`. The
\* handle's host is window()'s component (repository() is a plain fn), so
\* it is still found after the pane goes: checked headless in a scratch
\* copy (drag_and_hold on `sidebar-edge`, mod+2, drop: `end` ran, reading
\* the gone Edge's `from` as 0, and saved the dragged width). Reaches =
\* FALSE is the other case nsh has (the history's body strips, a removed
\* node of a host that went: specs/ColumnEdgeHot.tla), where no release
\* comes.
\*
\* Promises:
\* - DropSaves: once no button is down, the width shown is the saved one
\*   (live is None), so a key step or a relaunch shows what is on screen.
\* - InBounds: the saved width is within MIN..MAX.
\*
\* Knobs: Reaches (above); Cleanup (a suggested hardening: the pane's
\* `cleanup` ends a drag of its edge, as `ColumnEdges::strips_gone`);
\* Clear = FALSE (a mutation: end() saves but leaves live set).
EXTENDS Integers

CONSTANTS Min, Max, Default, Reaches, Cleanup, Clear, MaxSteps

None == 0
Gone == 99   \* a gone Stored's read (`from` read as 0.0: never a width)
Widths == Min..Max
Clamp(w) == IF w < Min THEN Min ELSE IF w > Max THEN Max ELSE w

VARIABLES
    saved,    \* settings.sidebar_width
    live,     \* Geometry.live (None: no drag)
    from,     \* the pane's Edge.from
    down,     \* the mouse button is down on the edge's drag
    resp,     \* the responder: "none", "alive" (its pane is up), "gone"
    mounted,  \* a repository pane (and its Edge) is up
    steps     \* bound

vars == <<saved, live, from, down, resp, mounted, steps>>

Shown == IF live # None THEN live ELSE saved

Init ==
    /\ saved \in Widths /\ live = None /\ from = Default
    /\ down = FALSE /\ resp = "none" /\ mounted = TRUE /\ steps = 0

TypeOK ==
    /\ saved \in Widths /\ live \in Widths \cup {None}
    /\ from \in Widths \cup {Gone}
    /\ down \in BOOLEAN /\ resp \in {"none", "alive", "gone"}
    /\ mounted \in BOOLEAN /\ steps \in 0..MaxSteps

Step == steps < MaxSteps /\ steps' = steps + 1

\* end(): the drag's width saved when it moved, the live width cleared.
End(f) ==
    /\ saved' = IF live # None /\ live # f THEN live ELSE saved
    /\ live' = IF live # None /\ Clear THEN None ELSE live

\* on_responder_grant: a press on the handle of the pane shown.
Grant ==
    /\ mounted /\ ~down /\ Step
    /\ down' = TRUE /\ resp' = "alive"
    /\ from' = Shown /\ live' = Shown
    /\ UNCHANGED <<saved, mounted>>

\* on_responder_move: the pointer moved to width w.
Move(w) ==
    /\ down /\ (resp = "alive" \/ (resp = "gone" /\ Reaches)) /\ Step
    /\ live' = Clamp(w)
    /\ UNCHANGED <<saved, from, down, resp, mounted>>

\* The button comes up (release), or the system cancels (terminate): end()
\* runs when the responder's element is found.
Release ==
    /\ down /\ Step
    /\ down' = FALSE /\ resp' = "none"
    /\ IF resp = "alive" \/ (resp = "gone" /\ Reaches)
       THEN End(IF resp = "gone" THEN Gone ELSE from)
       ELSE UNCHANGED <<saved, live>>
    /\ UNCHANGED <<from, mounted>>

\* The second press of a double-click (on_press, clicks = 2), before or
\* after its release: live cleared, DEFAULT saved.
Reset ==
    /\ mounted /\ (~down \/ resp = "alive") /\ Step
    /\ live' = None /\ saved' = Default
    /\ UNCHANGED <<from, down, resp, mounted>>

\* ← / → on the focused stop (Edge::nudge): saves clamp(shown ± 1).
Nudge(d) ==
    /\ mounted /\ Step
    /\ saved' = Clamp(Shown + d)
    /\ UNCHANGED <<live, from, down, resp, mounted>>

\* The pane goes: ⌘N / a rail press / ⌘W while the button is held
\* (window()'s `dynamic` on `shown`). Cleanup: its cleanup ends the drag.
Unmount ==
    /\ mounted /\ Step
    /\ mounted' = FALSE
    /\ IF Cleanup /\ down /\ resp = "alive"
       THEN End(from) /\ resp' = "none" /\ down' = down
       ELSE /\ resp' = IF resp = "alive" THEN "gone" ELSE resp
            /\ UNCHANGED <<saved, live, down>>
    /\ from' = from

\* The next tab's pane is made (a new Edge, `from` 0.0 until a grant).
Mount ==
    /\ ~mounted /\ Step
    /\ mounted' = TRUE
    /\ UNCHANGED <<saved, live, from, down, resp>>

Next ==
    \/ Grant \/ Release \/ Reset \/ Unmount \/ Mount
    \/ \E w \in Min-1..Max+1 : Move(w)
    \/ \E d \in {-1, 1} : Nudge(d)

Spec == Init /\ [][Next]_vars

\* Once no button is down, the width shown is the saved one.
DropSaves == ~down => live = None

InBounds == saved \in Widths
====
