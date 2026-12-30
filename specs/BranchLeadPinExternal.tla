---- MODULE BranchLeadPinExternal ----
\* BranchLeadPin.tla redone for the code as implemented after round 2:
\* settle_pin keeps `moved` (HEAD's name differs from the old snapshot's)
\* unless the name is `head_renamed` (set in the rename's done when the
\* snapshot's HEAD was the renamed branch); both `moved` and `gone` only for
\* reads with generation > pin_at; `gone` only when not busy; a press on
\* HEAD's own row pins None; the app's checkouts clear the pin as they start.
\* RaceFix = TRUE (a suggested fix): `moved` compares HEAD's name not with
\* the previous snapshot's but with `pinHead`, the name the first read
\* started after the pin and landing outside an operation saw (that read
\* only records it); later such reads let the pin go if HEAD's name
\* differs. Every operation's done stamps `pin_at` and forgets `pinHead`,
\* so a read from before the operation neither sets nor trips it (no
\* head_renamed needed).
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
\* Round 3 (BranchLeadPinExternal): BranchLeadPinCode plus a branch `side`,
\* checkouts in a terminal (ExternalCheckout: HEAD changes branch, the
\* watcher's read starts after it; design 3.2 "HEAD changes branch ... HEAD
\* leads again", so the ghost `expect` becomes None) and failed operations
\* (Fail: Store::start's Err arm, busy false + stamp_pin, no done).
\* RaceFix = TRUE, BaseFix = FALSE is round 3's code: stamp_pin (press and
\* every operation end) forgets pin_head; the first read after records it.
\* BaseFix = TRUE is the code since 0.1.55 round 4: the HEAD-name baseline
\* (`Weaving.head_seen`) is kept apart from the pin, recorded by every read
\* landing outside busy after the last operation's end (`opAt`,
\* `Weaving.op_at`); only an operation's end forgets it
\* (`Store::operation_ended`); a press keeps it unless a read that may
\* still apply is in flight (`Store::select_branch`: `started > applied`;
\* round 4 narrowed the reviewer's "any read in flight", which a stale read
\* about to be dropped tripped: the baseline was lost and an outside
\* checkout after the press only recorded); a press pins HEAD's own row too.
\* ExtSettles = TRUE leaves out the accepted residual race: an in-app
\* operation starts while the watcher's read of an outside checkout is
\* still in flight, so that read lands during the operation (not judged:
\* busy) or after its end (not judged: started before `opAt`), and the
\* operation's own read only records the new name: the pin stays.
EXTENDS Integers, FiniteSets

CONSTANTS RaceFix, PressPinsHead, MaxClock,
    Ops,            \* the operations the user may run: SUBSET {"checkout", "rename"}
    PressWhileBusy, \* whether a sidebar press may come while an operation runs
    InitHead,       \* the branch HEAD starts on
    External,       \* checkouts outside the app (a terminal)
    ExtQuiet,       \* an outside checkout only when no read is in flight
    BaseFix,        \* suggested: a HEAD-name baseline kept apart from the pin (opAt/baseHead)
    Failures,       \* operations may fail (done not called; busy clears, pin_at stamped)
    ExtSettles      \* no operation ends while an outside checkout's read is in flight

Branches == {"main", "topic", "topic2", "side"}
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
    target,   \* the checkout's branch
    headRenamed, \* Weaving.head_renamed
    pinHead,  \* (RaceFix) HEAD's name a first read after the pin saw
    opAt,     \* (BaseFix) clock at the last operation's end
    extGen    \* the generation of the last outside checkout's watcher read (0: none)

vars == <<disk, snap, pin, pinAt, expect, clock, applied, reads, op, phase, target, headRenamed, pinHead, opAt, extGen>>

State == [head : Branches, refs : SUBSET Branches]

Init ==
    /\ disk = [head |-> InitHead, refs |-> {"main", "topic", "side"}]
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
    /\ headRenamed = None
    /\ pinHead = IF BaseFix THEN InitHead ELSE None
    /\ opAt = 0
    /\ extGen = 0

TypeOK ==
    /\ disk \in State /\ snap \in State
    /\ pin \in Branches \cup {None}
    /\ expect \in Branches \cup {None}
    /\ clock \in 0..MaxClock /\ applied \in 0..MaxClock
    /\ reads \subseteq [gen : 1..MaxClock, head : Branches, refs : SUBSET Branches]
    /\ op \in {"idle", "checkout", "rename"}
    /\ phase \in {"none", "started", "worked"}
    /\ headRenamed \in Branches \cup {None} /\ pinHead \in Branches \cup {None}

busy == op # "idle"

\* (ExtSettles) the last outside checkout's watcher read has landed.
ExtSettled == ExtSettles => ~\E r \in reads : r.gen = extGen

\* Store::refresh_as / load_more / the watcher's tick (only when not busy) /
\* the fetch's read: a load starts and reads the disk.
StartRead ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ reads' = reads \cup {[gen |-> clock + 1, head |-> disk.head, refs |-> disk.refs]}
    /\ UNCHANGED <<extGen, disk, snap, pin, pinAt, expect, applied, op, phase, target, headRenamed, pinHead, opAt>>

\* refresh_focusing_held's spawn, after `blocking`: Loads::finish, then in
\* one batch snapshot.set and settle_pin(old_head).
Land(r) ==
    /\ reads' = reads \ {r}
    /\ IF r.gen > applied
       THEN /\ applied' = r.gen
            /\ snap' = [head |-> r.head, refs |-> r.refs]
            \* settle_pin(generation, old_head)
            /\ IF ~RaceFix
               THEN /\ LET renamed == r.head = headRenamed
                           moved == r.head # snap.head /\ ~renamed
                           gone == pin # None /\ pin \notin r.refs /\ ~busy
                       IN pin' = IF pin # None /\ r.gen > pinAt /\ (moved \/ gone) THEN None ELSE pin
                    /\ UNCHANGED pinHead
               ELSE IF BaseFix
               THEN LET judge == ~busy /\ r.gen > opAt
                        moved == pinHead # None /\ r.head # pinHead
                        gone == pin # None /\ pin \notin r.refs
                    IN /\ pin' = IF judge /\ pin # None /\ r.gen > pinAt /\ (moved \/ gone) THEN None ELSE pin
                       /\ pinHead' = IF judge THEN r.head ELSE pinHead
               ELSE LET after == pin # None /\ r.gen > pinAt /\ ~busy
                        moved == pinHead # None /\ r.head # pinHead
                        gone == pin # None /\ pin \notin r.refs
                    IN /\ pin' = IF after /\ (moved \/ gone) THEN None ELSE pin
                       /\ pinHead' = IF after /\ pinHead = None THEN r.head ELSE pinHead
       ELSE UNCHANGED <<applied, snap, pin, pinHead>>
    /\ UNCHANGED <<extGen, disk, pinAt, expect, clock, op, phase, target, headRenamed, opAt>>

\* local_rows' on_press -> Store::select_branch: PressPinsHead = TRUE is
\* the code since round 4 (HEAD's own row pins its branch too).
Press(b) ==
    /\ PressWhileBusy \/ ~busy
    /\ b \in snap.refs
    \* sidebar.rs local_rows on_press: `Some(Pin::Local(r.name))`
    /\ pin' = IF ~PressPinsHead /\ b = snap.head THEN None ELSE b
    /\ pinAt' = clock
    \* select_branch: the baseline is forgotten only if a read that may still
    \* apply (`started > applied`) is in flight
    /\ pinHead' = IF BaseFix THEN (IF \E r \in reads : r.gen > applied THEN None ELSE pinHead) ELSE None
    /\ expect' = b
    /\ UNCHANGED <<extGen, disk, snap, clock, applied, reads, op, phase, target, headRenamed, opAt>>

\* A double click: the checkout (Store::run_then: busy set). The fix
\* clears the pin here, the user's own "this is my line now".
CheckoutStart(b) ==
    /\ "checkout" \in Ops
    /\ ~busy
    /\ ExtSettled
    /\ b \in snap.refs /\ b # snap.head
    /\ op' = "checkout" /\ phase' = "started" /\ target' = b
    /\ expect' = None
    /\ pin' = None   \* clear_pin_for_checkout
    /\ UNCHANGED <<extGen, disk, snap, pinAt, clock, applied, reads, headRenamed, pinHead, opAt>>

\* The rename from the branch's menu (branch_op -> run).
RenameStart ==
    /\ "rename" \in Ops
    /\ ~busy
    /\ ExtSettled
    /\ "topic" \in snap.refs /\ "topic2" \notin disk.refs
    /\ op' = "rename" /\ phase' = "started"
    /\ UNCHANGED <<extGen, disk, snap, pin, pinAt, expect, clock, applied, reads, target, headRenamed, pinHead, opAt>>

\* `work` on the blocking thread: git checkout / git branch -m.
Work ==
    /\ phase = "started"
    /\ phase' = "worked"
    /\ disk' = IF op = "checkout"
               THEN [disk EXCEPT !.head = target]
               ELSE [head |-> IF disk.head = "topic" THEN "topic2" ELSE disk.head,
                     refs |-> (disk.refs \ {"topic"}) \cup {"topic2"}]
    /\ expect' = IF op = "rename" /\ expect = "topic" THEN "topic2" ELSE expect
    /\ UNCHANGED <<extGen, snap, pin, pinAt, clock, applied, reads, op, target, headRenamed, pinHead, opAt>>

\* Store::start's batch: busy false, `done` (the rename moves the pin),
\* then refresh_focusing: the operation's own read starts.
Done ==
    /\ phase = "worked"
    /\ clock < MaxClock
    /\ op' = "idle" /\ phase' = "none" /\ target' = None
    /\ pin' = IF op = "rename" /\ pin = "topic" THEN "topic2" ELSE pin
    /\ pinAt' = IF RaceFix \/ (op = "rename" /\ pin = "topic") THEN clock ELSE pinAt
    \* done: snapshot's HEAD is the renamed branch -> head_renamed = to
    /\ headRenamed' = IF op = "rename" /\ snap.head = "topic" THEN "topic2" ELSE headRenamed
    /\ opAt' = clock
    /\ pinHead' = None   \* (RaceFix) the next read after this op sets it again
    /\ clock' = clock + 1
    /\ reads' = reads \cup {[gen |-> clock + 1, head |-> disk.head, refs |-> disk.refs]}
    \* ghost: a press on topic during the rename chose the branch now topic2
    /\ expect' = IF op = "rename" /\ expect = "topic" THEN "topic2" ELSE expect
    /\ UNCHANGED <<extGen, disk, snap, applied>>

\* A checkout in a terminal: HEAD changes branch; design 3.2 says HEAD
\* leads again ("this is my line now").
ExternalCheckout(b) ==
    /\ External
    /\ ~busy
    /\ (ExtQuiet => reads = {})
    /\ b \in disk.refs /\ b # disk.head
    /\ clock < MaxClock
    /\ disk' = [disk EXCEPT !.head = b]
    /\ expect' = None
    \* the watcher sees .git/HEAD change: its read starts after the checkout
    /\ clock' = clock + 1
    /\ reads' = reads \cup {[gen |-> clock + 1, head |-> b, refs |-> disk.refs]}
    /\ extGen' = clock + 1
    /\ UNCHANGED <<snap, pin, pinAt, applied, op, phase, target, headRenamed, pinHead, opAt>>

\* Store::start's batch on Err: busy false, stamp_pin, no done; its read starts.
Fail ==
    /\ Failures
    /\ phase = "started"
    /\ clock < MaxClock
    /\ op' = "idle" /\ phase' = "none" /\ target' = None
    /\ pinAt' = IF RaceFix THEN clock ELSE pinAt
    /\ pinHead' = None
    /\ opAt' = clock
    /\ clock' = clock + 1
    /\ reads' = reads \cup {[gen |-> clock + 1, head |-> disk.head, refs |-> disk.refs]}
    /\ UNCHANGED <<extGen, disk, snap, pin, expect, applied, headRenamed>>

Next ==
    \/ \E b \in Branches : ExternalCheckout(b)
    \/ Fail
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
