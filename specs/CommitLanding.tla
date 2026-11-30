---- MODULE CommitLanding ----
\* The landing of a commit the user just made (src/store.rs,
\* src/shell/history.rs).
\*
\* Store::commit reads the newest commit's id (`newest`) when pressed,
\* then Store::run: the git commit in `blocking`, then, back on the engine
\* thread, `done` sets Store.landing = Some(newest) and Store::refresh
\* starts a load. In commit_row, an effect on the row's `info` runs when
\* row 0 is made and whenever its info changes; it calls Store::landed(id),
\* which, if `landing` is Some(before) and before /= id, clears it and
\* plays the row's drop-in. `info` is a memo: a load that leaves row 0 as
\* it was does not rerun the effect. Loads apply by generation
\* (StoreRefresh). Other loads: the toolbar's Refresh and ⌘R, showing the
\* tab again (Workspace::show).
\*
\* The promise: the drop-in plays only for a commit the user's Commit made
\* (LandsOwn).
\*
\* Exact = FALSE is the code as written (CommitLandingAsWritten.cfg: must
\* fail). Exact = TRUE is a suggested fix (CommitLanding.cfg): `landing`
\* holds the id of the commit the op made (rev-parse HEAD after it) and
\* Store::landed plays when row 0's id equals it.
EXTENDS Integers, FiniteSets

CONSTANTS MaxCommits, MaxLoads, Exact

None == -1

VARIABLES
    disk,      \* the newest commit on disk (commits numbered 0, 1, ...)
    shown,     \* the newest commit in Store.snapshot (row 0's id)
    landing,   \* Store.landing: None or the newest before the user's Commit
    phase,     \* the user's Commit: "idle", "working" (git runs), "done"
    before,    \* `newest`, read by Store::commit
    userMade,  \* commits the user's Commit made
    played,    \* commits row 0 played the drop-in for
    loads,     \* live loads: [gen, read]
    nextGen, applied,
    mounted,   \* row 0 is made (the history scrolled to its top)
    dirty      \* row 0's info changed since its effect last ran

vars == <<disk, shown, landing, phase, before, userMade, played, loads, nextGen, applied, mounted, dirty>>

Init ==
    /\ disk = 0 /\ shown = 0 /\ landing = None /\ phase = "idle" /\ before = None
    /\ userMade = {} /\ played = {} /\ loads = {} /\ nextGen = 1 /\ applied = 0
    /\ mounted = TRUE /\ dirty = FALSE

StartLoad ==
    /\ loads' = loads \cup {[gen |-> nextGen, read |-> None]}
    /\ nextGen' = nextGen + 1

\* Store::commit: `newest` read, Store::run takes busy.
Commit ==
    /\ phase = "idle" /\ disk < MaxCommits
    /\ phase' = "working" /\ before' = shown
    /\ UNCHANGED <<disk, shown, landing, userMade, played, loads, nextGen, applied, mounted, dirty>>

\* Op::Commit's git commit in `blocking`.
WorkDone ==
    /\ phase = "working" /\ disk < MaxCommits
    /\ disk' = disk + 1 /\ userMade' = userMade \cup {disk + 1} /\ phase' = "done"
    /\ before' = IF Exact THEN disk + 1 ELSE before
    /\ UNCHANGED <<shown, landing, played, loads, nextGen, applied, mounted, dirty>>

\* Store::run's task resumes: `done` (landing = Some(newest)), then
\* Store::refresh.
Continue ==
    /\ phase = "done" /\ nextGen <= MaxLoads
    /\ phase' = "idle" /\ landing' = before
    /\ StartLoad
    /\ UNCHANGED <<disk, shown, before, userMade, played, applied, mounted, dirty>>

\* A commit made elsewhere (a terminal, a pull from another tool).
External ==
    /\ disk < MaxCommits
    /\ disk' = disk + 1
    /\ UNCHANGED <<shown, landing, phase, before, userMade, played, loads, nextGen, applied, mounted, dirty>>

\* Toolbar Refresh / ⌘R / Workspace::show -> Store::refresh.
Refresh ==
    /\ nextGen <= MaxLoads
    /\ StartLoad
    /\ UNCHANGED <<disk, shown, landing, phase, before, userMade, played, applied, mounted, dirty>>

\* Snapshot::load in `blocking`.
Read(l) ==
    /\ l.read = None
    /\ loads' = (loads \ {l}) \cup {[l EXCEPT !.read = disk]}
    /\ UNCHANGED <<disk, shown, landing, phase, before, userMade, played, nextGen, applied, mounted, dirty>>

\* Loads::finish; applied if no later-started load was. Row 0's info
\* changes if its commit does (or, any time, its refs).
Finish(l) ==
    /\ l.read /= None
    /\ loads' = loads \ {l}
    /\ IF l.gen > applied
         THEN /\ applied' = l.gen /\ shown' = l.read
              /\ dirty' = (dirty \/ l.read /= shown)
         ELSE UNCHANGED <<applied, shown, dirty>>
    /\ UNCHANGED <<disk, landing, phase, before, userMade, played, nextGen, mounted>>

\* commit_row's effect -> Store::landed(id).
Effect ==
    /\ mounted /\ dirty
    /\ dirty' = FALSE
    /\ IF IF Exact THEN landing = shown ELSE landing /= None /\ landing /= shown
         THEN landing' = None /\ played' = played \cup {shown}
         ELSE UNCHANGED <<landing, played>>
    /\ UNCHANGED <<disk, shown, phase, before, userMade, loads, nextGen, applied, mounted>>

\* The history scrolled down past row 0 (the virtual list drops it), and
\* back up (it is made again: its effect runs).
ScrollAway ==
    /\ mounted /\ ~dirty
    /\ mounted' = FALSE
    /\ UNCHANGED <<disk, shown, landing, phase, before, userMade, played, loads, nextGen, applied, dirty>>
ScrollBack ==
    /\ ~mounted
    /\ mounted' = TRUE /\ dirty' = TRUE
    /\ UNCHANGED <<disk, shown, landing, phase, before, userMade, played, loads, nextGen, applied>>

Next ==
    \/ Commit \/ WorkDone \/ Continue \/ External \/ Refresh \/ Effect
    \/ ScrollAway \/ ScrollBack
    \/ \E l \in loads : Read(l) \/ Finish(l)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ disk \in 0..MaxCommits /\ shown \in 0..MaxCommits
    /\ landing \in {None} \cup 0..MaxCommits
    /\ phase \in {"idle", "working", "done"}
    /\ userMade \subseteq 1..MaxCommits /\ played \subseteq 0..MaxCommits
    /\ mounted \in BOOLEAN /\ dirty \in BOOLEAN

\* The drop-in plays only for the user's own commits.
LandsOwn == played \subseteq userMade
====
