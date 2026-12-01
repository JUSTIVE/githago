---- MODULE TakeFile ----
\* Take ours / Take theirs on a conflicted file (docs/design/everyday-git-2.md,
\* A11; changes::resolve_menu, Store::take_file in src/store.rs,
\* operation::take_file / operation::stages in src/operation.rs).
\*
\* The menu is built from the row the window shows (a read that may be
\* behind: the user's own Mark resolved whose read has not landed, a
\* terminal `git checkout --ours f && git add f`), and the user picks a side
\* while it is open. Store::take_file runs through the busy gate;
\* operation::take_file then reads the index stages (`ls-files -u`) on its
\* own thread and: when that side's stage is there, `checkout --<side>` and
\* `add`; when it is not, `git rm` (meant for "that side deleted the
\* file"). A path that is no longer unmerged has neither stage, so it is
\* taken as deleted. `git rm` refuses only when the index differs from
\* HEAD; a resolution equal to HEAD (ours) is removed from the index and
\* the work tree.
\*
\* The promise:
\* - NoSurpriseDelete: a Take never deletes the file unless the side taken
\*   deleted it.
\*
\* Configs: TakeFileRecheck.cfg (the code since the fix: `ls-files -u` is
\* read once, and a path it lists no entry for is refused, "f is no longer
\* in conflict", with nothing run) passes; TakeFile.cfg (mutation, the code
\* before: no stage for the side is read as deleted) must exit 12.
EXTENDS Integers

CONSTANTS MaxOutside, Recheck

VARIABLES
    file,         \* "conflict", "ours", "theirs", "merged" (resolved, staged), "deleted"
    theirsGone,   \* the other side deleted the file (its stage 3 is absent)
    menu,         \* the menu: "closed", "open", or the side picked ("ours", "theirs") waiting to run
    busy,
    bad,          \* ghost: a Take deleted a file the side taken kept
    outside

vars == <<file, theirsGone, menu, busy, bad, outside>>

Init ==
    /\ file = "conflict" /\ theirsGone \in BOOLEAN
    /\ menu = "closed" /\ busy = FALSE /\ bad = FALSE /\ outside = 0

\* resolve_menu: opened on a row listed as conflicted.
Open ==
    /\ menu = "closed" /\ file = "conflict"
    /\ menu' = "open"
    /\ UNCHANGED <<file, theirsGone, busy, bad, outside>>

\* A side picked: Store::take_file -> run_then (the gate).
Pick ==
    /\ menu = "open" /\ ~busy
    /\ \E side \in {"ours", "theirs"} : menu' = side
    /\ busy' = TRUE
    /\ UNCHANGED <<file, theirsGone, bad, outside>>

\* A terminal (or githago's own Mark resolved, its read not landed yet)
\* resolves the file while the menu is open.
Outside ==
    /\ outside < MaxOutside /\ file = "conflict" /\ menu = "open"
    /\ outside' = outside + 1
    /\ \E r \in {"ours", "theirs", "merged"} : file' = r
    /\ UNCHANGED <<theirsGone, menu, busy, bad>>

\* operation::take_file: stages, then checkout+add or rm.
Work ==
    /\ menu \in {"ours", "theirs"}
    /\ LET conflicted == file = "conflict"
           present == conflicted /\ (menu = "ours" \/ ~theirsGone)
           sideDeleted == menu = "theirs" /\ theirsGone
       IN
       IF present
         THEN /\ file' = menu /\ UNCHANGED bad
         ELSE IF Recheck /\ ~conflicted
           THEN UNCHANGED <<file, bad>>                       \* refused: "no longer in conflict"
           \* `git rm`: refused when the index differs from HEAD (ours).
           ELSE IF conflicted \/ file = "ours"
             THEN /\ file' = "deleted"
                  /\ bad' = (bad \/ ~sideDeleted)
             ELSE UNCHANGED <<file, bad>>                     \* refused: staged changes
    /\ menu' = "closed" /\ busy' = FALSE
    /\ UNCHANGED <<theirsGone, outside>>

Next == Open \/ Pick \/ Outside \/ Work

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ file \in {"conflict", "ours", "theirs", "merged", "deleted"}
    /\ menu \in {"closed", "open", "ours", "theirs"}
    /\ theirsGone \in BOOLEAN /\ busy \in BOOLEAN /\ bad \in BOOLEAN

NoSurpriseDelete == ~bad
====
