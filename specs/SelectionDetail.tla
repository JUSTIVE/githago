---- MODULE SelectionDetail ----
\* The commit details' load across selections and refreshes
\* (src/store.rs Store::follow_selection, `selected`, `selected_commit`,
\* `detail`, Store::refresh's apply; src/shell/details.rs).
\*
\* `selected_commit` is a memo (PartialEq): the history's Commit with the
\* selected id, `None` for the work in progress or a commit the history no
\* longer has. follow_selection's effect reruns when the memo's value
\* changes: on a new selection, and on a refresh that changes the selected
\* commit's row value (a tag or branch put on it: `refs` differ). Each run
\* first runs the previous run's cleanups, which cancel the load task it
\* spawned (nsh-core `spawn` registers `handle.cancel()` on the current
\* owner); then, for Some(commit), it sets `detail` to Loading and spawns a
\* task that loads CommitDetail on the blocking pool and sets `detail`.
\* nsh-core 0.6.1 runs an effect in the turn of the write (Store::select
\* and the refresh's apply are batches; the effect runs as the batch ends),
\* so the rerun is part of Select / Apply here. A task's blocking work can
\* end at any time; its resume (the `detail.set`) is a separate step.
\*
\* The promise (DetailsMatch): while a commit is selected, the details
\* pane shows that commit's details or a loading state, never another
\* commit's; and once no load is in flight it shows the selected one's.
\*
\* Cancel = FALSE (SelectionDetailNoCancel.cfg: must fail) is the effect
\* without the task's cancellation (a task spawned under the store's owner
\* instead of the effect's).
EXTENDS Integers, FiniteSets

CONSTANTS Commits, MaxSteps, Cancel

None == "none"
Loading == "loading"

VARIABLES
    shown,    \* the history's commits (Store.snapshot): a subset of Commits
    version,  \* per commit: its row value's version (refs on it)
    sel,      \* Store.selected
    detail,   \* Store.detail: Loading, None (never set), or the commit loaded
    tasks,    \* load tasks in flight: the commit each loads
    steps     \* the bound

vars == <<shown, version, sel, detail, tasks, steps>>

Init ==
    /\ shown = Commits /\ version = [c \in Commits |-> 0]
    /\ sel = None /\ detail = None /\ tasks = {} /\ steps = 0

Tick == steps < MaxSteps /\ steps' = steps + 1

\* follow_selection's effect run for the memo's new value `c`.
Rerun(c) ==
    /\ tasks' = IF Cancel THEN (IF c = None THEN {} ELSE {c}) ELSE (IF c = None THEN tasks ELSE tasks \cup {c})
    /\ detail' = IF c = None THEN detail ELSE Loading

\* Store::select / select_row / select_and_reveal / step_selection: a row's
\* commit, or the work in progress.
Select(c) ==
    /\ Tick
    /\ c \in shown \cup {None} /\ c /= sel
    /\ sel' = c
    /\ Rerun(c)
    /\ UNCHANGED <<shown, version>>

\* Store::refresh's apply: a read of the repository in which commit `gone`
\* (maybe None) has left the history and commit `tagged` (maybe None) got a
\* new ref. A gone selection is let go (same batch); the memo changes if
\* the selected commit left or got a ref.
Apply(gone, tagged) ==
    /\ Tick
    /\ gone \in shown \cup {None} /\ tagged \in shown \cup {None} /\ (tagged = None \/ tagged /= gone)
    /\ shown' = IF gone = None THEN shown ELSE shown \ {gone}
    /\ version' = IF tagged = None THEN version ELSE [version EXCEPT ![tagged] = @ + 1]
    /\ IF sel /= None /\ sel = gone
         THEN sel' = None /\ Rerun(None)
         ELSE IF sel /= None /\ sel = tagged
                THEN UNCHANGED sel /\ Rerun(sel)
                ELSE UNCHANGED <<sel, detail, tasks>>

\* A load task's resume: `this.detail.set(Load::of(result))`.
Land(c) ==
    /\ c \in tasks
    /\ tasks' = tasks \ {c}
    /\ detail' = c
    /\ UNCHANGED <<shown, version, sel, steps>>

Next ==
    \/ \E c \in Commits \cup {None} : Select(c)
    \/ \E g, t \in Commits \cup {None} : Apply(g, t)
    \/ \E c \in Commits : Land(c)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ shown \subseteq Commits
    /\ sel \in Commits \cup {None}
    /\ detail \in Commits \cup {None, Loading}
    /\ tasks \subseteq Commits

\* The details pane (sel /= None) shows the selected commit or a loading state.
DetailsMatch == sel /= None => detail \in {sel, Loading}

\* Once nothing is loading, it shows the selected commit's details.
Settled == (sel /= None /\ tasks = {}) => detail = sel
====
