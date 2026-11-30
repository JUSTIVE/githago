---- MODULE DiffReopen ----
\* The diff viewer's exit as fixed after the redesign review
\* (src/shell/diff.rs DiffMotion, src/store.rs open_diff / close_diff /
\* select, src/shell/mod.rs repository()). Supersedes DiffClose, whose
\* actions no longer match the code.
\*
\* Store::open_diff bumps Store.diff_opens on every call (the diff already
\* open included), then sets Store.diff if it differs. DiffMotion::close
\* returns if no diff is open or `closing` is Some; else it records
\* closing = Some(opens) and spawns a task (under the handler's owner:
\* repository() for Escape, the diff_pane for its Back button) that plays
\* the exit (the pane rests at opacity 0) and then, only if closing is
\* still Some(at) and opens is still `at`, clears closing and calls
\* Store::close_diff. diff_pane's effect tracks diff_opens: on its first
\* run (the pane made) or while closing is Some it calls DiffMotion::enter
\* (closing = None, the entrance). Store::select sets Store.diff to None
\* directly (a ref in the sidebar, ↑ ↓). repository()'s cleanup calls
\* DiffMotion::finish: closing taken, and close_diff if opens is still at.
\*
\* Assumed: effects run before the next input event is handled (user
\* actions need ~pend), but a task may resume before they run (ExitDone
\* does not wait for pend).
\*
\* The promise: once no exit plays, the middle pane shows the diff the
\* user last asked for (ShowsAsked), an open diff's pane can be seen
\* (VisibleWhenOpen), and Escape / Back on an open diff is not ignored
\* (CloseLive).
\*
\* Mutation = "none" is the code (DiffReopen.cfg). "noReplay": the effect
\* enters only on its first run (DiffReopenNoReplay.cfg: must fail).
\* "noBumpSame": open_diff returns before bumping for the diff already
\* open (DiffReopenNoBumpSame.cfg: must fail). "noFinish": no cleanup on
\* a tab switch (DiffReopenNoFinish.cfg: must fail).
EXTENDS Integers, FiniteSets

CONSTANTS Mutation, Sources, MaxOpens, MaxTasks

None == "none"

VARIABLES
    diff,     \* Store.diff
    opens,    \* Store.diff_opens
    closing,  \* DiffMotion.closing: -1 (None) or the count it started at
    visible,  \* where the pane's motion rests: TRUE entered, FALSE exited
    pend,     \* diff_pane's effect has yet to run (pane made, or opens bumped)
    fresh,    \* the pending run is the effect's first (the pane just made)
    tasks,    \* close tasks alive: set of [id, at, owner \in {"repo","pane"}]
    asked,    \* what the user last asked for: a source, or None
    tab,
    nextId

vars == <<diff, opens, closing, visible, pend, fresh, tasks, asked, tab, nextId>>

Init ==
    /\ diff = None /\ opens = 0 /\ closing = -1 /\ visible = TRUE
    /\ pend = FALSE /\ fresh = FALSE /\ tasks = {} /\ asked = None
    /\ tab = "this" /\ nextId = 1

\* Tasks left when the pane unmounts: those under its owner go.
RepoTasks == {t \in tasks : t.owner = "repo"}

\* Store::open_diff(s) from a file row, "View all changes", Return on a
\* commit, Stage/Unstage file. mod.rs's `when` makes the pane on None -> Some.
Open(s) ==
    /\ tab = "this" /\ ~pend /\ opens < MaxOpens
    /\ asked' = s
    /\ IF diff = s
         THEN /\ IF Mutation = "noBumpSame"
                   THEN UNCHANGED <<opens, pend, fresh>>
                   ELSE /\ opens' = opens + 1 /\ pend' = TRUE /\ UNCHANGED fresh
              /\ UNCHANGED diff
         ELSE /\ opens' = opens + 1 /\ diff' = s /\ pend' = TRUE
              /\ fresh' = (diff = None \/ fresh)
    /\ UNCHANGED <<closing, visible, tasks, tab, nextId>>

\* diff_pane's effect: if first.replace(false) || closing.is_some() { enter() }.
Effect ==
    /\ pend
    /\ pend' = FALSE /\ fresh' = FALSE
    /\ IF diff /= None /\ (fresh \/ (closing /= -1 /\ Mutation /= "noReplay"))
         THEN closing' = -1 /\ visible' = TRUE
         ELSE UNCHANGED <<closing, visible>>
    /\ UNCHANGED <<diff, opens, tasks, asked, tab, nextId>>

\* Escape (owner repo, via Store::step_back) or the pane's Back button
\* (owner pane) -> DiffMotion::close. Untimed: the exit lands now.
Close(owner) ==
    /\ tab = "this" /\ ~pend /\ diff /= None /\ nextId <= MaxTasks
    /\ asked' = None
    /\ IF closing /= -1
         THEN UNCHANGED <<closing, visible, tasks, nextId>>
         ELSE /\ closing' = opens /\ visible' = FALSE
              /\ tasks' = tasks \cup {[id |-> nextId, at |-> opens, owner |-> owner]}
              /\ nextId' = nextId + 1
    /\ UNCHANGED <<diff, opens, pend, fresh, tab>>

\* The exit's await resolves; the guard; closing = None; Store::close_diff
\* (the pane unmounts, its tasks go); the history's entrance.
ExitDone(t) ==
    /\ tab = "this"
    /\ IF closing = t.at /\ opens = t.at
         THEN /\ closing' = -1 /\ diff' = None
              /\ tasks' = {u \in RepoTasks : u /= t}
              /\ pend' = FALSE /\ fresh' = FALSE
         ELSE /\ tasks' = tasks \ {t}
              /\ UNCHANGED <<closing, diff, pend, fresh>>
    /\ UNCHANGED <<opens, visible, asked, tab, nextId>>

\* An entrance played over the exit: its await may never resolve.
Drop(t) ==
    /\ visible
    /\ tasks' = tasks \ {t}
    /\ UNCHANGED <<diff, opens, closing, visible, pend, fresh, asked, tab, nextId>>

\* Store::select (a ref in the sidebar, a parent in the details, ↑ ↓):
\* diff.set(None) with no exit; the pane unmounts with its tasks.
Select ==
    /\ tab = "this" /\ ~pend /\ diff /= None
    /\ diff' = None /\ asked' = None
    /\ tasks' = RepoTasks /\ pend' = FALSE /\ fresh' = FALSE
    /\ UNCHANGED <<opens, closing, visible, tab, nextId>>

\* Another tab shown: repository()'s cleanup (DiffMotion::finish), then its
\* owner goes, with every close task.
SwitchAway ==
    /\ tab = "this" /\ ~pend
    /\ tab' = "other" /\ tasks' = {} /\ pend' = FALSE /\ fresh' = FALSE
    /\ IF Mutation /= "noFinish" /\ closing /= -1 /\ opens = closing
         THEN diff' = None ELSE UNCHANGED diff
    /\ closing' = -1
    /\ UNCHANGED <<opens, visible, asked, nextId>>

\* Shown again: a new DiffMotion (closing None, pane motion at rest);
\* diff_pane made if Store.diff is Some, its effect's first run pending.
SwitchBack ==
    /\ tab = "other"
    /\ tab' = "this" /\ closing' = -1 /\ visible' = (diff = None)
    /\ pend' = (diff /= None) /\ fresh' = (diff /= None)
    /\ UNCHANGED <<diff, opens, tasks, asked, nextId>>

Next ==
    \/ \E s \in Sources : Open(s)
    \/ Effect
    \/ Close("repo") \/ Close("pane")
    \/ \E t \in tasks : ExitDone(t) \/ Drop(t)
    \/ Select \/ SwitchAway \/ SwitchBack

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ diff \in Sources \cup {None} /\ asked \in Sources \cup {None}
    /\ opens \in 0..MaxOpens /\ closing \in -1..MaxOpens
    /\ visible \in BOOLEAN /\ pend \in BOOLEAN /\ fresh \in BOOLEAN
    /\ tab \in {"this", "other"}
    /\ \A t \in tasks : t.id \in 1..MaxTasks /\ t.owner \in {"repo", "pane"}

Settled == tasks = {} /\ ~pend /\ tab = "this"

ShowsAsked == Settled => diff = asked
VisibleWhenOpen == (Settled /\ diff /= None) => visible
CloseLive == (Settled /\ diff /= None) => closing = -1
====
