---- MODULE DiffClose ----
\* The diff viewer's exit (src/shell/diff.rs, shell/mod.rs).
\*
\* DiffMotion::close (Escape via Store::step_back, the pane's back
\* button) spawns a task: it plays the pane's exit (motion::exit, FAST:
\* opacity 1 -> 0, x 0 -> SLIDE, and the motion stays where it ends),
\* awaits it, then calls Store::close_diff only if Store.diff is still the
\* source it started with ("another diff opened meanwhile: that one
\* stays"). diff_pane plays its entrance only when it is made, which
\* mod.rs's `when(diff.is_some())` does on None -> Some; Some(A) ->
\* Some(B) keeps the pane, and its motion, as they are. Store::open_diff
\* returns at once if the source is already the open one. The task is
\* spawned from a handler inside repository(), so a tab switch cancels it.
\*
\* The promise: once no exit is playing, the middle pane shows the diff
\* the user last asked for (ShowsAsked), and an open diff's pane can be
\* seen (VisibleWhenOpen).
\*
\* Fixed = FALSE is the code as written (DiffCloseAsWritten.cfg: must
\* fail). Fixed = TRUE is a suggested fix (DiffClose.cfg): Store::open_diff
\* (or an effect on Store.diff in diff_pane) stops a pending exit
\* (a close generation the task checks) and plays the entrance again, and
\* the task runs under Store.owner.
EXTENDS Integers

CONSTANTS Fixed, Sources, MaxTasks

None == "none"

VARIABLES
    diff,     \* Store.diff
    visible,  \* where the pane's motion rests: TRUE entered, FALSE exited
    exits,    \* close tasks alive: a function task id -> [src, view]
    asked,    \* what the user last asked for: a source, or None (closed)
    tab,      \* "this" or "other"
    nextId

vars == <<diff, visible, exits, asked, tab, nextId>>

Init ==
    /\ diff = None /\ visible = TRUE /\ exits = [i \in {} |-> 0]
    /\ asked = None /\ tab = "this" /\ nextId = 1

Remove(f, k) == [i \in DOMAIN f \ {k} |-> f[i]]
Add(f, k, v) == [i \in DOMAIN f \cup {k} |-> IF i = k THEN v ELSE f[i]]

\* A file row or "all changes" -> Store::open_diff(s). If no diff was
\* open, mod.rs makes diff_pane, which plays its entrance.
Open(s) ==
    /\ tab = "this"
    /\ asked' = s
    /\ IF diff = s
         THEN /\ UNCHANGED <<diff, nextId>>
              /\ IF Fixed THEN exits' = [i \in {} |-> 0] /\ visible' = TRUE
                          ELSE UNCHANGED <<exits, visible>>
         ELSE /\ diff' = s
              /\ UNCHANGED nextId
              /\ IF diff = None \/ Fixed
                   THEN visible' = TRUE
                   ELSE UNCHANGED visible
              /\ IF Fixed THEN exits' = [i \in {} |-> 0] ELSE UNCHANGED exits
    /\ UNCHANGED tab

\* Escape -> Store::step_back, or the back button -> DiffMotion::close:
\* the exit starts (and, untimed, is taken to land at its end now).
Close ==
    /\ tab = "this" /\ diff /= None
    /\ nextId <= MaxTasks
    /\ exits' = Add(exits, nextId, [src |-> diff, view |-> ~Fixed])
    /\ nextId' = nextId + 1
    /\ visible' = FALSE
    /\ asked' = None
    /\ UNCHANGED <<diff, tab>>

\* The exit's AnimationEnd resolves; the guard, then Store::close_diff.
ExitDone(k) ==
    /\ exits' = Remove(exits, k)
    /\ IF diff = exits[k].src THEN diff' = None ELSE UNCHANGED diff
    /\ UNCHANGED <<visible, asked, tab, nextId>>

\* Another tab shown: repository()'s owner goes, with the view's tasks.
SwitchAway ==
    /\ tab = "this"
    /\ tab' = "other"
    /\ exits' = [i \in {k \in DOMAIN exits : ~exits[k].view} |-> exits[i]]
    /\ UNCHANGED <<diff, visible, asked, nextId>>

\* Shown again: repository() made again with a new DiffMotion; diff_pane
\* (if Store.diff is Some) plays its entrance.
SwitchBack ==
    /\ tab = "other"
    /\ tab' = "this"
    /\ visible' = TRUE
    /\ UNCHANGED <<diff, exits, asked, nextId>>

Next ==
    \/ \E s \in Sources : Open(s)
    \/ Close
    \/ \E k \in DOMAIN exits : ExitDone(k)
    \/ SwitchAway \/ SwitchBack

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ diff \in Sources \cup {None}
    /\ asked \in Sources \cup {None}
    /\ visible \in BOOLEAN
    /\ DOMAIN exits \subseteq 1..MaxTasks
    /\ tab \in {"this", "other"}

Settled == DOMAIN exits = {} /\ tab = "this"

\* With no exit playing, the middle pane holds what the user asked for.
ShowsAsked == Settled => diff = asked

\* An open diff's pane is not left faded out.
VisibleWhenOpen == (Settled /\ diff /= None) => visible
====
