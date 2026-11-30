---- MODULE FetchNoReload ----
\* Skipping the read after a background fetch that changed nothing
\* (src/git.rs `background_fetch`, `fetched_refs`; src/store.rs
\* `Store::background_fetch`, `fetched`: the refs after the fetch against
\* the shown snapshot's `remote` and `tags`).
\*
\* `remote` is what the server has, `disk` the repository's refs/remotes
\* and refs/tags, `shown` the refs in the snapshot on screen. Someone pushes
\* (`Push`); a fetch run outside githago (a terminal, an editor's
\* auto-fetch) copies the server's refs to disk (`OtherFetch`). githago's
\* background fetch is four steps in its `blocking` closure: `fetched_refs`
\* before (`Before`), `git fetch --all --prune` (`Fetch`), `fetched_refs`
\* after (`After`), then, back on the engine thread, a read of the
\* repository when it says changed (`Finish`), which later lands (`Load`).
\*
\* Compare = "snapshot" is the code (changed iff the refs after the fetch
\* differ from those in the snapshot shown); "beforeafter" is the first
\* version (changed iff before # after: a must-fail mutation); "always" is
\* the code before the batch (every successful fetch read again). In the
\* code the before read is gone; `Before` only matters to "beforeafter".
\*
\* The promise:
\* - Fresh: once a background fetch has finished and its read (if any)
\*   has landed, with nothing changed on disk since its `After`, the window
\*   shows the refs on disk (remote branches, tags, ahead/behind).
EXTENDS Naturals

CONSTANTS MaxPush, Compare

VARIABLES remote, disk, shown, pc, before, after, pending, since, ran
vars == <<remote, disk, shown, pc, before, after, pending, since, ran>>

Init == remote = 0 /\ disk = 0 /\ shown = 0 /\ pc = "idle" /\ before = 0
        /\ after = 0 /\ pending = FALSE /\ since = FALSE /\ ran = FALSE

TypeOK == remote \in 0..MaxPush /\ disk \in 0..MaxPush /\ shown \in 0..MaxPush
          /\ pc \in {"idle", "before", "fetch", "after", "finish"}
          /\ before \in 0..MaxPush /\ after \in 0..MaxPush
          /\ pending \in BOOLEAN /\ since \in BOOLEAN /\ ran \in BOOLEAN

\* Someone pushes to the remote.
Push == remote < MaxPush /\ remote' = remote + 1
        /\ UNCHANGED <<disk, shown, pc, before, after, pending, since, ran>>

\* `git fetch` outside githago.
OtherFetch == disk # remote /\ disk' = remote
              /\ since' = (since \/ pc \in {"idle", "finish"})
              /\ UNCHANGED <<remote, shown, pc, before, after, pending, ran>>

\* Store::background_fetch starts (auto_fetch's check; not while a load of
\* its own is pending, which keeps the model small).
Start == pc = "idle" /\ ~pending /\ pc' = "before" /\ since' = FALSE
         /\ UNCHANGED <<remote, disk, shown, before, after, pending, ran>>

\* git::background_fetch: fetched_refs before.
Before == pc = "before" /\ before' = disk /\ pc' = "fetch"
          /\ UNCHANGED <<remote, disk, shown, after, pending, since, ran>>

\* git fetch --all --prune.
Fetch == pc = "fetch" /\ disk' = remote /\ pc' = "after"
         /\ UNCHANGED <<remote, shown, before, after, pending, since, ran>>

\* fetched_refs after.
After == pc = "after" /\ after' = disk /\ pc' = "finish"
         /\ UNCHANGED <<remote, disk, shown, before, pending, since, ran>>

Changed == CASE Compare = "beforeafter" -> before # after
             [] Compare = "always"      -> TRUE
             [] Compare = "snapshot"    -> after # shown

\* Back on the engine thread: `if fetched && !own && !closed { refresh() }`.
Finish == pc = "finish" /\ pc' = "idle" /\ ran' = TRUE /\ pending' = Changed
          /\ UNCHANGED <<remote, disk, shown, before, after, since>>

\* Store::refresh's Snapshot::load lands.
Load == pending /\ shown' = disk /\ pending' = FALSE
        /\ UNCHANGED <<remote, disk, pc, before, after, since, ran>>

Next == Push \/ OtherFetch \/ Start \/ Before \/ Fetch \/ After \/ Finish \/ Load
Spec == Init /\ [][Next]_vars

Fresh == (ran /\ pc = "idle" /\ ~pending /\ ~since) => shown = disk
====
