---- MODULE StripBottom ----
\* Where a column strip's wheel stops at the bottom of the history
\* (src/shell/history.rs, `col_resize_strip`'s `on_wheel`): it aims at
\* `(s.offset + by).clamp(0, top)`, `top` being `content - viewport` from
\* `ListScroll`, then `list.scroll_to_offset`, which nsh clamps to the list's
\* true bottom. Since 0.1.30 `content` comes from the list's
\* `on_content_size_change` (nsh 0.10) as it lays out, and the guard on
\* `rows` (0.1.29: `content` trusted only while the listed rows were as many
\* as when it was reported; else no clamp) is gone. A page loading in
\* (`load_more`) grows the rows at once; the content-size report for it comes
\* in a later event, after the layout.
\*
\* Units: a page is P steps of content, the viewport is 1 step, so the true
\* bottom with k pages is k * P - 1. Offsets are whole steps; a wheel is one
\* step up or down. The hold (`StripWheelHold`) is left out: the strip's aim
\* lands at once.
\*
\* Promises (docs/design/history-body-column-resize.md, A8f):
\*  NoShort: a strip wheel down moves the list as far as a wheel beside the
\*    strip would (none of its step is lost at the bottom).
\*  NoStuckPast: once the list has reported its size, the strip's aim
\*    (`offset`) does not stand past the true bottom (else the next wheel
\*    up spends its step unwinding the aim: the A8f bug).
\*
\* Mode: "code" (0.1.30: clamp to the last content-size report); "before"
\* (0.1.29: content only from scroll reports, trusted while `rows` matches);
\* "rowsClamp" (a suggested fix: `rows` kept and also set by the
\* content-size report, which also pulls `offset` back to the reported
\* bottom; so the frame between a page and its report goes unclamped, and
\* nothing is left past the bottom once it reports).
EXTENDS Integers

CONSTANTS P, MaxPages, Mode

VARIABLES
    pages,     \* pages listed (rows)
    content,   \* ListScroll.content, in pages (0: not reported yet)
    rowsAt,    \* ListScroll.rows: pages when `content` was reported (0.1.29 / "rows")
    pos,       \* where the list is
    offset,    \* ListScroll.offset: the strip's last aim, or the last report
    short,     \* ghost: a strip wheel down fell short of a wheel beside
    past       \* unused

vars == <<pages, content, rowsAt, pos, offset, short, past>>

Bottom(k) == k * P - 1
Clamp(x, lo, hi) == IF x < lo THEN lo ELSE IF x > hi THEN hi ELSE x
Max == MaxPages * P + 5  \* stands for f32::MAX: beyond any bottom

Top ==
    CASE Mode = "code" -> IF content > 0 THEN Bottom(content) ELSE Max
      [] OTHER -> IF content > 0 /\ rowsAt = pages THEN Bottom(content) ELSE Max

\* Store::load_more's page lands: more rows, no report yet.
LoadPage ==
    /\ pages < MaxPages
    /\ pages' = pages + 1
    /\ UNCHANGED <<content, rowsAt, pos, offset, short, past>>

\* The list's on_content_size_change (0.1.30; "rowsClamp" also records
\* `rows` and pulls `offset` back to the bottom).
SizeReport ==
    /\ Mode # "before"
    /\ content # pages
    /\ content' = pages
    /\ rowsAt' = IF Mode = "rowsClamp" THEN pages ELSE rowsAt
    /\ offset' = IF Mode = "rowsClamp" THEN Clamp(offset, 0, Bottom(pages)) ELSE offset
    /\ UNCHANGED <<pages, pos, short, past>>

\* The list's on_scroll after a move beside the strip (content, viewport,
\* rows taken; the offset reported).
Beside(d) ==
    /\ pos' = Clamp(pos + d, 0, Bottom(pages))
    /\ offset' = pos'
    /\ content' = pages
    /\ rowsAt' = pages
    /\ UNCHANGED <<pages, short, past>>

\* col_resize_strip's on_wheel: aim from `offset`, clamp to `top`,
\* scroll_to_offset (nsh clamps the list itself); then the list's on_scroll
\* report, which takes content and rows but, holding, keeps `offset` (the
\* aim; "rowsClamp" pulls it back to the reported bottom).
Strip(d) ==
    /\ LET aim == Clamp(offset + d, 0, Top)
           beside == Clamp(pos + d, 0, Bottom(pages))
       IN /\ pos' = Clamp(aim, 0, Bottom(pages))
          /\ offset' = IF Mode = "rowsClamp" THEN Clamp(aim, 0, Bottom(pages)) ELSE aim
          /\ short' = (short \/ (d > 0 /\ pos' < beside))
    /\ content' = pages
    /\ rowsAt' = pages
    /\ UNCHANGED <<pages, past>>

\* The strips can take a wheel only once the list is laid out: by then
\* 0.1.30 has its first content-size report; 0.1.29 has nothing until the
\* list first scrolls.
Init ==
    /\ pages = 1
    /\ content = IF Mode = "before" THEN 0 ELSE 1
    /\ rowsAt = IF Mode = "rowsClamp" THEN 1 ELSE 0
    /\ pos = 0 /\ offset = 0 /\ short = FALSE /\ past = FALSE

Next ==
    \/ LoadPage \/ SizeReport
    \/ \E d \in {1, 2 * P} : Strip(d) \/ Beside(d)
    \/ Strip(-1) \/ Beside(-1)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ pages \in 1..MaxPages /\ content \in 0..MaxPages /\ rowsAt \in 0..MaxPages
    /\ pos \in 0..Bottom(MaxPages) /\ offset \in 0..Max

NoShort == ~short
NoStuckPast == content = pages => offset <= Bottom(pages)
====
