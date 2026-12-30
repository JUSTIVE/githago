---- MODULE BranchLeadPin ----
\* The sidebar's pin across reads and operations
\* (docs/design/branch-lead-lane.md 3.2; src/store.rs `Weaving.pin`, the
\* `lead` memo, `Store::select_branch`, `settle_pin`, the rename's `done`
\* in `branch_op`, `Store::run_then` / `start`, `refresh_focusing_held`'s
\* apply and `Loads::finish`; src/shell/sidebar.rs `local_rows`' press).
\*
\* Branches main, topic (and topic2, topic renamed). HEAD starts on main.
\* The user presses LOCAL rows (Press), checks out a branch (a double
\* click: Checkout*), renames topic to topic2 from its menu (Rename*). Any
\* read (Refresh, a page, a fetch's read, the watcher outside an
\* operation) reads the disk when it starts (StartRead) and lands in any
\* order; a read older than the last applied one is dropped (Land).
\*
\* `expect` is a ghost: the branch the user last chose, following its
\* name (a rename of it moves it), or "none" (HEAD leads) once the user
\* checks out after choosing. `Leader` is the line the `lead` memo puts on
\* lane 0: the pin while its branch is listed, else HEAD's.
\*
\* Promise (LeadsChosen): once no operation runs and no read is in
\* flight, lane 0 holds the branch the user last chose, or HEAD's when
\* they chose none or checked out since.
\*
\* Fix = FALSE is the code (BranchLeadPinAsWritten.cfg: must exit 12).
\* Fix = TRUE is a suggested fix (BranchLeadPin.cfg: passes): a press
\* always stores its branch (HEAD's too), the checkout clears the pin as it
\* starts instead of every read whose HEAD name differs, and a read clears
\* a pin for its branch being gone only outside an operation (one may be
\* renaming it) and only if it started after the pin was set (`pinAt`, the
\* clock when it was set or moved by the rename). External checkouts are
\* left out, so the fix's rule for them (a HEAD change no in-app checkout
\* explains, seen by a read started after the pin) is not checked here.
EXTENDS Integers, FiniteSets

CONSTANTS Fix, MaxClock,
    Ops,            \* the operations the user may run: SUBSET {"checkout", "rename"}
    PressWhileBusy, \* whether a sidebar press may come while an operation runs
    InitHead        \* the branch HEAD starts on

Branches == {"main", "topic", "topic2"}
None == "none"

VARIABLES
    disk,     \* the repository: [head, refs]
    snap,     \* Store.snapshot: [head, refs]
    pin,      \* Weaving.pin: a branch name or None
    pinAt,    \* (fix) the clock when the pin was set
    expect,   \* ghost: the user's choice
    clock,    \* Loads.started (also bumped by an operation's start, for the fix)
    applied,  \* Loads.applied
    reads,    \* reads in flight: [gen, head, refs]
    op,       \* "idle" | "checkout" | "rename"
    phase,    \* "none" | "started" | "worked"
    target    \* the checkout's branch

vars == <<disk, snap, pin, pinAt, expect, clock, applied, reads, op, phase, target>>

State == [head : Branches, refs : SUBSET Branches]

Init ==
    /\ disk = [head |-> InitHead, refs |-> {"main", "topic"}]
    /\ snap = disk
    /\ pin = None
    /\ pinAt = 0
    /\ expect = None
    /\ clock = 0
    /\ applied = 0
    /\ reads = {}
    /\ op = "idle"
    /\ phase = "none"
    /\ target = None

TypeOK ==
    /\ disk \in State /\ snap \in State
    /\ pin \in Branches \cup {None}
    /\ expect \in Branches \cup {None}
    /\ clock \in 0..MaxClock /\ applied \in 0..MaxClock
    /\ reads \subseteq [gen : 1..MaxClock, head : Branches, refs : SUBSET Branches]
    /\ op \in {"idle", "checkout", "rename"}
    /\ phase \in {"none", "started", "worked"}

busy == op # "idle"

\* Store::refresh_as / load_more / the watcher's tick (only when not busy) /
\* the fetch's read: a load starts and reads the disk.
StartRead ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ reads' = reads \cup {[gen |-> clock + 1, head |-> disk.head, refs |-> disk.refs]}
    /\ UNCHANGED <<disk, snap, pin, pinAt, expect, applied, op, phase, target>>

\* refresh_focusing_held's spawn, after `blocking`: Loads::finish, then in
\* one batch snapshot.set and settle_pin(old_head).
Land(r) ==
    /\ reads' = reads \ {r}
    /\ IF r.gen > applied
       THEN /\ applied' = r.gen
            /\ snap' = [head |-> r.head, refs |-> r.refs]
            /\ LET moved == r.head # snap.head
                   gone == pin # None /\ pin \notin r.refs
               IN pin' = IF Fix
                         THEN IF gone /\ ~busy /\ r.gen > pinAt THEN None ELSE pin
                         ELSE IF pin # None /\ (moved \/ gone) THEN None ELSE pin
       ELSE UNCHANGED <<applied, snap, pin>>
    /\ UNCHANGED <<disk, pinAt, expect, clock, op, phase, target>>

\* local_rows' on_press -> Store::select_branch: HEAD's own branch row
\* pins None (the code); the fix pins it too.
Press(b) ==
    /\ PressWhileBusy \/ ~busy
    /\ b \in snap.refs
    /\ pin' = IF ~Fix /\ b = snap.head THEN None ELSE b
    /\ pinAt' = clock
    /\ expect' = b
    /\ UNCHANGED <<disk, snap, clock, applied, reads, op, phase, target>>

\* A double click: the checkout (Store::run_then: busy set). The fix
\* clears the pin here, the user's own "this is my line now".
CheckoutStart(b) ==
    /\ "checkout" \in Ops
    /\ ~busy
    /\ b \in snap.refs /\ b # snap.head
    /\ op' = "checkout" /\ phase' = "started" /\ target' = b
    /\ expect' = None
    /\ pin' = IF Fix THEN None ELSE pin
    /\ UNCHANGED <<disk, snap, pinAt, clock, applied, reads>>

\* The rename from the branch's menu (branch_op -> run).
RenameStart ==
    /\ "rename" \in Ops
    /\ ~busy
    /\ "topic" \in snap.refs /\ "topic2" \notin disk.refs
    /\ op' = "rename" /\ phase' = "started"
    /\ UNCHANGED <<disk, snap, pin, pinAt, expect, clock, applied, reads, target>>

\* `work` on the blocking thread: git checkout / git branch -m.
Work ==
    /\ phase = "started"
    /\ phase' = "worked"
    /\ disk' = IF op = "checkout"
               THEN [disk EXCEPT !.head = target]
               ELSE [head |-> IF disk.head = "topic" THEN "topic2" ELSE disk.head,
                     refs |-> (disk.refs \ {"topic"}) \cup {"topic2"}]
    /\ expect' = IF op = "rename" /\ expect = "topic" THEN "topic2" ELSE expect
    /\ UNCHANGED <<snap, pin, pinAt, clock, applied, reads, op, target>>

\* Store::start's batch: busy false, `done` (the rename moves the pin),
\* then refresh_focusing: the operation's own read starts.
Done ==
    /\ phase = "worked"
    /\ clock < MaxClock
    /\ op' = "idle" /\ phase' = "none" /\ target' = None
    /\ pin' = IF op = "rename" /\ pin = "topic" THEN "topic2" ELSE pin
    /\ pinAt' = IF op = "rename" /\ pin = "topic" THEN clock ELSE pinAt
    /\ clock' = clock + 1
    /\ reads' = reads \cup {[gen |-> clock + 1, head |-> disk.head, refs |-> disk.refs]}
    \* ghost: a press on topic during the rename chose the branch now topic2
    /\ expect' = IF op = "rename" /\ expect = "topic" THEN "topic2" ELSE expect
    /\ UNCHANGED <<disk, snap, applied>>

Next ==
    \/ StartRead
    \/ \E r \in reads : Land(r)
    \/ \E b \in Branches : Press(b)
    \/ \E b \in Branches : CheckoutStart(b)
    \/ RenameStart
    \/ Work
    \/ Done

Spec == Init /\ [][Next]_vars

\* The `lead` memo: the pin's tip while its branch is listed, else HEAD's.
Leader == IF pin # None /\ pin \in snap.refs THEN pin ELSE snap.head
\* A chosen branch that is gone (renamed by hand under a stale sidebar row,
\* and not the rename's own) cannot lead: HEAD's line then (design 3.2).
Expected == IF expect = None \/ expect \notin disk.refs THEN disk.head ELSE expect
Quiet == ~busy /\ reads = {}

LeadsChosen == Quiet => Leader = Expected
====
