---- MODULE InsightsLines ----
\* The Insights page's two passes (docs/design/insights-2.md, sections 5.2
\* and 8; src/store/insights.rs `follow_insights`, `read_insights`,
\* `start_lines`, `retry_lines`, `retry_insights`, `close_insights`,
\* `tick_lines`; the Most changed "Try again" in src/shell/insights.rs).
\*
\* A key stands for (tip, range, reach). The statistics of key k are "k";
\* the lines of a pass are labelled by the key whose statistics' commits it
\* counted (`src`), and by the key it files them under in `lines_done`
\* (`k`).
\*
\* The promises:
\* - LinesOfShown: the lines shown (Ready) are the lines of the statistics
\*   shown: their bars, authors and Most changed are of the same commits.
\* - DoneTrue: what `lines_done` holds under a key is that key's lines, so
\*   a later read of the key never shows another key's.
\* - LinesSettle (liveness): with the page open and no read under way, the
\*   Counting state of the shown statistics ends.
\*
\* RetryShownKey = FALSE is round 1's code: Try again built the key from the
\* choosers and the snapshot (`retry_lines`), while the statistics shown may
\* still be the previous key's (a read for the new key keeps them shown).
\* RetryShownKey = TRUE is the code since re-review round 2: Try again uses
\* the key the shown statistics were read for (`Insights::shown_key`). LinesGuard = FALSE drops `lines_is_newest`
\* (must exit 12). CloseForgets = FALSE drops close_insights' `asked =
\* None`, so reopening the same key starts no lines pass (must exit 13).
EXTENDS Naturals, FiniteSets

CONSTANTS Keys, MaxGen, RetryShownKey, LinesGuard, CloseForgets

None == 0

VARIABLES
    open,        \* Insights.open
    choice,      \* the key the choosers and the snapshot name now
    asked,       \* Run.asked
    gen,         \* Run.generation
    reads,       \* commit passes in flight: [g, k]
    reading,     \* Insights.reading
    shown,       \* the key of Insights.stats when Ready; None: Loading/Failed
    cache,       \* the keys in Insights.cache
    lgen,        \* LinesRun.generation
    passes,      \* lines passes in flight: [g, k, src]
    lines,       \* Insights.lines: [st |-> "C"|"F"|"R", src |-> key]
    done         \* lines_done: key -> the src of the lines filed under it

vars == <<open, choice, asked, gen, reads, reading, shown, cache, lgen, passes, lines, done>>

Init ==
    /\ open = FALSE /\ choice \in Keys /\ asked = None /\ gen = 0
    /\ reads = {} /\ reading = FALSE /\ shown = None /\ cache = {}
    /\ lgen = 0 /\ passes = {} /\ lines = [st |-> "C", src |-> None]
    /\ done = [k \in Keys |-> None]

TypeOK ==
    /\ open \in BOOLEAN /\ choice \in Keys /\ asked \in Keys \cup {None}
    /\ gen \in 0..MaxGen /\ reads \subseteq [g : 1..MaxGen, k : Keys]
    /\ reading \in BOOLEAN /\ shown \in Keys \cup {None} /\ cache \subseteq Keys
    /\ lgen \in 0..MaxGen /\ passes \subseteq [g : 1..MaxGen, k : Keys, src : Keys]
    /\ lines \in [st : {"C", "F", "R"}, src : Keys \cup {None}]
    /\ done \in [Keys -> Keys \cup {None}]

\* start_lines(key, stats of src): from lines_done, or a new pass (a new
\* lines generation; Counting 0). Primes lgen, passes, lines.
StartLines(k, src) ==
    IF done[k] # None
    THEN /\ lgen' = lgen + 1 /\ passes' = passes
         /\ lines' = [st |-> "R", src |-> done[k]]
    ELSE /\ lgen' = lgen + 1
         /\ passes' = passes \cup {[g |-> lgen + 1, k |-> k, src |-> src]}
         /\ lines' = [st |-> "C", src |-> None]

\* read_insights(key), run by follow_insights' effect while the page is open
\* and the key is not the one asked: stop_lines, then the cache or a read.
Ask(k) ==
    /\ asked' = k
    /\ IF k \in cache
       THEN /\ gen' = gen + 1 /\ reads' = reads
            /\ shown' = k /\ reading' = FALSE
            /\ StartLines(k, k)
       ELSE /\ gen' = gen + 1 /\ reads' = reads \cup {[g |-> gen + 1, k |-> k]}
            /\ reading' = TRUE /\ lgen' = lgen + 1
            /\ UNCHANGED <<shown, passes, lines>>

Room == gen < MaxGen /\ lgen < MaxGen - 1

\* A chooser (range, scope) or a refresh moving the tip; the effect asks
\* at once while the page is open.
Choose(k) ==
    /\ Room /\ k # choice
    /\ choice' = k
    /\ IF open THEN Ask(k) ELSE UNCHANGED <<asked, gen, reads, reading, shown, lgen, passes, lines>>
    /\ UNCHANGED <<open, cache, done>>

\* open_insights (toolbar, ⇧⌘I): the effect asks for the key.
Open ==
    /\ Room /\ ~open
    /\ open' = TRUE
    /\ IF asked = choice THEN UNCHANGED <<asked, gen, reads, reading, shown, lgen, passes, lines>> ELSE Ask(choice)
    /\ UNCHANGED <<choice, cache, done>>

\* close_insights: a new generation of each pass, asked forgotten.
Close ==
    /\ open /\ lgen < MaxGen /\ gen < MaxGen
    /\ open' = FALSE /\ gen' = gen + 1 /\ lgen' = lgen + 1
    /\ asked' = (IF CloseForgets THEN None ELSE asked) /\ reading' = FALSE
    /\ UNCHANGED <<choice, reads, shown, cache, passes, lines, done>>

\* The commit pass lands (read_insights' task): only the newest; Ready
\* starts the lines pass in the same batch; a failure forgets asked.
ReadLand(r) ==
    /\ r \in reads
    /\ reads' = reads \ {r}
    /\ IF r.g = gen
       THEN \/ /\ cache' = cache \cup {r.k} /\ shown' = r.k /\ reading' = FALSE
               /\ StartLines(r.k, r.k)
               /\ UNCHANGED <<asked, done>>
            \/ /\ shown' = None /\ reading' = FALSE /\ asked' = None
               /\ UNCHANGED <<cache, lgen, passes, lines, done>>
       ELSE UNCHANGED <<asked, reading, shown, cache, lgen, passes, lines, done>>
    /\ UNCHANGED <<open, choice, gen>>

\* The lines pass lands (start_lines' task): only the newest generation
\* (LinesGuard); its lines are filed under its key and shown, or it failed.
LinesLand(p) ==
    /\ p \in passes
    /\ passes' = passes \ {p}
    /\ IF ~LinesGuard \/ p.g = lgen
       THEN \/ /\ done' = [done EXCEPT ![p.k] = p.src]
               /\ lines' = [st |-> "R", src |-> p.src]
            \/ /\ lines' = [st |-> "F", src |-> None] /\ UNCHANGED done
       ELSE UNCHANGED <<lines, done>>
    /\ UNCHANGED <<open, choice, asked, gen, reads, reading, shown, cache, lgen>>

\* retry_lines: Most changed's "Try again", shown while the lines Failed
\* under Ready statistics (also while a read for another key runs).
RetryLines ==
    /\ Room /\ open /\ shown # None /\ lines.st = "F"
    /\ LET k == IF RetryShownKey THEN shown ELSE choice
       IN StartLines(k, shown)
    /\ UNCHANGED <<open, choice, asked, gen, reads, reading, shown, cache, done>>

\* retry_insights after the commit pass failed.
RetryRead ==
    /\ Room /\ open /\ shown = None /\ ~reading /\ asked = None
    /\ Ask(choice)
    /\ UNCHANGED <<open, choice, cache, done>>

Next ==
    \/ \E k \in Keys : Choose(k)
    \/ Open \/ Close \/ RetryLines \/ RetryRead
    \/ \E r \in reads : ReadLand(r)
    \/ \E p \in passes : LinesLand(p)

Spec == Init /\ [][Next]_vars
    /\ \A r \in [g : 1..MaxGen, k : Keys] : WF_vars(r \in reads /\ ReadLand(r))
    /\ \A p \in [g : 1..MaxGen, k : Keys, src : Keys] : WF_vars(p \in passes /\ LinesLand(p))

\* (A failed commit pass shows its error, not the lines.)
LinesOfShown == (shown # None /\ lines.st = "R") => lines.src = shown

DoneTrue == \A k \in Keys : done[k] \in {None, k}

Settled == ~open \/ reading \/ shown = None \/ lines.st # "C"

LinesSettle == [](~Settled => <>(Settled))
====
