---- MODULE ZoomAnchor ----
\* shell::history::commit_list (src/shell/history.rs): the effect on
\* `t::z()` that re-scrolls the history after a zoom step,
\* `visible` (the rows in full view, from on_viewable_items_change with
\* `item_visible_threshold: 1.0`), and `list.scroll_to_index(top, 0 %, 0)`
\* in a set_timeout(ZERO). Under it, nsh's list keeps the first visible
\* row in place when the rows' size changes (core/list.rs `set_estimated`,
\* `visible_anchor` -> `keep_in_place`), so the step itself does not move
\* the rows; the re-scroll then runs on top of that.
\*
\* The promise (docs/design/ui-zoom.md, sections 1 and 5): a zoom step
\* keeps the commit at the top of the history at the top (`TopKept`, once
\* no re-scroll is pending and the user has not scrolled since).
\*
\* Rows are indices; `cut` says the top row is partly scrolled out of
\* view (the usual case after a trackpad scroll). Steps that interleave:
\* the user's scroll, a layout reporting viewable items, a zoom step (the
\* effect reads `visible` and arms the timeout), the timeout's scroll.
\*
\* Mode = "code": `visible.0`, the first row in full view, to the top.
\* Mode = "first": a suggested fix: the first row in view (in full or
\*   not) and how far it is cut, kept (or no re-scroll: nsh keeps it).
EXTENDS Naturals, FiniteSets

CONSTANTS Rows, MaxSteps, Mode

VARIABLES
    top,      \* the first row in view (any part of it)
    cut,      \* that row is partly out of view at the top
    visible,  \* `visible`'s first row as the last viewable report said, or 0 (None)
    fresh,    \* the report is of the current scroll (no layout pending)
    pending,  \* rows the armed timeouts scroll to, with cut: <<row, cut>>
    steps,
    anchor,   \* the top row (and cut) when the first step of this run came, or <<0, FALSE>>
    scrolled  \* the user scrolled after `anchor` was taken

vars == <<top, cut, visible, fresh, pending, steps, anchor, scrolled>>

R == 1..Rows

TypeOK ==
    /\ top \in R /\ cut \in BOOLEAN
    /\ visible \in 0..(Rows + 1) /\ fresh \in BOOLEAN
    /\ pending \subseteq (0..(Rows + 1)) \X BOOLEAN
    /\ steps \in 0..MaxSteps
    /\ anchor \in (0..Rows) \X BOOLEAN
    /\ scrolled \in BOOLEAN

Init ==
    /\ top \in R /\ cut \in BOOLEAN
    /\ visible = 0 /\ fresh = FALSE
    /\ pending = {} /\ steps = 0 /\ anchor = <<0, FALSE>> /\ scrolled = FALSE

\* The user scrolls (trackpad, keys).
UserScroll(t, c) ==
    /\ top' = t /\ cut' = c /\ fresh' = FALSE
    /\ scrolled' = (anchor[1] # 0)
    /\ UNCHANGED <<visible, pending, steps, anchor>>

\* A layout: on_viewable_items_change, `visible.replace(v.viewable)`.
Report ==
    /\ ~fresh
    /\ visible' = IF cut THEN top + 1 ELSE top
    /\ fresh' = TRUE
    /\ UNCHANGED <<top, cut, pending, steps, anchor, scrolled>>

\* A zoom step: nsh keeps the first visible row where it is (top, cut
\* unchanged); the effect reads `visible` (None: nothing) and arms the
\* set_timeout(ZERO). Mode "first" captures the first row in view.
Step ==
    /\ steps < MaxSteps
    /\ steps' = steps + 1
    /\ anchor' = IF anchor[1] = 0 THEN <<top, cut>> ELSE anchor
    /\ pending' = IF Mode = "first" THEN pending \cup {<<top, cut>>}
                  ELSE IF visible = 0 THEN pending ELSE pending \cup {<<visible, FALSE>>}
    /\ fresh' = FALSE
    /\ UNCHANGED <<top, cut, visible, scrolled>>

\* The timeout: list.scroll_to_index(row, 0 %, 0) (Mode "first": with the
\* cut it had).
Fire(p) ==
    /\ p \in pending
    /\ pending' = pending \ {p}
    /\ top' = IF p[1] > Rows THEN Rows ELSE p[1]
    /\ cut' = p[2]
    /\ fresh' = FALSE
    /\ UNCHANGED <<visible, steps, anchor, scrolled>>

Next ==
    \/ \E t \in R, c \in BOOLEAN : UserScroll(t, c)
    \/ Report
    \/ Step
    \/ \E p \in pending : Fire(p)

Spec == Init /\ [][Next]_vars

TopKept ==
    (anchor[1] # 0 /\ pending = {} /\ ~scrolled) => top = anchor[1]
====
