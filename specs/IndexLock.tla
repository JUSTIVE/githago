---- MODULE IndexLock ----
\* githago's reads against `.git/index.lock` (src/git.rs
\* `Snapshot::load_signed`: `git()` runs every read with
\* GIT_OPTIONAL_LOCKS=0; `repair_index` / `index_writer`: the watcher's
\* `update-index -q --refresh` and an operation's git, one at a time per
\* repository; src/store.rs `Store::run_then` / `start`: an operation
\* takes the busy gate, which does not wait for loads in flight, and runs
\* its work under `index_writer`; `refresh_as`: loads started by the
\* watcher, an operation's end, Refresh, a tab shown; `tick`: the
\* watcher's check, which repairs a stale index).
\*
\* git takes index.lock with O_EXCL and gives up at once when it is there
\* ("Unable to create '.git/index.lock': File exists"). The promises:
\* - OwnReadNeverFailsOp: an operation the user started (Stage, Commit,
\*   Stash, Pop, a branch switch) never fails because githago's own read
\*   holds index.lock.
\* - TerminalUnharmed: a git command the user runs in a terminal never
\*   fails because githago's read holds index.lock (what
\*   GIT_OPTIONAL_LOCKS=0 is for).
\*
\* Refresh = TRUE is the first fix round (the load's `update-index
\* --refresh` takes the lock); Refresh = FALSE: no read takes it (the
\* code). Repair = TRUE: the idle watcher's `repair_index` takes it (the
\* code: only when `git diff-files` lists stat-only entries and the
\* status was slow, at most every 10 s, and only when index.lock is not
\* there). Mutex = TRUE: githago's own operations wait for its own
\* refresh or repair to let go (`index_writer`; the repair's `try_lock`
\* gives up while an operation runs), the code.
EXTENDS Naturals

CONSTANTS MaxLoads, Refresh, Mutex, Repair

VARIABLES
    lock,     \* who holds index.lock: "none" | "load" | "op" | "term" | "repair"
    loads,    \* the load in flight: "idle" | "start" | "refresh" | "read"
    started,  \* loads started so far (bound)
    busy,     \* Store.busy
    op,       \* the operation: "idle" | "run" | "locked"
    term,     \* the terminal git: "idle" | "locked"
    repairs,  \* repairs so far (bound)
    bad

vars == <<lock, loads, started, busy, op, term, repairs, bad>>

Init ==
    /\ lock = "none" /\ loads = "idle" /\ started = 0 /\ busy = FALSE
    /\ op = "idle" /\ term = "idle" /\ repairs = 0 /\ bad = {}

TypeOK ==
    /\ lock \in {"none", "load", "op", "term", "repair"}
    /\ repairs \in 0..2
    /\ loads \in {"idle", "start", "refresh", "read"}
    /\ started \in 0..MaxLoads /\ busy \in BOOLEAN
    /\ op \in {"idle", "run", "locked"} /\ term \in {"idle", "locked"}
    /\ bad \subseteq {"op", "term"}

\* Store::refresh_as (the watcher's Fire, Refresh, Store::shown): a load
\* starts on its blocking thread. One at a time keeps the model small.
LoadStart ==
    /\ loads = "idle" /\ started < MaxLoads
    /\ loads' = "start" /\ started' = started + 1
    /\ UNCHANGED <<lock, busy, op, term, repairs, bad>>

\* Snapshot::load_signed: `index.lock` absent, so `update-index -q
\* --refresh` runs and takes it (Refresh); it fails quietly if another git
\* has it. With Refresh = FALSE, straight to the reads.
LoadRefresh ==
    /\ loads = "start"
    /\ IF Refresh /\ lock = "none"
          THEN /\ lock' = "load" /\ loads' = "refresh"
          ELSE /\ loads' = "read" /\ UNCHANGED lock
    /\ UNCHANGED <<started, busy, op, term, repairs, bad>>

\* update-index writes (or rolls back) and lets go; signature, then the
\* six reads (GIT_OPTIONAL_LOCKS=0: no lock).
LoadUnlock ==
    /\ loads = "refresh"
    /\ lock' = "none" /\ loads' = "read"
    /\ UNCHANGED <<started, busy, op, term, repairs, bad>>

\* The load lands (Loads::finish).
LoadEnd ==
    /\ loads = "read"
    /\ loads' = "idle"
    /\ UNCHANGED <<lock, started, busy, op, term, repairs, bad>>

\* Store::run_then: the gate is taken; it does not look at loads in flight.
OpStart ==
    /\ ~busy /\ op = "idle"
    /\ busy' = TRUE /\ op' = "run"
    /\ UNCHANGED <<lock, loads, started, term, repairs, bad>>

\* The operation's git (`git add`, `git commit`, `git stash push`,
\* `git switch`) takes index.lock; when githago's own read holds it the
\* operation fails, the error bar shows git's "File exists" (with Mutex,
\* it waits for that refresh or the watcher's repair instead). A terminal's lock is the
\* user's own doing and left out (the op just waits here).
OpGit ==
    /\ op = "run"
    /\ \/ lock = "none" /\ lock' = "op" /\ op' = "locked" /\ UNCHANGED bad
       \/ lock \in {"load", "repair"} /\ ~Mutex /\ op' = "idle" /\ busy' = FALSE
          /\ bad' = bad \cup {"op"} /\ UNCHANGED lock
    /\ (lock \in {"load", "repair"} /\ ~Mutex) \/ UNCHANGED busy
    /\ UNCHANGED <<loads, started, term, repairs>>

\* The operation's git lets go; Store::start opens the gate and starts the
\* operation's own read.
OpEnd ==
    /\ op = "locked"
    /\ lock' = "none" /\ op' = "idle" /\ busy' = FALSE
    /\ IF loads = "idle" /\ started < MaxLoads
          THEN loads' = "start" /\ started' = started + 1
          ELSE UNCHANGED <<loads, started>>
    /\ UNCHANGED <<term, repairs, bad>>

\* A git in a terminal that writes the index (`git add`, `git commit`).
TermGit ==
    /\ term = "idle"
    /\ \/ lock = "none" /\ lock' = "term" /\ term' = "locked" /\ UNCHANGED bad
       \/ lock \in {"load", "repair"} /\ bad' = bad \cup {"term"} /\ UNCHANGED <<lock, term>>
    /\ UNCHANGED <<loads, started, busy, op, repairs>>

TermEnd ==
    /\ term = "locked"
    /\ lock' = "none" /\ term' = "idle"
    /\ UNCHANGED <<loads, started, busy, op, repairs, bad>>

\* git::repair_index from the watcher's check (Store::tick started it with
\* nothing busy and no load in flight, but an operation may start while
\* it runs): with Mutex its `try_lock` gives up while an operation holds
\* `index_writer` (op # "idle"); it gives up too when index.lock is there.
RepairStart ==
    /\ Repair /\ repairs < 2 /\ lock = "none"
    /\ ~(Mutex /\ op # "idle")
    /\ lock' = "repair" /\ repairs' = repairs + 1
    /\ UNCHANGED <<loads, started, busy, op, term, bad>>

RepairEnd ==
    /\ lock = "repair"
    /\ lock' = "none"
    /\ UNCHANGED <<loads, started, busy, op, term, repairs, bad>>

Next == LoadStart \/ LoadRefresh \/ LoadUnlock \/ LoadEnd \/ OpStart \/ OpGit \/ OpEnd \/ TermGit \/ TermEnd \/ RepairStart \/ RepairEnd

Spec == Init /\ [][Next]_vars

OwnReadNeverFailsOp == "op" \notin bad
TerminalUnharmed == "term" \notin bad
====
