---- MODULE SidebarFocusWalk ----
\* The keyboard in a virtualised sidebar list (docs/design/perf-pass.md,
\* section 7; src/shell/sidebar.rs `focus_key`, `focus_when_made`,
\* `Walk::go`, `with_menu`'s Tab, `local_rows`' RowFocus effect).
\*
\* A list of N rows (LOCAL, REMOTE or TAGS) has a window of W rows made
\* (`virtual_list`); the rest have no element. A focus request for row k
\* (Tab or Shift+Tab on a row: `Walk::go`; a Delete's or Rename's
\* `RowFocus` through `after_answer`; a header's Tab into the list)
\* focuses the row at once when it is made (`refs.get(key)`), else calls
\* `scroll_to_index` and starts a poll chain (`focus_when_made`): a 16 ms
\* timer that focuses the row once it is made, retries up to MaxTries
\* times (the code's cap, in frames; it also stops when the section is
\* folded), and then focuses the section's header.
\*
\* The promise (NoSteal): a focus move asked earlier never lands after the
\* keyboard has moved since (a newer request, a click elsewhere): the
\* keyboard is where the user last put it.
\*
\* Guarded = FALSE is the code before the fix (SidebarFocusWalkAsWritten.cfg:
\* must exit 12). Guarded = TRUE (SidebarFocusWalk.cfg) is the code now: a
\* request that has to scroll first puts the keyboard on the section's
\* header (a stable element: the scroll may take the focused row's cell
\* away) and the chain waits there; the header losing the focus (a click,
\* the filter, Tab out, another section) and every newer request bump
\* `FOCUS_ASKED`, which ends the chain.
EXTENDS Integers, FiniteSets

CONSTANTS N, W, MaxTries, MaxActs, Guarded

Rows == 1..N
Header == 0
Other == -1          \* the keyboard elsewhere (the history, the filter, another section)
Places == Rows \cup {Header, Other}

VARIABLES
    focus,     \* where the keyboard is
    lo,        \* the first made row: rows lo..lo+W-1 are made
    pin,       \* scroll_to_index's target not laid out yet (0: none)
    chains,    \* pending focus_when_made chains: [id, key, tries, from]
    acts,      \* requests and user moves so far (the bound; chain ids)
    stolen     \* a chain moved the keyboard after it had moved since the request

vars == <<focus, lo, pin, chains, acts, stolen>>

Made(k) == k >= lo /\ k <= lo + W - 1
Los == 1..(N - W + 1)
Centre(k) == IF k - (W \div 2) < 1 THEN 1
             ELSE IF k - (W \div 2) > N - W + 1 THEN N - W + 1
             ELSE k - (W \div 2)

Chain == [id: 1..MaxActs, key: Rows, tries: 0..MaxTries, from: Places]

TypeOK ==
    /\ focus \in Places
    /\ lo \in Los
    /\ pin \in 0..N
    /\ chains \subseteq Chain
    /\ acts \in 0..MaxActs
    /\ stolen \in BOOLEAN

Init ==
    /\ focus = Other
    /\ lo = 1
    /\ pin = 0
    /\ chains = {}
    /\ acts = 0
    /\ stolen = FALSE

\* focus_key(k): the row's element when made, else scroll_to_index and a
\* focus_when_made chain.
Request(k) ==
    /\ acts < MaxActs
    /\ acts' = acts + 1
    /\ IF Made(k)
         THEN /\ focus' = k
              /\ chains' = IF Guarded THEN {} ELSE chains
              /\ UNCHANGED pin
         ELSE /\ pin' = k
              /\ focus' = IF Guarded THEN Header ELSE focus
              /\ chains' = (IF Guarded THEN {} ELSE chains)
                     \cup {[id |-> acts + 1, key |-> k, tries |-> 0,
                            from |-> IF Guarded THEN Header ELSE focus]}
    /\ UNCHANGED <<lo, stolen>>

\* with_menu's on_key_down: Tab on a made row that has the keyboard
\* (captured while i + 1 < n), Shift+Tab (while i > 0): Walk::go(i +- 1).
Tab ==
    /\ focus \in Rows
    /\ \E k \in {focus - 1, focus + 1} \cap Rows : Request(k)

\* local_rows' effect on store.focus().row after a Delete or Rename, or a
\* header's HeaderTabs going into the list: a request from wherever the
\* keyboard is.
Asked ==
    \E k \in Rows : Request(k)

\* The user puts the keyboard elsewhere: a click on another row or pane,
\* Tab out of the list at its end, the filter field.
Click ==
    /\ acts < MaxActs
    /\ acts' = acts + 1
    /\ \E p \in Places \ {focus} :
         /\ focus' = p
         \* a click on a row is on a made row
         /\ p \in Rows => Made(p)
    \* the header (or the row) losing the focus bumps FOCUS_ASKED
    /\ chains' = IF Guarded THEN {} ELSE chains
    /\ UNCHANGED <<lo, pin, stolen>>

\* The list lays out the pinned index (scroll_to_index's next layout).
Layout ==
    /\ pin /= 0
    /\ lo' = Centre(pin)
    /\ pin' = 0
    /\ UNCHANGED <<focus, chains, acts, stolen>>

\* The user scrolls the list with the wheel (the pin is let go). The
\* focused row's cell is kept by the list (nsh core/list.rs `kept`), so the
\* focus does not move.
Wheel ==
    /\ \E l \in Los \ {lo} : lo' = l
    /\ pin' = 0
    /\ UNCHANGED <<focus, chains, acts, stolen>>

\* focus_when_made's 16 ms timer for chain c.
Poll(c) ==
    /\ chains' = IF Made(c.key) \/ c.tries = MaxTries
                   THEN chains \ {c}
                   ELSE (chains \ {c}) \cup {[c EXCEPT !.tries = c.tries + 1]}
    /\ LET target == IF Made(c.key) THEN c.key
                     ELSE IF c.tries = MaxTries THEN Header
                     ELSE focus
           applies == ~Guarded \/ focus = c.from
       IN /\ focus' = IF applies THEN target ELSE focus
          /\ stolen' = (stolen \/ (applies /\ target /= focus /\ focus /= c.from))
    /\ UNCHANGED <<lo, pin, acts>>

Next ==
    \/ Tab
    \/ Asked
    \/ Click
    \/ Layout
    \/ Wheel
    \/ \E c \in chains : Poll(c)

Spec == Init /\ [][Next]_vars

NoSteal == ~stolen

====
