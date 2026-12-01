---- MODULE TakeConfirm ----
\* Take a side of a conflicted file, whole (docs/design/everyday-git-2.md,
\* A11, "Take a side, whole file": no confirm while the file is as git
\* wrote it; once the user has edited it, a red confirm).
\*
\* The code: changes::confirm_take asks operation::edited_since_stop on a
\* blocking thread at the click: the file is as git wrote it when its
\* cleaned blob is one git makes again from the index stages alone (the
\* merge of stages 1, 2, 3 with the labels and marker size the file's own
\* markers carry, or one side's stage). Nothing is remembered between
\* reads, so when githago first saw the stop does not matter
\* (Compare = "stages": confirmed exactly when disk # gitV; a comparison
\* that cannot be made counts as edited, a confirm too many). Then
\* Store::take_file runs `checkout --<side>` and `add` through the busy
\* gate.
\*
\* The mutation (the code before, Compare = "map"): Store::note_conflicts,
\* run in the batch that applied a read, hashed each file the read listed
\* as conflicted and the map Progress.as_stopped did not hold yet, reading
\* the file from disk *as the read applied*; confirm_take confirmed when
\* the map's hash differed from the file's. What the map called "as
\* stopped" was "as first seen by an applied read". A read only runs for
\* the tab shown (lazy tabs, specs/Watcher.tla): an operation that stopped
\* while githago was closed, or in a tab not shown, is first seen after
\* the user may have edited the file.
\*
\* The file's contents are a version number: git writes a fresh version
\* when it stops (gitV), each user edit makes a fresh version.
\*
\* The promise:
\* - NoSilentReplace: a Take never replaces the user's edits to the file
\*   without the red confirm.
\*
\* Configs:
\* - TakeConfirmStages.cfg: the code (compare with the conflict git writes
\*   from the index stages, no map), the stop made while the tab was not
\*   shown: passes.
\* - TakeConfirm.cfg: mutation (the map, the code before), the stop made
\*   while the tab was not shown (or githago closed): must exit 12
\*   (NoSilentReplace).
\* - TakeConfirmShown.cfg: the same mutation in the only case it assumed
\*   (githago shows the repository from the start, the user edits only a
\*   file the window lists as conflicted): passes.
EXTENDS Integers

CONSTANTS
    MaxV,           \* bound on content versions
    StartShown,     \* the tab is shown (read) from the start
    EditAfterShown, \* the user edits only after the window lists the conflict
    Compare         \* "stages" (the code) or "map" (the code before)

NoHash == 0

VARIABLES
    unmerged,   \* the index has stages for the file
    disk,       \* the file's content version
    gitV,       \* the version git wrote at the last stop
    shown,      \* the tab is shown: reads run
    read,       \* "idle", or "saw" / "clean" (a read in flight and what it listed)
    listed,     \* the window lists the file as conflicted (applied read)
    asStopped,  \* Progress.as_stopped's hash for the file, NoHash when none
    nextV,
    bad         \* ghost: a Take replaced edits with no confirm

vars == <<unmerged, disk, gitV, shown, read, listed, asStopped, nextV, bad>>

Init ==
    /\ unmerged = FALSE /\ disk = 1 /\ gitV = 1 /\ nextV = 2
    /\ shown = StartShown /\ read = "idle" /\ listed = FALSE
    /\ asStopped = NoHash /\ bad = FALSE

\* A merge, rebase or cherry-pick stops on the file (githago's or a
\* terminal's), or Skip moves a rebase on to a commit that conflicts on it
\* again: git writes a fresh conflict.
Stop ==
    /\ nextV <= MaxV
    /\ unmerged' = TRUE /\ disk' = nextV /\ gitV' = nextV /\ nextV' = nextV + 1
    /\ UNCHANGED <<shown, read, listed, asStopped, bad>>

\* The user edits the conflicted file in their editor.
Edit ==
    /\ unmerged /\ nextV <= MaxV
    /\ EditAfterShown => listed
    /\ disk' = nextV /\ nextV' = nextV + 1
    /\ UNCHANGED <<unmerged, gitV, shown, read, listed, asStopped, bad>>

\* The tab is shown (or githago is opened on the repository).
Show ==
    /\ ~shown /\ shown' = TRUE
    /\ UNCHANGED <<unmerged, disk, gitV, read, listed, asStopped, nextV, bad>>

\* Store::refresh (the watcher, the tab shown, an operation's read):
\* Snapshot::load_signed lists the file as conflicted or not.
ReadStart ==
    /\ shown /\ read = "idle"
    /\ read' = IF unmerged THEN "saw" ELSE "clean"
    /\ UNCHANGED <<unmerged, disk, gitV, shown, listed, asStopped, nextV, bad>>

\* The read applies (the code before, Store::note_conflicts, hashed the
\* file as it was on disk then when the map had none, or let it go; with
\* Compare = "stages" asStopped is never read).
ReadApply ==
    /\ read # "idle"
    /\ listed' = (read = "saw")
    /\ asStopped' = IF read = "saw"
                      THEN IF asStopped = NoHash THEN disk ELSE asStopped
                      ELSE NoHash
    /\ read' = "idle"
    /\ UNCHANGED <<unmerged, disk, gitV, shown, nextV, bad>>

\* changes::confirm_take, then Store::take_file -> operation::take_file:
\* the file becomes the side's version and is staged.
Confirmed ==
    IF Compare = "map"
    THEN asStopped # NoHash /\ asStopped # disk     \* the code before
    ELSE disk # gitV                                 \* operation::edited_since_stop

Take ==
    /\ listed /\ unmerged /\ nextV <= MaxV
    /\ bad' = (bad \/ (disk # gitV /\ ~Confirmed))
    /\ unmerged' = FALSE /\ disk' = nextV /\ nextV' = nextV + 1
    /\ UNCHANGED <<gitV, shown, read, listed, asStopped>>

Next == Stop \/ Edit \/ Show \/ ReadStart \/ ReadApply \/ Take

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ unmerged \in BOOLEAN /\ shown \in BOOLEAN /\ listed \in BOOLEAN /\ bad \in BOOLEAN
    /\ disk \in 1..MaxV /\ gitV \in 1..MaxV /\ nextV \in 2..(MaxV + 1)
    /\ asStopped \in 0..MaxV
    /\ read \in {"idle", "saw", "clean"}

NoSilentReplace == ~bad
====
