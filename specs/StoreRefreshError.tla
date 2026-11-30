---- MODULE StoreRefreshError ----
\* Store::refresh (src/store.rs) with loads that fail: Snapshot::load can
\* return Err (a git error, a lock held by another git process), or the
\* blocking task can fail. A finished load that Loads::finish applies sets
\* `snapshot` and clears `load_error` on success, or sets `load_error` on
\* failure; a load Loads::finish drops touches neither.
\*
\* The promise: once no load is in flight, the error line (load_error)
\* shows exactly when the newest-started load failed, and when it did not,
\* the window shows the repository as it is on disk. The user can dismiss
\* the error (the error bar's Dismiss, shell/mod.rs).
\*
\* Guarded = TRUE is the code (StoreRefreshError.cfg). Guarded = FALSE is
\* the code before the generation fix (StoreRefreshErrorUnguarded.cfg):
\* an older load's failure finishing last overwrites a newer success. It
\* must fail.
\*
\* DismissRefreshes = TRUE is the code: Dismiss clears the error and calls
\* Store::refresh. DismissRefreshes = FALSE is the code before that
\* (StoreRefreshErrorDismissStale.cfg): Dismiss only cleared the error, so
\* with no load in flight the window showed a stale repository and no
\* error. It must fail.
EXTENDS Integers, FiniteSets

CONSTANTS MaxChanges, Guarded, DismissRefreshes

\* Room for a refresh, the changes' refreshes and a dismiss's refresh.
Gens == 1..(MaxChanges + 3)
FAIL == -2

VARIABLES
    disk,      \* the repository on disk, as a version
    shown,     \* the version in Store.snapshot
    err,       \* Store.load_error is Some
    applied,   \* Loads.applied
    nextGen,   \* Loads.started + 1
    loads,     \* in-flight loads: [gen, read] (read: -1 not yet, FAIL, or a version)
    fate       \* per generation: "none" (in flight or not started), "ok", "fail"

vars == <<disk, shown, err, applied, nextGen, loads, fate>>

Init ==
    /\ disk = 0 /\ shown = 0 /\ err = FALSE /\ applied = 0 /\ nextGen = 1
    /\ loads = {} /\ fate = [g \in Gens |-> "none"]

\* Store::refresh from the Refresh button or Workspace::show: Loads::start.
StartLoad ==
    /\ nextGen \in Gens
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1]}
    /\ nextGen' = nextGen + 1
    /\ UNCHANGED <<disk, shown, err, applied, fate>>

\* Store::run's work changes the repository, then its task calls refresh.
Change ==
    /\ disk < MaxChanges
    /\ nextGen \in Gens
    /\ disk' = disk + 1
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1]}
    /\ nextGen' = nextGen + 1
    /\ UNCHANGED <<shown, err, applied, fate>>

\* Snapshot::load in `blocking`: reads disk as it is now, or fails.
Read(l) ==
    /\ l.read = -1
    /\ \E r \in {disk, FAIL} :
         loads' = (loads \ {l}) \cup {[l EXCEPT !.read = r]}
    /\ UNCHANGED <<disk, shown, err, applied, nextGen, fate>>

\* The task resumes: Loads::finish, then the batch writes snapshot and
\* load_error if the load is applied.
Finish(l) ==
    /\ l.read /= -1
    /\ loads' = loads \ {l}
    /\ fate' = [fate EXCEPT ![l.gen] = IF l.read = FAIL THEN "fail" ELSE "ok"]
    /\ IF ~Guarded \/ l.gen > applied
          THEN /\ applied' = IF l.gen > applied THEN l.gen ELSE applied
               /\ IF l.read = FAIL
                     THEN err' = TRUE /\ UNCHANGED shown
                     ELSE err' = FALSE /\ shown' = l.read
          ELSE UNCHANGED <<shown, err, applied>>
    /\ UNCHANGED <<disk, nextGen>>

\* The error bar's Dismiss (Store::dismiss_error, shell/mod.rs): clears load_error (and the
\* operation error, not modelled) in one batch, then, in the code, calls
\* Store::refresh, which starts a load as StartLoad does.
Dismiss ==
    /\ err
    /\ nextGen \in Gens
    /\ err' = FALSE
    /\ IF DismissRefreshes
          THEN /\ loads' = loads \cup {[gen |-> nextGen, read |-> -1]}
               /\ nextGen' = nextGen + 1
          ELSE UNCHANGED <<loads, nextGen>>
    /\ UNCHANGED <<disk, shown, applied, fate>>

Next ==
    \/ StartLoad \/ Change \/ Dismiss
    \/ \E l \in loads : Read(l) \/ Finish(l)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ disk \in 0..MaxChanges
    /\ shown \in 0..MaxChanges
    /\ err \in BOOLEAN
    /\ applied \in 0..(MaxChanges + 3)
    /\ nextGen \in 1..(MaxChanges + 4)
    /\ \A l \in loads : l.gen \in Gens /\ l.read \in {-1, FAIL} \cup (0..MaxChanges)
    /\ fate \in [Gens -> {"none", "ok", "fail"}]

Newest == nextGen - 1

\* The promise.
ErrorTruthful ==
    (loads = {} /\ nextGen > 1) =>
        /\ err = (fate[Newest] = "fail")
        /\ (fate[Newest] = "ok" => shown = disk)

\* Dismiss's promise, said directly: with nothing in flight and no error
\* line, the window shows the repository as it is on disk (never a stale
\* repository with no hint). Added in the review of the Dismiss change.
NoSilentStale == (loads = {} /\ ~err) => shown = disk
====
