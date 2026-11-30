---- MODULE StoreRefresh ----
\* Store::refresh (src/store.rs): each call takes a generation from
\* Store.loads (Loads::start), spawns a task that reads the repository off
\* the engine thread (Snapshot::load in `blocking`), and then writes
\* `snapshot` if Loads::finish says no later-started load was applied. An operation (Store::run) that changes the repository
\* calls refresh when it ends, and so can a tab being shown or the refresh
\* button, so loads overlap. The promise: once no load is in flight, the
\* window shows the repository as it is on disk, and `loading` is true
\* exactly while a load is in flight.
\*
\* Guarded = TRUE is the code as written: a load is applied only if no
\* later-started load has been, and `loading` follows Loads::in_flight.
\* Guarded = FALSE is the mutation (the code before the fix): every
\* finished load is applied and clears `loading`. It must fail.
EXTENDS Integers, FiniteSets

CONSTANTS MaxChanges, Guarded

VARIABLES
    disk,      \* the repository's state on disk, as a version number
    shown,     \* the version in Store.snapshot
    applied,   \* generation of the last load applied (Guarded only)
    nextGen,   \* the generation the next load gets
    loads,     \* in-flight loads: [gen |-> g, read |-> version or -1]
    loading    \* Store.loading

vars == <<disk, shown, applied, nextGen, loads, loading>>

Init ==
    /\ disk = 0
    /\ shown = 0
    /\ applied = 0
    /\ nextGen = 1
    /\ loads = {}
    /\ loading = FALSE

\* Store::refresh: Loads::start gives the load a generation, `loading` is
\* set, and the load is spawned; it has not read the repository yet.
StartLoad ==
    /\ nextGen <= MaxChanges + 1
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1]}
    /\ nextGen' = nextGen + 1
    /\ loading' = TRUE
    /\ UNCHANGED <<disk, shown, applied>>

\* Store::run's work (a commit, a stage, a checkout) or an edit on disk,
\* followed by the refresh Store::run starts when it ends.
Change ==
    /\ disk < MaxChanges
    /\ nextGen <= MaxChanges + 1
    /\ disk' = disk + 1
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1]}
    /\ nextGen' = nextGen + 1
    /\ loading' = TRUE
    /\ UNCHANGED <<shown, applied>>

\* Snapshot::load runs in `blocking`: it reads the repository as it is now.
Read(l) ==
    /\ l.read = -1
    /\ loads' = (loads \ {l}) \cup {[l EXCEPT !.read = disk]}
    /\ UNCHANGED <<disk, shown, applied, nextGen, loading>>

\* Back on the engine thread: Loads::finish says whether to apply the load
\* (`this.snapshot.set(snapshot)`), and `loading` is set to
\* Loads::in_flight.
Finish(l) ==
    /\ l.read /= -1
    /\ loads' = loads \ {l}
    /\ IF ~Guarded \/ l.gen > applied
          THEN /\ shown' = l.read
               /\ applied' = l.gen
          ELSE UNCHANGED <<shown, applied>>
    /\ loading' = IF Guarded THEN loads' /= {} ELSE FALSE
    /\ UNCHANGED <<disk, nextGen>>

Next ==
    \/ StartLoad
    \/ Change
    \/ \E l \in loads : Read(l) \/ Finish(l)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ disk \in 0..MaxChanges
    /\ shown \in 0..MaxChanges
    /\ applied \in 0..(MaxChanges + 1)
    /\ loading \in BOOLEAN
    /\ \A l \in loads : l.gen \in 1..(MaxChanges + 1) /\ l.read \in -1..MaxChanges

\* The promise: with nothing in flight, the window is up to date.
ShowsDisk == loads = {} => shown = disk

\* `loading` is true exactly while a load is in flight. The toolbar's
\* Refresh glyph (ui::controls::busy_icon_button) turns while it is, and
\* settles within motion::BASE after.
LoadingInFlight == loading = (loads /= {})
====
