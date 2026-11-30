---- MODULE LazyTabs ----
\* Tabs reopened at launch read nothing until shown (src/workspace.rs
\* `Workspace::new` / `add` / `show` / `close` / `open`, src/store.rs
\* `Store::shown`; tests/lazy_tabs.rs).
\*
\* `Workspace::add` makes a tab's Store and starts nothing. `Store::shown`
\* starts its reads (the first time: the repository and GitHub's lists;
\* after that, a read again): `Workspace::new` calls it for the tab shown
\* at launch, `show` for a tab pressed or picked (Cmd-1 ... Cmd-9, `open` of
\* a folder), `close` for the tab shown in a closed one's place. Only a
\* started tab runs git (`Run`: its loads, its operations, its background
\* fetch, which waits for the first read: specs/AutoFetch.tla).
\*
\* The promises:
\* - HiddenQuiet: a tab that has never been shown never runs git (nor gh).
\* - ShownStarted: the tab on screen has had its reads started, so it
\*   never sits at its skeletons for good.
\*
\* Lazy = TRUE, CloseStarts = TRUE is the code. Mutations, which must fail:
\* - Lazy = FALSE (LazyTabsEager.cfg): `add` reads every tab at once, the
\*   code before (exit 12 on HiddenQuiet).
\* - CloseStarts = FALSE (LazyTabsCloseNoStart.cfg): `close` shows the
\*   next tab without `Store::shown` (exit 12 on ShownStarted).
EXTENDS Naturals, FiniteSets

CONSTANTS Tabs, Reopened, Lazy, CloseStarts

None == 0

VARIABLES
    open,      \* the tabs listed (Workspace.repos)
    used,      \* tabs that were ever open (a closed tab's id is not reused)
    shown,     \* Workspace.active
    started,   \* Loads.started > 0 (a load has started), per tab
    wasShown,  \* ghost: the tab has been the shown one
    badRun     \* ghost: git ran for a tab never shown

vars == <<open, used, shown, started, wasShown, badRun>>

First == CHOOSE t \in Reopened : \A u \in Reopened : t <= u

\* Workspace::new: the reopened tabs added, the first (the saved active)
\* shown and started; with Lazy = FALSE every tab starts as it is added.
Init ==
    /\ open = Reopened /\ used = Reopened
    /\ shown = First
    /\ started = [t \in Tabs |-> t = First \/ (~Lazy /\ t \in Reopened)]
    /\ wasShown = [t \in Tabs |-> t = First]
    /\ badRun = FALSE

TypeOK ==
    /\ open \subseteq Tabs /\ used \subseteq Tabs /\ shown \in Tabs \cup {None}
    /\ started \in [Tabs -> BOOLEAN] /\ wasShown \in [Tabs -> BOOLEAN] /\ badRun \in BOOLEAN

\* Workspace::show (a tab press, Cmd-1 ... Cmd-9): Store::shown.
Show(t) ==
    /\ t \in open
    /\ shown' = t
    /\ started' = [started EXCEPT ![t] = TRUE]
    /\ wasShown' = [wasShown EXCEPT ![t] = TRUE]
    /\ UNCHANGED <<open, used, badRun>>

\* Workspace::open of a folder not open: add, then show.
Open(t) ==
    /\ t \notin used
    /\ open' = open \cup {t} /\ used' = used \cup {t}
    /\ shown' = t
    /\ started' = [started EXCEPT ![t] = TRUE]
    /\ wasShown' = [wasShown EXCEPT ![t] = TRUE]
    /\ UNCHANGED badRun

\* Workspace::close: the tab leaves; if it was shown, the one after it (or
\* before) is shown, and started (CloseStarts).
Close(t) ==
    /\ t \in open
    /\ open' = open \ {t}
    /\ IF shown = t
          THEN IF open' = {}
                  THEN /\ shown' = None /\ UNCHANGED <<started, wasShown>>
                  ELSE \E u \in open' :
                          /\ shown' = u
                          /\ wasShown' = [wasShown EXCEPT ![u] = TRUE]
                          /\ started' = IF CloseStarts THEN [started EXCEPT ![u] = TRUE] ELSE started
          ELSE UNCHANGED <<shown, started, wasShown>>
    /\ UNCHANGED <<used, badRun>>

\* A started tab runs git: a load (Store::refresh), an operation, a
\* background fetch. A closed tab's git still in flight is a run too.
Run(t) ==
    /\ started[t]
    /\ badRun' = (badRun \/ ~wasShown[t])
    /\ UNCHANGED <<open, used, shown, started, wasShown>>

Next == \E t \in Tabs : Show(t) \/ Open(t) \/ Close(t) \/ Run(t)

Spec == Init /\ [][Next]_vars

HiddenQuiet == ~badRun
ShownStarted == shown # None => started[shown]
====
