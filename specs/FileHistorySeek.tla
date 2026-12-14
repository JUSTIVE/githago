---- MODULE FileHistorySeek ----
\* FILE HISTORY opened from a commit's single-file diff
\* (docs/design/file-history-from-diff.md): the commit being read, X, is
\* selected before the list lands, and older pages are read until X is
\* listed (src/store/inspect.rs open_file, read_file_log, file_log_more,
\* select_file_commit, reread_file_log, retry_file; follow_file shows the
\* selected row's diff, and leaves the middle alone while nothing listed
\* is selected).
\*
\* The file's log has Pages pages; X is on page xpos (0: never listed, a
\* merge's first-parent diff or a rename --follow misses). Y is another
\* commit on page 1, the newest is "First" (X itself when xpos = 1). One
\* read at a time: every read start calls restart(log_stop), which stops
\* the one in flight (its landing is then dropped), so one slot `inflight`
\* models it exactly.
\*
\* Mutation = "none" is the code. "errKeepsSeeking": read_file_log's Err
\* landing with a list shown leaves `seeking` as it was (the code before
\* review round 2): must fail FileHistoryBlameAt's BlameNotStuck
\* (FileHistoryBlameAtStuck.cfg). "onePage": file_log_more's landing does
\* not page on (seeking ends after one page more): must fail
\* (FileHistorySeekOnePage.cfg).
EXTENDS Integers

CONSTANTS Pages, MaxRereads, MaxRetries, MaxFails, Mutation

None == "none"
FirstId == IF xpos = 1 THEN "X" ELSE "First"

VARIABLES
    log,      \* Inspect.log: Loading (-1), Failed (0) or the pages shown (1..Pages)
    more,     \* Inspect.more
    at,       \* Inspect.at: None, "X", "Y", "First"
    seeking,  \* Inspect.seeking
    paging,   \* Inspect.paging
    inflight, \* the read in flight: "none", "read" (read_file_log), "page"
    ask,      \* the pages it asks for
    note,     \* Inspect.note is Some (a read failed, the list kept)
    picked,   \* the user selected a row
    fails, rereads, retries,
    xpos      \* X's page in the file's log, 0..Pages (0: not in it); fixed

vars == <<xpos, log, more, at, seeking, paging, inflight, ask, note, picked, fails, rereads, retries>>

Loading == -1
Failed == 0
Ready == log > 0
Listed(n, c) == CASE c = "X" -> xpos /= 0 /\ xpos <= n
                  [] c = None -> FALSE
                  [] OTHER -> TRUE

\* open_file from DiffSource::Commit { id: X, path: Some }: at = X,
\* seeking = true, the first page asked.
Init ==
    /\ xpos \in 0..Pages
    /\ log = Loading /\ more = FALSE /\ at = "X" /\ seeking = TRUE
    /\ paging = FALSE /\ inflight = "read" /\ ask = 1 /\ note = FALSE
    /\ picked = FALSE /\ fails = 0 /\ rereads = 0 /\ retries = 0

\* file_log_more's start: `more` and not paging, a list shown.
StartPage(n) ==
    /\ inflight' = "page" /\ ask' = n + 1 /\ paging' = TRUE

\* read_file_log's landing, Ok: keep / seeking / given_up as written.
LandReadOk ==
    /\ inflight = "read"
    /\ LET n == ask
           m == n < Pages
           keep == Listed(n, at)
           seekOn == ~keep /\ m /\ seeking
           givenUp == ~keep /\ ~seekOn /\ seeking
       IN /\ log' = n /\ more' = m /\ note' = FALSE
          /\ at' = IF ~keep /\ ~seekOn /\ ~givenUp THEN FirstId ELSE at
          /\ IF seekOn
               THEN StartPage(n) /\ UNCHANGED seeking
               ELSE /\ seeking' = FALSE /\ inflight' = "none"
                    /\ UNCHANGED <<ask, paging>>
    /\ UNCHANGED <<picked, fails, rereads, retries>>

\* read_file_log's landing, Err. A list shown stays, the error in the
\* note, the first row selected if nothing is, and `seeking` is cleared
\* (the Blame arm of follow_file waits on it: specs/FileHistoryBlameAt.tla,
\* FileHistoryBlameAtStuck.cfg). Else Load::Failed; given_up keeps `at`, else at = first_of
\* (None: no list); seeking = false.
LandReadErr ==
    /\ inflight = "read" /\ fails < MaxFails
    /\ fails' = fails + 1 /\ inflight' = "none"
    /\ IF Ready
         THEN /\ note' = TRUE
              /\ at' = IF at = None THEN FirstId ELSE at
              /\ seeking' = IF Mutation = "errKeepsSeeking" THEN seeking ELSE FALSE
              /\ UNCHANGED <<log, more>>
         ELSE /\ log' = Failed /\ more' = FALSE /\ note' = FALSE
              /\ at' = IF seeking THEN at ELSE None
              /\ seeking' = FALSE
    /\ UNCHANGED <<paging, ask, picked, rereads, retries>>

\* file_log_more's landing, Ok (the list is still the one it asked of:
\* any other read would have stopped it). Pages on while seeking and X
\* is not listed.
LandPageOk ==
    /\ inflight = "page"
    /\ LET n == ask
           m == n < Pages
           listed == at = None \/ Listed(n, at)
       IN /\ log' = n /\ more' = m
          /\ IF seeking /\ ~listed /\ m /\ Mutation /= "onePage"
               THEN StartPage(n) /\ UNCHANGED seeking
               ELSE /\ inflight' = "none" /\ paging' = FALSE
                    /\ seeking' = IF seeking THEN FALSE ELSE seeking
                    /\ UNCHANGED ask
    /\ UNCHANGED <<at, note, picked, fails, rereads, retries>>

\* file_log_more's landing, Err: paging and seeking end, more = false,
\* the note.
LandPageErr ==
    /\ inflight = "page" /\ fails < MaxFails
    /\ fails' = fails + 1 /\ inflight' = "none" /\ paging' = FALSE
    /\ seeking' = FALSE /\ more' = FALSE /\ note' = TRUE
    /\ UNCHANGED <<log, at, ask, picked, rereads, retries>>

\* FILE HISTORY scrolled near its end: file_log_more.
UserMore ==
    /\ Ready /\ more /\ ~paging
    /\ StartPage(log)
    /\ UNCHANGED <<log, more, at, seeking, note, picked, fails, rereads, retries>>

\* The user selects another row (select_file_commit).
Pick ==
    /\ Ready /\ at /= "Y"
    /\ at' = "Y" /\ picked' = TRUE
    /\ UNCHANGED <<log, more, seeking, paging, inflight, ask, note, fails, rereads, retries>>

\* The watcher's read applied, HEAD or the file's change moved:
\* reread_file_log -> read_file_log(true), as many pages as shown.
Reread ==
    /\ rereads < MaxRereads
    /\ rereads' = rereads + 1
    /\ inflight' = "read" /\ paging' = FALSE
    /\ ask' = IF Ready THEN log ELSE 1
    /\ UNCHANGED <<log, more, at, seeking, note, picked, fails, retries>>

\* Try again (retry_file): read_file_log(shown).
Retry ==
    /\ retries < MaxRetries /\ (log = Failed \/ note)
    /\ retries' = retries + 1 /\ note' = FALSE
    /\ inflight' = "read" /\ paging' = FALSE
    /\ ask' = IF Ready THEN log ELSE 1
    /\ UNCHANGED <<log, more, at, seeking, picked, fails, rereads>>

Next ==
    \/ LandReadOk \/ LandReadErr \/ LandPageOk \/ LandPageErr
    \/ UserMore \/ Pick \/ Reread \/ Retry

NextX == Next /\ UNCHANGED xpos

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ log \in -1..Pages
    /\ more \in BOOLEAN /\ seeking \in BOOLEAN /\ paging \in BOOLEAN
    /\ at \in {None, "X", "Y", "First"}
    /\ inflight \in {"none", "read", "page"} /\ ask \in 1..Pages
    /\ note \in BOOLEAN /\ picked \in BOOLEAN

Quiet == inflight = "none"

\* The promise: opened on X, with no read failed and the user not having
\* moved, once nothing is loading X is listed and selected.
FindsIt == (Quiet /\ fails = 0 /\ ~picked /\ xpos /= 0) => (at = "X" /\ Ready /\ log >= xpos)

\* The middle stays on X until the user moves: the selection is X or
\* nothing (follow_file opens nothing for an unlisted or no selection).
StaysOnIt == ~picked => at \in {"X", None}

\* In the Blame lens: file_view.rs's header says "At <at>" when no listed
\* row is selected (the commit the view is on). follow_file reads the blame
\* at the selected row's commit; with no listed row selected,
\* Inspect::blame_target falls back to the commit the view is on (`at`),
\* not to HEAD (HEAD only when there is no `at`). This model's BlamedRev is
\* the round-1 rule (HEAD when no listed row is selected), kept to show it
\* fails (FileHistorySeekBlame.cfg); FileHistoryBlameAt.tla models the
\* code. Once nothing is loading, the commit named is the one blamed.
HeaderRev == IF at = None THEN "HEAD" ELSE at
BlamedRev == IF Ready /\ Listed(log, at) THEN at ELSE "HEAD"
BlameNamesIt == (Quiet /\ Ready) => HeaderRev = BlamedRev
====
