---- MODULE SettingsSave ----
\* Saving Settings (src/prefs.rs `Prefs::update`, src/settings.rs
\* `Settings::save`). Each change sets `values` on the engine thread. A
\* save's `blocking` runs on tokio's blocking pool (`spawn_blocking`:
\* threads in parallel, no order between tasks), writes `settings.json.tmp`
\* (one fixed name for every save), then renames it over `settings.json`.
\* Back on the engine thread the task sets `note`: None on success,
\* SaveFailed on an error. A quick run of changes (Light then Dark; the
\* arrow keys on a `choice`; two swatches) would run saves at once.
\*
\* The promises (checked once no save is in flight: `Quiet`):
\* - Persisted: settings.json holds the values in memory, or the page says
\*   the save failed (Note::SaveFailed). The next launch reads what the
\*   user last chose, or the user was told.
\* - HonestNote: "Couldn't save settings" shows only when the file is not
\*   what is in memory.
\*
\* DiskFails: a write may fail (disk full, no permission).
\* Serial = TRUE is the code: one save at a time (`Prefs.saving`); a change
\* made during it only marks the values dirty (`Prefs.dirty`), and the
\* finishing save, finding them dirty, saves once more with the values
\* then, setting `note` only from the last save. Serial = FALSE (a task per
\* change, the code before the fix) is the mutation and must fail.
\*
\* src/workspace.rs `Workspace::save` (the tab list, workspace.json, on a
\* tab shown, opened or closed) follows the same Serial pattern
\* (`Workspace.saving`, `Workspace.dirty`), off the engine thread; it
\* writes the file directly and sets no note, so of the promises it keeps
\* Persisted with DiskFails = FALSE (the file ends with the newest list).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxUpdates, Serial, DiskFails

None == 0
Tasks == 1..MaxUpdates

VARIABLES
    mem,     \* Prefs.values: the n-th change made is value n
    file,    \* what settings.json holds (None: no file yet)
    tmp,     \* what settings.json.tmp holds (None: absent)
    pc,      \* per task: "idle" (not spawned), "write", "rename", "report", "done"
    val,     \* per task: the values it saves (`next`, captured at update)
    ok,      \* per task: its save's result
    note,    \* Prefs.note is Some(SaveFailed)
    dirty,   \* (Serial only) a change came while a save ran
    spawned  \* tasks spawned so far

vars == <<mem, file, tmp, pc, val, ok, note, dirty, spawned>>

Init ==
    /\ mem = 0 /\ file = None /\ tmp = None
    /\ pc = [t \in Tasks |-> "idle"] /\ val = [t \in Tasks |-> 0] /\ ok = [t \in Tasks |-> FALSE]
    /\ note = FALSE /\ dirty = FALSE /\ spawned = 0

TypeOK ==
    /\ mem \in 0..MaxUpdates /\ file \in 0..MaxUpdates /\ tmp \in 0..MaxUpdates
    /\ \A t \in Tasks : pc[t] \in {"idle", "write", "rename", "report", "done"} /\ val[t] \in 0..MaxUpdates /\ ok[t] \in BOOLEAN
    /\ note \in BOOLEAN /\ dirty \in BOOLEAN /\ spawned \in 0..MaxUpdates

Running == \E t \in Tasks : pc[t] \in {"write", "rename", "report"}

\* Starts a save task for `v` (owner.run(spawn(blocking(save)))).
SpawnFor(v) ==
    /\ spawned < MaxUpdates
    /\ spawned' = spawned + 1
    /\ pc' = [pc EXCEPT ![spawned + 1] = "write"]
    /\ val' = [val EXCEPT ![spawned + 1] = v]

\* Prefs::update: a new value (a press in Settings); it differs from the
\* last, so it is set and saved.
Update ==
    /\ mem < MaxUpdates /\ spawned < MaxUpdates
    /\ mem' = mem + 1
    /\ IF Serial /\ Running
          THEN /\ dirty' = TRUE /\ UNCHANGED <<pc, val, spawned>>
          ELSE /\ SpawnFor(mem + 1) /\ UNCHANGED dirty
    /\ UNCHANGED <<file, tmp, ok, note>>

\* Settings::save, std::fs::write(&temp, json): the tmp file holds `val`.
\* (Taken as one step: a torn interleaving of two writes is left out.)
Write(t) ==
    /\ pc[t] = "write"
    /\ tmp' = val[t] /\ pc' = [pc EXCEPT ![t] = "rename"]
    /\ UNCHANGED <<mem, file, val, ok, note, dirty, spawned>>

\* Settings::save fails before the rename (disk full, no permission).
WriteFails(t) ==
    /\ DiskFails /\ pc[t] = "write"
    /\ ok' = [ok EXCEPT ![t] = FALSE] /\ pc' = [pc EXCEPT ![t] = "report"]
    /\ UNCHANGED <<mem, file, tmp, val, note, dirty, spawned>>

\* Settings::save, std::fs::rename(&temp, file): moves whatever the tmp
\* file holds now; fails (ENOENT) if another save already moved it.
Rename(t) ==
    /\ pc[t] = "rename"
    /\ IF tmp # None
          THEN /\ file' = tmp /\ tmp' = None /\ ok' = [ok EXCEPT ![t] = TRUE]
          ELSE /\ ok' = [ok EXCEPT ![t] = FALSE] /\ UNCHANGED <<file, tmp>>
    /\ pc' = [pc EXCEPT ![t] = "report"]
    /\ UNCHANGED <<mem, val, note, dirty, spawned>>

\* The task back on the engine thread. Serial: a dirty flag saves once more
\* with the values now (the loop in `Prefs::update`'s task), the note left
\* for that newer save; else this.note.set(saved.err()...).
Report(t) ==
    /\ pc[t] = "report"
    /\ note' = IF Serial /\ dirty THEN note ELSE ~ok[t]
    /\ IF Serial /\ dirty
          THEN /\ dirty' = FALSE /\ spawned < MaxUpdates
               /\ spawned' = spawned + 1
               /\ pc' = [pc EXCEPT ![t] = "done", ![spawned + 1] = "write"]
               /\ val' = [val EXCEPT ![spawned + 1] = mem]
          ELSE /\ pc' = [pc EXCEPT ![t] = "done"] /\ UNCHANGED <<dirty, spawned, val>>
    /\ UNCHANGED <<mem, file, tmp, ok>>

Next == Update \/ \E t \in Tasks : Write(t) \/ WriteFails(t) \/ Rename(t) \/ Report(t)

Spec == Init /\ [][Next]_vars

Quiet == ~Running /\ ~dirty

Persisted == Quiet => (file = mem \/ note)
HonestNote == (Quiet /\ note) => file # mem
====
