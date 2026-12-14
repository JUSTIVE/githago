---- MODULE FileHistoryReturn ----
\* History / Blame in a single-file diff's header, and Back to that diff
\* (docs/design/file-history-from-diff.md). DiffReopen's model of the diff
\* pane's motion (src/shell/diff.rs DiffMotion, diff_pane's effect;
\* src/store.rs open_diff / close_diff), with the file view added
\* (src/store/inspect.rs open_file / close_file / leave_file / end_file;
\* src/shell/mod.rs: the diff pane is mounted while Store.diff is Some and
\* no file view is open; src/shell/file_view.rs file_pane).
\*
\* Store::open_file from a single-file diff records `from` = Store.diff and
\* leaves Store.diff as it is; the diff pane unmounts (mod.rs `when`), and
\* with it the tasks its owner spawned (its Back button's close). The file
\* view's follow_file then calls open_diff for the selected FILE HISTORY row
\* (the list landing on the commit the view was opened on, or another row).
\* Back / Esc (close_file -> end_file(true); FILE HISTORY is a column with
\* no x) sets
\* Inspect.back = Still if Store.diff == from, else Fade, and calls
\* open_diff(from); the diff pane is mounted again and its effect's first
\* run reads the Return: Still calls rest (see Fix), Fade calls fade_in (closing =
\* None, opacity in), Enter (a diff opened the usual way) calls enter.
\* Later runs enter only while `closing` is Some, as before.
\*
\* Fix = TRUE is the code (diff_pane on Return::Still calls
\* DiffMotion::rest): the pane is put at rest (opacity 1, no travel) and
\* `closing` is cleared. Fix = FALSE is round 1, where Still did nothing
\* (FileHistoryReturnAsWritten.cfg: must fail). The diff's scroll offset on
\* Still is not modelled: it is set on the diff view's first layout with its
\* rows (diff.rs restore_scroll, the view's first Scroll event), with no
\* timer and no opacity hold, so the pane is never hidden for it.
\*
\* Assumed, as in DiffReopen: effects run before the next input event; a
\* task may resume first. Untimed: an exit lands at its end when it starts.
EXTENDS Integers, FiniteSets

CONSTANTS Fix, Sources, MaxOpens, MaxTasks

None == "none"

VARIABLES
    diff,     \* Store.diff
    opens,    \* Store.diff_opens
    closing,  \* DiffMotion.closing: -1 (None) or the count it started at
    visible,  \* where the pane's motion rests: TRUE entered, FALSE exited
    pend,     \* diff_pane's effect has yet to run
    fresh,    \* the pending run is the effect's first (the pane just made)
    tasks,    \* close tasks alive: [id, at, owner \in {"repo","pane"}]
    asked,    \* the diff the user last asked for, or None
    fileOpen, \* Inspect.open is Some
    from,     \* FileOpen.from: the diff the file view was opened from, or None
    back,     \* Inspect.back: "Enter", "Still" or "Fade"
    nextId

vars == <<diff, opens, closing, visible, pend, fresh, tasks, asked, fileOpen, from, back, nextId>>

Init ==
    /\ diff = None /\ opens = 0 /\ closing = -1 /\ visible = TRUE
    /\ pend = FALSE /\ fresh = FALSE /\ tasks = {} /\ asked = None
    /\ fileOpen = FALSE /\ from = None /\ back = "Enter" /\ nextId = 1

RepoTasks == {t \in tasks : t.owner = "repo"}

\* Store::open_diff(s) from CHANGED FILES (the file view not open: its
\* FILE HISTORY column and Commit pane are not there). The pane is made on None -> Some.
Open(s) ==
    /\ ~fileOpen /\ ~pend /\ opens < MaxOpens
    /\ asked' = s
    /\ opens' = opens + 1 /\ pend' = TRUE
    /\ IF diff = s THEN UNCHANGED <<diff, fresh>>
                   ELSE diff' = s /\ fresh' = (diff = None \/ fresh)
    /\ UNCHANGED <<closing, visible, tasks, fileOpen, from, back, nextId>>

\* diff_pane's effect. First run: `first` = Some(Inspect.back.replace(Enter)):
\* Still -> nothing; Fade -> fade_in; Enter -> enter. Later runs: enter
\* while closing is Some.
Effect ==
    /\ pend
    /\ pend' = FALSE /\ fresh' = FALSE
    /\ IF fresh
         THEN /\ back' = "Enter"
              /\ IF back = "Still" /\ ~Fix
                   THEN UNCHANGED <<closing, visible>>
                   ELSE closing' = -1 /\ visible' = TRUE
         ELSE /\ UNCHANGED back
              /\ IF closing /= -1 THEN closing' = -1 /\ visible' = TRUE
                                  ELSE UNCHANGED <<closing, visible>>
    /\ UNCHANGED <<diff, opens, tasks, asked, fileOpen, from, nextId>>

\* Esc (owner repo, Store::step_back) or the diff header's Back (owner
\* pane) -> DiffMotion::close, while the diff pane is shown.
Close(owner) ==
    /\ ~fileOpen /\ ~pend /\ diff /= None /\ nextId <= MaxTasks
    /\ asked' = None
    /\ IF closing /= -1
         THEN UNCHANGED <<closing, visible, tasks, nextId>>
         ELSE /\ closing' = opens /\ visible' = FALSE
              /\ tasks' = tasks \cup {[id |-> nextId, at |-> opens, owner |-> owner]}
              /\ nextId' = nextId + 1
    /\ UNCHANGED <<diff, opens, pend, fresh, fileOpen, from, back>>

\* The exit's await resolves: if closing and opens are still `at`,
\* closing = None and Store::close_diff (the pane, if mounted, unmounts).
ExitDone(t) ==
    /\ IF closing = t.at /\ opens = t.at
         THEN /\ closing' = -1 /\ diff' = None
              /\ tasks' = {u \in RepoTasks : u /= t}
              /\ pend' = FALSE /\ fresh' = FALSE
         ELSE /\ tasks' = tasks \ {t}
              /\ UNCHANGED <<closing, diff, pend, fresh>>
    /\ UNCHANGED <<opens, visible, asked, fileOpen, from, back, nextId>>

Drop(t) ==
    /\ visible
    /\ tasks' = tasks \ {t}
    /\ UNCHANGED <<diff, opens, closing, visible, pend, fresh, asked, fileOpen, from, back, nextId>>

\* History or Blame in the diff header, or Shift-Cmd-H (menu_bar
\* file_subject is the diff's file): Store::open_file. The header is
\* there while the pane is mounted, its exit playing or not. The pane
\* unmounts with its own tasks.
PressHistory ==
    /\ ~fileOpen /\ ~pend /\ diff /= None
    /\ fileOpen' = TRUE /\ from' = diff
    /\ tasks' = RepoTasks
    /\ UNCHANGED <<diff, opens, closing, visible, pend, fresh, asked, back, nextId>>

\* follow_file: FILE HISTORY's selection (the list landing on the commit
\* the view was opened on, or the user's row) -> open_diff(s). No pane
\* mounted: no effect runs.
Follow(s) ==
    /\ fileOpen /\ ~pend /\ opens < MaxOpens
    /\ opens' = opens + 1 /\ diff' = s
    /\ UNCHANGED <<closing, visible, pend, fresh, tasks, asked, fileOpen, from, back, nextId>>

\* Back, Esc, FILE HISTORY's x: Store::close_file -> end_file(true).
\* Inspect.back by whether Store.diff is `from`; open_diff(from); the diff
\* pane is made (mod.rs), its first run pending.
BackToDiff ==
    /\ fileOpen /\ ~pend /\ from /= None /\ opens < MaxOpens
    /\ fileOpen' = FALSE /\ from' = None
    /\ back' = IF diff = from THEN "Still" ELSE "Fade"
    /\ opens' = opens + 1 /\ diff' = from /\ asked' = from
    /\ pend' = TRUE /\ fresh' = TRUE
    /\ UNCHANGED <<closing, visible, tasks, nextId>>

\* leave_file (a commit from the palette, a search, Insights, a blame
\* commit pressed): the file view goes, Store.diff = None.
Leave ==
    /\ fileOpen /\ ~pend
    /\ fileOpen' = FALSE /\ from' = None /\ diff' = None /\ asked' = None
    /\ UNCHANGED <<opens, closing, visible, pend, fresh, tasks, back, nextId>>

Next ==
    \/ \E s \in Sources : Open(s) \/ Follow(s)
    \/ Effect
    \/ Close("repo") \/ Close("pane")
    \/ \E t \in tasks : ExitDone(t) \/ Drop(t)
    \/ PressHistory \/ BackToDiff \/ Leave

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ diff \in Sources \cup {None} /\ asked \in Sources \cup {None}
    /\ from \in Sources \cup {None}
    /\ opens \in 0..MaxOpens /\ closing \in -1..MaxOpens
    /\ visible \in BOOLEAN /\ pend \in BOOLEAN /\ fresh \in BOOLEAN
    /\ fileOpen \in BOOLEAN /\ back \in {"Enter", "Still", "Fade"}
    /\ \A t \in tasks : t.id \in 1..MaxTasks /\ t.owner \in {"repo", "pane"}

\* No exit plays, no effect pending, the diff pane is the middle.
Settled == tasks = {} /\ ~pend /\ ~fileOpen

ShowsAsked == Settled => diff = asked
\* Back from the file view: the diff it came from shows, and can be seen.
VisibleWhenOpen == (Settled /\ diff /= None) => visible
\* Back / Esc on a shown diff is not ignored.
CloseLive == (Settled /\ diff /= None) => closing = -1
====
