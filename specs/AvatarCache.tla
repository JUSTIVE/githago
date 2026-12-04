---- MODULE AvatarCache ----
\* The authors' portraits in the history's nodes (docs/design/graph-bands.md
\* section 3.1). `Store::ask_checks` (src/store/hubbing.rs) asks GitHub for
\* a batch of commits' checks; the same answer carries each commit author's
\* picture (`github::parse_avatars`). When the answer is current, the
\* pictures go into `Hubbing.avatars` (lower-case e-mail -> URL); once it
\* holds more than AVATARS_MAX (4096; Max here) only the authors of the
\* listed rows stay (`evict_avatars`; the code before cleared the whole map),
\* and the checks go into `Hubbing.checks`, kept only for the listed rows
\* (`evict`, `Asking::keep`). A commit whose checks are known is not
\* asked again (`Asking::want`) until `refresh_checks` (after a fetch or a
\* push) asks those in view again. `graph_avatar_dot` shows a commit's
\* picture when `avatars` has its author's e-mail.
\*
\* Promise: a listed commit whose answer has come shows its author's picture
\* (Portrait); it is not lost while nothing asks again. A commit no longer
\* listed has neither its checks nor, unless another listed row has the same
\* author, its portrait: it is asked again when it comes back.
\*
\* Mode: "evict" (the code: past Max, keep the authors of the listed rows;
\* checks kept for the listed rows); "before" (the code before: clear the
\* map past Max, checks kept); "keep" (never clear); "rekey" (clearing the
\* map also forgets the answered commits, so the rows in view are asked
\* again).
EXTENDS Naturals, FiniteSets

CONSTANTS Commits, Listed, Max, Mode

\* Each commit by an author of its own (the worst case for the bound).
Author == [c \in Commits |-> c]

VARIABLES
    checked,  \* the commits `Hubbing.checks` has an answer for
    avatars   \* the authors `Hubbing.avatars` has a picture for

vars == <<checked, avatars>>

Init == checked = {} /\ avatars = {}

\* Store::ask_checks, an answer applied (generation current): one commit
\* not answered yet (`Asking::want` asks only those).
Answer(c) ==
    /\ c \notin checked
    /\ LET cleared == Cardinality(avatars) > Max
           kept == IF cleared /\ Mode \in {"before", "rekey"} THEN {} ELSE avatars
           added == kept \cup {Author[c]}
           listedAuthors == {Author[x] : x \in Listed}
       IN /\ avatars' = IF Mode = "evict" /\ Cardinality(added) > Max THEN added \cap listedAuthors ELSE added
          /\ checked' = IF Mode = "evict" THEN (checked \cup {c}) \cap Listed
                         ELSE IF cleared /\ Mode = "rekey" THEN {c} ELSE checked \cup {c}

\* Store::refresh_checks after a fetch or a push: those in view are asked
\* again (modelled as every commit forgetting its answer's freshness).
Refresh == checked # {} /\ checked' = {} /\ UNCHANGED avatars

Next == (\E c \in Commits : Answer(c)) \/ Refresh

Spec == Init /\ [][Next]_vars

TypeOK == Listed \subseteq Commits /\ checked \subseteq Commits /\ avatars \subseteq {Author[c] : c \in Commits}

Portrait == \A c \in checked : Author[c] \in avatars
====
