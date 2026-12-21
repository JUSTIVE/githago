---- MODULE SidebarTabFocus ----
\* The keyboard across a change of the sidebar's tab (docs/design/
\* sidebar-tabs.md, section 5 "keyboard focus" and section 6; 0.1.39,
\* src/shell/sidebar.rs `sidebar`: `show`, `within`, `focus_tab`,
\* `filter_wanted` and the Branches field's `on_layout`; src/ui/controls.rs
\* `sidebar_tabs`' `at` effect; nsh's `drop_focus`, which gives the
\* keyboard to the window's root when the view holding it is hidden).
\*
\* Two tabs, B (Branches) and W (any other: Worktrees, Stashes, GitHub).
\* Each tab has a field (only the shown tab's is laid out) and a panel
\* (hidden while another tab shows). The tab strip is always shown.
\*
\* Promises:
\* - NeverHidden: once a turn has been committed, the keyboard is never on
\*   a hidden field or panel, nor dropped to the window's root ("none"):
\*   "focus is never left on a hidden element".
\* - NoStaleFilter: ⌥⌘F's wish to put the caret in the Branches field is
\*   used only by the Branches show it caused; it never takes the keyboard
\*   after a later tab change.
\*
\* Constants:
\* - FieldHeld: `within` (the panels' focus_in / focus_out) also counts the
\*   filter row, so a show that hides the field holding the caret moves the
\*   keyboard to the chosen tab. FALSE is the code (only `panels`).
\* - Held: `show` moves the keyboard when `within` held (FALSE: the
\*   mutation with no `within` at all).
\* - SameRound: the Branches field's layout event is delivered in the
\*   commit that laid it out, before any later key. FALSE: a later key can
\*   come first (the event is queued in `Core::events` for the next turn).
\* - ClearWish: every other show clears `filter_wanted` (a fix). FALSE is
\*   the code.
\* - Batch: a second key is handled in the same turn, before the commit
\*   (two key events taken in one `deliver_events`, e.g. while the main
\*   thread was busy laying out a large repository).
EXTENDS Integers, Sequences

CONSTANTS FieldHeld, Held, SameRound, ClearWish, Batch, MaxEv

Tabs == {"B", "W"}
Field(t) == IF t = "B" THEN "fieldB" ELSE "fieldW"
Panel(t) == IF t = "B" THEN "panelB" ELSE "panelW"
Places == {"out", "none", "strip", "fieldB", "fieldW", "panelB", "panelW"}
Hidden(t) == {Field(u) : u \in Tabs \ {t}} \cup {Panel(u) : u \in Tabs \ {t}}
Counted == IF FieldHeld THEN {"fieldB", "fieldW", "panelB", "panelW"} ELSE {"panelB", "panelW"}

VARIABLES
    tab,       \* store.sidebar().tab
    focus,     \* where the keyboard is
    within,    \* `within`: set by focus_in / focus_out at the end of a round
    dirty,     \* a turn ran and its commit has not yet
    pend,      \* focus_tab was bumped: sidebar_tabs' effect focuses the chosen tab
    wish,      \* filter_wanted
    laidB,     \* the Branches field has a frame (shown at the last commit)
    evq,       \* layout events of the Branches field not yet delivered (TRUE: height > 0)
    cause,     \* what made the last tab change: "filter" (⌥⌘F) or "other"
    stolen,    \* the wish focused the field after a later tab change
    keyTurn    \* the uncommitted turn so far handled only keys (Batch)

vars == <<tab, focus, within, dirty, pend, wish, laidB, evq, cause, stolen, keyTurn>>

TypeOK ==
    /\ tab \in Tabs
    /\ focus \in Places
    /\ within \in BOOLEAN
    /\ dirty \in BOOLEAN
    /\ pend \in BOOLEAN
    /\ wish \in BOOLEAN
    /\ laidB \in BOOLEAN
    /\ evq \in Seq(BOOLEAN)
    /\ cause \in {"filter", "other"}
    /\ stolen \in BOOLEAN
    /\ keyTurn \in BOOLEAN

Init ==
    /\ tab = "B"
    /\ focus = "out"
    /\ within = FALSE
    /\ dirty = FALSE
    /\ pend = FALSE
    /\ wish = FALSE
    /\ laidB = TRUE
    /\ evq = <<>>
    /\ cause = "other"
    /\ stolen = FALSE
    /\ keyTurn = FALSE

\* The user moves the keyboard (a click, Tab): onto the history, the strip,
\* the shown field or a row of the shown panel.
Move ==
    /\ ~dirty
    /\ \E p \in {"out", "strip", Field(tab), Panel(tab)} :
        /\ p # focus
        /\ focus' = p
    /\ dirty' = TRUE
    /\ keyTurn' = FALSE
    /\ UNCHANGED <<tab, within, pend, wish, laidB, evq, cause, stolen>>

\* `show(tab)`: ⌥⌘1..⌥⌘4 (keys::bind), a press on a tab (on_change), ← / →
\* / Home / End on the strip (on_change, then refs[next].focus(), which is
\* where the keyboard already is). Reads `within` before setting the tab.
Show(t) ==
    /\ ~dirty \/ (Batch /\ keyTurn)
    /\ t # tab
    /\ tab' = t
    /\ pend' = (pend \/ (Held /\ within))
    /\ wish' = IF ClearWish THEN FALSE ELSE wish
    /\ cause' = "other"
    /\ dirty' = TRUE
    /\ keyTurn' = TRUE
    /\ UNCHANGED <<focus, within, laidB, evq, stolen>>

\* ⌥⌘F (CommandId::FilterBranches): on Branches, filter.focus(); else
\* filter_wanted = true and the tab is set (no `within` check).
FilterKey ==
    /\ ~dirty \/ (Batch /\ keyTurn)
    /\ IF tab = "B"
       THEN /\ focus' = "fieldB"
            /\ UNCHANGED <<tab, wish, cause>>
       ELSE /\ wish' = TRUE
            /\ tab' = "B"
            /\ cause' = "filter"
            /\ UNCHANGED focus
    /\ dirty' = TRUE
    /\ keyTurn' = TRUE
    /\ UNCHANGED <<within, pend, laidB, evq, stolen>>

\* The Branches field's on_layout: height > 0 and filter_wanted.replace(false)
\* focus the field.
OnLayout(shown, f, w, s) ==
    IF shown /\ w
    THEN [focus |-> "fieldB", wish |-> FALSE, stolen |-> s \/ cause # "filter"]
    ELSE [focus |-> f, wish |-> w, stolen |-> s]

\* Core::commit: the hidden views drop the keyboard to the root
\* (drop_focus), the strip's pending focus lands (its effect ran in the
\* turn; the order against the drop does not matter: both end on the strip),
\* the Branches field's frame changes, and the focus watches set `within`.
Commit ==
    /\ dirty
    /\ LET f1 == IF focus \in Hidden(tab) THEN "none" ELSE focus
           f2 == IF pend THEN "strip" ELSE f1
           nowB == (tab = "B")
           q == IF nowB # laidB THEN Append(evq, nowB) ELSE evq
       IN IF SameRound
          THEN \* the queued layout events are heard in this round
               LET r == IF q # <<>> /\ q[Len(q)] THEN OnLayout(TRUE, f2, wish, stolen)
                        ELSE [focus |-> f2, wish |-> wish, stolen |-> stolen]
                   f3 == IF r.focus \in Hidden(tab) THEN "none" ELSE r.focus
               IN /\ focus' = f3
                  /\ wish' = r.wish
                  /\ stolen' = r.stolen
                  /\ evq' = <<>>
                  /\ within' = (f3 \in Counted)
          ELSE /\ focus' = f2
               /\ evq' = q
               /\ within' = (f2 \in Counted)
               /\ UNCHANGED <<wish, stolen>>
    /\ laidB' = (tab = "B")
    /\ pend' = FALSE
    /\ dirty' = FALSE
    /\ keyTurn' = FALSE
    /\ UNCHANGED <<tab, cause>>

\* A queued layout event of the Branches field is heard in a later turn.
Deliver ==
    /\ ~SameRound
    /\ ~dirty
    /\ evq # <<>>
    /\ LET r == OnLayout(Head(evq), focus, wish, stolen)
       IN /\ focus' = r.focus
          /\ wish' = r.wish
          /\ stolen' = r.stolen
    /\ evq' = Tail(evq)
    /\ dirty' = TRUE
    /\ keyTurn' = FALSE
    /\ UNCHANGED <<tab, within, pend, laidB, cause>>

Next == Move \/ (\E t \in Tabs : Show(t)) \/ FilterKey \/ Commit \/ Deliver

Spec == Init /\ [][Next]_vars

Bound == Len(evq) <= MaxEv

\* Once committed, the keyboard is on something shown (or outside).
NeverHidden == ~dirty => focus \notin (Hidden(tab) \cup {"none"})

NoStaleFilter == ~stolen
====
