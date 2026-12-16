---------------------------- MODULE DiffZoomProbe ---------------------------
(***************************************************************************)
(* The 0.1.11 fix round's end probe for a zoom step (src/shell/diff.rs     *)
(* diff_pane, the effect on `theme::z()`; nsh-base 0.9.0 diff/review.rs,   *)
(* nsh-core 0.9.0 element/prop.rs and reactive.rs).                        *)
(*                                                                         *)
(* Promise (docs/design/diff-dock-inset.md section 9): the user at the end *)
(* of a diff presses ⌘+ or ⌘-; once the step has settled, the last line   *)
(* is still above the dock.                                                *)
(*                                                                         *)
(* What DiffZoomEnd leaves out: the zoom effect does not see the old       *)
(* sizes. A zoom step writes the zoom memo; nsh runs bindings (render      *)
(* effects, Kind::Effect) before user effects, so the DiffView's held      *)
(* `content_inset` prop (Prop::__hold's render_effect over the bound       *)
(* closure, diff_clearance() -> zf) is already at the new zoom when the    *)
(* user effects run. Among user effects, nsh's follow_props (font ->       *)
(* measure_rows -> geometry) and githago's zoom effect run in an order     *)
(* the model leaves open. The probe asks set_scroll_offset(at + 1), whose  *)
(* clamp is scroll_range_end() = rows + inset - viewport with whatever     *)
(* rows and inset hold at that moment, and the viewport of the last        *)
(* layout.                                                                 *)
(*                                                                         *)
(* Mode = "probe": the code as written (at_end from the probe).            *)
(* Mode = "assumed": the probe as the fix round reasoned about it: the     *)
(*   probe runs before the inset binding and the rows move (not what nsh  *)
(*   0.9.0 does; shows the probe is right only under that ordering).       *)
(* Mode = "report": a suggested fix: at_end from the last settled          *)
(*   on_scroll report (offset, content, viewport), all at the old zoom.    *)
(* Lengths at zoom 1; zooms {2, 4} keep y * new / old an integer.          *)
(***************************************************************************)
EXTENDS Integers

CONSTANTS Rows, Line, Inset, Clear, Viewport, Zooms, Mode

VARIABLES zoom, insetZ, rowsZ, y, phase, pending, fromEnd

vars == <<zoom, insetZ, rowsZ, y, phase, pending, fromEnd>>

Far == 1000
End(rz, iz) == LET m == Rows * Line * rz + Inset * iz - Viewport IN IF m < 0 THEN 0 ELSE m
Clamp(v, rz, iz) == IF v < 0 THEN 0 ELSE IF v > End(rz, iz) THEN End(rz, iz) ELSE v
Settled == phase = "idle"
Max(z) == End(z, z)
Even == {v \in 0..Max(4) : v % 2 = 0}

LastClear == Rows * Line * zoom <= y + Viewport - Clear * zoom

Init ==
    /\ zoom \in Zooms /\ insetZ = zoom /\ rowsZ = zoom
    /\ y \in {v \in Even : v <= Max(zoom)}
    /\ phase = "idle" /\ pending = -1 /\ fromEnd = FALSE

(* The user scrolls. *)
Scroll ==
    /\ Settled
    /\ \E v \in {w \in Even : w <= Max(zoom)} : y' = v
    /\ fromEnd' = FALSE
    /\ UNCHANGED <<zoom, insetZ, rowsZ, phase, pending>>

(* ⌘+ / ⌘-: the zoom memo steps; the binding for content_inset runs first *)
(* (render effect), so the inset is at the new zoom before any user effect. *)
Zoom ==
    /\ Settled
    /\ \E z \in Zooms \ {zoom} :
        /\ zoom' = z
        /\ insetZ' = IF Mode = "assumed" THEN insetZ ELSE z
        /\ fromEnd' = (y = Max(zoom))
        /\ pending' = IF Mode = "report"
                      THEN (IF y = Max(zoom) /\ y > 0 THEN Far ELSE (y * z) \div zoom)
                      ELSE -1
    /\ phase' = IF Mode = "report" THEN "effects_r" ELSE "effects"
    /\ UNCHANGED <<rowsZ, y>>

(* nsh follow_props: the rows are measured at the new font. *)
Rows_ ==
    /\ phase \in {"effects", "effects_r", "probed"}
    /\ (Mode = "assumed" => phase = "probed")
    /\ rowsZ # zoom
    /\ rowsZ' = zoom
    /\ phase' = IF phase = "effects_r" THEN "layout" ELSE phase
    /\ UNCHANGED <<zoom, insetZ, y, pending, fromEnd>>

(* githago's zoom effect: probe at + 1, read back, set at again (both      *)
(* clamped to the end as it is now), then schedule the target.             *)
Probe ==
    /\ phase = "effects"
    /\ LET at == y
           p == Clamp(at + 1, rowsZ, insetZ)
           atEnd == p < at + 1
           old == IF zoom = 2 THEN 4 ELSE 2
       IN /\ y' = Clamp(at, rowsZ, insetZ)
          /\ pending' = IF atEnd /\ at > 0 THEN Far ELSE (at * zoom) \div old
    /\ phase' = "probed"
    /\ UNCHANGED <<zoom, insetZ, rowsZ, fromEnd>>

(* Both user effects ran. *)
EffectsDone ==
    /\ phase = "probed" /\ rowsZ = zoom
    /\ phase' = "layout"
    /\ insetZ' = zoom
    /\ UNCHANGED <<zoom, rowsZ, y, pending, fromEnd>>

(* The scroll view lays out at the new size; the offset is clamped. *)
Layout ==
    /\ phase = "layout"
    /\ y' = Clamp(y, zoom, zoom)
    /\ phase' = "timeout"
    /\ UNCHANGED <<zoom, insetZ, rowsZ, pending, fromEnd>>

(* set_timeout(ZERO): set_scroll_offset(target) when target > 0. *)
Timeout ==
    /\ phase = "timeout"
    /\ y' = IF pending > 0 THEN Clamp(pending, zoom, zoom) ELSE y
    /\ pending' = -1
    /\ phase' = "idle"
    /\ UNCHANGED <<zoom, insetZ, rowsZ, fromEnd>>

Next == Scroll \/ Zoom \/ Rows_ \/ Probe \/ EffectsDone \/ Layout \/ Timeout

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ zoom \in Zooms /\ insetZ \in Zooms /\ rowsZ \in Zooms
    /\ y \in 0..Max(4)
    /\ phase \in {"idle", "effects", "effects_r", "probed", "layout", "timeout"}
    /\ pending \in {-1, Far} \cup 0..(Max(4) * 2)
    /\ fromEnd \in BOOLEAN

EndClear == Settled /\ y = Max(zoom) => LastClear
ZoomKeepsEnd == Settled /\ fromEnd => LastClear
=============================================================================
