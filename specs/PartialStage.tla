---- MODULE PartialStage ----
\* Hunk and line staging (docs/design/everyday-git-2.md, A4;
\* operation::apply_part, Store::apply_part in src/store.rs, git::snapshot)
\* against changes made outside githago meanwhile.
\*
\* The window shows a diff of one region of a file, read at some index and
\* work-tree contents (`shown`). Stage, Unstage or Discard of that region
\* goes through Store::run_then (the busy gate) and Store::start, whose work
\* runs inside git::index_writer (the mutex the watcher's index repair also
\* takes, src/git.rs). Inside it, operation::apply_part reads the file's
\* diff again and runs nothing unless it is byte for byte the one shown;
\* a discard first puts a copy of the file on the stash list
\* (git::snapshot), and nothing is discarded when that fails; then the
\* patch goes to `git apply` (`--cached` for the index, `--reverse` for
\* unstage and discard), which checks the patch's context against what is
\* there and changes all or nothing. A terminal can change the index or the
\* work tree at any time; the watcher's repair holds the mutex for a while.
\*
\* The reread and the apply run back to back on one thread (microseconds)
\* and are one step here when the reread is inside index_writer. Reread
\* before taking it (RecheckOutsideLock), the wait for a repair holding the
\* mutex (about 10 ms) lies between them, and the model lets the terminal
\* in there.
\*
\* The promises:
\* - OnlyChosen: an apply puts into the index exactly the chosen lines of
\*   the diff at the contents it applies to (never lines of an older diff).
\* - NoLostExternal: a terminal's change of the index or the work tree is
\*   never reverted by a partial stage, unstage or discard (`git apply`'s
\*   context check).
\* - DiscardCopied: no discard changes the work tree before its stash copy
\*   exists.
\*
\* Mutations (each must exit 12): Recheck = FALSE, the patch cut from the
\* diff shown (PartialStageNoRecheck.cfg: OnlyChosen); RecheckOutsideLock
\* = TRUE (PartialStageRecheckOutsideLock.cfg: OnlyChosen, the terminal's
\* work-tree change landing in the window; NoLostExternal still holds
\* there, as git apply's context check keeps it in every config);
\* CopyFirst = FALSE, discard then stash (PartialStageCopyAfter.cfg:
\* DiscardCopied).
EXTENDS Integers, FiniteSets

CONSTANTS MaxV, MaxOutside, MaxStarts, Recheck, RecheckOutsideLock, CopyFirst

VARIABLES
    idx, wt,       \* the region in the index and in the work tree
    shown,         \* the diff shown: [i, w] it was read at
    task,          \* the operation: [kind, pc, pre, post] or "none"
    mutex,         \* git::index_writer: "free", "repair", "stage"
    copied,        \* the discard's stash copy exists
    wrong,         \* ghost: an apply staged lines of an older diff
    lost,          \* ghost: an apply overwrote a terminal's change
    uncopied,      \* ghost: a discard changed the work tree before its copy
    outside, starts

vars == <<idx, wt, shown, task, mutex, copied, wrong, lost, uncopied, outside, starts>>

Values == 0..MaxV

NoTask == [kind |-> "none", pc |-> "", pre |-> -1, post |-> -1]

Init ==
    /\ idx = 0 /\ wt = 1 /\ shown = [i |-> 0, w |-> 1]
    /\ task = NoTask /\ mutex = "free" /\ copied = FALSE
    /\ wrong = FALSE /\ lost = FALSE /\ uncopied = FALSE
    /\ outside = 0 /\ starts = 0

\* The diff is read again and shown (follow_diff after any read).
Show ==
    /\ task = NoTask
    /\ shown' = [i |-> idx, w |-> wt]
    /\ UNCHANGED <<idx, wt, task, mutex, copied, wrong, lost, uncopied, outside, starts>>

\* A terminal changes the index or the work tree.
Outside ==
    /\ outside < MaxOutside
    /\ outside' = outside + 1
    /\ \/ \E v \in Values \ {idx} : idx' = v /\ UNCHANGED wt
       \/ \E v \in Values \ {wt} : wt' = v /\ UNCHANGED idx
    /\ UNCHANGED <<shown, task, mutex, copied, wrong, lost, uncopied, starts>>

\* The watcher's repair (`update-index --refresh`): it holds the mutex,
\* and changes no content.
RepairStart ==
    /\ mutex = "free" /\ mutex' = "repair"
    /\ UNCHANGED <<idx, wt, shown, task, copied, wrong, lost, uncopied, outside, starts>>
RepairEnd ==
    /\ mutex = "repair" /\ mutex' = "free"
    /\ UNCHANGED <<idx, wt, shown, task, copied, wrong, lost, uncopied, outside, starts>>

\* Store::apply_part -> run_then: Stage or Discard of the region shown
\* (an Unstage is a Stage of the index against HEAD: the same shape).
Start(kind) ==
    /\ task = NoTask /\ starts < MaxStarts /\ shown.i /= shown.w
    /\ starts' = starts + 1
    /\ copied' = FALSE
    /\ task' = [kind |-> kind, pc |-> IF RecheckOutsideLock /\ Recheck THEN "reread" ELSE "lock", pre |-> -1, post |-> -1]
    /\ UNCHANGED <<idx, wt, shown, mutex, wrong, lost, uncopied, outside>>

\* The reread, outside the mutex (the mutation): the patch is cut from it.
RereadOutside ==
    /\ task /= NoTask /\ task.pc = "reread"
    /\ IF idx = shown.i /\ wt = shown.w
         THEN task' = [task EXCEPT !.pc = "lock", !.pre = IF task.kind = "stage" THEN idx ELSE wt, !.post = IF task.kind = "stage" THEN wt ELSE idx]
         ELSE task' = NoTask
    /\ UNCHANGED <<idx, wt, shown, mutex, copied, wrong, lost, uncopied, outside, starts>>

\* index_writer: wait for the repair to let go.
Lock ==
    /\ task /= NoTask /\ task.pc = "lock" /\ mutex = "free"
    /\ mutex' = "stage"
    /\ task' = [task EXCEPT !.pc = "work"]
    /\ UNCHANGED <<idx, wt, shown, copied, wrong, lost, uncopied, outside, starts>>

\* `git apply`: the context checked against what is there, all or nothing.
\* A stage sets the index's region to `post` if it holds `pre`; a discard
\* sets the work tree's region to `post` (the index's) if it holds `pre`.
ApplyPatch(pre, post) ==
    IF task.kind = "stage"
      THEN IF idx = pre
             THEN /\ idx' = post /\ UNCHANGED wt
                  /\ wrong' = (wrong \/ post /= wt)
                  /\ UNCHANGED lost
             ELSE UNCHANGED <<idx, wt, wrong, lost>>
      ELSE IF wt = pre
             THEN /\ wt' = post /\ UNCHANGED idx
                  /\ UNCHANGED <<wrong, lost>>
             ELSE UNCHANGED <<idx, wt, wrong, lost>>

\* Inside the mutex: the reread (unless Recheck = FALSE), the copy, the
\* apply. CopyFirst = FALSE: the discard runs before the copy.
Work ==
    /\ task /= NoTask /\ task.pc = "work"
    /\ LET fresh == idx = shown.i /\ wt = shown.w
           cut == IF RecheckOutsideLock /\ Recheck
                    THEN [pre |-> task.pre, post |-> task.post]
                    ELSE IF task.kind = "stage" THEN [pre |-> shown.i, post |-> shown.w] ELSE [pre |-> shown.w, post |-> shown.i]
           go == ~Recheck \/ RecheckOutsideLock \/ fresh IN
       IF go
         THEN IF task.kind = "discard" /\ ~CopyFirst
                THEN /\ ApplyPatch(cut.pre, cut.post)
                     /\ uncopied' = (uncopied \/ wt' /= wt)
                     /\ task' = [task EXCEPT !.pc = "copy"]
                     /\ UNCHANGED copied
                ELSE /\ copied' = (task.kind = "discard")
                     /\ ApplyPatch(cut.pre, cut.post)
                     /\ UNCHANGED uncopied
                     /\ task' = [task EXCEPT !.pc = "done"]
         ELSE /\ task' = [task EXCEPT !.pc = "done"]
              /\ UNCHANGED <<idx, wt, wrong, lost, uncopied, copied>>
    /\ UNCHANGED <<shown, mutex, outside, starts>>

\* The copy made after the discard (the mutation's order).
CopyLate ==
    /\ task /= NoTask /\ task.pc = "copy"
    /\ copied' = TRUE
    /\ task' = [task EXCEPT !.pc = "done"]
    /\ UNCHANGED <<idx, wt, shown, mutex, wrong, lost, uncopied, outside, starts>>

\* run_then's batch: the gate opens, the mutex was let go; a read follows.
Finish ==
    /\ task /= NoTask /\ task.pc = "done"
    /\ task' = NoTask
    /\ mutex' = IF mutex = "stage" THEN "free" ELSE mutex
    /\ UNCHANGED <<idx, wt, shown, copied, wrong, lost, uncopied, outside, starts>>

Next ==
    \/ Show \/ Outside \/ RepairStart \/ RepairEnd
    \/ Start("stage") \/ Start("discard")
    \/ RereadOutside \/ Lock \/ Work \/ CopyLate \/ Finish

Spec == Init /\ [][Next]_vars

TypeOK == idx \in Values /\ wt \in Values /\ mutex \in {"free", "repair", "stage"}

OnlyChosen == ~wrong

NoLostExternal == ~lost

DiscardCopied == ~uncopied
====
