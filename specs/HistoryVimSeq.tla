---------------------------- MODULE HistoryVimSeq ----------------------------
(* The history's two-key sequence `g g` (First Commit), 0.1.60.
   src/shell/keys.rs: `bind_chord` binds `g` once; its handler is
   `if take(g) { handler() } else { arm(g) }`. `arm` bumps PRESSES, sets
   PENDING = (g, n) and `set_timeout(SEQUENCE_WAIT, ..)` clears PENDING only
   if it still holds press n. A single key bound through `bind_chord` (d, u,
   G, ↓, Return, Space, the menu bar's keys) clears PENDING before its
   handler. A key no `bind_chord` binding takes (j, k, x: no binding; or a
   key bound with `on_key_with` directly) reaches none of this.

   Promise (the task's): `g g` runs First Commit exactly when the second g
   comes after a first g with no other key between and before the wait ran
   out (`SeqExact`). The weaker promise the code documents: the same, but
   only bound keys count as "between" (`SeqBound`).

   nsh runs key handlers and timers on one thread, one at a time, and a
   timer set later runs later (same SEQUENCE_WAIT): each action below is one
   handler or one timer callback; timers run in the order they were set. *)
EXTENDS Naturals, FiniteSets

CONSTANTS
    MaxKeys,       \* key presses explored
    CheckN,        \* the timer clears PENDING only if it is still its press (the PRESSES check)
    CancelOnChar   \* suggested fix: an unbound printable key clears PENDING (on_key_char while pending)

VARIABLES
    pending,   \* PENDING: 0 = None, else the press number of the waiting first g
    presses,   \* PRESSES
    timers,    \* presses whose set_timeout has not run yet (its deadline not passed)
    keys,      \* key presses so far (bound)
    gExact,    \* ghost: the first g a next g would complete under SeqExact (0: none)
    gBound,    \* ghost: the same under SeqBound
    errExact, errBound

vars == <<pending, presses, timers, keys, gExact, gBound, errExact, errBound>>

Init ==
    /\ pending = 0 /\ presses = 0 /\ timers = {} /\ keys = 0
    /\ gExact = 0 /\ gBound = 0 /\ errExact = FALSE /\ errBound = FALSE

\* the second g is due when the ghost's first g is set and its deadline has not passed
Due(g) == g # 0 /\ g \in timers

\* bind_chord, `then == first` branch: on_key_with("g") -> take(g) ? handler() : arm(g)
PressG ==
    /\ keys < MaxKeys
    /\ keys' = keys + 1
    /\ LET fire == pending # 0           \* take(first): PENDING.take() is (g, _)
           n    == presses + 1
       IN /\ IF fire
                THEN /\ pending' = 0 /\ presses' = presses /\ timers' = timers
                ELSE /\ presses' = n /\ pending' = n /\ timers' = timers \cup {n}   \* arm(g)
          /\ errExact' = (errExact \/ fire # Due(gExact))
          /\ errBound' = (errBound \/ fire # Due(gBound))
          \* the promise: a completed pair leaves nothing waiting; otherwise this g is a first
          /\ gExact' = IF Due(gExact) THEN 0 ELSE n
          /\ gBound' = IF Due(gBound) THEN 0 ELSE n

\* bind_chord, single branch (d, u, shift+g, ↓, ...): PENDING.set(None); handler()
PressBound ==
    /\ keys < MaxKeys
    /\ keys' = keys + 1
    /\ pending' = 0
    /\ gExact' = 0 /\ gBound' = 0
    /\ UNCHANGED <<presses, timers, errExact, errBound>>

\* a printable key no bind_chord binding takes (j, k, x): nothing in keys.rs
\* sees it, unless the fix binds on_key_char while a sequence waits
PressChar ==
    /\ keys < MaxKeys
    /\ keys' = keys + 1
    /\ pending' = IF CancelOnChar THEN 0 ELSE pending
    /\ gExact' = 0                     \* another key: the task's promise cancels
    /\ UNCHANGED <<gBound, presses, timers, errExact, errBound>>

\* arm's set_timeout(SEQUENCE_WAIT) callback: the oldest timer runs first
TimerRun ==
    /\ timers # {}
    /\ LET n == CHOOSE m \in timers : \A o \in timers : m <= o
       IN /\ timers' = timers \ {n}
          /\ pending' = IF CheckN THEN (IF pending = n THEN 0 ELSE pending) ELSE 0
    /\ UNCHANGED <<presses, keys, gExact, gBound, errExact, errBound>>

Next == PressG \/ PressBound \/ PressChar \/ TimerRun

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ pending \in 0..MaxKeys /\ presses \in 0..MaxKeys
    /\ timers \subseteq 1..MaxKeys /\ keys \in 0..MaxKeys
    /\ gExact \in 0..MaxKeys /\ gBound \in 0..MaxKeys
    /\ errExact \in BOOLEAN /\ errBound \in BOOLEAN

SeqExact == ~errExact
SeqBound == ~errBound
=============================================================================
