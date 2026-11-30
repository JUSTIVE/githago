---- MODULE PromptDismiss ----
\* The text dialog as fixed after the redesign review (src/shell/prompt.rs,
\* Store::ask / close_prompt / step_back in src/store.rs, shell/mod.rs).
\* Supersedes PromptClose, whose actions no longer match the code.
\*
\* PromptMotion::close returns FALSE when Store.prompt is None; otherwise
\* it calls Store::close_prompt at once and spawns a task (under the
\* owner of the handler: repository() or the card) that plays the exit
\* and then sets `shown` to None only if Store.prompt is still None.
\* The card's `confirm` runs on_confirm only when close returned TRUE.
\* prompt_layer's effect copies every Some prompt into `shown`; the card
\* is mounted while `shown` is Some. PromptMotion (and `shown`) belong to
\* repository(), made again on a tab switch.
\*
\* The exit is played on the one `card` Motion; a newer dialog's entrance
\* (or a newer exit) may supersede an older exit, whose await then
\* resolves early or never (Drop).
\*
\* The promise: a dialog the user confirmed or cancelled leaves the store
\* at once and its card goes once its exit has played (DismissedGoes); one
\* opening makes git act at most once (ActsOnce); the open dialog is the
\* card on screen (OpenShown).
\*
\* Mutation = "none" is the code (PromptDismiss.cfg). "noGuard": close
\* does not return FALSE for a dialog already gone, so Confirm acts again
\* (PromptDismissNoGuard.cfg: must fail). "clearAlways": the exit task
\* sets `shown` to None without looking at Store.prompt
\* (PromptDismissClearAlways.cfg: must fail).
EXTENDS Integers, FiniteSets

CONSTANTS Mutation, MaxAsks, MaxTasks

VARIABLES
    prompt,     \* Store.prompt: 0 (None) or the opening's number
    shown,      \* PromptMotion.shown: 0 or the opening whose card is mounted
    pend,       \* prompt_layer's effect has yet to run after a prompt.set
    tasks,      \* close tasks alive: set of [id, after] (after = asks at spawn)
    dismissed,  \* openings the user has confirmed or cancelled
    runs,       \* runs[i]: on_confirm calls of opening i that Store::run took
    busy,       \* Store.busy
    tab,        \* "this" or "other"
    asks,       \* openings so far
    nextId

vars == <<prompt, shown, pend, tasks, dismissed, runs, busy, tab, asks, nextId>>

Init ==
    /\ prompt = 0 /\ shown = 0 /\ pend = FALSE /\ tasks = {}
    /\ dismissed = {} /\ runs = [i \in 1..MaxAsks |-> 0] /\ busy = FALSE
    /\ tab = "this" /\ asks = 0 /\ nextId = 1

\* commit_menu -> Store::ask: prompt.set(Some). Allowed even while an older
\* card is leaving (its scrim covers the menu, but this is conservative).
Ask ==
    /\ tab = "this" /\ prompt = 0 /\ asks < MaxAsks
    /\ asks' = asks + 1 /\ prompt' = asks + 1 /\ pend' = TRUE
    /\ UNCHANGED <<shown, tasks, dismissed, runs, busy, tab, nextId>>

\* prompt_layer's effect: if let Some(p) = store.prompt.get() { shown.set(Some(p)) }.
Effect ==
    /\ pend
    /\ pend' = FALSE
    /\ shown' = IF prompt /= 0 THEN prompt ELSE shown
    /\ UNCHANGED <<prompt, tasks, dismissed, runs, busy, tab, asks, nextId>>

\* PromptMotion::close's body, from a press. `confirm` says whether the
\* press is the card's `confirm` (Confirm button, Return in a field).
Press(confirm) ==
    /\ tab = "this"
    /\ nextId <= MaxTasks
    \* The press needs something to press: a mounted card (Confirm, Cancel,
    \* scrim, Return) or, for Escape, an open dialog (Store::step_back).
    /\ IF confirm THEN shown /= 0 ELSE (shown /= 0 \/ prompt /= 0)
    /\ LET goes == prompt /= 0 \/ Mutation = "noGuard"
           who  == IF prompt /= 0 THEN prompt ELSE shown
       IN /\ IF goes
               THEN /\ prompt' = 0 /\ pend' = TRUE
                    /\ tasks' = tasks \cup {[id |-> nextId, after |-> asks]}
                    /\ nextId' = nextId + 1
                    /\ dismissed' = dismissed \cup {who}
               ELSE UNCHANGED <<prompt, pend, tasks, nextId, dismissed>>
          \* on_confirm -> Store::act -> Store::run: ignored while busy.
          /\ IF confirm /\ goes /\ ~busy /\ who /= 0
               THEN busy' = TRUE /\ runs' = [runs EXCEPT ![who] = @ + 1]
               ELSE UNCHANGED <<busy, runs>>
    /\ UNCHANGED <<shown, tab, asks>>

\* Store::run's task: the git command ends (a branch in a few ms).
OpDone ==
    /\ busy /\ busy' = FALSE
    /\ UNCHANGED <<prompt, shown, pend, tasks, dismissed, runs, tab, asks, nextId>>

\* The exit's await resolves: if store.prompt is None { shown.set(None) }.
ExitDone(t) ==
    /\ tab = "this"
    /\ tasks' = tasks \ {t}
    /\ shown' = IF prompt = 0 \/ Mutation = "clearAlways" THEN 0 ELSE shown
    /\ UNCHANGED <<prompt, pend, dismissed, runs, busy, tab, asks, nextId>>

\* A newer play on the card Motion superseded this exit; its await never
\* resolves (the task stays parked, which here is the same as gone).
Drop(t) ==
    /\ t.after < asks
    /\ tasks' = tasks \ {t}
    /\ UNCHANGED <<prompt, shown, pend, dismissed, runs, busy, tab, asks, nextId>>

\* Another tab shown: repository()'s owner goes, with the close tasks and
\* the PromptMotion; Store.prompt is the tab's and stays.
SwitchAway ==
    /\ tab = "this"
    /\ tab' = "other" /\ tasks' = {} /\ shown' = 0 /\ pend' = FALSE
    /\ UNCHANGED <<prompt, dismissed, runs, busy, asks, nextId>>

\* Shown again: a new PromptMotion; the effect's first run shows the
\* store's prompt, if any.
SwitchBack ==
    /\ tab = "other"
    /\ tab' = "this" /\ shown' = 0 /\ pend' = TRUE
    /\ UNCHANGED <<prompt, tasks, dismissed, runs, busy, asks, nextId>>

Next ==
    \/ Ask \/ Effect \/ Press(TRUE) \/ Press(FALSE) \/ OpDone
    \/ \E t \in tasks : ExitDone(t) \/ Drop(t)
    \/ SwitchAway \/ SwitchBack

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ prompt \in 0..MaxAsks /\ shown \in 0..MaxAsks
    /\ pend \in BOOLEAN /\ busy \in BOOLEAN
    /\ dismissed \subseteq 1..MaxAsks
    /\ runs \in [1..MaxAsks -> 0..MaxTasks]
    /\ tab \in {"this", "other"} /\ asks \in 0..MaxAsks
    /\ \A t \in tasks : t.id \in 1..MaxTasks /\ t.after \in 0..MaxAsks

\* A dismissed dialog is out of the store at once ...
DismissedLeavesStore == prompt \notin dismissed
\* ... and, once no exit is playing, off the screen.
DismissedGoes == (tasks = {} /\ ~pend) => shown \notin dismissed

\* One opening makes git act at most once.
ActsOnce == \A i \in 1..MaxAsks : runs[i] <= 1

\* With the effect run, the open dialog is the card on screen.
OpenShown == (tab = "this" /\ ~pend /\ prompt /= 0) => shown = prompt
====
