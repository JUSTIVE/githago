---- MODULE FileViewReread ----
\* FILE HISTORY's re-read when it fails (src/store/inspect.rs
\* `read_file_log(reread)`, `reread_file_log`, `retry_file`, `follow_file`;
\* src/store.rs `refresh_focusing`'s apply). FileViewRefresh.tla leaves out
\* git failing; this model is that part only. A snapshot read is one step
\* here (its ordering is FileViewRefresh's).
\*
\* The promises, once no read is in flight and the snapshot is the disk:
\*  NotStuck: the list is not left Loading (a spinner with no Try again).
\*  Selected: a list with commits has a row selected (the diff follows it).
\*
\* Fix = TRUE is the code: a failed re-read keeps a Ready list only (git's
\* line in the pane's note, with Try again), else shows the failure; with
\* nothing selected it selects the first row. Fix = FALSE is the code
\* before: a re-read that fails returned, whatever the list was (Loading
\* included) and whatever `at` was (None after follow_file let go of the
\* work in progress).
EXTENDS Naturals

CONSTANTS MaxCommits, MaxFails, Fix

VARIABLES diskN, dirty, snapN, snapDirty, log, read, at, fails

vars == <<diskN, dirty, snapN, snapDirty, log, read, at, fails>>

Wip == 99
Loading == 90   \* Load::Loading
Failed == 91    \* Load::Failed
NoRead == [kind |-> "none", stage |-> "none", n |-> 0]

Init ==
    /\ diskN = 1 /\ dirty = TRUE /\ snapN = 1 /\ snapDirty = TRUE
    \* open_file: log Loading, at None, read_file_log(false) asked.
    /\ log = Loading /\ at = 0
    /\ read = [kind |-> "first", stage |-> "asked", n |-> 0]
    /\ fails = 0

TypeOK ==
    /\ diskN \in 1..MaxCommits /\ dirty \in BOOLEAN
    /\ snapN \in 1..MaxCommits /\ snapDirty \in BOOLEAN
    /\ log \in {Loading, Failed} \cup (1..MaxCommits)
    /\ read.kind \in {"none", "first", "reread"} /\ read.stage \in {"none", "asked", "ok", "err"}
    /\ at \in (0..MaxCommits) \cup {Wip} /\ fails \in 0..MaxFails

\* An editor writes the file.
Edit == /\ ~dirty /\ dirty' = TRUE
        /\ UNCHANGED <<diskN, snapN, snapDirty, log, read, at, fails>>

\* A terminal's git commit -am.
Commit == /\ dirty /\ diskN < MaxCommits
          /\ diskN' = diskN + 1 /\ dirty' = FALSE
          /\ UNCHANGED <<snapN, snapDirty, log, read, at, fails>>

\* refresh_focusing's apply: HEAD or the file's change moved, so
\* reread_file_log (restart(log_stop) drops the read in flight); then
\* follow_file: the work in progress gone sets `at` None.
Apply ==
    /\ <<snapN, snapDirty>> # <<diskN, dirty>>
    /\ snapN' = diskN /\ snapDirty' = dirty
    /\ read' = [kind |-> "reread", stage |-> "asked", n |-> 0]
    /\ at' = IF at = Wip /\ ~dirty THEN 0 ELSE at
    /\ UNCHANGED <<diskN, dirty, log, fails>>

\* find::file_history in `blocking`: reads the disk.
ReadOk == /\ read.stage = "asked"
          /\ read' = [read EXCEPT !.stage = "ok", !.n = diskN]
          /\ UNCHANGED <<diskN, dirty, snapN, snapDirty, log, at, fails>>

\* ... or git fails.
ReadErr == /\ read.stage = "asked" /\ fails < MaxFails
           /\ read' = [read EXCEPT !.stage = "err"] /\ fails' = fails + 1
           /\ UNCHANGED <<diskN, dirty, snapN, snapDirty, log, at>>

First(n) == IF snapDirty THEN Wip ELSE n

\* read_file_log's landing.
Land ==
    /\ read.stage \in {"ok", "err"}
    /\ read' = NoRead
    /\ IF read.stage = "ok"
         THEN /\ log' = read.n
              \* keep: the work in progress, or a commit still listed.
              /\ at' = IF at = Wip \/ at \in 1..read.n THEN at ELSE First(read.n)
         ELSE IF read.kind = "reread"
           THEN IF ~Fix
                  \* the code before: `if reread && result.is_err() { return; }`
                  THEN UNCHANGED <<log, at>>
                  ELSE IF log \in 1..MaxCommits
                         THEN /\ UNCHANGED log
                              /\ at' = IF at = 0 THEN First(log) ELSE at
                         ELSE /\ log' = Failed /\ UNCHANGED at
           ELSE /\ log' = Failed /\ UNCHANGED at
    /\ UNCHANGED <<diskN, dirty, snapN, snapDirty, fails>>

\* retry_file: Try again, shown only on a failed list.
Retry == /\ log = Failed /\ read.kind = "none"
         /\ read' = [kind |-> "first", stage |-> "asked", n |-> 0]
         /\ UNCHANGED <<diskN, dirty, snapN, snapDirty, log, at, fails>>

Next == Edit \/ Commit \/ Apply \/ ReadOk \/ ReadErr \/ Land \/ Retry

Spec == Init /\ [][Next]_vars

Quiet == read.kind = "none" /\ snapN = diskN /\ snapDirty = dirty

NotStuck == Quiet => log # Loading
Selected == (Quiet /\ log \in 1..MaxCommits) => at # 0
====
