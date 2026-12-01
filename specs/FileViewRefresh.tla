---- MODULE FileViewRefresh ----
\* The file view (A16) against the repository changing under it: FILE
\* HISTORY's list and its work in progress row across watcher / refresh
\* reads (src/store/inspect.rs `open_file`, `read_file_log`,
\* `file_entries`, `follow_file`, `reread_file_log`; src/store.rs
\* `refresh_focusing`'s apply).
\*
\* The file's history on disk is the commits 1..diskN (diskN newest); the
\* work tree may hold changes to it (`dirty`). A commit of those changes
\* (githago's own, or a terminal's that the watcher sees) adds commit
\* diskN + 1 and leaves the file clean.
\*
\* The promise (`ListsDisk`): once nothing is loading and the window has
\* read the disk as it is, FILE HISTORY lists every commit that touched the
\* file (the window shows the repository as it is).
\* The second (`WipCommittedSelectsIt`): the work in progress selected and
\* then committed, the selection is the commit that took it, not an older one.
\*
\* Reread = TRUE is the code: an applied read whose HEAD commit (or
\* whether the file is changed) differs from the snapshot it replaces calls
\* `read_file_log` again (`reread_file_log`), and `follow_file` lets go of
\* the work in progress gone (`at` None), the selection left to the
\* landing. Reread = FALSE is the code before: the list read once, at
\* `open_file` (and Try again, only offered on an error), and the work in
\* progress gone selecting `log.first()`. A re-read asks as many rows as
\* are shown and keeps the list on a failure; a selected commit the re-read
\* no longer lists (amended, reset away) selects the first row: neither is
\* modelled.
EXTENDS Naturals

CONSTANTS MaxCommits, MaxLoads, Reread

VARIABLES
    diskN,     \* commits that touched the file, on disk
    dirty,     \* the file is changed in the work tree, on disk
    ver,       \* bumped by every change on disk
    load,      \* a snapshot read in flight: [stage, n, d, v]; stage "asked" before it reads
    loads,     \* loads started (bound)
    snapN,     \* HEAD's file history length in the applied snapshot
    snapDirty, \* the applied snapshot lists the file as changed
    snapVer,   \* the disk version the applied snapshot read
    log,       \* Inspect.log: commits listed (the newest n of them)
    logRead,   \* read_file_log in flight: 0 none, Asked, or the n it read
    at,        \* Inspect.at: Wip the work in progress, 0 none, k commit k
    tookWip    \* the work in progress was selected when it was committed: the commit it went to

vars == <<diskN, dirty, ver, load, loads, snapN, snapDirty, snapVer, log, logRead, at, tookWip>>

Wip == 99    \* find::WORK_TREE
Asked == 98  \* read_file_log started, git not yet read

NoLoad == [stage |-> "none", n |-> 0, d |-> FALSE, v |-> 0]

Init ==
    /\ diskN = 1 /\ dirty = TRUE /\ ver = 0
    /\ load = NoLoad /\ loads = 0
    /\ snapN = 1 /\ snapDirty = TRUE /\ snapVer = 0
    \* open_file: the list loading, its read asked.
    /\ log = 0 /\ logRead = Asked /\ at = 0 /\ tookWip = 0

TypeOK ==
    /\ diskN \in 1..MaxCommits /\ dirty \in BOOLEAN /\ ver \in Nat
    /\ load.stage \in {"none", "asked", "read"}
    /\ loads \in 0..MaxLoads
    /\ snapN \in 1..MaxCommits /\ snapDirty \in BOOLEAN
    /\ log \in 0..MaxCommits
    /\ logRead \in {0, Asked} \cup (1..MaxCommits)
    /\ at \in 0..MaxCommits \cup {Wip} /\ tookWip \in 0..MaxCommits

\* An editor writes the file.
Edit ==
    /\ ~dirty
    /\ dirty' = TRUE /\ ver' = ver + 1
    /\ UNCHANGED <<diskN, load, loads, snapN, snapDirty, snapVer, log, logRead, at, tookWip>>

\* The changes committed (a terminal's git commit, or githago's Commit).
Commit ==
    /\ dirty /\ diskN < MaxCommits
    /\ diskN' = diskN + 1 /\ dirty' = FALSE /\ ver' = ver + 1
    /\ tookWip' = IF at = Wip THEN diskN + 1 ELSE tookWip
    /\ UNCHANGED <<load, loads, snapN, snapDirty, snapVer, log, logRead, at>>

\* Store::refresh (the watcher's, or after githago's own operation): a
\* newer load replaces an older (StoreRefresh's generations).
LoadStart ==
    /\ loads < MaxLoads
    /\ loads' = loads + 1
    /\ load' = [stage |-> "asked", n |-> 0, d |-> FALSE, v |-> 0]
    /\ UNCHANGED <<diskN, dirty, ver, snapN, snapDirty, snapVer, log, logRead, at, tookWip>>

\* Snapshot::load reads the disk.
LoadRead ==
    /\ load.stage = "asked"
    /\ load' = [stage |-> "read", n |-> diskN, d |-> dirty, v |-> ver]
    /\ UNCHANGED <<diskN, dirty, ver, loads, snapN, snapDirty, snapVer, log, logRead, at, tookWip>>

\* refresh_focusing's apply, then follow_file's effect over the new
\* snapshot: the work in progress selected and gone selects the newest
\* commit listed (`log.first()`).
LoadApply ==
    /\ load.stage = "read"
    /\ load' = NoLoad
    /\ snapN' = load.n /\ snapDirty' = load.d /\ snapVer' = load.v
    /\ IF Reread /\ (load.n # snapN \/ load.d # snapDirty)
          THEN /\ logRead' = Asked
               /\ at' = IF at = Wip /\ ~load.d THEN 0 ELSE at
          ELSE /\ UNCHANGED logRead
               /\ at' = IF at = Wip /\ ~load.d THEN log ELSE at
    /\ UNCHANGED <<diskN, dirty, ver, loads, log, tookWip>>

\* find::file_history reads the disk (--follow, from the top).
LogRead ==
    /\ logRead = Asked
    /\ logRead' = diskN
    /\ UNCHANGED <<diskN, dirty, ver, load, loads, snapN, snapDirty, snapVer, log, at, tookWip>>

\* read_file_log's landing: the list replaced; with nothing selected, the
\* work in progress while the snapshot lists the file as changed, else the
\* newest commit.
LogLand ==
    /\ logRead \in 1..MaxCommits
    /\ log' = logRead /\ logRead' = 0
    /\ at' = IF at = 0 THEN (IF snapDirty THEN Wip ELSE logRead) ELSE at
    /\ UNCHANGED <<diskN, dirty, ver, load, loads, snapN, snapDirty, snapVer, tookWip>>

Next == Edit \/ Commit \/ LoadStart \/ LoadRead \/ LoadApply \/ LogRead \/ LogLand

Spec == Init /\ [][Next]_vars

\* Nothing loading, and the window has read the disk as it is.
Quiet == load = NoLoad /\ logRead = 0 /\ snapVer = ver

ListsDisk == Quiet => log = diskN

WipCommittedSelectsIt == (Quiet /\ tookWip # 0 /\ tookWip = diskN /\ at \in 1..MaxCommits) => at = tookWip
====
