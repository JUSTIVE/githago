---- MODULE DiffFull ----
\* The file view's Full (docs/design/file-display.md §2.4, §3.3): the diff
\* is read with the whole file as context while the History lens shows Full
\* (`Store::reads_whole_file`), without changing the saved context.
\* `Store::follow_diff`'s computed `args` folds that in; its effect reads
\* the patch again whenever the source, the args or the snapshot change;
\* a read landing is applied only if `still_asked` (the source and the
\* args it was asked with are the ones now). The middle shows one patch:
\* the file view's History body, or after Back the diff panel's.
\*
\* Promises:
\*  - ShapeSettles: once no read is in flight, the patch shown has the
\*    context now asked: the whole file in Full, hunks in the diff panel
\*    and in Diff (a Full patch never stays in the diff panel after Back,
\*    a hunk patch never stays under Full).
\*  - Settles: once no read is in flight, the patch shown is the source
\*    now, with the context now, as the disk is now (or a failure).
\*
\* The effect runs in the same turn as the change that moves it; a read
\* is async and lands in any order, or fails.
\*
\* SourceOnly (mutation): `still_asked` compares the source only.
EXTENDS Integers, FiniteSets

CONSTANTS SourceOnly, MaxSteps, MaxWv

Sources == {"a", "b"}
Ctx == {"hunk", "whole"}
Failed == <<"failed", "failed", 0>>

VARIABLES
    open,   \* the file view is open on the History lens (FALSE: the diff panel)
    mode,   \* Settings::file_display
    src,    \* Store.diff
    wv,     \* Store.snapshot's version
    patch,  \* Store.patch: <<source, context, version>>, or Failed
    reads,  \* reads in flight: <<source, context, version>>
    steps

vars == <<open, mode, src, wv, patch, reads, steps>>

\* follow_diff's `args`: Context::WholeFile while reads_whole_file.
ArgsOf(o, m) == IF o /\ m = "Full" THEN "whole" ELSE "hunk"
Args == ArgsOf(open, mode)

\* The effect after a change to (open', mode', src', wv'): it reruns when
\* the source, the args' value (a computed: equal args do not notify) or
\* the snapshot changed.
Effect(o, m, s, w) ==
    IF s /= src \/ ArgsOf(o, m) /= Args \/ w /= wv
      THEN reads' = reads \cup {<<s, ArgsOf(o, m), w>>}
      ELSE UNCHANGED reads

Limit == steps < MaxSteps

Init ==
    /\ open = FALSE /\ mode \in {"Diff", "Full"} /\ src = "a" /\ wv = 0
    /\ patch = <<"a", "hunk", 0>> /\ reads = {} /\ steps = 0

\* Store::open_file from the diff panel (History lens) / Back (close_file).
ToggleOpen ==
    /\ Limit
    /\ open' = ~open /\ Effect(~open, mode, src, wv)
    /\ steps' = steps + 1 /\ UNCHANGED <<mode, src, wv, patch>>

\* Diff / Full / File (Store::set_file_display), from anywhere.
SetMode ==
    /\ Limit
    /\ \E m \in {"Diff", "Full", "File"} :
        /\ m /= mode /\ mode' = m /\ Effect(open, m, src, wv)
    /\ steps' = steps + 1 /\ UNCHANGED <<open, src, wv, patch>>

\* Another commit in FILE HISTORY, another file (Store::open_diff).
SetSource ==
    /\ Limit
    /\ \E s \in Sources : s /= src /\ src' = s /\ Effect(open, mode, s, wv)
    /\ steps' = steps + 1 /\ UNCHANGED <<open, mode, wv, patch>>

\* A refresh applies a new snapshot (the watcher, an operation).
Refresh ==
    /\ Limit /\ wv < MaxWv
    /\ wv' = wv + 1 /\ Effect(open, mode, src, wv + 1)
    /\ steps' = steps + 1 /\ UNCHANGED <<open, mode, src, patch>>

\* follow_diff's task lands: still_asked, then the patch (or the error).
Land ==
    /\ \E r \in reads, ok \in BOOLEAN :
        /\ reads' = reads \ {r}
        /\ IF r[1] = src /\ (SourceOnly \/ r[2] = Args)
             THEN patch' = IF ok THEN r ELSE Failed
             ELSE UNCHANGED patch
    /\ UNCHANGED <<open, mode, src, wv, steps>>

Next == ToggleOpen \/ SetMode \/ SetSource \/ Refresh \/ Land

TypeOK ==
    /\ open \in BOOLEAN /\ mode \in {"Diff", "Full", "File"} /\ src \in Sources
    /\ wv \in 0..MaxWv
    /\ patch \in (Sources \X Ctx \X (0..MaxWv)) \cup {Failed}
    /\ reads \subseteq Sources \X Ctx \X (0..MaxWv)

ShapeSettles == reads = {} => patch = Failed \/ patch[2] = Args

Settles == reads = {} => patch = Failed \/ patch = <<src, Args, wv>>
====
