--------------------------- MODULE DiffZoomReport ---------------------------
(* Fix round 3: diff_pane keeps at_end from on_scroll (nsh report_scroll,  *)
(* a user effect over content_inset / content_scroll_y / viewport / rows)  *)
(* and the zoom effect on theme::z() reads it. Order = "nsh": the inset    *)
(* binding (render effect) writes the held prop in round N; observers of   *)
(* that write (report_scroll, follow_props) are queued for round N+1, so   *)
(* githago's zoom effect (round N user effect) runs before the report.     *)
(* Order = "any": the report may run before the zoom effect (mutation).    *)
EXTENDS Integers
CONSTANTS Rows, Line, Inset, Clear, Viewport, Zooms, Order
VARIABLES zoom, insetZ, rowsZ, y, atEnd, stale, phase, pending, fromEnd
vars == <<zoom, insetZ, rowsZ, y, atEnd, stale, phase, pending, fromEnd>>
Far == 1000
Content(rz, iz) == Rows * Line * rz + Inset * iz
End(rz, iz) == LET m == Content(rz, iz) - Viewport IN IF m < 0 THEN 0 ELSE m
Clamp(v, rz, iz) == IF v < 0 THEN 0 ELSE IF v > End(rz, iz) THEN End(rz, iz) ELSE v
Max(z) == End(z, z)
Even == {v \in 0..Max(4) : v % 2 = 0}
LastClear == Rows * Line * zoom <= y + Viewport - Clear * zoom
Init == /\ zoom \in Zooms /\ insetZ = zoom /\ rowsZ = zoom
        /\ y \in {v \in Even : v <= Max(zoom)}
        /\ atEnd = FALSE /\ stale = TRUE
        /\ phase = "idle" /\ pending = -1 /\ fromEnd = FALSE
(* report_scroll's effect -> DiffViewEvent::Scroll -> diff_pane's restore *)
(* wrapper: at_end.replace(offset + viewport >= content - 1).             *)
Report == /\ stale
          /\ (Order = "nsh" => phase # "effect")
          /\ atEnd' = (y + Viewport >= Content(rowsZ, insetZ) - 1)
          /\ stale' = FALSE
          /\ UNCHANGED <<zoom, insetZ, rowsZ, y, phase, pending, fromEnd>>
(* The user scrolls (scroll view -> content_scroll_y). *)
Scroll == /\ phase = "idle" /\ ~stale
          /\ \E v \in {w \in Even : w <= Max(zoom)} : y' = v
          /\ stale' = TRUE /\ fromEnd' = FALSE
          /\ UNCHANGED <<zoom, insetZ, rowsZ, atEnd, phase, pending>>
(* ⌘+ / ⌘-: z steps; the content_inset binding (render effect) follows. *)
Zoom == /\ phase = "idle" /\ ~stale
        /\ \E z \in Zooms \ {zoom} : zoom' = z /\ insetZ' = z
        /\ fromEnd' = (y = Max(zoom))
        /\ stale' = TRUE /\ phase' = "effect"
        /\ UNCHANGED <<rowsZ, y, atEnd, pending>>
(* githago's zoom effect: at = scroll_offset; zoom_target(at, z, old, at_end) *)
Effect == /\ phase = "effect"
          /\ LET old == IF zoom = 2 THEN 4 ELSE 2
             IN pending' = IF atEnd /\ y > 0 THEN Far ELSE (y * zoom) \div old
          /\ phase' = "after"
          /\ UNCHANGED <<zoom, insetZ, rowsZ, y, atEnd, stale, fromEnd>>
(* follow_props: rows re-measured at the new font (round N+1). *)
Measure == /\ phase \in {"effect", "after"} /\ rowsZ # zoom
           /\ (Order = "nsh" => phase = "after")
           /\ rowsZ' = zoom /\ stale' = TRUE
           /\ UNCHANGED <<zoom, insetZ, y, atEnd, phase, pending, fromEnd>>
(* set_timeout(ZERO): set_scroll_offset(target), clamped to the end now.  *)
Timeout == /\ phase = "after" /\ rowsZ = zoom
           /\ y' = IF pending > 0 THEN Clamp(pending, rowsZ, insetZ) ELSE Clamp(y, rowsZ, insetZ)
           /\ stale' = TRUE /\ pending' = -1 /\ phase' = "idle"
           /\ UNCHANGED <<zoom, insetZ, rowsZ, atEnd, fromEnd>>
Next == Report \/ Scroll \/ Zoom \/ Effect \/ Measure \/ Timeout
Spec == Init /\ [][Next]_vars
TypeOK == /\ zoom \in Zooms /\ insetZ \in Zooms /\ rowsZ \in Zooms
          /\ y \in 0..Max(4) /\ atEnd \in BOOLEAN /\ stale \in BOOLEAN
          /\ phase \in {"idle", "effect", "after"}
          /\ pending \in {-1, Far} \cup 0..(Max(4) * 2) /\ fromEnd \in BOOLEAN
Settled == phase = "idle" /\ ~stale
EndClear == Settled /\ y = Max(zoom) => LastClear
ZoomKeepsEnd == Settled /\ fromEnd => LastClear
(* the stored bool agrees with the view once settled *)
AtEndTrue == Settled => (atEnd <=> y + 1 >= Max(zoom))
=============================================================================
