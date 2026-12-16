---- MODULE ShaIndex ----
\* The sha index a sha query scans (docs/design/search-messages-and-shas.md,
\* section 5; src/find.rs `Shas`, `Shas::ensure`, `Shas::retarget`,
\* `read_index`, `sha_hits`; src/store/search.rs `prefetch_shas`,
\* `run_search_reading`, `land`, `rerun_search`, `ref_tips`; src/store.rs
\* `refresh_focusing`'s apply calling `rerun_search`).
\*
\* The repository is one of a few states (`repo`); a change moves it to
\* any other, back to an earlier one too (a commit then a reset, a rebase
\* aborted). Each change dirties the watcher; a read of the repository
\* takes the state as it is (`LoadRead`) and is applied later
\* (`LoadApply`): `retarget` with the read's fingerprint, a prefetch while
\* the band is open, and a rerun of the query while it filters. A run
\* asks the index (`Ensure`): ready, being built (it waits), or none (it
\* builds it on its own thread). A build reads git when it runs
\* (`BuildRead`), and is kept if no `retarget` bumped the epoch since it
\* began (`BuildDone`). It can fail (`BuildFail`: not kept, its waiters
\* get the error). A run then reads the message hits live (`MsgRead`)
\* and lands, applied only if it is the newest generation (`Land`).
\* (0.1.17, docs/design/search-without-scopes.md: the text walks all read
\* over the index's own tips, so `MsgRead` stands for every one of them,
\* the message, author and path walks; a full 40-digit id found in the
\* index skips them and lands at once, `ExactLand`.)
\*
\* The promise (SettledFresh): once nothing is loading or searching, the
\* results shown were scanned from an index of the repository as it is,
\* and read its messages over that index's tips; a sha the repository holds is found,
\* and a message hit is never dropped for being missing from the index.
\*
\* Constants:
\* - FullPrint: the fingerprint tells every state apart. FALSE is
\*   `ref_tips` as written: it hashes the refs and the HEAD commit only
\*   when that commit is among the history's loaded rows; states 2 and 3
\*   differ only in a HEAD on an unlisted commit (a checkout of an older
\*   branch, or detached), so they share a fingerprint.
\* - Aba: a change may go back to an earlier state.
\* - BuildLive: the build reads git's refs live (`read_index` runs
\*   `rev-list --branches --remotes --tags HEAD`, the code). FALSE: the
\*   suggested fix, the build walks the tips of the snapshot it was
\*   asked under.
\* - EpochCheck: a build finishing after a `retarget` is not kept (the
\*   code). FALSE: mutation.
\* - KeepFailed: a failed build stays in the slot (mutation; the code
\*   removes it).
EXTENDS Naturals, FiniteSets

CONSTANTS States, MaxGen, MaxBuilds, MaxChanges, FullPrint, Aba, BuildLive, EpochCheck, KeepFailed

NoBuild == 0

VARIABLES
    repo,       \* the repository as it is
    changes,    \* changes so far (bound)
    dirty,      \* a change the watcher has not read yet
    loadRead,   \* a read in flight: the state it read; 0: none
    snap,       \* the snapshot applied (the state it read)
    open,       \* the band is open and filters (a query typed)
    shaTips,    \* Shas.tips: the fingerprint last retargeted to
    epoch,      \* Shas.epoch
    slot,       \* the slot of the band's branch scope: "none" "building" "ready" "failed"
    slotB,      \* the build in the slot
    readyVer,   \* the state the ready index holds
    builds,     \* build id -> [ep, ver (0: not read), st ("run" "ok" "err"), at]
    nb,         \* builds made
    gen,        \* Search.run.generation
    running,    \* runs in flight: [g, ph, b, idx, msg]
    shown,      \* [g, idx, msg] of the results shown; g = 0: none
    err,        \* the newest run failed (the error line shows)
    staleErr    \* a run was failed by a build that ended before it asked

vars == <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, slot, slotB, readyVer,
          builds, nb, gen, running, shown, err, staleErr>>

FP(s) == IF ~FullPrint /\ s = 3 THEN 2 ELSE s

Phases == {"ensure", "wait", "msg", "land"}
BuildIds == 1..MaxBuilds

Init ==
    /\ repo = 1 /\ changes = 0 /\ dirty = FALSE /\ loadRead = 0 /\ snap = 1
    /\ open = FALSE /\ shaTips = FP(1) /\ epoch = 0
    /\ slot = "none" /\ slotB = NoBuild /\ readyVer = 0
    /\ builds = [b \in BuildIds |-> [ep |-> 0, ver |-> 0, st |-> "none", at |-> 0]]
    /\ nb = 0 /\ gen = 0 /\ running = {} /\ shown = [g |-> 0, idx |-> 0, msg |-> 0] /\ err = FALSE /\ staleErr = FALSE

TypeOK ==
    /\ repo \in States /\ changes \in 0..MaxChanges /\ dirty \in BOOLEAN
    /\ loadRead \in {0} \cup States /\ snap \in States /\ open \in BOOLEAN
    /\ shaTips \in States /\ epoch \in Nat
    /\ slot \in {"none", "building", "ready", "failed"} /\ slotB \in {NoBuild} \cup BuildIds
    /\ readyVer \in {0} \cup States
    /\ nb \in 0..MaxBuilds /\ gen \in 0..MaxGen
    /\ \A r \in running : r.g \in 1..MaxGen /\ r.ph \in Phases
    /\ err \in BOOLEAN /\ staleErr \in BOOLEAN

\* ---- the repository and its reads (src/store.rs) ----

\* A commit, checkout, reset, fetch: in githago or a terminal.
Change ==
    /\ changes < MaxChanges
    /\ \E s \in States :
          /\ s # repo
          /\ Aba \/ s > repo
          /\ repo' = s
    /\ changes' = changes + 1 /\ dirty' = TRUE
    /\ UNCHANGED <<loadRead, snap, open, shaTips, epoch, slot, slotB, readyVer, builds, nb, gen, running, shown, err, staleErr>>

\* Store::refresh (the watcher, an operation's own read): the read takes
\* the repository as it is. One read at a time; a change meanwhile reads
\* again after it.
LoadRead ==
    /\ dirty /\ loadRead = 0
    /\ loadRead' = repo /\ dirty' = FALSE
    /\ UNCHANGED <<repo, changes, snap, open, shaTips, epoch, slot, slotB, readyVer, builds, nb, gen, running, shown, err, staleErr>>

\* A run starts (Store::run_search_reading): a new generation, the older
\* runs stopped (a stopped run is dropped here: it lands nothing).
StartRun ==
    /\ gen' = gen + 1
    /\ running' = {[g |-> gen + 1, ph |-> "ensure", b |-> NoBuild, idx |-> 0, msg |-> 0]}

\* refresh_focusing's apply: the snapshot set, then rerun_search:
\* Shas::retarget(ref_tips), a prefetch while open (the prefetch is a
\* background Ensure with no run; it is folded into a run's Ensure here,
\* since a run's Ensure does the same), and a rerun while filtering.
LoadApply ==
    /\ loadRead # 0
    \* the bound: a read is applied only while its rerun fits under MaxGen
    /\ ~open \/ gen < MaxGen
    /\ snap' = loadRead /\ loadRead' = 0
    /\ IF shaTips # FP(loadRead)
          THEN /\ shaTips' = FP(loadRead) /\ epoch' = epoch + 1
               /\ slot' = "none" /\ slotB' = NoBuild
          ELSE UNCHANGED <<shaTips, epoch, slot, slotB>>
    /\ IF open THEN StartRun ELSE UNCHANGED <<gen, running>>
    /\ UNCHANGED <<repo, changes, dirty, open, readyVer, builds, nb, shown, err, staleErr>>

\* ---- the band (src/store/search.rs) ----

\* A sha query typed (the debounce fired), or the scope or a chip changed.
Type ==
    /\ gen < MaxGen
    /\ open' = TRUE
    /\ StartRun
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, shaTips, epoch, slot, slotB, readyVer, builds, nb, shown, err, staleErr>>

\* Store::close_search.
Close ==
    /\ open
    /\ open' = FALSE /\ running' = {} /\ shown' = [g |-> 0, idx |-> 0, msg |-> 0] /\ err' = FALSE
    /\ gen < MaxGen /\ gen' = gen + 1
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, shaTips, epoch, slot, slotB, readyVer, builds, nb, staleErr>>

\* ---- the index (src/find.rs Shas) ----

\* Shas::ensure, under its lock: the ready index, a wait on the build in
\* the slot, or a new build this run makes.
Ensure(r) ==
    /\ r \in running /\ r.ph = "ensure"
    /\ \/ /\ slot = "ready"
          /\ running' = (running \ {r}) \cup {[r EXCEPT !.ph = "msg", !.idx = readyVer]}
          /\ UNCHANGED <<slot, slotB, builds, nb, err, staleErr>>
       \/ /\ slot = "failed"
          \* KeepFailed only: a kept failure is handed to every later run
          /\ running' = running \ {r}
          /\ err' = (err \/ r.g = gen) /\ staleErr' = TRUE
          /\ UNCHANGED <<slot, slotB, builds, nb>>
       \/ /\ slot = "building"
          /\ running' = (running \ {r}) \cup {[r EXCEPT !.ph = "wait", !.b = slotB]}
          /\ UNCHANGED <<slot, slotB, builds, nb, err, staleErr>>
       \/ /\ slot = "none" /\ nb < MaxBuilds
          /\ nb' = nb + 1 /\ slot' = "building" /\ slotB' = nb + 1
          /\ builds' = [builds EXCEPT ![nb + 1] = [ep |-> epoch, ver |-> 0, st |-> "run", at |-> snap]]
          /\ running' = (running \ {r}) \cup {[r EXCEPT !.ph = "wait", !.b = nb + 1]}
          /\ UNCHANGED <<err, staleErr>>
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, readyVer, gen, shown>>

\* read_index: one rev-list, git's refs as they are now (BuildLive, the
\* code) or the tips of the snapshot it was asked under (the fix).
BuildRead(b) ==
    /\ builds[b].st = "run" /\ builds[b].ver = 0
    /\ builds' = [builds EXCEPT ![b].ver = IF BuildLive THEN repo ELSE builds[b].at]
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, slot, slotB, readyVer, nb, gen, running, shown, err, staleErr>>

Kept(b) == ~EpochCheck \/ builds[b].ep = epoch

\* Shas::ensure after read_index: kept if the epoch is the one it began
\* under (and its slot is still its own), its waiters handed the result.
BuildDone(b) ==
    /\ builds[b].st = "run" /\ builds[b].ver # 0
    /\ builds' = [builds EXCEPT ![b].st = "ok"]
    /\ IF Kept(b)
          THEN /\ slot' = "ready" /\ slotB' = b /\ readyVer' = builds[b].ver
          ELSE UNCHANGED <<slot, slotB, readyVer>>
    /\ running' = {IF r.ph = "wait" /\ r.b = b THEN [r EXCEPT !.ph = "msg", !.idx = builds[b].ver] ELSE r : r \in running}
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, nb, gen, shown, err, staleErr>>

\* read_index fails (git's error): not kept (the slot emptied), its
\* waiters fail (the newest shows `Search failed`).
BuildFail(b) ==
    /\ builds[b].st = "run"
    /\ builds' = [builds EXCEPT ![b].st = "err"]
    /\ IF Kept(b)
          THEN IF KeepFailed THEN slot' = "failed" /\ slotB' = b
               ELSE slot' = "none" /\ slotB' = NoBuild
          ELSE UNCHANGED <<slot, slotB>>
    /\ running' = {r \in running : ~(r.ph = "wait" /\ r.b = b)}
    /\ err' = (err \/ \E r \in running : r.ph = "wait" /\ r.b = b /\ r.g = gen)
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, readyVer, nb, gen, shown, staleErr>>

\* The text walks (src/find.rs `walk`: message, author, path): each one
\* `rev-list --stdin` over the index's own tips (`Tips::of_scope`), so what
\* it reads is the index's state, not git as it is now.
MsgRead(r) ==
    /\ r \in running /\ r.ph = "msg"
    /\ running' = (running \ {r}) \cup {[r EXCEPT !.ph = "land", !.msg = r.idx]}
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, slot, slotB, readyVer, builds, nb, gen, shown, err, staleErr>>

\* A full id found in the index (`find::search`'s exact id): no walk runs,
\* the run lands with what the index holds.
ExactLand(r) ==
    /\ r \in running /\ r.ph = "msg"
    /\ running' = (running \ {r}) \cup {[r EXCEPT !.ph = "land", !.msg = r.idx]}
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, slot, slotB, readyVer, builds, nb, gen, shown, err, staleErr>>

\* Store::land: applied only if the newest.
Land(r) ==
    /\ r \in running /\ r.ph = "land"
    /\ running' = running \ {r}
    /\ IF r.g = gen /\ open
          THEN shown' = [g |-> r.g, idx |-> r.idx, msg |-> r.msg] /\ err' = FALSE
          ELSE UNCHANGED <<shown, err, staleErr>>
    /\ UNCHANGED <<repo, changes, dirty, loadRead, snap, open, shaTips, epoch, slot, slotB, readyVer, builds, nb, gen, staleErr>>

Next ==
    \/ Change \/ LoadRead \/ LoadApply \/ Type \/ Close
    \/ \E r \in running : Ensure(r) \/ MsgRead(r) \/ ExactLand(r) \/ Land(r)
    \/ \E b \in BuildIds : BuildRead(b) \/ BuildDone(b) \/ BuildFail(b)

Spec == Init /\ [][Next]_vars

\* Nothing loading or searching: no change unread, no read in flight, no run.
Settled == ~dirty /\ loadRead = 0 /\ running = {}

\* Once settled, the results shown (unless the newest failed) were scanned
\* from an index of the repository as it is, and read its messages as it is.
SettledFresh == (Settled /\ open /\ shown.g = gen /\ ~err) => (shown.idx = repo /\ shown.msg = repo)

\* A ready index is never of another state once settled (the next sha query
\* would scan it).
ReadyFresh == (Settled /\ slot = "ready") => readyVer = repo

\* A failed build is not kept: a later keystroke builds again rather than
\* being handed the old failure.
NoStaleError == ~staleErr
====
