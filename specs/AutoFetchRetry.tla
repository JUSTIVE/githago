---- MODULE AutoFetchRetry ----
\* How often the background fetch runs when it keeps failing (offline, VPN
\* down, a remote that refuses): src/shell/mod.rs `auto_fetch` (a check
\* every FETCH_CHECK = 30 s), src/settings.rs `fetch_due`, src/store.rs
\* `Store::fetch_since` (the later of last_fetch and last_attempt, else the
\* tab's open time) and `Store::background_fetch` (sets `last_attempt` as
\* it starts, `last_fetch` on success).
\*
\* Time is counted in checks: one Tick is FETCH_CHECK; Every is the chosen
\* interval in checks (5 min = 10 checks; 2 keeps the model small, and any
\* Every > 1 shows the same thing). A fetch may take any number of ticks
\* and may fail.
\*
\* The promise: Settings says "every 5 minutes"; a background fetch starts
\* at most once per interval (RateKept), so a failing remote is not asked
\* on every check. (A background fetch no longer holds `busy`; a user
\* operation stops it, specs/AutoFetch.tla. `running` here is
\* `Remoting.background`, which a check also waits for.)
\*
\* CountAttempts = TRUE is the code (`last_attempt`, set as each
\* background fetch starts); CountAttempts = FALSE (counting from
\* `last_fetch` alone, the code before the fix: a failure leaves it, so the
\* next check finds it due again) is the mutation and must fail.
EXTENDS Naturals

CONSTANTS Every, MaxTime, CountAttempts

None == 99

VARIABLES
    now,        \* nsh_core::time::now(), in checks
    lastFetch,  \* Remoting.last_fetch (None until the first success)
    lastStart,  \* when the last background fetch started (None: never)
    running,    \* a background fetch is in flight (Remoting.background)
    badRate     \* ghost: a fetch started less than Every after the last start

vars == <<now, lastFetch, lastStart, running, badRate>>

Opened == 0   \* Remoting.opened

Since ==      \* Store::fetch_since (and the fix's variant)
    LET f == IF lastFetch = None THEN Opened ELSE lastFetch
    IN IF CountAttempts /\ lastStart # None /\ lastStart > f THEN lastStart ELSE f

Init == now = 0 /\ lastFetch = None /\ lastStart = None /\ running = FALSE /\ badRate = FALSE

TypeOK ==
    /\ now \in 0..MaxTime /\ lastFetch \in (0..MaxTime) \cup {None}
    /\ lastStart \in (0..MaxTime) \cup {None} /\ running \in BOOLEAN /\ badRate \in BOOLEAN

\* The clock moves on by one FETCH_CHECK.
Tick == now < MaxTime /\ now' = now + 1 /\ UNCHANGED <<lastFetch, lastStart, running, badRate>>

\* auto_fetch's check (set_interval): fetch_due(every, fetch_since, now),
\* then background_fetch, which returns while one runs.
Check ==
    /\ ~running /\ now >= Since + Every
    /\ running' = TRUE /\ lastStart' = now
    /\ badRate' = (badRate \/ (lastStart # None /\ now < lastStart + Every))
    /\ UNCHANGED <<now, lastFetch>>

\* background_fetch's batch: success sets last_fetch.
Succeed == running /\ running' = FALSE /\ lastFetch' = now /\ UNCHANGED <<now, lastStart, badRate>>

\* background_fetch's batch: failure writes fetch_note only.
Fail == running /\ running' = FALSE /\ UNCHANGED <<now, lastFetch, lastStart, badRate>>

Next == Tick \/ Check \/ Succeed \/ Fail

Spec == Init /\ [][Next]_vars

RateKept == ~badRate
====
