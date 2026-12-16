---------------------------- MODULE DiffZoomEnd ----------------------------
(***************************************************************************)
(* A zoom step on a diff scrolled to its end (0.1.11,                      *)
(* docs/design/diff-dock-inset.md 2.6 and section 9: "changing zoom with   *)
(* ⌘+ / ⌘- while scrolled to the end keeps the last line above the dock    *)
(* without reopening the diff").                                           *)
(*                                                                         *)
(* Promise: the user at the end of a diff presses ⌘+ or ⌘-; once the step  *)
(* has settled, the last line is still above the dock.                     *)
(*                                                                         *)
(* Steps (src/shell/diff.rs diff_pane, nsh-base 0.9.0 diff/review.rs):     *)
(*  - Zoom: the effect on `theme::z()` reads `api.scroll_offset()` and     *)
(*    schedules `set_scroll_offset(y * zoom / old)` in set_timeout(ZERO);  *)
(*    the rows, the inset and the dock grow in the same turn.              *)
(*  - Layout: the scroll view lays out at the new size; an offset past the *)
(*    new end is clamped.                                                  *)
(*  - Timeout: set_scroll_offset clamps to [0, scroll_range_end].          *)
(* Lengths are at zoom 1 and even; zooms are {2, 4} (100 %, 200 %) so      *)
(* y * new / old stays an integer.                                         *)
(***************************************************************************)
EXTENDS Integers

CONSTANTS
    Rows,      \* rows of the diff
    Line,      \* a row's height at zoom 1 (size::DIFF_LINE)
    Inset,     \* the content_inset's bottom at zoom 1 (CLEARANCE + DIFF_AIR)
    Clear,     \* how high the dock reaches from the bottom at zoom 1 (CLEARANCE)
    Viewport,  \* the diff's height in window points (not zoomed)
    Zooms,
    KeepEnd    \* TRUE: a suggested fix, an offset at the end stays at the end

VARIABLES zoom, y, pending, laidOut, fromEnd

vars == <<zoom, y, pending, laidOut, fromEnd>>

Max(z) == LET m == (Rows * Line + Inset) * z - Viewport IN IF m < 0 THEN 0 ELSE m
Clamp(v, z) == IF v < 0 THEN 0 ELSE IF v > Max(z) THEN Max(z) ELSE v
Even == {v \in 0..Max(4) : v % 2 = 0}

(* The last row's bottom sits above the dock's top edge. *)
LastClear == Rows * Line * zoom <= y + Viewport - Clear * zoom

Init ==
    /\ zoom \in Zooms
    /\ y \in {v \in Even : v <= Max(zoom)}
    /\ pending = -1
    /\ laidOut = TRUE
    /\ fromEnd = FALSE

(* The user scrolls (trackpad, End, ⌘↓). *)
Scroll ==
    /\ pending = -1 /\ laidOut
    /\ \E v \in {w \in Even : w <= Max(zoom)} : y' = v
    /\ fromEnd' = FALSE
    /\ UNCHANGED <<zoom, pending, laidOut>>

(* ⌘+ / ⌘-: diff_pane's effect on z() reads the offset and schedules it. *)
Zoom ==
    /\ pending = -1 /\ laidOut
    /\ \E z \in Zooms \ {zoom} :
        /\ zoom' = z
        /\ pending' = IF KeepEnd /\ y = Max(zoom) THEN Max(z) ELSE (y * z) \div zoom
        /\ fromEnd' = (y = Max(zoom))
    /\ laidOut' = FALSE
    /\ UNCHANGED y

(* The scroll view lays out at the new size; an offset past the end is clamped. *)
Layout ==
    /\ ~laidOut
    /\ laidOut' = TRUE
    /\ y' = Clamp(y, zoom)
    /\ UNCHANGED <<zoom, pending, fromEnd>>

(* The set_timeout(ZERO): set_scroll_offset(y), clamped. *)
Timeout ==
    /\ pending # -1 /\ laidOut
    /\ y' = Clamp(pending, zoom)
    /\ pending' = -1
    /\ UNCHANGED <<zoom, laidOut, fromEnd>>

Next == Scroll \/ Zoom \/ Layout \/ Timeout

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ zoom \in Zooms /\ y \in 0..Max(4) /\ laidOut \in BOOLEAN /\ fromEnd \in BOOLEAN
    /\ pending \in {-1} \cup 0..(Max(4) * 2)

(* At the end, with nothing pending, the last line is clear of the dock. *)
EndClear == pending = -1 /\ laidOut /\ y = Max(zoom) => LastClear

(* The promise: a step taken at the end leaves the last line clear once it settles. *)
ZoomKeepsEnd == pending = -1 /\ laidOut /\ fromEnd => LastClear
=============================================================================
