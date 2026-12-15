---- MODULE WorktreePass ----
\* The status pass over the other worktrees (docs/design/worktree-wip.md,
\* section 2.6; src/store.rs `worktree_pass`, its call in `refresh_focusing`
\* when a read is applied, `Marks.wip_pass` (`WipPass`); src/git.rs
\* `worktree_candidates`, `read_worktree_wips`).
\*
\* One other worktree W, always dirty, whose HEAD moves when it commits
\* (`diskHead`). The window's reads of the repository (one at a time: the
\* order of overlapping reads is StoreRefresh's) carry W's HEAD from
\* `git worktree list` into the snapshot. A pass takes its candidates, and
\* so the HEAD its row hangs on, from the snapshot when it starts; its
\* status runs later and its result lands later.
\*
\* Origins of a read (src/store.rs `Origin`):
\*   "refresh": the toolbar's Refresh / Cmd-R (`Store::refresh` from dock.rs
\*              or menu_bar.rs),
\*   "op":      every other `Origin::User` read: an operation's own read
\*              (`start`), a tab shown (`shown`), a page (`load_more`),
\*              a fetch's read, Dismiss, Try again,
\*   "watcher": the file-system watcher (`Origin::Watcher`).
\* The code calls `worktree_pass(origin == Origin::Refresh)`: only "refresh"
\* forces a pass; "op" reads are `Origin::User`.
\*
\* Promises:
\* - Throttled: a pass starts within 30 s of the last one, for the same
\*   worktrees and HEADs, only when the user asked for it (Refresh, Cmd-R):
\*   the brief's cost bound ("at most once per 30 s unless the user
\*   refreshes"; crepe's 83 worktrees cost about 15 s of git per pass).
\* - OnHead: once nothing is loading (no read in flight, nothing the
\*   watcher saw left unread, no pass running), W's row hangs on the
\*   commit W is on.
\*
\* The code: ForceOps = FALSE (force only from the toolbar's Refresh),
\* AgainOnKey = TRUE (`p.again |= force || key != p.key`), RerunForced =
\* FALSE (the follow-up is `worktree_pass(asked)`, forced only when a
\* Refresh asked for it; a changed key starts it through the key check).
\* The `AsWritten` configs are the code before this fix (ForceOps = TRUE,
\* AgainOnKey = FALSE, RerunForced = TRUE) and violate the invariants.
\*
\* The key is the listed candidates' (path, HEAD): a worktree whose HEAD is
\* not among the listed commits is not read (`git::listed_worktrees`), and
\* a pass waits at least ten times the last one's length before another
\* for the same key; the model's `Window` stands for that wait.
EXTENDS Integers

CONSTANTS MaxHead, MaxT, Window, ForceOps, AgainOnKey, RerunForced

Origins == {"refresh", "op", "watcher"}

VARIABLES
    diskHead,      \* W's HEAD on disk
    dirty,         \* the watcher saw a change no read has started after
    reading,       \* a read is in flight
    readHead,      \* W's HEAD as that read saw it
    readOrigin,    \* its origin
    snapHead,      \* W's HEAD in the applied snapshot (0: none yet)
    running,       \* WipPass.running
    again,         \* WipPass.again
    againExplicit, \* ghost: a Refresh asked for the follow-up
    passKey,       \* WipPass.key (the HEAD of the last pass started)
    passHead,      \* the HEAD the running pass's row will hang on
    started,       \* WipPass.started (-1: never), in ticks
    now,           \* the clock, in ticks of Window
    wipHead,       \* the HEAD W's row hangs on (Weaving.wips; 0: no row)
    throttleBroken \* ghost: a pass started inside the window, same key, unasked

vars == <<diskHead, dirty, reading, readHead, readOrigin, snapHead, running, again,
          againExplicit, passKey, passHead, started, now, wipHead, throttleBroken>>

Heads == 1..MaxHead

TypeOK ==
    /\ diskHead \in Heads
    /\ dirty \in BOOLEAN
    /\ reading \in BOOLEAN
    /\ readHead \in 0..MaxHead
    /\ readOrigin \in Origins
    /\ snapHead \in 0..MaxHead
    /\ running \in BOOLEAN
    /\ again \in BOOLEAN
    /\ againExplicit \in BOOLEAN
    /\ passKey \in 0..MaxHead
    /\ passHead \in 0..MaxHead
    /\ started \in -1..MaxT
    /\ now \in 0..MaxT
    /\ wipHead \in 0..MaxHead
    /\ throttleBroken \in BOOLEAN

Init ==
    /\ diskHead = 1
    /\ dirty = FALSE
    /\ reading = FALSE
    /\ readHead = 0
    /\ readOrigin = "op"
    /\ snapHead = 0
    /\ running = FALSE
    /\ again = FALSE
    /\ againExplicit = FALSE
    /\ passKey = 0
    /\ passHead = 0
    /\ started = -1
    /\ now = 0
    /\ wipHead = 0
    /\ throttleBroken = FALSE

\* `fresh` in worktree_pass: the last pass began under 30 s ago, same key.
Fresh(key) == started # -1 /\ now - started < Window /\ passKey = key

Force(o) == o = "refresh" \/ (ForceOps /\ o = "op")

\* worktree_pass with no pass running: start one unless fresh and not
\* forced. `explicit`: the user's Refresh asked for it (ghost).
StartOrSkip(force, key, explicit) ==
    IF Fresh(key) /\ ~force
    THEN /\ running' = FALSE
         /\ UNCHANGED <<passKey, passHead, started, throttleBroken>>
    ELSE /\ running' = TRUE
         /\ started' = now
         /\ passKey' = key
         /\ passHead' = key
         /\ throttleBroken' = (throttleBroken \/ (Fresh(key) /\ ~explicit))

\* W commits (a terminal, another githago tab): its branch's ref under the
\* common dir changes, which the watcher's signature sees (git::signature).
Commit ==
    /\ diskHead < MaxHead
    /\ diskHead' = diskHead + 1
    /\ dirty' = TRUE
    /\ UNCHANGED <<reading, readHead, readOrigin, snapHead, running, again, againExplicit,
                   passKey, passHead, started, now, wipHead, throttleBroken>>

\* refresh_focusing: a read starts (Snapshot::load_signed runs `git
\* worktree list`). The watcher starts one only for a change it saw
\* (`tick`, `Fire`); a read started after the change reads it.
StartRead(o) ==
    /\ ~reading
    /\ o = "watcher" => dirty
    /\ reading' = TRUE
    /\ readHead' = diskHead
    /\ readOrigin' = o
    /\ dirty' = FALSE
    /\ UNCHANGED <<diskHead, snapHead, running, again, againExplicit, passKey, passHead,
                   started, now, wipHead, throttleBroken>>

\* refresh_focusing, the read applied: `snapshot.set(snapshot)` then
\* `worktree_pass(origin == Origin::User)` in the same batch.
ApplyRead ==
    /\ reading
    /\ reading' = FALSE
    /\ snapHead' = readHead
    /\ IF running
       THEN /\ again' = (again \/ Force(readOrigin) \/ (AgainOnKey /\ readHead # passKey))
            /\ againExplicit' = (againExplicit \/ readOrigin = "refresh")
            /\ UNCHANGED <<running, passKey, passHead, started, throttleBroken>>
       ELSE /\ StartOrSkip(Force(readOrigin), readHead, readOrigin = "refresh")
            /\ UNCHANGED <<again, againExplicit>>
    /\ UNCHANGED <<diskHead, dirty, readHead, readOrigin, now, wipHead>>

\* The pass's task: read_worktree_wips returns, `running = false`, the
\* result is set (its rows hang on the HEAD from the candidates), and a
\* pass asked for meanwhile follows (`worktree_pass(true)`).
FinishPass ==
    /\ running
    /\ wipHead' = passHead
    /\ again' = FALSE
    /\ againExplicit' = FALSE
    /\ IF again
       THEN StartOrSkip(RerunForced \/ againExplicit, snapHead, againExplicit)
       ELSE /\ running' = FALSE
            /\ UNCHANGED <<passKey, passHead, started, throttleBroken>>
    /\ UNCHANGED <<diskHead, dirty, reading, readHead, readOrigin, snapHead, now>>

Tick ==
    /\ now < MaxT
    /\ now' = now + 1
    /\ UNCHANGED <<diskHead, dirty, reading, readHead, readOrigin, snapHead, running, again,
                   againExplicit, passKey, passHead, started, wipHead, throttleBroken>>

Next ==
    \/ Commit
    \/ \E o \in Origins : StartRead(o)
    \/ ApplyRead
    \/ FinishPass
    \/ Tick

Spec == Init /\ [][Next]_vars

\* The cost bound.
Throttled == ~throttleBroken

\* Once nothing is loading, W's row is on the commit W is on.
Quiet == ~reading /\ ~dirty /\ ~running /\ snapHead # 0
OnHead == Quiet => wipHead = diskHead
====
