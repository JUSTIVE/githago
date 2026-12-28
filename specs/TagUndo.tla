---- MODULE TagUndo ----
\* A tag delete's undo step (src/undo.rs, Kind::Tag) on the same list as
\* HEAD's steps. `Store::undo` / `redo` take the list's last step and
\* `Store::travel` runs it in run_then's busy gate (src/store.rs);
\* `Step::undo` / `redo` -> `go_tag`:
\*   undo: TagOp::Restore: `git rev-parse --verify` (refused if the name
\*         exists), `git cat-file -e`, then `git update-ref <ref> <oid> ""`
\*         (create only, a compare-and-swap);
\*   redo: `git rev-parse` (refused unless it holds <oid>), then
\*         TagOp::Delete `git update-ref -d <ref> <oid>` (compare-and-delete).
\* Refused::Moved -> `History::forget(step)`: for a tag step, only that step.
\* HEAD steps (Step::go) are one atomic action here; UndoGo splits them.
\*
\* Start: githago made a commit (HEAD 0 -> 1, step "H"), then deleted tag
\* v1 (object "a", step "T"). Outside githago, at any time: a commit (HEAD
\* to 2) or `git tag v1` at another object "b" / `git tag -d v1`.
\*
\* Promises:
\*  - NoClobber: Undo / Redo of a tag step never replaces or deletes a tag
\*    of the name it did not save (another "b").
\*  - HeadStepKept: a tag step that cannot apply drops only itself; the
\*    HEAD step under it stays while HEAD is where it left it.
\*
\* Cas = TRUE, ForgetOne = TRUE: the code (TagUndo.cfg).
\* Cas = FALSE (TagUndoNoCas.cfg): `update-ref` without the old value after
\* the rev-parse check: must fail. ForgetOne = FALSE (TagUndoForgetAll.cfg):
\* the forget of HEAD steps (clear the side) for tag steps too: must fail.
EXTENDS Integers, Sequences

CONSTANTS Cas, ForgetOne, MaxOutside, MaxPress

VARIABLES
    head,      \* HEAD: 0, 1, or 2 (outside)
    tag,       \* refs/tags/v1: "a" (saved), "b" (another), "none"
    undo, redo,\* History: sequences of "H" / "T"
    pc,        \* travel: "idle" | "check" (rev-parse ran) | "act" | "done"
    step,      \* the step travel runs
    back,      \* undo (TRUE) or redo
    ok,        \* the outcome: TRUE ok, FALSE Refused::Moved
    clobber,   \* ghost: a tag step replaced or deleted "b"
    lostH,     \* ghost: the H step left the lists while it still applied
    outside, presses

vars == <<head, tag, undo, redo, pc, step, back, ok, clobber, lostH, outside, presses>>

Init ==
    /\ head = 1 /\ tag = "none"
    /\ undo = <<"H", "T">> /\ redo = <<>>
    /\ pc = "idle" /\ step = "T" /\ back = TRUE /\ ok = TRUE
    /\ clobber = FALSE /\ lostH = FALSE /\ outside = 0 /\ presses = 0

Last(s) == s[Len(s)]
Pop(s) == SubSeq(s, 1, Len(s) - 1)

\* Whether H applies: undo needs HEAD at 1, redo at 0.
HApplies == \/ (\E i \in 1..Len(undo) : undo[i] = "H") /\ head = 1
            \/ (\E i \in 1..Len(redo) : redo[i] = "H") /\ head = 0

\* Store::undo / Store::redo: the last step, travel -> run_then.
Press ==
    /\ pc = "idle" /\ presses < MaxPress
    /\ \E b \in BOOLEAN :
         /\ (IF b THEN undo ELSE redo) /= <<>>
         /\ back' = b /\ step' = Last(IF b THEN undo ELSE redo)
    /\ pc' = "check" /\ presses' = presses + 1
    /\ UNCHANGED <<head, tag, undo, redo, ok, clobber, lostH, outside>>

\* Step::go (HEAD, atomic here) or go_tag's rev-parse check.
Check ==
    /\ pc = "check"
    /\ IF step = "H"
         THEN /\ IF back /\ head = 1 THEN head' = 0 /\ ok' = TRUE
                 ELSE IF ~back /\ head = 0 THEN head' = 1 /\ ok' = TRUE
                 ELSE ok' = FALSE /\ UNCHANGED head
              /\ pc' = "done"
         ELSE /\ UNCHANGED head
              /\ IF (back /\ tag = "none") \/ (~back /\ tag = "a")
                   THEN pc' = "act" /\ UNCHANGED ok
                   ELSE pc' = "done" /\ ok' = FALSE
    /\ UNCHANGED <<tag, undo, redo, step, back, clobber, lostH, outside, presses>>

\* go_tag's `git update-ref` (a second process). With Cas it re-checks.
Act ==
    /\ pc = "act"
    /\ LET want == IF back THEN "none" ELSE "a"
           to   == IF back THEN "a" ELSE "none"
       IN IF Cas /\ tag /= want
            THEN ok' = FALSE /\ UNCHANGED <<tag, clobber>>
            ELSE /\ tag' = to /\ ok' = TRUE
                 /\ clobber' = (clobber \/ tag = "b")
    /\ pc' = "done"
    /\ UNCHANGED <<head, undo, redo, step, back, lostH, outside, presses>>

\* travel's done (busy cleared): undone / redone, or forget on Moved.
Finish ==
    /\ pc = "done" /\ pc' = "idle"
    /\ IF ok
         THEN IF back
                THEN undo' = Pop(undo) /\ redo' = Append(redo, step)
                ELSE redo' = Pop(redo) /\ undo' = Append(undo, step)
         ELSE IF step = "T" /\ ForgetOne
                THEN IF back THEN undo' = Pop(undo) /\ UNCHANGED redo
                             ELSE redo' = Pop(redo) /\ UNCHANGED undo
                ELSE IF back THEN undo' = <<>> /\ UNCHANGED redo
                             ELSE redo' = <<>> /\ UNCHANGED undo
    \* H left the lists without its own travel, while it would still apply.
    /\ lostH' = (lostH \/ (HApplies /\ ~(step = "H")
                      /\ ~(\E i \in 1..Len(undo') : undo'[i] = "H")
                      /\ ~(\E i \in 1..Len(redo') : redo'[i] = "H")))
    /\ UNCHANGED <<head, tag, step, back, ok, clobber, outside, presses>>

OutsideHead ==
    /\ outside < MaxOutside /\ head /= 2
    /\ head' = 2 /\ outside' = outside + 1
    /\ UNCHANGED <<tag, undo, redo, pc, step, back, ok, clobber, lostH, presses>>

OutsideTag ==
    /\ outside < MaxOutside
    /\ tag' \in {"b", "none"} \ {tag}
    /\ outside' = outside + 1
    /\ UNCHANGED <<head, undo, redo, pc, step, back, ok, clobber, lostH, presses>>

Next == Press \/ Check \/ Act \/ Finish \/ OutsideHead \/ OutsideTag

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ head \in 0..2 /\ tag \in {"a", "b", "none"}
    /\ pc \in {"idle", "check", "act", "done"}
    /\ step \in {"H", "T"} /\ back \in BOOLEAN /\ ok \in BOOLEAN
    /\ Len(undo) + Len(redo) <= 2

NoClobber == ~clobber
HeadStepKept == ~lostH
====
