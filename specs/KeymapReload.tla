---- MODULE KeymapReload ----
\* Saving and re-reading keymap.json (src/prefs.rs `Prefs::edit_keymap`,
\* `save_keymap`, `watch_keymap`, `apply_read`; src/keymap.rs `read`,
\* `save`). Every 2 s `watch_keymap`'s interval, finding no save running
\* (`keymap_saving`), spawns a task whose `blocking` reads the file on
\* tokio's blocking pool; back on the engine thread it checks
\* `keymap_saving` again and calls `apply_read`, which sets the keymap to
\* what it read unless the text equals `keymap_seen`. A recorded key
\* (`Ctl::record` -> `edit_keymap`) sets the keymap at once and runs the
\* one-at-a-time save (`keymap_saving` / `keymap_dirty`), which on success
\* sets `keymap_seen` to the text it wrote.
\*
\* Values are versions: an app change makes version `latest + 1`; a hand
\* edit in an editor writes 100 + n. A file read or write is one step
\* (the save renames a temp file over keymap.json, so a read sees the old
\* or the new text, never a mix).
\*
\* The promise (NoRevert): with no hand edit, the keys in use are the ones
\* the user last recorded: once recorded, a key never goes back to an older
\* one on its own.
\* HandEditKept (checked in its own config): a hand edit on disk is never
\* overwritten by a save before githago has read it.
\*
\* Gen = FALSE and SeenEach = FALSE are the code. Two suggested fixes:
\* Gen = TRUE: `edit_keymap` bumps a generation, the watcher's task takes
\* it when spawned and drops its read if it changed.
\* SeenEach = TRUE: the save loop sets `keymap_seen` from every successful
\* write, also one followed by `continue` (the code drops that text, so a
\* later failed write leaves `keymap_seen` older than the file).
\* DiskFails: a write may fail (disk full, no permission).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxEdits, MaxHand, Readers, Gen, SeenEach, DiskFails

Hand(n) == 100 + n
Vals == (0..MaxEdits) \cup {Hand(n) : n \in 1..MaxHand}

VARIABLES
    mem,      \* Prefs.keymap
    latest,   \* the newest version the app made (edits so far)
    disk,     \* keymap.json's text
    seen,     \* Prefs.keymap_seen
    saving,   \* Prefs.keymap_saving
    dirty,    \* Prefs.keymap_dirty
    spc,      \* the save task: "idle", "take", "write", "done"
    snap,     \* the keymap the save task writes (`get_untracked` in its loop)
    sok,      \* its write's result
    rpc,      \* per reader: "idle", "read" (blocking pending), "apply" (back on the engine thread)
    rval,     \* per reader: the text it read
    rgen,     \* per reader: the generation when spawned (Gen only)
    gen,      \* edits so far (the fix's generation)
    hands,    \* hand edits so far
    lostHand  \* a save wrote over a hand edit githago had not read

vars == <<mem, latest, disk, seen, saving, dirty, spc, snap, sok, rpc, rval, rgen, gen, hands, lostHand>>

Init ==
    /\ mem = 0 /\ latest = 0 /\ disk = 0 /\ seen = 0
    /\ saving = FALSE /\ dirty = FALSE /\ spc = "idle" /\ snap = 0 /\ sok = TRUE
    /\ rpc = [r \in Readers |-> "idle"] /\ rval = [r \in Readers |-> 0] /\ rgen = [r \in Readers |-> 0]
    /\ gen = 0 /\ hands = 0 /\ lostHand = FALSE

TypeOK ==
    /\ mem \in Vals /\ latest \in 0..MaxEdits /\ disk \in Vals /\ seen \in Vals
    /\ saving \in BOOLEAN /\ dirty \in BOOLEAN /\ spc \in {"idle", "take", "write", "done"}
    /\ snap \in Vals /\ sok \in BOOLEAN
    /\ \A r \in Readers : rpc[r] \in {"idle", "read", "apply"} /\ rval[r] \in Vals /\ rgen[r] \in 0..MaxEdits
    /\ gen \in 0..MaxEdits /\ hands \in 0..MaxHand /\ lostHand \in BOOLEAN

\* watch_keymap's interval: no save running, spawn a read.
Tick(r) ==
    /\ rpc[r] = "idle" /\ ~saving
    /\ rpc' = [rpc EXCEPT ![r] = "read"]
    /\ rgen' = [rgen EXCEPT ![r] = gen]
    /\ UNCHANGED <<mem, latest, disk, seen, saving, dirty, spc, snap, sok, rval, gen, hands, lostHand>>

\* blocking(keymap::read): the file's text now.
ReadDisk(r) ==
    /\ rpc[r] = "read"
    /\ rpc' = [rpc EXCEPT ![r] = "apply"]
    /\ rval' = [rval EXCEPT ![r] = disk]
    /\ UNCHANGED <<mem, latest, disk, seen, saving, dirty, spc, snap, sok, rgen, gen, hands, lostHand>>

\* After the await: `if keymap_saving { return }`, then apply_read.
ReadApply(r) ==
    /\ rpc[r] = "apply"
    /\ rpc' = [rpc EXCEPT ![r] = "idle"]
    /\ IF saving \/ (Gen /\ rgen[r] # gen) \/ rval[r] = seen
          THEN UNCHANGED <<mem, seen>>
          ELSE mem' = rval[r] /\ seen' = rval[r]
    /\ UNCHANGED <<latest, disk, saving, dirty, spc, snap, sok, rval, rgen, gen, hands, lostHand>>

\* Ctl::record / remove / reset / replace -> edit_keymap -> save_keymap.
Edit ==
    /\ latest < MaxEdits
    /\ latest' = latest + 1 /\ mem' = latest + 1 /\ gen' = gen + 1
    /\ IF saving
          THEN dirty' = TRUE /\ UNCHANGED <<saving, spc>>
          ELSE saving' = TRUE /\ spc' = "take" /\ UNCHANGED dirty
    /\ UNCHANGED <<disk, seen, snap, sok, rpc, rval, rgen, hands, lostHand>>

\* The save loop's top: keymap_dirty = false, keys = keymap.get_untracked().
SaveTake ==
    /\ spc = "take"
    /\ dirty' = FALSE /\ snap' = mem /\ spc' = "write"
    /\ UNCHANGED <<mem, latest, disk, seen, saving, sok, rpc, rval, rgen, gen, hands, lostHand>>

\* blocking(keymap::save): temp file, rename; or an error.
SaveWrite ==
    /\ spc = "write"
    /\ \/ /\ disk' = snap /\ sok' = TRUE
          /\ lostHand' = (lostHand \/ (disk >= 100 /\ disk # seen))
       \/ /\ DiskFails /\ sok' = FALSE
          /\ UNCHANGED <<disk, lostHand>>
    /\ spc' = "done"
    /\ UNCHANGED <<mem, latest, seen, saving, dirty, snap, rpc, rval, rgen, gen, hands>>

\* After the await: dirty -> continue; else saving = false, seen = text on Ok.
SaveDone ==
    /\ spc = "done"
    /\ IF dirty
          THEN /\ spc' = "take" /\ UNCHANGED saving
               /\ seen' = IF SeenEach /\ sok THEN snap ELSE seen
          ELSE /\ spc' = "idle" /\ saving' = FALSE
               /\ seen' = IF sok THEN snap ELSE seen
    /\ UNCHANGED <<mem, latest, disk, dirty, snap, sok, rpc, rval, rgen, gen, hands, lostHand>>

\* The user saves keymap.json in an editor.
HandEdit ==
    /\ hands < MaxHand
    /\ hands' = hands + 1 /\ disk' = Hand(hands + 1)
    /\ UNCHANGED <<mem, latest, seen, saving, dirty, spc, snap, sok, rpc, rval, rgen, gen, lostHand>>

Next ==
    \/ \E r \in Readers : Tick(r) \/ ReadDisk(r) \/ ReadApply(r)
    \/ Edit \/ SaveTake \/ SaveWrite \/ SaveDone \/ HandEdit

Spec == Init /\ [][Next]_vars

\* With no hand edit the keys in use are the user's last recorded ones.
NoRevert == hands = 0 => mem = latest

HandEditKept == ~lostHand
====
