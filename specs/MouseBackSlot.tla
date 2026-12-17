---- MODULE MouseBackSlot ----
\* The mouse's Back button (0.1.30, nsh 0.10's `on_aux_click`;
\* docs/design/nsh-0.10.md, 4.1). `window()` (src/shell/mod.rs) hears the
\* button over every pane and calls `MouseBack::press`, which calls the Back
\* the shown repository pane registered. `repository()` registers it in its
\* body with `MouseBack::set` (token = the slot's token + 1, or 1 when the
\* slot is empty) and `cleanup(back.clear(token))` clears the slot only if
\* it still holds that token.
\*
\* The pane lives in `window()`'s `dynamic(move || shown.get() ...)`: when
\* the shown tab changes, the old pane is disposed and the new one made in
\* the same run (in either order: the model allows both); with no tab left,
\* the old pane goes and `empty()` takes its place.
\*
\* Promise: the Back the window calls is the shown pane's (ShownHeard), and
\* never a disposed pane's (NoDeadBack).
\*
\* Mode: "dynamic" (the code: one `dynamic`, so at most the old and the new
\* pane overlap within one run); "overlap" (a pane may outlive the next one
\* being made and the one after, as an exit motion on the pane would allow:
\* the code's token scheme, must fail); "counter" (a token from a counter
\* that never goes back, under "overlap": passes).
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Panes, Mode

NoPane == 0
\* The empty slot.
None == [token |-> 0, owner |-> NoPane]

VARIABLES
    alive,   \* the repository panes made and not yet disposed
    made,    \* every pane made so far
    shown,   \* the pane `dynamic` shows now (NoPane: no tab)
    slot,    \* MouseBack's slot: [token, owner], or None
    token,   \* each made pane's token (its `cleanup` closure's)
    counter  \* "counter" mode's next token

vars == <<alive, made, shown, slot, token, counter>>

\* MouseBack::set, in `repository()`'s body.
SetFor(p) ==
    LET t == IF Mode = "counter" THEN counter + 1
             ELSE IF slot = None THEN 1 ELSE slot.token + 1
    IN /\ slot' = [token |-> t, owner |-> p]
       /\ token' = token @@ (p :> t)
       /\ counter' = t

\* `cleanup(move || back.clear(token))`, as pane p is disposed (from slot s).
ClearFor(p, s) == IF s # None /\ s.token = token[p] THEN None ELSE s

\* `dynamic` runs: the old pane is disposed, then the new one is made.
SwitchOldFirst(p) ==
    /\ Mode = "dynamic"
    /\ p \in Panes \ made
    /\ LET s1 == IF shown = NoPane THEN slot ELSE ClearFor(shown, slot)
           t == IF s1 = None THEN 1 ELSE s1.token + 1
       IN /\ slot' = [token |-> t, owner |-> p]
          /\ token' = token @@ (p :> t)
    /\ alive' = (alive \ {shown}) \cup {p}
    /\ made' = made \cup {p}
    /\ shown' = p
    /\ UNCHANGED counter

\* The same run the other way: the new pane is made, then the old disposed.
SwitchNewFirst(p) ==
    /\ Mode = "dynamic"
    /\ p \in Panes \ made
    /\ LET t == IF slot = None THEN 1 ELSE slot.token + 1
           s1 == [token |-> t, owner |-> p]
           tk == token @@ (p :> t)
       IN /\ token' = tk
          /\ slot' = IF shown = NoPane THEN s1
                     ELSE IF s1 # None /\ s1.token = tk[shown] THEN None ELSE s1
    /\ alive' = (alive \ {shown}) \cup {p}
    /\ made' = made \cup {p}
    /\ shown' = p
    /\ UNCHANGED counter

\* The last tab closed: the shown pane goes, `empty()` instead.
CloseLast ==
    /\ Mode = "dynamic"
    /\ shown # NoPane
    /\ slot' = ClearFor(shown, slot)
    /\ alive' = alive \ {shown}
    /\ shown' = NoPane
    /\ UNCHANGED <<made, token, counter>>

\* "overlap"/"counter": a pane is made (and shown) while others still live.
Make(p) ==
    /\ Mode \in {"overlap", "counter"}
    /\ p \in Panes \ made
    /\ SetFor(p)
    /\ alive' = alive \cup {p}
    /\ made' = made \cup {p}
    /\ shown' = p

\* "overlap"/"counter": a pane is disposed, whenever (the shown one: no
\* tab is shown).
Dispose(p) ==
    /\ Mode \in {"overlap", "counter"}
    /\ p \in alive
    /\ slot' = ClearFor(p, slot)
    /\ alive' = alive \ {p}
    /\ shown' = IF shown = p THEN NoPane ELSE shown
    /\ UNCHANGED <<made, token, counter>>

Init ==
    /\ alive = {} /\ made = {} /\ shown = NoPane /\ slot = None
    /\ token = <<>> /\ counter = 0

Next ==
    \/ \E p \in Panes : SwitchOldFirst(p) \/ SwitchNewFirst(p) \/ Make(p) \/ Dispose(p)
    \/ CloseLast

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ alive \subseteq made /\ made \subseteq Panes
    /\ shown \in Panes \cup {NoPane}
    /\ slot = None \/ (slot.owner \in made /\ slot.token \in Nat)

\* The window's Back is the shown pane's.
ShownHeard == shown # NoPane => (slot # None /\ slot.owner = shown)
\* Never a disposed pane's.
NoDeadBack == slot # None => slot.owner \in alive
====
