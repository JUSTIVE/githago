---- MODULE IndexMutex ----
\* The watcher's index repair against an operation, step by step, as the
\* code takes them (IndexLock.tla folds the repair's `try_lock`, its
\* `index.lock` test and git's own O_EXCL into one step, and lets the
\* repair start only while no operation runs):
\* - src/store.rs `Store::tick`: the check is started only with `busy`
\*   false, no load in flight, no background fetch (`TickRepair`); the
\*   blocking closure runs later, the status first, so an operation can
\*   start in between.
\* - src/git.rs `repair_index`: `index_mutex(root).try_lock()` (`RepTry`),
\*   then `index.lock` exists? (`RepTest`), then `git update-index -q
\*   --refresh`, which takes index.lock with O_EXCL (`RepGit`) and lets go
\*   (`RepEnd`, the mutex dropped with it).
\* - src/store.rs `Store::run_then` / `start`: `busy` set on the engine
\*   thread (`OpStart`), then on the blocking thread `git::index_writer`
\*   locks the same mutex, waiting (`OpLock`), then the work's git takes
\*   index.lock with O_EXCL and fails with "File exists" if it is held
\*   (`OpGit`), lets go (`OpEnd`).
\* - a terminal git that writes the index (`TermGit`).
\*
\* The promise (OwnNeverFailsOp): an operation the user started never
\* fails because githago's own repair holds index.lock.
\* TryLock = TRUE is the code. TryLock = FALSE is a mutation: the repair
\* trusts the tick's busy gate and takes no mutex.
EXTENDS Naturals

CONSTANTS TryLock, MaxOps, MaxRepairs

VARIABLES lock, mutex, busy, op, rep, term, ops, repairs, bad

vars == <<lock, mutex, busy, op, rep, term, ops, repairs, bad>>

Init ==
    /\ lock = "none" /\ mutex = "none" /\ busy = FALSE
    /\ op = "idle" /\ rep = "idle" /\ term = "idle"
    /\ ops = 0 /\ repairs = 0 /\ bad = {}

TypeOK ==
    /\ lock \in {"none", "op", "repair", "term"}
    /\ mutex \in {"none", "op", "repair"}
    /\ busy \in BOOLEAN
    /\ op \in {"idle", "gated", "held", "git"}
    /\ rep \in {"idle", "spawned", "held", "tested", "git"}
    /\ term \in {"idle", "git"}
    /\ ops \in 0..MaxOps /\ repairs \in 0..MaxRepairs
    /\ bad \subseteq {"op"}

\* Store::tick: due, nothing busy: the check (and its repair) is spawned.
TickRepair ==
    /\ rep = "idle" /\ ~busy /\ repairs < MaxRepairs
    /\ rep' = "spawned" /\ repairs' = repairs + 1
    /\ UNCHANGED <<lock, mutex, busy, op, term, ops, bad>>

\* repair_index: try_lock (gives up when held); without TryLock, nothing.
RepTry ==
    /\ rep = "spawned"
    /\ IF ~TryLock
          THEN rep' = "held" /\ UNCHANGED mutex
          ELSE IF mutex = "none"
                 THEN rep' = "held" /\ mutex' = "repair"
                 ELSE rep' = "idle" /\ UNCHANGED mutex
    /\ UNCHANGED <<lock, busy, op, term, ops, repairs, bad>>

\* `git_dir.join("index.lock").exists()`.
RepTest ==
    /\ rep = "held"
    /\ IF lock = "none"
          THEN rep' = "tested" /\ UNCHANGED mutex
          ELSE /\ rep' = "idle"
               /\ mutex' = (IF mutex = "repair" THEN "none" ELSE mutex)
    /\ UNCHANGED <<lock, busy, op, term, ops, repairs, bad>>

\* update-index takes index.lock (O_EXCL; it gives up quietly when taken).
RepGit ==
    /\ rep = "tested"
    /\ IF lock = "none"
          THEN rep' = "git" /\ lock' = "repair" /\ UNCHANGED mutex
          ELSE /\ rep' = "idle" /\ UNCHANGED lock
               /\ mutex' = (IF mutex = "repair" THEN "none" ELSE mutex)
    /\ UNCHANGED <<busy, op, term, ops, repairs, bad>>

RepEnd ==
    /\ rep = "git"
    /\ rep' = "idle" /\ lock' = "none"
    /\ mutex' = (IF mutex = "repair" THEN "none" ELSE mutex)
    /\ UNCHANGED <<busy, op, term, ops, repairs, bad>>

\* Store::run_then: busy on the engine thread.
OpStart ==
    /\ op = "idle" /\ ~busy /\ ops < MaxOps
    /\ op' = "gated" /\ busy' = TRUE /\ ops' = ops + 1
    /\ UNCHANGED <<lock, mutex, rep, term, repairs, bad>>

\* index_writer: lock() waits for the repair to let go.
OpLock ==
    /\ op = "gated" /\ mutex = "none"
    /\ op' = "held" /\ mutex' = "op"
    /\ UNCHANGED <<lock, busy, rep, term, ops, repairs, bad>>

\* The work's git (`git add`, `git commit`, `git stash push`).
OpGit ==
    /\ op = "held"
    /\ IF lock = "none"
          THEN op' = "git" /\ lock' = "op" /\ UNCHANGED <<mutex, busy, bad>>
          ELSE /\ op' = "idle" /\ mutex' = "none" /\ busy' = FALSE
               /\ bad' = (IF lock = "repair" THEN bad \cup {"op"} ELSE bad)
               /\ UNCHANGED lock
    /\ UNCHANGED <<rep, term, ops, repairs>>

OpEnd ==
    /\ op = "git"
    /\ op' = "idle" /\ lock' = "none" /\ mutex' = "none" /\ busy' = FALSE
    /\ UNCHANGED <<rep, term, ops, repairs, bad>>

TermGit ==
    /\ term = "idle" /\ lock = "none"
    /\ term' = "git" /\ lock' = "term"
    /\ UNCHANGED <<mutex, busy, op, rep, ops, repairs, bad>>

TermEnd ==
    /\ term = "git"
    /\ term' = "idle" /\ lock' = "none"
    /\ UNCHANGED <<mutex, busy, op, rep, ops, repairs, bad>>

Next == TickRepair \/ RepTry \/ RepTest \/ RepGit \/ RepEnd
     \/ OpStart \/ OpLock \/ OpGit \/ OpEnd \/ TermGit \/ TermEnd

Spec == Init /\ [][Next]_vars
    /\ WF_vars(RepTry) /\ WF_vars(RepTest) /\ WF_vars(RepGit) /\ WF_vars(RepEnd)
    /\ WF_vars(OpLock) /\ WF_vars(OpGit) /\ WF_vars(OpEnd) /\ WF_vars(TermEnd)

OwnNeverFailsOp == "op" \notin bad

\* An operation that has started gets past the mutex (no wait forever).
OpProceeds == (op = "gated") ~> (op # "gated")
====
