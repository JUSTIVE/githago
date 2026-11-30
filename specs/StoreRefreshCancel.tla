---- MODULE StoreRefreshCancel ----
\* Store::refresh (src/store.rs) with tasks that end with their owner.
\* `spawn` (nsh-core element/ambient.rs) "ends with the current owner".
\* The toolbar's Refresh button (shell/toolbar.rs) calls Store::refresh from
\* a handler inside repository(), which shell/mod.rs makes again when
\* another tab is shown. Store::refresh spawns its load under Store.owner
\* (the workspace's root, as Store::run does), so no view rebuild cancels
\* it before Loads::finish runs.
\*
\* The promise checked: `loading` is true exactly while a load task is
\* alive (LoadingInFlight), it goes off when the last one finishes
\* (OffAfterLastFinish), and with no load alive the window shows disk
\* (ShowsDisk).
\*
\* StoreOwner = TRUE is the code (StoreRefreshCancel.cfg). StoreOwner =
\* FALSE is the mutation, the code before the owner fix: Refresh-button
\* loads spawn under the view's owner and a tab switch cancels them
\* (StoreRefreshCancelAsWritten.cfg, StoreRefreshCancelStuck.cfg; both must
\* fail).
EXTENDS Integers, FiniteSets

CONSTANTS MaxChanges, StoreOwner

VARIABLES
    disk,      \* the repository on disk, as a version
    shown,     \* the version in Store.snapshot
    applied,   \* Loads.applied
    nextGen,   \* Loads.started + 1
    count,     \* Loads.in_flight
    loads,     \* live load tasks: [gen, read, view] (view: under a view's owner)
    loading    \* Store.loading

vars == <<disk, shown, applied, nextGen, count, loads, loading>>

Init ==
    /\ disk = 0 /\ shown = 0 /\ applied = 0 /\ nextGen = 1
    /\ count = 0 /\ loads = {} /\ loading = FALSE

\* Toolbar Refresh -> Store::refresh: Loads::start, loading.set(true),
\* spawn under Store.owner (StoreOwner) or, in the mutation, under the
\* handler's owner (the repository view).
RefreshButton ==
    /\ nextGen <= MaxChanges + 2
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1, view |-> ~StoreOwner]}
    /\ nextGen' = nextGen + 1
    /\ count' = count + 1
    /\ loading' = TRUE
    /\ UNCHANGED <<disk, shown, applied>>

\* Store::run's work, then this.refresh() inside its task (store owner).
Change ==
    /\ disk < MaxChanges
    /\ nextGen <= MaxChanges + 2
    /\ disk' = disk + 1
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1, view |-> FALSE]}
    /\ nextGen' = nextGen + 1
    /\ count' = count + 1
    /\ loading' = TRUE
    /\ UNCHANGED <<shown, applied>>

\* Snapshot::load in `blocking`.
Read(l) ==
    /\ l.read = -1
    /\ loads' = (loads \ {l}) \cup {[l EXCEPT !.read = disk]}
    /\ UNCHANGED <<disk, shown, applied, nextGen, count, loading>>

\* The task resumes: Loads::finish, Loads::in_flight, then the batch.
Finish(l) ==
    /\ l.read /= -1
    /\ loads' = loads \ {l}
    /\ count' = count - 1
    /\ IF l.gen > applied
          THEN shown' = l.read /\ applied' = l.gen
          ELSE UNCHANGED <<shown, applied>>
    /\ loading' = (count - 1 > 0)
    /\ UNCHANGED <<disk, nextGen>>

\* Workspace::show of another tab: shell/mod.rs's dynamic makes
\* repository() again, its owner is disposed and the tasks spawned under
\* it are cancelled (before or during the blocking read). With StoreOwner
\* no load is under it, so this never fires.
SwitchTab ==
    /\ \E l \in loads : l.view
    /\ loads' = {l \in loads : ~l.view}
    /\ UNCHANGED <<disk, shown, applied, nextGen, count, loading>>

Next ==
    \/ RefreshButton \/ Change \/ SwitchTab
    \/ \E l \in loads : Read(l) \/ Finish(l)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ disk \in 0..MaxChanges
    /\ shown \in 0..MaxChanges
    /\ count \in 0..(MaxChanges + 2)
    /\ loading \in BOOLEAN

LoadingInFlight == loading = (loads /= {})

ShowsDisk == loads = {} => shown = disk

\* The regression: when the last live load finishes, `loading` goes off
\* (and the toolbar's Refresh glyph settles).
\* (Before the fix every Finish cleared `loading`, so this held there.)
OffAfterLastFinish ==
    [][(\E l \in loads : Finish(l)) /\ loads' = {} => ~loading']_vars
====
