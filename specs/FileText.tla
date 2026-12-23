---- MODULE FileText ----
\* The file view's File display (docs/design/file-display.md): the text of
\* the open file at the selected commit (the work tree's for the work in
\* progress), read off the engine thread by `Store::follow_text` /
\* `Store::read_text`, forgotten by `Inspect::reset_text` when another file
\* is shown (`Store::open_file`, `Store::switch_file`) and by `retry_file`'s
\* clear, and drawn by `file_view::file_body`, whose `dynamic` is built again
\* when `Inspect.text` or `Inspect.text_of` changes value (both PartialEq
\* `signal`s), or as the body is made anew (another file, lens or display).
\*
\* What the body draws (`drawn`) is a variable of its own: the body is not
\* built again when only `Inspect.text_key` moves (a `Stored`, read with
\* `with`, untracked), so it can go on drawing what it drew. It draws the
\* skeleton for Loading and for a Ready text that `text_stale()` calls stale:
\*   text_stale() == of.is_some() && text_key != text_of   (Guard = "of")
\* and the code view for any other Ready text.
\*
\* Order in a round (nsh: render effects, then user effects; a signal
\* written by a user effect queues its render effects for the next pass):
\*  - a display or lens switch sets the file view's `shown` from a user
\*    effect, so `follow_text` (a user effect of the same pass) has run
\*    `read_text` before the body is built: the body sees the new key;
\*  - another file (`open` moves `path`, which the body tracks) builds the
\*    body in the render pass, before `follow_text`; `reset_text` has made
\*    the text Loading, and `read_text` then writes nothing that notifies
\*    (no cache), so building after it gives the same: the model builds once,
\*    on the state at the end of the step.
\*
\* `keep_line` (the line a step or a display switch keeps at the top): noted
\* by `read_text` when it asks another key and `top()` reads a line (a code
\* view, or the Diff/Full view still shown during a switch to File), by a
\* work-tree landing that changes the text, and by `set_file_display`
\* (replaced: None unless the History lens shows a view with a line); taken
\* by the code view only (`at()` in the code-view arm), and by the Diff/Full
\* body as it is built. The model keeps whether a line is noted (`keep`)
\* and, as a ghost, whether the next code view owes the user one (`owed`).
\*
\* Promises:
\*  - OwnFile: the File body never draws another file's text under this
\*    file's header (design §5.1 keeps "the text already shown" while a new
\*    read is in flight; that is this file's text at another commit, never
\*    another file's).
\*  - Settles: with File shown on a selected row and no current read in
\*    flight, Inspect.text is the open file at that row (the work tree as it
\*    is now for the work in progress), or the read failed.
\*  - Shows: the same for what the body draws: once no current read is in
\*    flight, File draws that text (or the failure), not the skeleton.
\*  - KeepsPlace: while File stays shown, the code view is not built again
\*    on the same text (the user's scroll is not thrown away) by something
\*    the user did not do to it: a page of FILE HISTORY landing, a re-read
\*    of the list, a refresh, a read landing with the text already drawn.
\*    Checked for every step, the user's own included.
\*  - KeepsLine: a line noted for the next code view (a step through FILE
\*    HISTORY, a display switch, a save) is still noted when that code view
\*    is built: nothing but a code view (or the Diff/Full body it was noted
\*    for, or another file) takes it.
\*
\* Constants:
\*  Guard: the body's stale check. "of" (the code): `of.is_some() && k !=
\*    of`; "key" (the round before): `k.is_some() && k != of`; "none"
\*    (0.1.43: no `text_of`, every Ready text drawn).
\*  KeepSame: writing the text the body already shows does not notify
\*    (TRUE: `signal`, the code; FALSE: 0.1.43's `SignalEquals::Never`).
\*  KeyWakes: a body showing the skeleton is built again when text_key
\*    moves (TRUE: the code since 0.1.45, `Inspect.text_asked` tracked
\*    in the stale arm; FALSE: 0.1.44).
\*  TakeAny: mutation: every build of the body takes `keep_line`.
\*  NoGen: mutation: a read lands whatever its number.
EXTENDS Integers, FiniteSets

CONSTANTS Guard, KeepSame, KeyWakes, TakeAny, NoGen, MaxSteps, MaxWv

None == "none"
Files == {"f", "g"}
Revs == {"r1", "r2"}
Wip == "wip"
Rows == Revs \cup {Wip}
Keys == Rows \X Files
NoKey == <<>>   \* text_key / text_of None (a tuple, to compare with keys)

\* What a read of (rev, path) gives with the work tree at version w.
Content(rev, path, w) == <<rev, path, IF rev = Wip THEN w ELSE 0>>
Contents == {Content(r, p, w) : r \in Rows, p \in Files, w \in 0..MaxWv}

Texts == [k : {"Loading", "Failed"}, c : {None}] \cup [k : {"Ready"}, c : Contents]
Loading == [k |-> "Loading", c |-> None]
Failed == [k |-> "Failed", c |-> None]
Ready(c) == [k |-> "Ready", c |-> c]

\* What the File body draws: nothing (not shown), the skeleton, the
\* failure, or a code view of a text.
Drawn == [k : {"nothing", "skeleton", "failure"}, c : {None}] \cup [k : {"code"}, c : Contents]
Nothing == [k |-> "nothing", c |-> None]
Skeleton == [k |-> "skeleton", c |-> None]
Failure == [k |-> "failure", c |-> None]
Code(c) == [k |-> "code", c |-> c]

VARIABLES
    open,     \* Inspect.open's path, or None
    lens,     \* FileOpen.lens: "H" (History) or "B" (Blame)
    disp,     \* Settings::file_display
    sel,      \* Inspect::selected() (or `at` while the list is read): the row, or None
    wv,       \* the work tree's version (Store.snapshot)
    gen,      \* Inspect.text_read
    tkey,     \* Inspect.text_key: <<rev, path>> or NoKey
    tof,      \* Inspect.text_of: <<rev, path>> or NoKey
    cache,    \* Inspect.texts: the <<rev, path>> read (commits only)
    text,     \* Inspect.text
    reads,    \* reads in flight: <<number, content read>>
    drawn,    \* what file_body's dynamic drew last
    keep,     \* Inspect.keep_line is Some
    owed,     \* ghost: a line was noted for the next code view
    scrolled, \* the user scrolled the code view now drawn
    lost,     \* KeepsPlace broken
    lineLost, \* KeepsLine broken
    steps

vars == <<open, lens, disp, sel, wv, gen, tkey, tof, cache, text, reads, drawn,
          keep, owed, scrolled, lost, lineLost, steps>>

FileShownOf(s) == s.open /= None /\ s.lens = "H" /\ s.disp = "File"
FileShown == open /= None /\ lens = "H" /\ disp = "File"

\* `top()` reads a line now: a code view is drawn, or the History lens shows
\* Diff or Full (its view registered the probe).
TopNow == \/ FileShown /\ drawn.k = "code"
          \/ open /= None /\ lens = "H" /\ disp \in {"Diff", "Full"}

\* The store's state as one record, for the steps to run on.
Now == [open |-> open, lens |-> lens, disp |-> disp, sel |-> sel, wv |-> wv,
        gen |-> gen, tkey |-> tkey, tof |-> tof, cache |-> cache, text |-> text,
        reads |-> reads, keep |-> keep, owed |-> owed, top |-> TopNow,
        notified |-> FALSE]

\* A write of Inspect.text: it notifies unless KeepSame and equal.
SetText(s, t) ==
    [s EXCEPT !.text = t, !.notified = s.notified \/ ~(KeepSame /\ s.text = t)]

\* A write of Inspect.text_of (PartialEq; it is not there at all in 0.1.43).
SetOf(s, k) ==
    [s EXCEPT !.tof = k, !.notified = s.notified \/ (Guard /= "none" /\ s.tof /= k)]

\* Note keep_line from top(), if it reads a line.
Note(s) == IF s.top THEN [s EXCEPT !.keep = TRUE, !.owed = TRUE] ELSE s

\* Inspect::reset_text (open_file, switch_file): the cache, the key,
\* keep_line, then text_of None and text Loading in one batch. The old
\* body goes as the new file's is built, so top() reads nothing after.
ResetText(s) ==
    LET s1 == [s EXCEPT !.cache = {}, !.tkey = NoKey, !.keep = FALSE, !.owed = FALSE,
                        !.top = FALSE]
    IN SetText(SetOf(s1, NoKey), Loading)

\* Store::read_text(rev, path): text_key replaced, keep_line noted if the
\* key is another; a commit's cached text at once (text_read bumped,
\* text_of and text written); else a read numbered text_read + 1, the
\* text shown kept if Ready, else Loading.
ReadText(s, rev, path) ==
    LET key == <<rev, path>>
        n == s.gen + 1
        s0 == IF s.tkey /= key THEN Note(s) ELSE s
        s1 == [s0 EXCEPT !.tkey = key, !.gen = n]
    IN IF rev /= Wip /\ key \in s.cache
         THEN SetText(SetOf(s1, key), Ready(Content(rev, path, 0)))
         ELSE LET s2 == IF s.text.k = "Ready" THEN s1 ELSE SetText(s1, Loading)
              IN [s2 EXCEPT !.reads = s.reads \cup {<<n, Content(rev, path, s.wv)>>}]

\* Store::follow_text's effect: nothing unless History in File with a row
\* (or a commit `at`) to read.
FollowText(s) ==
    IF FileShownOf(s) /\ s.sel /= None THEN ReadText(s, s.sel, s.open) ELSE s

\* file_body: `text_stale()` by Guard.
Stale(s) ==
    CASE Guard = "of"  -> s.tof /= NoKey /\ s.tkey /= s.tof
      [] Guard = "key" -> s.tkey /= NoKey /\ s.tkey /= s.tof
      [] OTHER         -> FALSE

\* file_body's dynamic: the arm it builds.
View(s) ==
    CASE s.text.k = "Loading" -> Skeleton
      [] s.text.k = "Failed"  -> Failure
      [] Stale(s)             -> Skeleton
      [] OTHER                -> Code(s.text.c)

\* Assign a record back, building the File body if it is made anew or
\* notified. KeepsPlace is broken by any rebuild of the same code view
\* while File stays (stricter than its promise, which spares the user's
\* own steps; the code passes it as is).
Apply(s) ==
    LET made    == FileShownOf(s) /\ (~FileShown \/ s.open /= open \/ s.lens /= lens \/ s.disp /= disp)
        woken   == KeyWakes /\ drawn = Skeleton /\ s.tkey /= tkey
        rebuilt == FileShownOf(s) /\ (made \/ s.notified \/ woken)
        d       == IF ~FileShownOf(s) THEN Nothing ELSE IF rebuilt THEN View(s) ELSE drawn
        code    == rebuilt /\ d.k = "code"
    IN /\ open' = s.open /\ lens' = s.lens /\ disp' = s.disp /\ sel' = s.sel
       /\ wv' = s.wv /\ gen' = s.gen /\ tkey' = s.tkey /\ tof' = s.tof /\ cache' = s.cache
       /\ text' = s.text /\ reads' = s.reads
       /\ drawn' = d
       /\ keep' = IF code \/ (rebuilt /\ TakeAny) THEN FALSE ELSE s.keep
       /\ owed' = IF code THEN FALSE ELSE s.owed
       /\ lineLost' = (lineLost \/ (code /\ s.owed /\ ~s.keep))
       /\ scrolled' = (scrolled /\ ~rebuilt /\ FileShownOf(s))
       /\ lost' = (lost \/ (rebuilt /\ ~made /\ FileShown /\ scrolled
                            /\ drawn.k = "code" /\ d = drawn))

Step(s) == Apply(s) /\ steps' = steps + 1
Limit == steps < MaxSteps

Init ==
    /\ open = None /\ lens = "H" /\ disp \in {"Diff", "File"} /\ sel = None /\ wv = 0
    /\ gen = 0 /\ tkey = NoKey /\ tof = NoKey /\ cache = {} /\ text = Loading /\ reads = {}
    /\ drawn = Nothing /\ keep = FALSE /\ owed = FALSE
    /\ scrolled = FALSE /\ lost = FALSE /\ lineLost = FALSE /\ steps = 0

\* Store::open_file(path, lens) with another file (or none) open:
\* reset_text, `at` (a commit when opened from that commit's diff, else
\* None until the list is read), then the effect. Opened in Diff or Full,
\* the History body takes keep_line as it is built (reset already cleared it).
OpenFile ==
    /\ Limit
    /\ \E p \in Files, l \in {"H", "B"}, r \in Revs \cup {None} :
        /\ p /= open
        /\ Step(FollowText([ResetText(Now) EXCEPT !.open = p, !.lens = l, !.sel = r]))

\* Store::switch_file(path): another file at the same commit (`at` kept:
\* `selected()` gives the work in progress for the work tree, else the
\* effect reads `at`), same lens.
SwitchFile ==
    /\ Limit /\ open /= None
    /\ \E p \in Files :
        /\ p /= open
        /\ Step(FollowText([ResetText(Now) EXCEPT !.open = p]))

\* Back / Escape: close_file. The file pane goes (its effects stay with the
\* store: follow_text returns early).
CloseFile ==
    /\ Limit /\ open /= None
    /\ Step([Now EXCEPT !.open = None])

\* History / Blame (Store::set_lens). keep_line is not touched; the body is
\* built after the effect (`shown` is set by a user effect).
SetLens ==
    /\ Limit /\ open /= None
    /\ \E l \in {"H", "B"} : l /= lens /\ Step(FollowText([Now EXCEPT !.lens = l]))

\* The Diff / Full / File segments, ⌃⌘1–3, [⋯] (Store::set_file_display):
\* keep_line replaced by top() (None outside the History lens); a Diff or
\* Full body built for it takes it at once; to File, the effect runs before
\* the body is built (top() still reads the Diff/Full view).
SetDisplay ==
    /\ Limit
    /\ \E d \in {"Diff", "Full", "File"} :
        /\ d /= disp
        /\ LET hist == open /= None /\ lens = "H"
               s0 == [Now EXCEPT !.disp = d, !.keep = hist /\ TopNow, !.owed = hist /\ TopNow]
               s1 == IF hist /\ d /= "File" THEN [s0 EXCEPT !.keep = FALSE, !.owed = FALSE] ELSE s0
           IN Step(FollowText(s1))

\* A row pressed in FILE HISTORY (select_file_commit), ↑ ↓.
SelectRow ==
    /\ Limit /\ open /= None /\ sel /= None
    /\ \E r \in Rows : r /= sel /\ Step(FollowText([Now EXCEPT !.sel = r]))

\* A page of FILE HISTORY lands (file_log_more), or the list is read again
\* (reread_file_log): Inspect.log is written; `selected()` reads it, so the
\* effect runs. The first read of the list selects a row (the commit
\* sought, or the newest) when none was.
LogLands ==
    /\ Limit /\ open /= None
    /\ \E r \in (IF sel = None THEN Rows ELSE {sel}) :
        Step(FollowText([Now EXCEPT !.sel = r]))

\* Try again (retry_file): texts cleared, text_key None, `retry` bumped, so
\* the effect reads again.
Retry ==
    /\ Limit /\ open /= None
    /\ Step(FollowText([Now EXCEPT !.cache = {}, !.tkey = NoKey]))

\* The work tree changes and a refresh applies (Store.snapshot written
\* with a new value). follow_text tracks it only while the work in
\* progress is selected and File is shown.
WorkTreeChanges ==
    /\ Limit /\ wv < MaxWv
    /\ LET s == [Now EXCEPT !.wv = wv + 1]
       IN Step(IF FileShown /\ sel = Wip THEN FollowText(s) ELSE s)

\* A read lands (read_text's task): dropped unless its number is
\* text_read's; else cached for a commit, keep_line noted if the work
\* tree's text changed, then text_of and text in one batch.
Land ==
    /\ \E r \in reads, ok \in BOOLEAN :
        LET s0 == [Now EXCEPT !.reads = reads \ {r}]
            n == r[1]
            c == r[2]
            load == IF ok THEN Ready(c) ELSE Failed
        IN IF n /= gen /\ ~NoGen
             THEN Apply(s0) /\ UNCHANGED steps
             ELSE LET s1 == IF ok /\ c[1] /= Wip
                              THEN [s0 EXCEPT !.cache = s0.cache \cup {<<c[1], c[2]>>}]
                              ELSE s0
                      s2 == IF c[1] = Wip /\ s1.text /= load THEN Note(s1) ELSE s1
                      s3 == SetText(SetOf(s2, <<c[1], c[2]>>), load)
                  IN Apply(s3) /\ UNCHANGED steps

\* The user scrolls the code view.
Scroll ==
    /\ FileShown /\ drawn.k = "code" /\ ~scrolled
    /\ scrolled' = TRUE
    /\ UNCHANGED <<open, lens, disp, sel, wv, gen, tkey, tof, cache, text, reads, drawn,
                   keep, owed, lost, lineLost, steps>>

Next == OpenFile \/ SwitchFile \/ CloseFile \/ SetLens \/ SetDisplay \/ SelectRow
        \/ LogLands \/ Retry \/ WorkTreeChanges \/ Land \/ Scroll

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ open \in Files \cup {None}
    /\ lens \in {"H", "B"}
    /\ disp \in {"Diff", "Full", "File"}
    /\ sel \in Rows \cup {None}
    /\ wv \in 0..MaxWv
    /\ gen \in Nat
    /\ tkey \in Keys \cup {NoKey}
    /\ tof \in Keys \cup {NoKey}
    /\ cache \subseteq Revs \X Files
    /\ text \in Texts
    /\ reads \subseteq (Nat \X Contents)
    /\ drawn \in Drawn
    /\ keep \in BOOLEAN /\ owed \in BOOLEAN
    /\ scrolled \in BOOLEAN /\ lost \in BOOLEAN /\ lineLost \in BOOLEAN

\* What the body draws as a code view is the open file's.
OwnFile == FileShown /\ drawn.k = "code" => drawn.c[2] = open

Settled == FileShown /\ sel /= None /\ ~\E r \in reads : r[1] = gen

Settles == Settled => text.k = "Failed" \/ text = Ready(Content(sel, open, wv))

Shows == Settled => drawn = Failure \/ drawn = Code(Content(sel, open, wv))

KeepsPlace == ~lost

KeepsLine == ~lineLost
====
