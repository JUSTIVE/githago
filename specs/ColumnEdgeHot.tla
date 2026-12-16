---- MODULE ColumnEdgeHot ----
\* The history's column edges (src/shell/history.rs `ColumnEdges`,
\* `col_resize_handle`, `col_resize_strip`, `column_edges`, and the
\* `when(shows == Commits && load_error.is_none(), column_edges)` in
\* `history`): one `hovered: Option<Edge>` and one `dragging: Option<Edge>`
\* shared by each edge's header grip (always mounted) and its body strip
\* (mounted only while the overlay is).
\*
\* nsh (0.9.0) facts the model takes:
\* - hover: leaves fire before enters (nsh-platform-macos input.rs
\*   `set_hovered`), so going from a grip to its own strip is safe;
\* - a view that leaves the tree leaves the hover WITHOUT a leave
\*   (input.rs `removed`: "without a leave or blur");
\* - the responder's release/terminate go to its element only while its
\*   node is alive (nsh-core core/touch.rs `responder_event` returns when
\*   `responder_el` finds none): a removed strip hears neither;
\* - a remount under a resting pointer is re-picked (input.rs `repick`):
\*   the new strip hears an enter.
\* The overlay unmounts on a failed background read (store.rs: Ok(Err) ->
\* `load_error.set(Some)` with `loaded` still true, so the commits stay on
\* screen) or a search that lands with no match; it mounts again on the
\* next good read.
\*
\* Promises:
\* - GripTruthful: a header grip is lit (`hot(edge)`) only while the
\*   pointer is on that edge (its grip, or its strip while mounted) or a
\*   drag of that edge is held.
\* - DropSaves: once no button is down, the widths on screen are the saved
\*   ones (`save()` on drop; nothing else writes `cols` here).
\*
\* Mode = "code": as written. Mode = "cleanup": a suggested fix: the
\* overlay's cleanup clears a hover that came from a strip and ends (drops
\* and saves) a drag that began on a strip. Mode = "cleanupHoverOnly": the
\* fix without ending the drag (must fail on DropSaves).
EXTENDS Naturals

CONSTANTS Edges, MaxMoves, Mode

None == "none"
Off == <<"off", None>>
Places == {Off} \cup ({"grip", "strip"} \X Edges)

VARIABLES
    pos,       \* where the pointer is (Off: on a row, or out of the history)
    mounted,   \* the body overlay (strips) is in the tree
    phov,      \* the view nsh holds as hovered (a place, or Off)
    hovered,   \* ColumnEdges.hovered
    hovSrc,    \* which kind of view set it ("grip"/"strip"; for the fix)
    dragging,  \* ColumnEdges.dragging
    down,      \* the button is down
    resp,      \* the responder view (a place) or Off
    respLive,  \* its node is alive
    cols,      \* drag moves applied to `cols` (the widths on screen)
    saved,     \* drag moves saved in prefs
    moves

vars == <<pos, mounted, phov, hovered, hovSrc, dragging, down, resp, respLive, cols, saved, moves>>

EdgeOf(p) == p[2]
IsStrip(p) == p[1] = "strip"
\* A view is under the pointer at p.
Live(p) == p[1] = "grip" \/ (p[1] = "strip" /\ mounted)

TypeOK ==
    /\ pos \in Places /\ mounted \in BOOLEAN /\ phov \in Places
    /\ hovered \in Edges \cup {None} /\ hovSrc \in {"grip", "strip", None}
    /\ dragging \in Edges \cup {None}
    /\ down \in BOOLEAN /\ resp \in Places /\ respLive \in BOOLEAN
    /\ cols \in 0..MaxMoves /\ saved \in 0..MaxMoves /\ moves \in 0..MaxMoves

Init ==
    /\ pos = Off /\ mounted = TRUE /\ phov = Off
    /\ hovered = None /\ hovSrc = None /\ dragging = None
    /\ down = FALSE /\ resp = Off /\ respLive = FALSE
    /\ cols = 0 /\ saved = 0 /\ moves = 0

\* The mouse moves (button up): nsh `hover` -> `set_hovered`: the old view's
\* on_mouse_leave (`if hovered == Some(edge) { None }`), then the new
\* one's on_mouse_enter (`hovered = Some(edge)`).
Move(p) ==
    /\ ~down /\ p # pos
    /\ LET afterLeave == IF phov # Off /\ hovered = EdgeOf(phov) THEN None ELSE hovered
           srcLeave == IF afterLeave = None THEN None ELSE hovSrc
       IN IF Live(p)
          THEN /\ hovered' = EdgeOf(p) /\ hovSrc' = p[1] /\ phov' = p
          ELSE /\ hovered' = afterLeave /\ hovSrc' = srcLeave /\ phov' = Off
    /\ pos' = p
    /\ UNCHANGED <<mounted, dragging, down, resp, respLive, cols, saved, moves>>

\* Press on a grip or a strip: claim_touches(on_start) ->
\* on_responder_grant -> ColumnEdges::grab (dragging = Some(edge)).
Press ==
    /\ ~down /\ Live(pos)
    /\ down' = TRUE /\ resp' = pos /\ respLive' = TRUE
    /\ dragging' = EdgeOf(pos)
    /\ UNCHANGED <<pos, mounted, phov, hovered, hovSrc, cols, saved, moves>>

\* Press elsewhere (a row): no responder of ours.
PressElsewhere ==
    /\ ~down /\ ~Live(pos)
    /\ down' = TRUE /\ resp' = Off /\ respLive' = FALSE
    /\ UNCHANGED <<pos, mounted, phov, hovered, hovSrc, dragging, cols, saved, moves>>

\* on_responder_move -> ColumnEdges::drag: `cols` changes live.
DragMove ==
    /\ down /\ respLive /\ moves < MaxMoves
    /\ cols' = moves + 1 /\ moves' = moves + 1
    /\ UNCHANGED <<pos, mounted, phov, hovered, hovSrc, dragging, down, resp, respLive, saved>>

\* The button comes up: on_responder_release -> ColumnEdges::drop (if
\* dragging == this edge: dragging = None, save) -- only if the responder's
\* node is alive.
Release ==
    /\ down
    /\ IF respLive /\ resp # Off /\ dragging = EdgeOf(resp)
       THEN dragging' = None /\ saved' = cols
       ELSE UNCHANGED <<dragging, saved>>
    /\ down' = FALSE /\ resp' = Off /\ respLive' = FALSE
    /\ UNCHANGED <<pos, mounted, phov, hovered, hovSrc, cols, moves>>

\* A background read fails (store.rs `load_error.set(Some(..))`), or a
\* search lands with no match: the overlay unmounts. nsh `removed`: a
\* hovered strip leaves the hover silently; a responder strip goes dead.
Unmount ==
    /\ mounted
    /\ mounted' = FALSE
    /\ phov' = IF IsStrip(phov) THEN Off ELSE phov
    /\ respLive' = IF IsStrip(resp) THEN FALSE ELSE respLive
    /\ IF Mode \in {"cleanup", "cleanupHoverOnly"} /\ hovSrc = "strip"
       THEN hovered' = None /\ hovSrc' = None
       ELSE UNCHANGED <<hovered, hovSrc>>
    /\ IF Mode = "cleanup" /\ IsStrip(resp) /\ down /\ dragging = EdgeOf(resp)
       THEN dragging' = None /\ saved' = cols
       ELSE UNCHANGED <<dragging, saved>>
    /\ UNCHANGED <<pos, down, resp, cols, moves>>

\* The next good read: the overlay mounts again; nsh re-picks the pointer
\* (button up): a strip under it hears an enter.
Remount ==
    /\ ~mounted
    /\ mounted' = TRUE
    /\ IF IsStrip(pos) /\ ~down
       THEN /\ phov' = pos /\ hovered' = EdgeOf(pos) /\ hovSrc' = "strip"
       ELSE UNCHANGED <<phov, hovered, hovSrc>>
    /\ UNCHANGED <<pos, dragging, down, resp, respLive, cols, saved, moves>>

Next ==
    \/ \E p \in Places : Move(p)
    \/ Press \/ PressElsewhere \/ DragMove \/ Release \/ Unmount \/ Remount

Spec == Init /\ [][Next]_vars

PointerOn(e) == pos # Off /\ EdgeOf(pos) = e /\ Live(pos)
Held(e) == down /\ respLive /\ resp # Off /\ EdgeOf(resp) = e
Hot(e) == hovered = e \/ dragging = e

GripTruthful == \A e \in Edges : Hot(e) => (PointerOn(e) \/ Held(e))

DropSaves == ~down => saved = cols
====
