---- MODULE SearchMerge ----
\* One search field, no scopes (0.1.17, docs/design/search-without-scopes.md,
\* section 5): the first page of a text search, read before every walk has
\* ended (src/find.rs `Hits::begin`, `Hits::walk`, `Hits::finish`,
\* `Hits::first`, `Hits::merged`, `Hits::all`, `search_first`).
\*
\* The index holds the branch scope's ids in history order, positions
\* 1..N (`Shas::ensure_at`). Four halves find hits among them: the message
\* walk (`--grep`), the author walk (`--author`, the chip checked in Rust),
\* the path walk (`-- :(literal,icase)<q>`), each `rev-list --stdin` over
\* the index's tips on a thread of its own, and the id half (an in-memory
\* scan, or with the author chip one `rev-list --no-walk` filter that ends
\* with all its ids at once). Each walk appends ids as git prints them
\* (`WalkRead`) and ends (`WalkEnd`); a path walk git refuses (`../x`) is
\* an empty half (`PathFail`). `first` reads the merged list whenever it
\* looks (`First`): the hits in index order, cut at the earliest last-read
\* id of the walks still running that stream in the index's order; any
\* other running half (the path walk, the id filter) makes nothing final.
\* It returns once that part holds `Rows` ids or every half ended.
\*
\* The promise (FirstFinal): the first page the user sees is the start of
\* the whole list that `Hits::all` later lands (its count and next pages):
\* no hit is later found above the page's last row, and a page that says it
\* is the whole list is.
\*
\* Constants:
\* - N, Rows: the index's length, `HISTORY_PAGE`.
\* - Ordered: the message and author walks print their hits in the index's
\*   order (`rev-list --topo-order` with `--grep`/`--author` filters only
\*   what it prints; checked on crepe: `--grep=cache`, `--grep=a`,
\*   `--author=ben`, `--author=e` are subsequences of the index). FALSE:
\*   the assumption broken.
\* - PathOrdered: the path walk's last id bounds the list too (mutation:
\*   the code does not trust its order under history simplification).
\* - Bounded: the cut at the running walks' last ids (the code). FALSE:
\*   mutation, the page is read as soon as `Rows` hits are in.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS N, Rows, Ordered, PathOrdered, Bounded

Pos == 1..N
Walks == {"msg", "author", "path"}
Halves == Walks \cup {"sha"}

VARIABLES
    hits,     \* half -> the positions it finds (git's answer, fixed per run)
    got,      \* half -> the ids read so far, in the order read (Stream.ids)
    done,     \* half -> it ended (Stream.done)
    page,     \* the first page's positions; {} with taken = FALSE: waiting
    complete, \* first() said the page is the whole list
    taken,    \* first() returned
    chip      \* the author chip is set: the id half is a filter process
              \* that ends later (`id_candidates`); else done at `begin`

vars == <<hits, got, done, page, complete, taken, chip>>

Init ==
    /\ chip \in BOOLEAN
    /\ hits \in [Halves -> SUBSET Pos]
    /\ got = [h \in Halves |-> <<>>]
    \* Hits::begin: the id half with no chip is the index scan, done at once.
    /\ done = [h \in Halves |-> h = "sha" /\ ~chip]
    /\ page = {} /\ complete = FALSE /\ taken = FALSE

TypeOK ==
    /\ hits \in [Halves -> SUBSET Pos]
    /\ \A h \in Halves : got[h] \in Seq(Pos)
    /\ done \in [Halves -> BOOLEAN]
    /\ page \subseteq Pos /\ complete \in BOOLEAN /\ taken \in BOOLEAN

Read(h) == {got[h][i] : i \in 1..Len(got[h])}
Unread(h) == hits[h] \ Read(h)

\* Hits::walk: git prints the next hit (one chunk; a bigger chunk is
\* several of these with no look in between).
WalkRead(h) ==
    /\ h \in Walks /\ ~done[h] /\ Unread(h) # {}
    /\ \E p \in Unread(h) :
          /\ (Ordered /\ h # "path") => \A q \in Unread(h) : p <= q
          /\ got' = [got EXCEPT ![h] = Append(@, p)]
    /\ UNCHANGED <<hits, done, page, complete, taken, chip>>

\* Hits::walk: git exits 0 after printing every hit.
WalkEnd(h) ==
    /\ h \in Walks /\ ~done[h] /\ Unread(h) = {}
    /\ done' = [done EXCEPT ![h] = TRUE]
    /\ UNCHANGED <<hits, got, page, complete, taken, chip>>

\* Hits::walk on the path half: git refuses the pathspec before printing
\* anything; the half ends empty, not failed.
PathFail ==
    /\ ~done["path"] /\ got["path"] = <<>>
    /\ done' = [done EXCEPT !["path"] = TRUE]
    /\ hits' = [hits EXCEPT !["path"] = {}]
    /\ UNCHANGED <<got, page, complete, taken, chip>>

\* Hits::finish (id_candidates with the chip): all its ids at once.
ShaFinish ==
    /\ chip /\ ~done["sha"]
    /\ got' = [got EXCEPT !["sha"] = <<>>] \* order unused: it is not ordered
    /\ done' = [done EXCEPT !["sha"] = TRUE]
    /\ hits' = hits
    /\ UNCHANGED <<page, complete, taken, chip>>

\* After ShaFinish, its ids are its hits.
HasNow(h) == IF h = "sha" THEN (IF done["sha"] \/ ~chip THEN hits["sha"] ELSE {}) ELSE Read(h)

AllDone == \A h \in Halves : done[h]
Union == UNION {HasNow(h) : h \in Halves}

\* The k lowest positions of a set.
FirstK(s, k) == {x \in s : Cardinality({y \in s : y <= x}) <= k}

StreamOrdered(h) == h \in {"msg", "author"} \/ (PathOrdered /\ h = "path")
Last(h) == got[h][Len(got[h])]

\* Hits::merged with `wanted = Rows`: the final part of the list.
\* "nothing" when a running half makes nothing final.
Cut ==
    IF AllDone \/ ~Bounded THEN N
    ELSE IF \E h \in Halves : ~done[h] /\ (got[h] = <<>> \/ ~StreamOrdered(h)) THEN 0
    ELSE LET bs == {Last(h) : h \in {x \in Halves : ~done[x]}}
         IN CHOOSE b \in bs : \A c \in bs : b <= c

Final == {x \in Union : x <= Cut}

\* Hits::first: returns once the final part holds Rows ids, or all ended.
First ==
    /\ ~taken
    /\ LET part == FirstK(Final, Rows) IN
         /\ AllDone \/ Cardinality(part) >= Rows
         /\ page' = IF AllDone THEN Union ELSE part
         /\ complete' = AllDone
    /\ taken' = TRUE
    /\ UNCHANGED <<hits, got, done, chip>>

Next ==
    \/ \E h \in Walks : WalkRead(h) \/ WalkEnd(h)
    \/ PathFail \/ ShaFinish \/ First

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

\* The whole list Hits::all lands once every half ended.
Whole == Union

FirstFinal ==
    (taken /\ AllDone) =>
        /\ page = FirstK(Whole, Cardinality(page))
        /\ complete => page = Whole

\* first() does not wait forever (every half ends).
FirstReturns == <>taken
====
