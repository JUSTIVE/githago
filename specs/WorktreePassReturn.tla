---- MODULE WorktreePassReturn ----
\* WorktreePass.tla with one more step: W leaves the candidates while a
\* pass runs (src/store.rs `worktree_pass`, its `candidates.is_empty()`
\* branch; src/git.rs `worktree_candidates`, `listed_worktrees`). W leaves
\* when it is removed (`git worktree remove` in a terminal), or when its
\* HEAD is no longer among the listed commits.
\*
\* The code's empty branch clears `wips` and returns without touching
\* `WipPass` (neither `again` nor `key`); the running pass, started while W
\* was a candidate, then lands and sets `wips` to W's row again.
\* EmptyAgain = FALSE is the code as written; TRUE is the suggested fix
\* (the empty branch sets `again` when a pass runs, so the follow-up
\* `worktree_pass(asked)` takes the empty branch and clears the row).
\*
\* Promise (OnList): once nothing is loading, W has a row only while it
\* is a listed worktree, and then on the commit it is on.
\* WorktreePassGone.tla with W coming back: an applied read lists no
\* candidate (W's `git worktree list` line missing because the command
\* failed, `worktrees.unwrap_or_default()` in src/git.rs `read`, or W's
\* HEAD off the listed commits), then a later read lists W again at the
\* same HEAD. The empty branch of src/store.rs `worktree_pass` resets
\* `WipPass.key` only when a pass is running (EmptyKeyAlways = FALSE, the
\* code as written); with no pass running the key stays, so the returning
\* key equals it and, within 30 s, no pass starts while `wips` was cleared.
\* EmptyKeyAlways = TRUE is the suggested fix (always forget the key).
\* The throttle is abstracted as in WorktreePassGone: an unchanged key
\* never starts a pass (true for 30 s, and no read applies after that
\* unless the repository changes).
EXTENDS Integers

CONSTANTS MaxHead, EmptyAgain, EmptyKeyAlways

VARIABLES
    diskHead, diskIn,   \* W's HEAD on disk; W is a listed worktree
    dirty,              \* the watcher saw a change no read has started after
    reading, readKey,   \* a read in flight; W's key as it saw it (0: not a candidate)
    snapKey,            \* the applied snapshot's key (-1: none yet)
    running, again,     \* WipPass.running, WipPass.again
    passKey,            \* WipPass.key
    passHead,           \* the HEAD the running pass's row will hang on
    wipHead             \* Weaving.wips: the HEAD W's row hangs on (0: no row)

vars == <<diskHead, diskIn, dirty, reading, readKey, snapKey, running, again, passKey, passHead, wipHead>>

DiskKey == IF diskIn THEN diskHead ELSE 0

TypeOK ==
    /\ diskHead \in 1..MaxHead /\ diskIn \in BOOLEAN /\ dirty \in BOOLEAN
    /\ reading \in BOOLEAN /\ readKey \in 0..MaxHead /\ snapKey \in -1..MaxHead
    /\ running \in BOOLEAN /\ again \in BOOLEAN
    /\ passKey \in 0..MaxHead /\ passHead \in 0..MaxHead /\ wipHead \in 0..MaxHead

Init ==
    /\ diskHead = 1 /\ diskIn = TRUE /\ dirty = FALSE
    /\ reading = FALSE /\ readKey = 0 /\ snapKey = -1
    /\ running = FALSE /\ again = FALSE
    /\ passKey = 0 /\ passHead = 0 /\ wipHead = 0

\* worktree_pass(key), no pass running. The throttle is WorktreePass's;
\* here every changed key starts a pass and an unchanged one does not.
Pass(key) ==
    IF key = 0
    THEN /\ wipHead' = 0 /\ running' = FALSE
         /\ passKey' = IF EmptyKeyAlways THEN 0 ELSE passKey
         /\ UNCHANGED passHead
    ELSE IF key = passKey
    THEN /\ running' = FALSE /\ UNCHANGED <<passKey, passHead, wipHead>>
    ELSE /\ running' = TRUE /\ passKey' = key /\ passHead' = key
         /\ UNCHANGED wipHead

\* W commits (a terminal): the watcher's signature sees its ref move.
Commit ==
    /\ diskIn /\ diskHead < MaxHead
    /\ diskHead' = diskHead + 1 /\ dirty' = TRUE
    /\ UNCHANGED <<diskIn, reading, readKey, snapKey, running, again, passKey, passHead, wipHead>>

\* `git worktree remove` in a terminal (or W's HEAD falls off the listed
\* commits): `.git/worktrees/<name>` goes, which the watcher sees.
Leave ==
    /\ diskIn
    /\ diskIn' = FALSE /\ dirty' = TRUE
    /\ UNCHANGED <<diskHead, reading, readKey, snapKey, running, again, passKey, passHead, wipHead>>

\* refresh_focusing: a read starts (`git worktree list`, the log).
StartRead ==
    /\ ~reading
    /\ reading' = TRUE /\ readKey' = DiskKey /\ dirty' = FALSE
    /\ UNCHANGED <<diskHead, diskIn, snapKey, running, again, passKey, passHead, wipHead>>

\* refresh_focusing, the read applied: `snapshot.set`, then `worktree_pass`.
ApplyRead ==
    /\ reading
    /\ reading' = FALSE /\ snapKey' = readKey
    /\ IF running
       THEN IF readKey = 0
            \* `candidates.is_empty()`: `wips.set(Vec::new())`, return.
            THEN /\ wipHead' = 0
                 /\ again' = (again \/ EmptyAgain)
                 \* the round-3 fix: `p.key = Vec::new()` while running.
                 /\ passKey' = IF EmptyAgain THEN 0 ELSE passKey
                 /\ UNCHANGED <<running, passHead>>
            \* `p.again |= force || key != p.key`.
            ELSE /\ again' = (again \/ readKey # passKey)
                 /\ UNCHANGED <<running, passKey, passHead, wipHead>>
       ELSE /\ Pass(readKey) /\ UNCHANGED again
    /\ UNCHANGED <<diskHead, diskIn, dirty, readKey>>

\* The pass's task: `running = false`, `wips.set(found)` (W's row, on the
\* HEAD from the candidates), and `worktree_pass(asked)` if `again`.
FinishPass ==
    /\ running
    /\ again' = FALSE
    /\ IF again
       THEN IF snapKey = 0
            THEN /\ wipHead' = 0 /\ running' = FALSE
                 /\ passKey' = IF EmptyKeyAlways THEN 0 ELSE passKey
                 /\ UNCHANGED passHead
            ELSE IF snapKey = passKey
            THEN /\ wipHead' = passHead /\ running' = FALSE /\ UNCHANGED <<passKey, passHead>>
            ELSE /\ wipHead' = passHead /\ running' = TRUE
                 /\ passKey' = snapKey /\ passHead' = snapKey
       ELSE /\ wipHead' = passHead /\ running' = FALSE /\ UNCHANGED <<passKey, passHead>>
    /\ UNCHANGED <<diskHead, diskIn, dirty, reading, readKey, snapKey>>

\* W is listed again at the HEAD it had (`git worktree list` succeeds
\* again, or W's HEAD is back among the listed commits).
Return ==
    /\ ~diskIn
    /\ diskIn' = TRUE /\ dirty' = TRUE
    /\ UNCHANGED <<diskHead, reading, readKey, snapKey, running, again, passKey, passHead, wipHead>>

Next == Commit \/ Leave \/ Return \/ StartRead \/ ApplyRead \/ FinishPass

Spec == Init /\ [][Next]_vars

Quiet == ~reading /\ ~dirty /\ ~running /\ snapKey # -1
OnList == Quiet => wipHead = DiskKey
====
