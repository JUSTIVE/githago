---- MODULE FileText ----
\* The file view's File display (docs/design/file-display.md): the text of
\* the open file at the selected commit (the work tree's for the work in
\* progress), read off the engine thread by `Store::follow_text` /
\* `Store::read_text`, forgotten by `Inspect::reset_text` when another file
\* is shown (`Store::open_file`, `Store::switch_file`), and drawn by
\* `file_view::file_body`, whose `dynamic` builds the code view again on
\* every change of `Inspect.text` (an equality signal since the fix:
\* `KeepSame = TRUE`, FileText.cfg; `SignalEquals::Never` was the
\* FileTextAsWritten*.cfg runs). A rebuild on a changed text carries the top
\* line over (`keep_line`, noted by `read_text` as a changed work-tree text
\* lands, or by a display switch) but not the pixel offset; the model has
\* no variable for the line, so that is checked by
\* tests/file_display.rs, not here. A text of another version than the one
\* asked last (`Inspect.text_of`) is not drawn: the body shows loading.
\*
\* Promises:
\*  - OwnFile: the File body never shows another file's text under this
\*    file's header (design §5.1 keeps "the text already shown" while a
\*    new read is in flight; that is this file's text at another commit,
\*    never another file's).
\*  - Settles: with File shown and no current read in flight, the text is
\*    the open file at the selected commit (the work tree as it is now for
\*    the work in progress), or the read failed.
\*  - KeepsPlace: while File stays shown on the same text, the code view is
\*    not built again (the user's scroll is not thrown away) by something
\*    the user did not do to the file view: a page of FILE HISTORY landing,
\*    a re-read of the list.
\*
\* `follow_text`'s effect runs in the same turn as the change that moves
\* it (nsh effects run before the next event), so each user step and each
\* landing re-runs it atomically. A read is an async step that lands later
\* (any order), successfully or with git's error.
\*
\* Constants:
\*  ResetBumps: `reset_text` also bumps `text_read`, so a read of the file
\*    shown before is dropped when it lands (a suggested fix; FALSE is the
\*    code).
\*  KeepSame: writing the text the body already shows does not notify (a
\*    suggested fix: `signal` with PartialEq, or skip the write; FALSE is
\*    the code).
\*  NoGen: mutation: a read lands whatever its number.
EXTENDS Integers, FiniteSets

CONSTANTS ResetBumps, KeepSame, NoGen, MaxSteps, MaxWv

None == "none"
Files == {"f", "g"}
Revs == {"r1", "r2"}
Wip == "wip"
Rows == Revs \cup {Wip}

\* What a read of (rev, path) gives with the work tree at version w.
Content(rev, path, w) == <<rev, path, IF rev = Wip THEN w ELSE 0>>
Contents == {Content(r, p, w) : r \in Rows, p \in Files, w \in 0..MaxWv}

Texts == [k : {"Loading", "Failed"}, c : {None}] \cup [k : {"Ready"}, c : Contents]
Loading == [k |-> "Loading", c |-> None]
Failed == [k |-> "Failed", c |-> None]
Ready(c) == [k |-> "Ready", c |-> c]

VARIABLES
    open,     \* Inspect.open's path, or None
    lens,     \* FileOpen.lens: "H" (History) or "B" (Blame)
    disp,     \* Settings::file_display
    sel,      \* Inspect::selected(): the FILE HISTORY row
    wv,       \* the work tree's version (Store.snapshot)
    gen,      \* Inspect.text_read
    tkey,     \* Inspect.text_key: <<rev, path>> or None
    cache,    \* Inspect.texts: the <<rev, path>> read (commits only)
    text,     \* Inspect.text
    reads,    \* reads in flight: <<number, content read>>
    scrolled, \* the user scrolled the code view now shown
    lost,     \* KeepsPlace broken: the code view was built again on the same text
    steps

vars == <<open, lens, disp, sel, wv, gen, tkey, cache, text, reads, scrolled, lost, steps>>

FileShownOf(s) == s.open /= None /\ s.lens = "H" /\ s.disp = "File"
FileShown == open /= None /\ lens = "H" /\ disp = "File"

\* The store's state as one record, for the effect to run on.
Now == [open |-> open, lens |-> lens, disp |-> disp, sel |-> sel, wv |-> wv,
        gen |-> gen, tkey |-> tkey, cache |-> cache, text |-> text, reads |-> reads,
        notified |-> FALSE]

\* A write of Inspect.text: it notifies (the body is built again) unless
\* KeepSame and it is the value already there.
SetText(s, t) ==
    [s EXCEPT !.text = t, !.notified = s.notified \/ ~(KeepSame /\ s.text = t)]

\* Inspect::reset_text (open_file, switch_file): the cache, the key, the
\* text; with ResetBumps, the read number too.
ResetText(s) ==
    LET s1 == [s EXCEPT !.cache = {}, !.tkey = None,
                        !.gen = IF ResetBumps THEN s.gen + 1 ELSE s.gen]
    IN SetText(s1, Loading)

\* Store::read_text(rev, path).
ReadText(s, rev, path) ==
    LET key == <<rev, path>>
        n == s.gen + 1
        s1 == [s EXCEPT !.tkey = key, !.gen = n]
    IN IF rev /= Wip /\ key \in s.cache
         THEN SetText(s1, Ready(Content(rev, path, 0)))
         ELSE LET s2 == IF s.text.k = "Ready" THEN s1 ELSE SetText(s1, Loading)
              IN [s2 EXCEPT !.reads = s.reads \cup {<<n, Content(rev, path, s.wv)>>}]

\* Store::follow_text's effect: nothing unless History in File.
FollowText(s) ==
    IF FileShownOf(s) THEN ReadText(s, s.sel, s.open) ELSE s

\* Assign a record back; the File body rebuilt is noted for KeepsPlace.
Apply(s) ==
    LET rebuilt == s.notified \/ s.open /= open \/ s.lens /= lens \/ s.disp /= disp
    IN /\ open' = s.open /\ lens' = s.lens /\ disp' = s.disp /\ sel' = s.sel
       /\ wv' = s.wv /\ gen' = s.gen /\ tkey' = s.tkey /\ cache' = s.cache
       /\ text' = s.text /\ reads' = s.reads
       /\ scrolled' = (scrolled /\ ~rebuilt)
       /\ lost' = (lost \/ (FileShown /\ FileShownOf(s) /\ s.open = open /\ s.disp = disp
                            /\ s.lens = lens /\ scrolled /\ s.notified
                            /\ text.k = "Ready" /\ s.text = text))

Step(s) == Apply(s) /\ steps' = steps + 1
Limit == steps < MaxSteps

Init ==
    /\ open = None /\ lens = "H" /\ disp \in {"Diff", "File"} /\ sel = "r1" /\ wv = 0
    /\ gen = 0 /\ tkey = None /\ cache = {} /\ text = Loading /\ reads = {}
    /\ scrolled = FALSE /\ lost = FALSE /\ steps = 0

\* Store::open_file(path, lens) with another file (or none) open: reset_text,
\* the commit sought (`at`, the row once listed), then the effect.
OpenFile ==
    /\ Limit
    /\ \E p \in Files, l \in {"H", "B"}, r \in Rows :
        /\ p /= open
        /\ Step(FollowText([ResetText(Now) EXCEPT !.open = p, !.lens = l, !.sel = r]))

\* Store::switch_file(path): another file at the same commit, same lens.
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

\* History / Blame (Store::set_lens).
SetLens ==
    /\ Limit /\ open /= None
    /\ \E l \in {"H", "B"} : l /= lens /\ Step(FollowText([Now EXCEPT !.lens = l]))

\* The Diff / Full / File segments, ⌃⌘1–3, [⋯] (Store::set_file_display).
SetDisplay ==
    /\ Limit
    /\ \E d \in {"Diff", "Full", "File"} : d /= disp /\ Step(FollowText([Now EXCEPT !.disp = d]))

\* A row pressed in FILE HISTORY (select_file_commit), ↑ ↓.
SelectRow ==
    /\ Limit /\ open /= None
    /\ \E r \in Rows : r /= sel /\ Step(FollowText([Now EXCEPT !.sel = r]))

\* A page of FILE HISTORY lands (file_log_more), or the list is read again
\* (reread_file_log, retry with a list): Inspect.log is written, the
\* selected row is the same; `selected()` reads `log`, so the effect runs.
LogLands ==
    /\ Limit /\ open /= None
    /\ Step(FollowText(Now))

\* The work tree changes and a refresh applies (Store.snapshot written
\* with a new value). follow_text tracks it only while the work in
\* progress is selected and File is shown.
WorkTreeChanges ==
    /\ Limit /\ wv < MaxWv
    /\ LET s == [Now EXCEPT !.wv = wv + 1]
       IN Step(IF FileShown /\ sel = Wip THEN FollowText(s) ELSE s)

\* A read lands (read_text's task): dropped unless it is the newest; else
\* the text, cached for a commit.
Land ==
    /\ \E r \in reads, ok \in BOOLEAN :
        LET s0 == [Now EXCEPT !.reads = reads \ {r}]
            n == r[1]
            c == r[2]
        IN IF n /= gen /\ ~NoGen
             THEN Apply(s0) /\ UNCHANGED steps
             ELSE LET s1 == SetText(s0, IF ok THEN Ready(c) ELSE Failed)
                      s2 == IF ok /\ c[1] /= Wip
                              THEN [s1 EXCEPT !.cache = s1.cache \cup {<<c[1], c[2]>>}]
                              ELSE s1
                  IN Apply(s2) /\ UNCHANGED steps

\* The user scrolls the code view.
Scroll ==
    /\ FileShown /\ text.k = "Ready" /\ ~scrolled
    /\ scrolled' = TRUE
    /\ UNCHANGED <<open, lens, disp, sel, wv, gen, tkey, cache, text, reads, lost, steps>>

Next == OpenFile \/ SwitchFile \/ CloseFile \/ SetLens \/ SetDisplay \/ SelectRow
        \/ LogLands \/ WorkTreeChanges \/ Land \/ Scroll

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ open \in Files \cup {None}
    /\ lens \in {"H", "B"}
    /\ disp \in {"Diff", "Full", "File"}
    /\ sel \in Rows
    /\ wv \in 0..MaxWv
    /\ gen \in Nat
    /\ tkey \in (Rows \X Files) \cup {None}
    /\ cache \subseteq Revs \X Files
    /\ text \in Texts
    /\ reads \subseteq (Nat \X Contents)
    /\ scrolled \in BOOLEAN /\ lost \in BOOLEAN

OwnFile == FileShown /\ text.k = "Ready" => text.c[2] = open

Settles ==
    (FileShown /\ ~\E r \in reads : r[1] = gen)
        => text.k = "Failed" \/ text = Ready(Content(sel, open, wv))

KeepsPlace == ~lost
====
