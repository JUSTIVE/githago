---- MODULE WorktreePassLand ----
\* The worktrees' status pass as the code stands after review round 5
\* (src/store.rs `Store::worktree_pass`, `WipPass::forget`, `WipPass::land`
\* and the pass's task; src/git.rs `worktree_candidates`,
\* `listed_worktrees`, `read_worktree_wips_timed`), with two other
\* worktrees, so the key can shrink without emptying.
\*
\* Steps that interleave:
\*   Commit(w) / Leave(w) / Remove(w) / Return(w): a terminal commits in
\*     w; w's HEAD falls off the listed commits or `git worktree list`
\*     fails (folder kept); `git worktree remove` (folder gone for good);
\*     w listed again at its HEAD. The watcher sees each (`dirty`).
\*   StartRead(f): `refresh_focusing` starts a read; f: the toolbar's
\*     Refresh (`Origin::Refresh`, force), else any other origin.
\*   ApplyRead: the read applied (`snapshot.set`), then
\*     `worktree_pass(origin == Origin::Refresh)`:
\*       candidates empty -> `WipPass::forget` (key and start dropped, `again`
\*         if a pass runs) and `wips.set(Vec::new())`;
\*       a pass running -> `again |= force || key != p.key`, `asked |= force`
\*         (the key is NOT replaced while running);
\*       else start unless the key equals `p.key` and it is not forced (the
\*         30 s throttle, abstracted as in WorktreePassReturn).
\*   Finish: the `blocking` read returns and `WipPass::land` runs: stale
\*     when `p.key` is empty; if not stale, `wips.set(found)`; then the
\*     follow-up `worktree_pass(asked)` when `again`. A worktree removed
\*     while the pass ran may have been read before it went (its row in
\*     `found`) or after (status fails: no row).
\*
\* Promises:
\*   OnList (as WorktreePassReturn): once nothing is loading, each listed
\*     worktree has its row on its HEAD, and no other worktree has one.
\*   NoStaleRows (R3): a pass whose candidates the empty branch forgot while
\*     it ran never sets `wips` (no row comes back, no fade is queued).
\*     `stalePass` is a ghost set by the empty branch itself, independent of
\*     the code's `p.key.is_empty()` test.
\*
\* StaleSkip = TRUE: the code (`if !stale && ...`); FALSE: the code before
\* R3. KeyWhileRunning = TRUE is a mutation that replaces `p.key` with the
\* new key while a pass runs, which would hide staleness from `land`.
EXTENDS Integers, FiniteSets

CONSTANTS W, MaxHead, StaleSkip, KeyWhileRunning

None == [w \in W |-> 0]

VARIABLES
    diskHead, diskIn,  \* each worktree's HEAD; whether it is listed
    gone,              \* the worktree's folder was removed (`git worktree remove`), for good
    dirty,             \* the watcher saw a change no read started after
    reading, readKey, readForce,
    snapKey,           \* the applied snapshot's candidates (w |-> HEAD or 0)
    loaded,            \* a read was applied (Store.loaded)
    running, again, asked, \* WipPass
    passKey,           \* WipPass.key
    passRead,          \* the candidates the running pass reads
    wips,              \* Weaving.wips: w |-> the HEAD its row hangs on, 0 none
    stalePass,         \* ghost: the empty branch ran while this pass ran
    staleShown         \* ghost: a stale pass set wips

vars == <<diskHead, diskIn, gone, dirty, reading, readKey, readForce, snapKey, loaded, running, again, asked,
          passKey, passRead, wips, stalePass, staleShown>>

Keys == [W -> 0..MaxHead]
DiskKey == [w \in W |-> IF diskIn[w] THEN diskHead[w] ELSE 0]

TypeOK ==
    /\ diskHead \in [W -> 1..MaxHead] /\ diskIn \in [W -> BOOLEAN] /\ gone \in [W -> BOOLEAN] /\ dirty \in BOOLEAN
    /\ reading \in BOOLEAN /\ readKey \in Keys /\ readForce \in BOOLEAN
    /\ snapKey \in Keys /\ loaded \in BOOLEAN
    /\ running \in BOOLEAN /\ again \in BOOLEAN /\ asked \in BOOLEAN
    /\ passKey \in Keys /\ passRead \in Keys /\ wips \in Keys
    /\ stalePass \in BOOLEAN /\ staleShown \in BOOLEAN

Init ==
    /\ diskHead = [w \in W |-> 1] /\ diskIn = [w \in W |-> TRUE] /\ gone = [w \in W |-> FALSE] /\ dirty = FALSE
    /\ reading = FALSE /\ readKey = None /\ readForce = FALSE /\ snapKey = None /\ loaded = FALSE
    /\ running = FALSE /\ again = FALSE /\ asked = FALSE
    /\ passKey = None /\ passRead = None /\ wips = None
    /\ stalePass = FALSE /\ staleShown = FALSE

\* worktree_pass(force) on `key`, no pass running.
Idle(key, force) ==
    IF key = None
    THEN \* `WipPass::forget` (not running: only key and start), `wips.set([])`.
         /\ passKey' = None /\ wips' = None /\ running' = FALSE
         /\ UNCHANGED <<passRead, stalePass>>
    ELSE IF key = passKey /\ ~force
    THEN /\ running' = FALSE /\ UNCHANGED <<passKey, passRead, wips, stalePass>>
    ELSE /\ running' = TRUE /\ passKey' = key /\ passRead' = key /\ stalePass' = FALSE
         /\ UNCHANGED wips

Commit(w) ==
    /\ diskIn[w] /\ diskHead[w] < MaxHead
    /\ diskHead' = [diskHead EXCEPT ![w] = @ + 1] /\ dirty' = TRUE
    /\ UNCHANGED <<diskIn, gone, reading, readKey, readForce, snapKey, loaded, running, again, asked,
                   passKey, passRead, wips, stalePass, staleShown>>

\* w is no longer a listed candidate but its folder stays: its HEAD fell
\* off the listed commits, or `git worktree list` failed
\* (`worktrees.unwrap_or_default()`). Its status still reads.
Leave(w) ==
    /\ diskIn[w]
    /\ diskIn' = [diskIn EXCEPT ![w] = FALSE] /\ dirty' = TRUE
    /\ UNCHANGED <<diskHead, gone, reading, readKey, readForce, snapKey, loaded, running, again, asked,
                   passKey, passRead, wips, stalePass, staleShown>>

\* `git worktree remove` in a terminal: the folder goes, a status run
\* after it fails (`Err(false)`: no row), and w is never listed again.
Remove(w) ==
    /\ ~gone[w]
    /\ diskIn' = [diskIn EXCEPT ![w] = FALSE] /\ gone' = [gone EXCEPT ![w] = TRUE] /\ dirty' = TRUE
    /\ UNCHANGED <<diskHead, reading, readKey, readForce, snapKey, loaded, running, again, asked,
                   passKey, passRead, wips, stalePass, staleShown>>

\* w is listed again at the HEAD it had.
Return(w) ==
    /\ ~diskIn[w] /\ ~gone[w]
    /\ diskIn' = [diskIn EXCEPT ![w] = TRUE] /\ dirty' = TRUE
    /\ UNCHANGED <<diskHead, gone, reading, readKey, readForce, snapKey, loaded, running, again, asked,
                   passKey, passRead, wips, stalePass, staleShown>>

StartRead(f) ==
    /\ ~reading
    /\ reading' = TRUE /\ readKey' = DiskKey /\ readForce' = f /\ dirty' = FALSE
    /\ UNCHANGED <<diskHead, diskIn, gone, snapKey, loaded, running, again, asked, passKey, passRead,
                   wips, stalePass, staleShown>>

ApplyRead ==
    /\ reading
    /\ reading' = FALSE /\ snapKey' = readKey /\ loaded' = TRUE
    /\ IF running
       THEN IF readKey = None
            THEN \* `forget` while running: again, key and start dropped.
                 /\ again' = TRUE /\ passKey' = None /\ wips' = None /\ stalePass' = TRUE
                 /\ UNCHANGED <<running, asked, passRead>>
            ELSE /\ again' = (again \/ readForce \/ readKey # passKey)
                 /\ asked' = (asked \/ readForce)
                 /\ passKey' = IF KeyWhileRunning THEN readKey ELSE passKey
                 /\ UNCHANGED <<running, passRead, wips, stalePass>>
       ELSE /\ Idle(readKey, readForce) /\ UNCHANGED <<again, asked>>
    /\ UNCHANGED <<diskHead, diskIn, gone, dirty, readKey, readForce, staleShown>>

\* What the pass's statuses found: each candidate's row, or none for one
\* removed meanwhile whose status ran after it went.
Found == {f \in Keys : \A w \in W : f[w] = passRead[w] \/ (f[w] = 0 /\ gone[w])}

Finish ==
    /\ running
    /\ \E found \in Found :
        LET stale == passKey = None
            shown == IF StaleSkip /\ stale THEN wips ELSE found
        IN /\ staleShown' = (staleShown \/ (stalePass /\ ~(StaleSkip /\ stale)))
           /\ again' = FALSE /\ asked' = FALSE
           /\ IF again
              THEN \* the follow-up, `worktree_pass(asked)`, from the landed wips
                   IF snapKey = None
                   THEN /\ passKey' = None /\ wips' = None /\ running' = FALSE
                        /\ UNCHANGED <<passRead, stalePass>>
                   ELSE IF snapKey = passKey /\ ~asked
                   THEN /\ running' = FALSE /\ wips' = shown /\ UNCHANGED <<passKey, passRead, stalePass>>
                   ELSE /\ running' = TRUE /\ passKey' = snapKey /\ passRead' = snapKey
                        /\ stalePass' = FALSE /\ wips' = shown
              ELSE /\ running' = FALSE /\ wips' = shown /\ UNCHANGED <<passKey, passRead, stalePass>>
    /\ UNCHANGED <<diskHead, diskIn, gone, dirty, reading, readKey, readForce, snapKey, loaded>>

Next ==
    \/ \E w \in W : Commit(w) \/ Leave(w) \/ Remove(w) \/ Return(w)
    \/ \E f \in BOOLEAN : StartRead(f)
    \/ ApplyRead
    \/ Finish

Spec == Init /\ [][Next]_vars

Quiet == ~reading /\ ~dirty /\ ~running /\ loaded
OnList == Quiet => wips = DiskKey
NoStaleRows == ~staleShown
====
