---- MODULE KeyBindOrder ----
\* Which window binding takes ↓ (nsh `Keymap::find_with`: the newest
\* binding of the keystroke that may fire wins, and takes the key whatever
\* its handler then does).
\*
\* Two bindings of ↓ live at once while the file view is open:
\* - H: the history's (src/shell/history.rs `commit_list` -> src/shell/keys.rs
\*   `bind(CommandId::HistoryNext, ..)`), `When::NotEditing`. The history
\*   stays mounted under the file view (src/shell/mod.rs). Its handler acts
\*   only while `browsing()`, which is false while the file view is open:
\*   then the key is used up for nothing. `keys::bind` makes it in an effect
\*   that reads `prefs.keymap` and `prefs.recording`: every keymap change,
\*   and every recording ending, drops it and makes it again, newest.
\* - F: FILE HISTORY's list (src/shell/file_view.rs `file_history_column`),
\*   `on_key_with("down", for_focus)` in an effect on its own `focused`:
\*   made when the list takes the keyboard, dropped when it loses it.
\*
\* The promise (FileArrowsWork): while FILE HISTORY's list has the keyboard,
\* ↓ moves its selection.
\*
\* A keymap change reaches the bindings with the list still focused only
\* from `Prefs::watch_keymap` (a hand edit of keymap.json, read every 2 s):
\* a change on the Shortcuts page needs the keyboard in Settings, which
\* blurs the list, and its return makes F newest again.
\*
\* Gate = FALSE is the code. Gate = TRUE is a suggested fix: the history's
\* bindings are made only while it is browsing (the effect in `keys::bind`
\* also reads a tracked `live` condition: no file view, diff, Settings,
\* palette or prompt), so they never compete with the file view's.
EXTENDS Naturals, Sequences

CONSTANTS MaxReloads, MaxRecords, Gate

VARIABLES
    stack,      \* the bindings of ↓, oldest first
    fileOpen,   \* store.inspect().open is Some
    fFocused,   \* FILE HISTORY's list has the keyboard (`focused`)
    inSettings, \* Settings is shown and has the keyboard
    recording,  \* prefs.recording
    reloads,    \* hand edits applied by the watcher so far
    records,    \* recordings started so far
    lost        \* a ↓ on the focused list went to H

vars == <<stack, fileOpen, fFocused, inSettings, recording, reloads, records, lost>>

Drop(s, b) == SelectSeq(s, LAMBDA x : x # b)
Push(s, b) == Append(Drop(s, b), b)

\* Whether keys::bind's effect has H made, given the other state.
HLive(open, rec) == ~rec /\ ~(Gate /\ open)
WithH(s, open, rec) == IF HLive(open, rec) THEN Push(s, "H") ELSE Drop(s, "H")

Init ==
    /\ stack = <<"H">> /\ fileOpen = FALSE /\ fFocused = FALSE
    /\ inSettings = FALSE /\ recording = FALSE
    /\ reloads = 0 /\ records = 0 /\ lost = FALSE

TypeOK ==
    /\ \A i \in 1..Len(stack) : stack[i] \in {"H", "F"}
    /\ fileOpen \in BOOLEAN /\ fFocused \in BOOLEAN /\ inSettings \in BOOLEAN
    /\ recording \in BOOLEAN /\ reloads \in 0..MaxReloads /\ records \in 0..MaxRecords
    /\ lost \in BOOLEAN

\* File History from a file row: the list opens and takes the keyboard.
OpenFile ==
    /\ ~fileOpen /\ ~inSettings
    /\ fileOpen' = TRUE /\ fFocused' = TRUE
    /\ stack' = Push(IF Gate THEN Drop(stack, "H") ELSE stack, "F")
    /\ UNCHANGED <<inSettings, recording, reloads, records, lost>>

\* Escape closes the file view.
CloseFile ==
    /\ fileOpen /\ ~inSettings
    /\ fileOpen' = FALSE /\ fFocused' = FALSE
    /\ stack' = WithH(Drop(stack, "F"), FALSE, recording)
    /\ UNCHANGED <<inSettings, recording, reloads, records, lost>>

\* ⌘, (or a click elsewhere): the list loses the keyboard.
OpenSettings ==
    /\ ~inSettings
    /\ inSettings' = TRUE /\ fFocused' = FALSE
    /\ stack' = Drop(stack, "F")
    /\ UNCHANGED <<fileOpen, recording, reloads, records, lost>>

CloseSettings ==
    /\ inSettings /\ ~recording
    /\ inSettings' = FALSE
    /\ UNCHANGED <<stack, fileOpen, fFocused, recording, reloads, records, lost>>

\* A click on the list (or Settings closing gives it back the keyboard).
FocusFile ==
    /\ fileOpen /\ ~fFocused /\ ~inSettings
    /\ fFocused' = TRUE /\ stack' = Push(stack, "F")
    /\ UNCHANGED <<fileOpen, inSettings, recording, reloads, records, lost>>

\* Ctl::start on the Shortcuts page: `prefs.recording` true, keys::bind drops H.
StartRecord ==
    /\ inSettings /\ ~recording /\ records < MaxRecords
    /\ recording' = TRUE /\ records' = records + 1
    /\ stack' = Drop(stack, "H")
    /\ UNCHANGED <<fileOpen, fFocused, inSettings, reloads, lost>>

\* A key recorded, Escape, Delete: `prefs.recording` false, keys::bind reruns.
StopRecord ==
    /\ recording
    /\ recording' = FALSE
    /\ stack' = WithH(stack, fileOpen, FALSE)
    /\ UNCHANGED <<fileOpen, fFocused, inSettings, reloads, records, lost>>

\* watch_keymap -> apply_read sets prefs.keymap: keys::bind's effect reruns.
Reload ==
    /\ reloads < MaxReloads
    /\ reloads' = reloads + 1
    /\ stack' = WithH(stack, fileOpen, recording)
    /\ UNCHANGED <<fileOpen, fFocused, inSettings, recording, records, lost>>

\* ↓ with the list focused: the newest binding takes it.
Press ==
    /\ fFocused /\ ~inSettings /\ Len(stack) > 0
    /\ lost' = (lost \/ stack[Len(stack)] = "H")
    /\ UNCHANGED <<stack, fileOpen, fFocused, inSettings, recording, reloads, records>>

Next == OpenFile \/ CloseFile \/ OpenSettings \/ CloseSettings \/ FocusFile
     \/ StartRecord \/ StopRecord \/ Reload \/ Press

Spec == Init /\ [][Next]_vars

FileArrowsWork == ~lost
====
