---- MODULE InsightsRefs ----
\* Branches and tags on the Insights page, "of the repository now,
\* whatever the range" (docs/design/insights-2.md, sections 2.2.1 and
\* 2.2.6; src/store/insights.rs `tip`, `follow_insights`, `read_insights`;
\* src/stats.rs `read`, which reads the refs (`read_refs`,
\* `git for-each-ref`) with the commit pass and keeps them in the Stats
\* cached by Key; src/shell/insights.rs `branches_and_tags`).
\*
\* The repository's refs are three things that can change on disk: HEAD's
\* commit (a commit moves the branch), whether a tag exists (create or
\* delete, at a commit that already has a ref), and a branch's name
\* (rename, the same target). The watcher's refresh copies the disk into
\* the snapshot (`Refresh`), and follow_insights' effect runs at once.
\*
\* The promise:
\* - RefsNow: once the snapshot has caught up with the disk and no read is
\*   under way, the page's Local / Remote / Tags figures, latest tag and
\*   recent branches are the repository's refs.
\*
\* Since re-review round 2 the code is Mode = "Snapshot" (`update_refs`);
\* its tips read is InsightsTips.
\* Mode = "Code" (round 1): the refs live in the Stats, cached by Key (tip, range,
\* reach); the tip is HEAD's commit (Reach "Current") or every ref's
\* target too (Reach "All"). Mode = "KeyRefs": a candidate fix, the Key
\* also holds the snapshot's refs (what the brief's "cached on the
\* snapshot's refs" may mean); still cached, and the refs git reads may be
\* newer than the key says. Mode = "Snapshot": a suggested fix, the figures
\* and rows are built from the snapshot's own refs (Store::snapshot, which
\* every refresh reads), with no read of their own.
\*
\* ReadAtAsk = TRUE leaves the race between git and the disk out: a read
\* reads the refs its key's snapshot had. It separates the staleness of
\* the key (Code fails even so) from that race (KeyRefs fails only
\* without it).
EXTENDS Naturals, FiniteSets

CONSTANTS MaxHead, MaxGen, Reach, Mode, ReadAtAsk

None == <<>>

VARIABLES
    disk,     \* the repository: [head, tag, name]
    snap,     \* the snapshot's copy
    asked,    \* Run.asked (Code, KeyRefs) or the refs last asked (Follow)
    gen,      \* the newest read's generation
    reads,    \* reads in flight: [g, key, val]; val None until git read
    reading,  \* Insights.reading
    shown,    \* the refs the page shows; None before the first lands
    cache     \* Insights.cache: <<key, refs>> pairs

vars == <<disk, snap, asked, gen, reads, reading, shown, cache>>

Refs == [head : 0..MaxHead, tag : {0, 1}, name : {0, 1}]

Key(s) ==
    CASE Mode = "Code" /\ Reach = "Current" -> <<s.head>>
      [] Mode = "Code" /\ Reach = "All"     -> <<s.head, s.tag>>
      [] OTHER                              -> <<s.head, s.tag, s.name>>

Init ==
    /\ disk = [head |-> 0, tag |-> 0, name |-> 0] /\ snap = disk
    /\ asked = None /\ gen = 0 /\ reads = {} /\ reading = FALSE
    /\ shown = None /\ cache = {}

TypeOK ==
    /\ disk \in Refs /\ snap \in Refs /\ gen \in 0..MaxGen
    /\ reading \in BOOLEAN /\ shown \in Refs \cup {None}
    /\ \A r \in reads : r.g \in 1..MaxGen /\ r.val \in Refs \cup {None}

Cached(k) == {p[2] : p \in {q \in cache : q[1] = k}}

\* read_insights(key) as follow_insights' effect calls it. In the Snapshot
\* mode the refs shown are the snapshot's, whatever the read.
Ask(s) ==
    LET k == Key(s) IN
    IF Mode = "Snapshot" THEN /\ shown' = s /\ asked' = k /\ gen' = gen + 1
                             /\ UNCHANGED <<reads, reading>>
    ELSE IF asked = k THEN UNCHANGED <<asked, gen, reads, reading, shown>>
    ELSE IF Cached(k) # {}
    THEN /\ asked' = k /\ gen' = gen + 1 /\ reads' = reads /\ reading' = FALSE
         /\ shown' \in Cached(k)
    ELSE /\ asked' = k /\ gen' = gen + 1
         /\ reads' = reads \cup {[g |-> gen + 1, key |-> k, val |-> IF ReadAtAsk THEN s ELSE None]}
         /\ reading' = TRUE /\ UNCHANGED shown

Open == /\ gen = 0 /\ Ask(snap) /\ UNCHANGED <<disk, snap, cache>>

\* Someone commits, tags or untags, renames a branch (in githago or not).
Commit == disk.head < MaxHead /\ disk' = [disk EXCEPT !.head = @ + 1] /\ UNCHANGED <<snap, asked, gen, reads, reading, shown, cache>>
Tag    == disk' = [disk EXCEPT !.tag = 1 - @] /\ UNCHANGED <<snap, asked, gen, reads, reading, shown, cache>>
Rename == disk' = [disk EXCEPT !.name = 1 - @] /\ UNCHANGED <<snap, asked, gen, reads, reading, shown, cache>>

\* The watcher's refresh lands (Store::refresh's apply): the snapshot is
\* the disk's; the effect asks for the new key at once.
Refresh ==
    /\ snap # disk /\ gen < MaxGen /\ gen > 0
    /\ snap' = disk
    /\ Ask(disk)
    /\ UNCHANGED <<disk, cache>>

\* stats::read's git (log, then for-each-ref) reads the disk as it is
\* then, which may be newer than the key's snapshot.
ReadGit(r) ==
    /\ r \in reads /\ r.val = None
    /\ reads' = (reads \ {r}) \cup {[r EXCEPT !.val = disk]}
    /\ UNCHANGED <<disk, snap, asked, gen, reading, shown, cache>>

\* The read lands: only the newest; cached under its key.
ReadLand(r) ==
    /\ r \in reads /\ r.val # None
    /\ reads' = reads \ {r}
    /\ IF r.g = gen
       THEN /\ shown' = r.val /\ reading' = FALSE
            /\ cache' = cache \cup {<<r.key, r.val>>}
       ELSE UNCHANGED <<shown, reading, cache>>
    /\ UNCHANGED <<disk, snap, asked, gen>>

Next ==
    \/ Open \/ Commit \/ Tag \/ Rename \/ Refresh
    \/ \E r \in reads : ReadGit(r) \/ ReadLand(r)

Spec == Init /\ [][Next]_vars

RefsNow == (gen > 0 /\ snap = disk /\ ~reading /\ shown # None) => shown = disk
====
