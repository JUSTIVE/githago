---- MODULE KeyBindCount ----
\* Round 3 of KeyBindList: the fix as the code now has it, step by step.
\*
\* - H: the history's ↓ (src/shell/history.rs `commit_list` ->
\*   src/shell/keys.rs `bind_while(CommandId::HistoryNext, .., live, ..)`),
\*   not for_focus. `live` now reads `store.focus().lists.get() == 0`
\*   (tracked) besides the covers (palette, prompt, diff, Settings).
\*   Its effect reruns on `prefs.keymap`, `live`'s reads: each rerun drops H
\*   and, if live, makes it again, newest.
\* - L_A, L_B: two file lists' ↓ (src/shell/details.rs `file_list` and
\*   `tree_list`, each `on_key_with("down", for_focus)` in an effect on the
\*   list's own `focused`). In the same effect `hold_keyboard()` adds 1 to
\*   `lists` and registers a `cleanup` that takes 1 off when the effect
\*   reruns or goes.
\* - `focused` is set by `on_focus_in` / `on_focus_out` on the list's
\*   container (nsh: leaving to another element, to none, or the element
\*   removed). The two events of one move are delivered in either order,
\*   and effects may run between them; a key is handled only once every
\*   event and effect of the round has run (Quiet).
\*
\* Promises:
\*   ListArrowsWork:   while a row of a file list has the keyboard, ↓ goes
\*                     to that list's binding (not to the history's).
\*   HistoryKeysWork:  once nothing covers the history and no file list has
\*                     the keyboard, the history's ↓ is bound.
\*
\* Constants (the code: UseCount = TRUE, Counted = Lists, Cleanup = TRUE):
\*   UseCount  `live` reads `lists` (FALSE = round 2's code)
\*   Counted   the lists whose effect calls hold_keyboard()
\*   Cleanup   hold_keyboard registers its decrement
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS MaxReloads, MaxMoves, MaxCovers, UseCount, Counted, Cleanup

Lists == {"A", "B"}
Places == {"none", "hist", "A", "B"}

VARIABLES
    focus,     \* where the keyboard is
    fd,        \* fd[l]: list l's `focused` signal
    held,      \* held[l]: list l's effect has counted itself in
    bound,     \* bound[l]: list l's effect has L_l made
    lists,     \* store.focus().lists
    dirty,     \* dirty[l]: list l's effect is scheduled to rerun
    dirtyH,    \* bind_while's effect for H is scheduled to rerun
    covered,   \* palette / prompt / diff / Settings open
    stack,     \* the bindings of ↓, oldest first
    reloads, moves, covers, lostList, lostHist

vars == <<focus, fd, held, bound, lists, dirty, dirtyH, covered, stack,
          reloads, moves, covers, lostList, lostHist>>

Drop(s, b) == SelectSeq(s, LAMBDA x : x # b)
Push(s, b) == Append(Drop(s, b), b)
LB(l) == "L" \o l

Init ==
    /\ focus = "none" /\ fd = [l \in Lists |-> FALSE]
    /\ held = [l \in Lists |-> FALSE] /\ bound = [l \in Lists |-> FALSE]
    /\ lists = 0 /\ dirty = [l \in Lists |-> FALSE] /\ dirtyH = FALSE
    /\ covered = FALSE /\ stack = <<"H">>
    /\ reloads = 0 /\ moves = 0 /\ covers = 0
    /\ lostList = FALSE /\ lostHist = FALSE

TypeOK ==
    /\ focus \in Places
    /\ fd \in [Lists -> BOOLEAN] /\ held \in [Lists -> BOOLEAN]
    /\ bound \in [Lists -> BOOLEAN] /\ dirty \in [Lists -> BOOLEAN]
    /\ lists \in Nat /\ dirtyH \in BOOLEAN /\ covered \in BOOLEAN
    /\ \A i \in 1..Len(stack) : stack[i] \in {"H", "LA", "LB"}
    /\ lostList \in BOOLEAN /\ lostHist \in BOOLEAN

\* A click, Return (HistoryOpenDetails), Escape (back to the history), a
\* row removed under the keyboard (to none). The covers take the keyboard
\* themselves, so no move while covered.
Move(t) == /\ moves < MaxMoves /\ ~covered /\ t # focus
           /\ focus' = t /\ moves' = moves + 1
           /\ UNCHANGED <<fd, held, bound, lists, dirty, dirtyH, covered, stack,
                          reloads, covers, lostList, lostHist>>

\* on_focus_in / on_focus_out of list l's container: `focused.set(..)`.
Deliver(l) == /\ fd[l] # (focus = l)
              /\ fd' = [fd EXCEPT ![l] = (focus = l)]
              /\ dirty' = [dirty EXCEPT ![l] = TRUE]
              /\ UNCHANGED <<focus, held, bound, lists, dirtyH, covered, stack,
                             reloads, moves, covers, lostList, lostHist>>

\* file_list / tree_list's effect: cleanup (drop L, take 1 off), then if
\* `focused`: hold_keyboard() (add 1), step_keys (make L, newest).
RunList(l) ==
    /\ dirty[l]
    /\ LET off == IF held[l] /\ Cleanup THEN 1 ELSE 0
           on  == IF fd[l] /\ l \in Counted THEN 1 ELSE 0
           n   == (lists - off) + on
       IN /\ lists' = n
          /\ held' = [held EXCEPT ![l] = (fd[l] /\ l \in Counted)]
          /\ dirtyH' = (dirtyH \/ (UseCount /\ n # lists))
    /\ bound' = [bound EXCEPT ![l] = fd[l]]
    /\ stack' = IF fd[l] THEN Push(stack, LB(l)) ELSE Drop(stack, LB(l))
    /\ dirty' = [dirty EXCEPT ![l] = FALSE]
    /\ UNCHANGED <<focus, fd, covered, reloads, moves, covers, lostList, lostHist>>

Live == ~covered /\ (~UseCount \/ lists = 0)

\* bind_while's effect: drop H; if live, make it again (newest).
RunH == /\ dirtyH
        /\ stack' = IF Live THEN Push(stack, "H") ELSE Drop(stack, "H")
        /\ dirtyH' = FALSE
        /\ UNCHANGED <<focus, fd, held, bound, lists, dirty, covered,
                       reloads, moves, covers, lostList, lostHist>>

\* Prefs::watch_keymap -> apply_read sets prefs.keymap (a hand edit).
Reload == /\ reloads < MaxReloads
          /\ reloads' = reloads + 1 /\ dirtyH' = TRUE
          /\ UNCHANGED <<focus, fd, held, bound, lists, dirty, covered, stack,
                         moves, covers, lostList, lostHist>>

\* ⌘K opens the palette, which takes the keyboard; its close gives it back
\* to where it was (the keyboard moves are separate Move steps).
Cover == /\ ~covered /\ covers < MaxCovers
         /\ covered' = TRUE /\ covers' = covers + 1 /\ dirtyH' = TRUE
         /\ focus' = "none"
         /\ UNCHANGED <<fd, held, bound, lists, dirty, stack, reloads, moves,
                        lostList, lostHist>>
Uncover(t) == /\ covered
              /\ covered' = FALSE /\ dirtyH' = TRUE /\ focus' = t
              /\ UNCHANGED <<fd, held, bound, lists, dirty, stack, reloads, moves,
                             covers, lostList, lostHist>>

Quiet == /\ \A l \in Lists : ~dirty[l] /\ fd[l] = (focus = l)
         /\ ~dirtyH

\* nsh find_with: the newest binding that may fire (for_focus ones only
\* while the keyboard is in their owner).
Eligible(b) == b = "H" \/ b = LB(focus)
Winner == LET idx == {i \in 1..Len(stack) : Eligible(stack[i])}
          IN IF idx = {} THEN "none" ELSE stack[CHOOSE i \in idx : \A j \in idx : j <= i]

\* ↓ pressed once everything has settled.
Press == /\ Quiet /\ ~covered
         /\ lostList' = (lostList \/ (focus \in Lists /\ Winner # LB(focus)))
         /\ lostHist' = (lostHist \/ (focus \in {"none", "hist"} /\ Winner # "H"))
         /\ UNCHANGED <<focus, fd, held, bound, lists, dirty, dirtyH, covered,
                        stack, reloads, moves, covers>>

Next == \/ \E t \in Places : Move(t) \/ Uncover(t)
        \/ \E l \in Lists : Deliver(l) \/ RunList(l)
        \/ RunH \/ Reload \/ Cover \/ Press

ListArrowsWork == ~lostList
HistoryKeysWork == ~lostHist
CountExact == Quiet => lists = Cardinality({l \in Counted : focus = l})
====
