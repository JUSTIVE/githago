---- MODULE ChecksAhead ----
\* The history asks GitHub for its rows' checks (src/store/hubbing.rs,
\* `Asking`), and since 0.1.30 also for the rows the list will render next
\* (nsh 0.10's `on_prefetch`, `Store::prefetch_rows` -> `Asking::want_ahead`;
\* docs/design/nsh-0.10.md, 4.4).
\*
\* - `want(ids, in_view)` (the rows in view, from history.rs's in_view
\*   effect): an id not in `asked` goes into `asked` and onto `waiting`; one
\*   already asked that sits in `ahead` moves to `waiting`.
\* - `want_ahead(ids)` (`on_prefetch`): nothing when `quiet`; an id not in
\*   `asked` goes into `asked` and onto `ahead`.
\* - `take` (`ask_checks`, called at once when a want returns `work()`, and
\*   when a batch ends with `again`): the first Batch of `waiting`, then
\*   `ahead` to fill the batch; `running` until it ends.
\* - `finish(generation, answer)`: an answer of the current generation is
\*   applied (`checks`, then `keep`: `asked` and `checks` keep only the
\*   listed ids); a failure goes `quiet` and clears both queues.
\* - `refresh` (`refresh_checks` after a fetch/push, `wake_checks`): a new
\*   generation; `asked` is the rows in view, queued again; `ahead` cleared.
\* - the listed rows change (a search, a refresh's read): the in_view effect
\*   runs again with the rows in view among the new ones.
\*
\* Promises:
\*  InViewFirst: a batch never carries a row ahead while a row in view
\*    waits for a later batch (the prefetch never delays what is shown).
\*  QuietSilent: once `gh` failed, nothing is asked until a refresh.
\*  Covered: once nothing is queued or in flight and GitHub has not gone
\*    quiet, every row in view has its checks.
\*  NoDup (a weaker, pre-existing wish): an id is queued or in flight at most
\*    once in a generation.
\*
\* Mode: "code" (0.1.30); "before" (0.1.29: no prefetch at all);
\* "aheadFirst" (mutation: `take` drains `ahead` before `waiting`);
\* "noQuietGuard" (mutation: `want_ahead` without its `quiet` check).
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS N, Batch, MaxGen, MaxLen, Mode

\* The commits, by id; `Order` is the order the list reports them in.
Ids == 1..N
Order == [i \in 1..N |-> i]

VARIABLES
    asked, waiting, ahead, running, flight, flightGen, gen, quiet,
    inView, listed, checks,
    jumped,  \* ghost: a batch took a row ahead while a row in view was left waiting
    loud     \* ghost: a batch was taken while quiet

vars == <<asked, waiting, ahead, running, flight, flightGen, gen, quiet,
          inView, listed, checks, jumped, loud>>

Range(s) == {s[i] : i \in 1..Len(s)}
SeqOf(S) == SelectSeq(Order, LAMBDA x : x \in S)
Remove(s, x) == SelectSeq(s, LAMBDA y : y # x)
Take(s, n) == SubSeq(s, 1, n)
Drop(s, n) == SubSeq(s, n + 1, Len(s))
Min(a, b) == IF a < b THEN a ELSE b

\* Asking::want over `ids` (a sequence), from (a, w, h): <<a', w', h'>>.
RECURSIVE WantSeq(_, _, _, _)
WantSeq(ids, a, w, h) ==
    IF ids = <<>> THEN <<a, w, h>>
    ELSE LET x == Head(ids) IN
         IF x \notin a THEN WantSeq(Tail(ids), a \cup {x}, Append(w, x), h)
         ELSE IF x \in Range(h) THEN WantSeq(Tail(ids), a, Append(w, x), Remove(h, x))
         ELSE WantSeq(Tail(ids), a, w, h)

\* Asking::want_ahead's loop.
RECURSIVE AheadSeq(_, _, _)
AheadSeq(ids, a, h) ==
    IF ids = <<>> THEN <<a, h>>
    ELSE LET x == Head(ids) IN
         IF x \notin a THEN AheadSeq(Tail(ids), a \cup {x}, Append(h, x))
         ELSE AheadSeq(Tail(ids), a, h)

\* Asking::take from (w, h): <<batch, w', h', how many came from h>>.
TakeOf(w, h) ==
    IF Mode = "aheadFirst" THEN
        LET m == Min(Len(h), Batch)
            room == Batch - m
            k == Min(Len(w), room)
        IN <<Take(h, m) \o Take(w, k), Drop(w, k), Drop(h, m), m>>
    ELSE
        LET n == Min(Len(w), Batch)
            room == Batch - n
            k == Min(Len(h), room)
        IN <<Take(w, n) \o Take(h, k), Drop(w, n), Drop(h, k), k>>

\* After a want (or a batch's end) on (w, h): `ask_checks` takes a batch at
\* once when `go`, in generation `g`, `q` being `quiet` then; else nothing
\* moves.
Kick(go, w, h, g, q) ==
    IF go THEN
        LET t == TakeOf(w, h) IN
        /\ running' = TRUE
        /\ flight' = t[1]
        /\ flightGen' = g
        /\ waiting' = t[2]
        /\ ahead' = t[3]
        /\ jumped' = (jumped \/ (t[4] > 0 /\ t[2] # <<>>))
        /\ loud' = (loud \/ q)
    ELSE
        /\ waiting' = w
        /\ ahead' = h
        /\ UNCHANGED <<running, flight, flightGen, jumped, loud>>

Work(w, h) == (w # <<>> \/ h # <<>>) /\ ~running

\* history.rs's in_view effect -> Store::want_checks -> Asking::want(ids, true).
Scroll(V) ==
    /\ V \subseteq listed
    /\ inView' = V
    /\ IF quiet THEN
          /\ UNCHANGED <<asked, waiting, ahead, running, flight, flightGen, jumped, loud>>
       ELSE LET r == WantSeq(SeqOf(V), asked, waiting, ahead) IN
          /\ asked' = r[1]
          /\ Kick(Work(r[2], r[3]), r[2], r[3], gen, quiet)
    /\ UNCHANGED <<gen, quiet, listed, checks>>

\* commit_list's on_prefetch -> Store::prefetch_rows -> Asking::want_ahead.
Prefetch(V) ==
    /\ Mode # "before"
    /\ V \subseteq listed
    /\ IF quiet /\ Mode # "noQuietGuard" THEN
          UNCHANGED <<asked, waiting, ahead, running, flight, flightGen, jumped, loud>>
       ELSE LET r == AheadSeq(SeqOf(V), asked, ahead) IN
          /\ asked' = r[1]
          /\ Kick(Work(waiting, r[2]), waiting, r[2], gen, quiet)
    /\ UNCHANGED <<gen, quiet, inView, listed, checks>>

\* The same, as a failed `gh` (Answer::Failed): current, it goes quiet and
\* clears both queues; a stale one (from before a refresh) is dropped and
\* what the refresh queued is asked (`again`).
Fail ==
    /\ running
    /\ IF flightGen = gen THEN
          /\ quiet' = TRUE
          /\ waiting' = <<>> /\ ahead' = <<>>
          /\ running' = FALSE
          /\ UNCHANGED <<flight, flightGen, jumped, loud>>
       ELSE
          /\ quiet' = quiet
          /\ IF ~quiet /\ (waiting # <<>> \/ ahead # <<>>) THEN
                LET t == TakeOf(waiting, ahead) IN
                /\ running' = TRUE
                /\ flight' = t[1] /\ flightGen' = gen
                /\ waiting' = t[2] /\ ahead' = t[3]
                /\ jumped' = (jumped \/ (t[4] > 0 /\ t[2] # <<>>))
                /\ loud' = loud
             ELSE /\ running' = FALSE
                  /\ UNCHANGED <<flight, flightGen, waiting, ahead, jumped, loud>>
    /\ UNCHANGED <<asked, gen, inView, listed, checks>>

\* Store::refresh_checks -> Asking::refresh: a new generation.
Refresh ==
    /\ gen < MaxGen
    /\ gen' = gen + 1
    /\ quiet' = FALSE
    /\ asked' = inView
    /\ Kick(Work(SeqOf(inView), <<>>), SeqOf(inView), <<>>, gen + 1, FALSE)
    /\ UNCHANGED <<inView, listed, checks>>

\* The listed rows change (a search narrows them, or clears): the rows in
\* view become those still listed, and the in_view effect wants them.
Relist(L) ==
    /\ L # listed
    /\ listed' = L
    /\ LET V == inView \cap L IN
       /\ inView' = V
       /\ IF quiet THEN
             UNCHANGED <<asked, waiting, ahead, running, flight, flightGen, jumped, loud>>
          ELSE LET r == WantSeq(SeqOf(V), asked, waiting, ahead) IN
             /\ asked' = r[1]
             /\ Kick(Work(r[2], r[3]), r[2], r[3], gen, quiet)
    /\ UNCHANGED <<gen, quiet, checks>>

\* ask_checks's task: GitHub answered (Asking::finish, Answered). Current:
\* the checks are applied, then `keep` / `evict` to the listed ids. Then
\* `again` (not quiet, something queued) takes the next batch in the same
\* step (`this.ask_checks()` at the end of the task).
AnswerAgain ==
    /\ running
    /\ LET current == flightGen = gen
           ck == IF current THEN (checks \cup Range(flight)) \cap listed ELSE checks
           ak == IF current THEN asked \cap listed ELSE asked
           go == ~quiet /\ (waiting # <<>> \/ ahead # <<>>)
       IN /\ checks' = ck
          /\ asked' = ak
          /\ IF go THEN
                LET t == TakeOf(waiting, ahead) IN
                /\ running' = TRUE
                /\ flight' = t[1] /\ flightGen' = gen
                /\ waiting' = t[2] /\ ahead' = t[3]
                /\ jumped' = (jumped \/ (t[4] > 0 /\ t[2] # <<>>))
                /\ loud' = (loud \/ quiet)
             ELSE /\ running' = FALSE
                  /\ UNCHANGED <<flight, flightGen, waiting, ahead, jumped, loud>>
    /\ UNCHANGED <<gen, quiet, inView, listed>>

Init ==
    /\ asked = {} /\ waiting = <<>> /\ ahead = <<>>
    /\ running = FALSE /\ flight = <<>> /\ flightGen = 0 /\ gen = 0
    /\ quiet = FALSE /\ inView = {} /\ listed = Ids /\ checks = {}
    /\ jumped = FALSE /\ loud = FALSE

Next ==
    \/ \E V \in SUBSET Ids : Scroll(V) \/ Prefetch(V)
    \/ AnswerAgain
    \/ Fail
    \/ Refresh
    \/ \E L \in SUBSET Ids : Relist(L)

Spec == Init /\ [][Next]_vars

Bounded == Len(waiting) <= MaxLen /\ Len(ahead) <= MaxLen

TypeOK ==
    /\ asked \subseteq Ids /\ inView \subseteq listed /\ listed \subseteq Ids
    /\ checks \subseteq Ids /\ running \in BOOLEAN /\ quiet \in BOOLEAN
    /\ Range(waiting) \subseteq Ids /\ Range(ahead) \subseteq Ids /\ Range(flight) \subseteq Ids
    /\ gen \in 0..MaxGen /\ flightGen \in 0..MaxGen

InViewFirst == ~jumped
QuietSilent == ~loud

Settled == ~running /\ waiting = <<>> /\ ahead = <<>>
Covered == (Settled /\ ~quiet) => inView \subseteq checks

\* Each id at most once across waiting, ahead and the current batch.
Queued == waiting \o ahead \o (IF running /\ flightGen = gen THEN flight ELSE <<>>)
NoDup == \A i, j \in 1..Len(Queued) : i # j => Queued[i] # Queued[j]
====
