---- MODULE SharedFlight ----
\* Shared element flights (src/shell/flight.rs, shell/diff.rs,
\* shell/file_view.rs; docs/design/shared-element-transitions.md, 7.2).
\*
\* nsh pairs, in one commit, a keyed view that is released with a keyed view
\* that is made or given the same key: the new view moves from the frame the
\* old one showed at. Per commit and nothing else, with no memory of an
\* earlier one. The app decides which views carry a key, and when:
\*
\*   lead  Back, the path and its origin in a header (T7, T8, T16). Keyed as
\*         it is made (so it pairs with the header that leaves), unkeyed
\*         from the next frame while it flies, keyed again once settled.
\*   name  A file's name in a header, from a twin of its row (T4 to T6,
\*         T11). Keyed as it is made, unkeyed from the next frame, never
\*         keyed again.
\*   twin  A row's transparent copy of its file's name: mounted only while
\*         nothing is open over the history, so opening a diff releases it.
\*
\* Keys carry the repository: (kind, repo, path).
\*
\* A flight starts from the frame the released view showed at. That is its
\* rest frame unless the view itself was moving or had just been made (its
\* layout frame is where it is going, not where it is drawn): `from` is
\* "rest" only for a view at rest. A flight must never run within the pane
\* that stays (R1), across repositories (R2), under reduced motion (R5), nor
\* back to a row (T10).
\*
\* Time is untimed: an element settles when its `Settle` fires. Input events
\* (the user's actions) arrive between frames, once the frame that made a
\* view has been drawn (`FrameFirst`, an assumption about the host: a view
\* made in this frame and released before the next one is released while
\* keyed, and would pair from its target).
\*
\* The switches are the code (all TRUE) and, one at a time, each the way
\* the design was first written (SharedFlight*AsWritten.cfg: must fail):
\*   RepoKeys     keys carry the repository (FALSE: the path only)
\*   UnkeyFlying  a flying view has no key (FALSE: it stays keyed)
\*   UnkeyName    the header's name is unkeyed after its first frame
\*                (FALSE: it stays keyed for good)
\*   IdleTwins    twins are mounted only with nothing open (FALSE: kept,
\*                so a row's name is a source under an open diff)
EXTENDS Integers, FiniteSets

CONSTANTS Repos, Paths, MaxPanes,
          RepoKeys, UnkeyFlying, UnkeyName, IdleTwins, FrameFirst

NoKey == <<"nokey">>
NoPath == "nopath"

VARIABLES
    tab,      \* the repository shown
    view,     \* per repository: "history", "diff", "file" or "insights"
    vpath,    \* per repository: the open file's path, or NoPath
    vfrom,    \* per repository: the file view was opened from its diff
    pane,     \* per repository: the id of the middle pane now made
    lead,     \* per repository: the header's leading group
    nm,       \* per repository: the header's file name
    twins,    \* per repository: the paths with a twin mounted
    flights,  \* the moves running: records
    reduce,   \* reduced motion is on
    gen       \* the last pane id given

vars == <<tab, view, vpath, vfrom, pane, lead, nm, twins, flights, reduce, gen>>

ElNone == [st |-> "none", key |-> NoKey, pane |-> 0]

LeadKey(r, p) == IF RepoKeys THEN <<"lead", r, p>> ELSE <<"lead", p>>
NameKey(r, p) == IF RepoKeys THEN <<"open", r, p>> ELSE <<"open", p>>

\* Keys are none under reduced motion (the app makes none, R5).
Lk(r, p) == IF reduce \/ p = NoPath THEN NoKey ELSE LeadKey(r, p)
Nk(r, p) == IF reduce \/ p = NoPath THEN NoKey ELSE NameKey(r, p)

Fresh(r) == FrameFirst /\ \E e \in {lead[r], nm[r]} : e.st = "fresh"
NoFresh == \A r \in Repos : ~Fresh(r)

Init ==
    /\ tab \in Repos
    /\ view = [r \in Repos |-> "history"]
    /\ vpath = [r \in Repos |-> NoPath]
    /\ vfrom = [r \in Repos |-> FALSE]
    /\ pane = [r \in Repos |-> 0]
    /\ lead = [r \in Repos |-> ElNone]
    /\ nm = [r \in Repos |-> ElNone]
    /\ twins = [r \in Repos |-> Paths]
    /\ flights = {}
    /\ reduce \in BOOLEAN
    /\ gen = 0

\* ---- one commit: what is released and what is made -------------------------

\* A view released: [repo, kind, key, st, pane]; made: [repo, kind, key, pane].
Rel(r, kind, e) == [repo |-> r, kind |-> kind, key |-> e.key, st |-> e.st, pane |-> e.pane]
Made(r, kind, key, pn) == [repo |-> r, kind |-> kind, key |-> key, pane |-> pn]

\* nsh's pairing: each view made with a key a released view carries starts a
\* flight from the frame that view showed at.
Paired(rel, made, via) ==
    LET hit == {m \in made : m.key /= NoKey /\ \E s \in rel : s.key = m.key}
        src(m) == CHOOSE s \in rel : s.key = m.key
    IN {[repo |-> m.repo, kind |-> m.kind,
         from |-> IF src(m).st = "rest" THEN "rest" ELSE "target",
         srcrepo |-> src(m).repo, dstpane |-> m.pane,
         via |-> via, reduce |-> reduce] : m \in hit}

\* `via` is whether the commit makes a pane as another is released (what a
\* flight is for); a commit that only changes what a pane that stays shows
\* is not.
\* A move ends when a new one comes for its view (it settles the old one
\* first) and when its view is released (shared_released settles it).
Commit(rel, made, gone, via) ==
    LET new == Paired(rel, made, via)
    IN flights' = {f \in flights :
                      /\ ~\E g \in new : g.repo = f.repo /\ g.kind = f.kind
                      /\ ~\E d \in gone : d.repo = f.repo /\ d.kind = f.kind /\ d.pane = f.dstpane}
                  \cup new

\* The elements of the pane a repository shows, as released when it goes.
PaneRel(r) == {Rel(r, "lead", lead[r]), Rel(r, "name", nm[r])} \ {Rel(r, "lead", ElNone), Rel(r, "name", ElNone)}
PaneGone(r) == {[repo |-> r, kind |-> "lead", pane |-> lead[r].pane], [repo |-> r, kind |-> "name", pane |-> nm[r].pane]}
TwinRel(r) == {[repo |-> r, kind |-> "twin", key |-> NameKey(r, p), st |-> "rest", pane |-> 0] : p \in twins[r]}

\* ---- the user's actions ------------------------------------------------------

\* A CHANGED FILES row, Changes row or stash row pressed (T4 to T6): the
\* diff of `p` is made as the history's twins are released. Its name is
\* keyed when a twin of the file shows.
OpenFromRow(r, p) ==
    /\ tab = r /\ view[r] = "history" /\ gen < MaxPanes /\ NoFresh
    /\ gen' = gen + 1 /\ pane' = [pane EXCEPT ![r] = gen + 1]
    /\ view' = [view EXCEPT ![r] = "diff"]
    /\ vpath' = [vpath EXCEPT ![r] = p]
    /\ vfrom' = [vfrom EXCEPT ![r] = FALSE]
    /\ lead' = [lead EXCEPT ![r] = [st |-> "fresh", key |-> Lk(r, p), pane |-> gen + 1]]
    /\ nm' = [nm EXCEPT ![r] = IF p \in twins[r]
                                THEN [st |-> "fresh", key |-> Nk(r, p), pane |-> gen + 1]
                                ELSE [st |-> "fresh", key |-> NoKey, pane |-> gen + 1]]
    /\ twins' = [twins EXCEPT ![r] = IF IdleTwins THEN {} ELSE @]
    /\ Commit(IF IdleTwins THEN TwinRel(r) ELSE {},
              {Made(r, "lead", Lk(r, p), gen + 1), Made(r, "name", IF p \in twins[r] THEN Nk(r, p) ELSE NoKey, gen + 1)},
              {}, TRUE)
    /\ UNCHANGED <<tab, reduce>>

\* A row of Insights' Files pressed (T11): the file view of `p`, no diff
\* behind it.
OpenFromInsights(r, p) ==
    /\ tab = r /\ view[r] = "insights" /\ gen < MaxPanes /\ NoFresh
    /\ gen' = gen + 1 /\ pane' = [pane EXCEPT ![r] = gen + 1]
    /\ view' = [view EXCEPT ![r] = "file"]
    /\ vpath' = [vpath EXCEPT ![r] = p]
    /\ vfrom' = [vfrom EXCEPT ![r] = FALSE]
    /\ lead' = [lead EXCEPT ![r] = [st |-> "fresh", key |-> Lk(r, p), pane |-> gen + 1]]
    /\ nm' = [nm EXCEPT ![r] = [st |-> "fresh", key |-> IF p \in twins[r] THEN Nk(r, p) ELSE NoKey, pane |-> gen + 1]]
    /\ twins' = [twins EXCEPT ![r] = IF IdleTwins THEN {} ELSE @]
    /\ Commit(IF IdleTwins THEN TwinRel(r) ELSE {},
              {Made(r, "lead", Lk(r, p), gen + 1), Made(r, "name", IF p \in twins[r] THEN Nk(r, p) ELSE NoKey, gen + 1)},
              {}, TRUE)
    /\ UNCHANGED <<tab, reduce>>

\* Insights opened from the history, and closed to it again.
OpenInsights(r) ==
    /\ tab = r /\ view[r] = "history" /\ NoFresh
    /\ view' = [view EXCEPT ![r] = "insights"]
    /\ UNCHANGED <<tab, vpath, vfrom, pane, lead, nm, twins, flights, reduce, gen>>

CloseInsights(r) ==
    /\ tab = r /\ view[r] = "insights" /\ NoFresh
    /\ view' = [view EXCEPT ![r] = "history"]
    /\ UNCHANGED <<tab, vpath, vfrom, pane, lead, nm, twins, flights, reduce, gen>>

\* The whole diff of a commit (T2): no path, so no key and no flight.
OpenWholeDiff(r) ==
    /\ tab = r /\ view[r] = "history" /\ gen < MaxPanes /\ NoFresh
    /\ gen' = gen + 1 /\ pane' = [pane EXCEPT ![r] = gen + 1]
    /\ view' = [view EXCEPT ![r] = "diff"]
    /\ vpath' = [vpath EXCEPT ![r] = NoPath]
    /\ vfrom' = [vfrom EXCEPT ![r] = FALSE]
    /\ lead' = [lead EXCEPT ![r] = [st |-> "fresh", key |-> NoKey, pane |-> gen + 1]]
    /\ nm' = [nm EXCEPT ![r] = [st |-> "fresh", key |-> NoKey, pane |-> gen + 1]]
    /\ twins' = [twins EXCEPT ![r] = IF IdleTwins THEN {} ELSE @]
    /\ Commit(IF IdleTwins THEN TwinRel(r) ELSE {}, {}, {}, TRUE)
    /\ UNCHANGED <<tab, reduce>>

\* History, Blame, shift-command-H or B in a file's diff (T7): the file view
\* of the same file replaces the diff, its leading group flies.
OpenFile(r) ==
    /\ tab = r /\ view[r] = "diff" /\ vpath[r] /= NoPath /\ gen < MaxPanes /\ NoFresh
    /\ gen' = gen + 1 /\ pane' = [pane EXCEPT ![r] = gen + 1]
    /\ view' = [view EXCEPT ![r] = "file"]
    /\ vfrom' = [vfrom EXCEPT ![r] = TRUE]
    /\ lead' = [lead EXCEPT ![r] = [st |-> "fresh", key |-> Lk(r, vpath[r]), pane |-> gen + 1]]
    /\ nm' = [nm EXCEPT ![r] = [st |-> "fresh", key |-> NoKey, pane |-> gen + 1]]
    /\ Commit(PaneRel(r), {Made(r, "lead", Lk(r, vpath[r]), gen + 1)}, PaneGone(r), TRUE)
    /\ UNCHANGED <<tab, vpath, twins, reduce>>

\* Back or Escape from the file view (T8, T9), or Open in Changes (T16).
\* Opened from a diff, the diff returns (its leading group flies back);
\* else the history, whose twins are mounted again.
LeaveFile(r) ==
    /\ tab = r /\ view[r] = "file" /\ gen < MaxPanes /\ NoFresh
    /\ gen' = gen + 1 /\ pane' = [pane EXCEPT ![r] = gen + 1]
    /\ IF vfrom[r]
         THEN /\ view' = [view EXCEPT ![r] = "diff"]
              /\ lead' = [lead EXCEPT ![r] = [st |-> "fresh", key |-> Lk(r, vpath[r]), pane |-> gen + 1]]
              /\ nm' = [nm EXCEPT ![r] = [st |-> "fresh", key |-> NoKey, pane |-> gen + 1]]
              /\ twins' = twins
              /\ Commit(PaneRel(r), {Made(r, "lead", Lk(r, vpath[r]), gen + 1)}, PaneGone(r), TRUE)
         ELSE /\ view' = [view EXCEPT ![r] = "history"]
              /\ lead' = [lead EXCEPT ![r] = ElNone]
              /\ nm' = [nm EXCEPT ![r] = ElNone]
              /\ twins' = [twins EXCEPT ![r] = Paths]
              /\ Commit(PaneRel(r), {Made(r, "twin", NameKey(r, p), 0) : p \in Paths}, PaneGone(r), TRUE)
    /\ vpath' = [vpath EXCEPT ![r] = IF vfrom[r] THEN @ ELSE NoPath]
    /\ vfrom' = [vfrom EXCEPT ![r] = FALSE]
    /\ UNCHANGED <<tab, reduce>>

\* Back or Escape from a diff to the history (T10, after its exit played):
\* the twins are mounted again as the pane goes. The name is not a source.
CloseDiff(r) ==
    /\ tab = r /\ view[r] = "diff" /\ gen < MaxPanes /\ NoFresh
    /\ gen' = gen + 1 /\ pane' = [pane EXCEPT ![r] = gen + 1]
    /\ view' = [view EXCEPT ![r] = "history"]
    /\ vpath' = [vpath EXCEPT ![r] = NoPath]
    /\ vfrom' = [vfrom EXCEPT ![r] = FALSE]
    /\ lead' = [lead EXCEPT ![r] = ElNone]
    /\ nm' = [nm EXCEPT ![r] = ElNone]
    /\ twins' = [twins EXCEPT ![r] = Paths]
    /\ Commit(PaneRel(r), {Made(r, "twin", NameKey(r, p), 0) : p \in Paths}, PaneGone(r), TRUE)
    /\ UNCHANGED <<tab, reduce>>

\* Another file in the open diff or file view (T15: a CHANGED FILES row,
\* up or down): the same pane, its header showing another path. The lead's
\* key follows the path. With the twins kept, the list recycles the row of
\* the file now shown (selection and scroll move it) in the commit the
\* header's name is made again: a source within the pane that stays.
SwitchFile(r, q) ==
    /\ tab = r /\ view[r] \in {"diff", "file"} /\ vpath[r] /= NoPath /\ q /= vpath[r] /\ NoFresh
    /\ LET cur == lead[r]
           lk == IF cur.st = "rest" \/ ~UnkeyFlying THEN Lk(r, q) ELSE NoKey
       IN /\ vpath' = [vpath EXCEPT ![r] = q]
          /\ lead' = [lead EXCEPT ![r] = [cur EXCEPT !.key = lk]]
          /\ IF ~IdleTwins /\ q \in twins[r] /\ view[r] = "diff"
               THEN /\ nm' = [nm EXCEPT ![r] = [st |-> "fresh", key |-> Nk(r, q), pane |-> pane[r]]]
                    /\ Commit({[repo |-> r, kind |-> "twin", key |-> NameKey(r, q), st |-> "rest", pane |-> 0]},
                              {Made(r, "lead", lk, pane[r]), Made(r, "name", Nk(r, q), pane[r])}, {}, FALSE)
               ELSE /\ nm' = nm
                    /\ Commit({}, {Made(r, "lead", lk, pane[r])}, {}, FALSE)
    /\ UNCHANGED <<tab, view, vfrom, pane, twins, reduce, gen>>

\* A window resize or a zoom step: the destination's frame is set without
\* animation in that commit, so a move in progress ends at the new rest
\* frame in it (one snap), never toward a stale target.
Relayout(r) ==
    /\ tab = r /\ NoFresh
    /\ flights' = {f \in flights : f.repo /= r}
    /\ UNCHANGED <<tab, view, vpath, vfrom, pane, lead, nm, twins, reduce, gen>>

\* Another tab shown: the old one's pane is released (and its moves end),
\* the new one's made again, all views at their first frame. A path in two
\* repositories is two keys when keys carry the repository.
ShowTab(s) ==
    /\ tab /= s /\ NoFresh
    /\ LET r == tab
           made == {Made(s, "lead", Lk(s, vpath[s]), pane[s]), Made(s, "name", NoKey, pane[s])}
       IN /\ tab' = s
          /\ lead' = [lead EXCEPT ![s] = IF view[s] \in {"diff", "file"}
                                          THEN [st |-> "fresh", key |-> Lk(s, vpath[s]), pane |-> pane[s]]
                                          ELSE ElNone]
          /\ nm' = [nm EXCEPT ![s] = IF view[s] \in {"diff", "file"}
                                      THEN [st |-> "fresh", key |-> NoKey, pane |-> pane[s]]
                                      ELSE ElNone]
          /\ Commit(PaneRel(r) \cup TwinRel(r),
                    IF view[s] \in {"diff", "file"} THEN made ELSE {},
                    PaneGone(r), TRUE)
    /\ UNCHANGED <<view, vpath, vfrom, pane, twins, reduce, gen>>

ToggleReduce ==
    /\ NoFresh
    /\ reduce' = ~reduce
    /\ UNCHANGED <<tab, view, vpath, vfrom, pane, lead, nm, twins, flights, gen>>

\* ---- the clock ---------------------------------------------------------------

\* The next frame: a view made this frame is unkeyed (while it flies), the
\* header's name for good.
NextFrame(r, kind) ==
    /\ (IF kind = "lead" THEN lead[r] ELSE nm[r]).st = "fresh"
    /\ LET e == IF kind = "lead" THEN lead[r] ELSE nm[r]
           unkey == IF kind = "lead" THEN UnkeyFlying ELSE UnkeyName
           next == [e EXCEPT !.st = "flying", !.key = IF unkey THEN NoKey ELSE @]
       IN /\ lead' = IF kind = "lead" THEN [lead EXCEPT ![r] = next] ELSE lead
          /\ nm' = IF kind = "name" THEN [nm EXCEPT ![r] = next] ELSE nm
    /\ UNCHANGED <<tab, view, vpath, vfrom, pane, twins, flights, reduce, gen>>

\* The move settles (nsh puts back what it lifted); the lead is keyed again
\* (a view with no flight does the same at once, `life`'s timer).
Settle(r, kind) ==
    /\ (IF kind = "lead" THEN lead[r] ELSE nm[r]).st = "flying"
    /\ LET e == IF kind = "lead" THEN lead[r] ELSE nm[r]
           next == IF kind = "lead" THEN [e EXCEPT !.st = "rest", !.key = Lk(r, vpath[r])]
                                    ELSE [e EXCEPT !.st = "rest"]
       IN /\ lead' = IF kind = "lead" THEN [lead EXCEPT ![r] = next] ELSE lead
          /\ nm' = IF kind = "name" THEN [nm EXCEPT ![r] = next] ELSE nm
    /\ flights' = {f \in flights : ~(f.repo = r /\ f.kind = kind)}
    /\ UNCHANGED <<tab, view, vpath, vfrom, pane, twins, reduce, gen>>

Next ==
    \/ \E r \in Repos, p \in Paths : OpenFromRow(r, p) \/ OpenFromInsights(r, p)
    \/ \E r \in Repos : OpenInsights(r) \/ CloseInsights(r) \/ OpenWholeDiff(r) \/ OpenFile(r) \/ LeaveFile(r) \/ CloseDiff(r) \/ Relayout(r)
    \/ \E r \in Repos, q \in Paths : SwitchFile(r, q)
    \/ \E s \in Repos : ShowTab(s)
    \/ ToggleReduce
    \/ \E r \in Repos, k \in {"lead", "name"} : NextFrame(r, k) \/ Settle(r, k)

Spec == Init /\ [][Next]_vars
    /\ \A r \in Repos, k \in {"lead", "name"} : WF_vars(NextFrame(r, k)) /\ WF_vars(Settle(r, k))

\* ---- what must hold ----------------------------------------------------------

TypeOK ==
    /\ tab \in Repos
    /\ view \in [Repos -> {"history", "diff", "file", "insights"}]
    /\ gen \in 0..MaxPanes
    /\ reduce \in BOOLEAN

\* At most one move per view.
OneFlightPerElement ==
    \A f, g \in flights : (f.repo = g.repo /\ f.kind = g.kind) => f = g

\* A move starts from the frame its source rests at: never from a view that
\* was moving (its layout frame is its target) or only just made.
StartsAtRest == \A f \in flights : f.from = "rest"

\* R1: between views, never within the pane that stays.
NoFlightWithinPane == \A f \in flights : f.via

\* R2: never from another repository's view.
NoFlightAcrossRepos == \A f \in flights : f.srcrepo = f.repo

\* R5: none starts under reduced motion.
NoFlightUnderReduce == \A f \in flights : ~f.reduce

\* T10: Back from a diff does not fly to the row.
NoReverseToRow == \A f \in flights : f.kind /= "twin"

\* A view that is lifted is one that moves: a move runs only for the header
\* view it was made for, between its first frame and its settling. One that
\* is released, snapped by a layout or settled takes its lifts with it
\* (shared_released and settle_shared put back what was lifted).
NothingLiftedAtRest ==
    \A f \in flights :
        \/ f.kind = "twin"
        \/ LET e == IF f.kind = "lead" THEN lead[f.repo] ELSE nm[f.repo]
           IN e.pane = f.dstpane /\ e.st \in {"fresh", "flying"}

\* Every move ends (weak fairness of `Settle`).
Quiesces == <>[](flights = {})
====
