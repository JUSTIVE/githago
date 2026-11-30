---- MODULE PromptInert ----
\* The leaving dialog card made inert (src/shell/prompt.rs, card's
\* `leaving`, review of the round that fixed the menu test). Builds on
\* PromptDismiss (whose actions still match the code) and adds what the card
\* can do while it is on screen.
\*
\* card(): `leaving = store.prompt.with(Option::is_none)` drives
\* accessibility_elements_hidden, pointer_events(None) and the fields'
\* blur. The card's `confirm` calls PromptMotion::close(store), which closes
\* WHATEVER dialog the store holds, and then runs the on_confirm the card
\* captured (its own opening, `shown`). Cancel calls close(store) too.
\* Escape (Store::step_back) and the scrim close the store's dialog and
\* never run on_confirm.
\*
\* Sync = TRUE: an effect runs in the same turn as the write that triggers
\* it (nsh-core 0.6.1: `effect` runs "after the bindings of the change are
\* updated", synchronously outside a `batch`), so Store::ask and
\* prompt_layer's effect setting `shown` are one step. Sync = FALSE: the
\* effect may run late (PromptDismiss's conservative assumption).
\*
\* Inert = "storeNone": the code (inert iff Store.prompt is None).
\* "notMine": a suggested hardening (inert iff the store's prompt is not
\* this card's). "never": the code before this round (must fail).
\*
\* The promise: a dialog the user confirmed or cancelled can no longer be
\* reached (screen reader, pointer, keyboard) while its exit plays
\* (LeavingInert); a press on a card acts for that card's dialog only
\* (OwnDialog); one opening acts at most once (ActsOnce).
EXTENDS Integers, FiniteSets

CONSTANTS Inert, Sync, MaxAsks, MaxTasks

VARIABLES
    prompt,     \* Store.prompt: 0 (None) or the opening's number
    shown,      \* PromptMotion.shown: 0 or the opening whose card is mounted
    pend,       \* prompt_layer's effect has yet to run after a prompt.set(Some)
    tasks,      \* close tasks alive: set of [id, after]
    dismissed,  \* openings confirmed or cancelled
    runs,       \* runs[i]: on_confirm calls of opening i that Store::run took
    busy,       \* Store.busy
    wrong,      \* a press on card X closed or acted for a dialog other than X
    tab, asks, nextId

vars == <<prompt, shown, pend, tasks, dismissed, runs, busy, wrong, tab, asks, nextId>>

\* card's `leaving`, for the mounted card.
CardInert ==
    CASE Inert = "storeNone" -> prompt = 0
      [] Inert = "notMine"   -> prompt /= shown
      [] Inert = "never"     -> FALSE

Init ==
    /\ prompt = 0 /\ shown = 0 /\ pend = FALSE /\ tasks = {}
    /\ dismissed = {} /\ runs = [i \in 1..MaxAsks |-> 0] /\ busy = FALSE
    /\ wrong = FALSE /\ tab = "this" /\ asks = 0 /\ nextId = 1

\* Store::ask (commit_menu, a keyboard shortcut while an old card leaves);
\* under Sync, prompt_layer's effect runs with it and `shown` follows.
Ask ==
    /\ tab = "this" /\ prompt = 0 /\ asks < MaxAsks
    /\ asks' = asks + 1 /\ prompt' = asks + 1
    /\ IF Sync THEN shown' = asks + 1 /\ pend' = FALSE
               ELSE pend' = TRUE /\ UNCHANGED shown
    /\ UNCHANGED <<tasks, dismissed, runs, busy, wrong, tab, nextId>>

\* prompt_layer's effect, run late.
Effect ==
    /\ pend /\ pend' = FALSE
    /\ shown' = IF prompt /= 0 THEN prompt ELSE shown
    /\ UNCHANGED <<prompt, tasks, dismissed, runs, busy, wrong, tab, asks, nextId>>

\* PromptMotion::close's body: FALSE if the store has none, else
\* close_prompt and spawn the exit task.
Close(byCard) ==
    /\ prompt /= 0
    /\ prompt' = 0
    /\ tasks' = tasks \cup {[id |-> nextId, after |-> asks]}
    /\ nextId' = nextId + 1
    /\ dismissed' = dismissed \cup {prompt}
    /\ wrong' = (wrong \/ (byCard /\ prompt /= shown))

\* The card's Confirm button or Return in its field: needs a mounted,
\* live card; close(store) then on_confirm of the card's own opening
\* (Store::act -> Store::run, ignored while busy).
CardConfirm ==
    /\ tab = "this" /\ nextId <= MaxTasks
    /\ shown /= 0 /\ ~CardInert
    /\ Close(TRUE)
    /\ IF ~busy THEN busy' = TRUE /\ runs' = [runs EXCEPT ![shown] = @ + 1]
               ELSE UNCHANGED <<busy, runs>>
    /\ UNCHANGED <<shown, pend, tab, asks>>

\* The card's Cancel button.
CardCancel ==
    /\ tab = "this" /\ nextId <= MaxTasks
    /\ shown /= 0 /\ ~CardInert
    /\ Close(TRUE)
    /\ UNCHANGED <<shown, pend, runs, busy, tab, asks>>

\* Escape via Store::step_back, or the scrim: close the store's dialog.
Escape ==
    /\ tab = "this" /\ nextId <= MaxTasks
    /\ Close(FALSE)
    /\ UNCHANGED <<shown, pend, runs, busy, tab, asks>>

\* Store::run's task ends.
OpDone ==
    /\ busy /\ busy' = FALSE
    /\ UNCHANGED <<prompt, shown, pend, tasks, dismissed, runs, wrong, tab, asks, nextId>>

\* The exit's await resolves: if store.prompt is None { shown.set(None) }.
ExitDone(t) ==
    /\ tab = "this"
    /\ tasks' = tasks \ {t}
    /\ shown' = IF prompt = 0 THEN 0 ELSE shown
    /\ UNCHANGED <<prompt, pend, dismissed, runs, busy, wrong, tab, asks, nextId>>

\* A newer play on the card Motion superseded this exit.
Drop(t) ==
    /\ t.after < asks
    /\ tasks' = tasks \ {t}
    /\ UNCHANGED <<prompt, shown, pend, dismissed, runs, busy, wrong, tab, asks, nextId>>

\* Another tab: repository()'s owner goes with the tasks and PromptMotion.
SwitchAway ==
    /\ tab = "this"
    /\ tab' = "other" /\ tasks' = {} /\ shown' = 0 /\ pend' = FALSE
    /\ UNCHANGED <<prompt, dismissed, runs, busy, wrong, asks, nextId>>

\* Back: a new PromptMotion; the effect's first run shows the store's prompt.
SwitchBack ==
    /\ tab = "other" /\ tab' = "this"
    /\ IF Sync THEN shown' = prompt /\ pend' = FALSE
               ELSE shown' = 0 /\ pend' = TRUE
    /\ UNCHANGED <<prompt, tasks, dismissed, runs, busy, wrong, asks, nextId>>

Next ==
    \/ Ask \/ Effect \/ CardConfirm \/ CardCancel \/ Escape \/ OpDone
    \/ \E t \in tasks : ExitDone(t) \/ Drop(t)
    \/ SwitchAway \/ SwitchBack

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ prompt \in 0..MaxAsks /\ shown \in 0..MaxAsks
    /\ pend \in BOOLEAN /\ busy \in BOOLEAN /\ wrong \in BOOLEAN
    /\ dismissed \subseteq 1..MaxAsks
    /\ runs \in [1..MaxAsks -> 0..MaxTasks]
    /\ tab \in {"this", "other"} /\ asks \in 0..MaxAsks
    /\ \A t \in tasks : t.id \in 1..MaxTasks /\ t.after \in 0..MaxAsks

\* A card whose dialog was confirmed or cancelled is inert while it shows.
LeavingInert == (tab = "this" /\ shown \in dismissed) => CardInert
\* A press on a card closes and acts for that card's dialog only.
OwnDialog == ~wrong
ActsOnce == \A i \in 1..MaxAsks : runs[i] <= 1
\* PromptDismiss's promises, still held.
DismissedLeavesStore == prompt \notin dismissed
OpenShown == (tab = "this" /\ ~pend /\ prompt /= 0) => shown = prompt
====
