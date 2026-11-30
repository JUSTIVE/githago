---- MODULE PromptClose ----
\* The text dialog (src/shell/prompt.rs) and its exit motion.
\*
\* PromptMotion::close spawns a task that plays the card's exit
\* (motion::FAST, 180 ms) and only then calls Store::close_prompt. The
\* confirm closure runs `on_confirm` (commit_menu: Store::act -> Store::run,
\* ignored while `busy`) and then PromptMotion::close; it does not check
\* that the dialog is already leaving, so Confirm (button or Return) stays
\* live during the exit. The close task is spawned from a handler inside
\* repository() (the Cancel/Confirm buttons, and the Escape key that
\* shell/mod.rs registers there), so it ends with that view's owner:
\* showing another tab (⌘1..9, the rail) makes repository() again and
\* cancels it before close_prompt runs (as StoreRefreshCancel found for
\* Refresh). Store.prompt is the tab's store's, so it is still Some when
\* the tab is shown again, and prompt_layer makes the card again.
\*
\* The promise: once the user has confirmed or cancelled a dialog it goes
\* and stays gone (DismissedGoes), and confirming it acts once
\* (ActsOnce).
\*
\* Fixed = FALSE is the code as written (PromptCloseAsWritten.cfg: must
\* fail). Fixed = TRUE is a suggested fix (PromptClose.cfg): a
\* `closing` flag set by the first Confirm/Cancel/Escape that makes the
\* others inert, and the close task spawned under Store.owner.
EXTENDS Integers

CONSTANTS Fixed, MaxTasks, MaxAsks

VARIABLES
    prompt,     \* Store.prompt: "none" or "open"
    dismissed,  \* the user has confirmed or cancelled this opening
    viewTasks,  \* close tasks alive under repository()'s owner
    storeTasks, \* close tasks alive under an owner no tab switch disposes
    runs,       \* on_confirm calls of this opening that Store::run took
    busy,       \* Store.busy
    tab,        \* "this" (the dialog's repository shown) or "other"
    asks        \* openings so far (bound)

vars == <<prompt, dismissed, viewTasks, storeTasks, runs, busy, tab, asks>>

Init ==
    /\ prompt = "none" /\ dismissed = FALSE /\ viewTasks = 0 /\ storeTasks = 0
    /\ runs = 0 /\ busy = FALSE /\ tab = "this" /\ asks = 0

\* A close task is spawned (PromptMotion::close).
Spawn ==
    IF Fixed THEN /\ storeTasks' = storeTasks + 1 /\ UNCHANGED viewTasks
             ELSE /\ viewTasks' = viewTasks + 1 /\ UNCHANGED storeTasks

\* commit_menu's "Create branch at…" etc. -> Store::ask. The menu opens
\* from a history row, which the dialog's scrim covers while it is open.
Ask ==
    /\ prompt = "none" /\ tab = "this" /\ asks < MaxAsks
    /\ prompt' = "open" /\ dismissed' = FALSE /\ runs' = 0 /\ asks' = asks + 1
    /\ UNCHANGED <<viewTasks, storeTasks, busy, tab>>

\* card's `confirm` (Confirm button, Return in a single-line field):
\* on_confirm(got) -> Store::act -> Store::run (returns if busy, else
\* busy.set(true)), then PromptMotion::close.
Confirm ==
    /\ prompt = "open" /\ tab = "this"
    /\ viewTasks + storeTasks < MaxTasks
    /\ Fixed => ~dismissed
    /\ IF busy THEN UNCHANGED <<busy, runs>>
               ELSE busy' = TRUE /\ runs' = runs + 1
    /\ dismissed' = TRUE
    /\ Spawn
    /\ UNCHANGED <<prompt, tab, asks>>

\* Cancel button, or Escape -> Store::step_back -> PromptMotion::close.
Cancel ==
    /\ prompt = "open" /\ tab = "this"
    /\ viewTasks + storeTasks < MaxTasks
    /\ Fixed => ~dismissed
    /\ dismissed' = TRUE
    /\ Spawn
    /\ UNCHANGED <<prompt, runs, busy, tab, asks>>

\* Store::run's task (under Store.owner): the git command ends,
\* busy.set(false). A branch or tag is made in a few ms, well inside
\* the 180 ms exit.
OpDone ==
    /\ busy
    /\ busy' = FALSE
    /\ UNCHANGED <<prompt, dismissed, viewTasks, storeTasks, runs, tab, asks>>

\* The exit's AnimationEnd resolves: Store::close_prompt.
CloseView ==
    /\ viewTasks > 0
    /\ viewTasks' = viewTasks - 1 /\ prompt' = "none"
    /\ UNCHANGED <<dismissed, storeTasks, runs, busy, tab, asks>>
CloseStore ==
    /\ storeTasks > 0
    /\ storeTasks' = storeTasks - 1 /\ prompt' = "none"
    /\ UNCHANGED <<dismissed, viewTasks, runs, busy, tab, asks>>

\* Workspace::show of another tab (rail press, ⌘1..9): shell/mod.rs's
\* dynamic disposes repository()'s owner and the tasks under it.
SwitchAway ==
    /\ tab = "this"
    /\ tab' = "other" /\ viewTasks' = 0
    /\ UNCHANGED <<prompt, dismissed, storeTasks, runs, busy, asks>>

\* That tab shown again: repository() made again; prompt_layer shows the
\* card if Store.prompt is Some.
SwitchBack ==
    /\ tab = "other"
    /\ tab' = "this"
    /\ UNCHANGED <<prompt, dismissed, viewTasks, storeTasks, runs, busy, asks>>

Next == Ask \/ Confirm \/ Cancel \/ OpDone \/ CloseView \/ CloseStore \/ SwitchAway \/ SwitchBack

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ prompt \in {"none", "open"}
    /\ dismissed \in BOOLEAN
    /\ viewTasks \in 0..MaxTasks /\ storeTasks \in 0..MaxTasks
    /\ runs \in 0..MaxTasks
    /\ busy \in BOOLEAN
    /\ tab \in {"this", "other"}
    /\ asks \in 0..MaxAsks

\* A dialog the user confirmed or cancelled is gone once no exit plays.
DismissedGoes == (dismissed /\ viewTasks + storeTasks = 0) => prompt = "none"

\* One opening of the dialog makes git act at most once.
ActsOnce == runs <= 1
====
