---- MODULE KeyBindList ----
\* Which window binding takes ↓ while a file list in the details, the
\* changes or a stash row has the keyboard (nsh 0.9 `Keymap::find_with`:
\* the newest binding of the keystroke that may fire wins).
\*
\* - H: the history's ↓ (src/shell/history.rs `commit_list` ->
\*   src/shell/keys.rs `bind_while(CommandId::HistoryNext, .., live, ..)`),
\*   `When::NotEditing`, not for_focus. Its handler acts while `browsing()`,
\*   which is TRUE here (no Settings, prompt, diff, file view, palette):
\*   ↓ then moves the history's selection to the next commit.
\*   `bind_while`'s effect reads `prefs.keymap`, `prefs.recording` and
\*   `live`: each change drops H and makes it again, newest.
\*   Before this change H was made once, in commit_list's body (oldest).
\* - L: the list's ↓ (src/shell/details.rs `file_list` -> `step_keys`,
\*   `on_key_with("down", for_focus)` in an effect on its own `focused`):
\*   made when a row of the list takes the keyboard.
\*
\* Promise (ListArrowsWork): while a row of a file list has the keyboard,
\* ↓ moves to the next file (and does not change the selected commit).
\*
\* Fix = FALSE is the code. Fix = TRUE is a suggested fix: H is not live
\* while a file list has the keyboard (a tracked signal in `live`), or
\* `bind_while` does not remake H on keymap changes that leave its keys.
EXTENDS Naturals, Sequences

CONSTANTS MaxReloads, MaxCovers, Fix

VARIABLES stack, lFocused, covered, reloads, covers, lost

vars == <<stack, lFocused, covered, reloads, covers, lost>>

Drop(s, b) == SelectSeq(s, LAMBDA x : x # b)
Push(s, b) == Append(Drop(s, b), b)

HLive(lf, cov) == ~cov /\ ~(Fix /\ lf)
WithH(s, lf, cov) == IF HLive(lf, cov) THEN Push(s, "H") ELSE Drop(s, "H")

Init == stack = <<"H">> /\ lFocused = FALSE /\ covered = FALSE
     /\ reloads = 0 /\ covers = 0 /\ lost = FALSE

TypeOK == /\ \A i \in 1..Len(stack) : stack[i] \in {"H", "L"}
          /\ lFocused \in BOOLEAN /\ covered \in BOOLEAN
          /\ reloads \in 0..MaxReloads /\ covers \in 0..MaxCovers /\ lost \in BOOLEAN

\* A click or Return (HistoryOpenDetails) puts the keyboard on a file row:
\* `focused` true, the list's effect makes L. Under the code `live` does not
\* read the list's focus, so H is not remade.
FocusList == /\ ~lFocused /\ ~covered
             /\ lFocused' = TRUE
             /\ stack' = IF Fix THEN Drop(Push(stack, "L"), "H") ELSE Push(stack, "L")
             /\ UNCHANGED <<covered, reloads, covers, lost>>

\* Escape (store.rs: in_details -> history) or a click elsewhere.
BlurList == /\ lFocused /\ ~covered
            /\ lFocused' = FALSE
            /\ stack' = IF Fix THEN WithH(Drop(stack, "L"), FALSE, FALSE) ELSE Drop(stack, "L")
            /\ UNCHANGED <<covered, reloads, covers, lost>>

\* ⌘K: the palette opens and takes the keyboard (`live` false: H dropped;
\* the row blurs: L dropped).
Cover == /\ ~covered /\ covers < MaxCovers
         /\ covered' = TRUE /\ covers' = covers + 1 /\ lFocused' = FALSE
         /\ stack' = Drop(Drop(stack, "H"), "L")
         /\ UNCHANGED <<reloads, lost>>

\* The palette's Escape gives the keyboard back to the row before
\* `palette::is_open` turns false (an ordering the code does not fix;
\* not confirmed on macOS).
RestoreFirst == /\ covered /\ ~lFocused
                /\ lFocused' = TRUE /\ stack' = Push(stack, "L")
                /\ UNCHANGED <<covered, reloads, covers, lost>>

\* `palette::is_open` false: `live` true again, bind_while remakes H newest.
Uncover == /\ covered
           /\ covered' = FALSE
           /\ stack' = WithH(stack, lFocused, FALSE)
           /\ UNCHANGED <<lFocused, reloads, covers, lost>>

\* Prefs::watch_keymap -> apply_read sets prefs.keymap (a hand edit).
Reload == /\ reloads < MaxReloads
          /\ reloads' = reloads + 1
          /\ stack' = WithH(stack, lFocused, covered)
          /\ UNCHANGED <<lFocused, covered, covers, lost>>

\* ↓ with a file row focused.
Press == /\ lFocused /\ ~covered /\ Len(stack) > 0
         /\ lost' = (lost \/ stack[Len(stack)] = "H")
         /\ UNCHANGED <<stack, lFocused, covered, reloads, covers>>

Next == FocusList \/ BlurList \/ Cover \/ RestoreFirst \/ Uncover \/ Reload \/ Press

ListArrowsWork == ~lost
====
