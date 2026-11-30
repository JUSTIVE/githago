---- MODULE WorkspaceQuitRace ----
\* The quit write against a save task still in its `blocking` write
\* (src/workspace.rs `Saved::write_newest`, `next_seq`, `Workspace::save`'s
\* loop, the `on_app_quit` listener in `Workspace::new`). WorkspaceSaveQuit
\* makes the quit write one step that ends the process; here the quit write
\* is its own blocking task, and the save task's write can still run while
\* the engine waits for the quit listener (tokio's blocking threads keep
\* running until the process exits).
\*
\* Each list is written as: take WRITTEN's lock (`Lock`), compare its seq
\* with the newest written (`Guard`), write the temporary file (two steps:
\* `std::fs::write` truncates, then writes), rename it over workspace.json,
\* record seq, unlock. seq is the list's version: `next_seq` is taken on the
\* engine thread together with `this.saved()`, so seq order is list order.
\*
\* The code: Lock = TRUE, Guard = TRUE.
\*
\* Promises:
\* - WholeFile: once the process has exited, workspace.json is a whole list.
\* - Newest: once the process has exited after the quit write landed,
\*   workspace.json holds the list as it was at the quit.
EXTENDS Naturals

CONSTANTS MaxChanges, Lock, Guard

Torn == 99
None == 100
W == {"save", "quit"}

VARIABLES mem, file, tmp, written, lock, saving, dirty, seq, pc, phase, qlist
vars == <<mem, file, tmp, written, lock, saving, dirty, seq, pc, phase, qlist>>

Init == /\ mem = 0 /\ file = 0 /\ tmp = None /\ written = 0 /\ lock = "none"
        /\ saving = FALSE /\ dirty = FALSE /\ seq = [w \in W |-> 0]
        /\ pc = [w \in W |-> "idle"] /\ phase = "run" /\ qlist = 0

TypeOK == /\ mem \in 0..MaxChanges /\ file \in (0..MaxChanges) \cup {Torn}
          /\ tmp \in (0..MaxChanges) \cup {Torn, None} /\ written \in 0..MaxChanges
          /\ lock \in W \cup {"none"} /\ saving \in BOOLEAN /\ dirty \in BOOLEAN
          /\ seq \in [W -> 0..MaxChanges]
          /\ pc \in [W -> {"idle", "take", "lock", "check", "trunc", "bytes", "rename", "unlock", "done", "landed"}]
          /\ phase \in {"run", "quitting", "exited"} /\ qlist \in 0..MaxChanges

Alive == phase # "exited"

\* Workspace::show / open / close, then Workspace::save (engine thread).
Change ==
    /\ phase = "run" /\ mem < MaxChanges
    /\ mem' = mem + 1
    /\ IF saving THEN dirty' = TRUE /\ UNCHANGED <<saving, pc>>
                 ELSE saving' = TRUE /\ pc' = [pc EXCEPT !["save"] = "take"] /\ UNCHANGED dirty
    /\ UNCHANGED <<file, tmp, written, lock, seq, phase, qlist>>

\* The save loop's head: dirty cleared, (this.saved(), next_seq()) (engine).
Take ==
    /\ phase = "run" /\ pc["save"] = "take"
    /\ dirty' = FALSE /\ seq' = [seq EXCEPT !["save"] = mem]
    /\ pc' = [pc EXCEPT !["save"] = "lock"]
    /\ UNCHANGED <<mem, file, tmp, written, lock, saving, phase, qlist>>

\* write_newest: WRITTEN.lock() (blocking thread).
Acquire(w) ==
    /\ Alive /\ pc[w] = "lock" /\ (~Lock \/ lock = "none")
    /\ lock' = IF Lock THEN w ELSE lock
    /\ pc' = [pc EXCEPT ![w] = "check"]
    /\ UNCHANGED <<mem, file, tmp, written, saving, dirty, seq, phase, qlist>>

\* `if written > seq { return }`.
Check(w) ==
    /\ Alive /\ pc[w] = "check"
    /\ pc' = [pc EXCEPT ![w] = IF Guard /\ written > seq[w] THEN "unlock" ELSE "trunc"]
    /\ UNCHANGED <<mem, file, tmp, written, lock, saving, dirty, seq, phase, qlist>>

\* Saved::write: std::fs::write(temp) opens with truncate ...
Trunc(w) ==
    /\ Alive /\ pc[w] = "trunc" /\ tmp' = Torn /\ pc' = [pc EXCEPT ![w] = "bytes"]
    /\ UNCHANGED <<mem, file, written, lock, saving, dirty, seq, phase, qlist>>

\* ... then writes the bytes.
Bytes(w) ==
    /\ Alive /\ pc[w] = "bytes" /\ tmp' = seq[w] /\ pc' = [pc EXCEPT ![w] = "rename"]
    /\ UNCHANGED <<mem, file, written, lock, saving, dirty, seq, phase, qlist>>

\* std::fs::rename(temp, file): fails (ignored) if the temp file is gone.
\* Then written = seq.
Rename(w) ==
    /\ Alive /\ pc[w] = "rename"
    /\ IF tmp = None THEN UNCHANGED <<file, tmp>> ELSE file' = tmp /\ tmp' = None
    /\ written' = seq[w]
    /\ pc' = [pc EXCEPT ![w] = "unlock"]
    /\ UNCHANGED <<mem, lock, saving, dirty, seq, phase, qlist>>

Unlock(w) ==
    /\ Alive /\ pc[w] = "unlock"
    /\ lock' = IF lock = w THEN "none" ELSE lock
    /\ pc' = [pc EXCEPT ![w] = "done"]
    /\ UNCHANGED <<mem, file, tmp, written, saving, dirty, seq, phase, qlist>>

\* Back on the engine thread after the save's blocking write.
SaveDone ==
    /\ phase = "run" /\ pc["save"] = "done"
    /\ IF dirty THEN pc' = [pc EXCEPT !["save"] = "take"] /\ UNCHANGED saving
                ELSE pc' = [pc EXCEPT !["save"] = "idle"] /\ saving' = FALSE
    /\ UNCHANGED <<mem, file, tmp, written, lock, dirty, seq, phase, qlist>>

\* on_app_quit: (this.saved(), next_seq()) on the engine thread, then the
\* blocking write. The engine thread runs nothing else from now on.
Quit ==
    /\ phase = "run" /\ phase' = "quitting"
    /\ qlist' = mem /\ seq' = [seq EXCEPT !["quit"] = mem]
    /\ pc' = [pc EXCEPT !["quit"] = "lock"]
    /\ UNCHANGED <<mem, file, tmp, written, lock, saving, dirty>>

QuitLanded == pc["quit"] = "done"

\* The process exits: once the quit write is done, or QUIT_TIMEOUT.
Exit == phase = "quitting" /\ phase' = "exited"
        /\ UNCHANGED <<mem, file, tmp, written, lock, saving, dirty, seq, pc, qlist>>

Next == \/ Change \/ Take \/ SaveDone \/ Quit \/ Exit
        \/ \E w \in W : Acquire(w) \/ Check(w) \/ Trunc(w) \/ Bytes(w) \/ Rename(w) \/ Unlock(w)
Spec == Init /\ [][Next]_vars

WholeFile == phase = "exited" => file # Torn
Newest == (phase = "exited" /\ QuitLanded) => file = qlist
====
