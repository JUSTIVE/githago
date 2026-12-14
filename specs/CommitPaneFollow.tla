---- MODULE CommitPaneFollow ----
\* The file view's Commit pane (docs/design/file-history-from-diff.md,
\* "Commit pane"): the right pane shows the commit selected in FILE
\* HISTORY, `Inspect::commit()`, and its details, `Inspect.detail`, read by
\* `Store::follow_commit_pane` (src/store/inspect.rs). Pressing another file
\* in its CHANGED FILES moves the file view to that file at the same commit
\* (`Store::switch_file`), which reads the new file's list (Loading, then
\* seeking the commit in it: `read_file_log`, `file_log_more`).
\*
\* Inspect::commit() is: the selected row's commit (`selected()`: `at`
\* looked up in a Ready list), else `origin` while `at` names it, else
\* None. details::commit_pane shows an empty body for None and rebuilds
\* the body (rising) whenever the commit id changes.
\*
\* Commits A, B; the view is opened on `Opened` (from a commit's diff:
\* origin = Opened, at = Opened; or from the history: origin = None,
\* at = the newest, A). Every commit here touches both files, so each is
\* listed in each file's log once its list lands (the seek is folded into
\* one landing; FileHistorySeek models the paging). The effect and the
\* computed `wanted` run in the same turn as the change that moves them
\* (nsh effects run before the next event), so each user step and each
\* landing re-runs it atomically; a detail read is an async step.
\*
\* Fix = TRUE: the code since review round 4 (switch_file keeps the shown
\* commit as `origin`, the commit pane's stand-in until the new list names
\* it). Fix = FALSE: the code before round 4 (origin left as it was).
\* NoGuard = TRUE (mutation): a detail read lands whatever its number.
EXTENDS Integers, FiniteSets

CONSTANTS Fix, NoGuard, MaxSteps

None == "none"
Commits == {"A", "B"}
Files == {"f", "g"}

VARIABLES
    file,      \* FileOpen.path
    at,        \* Inspect.at
    origin,    \* Inspect.origin
    listReady, \* Inspect.log is Ready (FALSE: Loading after switch_file)
    wanted,    \* follow_commit_pane's computed: commit() as last seen
    detail,    \* Inspect.detail: a commit's details, or "Loading"
    nread,     \* Inspect.detail_read
    reads,     \* reads in flight: a set of <<commit, number>>
    shown,     \* the commit the pane showed when the user last pressed a file
    switched,  \* a file was pressed and the user has not picked a row since
    rereads,   \* detail reads started while the commit did not change
    steps

vars == <<file, at, origin, listReady, wanted, detail, nread, reads, shown, switched, rereads, steps>>

\* Inspect::commit()
Commit(a, o, ready) ==
    IF a \in Commits /\ ready THEN a
    ELSE IF o /= None /\ a = o THEN o
    ELSE None

\* follow_commit_pane's effect, run after a change: when `wanted` moved to
\* a commit, bump the read number, Loading, spawn a read. (The `held`
\* branch, copying the history's detail, is left out: it sets the same
\* commit's details at once.) `wanted` None: nothing.
Follow(a, o, ready) ==
    LET w == Commit(a, o, ready) IN
    IF w = wanted
      THEN UNCHANGED <<wanted, detail, nread, reads, rereads>>
      ELSE /\ wanted' = w
           /\ IF w = None
                THEN UNCHANGED <<detail, nread, reads, rereads>>
                ELSE /\ nread' = nread + 1
                     /\ detail' = "Loading"
                     /\ reads' = reads \cup {<<w, nread + 1>>}
                     /\ rereads' = IF switched /\ w = shown THEN rereads + 1 ELSE rereads

Init ==
    \E opened \in {"diff", "history"}:
       /\ file = "f"
       /\ at = "A"
       /\ origin = IF opened = "diff" THEN "A" ELSE None
       /\ listReady = TRUE
       /\ wanted = "A" /\ detail = "A" /\ nread = 1 /\ reads = {}
       /\ shown = None /\ switched = FALSE /\ rereads = 0 /\ steps = 0

Step == steps < MaxSteps /\ steps' = steps + 1

\* select_file_commit: the user picks a row (the list is Ready).
Pick(c) ==
    /\ Step /\ listReady /\ c /= at
    /\ at' = c /\ switched' = FALSE
    /\ Follow(c, origin, listReady)
    /\ UNCHANGED <<file, origin, listReady, shown>>

\* Store::switch_file: another file of the shown commit's CHANGED FILES.
\* `at` stays, log = Loading; Fix: origin = the commit shown.
SwitchFile(f) ==
    /\ Step /\ f /= file /\ wanted /= None
    /\ file' = f /\ listReady' = FALSE
    /\ origin' = IF Fix THEN wanted ELSE origin
    /\ shown' = wanted /\ switched' = TRUE
    /\ Follow(at, IF Fix THEN wanted ELSE origin, FALSE)
    /\ UNCHANGED <<at>>

\* read_file_log / file_log_more land: the new file's list, `at` listed.
ListLand ==
    /\ ~listReady
    /\ listReady' = TRUE
    /\ Follow(at, origin, TRUE)
    /\ UNCHANGED <<file, at, origin, shown, switched, steps>>

\* follow_commit_pane's spawned read lands: kept while it is the newest.
DetailLand ==
    \E r \in reads:
       /\ reads' = reads \ {r}
       /\ detail' = IF NoGuard \/ r[2] = nread THEN r[1] ELSE detail
       /\ UNCHANGED <<file, at, origin, listReady, wanted, nread, shown, switched, rereads, steps>>

Next ==
    \/ \E c \in Commits: Pick(c)
    \/ \E f \in Files: SwitchFile(f)
    \/ ListLand
    \/ DetailLand

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ file \in Files /\ at \in Commits /\ origin \in Commits \cup {None}
    /\ listReady \in BOOLEAN /\ wanted \in Commits \cup {None}
    /\ detail \in Commits \cup {"Loading"} /\ nread \in Nat
    /\ shown \in Commits \cup {None} /\ switched \in BOOLEAN

Pane == Commit(at, origin, listReady)

\* The promise: pressing another file in the Commit pane keeps the pane on
\* the same commit. Until the user picks a row, it never goes blank.
KeepsCommit == switched => Pane = shown

\* ... and its details are not read again (no Loading, no rise).
NoReread == rereads = 0

\* Once no detail read is in flight, the pane's details are its commit's.
DetailIsPane == (reads = {} /\ Pane /= None) => detail = Pane
====
