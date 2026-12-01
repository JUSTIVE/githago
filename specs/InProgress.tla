---- MODULE InProgress ----
\* An operation in progress (a merge, rebase, cherry-pick, revert, githago's
\* stash pop) against the busy gate and the watcher
\* (docs/design/everyday-git-2.md, A11; src/store.rs, src/operation.rs,
\* src/git.rs).
\*
\* The user starts an operation through Store::run_then (Store::merge,
\* Store::sync(Pull), Store::act(CherryPick | Revert | RebaseOnto),
\* Store::stash_op): its git command either completes or stops on
\* conflicts. It is left stopped (operation::merge, git::pull,
\* actions::stops return Ok): the code before aborted it at once
\* (actions::abort, git::pull's `--abort`), which AutoAbort = TRUE models.
\* Conflicts are resolved by the user's Take / Mark resolved (through the
\* gate) or in a terminal, which may also re-conflict a file (`git
\* checkout -m`) or end the operation quietly (`git merge --quit`: only the
\* marker file goes). The banner's Continue, Abort and Skip go through the
\* gate (Store::continue_op / abort_op / skip_op -> run_then); Continue
\* rechecks for unmerged paths inside its operation
\* (operation::continue_op -> operation::unmerged) before its git command
\* runs. Every operation ends with a read (Store::start -> refresh); the
\* watcher (Store::tick / checked) starts a read when the `.git` signature
\* (git::signature) or the status differ from the baseline its last
\* applied read took, never while busy. A read is applied only if no
\* later-started one was (Loads::finish). The banner is what the applied
\* read says (Snapshot::operation, from the marker files).
\*
\* The promises:
\* - NoAutoAbort: an operation the user started that stopped is never
\*   aborted without an Abort press.
\* - ContinueClean: Continue's git command never runs while the disk has a
\*   conflicted path. The recheck and the command are one step here: they
\*   run on one thread microseconds apart, and git's own commit and
\*   `--continue` refuse unmerged paths under index.lock for what is left.
\* - OneAtATime: Continue, Abort, Skip and any other operation never
\*   overlap.
\* - BannerTrue: with nothing in flight, nothing busy and the watcher's
\*   baseline at the disk's signature, the banner shows exactly when the
\*   disk has an operation in progress (one ended in a terminal included).
\* - NoStaleBanner: an older read never applies over a newer one's banner.
\*
\* Mutations (each must exit 12): AutoAbort = TRUE (InProgressAutoAbort.cfg:
\* NoAutoAbort); Recheck = FALSE (InProgressNoRecheck.cfg: ContinueClean);
\* Gated = FALSE for Continue (InProgressUngated.cfg: OneAtATime); Marker =
\* FALSE, the signature without MERGE_HEAD and the rebase folders
\* (InProgressNoMarker.cfg: BannerTrue).
EXTENDS Integers, FiniteSets

CONSTANTS MaxConf, MaxStarts, MaxOutside, MaxGen, AutoAbort, Recheck, Gated, Marker

VARIABLES
    op,          \* the disk: "none" or "stopped" (an operation in progress)
    conf,        \* conflicted paths on disk
    epoch,       \* bumped by every change of the disk: what a status compares
    tasks,       \* operations in flight: [kind, pc]
    busy,        \* Store.busy
    loads,       \* reads in flight: [gen, pc, op, sig]
    started,     \* Loads.started
    applied,     \* Loads.applied
    shown,       \* the banner shows
    baseline,    \* the watcher's baseline (the signature of the applied read)
    autoAborted, \* ghost: a stopped user operation aborted with no Abort press
    dirty,       \* ghost: Continue's command ran with a conflicted path
    stale,       \* ghost: an older read applied over a newer one
    starts,      \* user operations started (the bound)
    outside      \* terminal actions (the bound)

vars == <<op, conf, epoch, tasks, busy, loads, started, applied, shown, baseline, autoAborted, dirty, stale, starts, outside>>

\* What git::signature hashes: the status (here `epoch`, which every change
\* of the disk moves except a quiet end) and, with Marker, the marker files.
Sig == IF Marker THEN <<epoch, op>> ELSE <<epoch, "?">>

Init ==
    /\ op = "none" /\ conf = 0 /\ epoch = 0
    /\ tasks = {} /\ busy = FALSE
    /\ loads = {} /\ started = 0 /\ applied = 0
    /\ shown = FALSE /\ baseline = Sig
    /\ autoAborted = FALSE /\ dirty = FALSE /\ stale = FALSE
    /\ starts = 0 /\ outside = 0

CanStart == ~busy /\ starts < MaxStarts

Start(kind) ==
    /\ tasks' = tasks \cup {[kind |-> kind, pc |-> "work", id |-> starts]}
    /\ busy' = TRUE /\ starts' = starts + 1

\* A merge, pull, cherry-pick, revert, rebase onto or stash pop.
StartOp ==
    /\ CanStart /\ op = "none"
    /\ Start("op")
    /\ UNCHANGED <<op, conf, epoch, loads, started, applied, shown, baseline, autoAborted, dirty, stale, outside>>

\* Take a side / Mark resolved.
StartResolve ==
    /\ CanStart /\ op = "stopped" /\ conf > 0
    /\ Start("resolve")
    /\ UNCHANGED <<op, conf, epoch, loads, started, applied, shown, baseline, autoAborted, dirty, stale, outside>>

\* The banner's buttons: Continue is enabled at a shown count of 0
\* (the banner says so); Gated = FALSE starts it outside run_then.
StartContinue ==
    /\ shown /\ starts < MaxStarts
    /\ (Gated => ~busy)
    /\ tasks' = tasks \cup {[kind |-> "continue", pc |-> "work", id |-> starts]}
    /\ busy' = TRUE /\ starts' = starts + 1
    /\ UNCHANGED <<op, conf, epoch, loads, started, applied, shown, baseline, autoAborted, dirty, stale, outside>>

StartAbort ==
    /\ CanStart /\ shown
    /\ Start("abort")
    /\ UNCHANGED <<op, conf, epoch, loads, started, applied, shown, baseline, autoAborted, dirty, stale, outside>>

\* The blocking work of each task.
Work(t) ==
    /\ t.pc = "work"
    /\ tasks' = (tasks \ {t}) \cup {[t EXCEPT !.pc = "done"]}
    /\ epoch' = epoch + 1
    /\ CASE t.kind = "op" ->
              \/ UNCHANGED <<op, conf, autoAborted>>
              \/ /\ \E n \in 1..MaxConf :
                      IF AutoAbort
                        THEN op' = "none" /\ conf' = 0 /\ autoAborted' = TRUE
                        ELSE op' = "stopped" /\ conf' = n /\ UNCHANGED autoAborted
         [] t.kind = "resolve" ->
              /\ conf' = IF conf > 0 THEN conf - 1 ELSE 0
              /\ UNCHANGED <<op, autoAborted>>
         [] t.kind = "continue" ->
              IF Recheck /\ conf > 0
                THEN UNCHANGED <<op, conf, autoAborted>>     \* refused: the error bar
                ELSE /\ dirty' = (dirty \/ conf > 0)
                     /\ op' = "none" /\ conf' = 0
                     /\ UNCHANGED autoAborted
         [] t.kind = "abort" ->
              /\ op' = "none" /\ conf' = 0
              /\ UNCHANGED autoAborted
    \* Only a Continue whose command ran can make `dirty`.
    /\ (t.kind /= "continue" \/ (Recheck /\ conf > 0)) => UNCHANGED dirty
    /\ UNCHANGED <<busy, loads, started, applied, shown, baseline, stale, starts, outside>>

\* run_then's batch: busy cleared; then the operation's own read starts.
Finish(t) ==
    /\ t.pc = "done" /\ started < MaxGen
    /\ tasks' = tasks \ {t}
    /\ busy' = (tasks' /= {} /\ ~Gated)
    /\ started' = started + 1
    /\ loads' = loads \cup {[gen |-> started + 1, pc |-> "read", op |-> "none", sig |-> <<0, "?">>]}
    /\ UNCHANGED <<op, conf, epoch, applied, shown, baseline, autoAborted, dirty, stale, starts, outside>>

\* Snapshot::load_signed: the signature, then the marker files.
Read(l) ==
    /\ l.pc = "read"
    /\ loads' = (loads \ {l}) \cup {[l EXCEPT !.pc = "apply", !.op = op, !.sig = Sig]}
    /\ UNCHANGED <<op, conf, epoch, tasks, busy, started, applied, shown, baseline, autoAborted, dirty, stale, starts, outside>>

\* Loads::finish: applied only when newer than the last applied.
Apply(l) ==
    /\ l.pc = "apply"
    /\ loads' = loads \ {l}
    /\ IF l.gen > applied
         THEN /\ applied' = l.gen /\ shown' = (l.op /= "none") /\ baseline' = l.sig
              /\ UNCHANGED stale
         ELSE /\ UNCHANGED <<applied, shown, baseline, stale>>
    /\ UNCHANGED <<op, conf, epoch, tasks, busy, started, autoAborted, dirty, starts, outside>>

\* The watcher: a changed signature starts a read, never while busy or a
\* read is in flight (Store::tick, Store::checked).
Fire ==
    /\ ~busy /\ loads = {} /\ baseline /= Sig /\ started < MaxGen
    /\ started' = started + 1
    /\ loads' = {[gen |-> started + 1, pc |-> "read", op |-> "none", sig |-> <<0, "?">>]}
    /\ UNCHANGED <<op, conf, epoch, tasks, busy, applied, shown, baseline, autoAborted, dirty, stale, starts, outside>>

\* A terminal: resolves a file, re-conflicts one, or ends the operation
\* (`--abort`, `--continue`: the status moves) or quits it quietly (only
\* the marker file goes).
Outside ==
    /\ outside < MaxOutside /\ op = "stopped"
    /\ outside' = outside + 1
    /\ \/ /\ conf > 0 /\ conf' = conf - 1 /\ epoch' = epoch + 1 /\ UNCHANGED op
       \/ /\ conf < MaxConf /\ conf' = conf + 1 /\ epoch' = epoch + 1 /\ UNCHANGED op
       \/ /\ op' = "none" /\ conf' = 0 /\ epoch' = epoch + 1
       \/ /\ conf = 0 /\ op' = "none" /\ UNCHANGED <<conf, epoch>>
    /\ UNCHANGED <<tasks, busy, loads, started, applied, shown, baseline, autoAborted, dirty, stale, starts>>

Next ==
    \/ StartOp \/ StartResolve \/ StartContinue \/ StartAbort \/ Fire \/ Outside
    \/ \E t \in tasks : Work(t) \/ Finish(t)
    \/ \E l \in loads : Read(l) \/ Apply(l)

Spec == Init /\ [][Next]_vars

NoAutoAbort == ~autoAborted

ContinueClean == ~dirty

OneAtATime == Cardinality(tasks) <= 1

Quiet == loads = {} /\ tasks = {} /\ ~busy /\ baseline = Sig

BannerTrue == Quiet => (shown = (op /= "none"))

NoStaleBanner == ~stale
====
