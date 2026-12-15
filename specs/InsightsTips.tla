---- MODULE InsightsTips ----
\* The tips of Branches and tags on the Insights page (round 2 of the
\* Insights change; src/store/insights.rs `follow_insights`' second effect
\* and `update_refs`; src/stats.rs `refs_of`, `missing_tips`, `read_tips`).
\* InsightsRefs (Mode "Snapshot") covers which refs show; this model covers
\* the one thing the code reads for them: each tip's date and author, read
\* once per sha and kept for the session in `Insights.tips`.
\*
\* One local branch is enough. Its target moves on disk (a commit, an
\* amend, a reset, `git branch x <sha>` back to a commit it was at). The
\* watcher's refresh copies the disk into the snapshot, and the effect runs
\* `update_refs` at once.
\*
\* The promise:
\* - RowsNow: once the snapshot has caught up with the disk and no tip read
\*   is under way, the branch has its row (its tip is known): it is not one
\*   of `Refs::unread`, and a tag in its place would not read
\*   "Reading tags…" for good.
\*
\* ByRef = TRUE is the code: `read_tips` runs `git for-each-ref` over
\* refs/heads and refs/tags, which reads the refs as they are when git runs,
\* and every sha asked for that it did not return is filed as `None` (known,
\* no tip) for the session. ByRef = FALSE is a suggested fix: read the
\* missing shas themselves (`git log --no-walk --stdin` or `cat-file
\* --batch` with the same fields), so a sha the snapshot names is found.
EXTENDS Naturals, FiniteSets

CONSTANTS Shas, MaxMoves, ByRef

VARIABLES
    disk,    \* the branch's target on disk
    snap,    \* the snapshot's copy
    opened,  \* the page is open (it stays open)
    tips,    \* Insights.tips: sha -> "unknown" | "none" | "some"
    busy,    \* Insights.tips_busy
    read,    \* the read in flight: [miss, val, got]; got FALSE until git ran
    moves    \* bound on disk moves

vars == <<disk, snap, opened, tips, busy, read, moves>>

NoRead == [miss |-> {}, val |-> {}, got |-> FALSE]

Init ==
    /\ disk \in Shas /\ snap = disk /\ opened = FALSE
    /\ tips = [s \in Shas |-> "unknown"] /\ busy = FALSE
    /\ read = NoRead /\ moves = 0

TypeOK ==
    /\ disk \in Shas /\ snap \in Shas /\ opened \in BOOLEAN
    /\ tips \in [Shas -> {"unknown", "none", "some"}]
    /\ busy \in BOOLEAN /\ moves \in 0..MaxMoves
    /\ read.miss \subseteq Shas /\ read.val \subseteq Shas /\ read.got \in BOOLEAN

\* update_refs(): `missing_tips` of the snapshot; a read starts unless one
\* is under way (`tips_busy`). Primes busy and read.
UpdateRefs(s, t) ==
    LET missing == IF t[s] = "unknown" THEN {s} ELSE {}
    IN IF missing # {} /\ ~busy
       THEN busy' = TRUE /\ read' = [miss |-> missing, val |-> {}, got |-> FALSE]
       ELSE UNCHANGED <<busy, read>>

\* open_insights: follow_insights' refs effect runs update_refs.
Open ==
    /\ ~opened /\ opened' = TRUE
    /\ UpdateRefs(snap, tips)
    /\ UNCHANGED <<disk, snap, tips, moves>>

\* A commit, amend, reset or `git branch` moves the target on disk.
Move(x) ==
    /\ moves < MaxMoves /\ x # disk
    /\ disk' = x /\ moves' = moves + 1
    /\ UNCHANGED <<snap, opened, tips, busy, read>>

\* The watcher's refresh lands (Store::refresh's apply); the effect runs
\* update_refs at once while the page is open.
Refresh ==
    /\ snap # disk /\ snap' = disk
    /\ IF opened THEN UpdateRefs(disk, tips) ELSE UNCHANGED <<busy, read>>
    /\ UNCHANGED <<disk, opened, tips, moves>>

\* read_tips' git runs: for-each-ref returns the refs' targets on disk now
\* (ByRef), or the fix reads the shas asked for.
ReadGit ==
    /\ busy /\ ~read.got
    /\ read' = [read EXCEPT !.got = TRUE, !.val = IF ByRef THEN {disk} ELSE read.miss]
    /\ UNCHANGED <<disk, snap, opened, tips, busy, moves>>

\* update_refs' task lands: every sha asked for is filed (`None` when the
\* read did not return it), every sha read is filed with its tip;
\* tips_busy clears and update_refs runs again on the snapshot now.
ReadLand ==
    /\ busy /\ read.got
    /\ LET t == [s \in Shas |-> IF s \in read.val THEN "some"
                                ELSE IF s \in read.miss THEN "none"
                                ELSE tips[s]]
       IN /\ tips' = t
          /\ IF t[snap] = "unknown"
             THEN busy' = TRUE /\ read' = [miss |-> {snap}, val |-> {}, got |-> FALSE]
             ELSE busy' = FALSE /\ read' = NoRead
    /\ UNCHANGED <<disk, snap, opened, moves>>

Next ==
    \/ Open \/ Refresh \/ ReadGit \/ ReadLand
    \/ \E x \in Shas : Move(x)

Spec == Init /\ [][Next]_vars

RowsNow == (opened /\ snap = disk /\ ~busy) => tips[snap] = "some"
====
