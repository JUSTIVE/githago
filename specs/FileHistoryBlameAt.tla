---- MODULE FileHistoryBlameAt ----
\* Blame in the file view opened from a commit X's single-file diff: the
\* blame shown is at the commit the header names ("At X" while no listed
\* row is selected). FileHistorySeek's list and selection, plus the blame
\* read (src/store/inspect.rs follow_file's Lens::Blame arm: waits while
\* `seeking`, or while the list is not ready and `at` is Some; then
\* blame_target -> read_blame; read_blame's landing keeps the result only
\* while blame_target still names it).
\*
\* BlameMode = "code": blame_target = the selected (listed) row's commit,
\* else `at` (not the work tree), else HEAD. "head": the round-1 code
\* (an unselected view blames HEAD): must fail.
EXTENDS FileHistorySeek

CONSTANT BlameMode

VARIABLES
    blamed,   \* the revision whose blame Inspect.blame shows, or None
    reading   \* read_blame in flight: the revision it reads, or None

\* file_view.rs header: "At <at>" (no row selected), else the row; HEAD
\* when nothing is.
Target == IF BlameMode = "head" /\ ~(Ready /\ Listed(log, at))
            THEN "HEAD"
            ELSE IF at = None THEN "HEAD" ELSE at

\* follow_file's Blame arm (an effect: runs on any change it tracks):
\* past the wait, read_blame(blame_target) unless that key is shown/read.
BlameStart ==
    /\ ~(seeking \/ (~Ready /\ at /= None))
    /\ Target /= blamed /\ Target /= reading
    /\ reading' = Target
    /\ UNCHANGED <<blamed>> /\ UNCHANGED vars

\* read_blame's landing: kept while blame_target still names it.
BlameLand ==
    /\ reading /= None
    /\ blamed' = IF Target = reading THEN reading ELSE blamed
    /\ reading' = None
    /\ UNCHANGED vars

InitB == Init /\ blamed = None /\ reading = None
NextB == (NextX /\ UNCHANGED <<blamed, reading>>) \/ ((BlameStart \/ BlameLand) /\ UNCHANGED xpos)

TypeOKB == TypeOK /\ blamed \in {None, "HEAD", "X", "Y", "First"} /\ reading \in {None, "HEAD", "X", "Y", "First"}

\* Settled: no blame read in flight and follow_file's effect has nothing
\* to start (effects run before the next input event).
BlameSettled == reading = None /\ ~ENABLED BlameStart
\* The header names X while the blame shown is HEAD's.
NeverHeadUnderX == BlameSettled => ~(at = "X" /\ blamed = "HEAD")
\* Once nothing is loading, the blame shown is the commit named.
BlameNamesItNow == (Quiet /\ Ready /\ ~seeking /\ BlameSettled) => blamed = HeaderRev
\* The blame is not left waiting with nothing loading.
BlameNotStuck == Quiet => ~seeking
====
