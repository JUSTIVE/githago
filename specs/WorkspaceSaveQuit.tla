---- MODULE WorkspaceSaveQuit ----
\* Saving the tab list (src/workspace.rs `Workspace::save`, `Saved::write`,
\* `Saved::write_newest`, the `on_app_quit` listener in `Workspace::new`)
\* against the app quitting (Cmd-Q, logout: NSApp terminate, which exits
\* the process; tokio's blocking threads are not waited for) or crashing.
\*
\* Each tab shown, opened or closed changes the list on the engine thread
\* (`Change`) and calls `save`: one task at a time (`saving`), a change
\* meanwhile marks the list `dirty`, and the task loops (`TaskTake`: dirty
\* cleared, the list taken). The write runs in `blocking`: `Saved::write`
\* is `std::fs::write`, which truncates workspace.json and then writes it
\* (`Truncate`, `Write`); with Atomic = TRUE it writes a temporary file and
\* renames it over (one step for the file). Sync = TRUE is the code before
\* the change: `save` wrote on the engine thread, so a quit (also handled
\* on the engine thread) came between saves, never during one.
\*
\* QuitWrite = TRUE: as the app quits, the `on_app_quit` listener writes the
\* list as it is then (`write_newest`: atomic, under a lock, and skipped by
\* any older list still in flight, so it is the last to land). One step for
\* the file here; past QUIT_TIMEOUT it would leave the previous whole list.
\* A crash or kill (`Crash`) runs no listener.
\*
\* The code: Atomic = TRUE, QuitWrite = TRUE, Sync = FALSE.
\*
\* The promises, once the app has quit:
\* - WholeFile: workspace.json is a whole list (an empty or cut file reads
\*   as no tabs at all: `Saved::read` falls back to the default).
\* - Newest: after a quit (not a crash), workspace.json holds the list as
\*   it was at the quit.
EXTENDS Naturals

CONSTANTS MaxChanges, Atomic, Sync, QuitWrite

Torn == MaxChanges + 1  \* workspace.json empty or cut (a sentinel, not a list)
VARIABLES mem, file, saving, dirty, taken, pc, quit, how
vars == <<mem, file, saving, dirty, taken, pc, quit, how>>

Init == mem = 0 /\ file = 0 /\ saving = FALSE /\ dirty = FALSE /\ taken = 0
        /\ pc = "idle" /\ quit = FALSE /\ how = "none"

TypeOK == mem \in 0..MaxChanges /\ file \in 0..MaxChanges + 1
          /\ saving \in BOOLEAN /\ dirty \in BOOLEAN /\ taken \in 0..MaxChanges
          /\ pc \in {"idle", "take", "trunc", "write", "done"} /\ quit \in BOOLEAN
          /\ how \in {"none", "quit", "crash"}

\* Workspace::show / open / close, then Workspace::save. Sync: written here.
Change ==
    /\ ~quit /\ mem < MaxChanges
    /\ mem' = mem + 1
    /\ IF Sync
          THEN /\ file' = mem + 1 /\ UNCHANGED <<saving, dirty, taken, pc>>
          ELSE IF saving
                  THEN /\ dirty' = TRUE /\ UNCHANGED <<file, saving, taken, pc>>
                  ELSE /\ saving' = TRUE /\ pc' = "take" /\ UNCHANGED <<file, dirty, taken>>
    /\ UNCHANGED <<quit, how>>

\* The task's loop head: dirty cleared, `this.saved()` taken.
TaskTake ==
    /\ ~quit /\ pc = "take"
    /\ dirty' = FALSE /\ taken' = mem
    /\ pc' = IF Atomic THEN "write" ELSE "trunc"
    /\ UNCHANGED <<mem, file, saving, quit, how>>

\* std::fs::write: open with truncate (blocking thread).
Truncate ==
    /\ ~quit /\ pc = "trunc"
    /\ file' = Torn /\ pc' = "write"
    /\ UNCHANGED <<mem, saving, dirty, taken, quit, how>>

\* The bytes written (or, Atomic, the rename).
Write ==
    /\ ~quit /\ pc = "write"
    /\ file' = taken /\ pc' = "done"
    /\ UNCHANGED <<mem, saving, dirty, taken, quit, how>>

\* Back on the engine thread: again if dirty, else saving = false.
TaskDone ==
    /\ ~quit /\ pc = "done"
    /\ IF dirty THEN pc' = "take" /\ UNCHANGED saving
                ELSE pc' = "idle" /\ saving' = FALSE
    /\ UNCHANGED <<mem, file, dirty, taken, quit, how>>

\* NSApp terminate: the process exits wherever the save task is; with
\* QuitWrite the quit listener writes the list first.
Quit == /\ ~quit /\ quit' = TRUE /\ how' = "quit"
        /\ file' = IF QuitWrite THEN mem ELSE file
        /\ UNCHANGED <<mem, saving, dirty, taken, pc>>

\* A crash or kill: the process ends, no listener runs.
Crash == ~quit /\ quit' = TRUE /\ how' = "crash" /\ UNCHANGED <<mem, file, saving, dirty, taken, pc>>

Next == Change \/ TaskTake \/ Truncate \/ Write \/ TaskDone \/ Quit \/ Crash
Spec == Init /\ [][Next]_vars

WholeFile == quit => file # Torn
Newest == how = "quit" => file = mem
====
