---------------------------- MODULE StickyFocus ----------------------------
(***************************************************************************)
(* 0.1.57, the commit's head (docs/design/sticky-commit-head.md):          *)
(* CHANGED FILES' header sticks at the top of the details' scroll, and     *)
(* `focus_row` (src/shell/details.rs) must not leave the row the keyboard *)
(* moves to under it.                                                      *)
(*                                                                         *)
(* Promise: once the keyboard's moves have settled (no `focus_row` task    *)
(* pending, the platform's focus reveal done and reported), the focused    *)
(* file row is not under the stuck header (`NotUnder`) and shows whole     *)
(* in the scroll (`Shown`).                                                *)
(*                                                                         *)
(* Lengths are in units of 4 pt: a row R = 7 (28 pt), the header H = 10    *)
(* (40 pt), the scroll's viewport VH. Row r's top is at r * R in the       *)
(* list; the header sits in the flow at [-H, 0) and `Above` units of the   *)
(* message and CHECKS come before it. `v` is the native scroll offset      *)
(* (AppKit), `seen` the offset nsh-core's layout knows (what              *)
(* `ElementRef::measure` answers from), which lags `v` while the native    *)
(* reveal animates until the platform reports it.                          *)
(***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS
    N,          \* rows in the file list
    R,          \* a row's height
    H,          \* the stuck header's height (Stuck.inset, PANE_HEADER)
    VH,         \* the scroll viewport's height (under the head)
    Above,      \* content above row 0, the header included (>= H)
    Made,       \* rows made past each viewport edge (virtualization)
    MaxPresses, \* ↑ / ↓ presses
    Stuck,      \* TRUE: focus_row spawns the measure-then-scroll task (0.1.57)
    Fix,        \* TRUE: the task scrolls only if its row still has the keyboard
    Fifo,       \* TRUE: tasks resume in the order they were spawned
    Enter,      \* "none": no ↩; "code": ↩ in the history focuses the first
                \* file row with `row.focus()` (body's `focus().details`
                \* effect); "fix": it goes through `focus_row(0)`
    Atomic,     \* TRUE: a task's answer and its resume are one step (nothing
                \* runs between the measured commit and the scroll it sends)
    InPlace     \* TRUE (suggested fix): the row is focused with
                \* `focus_in_place` (no platform reveal) and the task also
                \* scrolls a row past the bottom to the end, `scroll_to_index(i, 100 %)`

None == -1000

VMin == -Above
VMax == IF N * R - VH > VMin THEN N * R - VH ELSE VMin
Clamp(x) == IF x < VMin THEN VMin ELSE IF x > VMax THEN VMax ELSE x
Rows == 0 .. N - 1

\* The stuck header's top in the list's coordinates: in its place while
\* the scroll has not reached it, else at the viewport's top.
Under(r, off) == r * R < (IF off > -H THEN off ELSE -H) + H
Shown(r, off) == r * R >= off /\ r * R + R <= off + VH

VARIABLES focus, v, seen, anim, tasks, presses
vars == <<focus, v, seen, anim, tasks, presses>>

TypeOK ==
    /\ focus \in Rows
    /\ v \in VMin .. VMax /\ seen \in VMin .. VMax
    /\ anim \in (VMin .. VMax) \cup {None}
    /\ tasks \in Seq([i : Rows, ph : {"measure", "act"}, under : BOOLEAN, below : BOOLEAN])
    /\ presses \in 0 .. MaxPresses

Init ==
    /\ focus \in Rows
    /\ v \in VMin .. VMax
    /\ ~Under(focus, v) /\ Shown(focus, v)
    /\ seen = v
    /\ anim = None
    /\ tasks = <<>>
    /\ presses = 0

\* nsh-platform-macos `scroll::reveal` from `becomeFirstResponder` (the
\* row's `focus()`): the least scroll that shows the row whole, from where
\* a running animation is headed; it knows nothing of sticky headers.
RevealTo(r) ==
    LET base == IF anim = None THEN v ELSE anim
        to == IF r * R < base THEN Clamp(r * R)
              ELSE IF r * R + R > base + VH THEN Clamp(r * R + R - VH)
              ELSE base
    IN IF to = base THEN anim ELSE to

\* nsh-core's virtualization: the rows near the viewport it knows.
IsMade(r) == r * R + R > seen - Made * R /\ r * R < seen + VH + Made * R

\* `step_keys`' ↑ / ↓ handler -> `focus_row(i)`.
Press(d) ==
    /\ presses < MaxPresses
    /\ LET to == IF focus + d < 0 THEN 0 ELSE IF focus + d > N - 1 THEN N - 1 ELSE focus + d
       IN IF IsMade(to)
          THEN \* `row.focus()` (reveal) and, with a Stuck context, `spawn`.
               /\ focus' = to
               /\ anim' = IF InPlace THEN anim ELSE RevealTo(to)
               /\ tasks' = IF Stuck THEN Append(tasks, [i |-> to, ph |-> "measure", under |-> FALSE, below |-> FALSE]) ELSE tasks
               /\ UNCHANGED <<v, seen>>
          ELSE \* Not made: `scroll_to_index(i, 50 %)`, then focused in a
               \* zero timeout (its reveal finds it shown).
               /\ focus' = to
               /\ v' = Clamp(to * R + R \div 2 - VH \div 2)
               /\ seen' = v'
               /\ anim' = None
               /\ UNCHANGED tasks
    /\ presses' = presses + 1

\* ↩ in the history (`Store::focus().details` bumped): `body`'s effect
\* focuses the first file row in a zero timeout, if it is made, with
\* `row.focus()` (the platform's reveal); else View all changes, in the
\* stuck header itself (always shown, left out).
EnterFirst ==
    /\ Enter # "none"
    /\ presses < MaxPresses
    /\ IsMade(0)
    /\ focus' = 0
    /\ anim' = IF InPlace /\ Enter = "fix" THEN anim ELSE RevealTo(0)
    /\ tasks' = IF Enter = "fix" /\ Stuck
                THEN Append(tasks, [i |-> 0, ph |-> "measure", under |-> FALSE, below |-> FALSE])
                ELSE tasks
    /\ presses' = presses + 1
    /\ UNCHANGED <<v, seen>>

\* The native reveal animation runs (300 ms): the offset moves part of
\* the way, or lands.
AnimTick ==
    /\ anim # None
    /\ \E to \in VMin .. VMax :
        /\ IF v < anim THEN v < to /\ to <= anim ELSE anim <= to /\ to < v
        /\ v' = to
        /\ anim' = IF to = anim THEN None ELSE anim
    /\ UNCHANGED <<focus, seen, tasks, presses>>

\* The platform reports the scroll offset to the core (onScroll).
Report ==
    /\ seen # v
    /\ seen' = v
    /\ UNCHANGED <<focus, v, anim, tasks, presses>>

CanGo(k, ph) ==
    /\ tasks[k].ph = ph
    /\ Fifo => \A j \in 1 .. k - 1 : ph = "measure" /\ tasks[j].ph = "act"

\* The task's `row.measure().await` (the pane's is constant): the core's
\* layout of the commit it goes out with.
Measure(k) ==
    /\ CanGo(k, "measure")
    /\ tasks' = [tasks EXCEPT ![k] = [@ EXCEPT !.ph = "act", !.under = tasks[k].i * R - seen < H,
                                                      !.below = tasks[k].i * R + R - seen > VH]]
    /\ UNCHANGED <<focus, v, seen, anim, presses>>

\* The task's scroll, from what it measured; the task ends.
ActOn(t, k) ==
    /\ IF t.under /\ (Fix => t.i = focus)
       THEN /\ v' = Clamp(t.i * R - H)
            /\ seen' = v'
            /\ anim' = None
       ELSE IF InPlace /\ t.below /\ (Fix => t.i = focus)
       THEN /\ v' = Clamp(t.i * R + R - VH)
            /\ seen' = v'
            /\ anim' = None
       ELSE UNCHANGED <<v, seen, anim>>
    /\ tasks' = [j \in 1 .. Len(tasks) - 1 |-> IF j < k THEN tasks[j] ELSE tasks[j + 1]]
    /\ UNCHANGED <<focus, presses>>

\* The task resumes: `scroll_to_index(i, 0 %, inset)` when the row was
\* under the header. The core resolves it to a ScrollTo that interrupts
\* the running animation.
Act(k) ==
    /\ tasks[k].ph = "act"
    /\ Fifo => k = 1
    /\ ActOn(tasks[k], k)

Step(k) ==
    /\ Atomic
    /\ tasks[k].ph = "measure"
    /\ Fifo => k = 1
    /\ ActOn([tasks[k] EXCEPT !.under = tasks[k].i * R - seen < H,
                              !.below = tasks[k].i * R + R - seen > VH], k)

Next ==
    \/ \E d \in {-1, 1} : Press(d)
    \/ EnterFirst
    \/ AnimTick
    \/ Report
    \/ \E k \in 1 .. Len(tasks) : (~Atomic /\ (Measure(k) \/ Act(k))) \/ Step(k)

Spec == Init /\ [][Next]_vars

Settled == tasks = <<>> /\ anim = None /\ seen = v

NotUnder == Settled => ~Under(focus, v)
Shown_ == Settled => Shown(focus, v)
=============================================================================
