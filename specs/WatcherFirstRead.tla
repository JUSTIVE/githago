---- MODULE WatcherFirstRead ----
\* Where a load takes the `.git` signature that becomes the watcher's
\* baseline (src/git.rs `Snapshot::load_signed`, called from the blocking
\* closure of src/store.rs `Store::refresh_as`). The first version took
\* it before Snapshot::load_upto when the git directory was known from an
\* applied snapshot (`dirs` Some), else after the read (`(None, Ok(s)) =>
\* git::signature(...)`): every load started before the first snapshot
\* had been applied (Store::shown's first read, a Refresh pressed before
\* it lands) signed after it read.
\*
\* A write made outside githago (a terminal `git branch x`, `git tag`, a
\* `git commit --allow-empty`, `git fetch`: refs only, so the 2 s status
\* compare in `checked` does not see it either) could land between the
\* read and the signature. The load was applied with the old refs and a
\* baseline that already had the new ones; every later check (`tick`,
\* `checked`) found signature = baseline, and the window stayed stale
\* until something else changed.
\*
\* SignFirst = TRUE is the code: load_signed resolves the git directories
\* with its rev-parse, refreshes the index, signs, and only then reads.
\* SignFirst = FALSE is the first version, kept as a mutation.
\*
\* Promise (Fresh): with no load in flight, nothing pending, and the
\* watcher having checked since the last write, the window shows the
\* repository on disk.
EXTENDS Naturals

CONSTANTS MaxDisk, MaxGen, SignFirst

None == 99

VARIABLES
    disk,      \* the refs on disk (a version; the signature is a function of it)
    view,      \* Store.snapshot's refs
    known,     \* an applied snapshot exists: `dirs` is Some (snapshot.git_dir set)
    baseline,  \* Watch.baseline
    started, applied,
    phase,     \* per load: "idle" | "started" | "read" | "done"
    early,     \* per load: started with `dirs` None (signs after reading)
    sig, data, \* per load: the signature it took, the refs it read
    pending,   \* Watch.pending
    checked    \* ghost: a check has run since the last write

vars == <<disk, view, known, baseline, started, applied, phase, early, sig, data, pending, checked>>

Gens == 1..MaxGen
Live == {g \in Gens : phase[g] \in {"started", "read"}}

Init ==
    /\ disk = 0 /\ view = 0 /\ known = FALSE /\ baseline = None
    /\ started = 0 /\ applied = 0
    /\ phase = [g \in Gens |-> "idle"]
    /\ early = [g \in Gens |-> FALSE]
    /\ sig = [g \in Gens |-> None]
    /\ data = [g \in Gens |-> 0]
    /\ pending = FALSE /\ checked = FALSE

TypeOK ==
    /\ disk \in 0..MaxDisk /\ view \in 0..MaxDisk /\ known \in BOOLEAN
    /\ baseline \in (0..MaxDisk) \cup {None}
    /\ started \in 0..MaxGen /\ applied \in 0..MaxGen
    /\ phase \in [Gens -> {"idle", "started", "read", "done"}]
    /\ pending \in BOOLEAN /\ checked \in BOOLEAN

\* Store::refresh_as on the engine thread (Store::shown, Refresh, or the
\* watcher's Fire), Loads::start; then on the load's thread
\* Snapshot::load_signed signs before it reads (SignFirst). The first
\* version signed first only with `dirs` known.
Start ==
    /\ started < MaxGen
    /\ LET g == started + 1 IN
       /\ started' = g
       /\ phase' = [phase EXCEPT ![g] = "started"]
       /\ early' = [early EXCEPT ![g] = ~known]
       /\ sig' = [sig EXCEPT ![g] = IF known \/ SignFirst THEN disk ELSE None]
    /\ UNCHANGED <<disk, view, known, baseline, applied, data, pending, checked>>

\* Snapshot::load_signed's reads (for-each-ref, the log).
Read(g) ==
    /\ phase[g] = "started"
    /\ phase' = [phase EXCEPT ![g] = "read"]
    /\ data' = [data EXCEPT ![g] = disk]
    /\ UNCHANGED <<disk, view, known, baseline, started, applied, early, sig, pending, checked>>

\* The rest of the blocking closure (the first version only: with `dirs`
\* None, git::signature of the snapshot's git_dir now, after the read);
\* then the task resumes, Loads::finish, and the apply (baseline =
\* signature) if newest.
Finish(g) ==
    /\ phase[g] = "read"
    /\ LET s == IF early[g] /\ ~SignFirst THEN disk ELSE sig[g]
       IN /\ phase' = [phase EXCEPT ![g] = "done"]
          /\ sig' = [sig EXCEPT ![g] = s]
          /\ IF g > applied
                THEN /\ applied' = g /\ view' = data[g] /\ baseline' = s /\ known' = TRUE
                ELSE UNCHANGED <<applied, view, baseline, known>>
    /\ UNCHANGED <<disk, started, early, data, pending, checked>>

\* A write outside githago, refs only.
Write ==
    /\ disk < MaxDisk
    /\ disk' = disk + 1
    /\ checked' = FALSE
    /\ UNCHANGED <<view, known, baseline, started, applied, phase, early, sig, data, pending>>

\* Store::tick / checked: once loaded, no load in flight, signature
\* (a function of the refs) against the baseline.
Check ==
    /\ known /\ Live = {}
    /\ checked' = TRUE
    /\ pending' = (pending \/ disk # baseline)
    /\ UNCHANGED <<disk, view, known, baseline, started, applied, phase, early, sig, data>>

\* Store::tick: the debounce over, the watcher's load (Start) and pending
\* cleared in one step.
Fire ==
    /\ pending /\ started < MaxGen
    /\ pending' = FALSE
    /\ LET g == started + 1 IN
       /\ started' = g
       /\ phase' = [phase EXCEPT ![g] = "started"]
       /\ early' = [early EXCEPT ![g] = ~known]
       /\ sig' = [sig EXCEPT ![g] = IF known \/ SignFirst THEN disk ELSE None]
    /\ UNCHANGED <<disk, view, known, baseline, applied, data, checked>>

Next ==
    \/ Start \/ Write \/ Check \/ Fire
    \/ \E g \in Gens : Read(g) \/ Finish(g)

Spec == Init /\ [][Next]_vars

Fresh == (known /\ Live = {} /\ ~pending /\ checked) => view = disk
====
