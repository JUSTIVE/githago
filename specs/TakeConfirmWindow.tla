---- MODULE TakeConfirmWindow ----
\* Take a side of a conflicted file, whole: the check at the click and the
\* take are two steps (docs/design/everyday-git-2.md, A11).
\*
\* The code: changes::confirm_take runs operation::edited_since_stop on a
\* blocking thread (Check), awaits it, shows the red confirm only when it
\* said "edited" (Answer), then Store::take_file -> run_then -> start
\* queues operation::take_file on another blocking thread (Apply; it may
\* wait behind a background fetch's stop). Nothing ties what Check read to
\* what Apply overwrites: `git checkout --<side>` replaces whatever is on
\* disk then.
\*
\* Recheck = TRUE (suggested fix): Check hands the blob id it hashed to
\* take_file, and operation::take_file re-hashes the file in the work
\* closure and refuses ("changed since") when it differs, as take_region
\* already does with the diff shown.
\*
\* The promise (NoSilentReplace): a Take never replaces the user's edits
\* without the red confirm, i.e. without the user having agreed to
\* replace the version on disk.
EXTENDS Integers

CONSTANTS MaxV, Recheck

VARIABLES
    disk,     \* the file's content version
    gitV,     \* the version git wrote at the stop
    nextV,
    pc,       \* "idle", "checking", "confirm", "queued", "done"
    seen,     \* the version Check hashed
    agreed,   \* the user answered the red confirm with Take
    bad

vars == <<disk, gitV, nextV, pc, seen, agreed, bad>>

Init == disk = 1 /\ gitV = 1 /\ nextV = 2 /\ pc = "idle" /\ seen = 0 /\ agreed = FALSE /\ bad = FALSE

\* The user's editor (or its autosave / a formatter) writes the file.
Edit ==
    /\ pc # "done" /\ nextV <= MaxV
    /\ disk' = nextV /\ nextV' = nextV + 1
    /\ UNCHANGED <<gitV, pc, seen, agreed, bad>>

\* Click: confirm_take, blocking(edited_since_stop).
Click == pc = "idle" /\ pc' = "checking" /\ UNCHANGED <<disk, gitV, nextV, seen, agreed, bad>>

\* edited_since_stop returns: edited exactly when disk # gitV.
Check ==
    /\ pc = "checking" /\ seen' = disk
    /\ pc' = IF disk # gitV THEN "confirm" ELSE "queued"
    /\ UNCHANGED <<disk, gitV, nextV, agreed, bad>>

\* The red confirm answered with Take (Cancel ends the attempt).
Answer ==
    /\ pc = "confirm"
    /\ \/ pc' = "queued" /\ agreed' = TRUE
       \/ pc' = "done" /\ UNCHANGED agreed
    /\ UNCHANGED <<disk, gitV, nextV, seen, bad>>

\* Store::take_file -> operation::take_file in the work closure.
Apply ==
    /\ pc = "queued" /\ nextV <= MaxV
    /\ pc' = "done"
    /\ IF Recheck /\ disk # seen
         THEN UNCHANGED <<disk, nextV, bad>>          \* refused: changed since
         ELSE /\ bad' = (bad \/ (disk # gitV /\ ~agreed))
              /\ disk' = nextV /\ nextV' = nextV + 1
    /\ UNCHANGED <<gitV, seen, agreed>>

Next == Edit \/ Click \/ Check \/ Answer \/ Apply

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ disk \in 1..MaxV /\ gitV \in 1..MaxV /\ nextV \in 2..(MaxV + 1)
    /\ pc \in {"idle", "checking", "confirm", "queued", "done"}
    /\ seen \in 0..MaxV /\ agreed \in BOOLEAN /\ bad \in BOOLEAN

NoSilentReplace == ~bad
====
