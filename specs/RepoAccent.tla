---- MODULE RepoAccent ----
\* Each repository's accent and the app's tokens (0.1.20,
\* docs/design/repo-accent-and-sidebar-width.md §3, §7.2):
\* - `App()` (src/lib.rs): before the first view, `install_repo_accent` of
\*   the tab the saved list names, `tabs.active.and_then(|i| tabs.repos.get(i))`
\*   (Blue when that is None);
\* - `Workspace::new` (src/workspace.rs): `active` is that index's tab, or
\*   the FIRST tab when the index is None or past the list;
\* - `window()` (src/shell/mod.rs): `installed = stored(accent_of(active))`
\*   (not what App installed), `install(a)` calls `install_repo_accent`
\*   only when `installed.replace(a) != a`; `show(id)` is
\*   `batch(install(accent_of(id)); shown.set(id))`; the `active` effect shows
\*   at once (shown gone, reduced motion, same tab) or spawns a task that
\*   shows a frame later if `active` is still that id (a rerun cancels it);
\*   `effect(install(accent_of(shown.get())))` follows a pick;
\* - `accent_of(id)`: Blue when `ws.get(id)` is None, else
\*   `Prefs::accent_for` (the pick in `repo_accents`, else `Accent::auto`).
\*
\* Launch's `saved.repos.retain(|r| r.exists())` (src/lib.rs `initial_tabs`)
\* drops a removed folder without moving `active`: a list [alpha, beta,
\* gamma] shown at gamma, with gamma's folder gone, launches with [alpha,
\* beta] and active = Some(2) (0-based), past the list (`Gone`; the model's
\* SavedActive is 1-based).
\*
\* Promises:
\* - TokensFollowShown: once the window is up, the tokens installed (app
\*   accent and sidebar wash) are the colour of the repository whose pane is
\*   shown.
\* - SettledOnActive: with no switch pending, that is the tab the rail shows.
\*
\* Knobs: Fix = "none" (the code), "fallback" (App picks the tab as
\* Workspace::new does), "mount" (window() installs once at mount, or starts
\* `installed` from what App installed). Batch = FALSE: a mutation (the
\* tokens a step after the pane). PickEffect = FALSE: a mutation (no effect on
\* `shown` and prefs).
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Gone, SavedActive, Fix, Batch, PickEffect, Reduce

None == "none"
Auto == "auto"
Repos == {"alpha", "beta", "gamma"}
Hues == {"blue", "violet", "sky", "sand", "teal"}
\* Accent::auto of the names (src/ui/theme.rs test: alpha violet, beta sky, gamma sand).
AutoOf(r) == IF r = "alpha" THEN "violet" ELSE IF r = "beta" THEN "sky" ELSE "sand"

VARIABLES
    phase,     \* "launch" -> "up" (window() made)
    tabs,      \* the open repositories
    order,     \* the tabs in rail order (for `first`)
    active,    \* ws.active
    shown,     \* window()'s `shown`
    installed, \* window()'s `installed` cache (None before window())
    tokens,    \* the accent `set_tokens` last installed
    picks,     \* settings.repo_accents (Auto: no entry)
    pending,   \* the deferred show task's id (None: none)
    split      \* Batch = FALSE: the install still to come after shown.set

vars == <<phase, tabs, order, active, shown, installed, tokens, picks, pending, split>>

Acc(r, p) == IF p[r] = Auto THEN AutoOf(r) ELSE p[r]
\* accent_of(id): Blue for a tab that is gone (or none).
AccNow(r, t, p) == IF r = None \/ r \notin t THEN "blue" ELSE Acc(r, p)

Saved == IF Gone THEN <<"alpha", "beta">> ELSE <<"alpha", "beta", "gamma">>
Valid(i) == i \in 1..Len(Saved)

Init ==
    \* Launch::read and App(): the tabs, the launch install, before window().
    /\ phase = "launch"
    /\ order = Saved
    /\ tabs = {Saved[i] : i \in 1..Len(Saved)}
    /\ picks \in [Repos -> {Auto, "teal"}]
    /\ active = IF Valid(SavedActive) THEN Saved[SavedActive] ELSE Saved[1]
    /\ LET lib == IF Valid(SavedActive) THEN Saved[SavedActive]
                  ELSE IF Fix = "fallback" THEN Saved[1] ELSE None
       IN tokens = AccNow(lib, tabs, picks)
    /\ shown = None /\ installed = None /\ pending = None /\ split = None

TypeOK ==
    /\ phase \in {"launch", "up"}
    /\ tabs \subseteq Repos
    /\ active \in Repos \cup {None} /\ shown \in Repos \cup {None}
    /\ installed \in Hues \cup {None} /\ tokens \in Hues
    /\ picks \in [Repos -> {Auto} \cup Hues]
    /\ pending \in Repos \cup {None} /\ split \in Hues \cup {None}

\* install(a): set_tokens only when the cache says it changed.
Install(a) ==
    /\ installed' = a
    /\ tokens' = IF installed # a THEN a ELSE tokens

\* show(id): batched (one commit) or, the mutation, shown first.
Show(id, t, p) ==
    IF Batch
    THEN /\ Install(AccNow(id, t, p)) /\ shown' = id /\ split' = None
    ELSE /\ shown' = id /\ split' = AccNow(id, t, p) /\ UNCHANGED <<installed, tokens>>

\* window() is made: `installed = stored(accent_of(active))`, `shown =
\* active`; its effects run: show(active) and install(accent_of(shown)),
\* both no-ops against the cache. Fix "mount" installs regardless.
Mount ==
    /\ phase = "launch"
    /\ phase' = "up"
    /\ shown' = active
    /\ installed' = AccNow(active, tabs, picks)
    /\ tokens' = IF Fix = "mount" THEN AccNow(active, tabs, picks) ELSE tokens
    /\ UNCHANGED <<tabs, order, active, picks, pending, split>>

\* The rest of a split show (Batch = FALSE): the install a commit later.
Finish ==
    /\ split # None
    /\ Install(split) /\ split' = None
    /\ UNCHANGED <<phase, tabs, order, active, shown, picks, pending>>

Up == phase = "up" /\ split = None

\* Workspace::show(r) (a rail press, ⌘N, the palette), then window()'s
\* `active` effect (its rerun cancels the task it spawned before).
Press(r) ==
    /\ Up /\ r \in tabs /\ r # active
    /\ active' = r
    /\ IF Reduce \/ shown \notin tabs \/ shown = r
       THEN Show(r, tabs, picks) /\ pending' = None
       ELSE pending' = r /\ UNCHANGED <<shown, installed, tokens, split>>
    /\ UNCHANGED <<phase, tabs, order, picks>>

\* The spawned task after next_frame: shows if `active` is still its id.
Frame ==
    /\ Up /\ pending # None
    /\ pending' = None
    /\ IF active = pending THEN Show(pending, tabs, picks) ELSE UNCHANGED <<shown, installed, tokens, split>>
    /\ UNCHANGED <<phase, tabs, order, active, picks>>

\* Settings ▸ Repositories: a swatch or Auto for r (Prefs::set_repo_accent);
\* the effect on shown and prefs installs the shown tab's colour.
Pick(r, h) ==
    /\ Up /\ picks[r] # h
    /\ picks' = [picks EXCEPT ![r] = h]
    /\ IF PickEffect THEN Install(AccNow(shown, tabs, picks')) ELSE UNCHANGED <<installed, tokens>>
    /\ UNCHANGED <<phase, tabs, order, active, shown, pending, split>>

\* Workspace::close(r): the next tab is shown; the effect sees `shown` gone
\* and shows at once. Closing the last tab leaves None.
Close(r) ==
    /\ Up /\ r \in tabs
    /\ tabs' = tabs \ {r}
    /\ order' = order
    /\ LET next == IF r = active THEN (IF tabs' = {} THEN None ELSE CHOOSE x \in tabs' : TRUE) ELSE active
       IN /\ active' = next
          /\ IF r = active
             THEN Show(next, tabs', picks) /\ pending' = None
             ELSE UNCHANGED <<shown, installed, tokens, split, pending>>
    /\ UNCHANGED <<phase, picks>>

\* Workspace::open(dir) of a closed repository: a new tab, shown.
Open(r) ==
    /\ Up /\ r \notin tabs /\ ~(Gone /\ r = "gamma")
    /\ tabs' = tabs \cup {r}
    /\ active' = r
    /\ IF Reduce \/ shown \notin tabs \/ shown = r
       THEN Show(r, tabs', picks) /\ pending' = None
       ELSE pending' = r /\ UNCHANGED <<shown, installed, tokens, split>>
    /\ UNCHANGED <<phase, order, picks>>

Next ==
    \/ Mount \/ Finish \/ Frame
    \/ \E r \in Repos : Press(r) \/ Close(r) \/ Open(r)
    \/ \E r \in Repos, h \in {Auto, "teal", "violet"} : Pick(r, h)

Spec == Init /\ [][Next]_vars

\* The pane shown is drawn in its own repository's colour.
TokensFollowShown == (phase = "up" /\ shown \in tabs) => tokens = Acc(shown, picks)

\* Nothing pending: the pane is the rail's tab's.
SettledOnActive == (phase = "up" /\ pending = None /\ split = None) => shown = active
====
