---- MODULE SidebarKeyRefs ----
\* The rows' refs of a virtualised sidebar list (src/shell/mod.rs
\* `KeyRefs::bound_at`, `put`, `take`; src/shell/sidebar.rs `ref_rows`,
\* `local_rows`: `refs.bound_at(row_ref, move || name().to_string())`).
\*
\* A `virtual_list` cell shows one ref at a time and is given another as
\* the list scrolls, filters or refreshes (Rebind: one layout pass gives
\* any cells new items at once; a cell past the list's end shows nothing,
\* the key ""). Each cell's `bound_at` effect then runs on its own (Effect):
\* it takes the cell's old key out of the map, only if the map still holds
\* the entry this cell put (`made`), and puts the new key with a fresh
\* `made`. A cell that goes runs its cleanup the same way (Unmount); a new
\* cell's effect runs as it is made (Mount, then Effect).
\*
\* The promise (RefsRight): once every cell's effect has run, the map
\* gives, for each key a cell shows, that cell, and every key in the map
\* is shown by the cell it names: `focus_key` (`refs.get(key)`) focuses the
\* row of the ref it was asked for. `focus_key` is called from a key
\* handler, an `after_answer` callback or a timer, after the effects of
\* the turn have run, so the promise is only asked of settled states.
\*
\* ByMade = TRUE is the code (SidebarKeyRefs.cfg); ByMade = FALSE
\* (SidebarKeyRefsNoMade.cfg: must exit 12) is a `take` that removes the
\* key whatever cell put it.
EXTENDS Integers, FiniteSets

CONSTANTS Cells, Keys, MaxMade, ByMade

Blank == "blank"     \* a cell past the list's end: name() is ""
Gone == "gone"       \* a cell not made
Shows == Keys \cup {Blank}

VARIABLES
    shows,     \* per cell: the key it shows now, or Gone
    held,      \* per cell: the (key, made) its effect last put, or <<>>
    map,       \* KeyRefs: key -> <<made, cell>>
    made,      \* KeyRefs' counter
    dirty      \* cells whose effect has not run since their item changed

vars == <<shows, held, map, made, dirty>>

Entry == (0..MaxMade) \X Cells

TypeOK ==
    /\ shows \in [Cells -> Shows \cup {Gone}]
    /\ \A c \in Cells : held[c] = <<>> \/ held[c] \in (Shows \X (0..MaxMade))
    /\ DOMAIN map \subseteq Shows
    /\ \A k \in DOMAIN map : map[k] \in Entry
    /\ made \in 0..MaxMade
    /\ dirty \subseteq Cells

Init ==
    /\ shows = [c \in Cells |-> Gone]
    /\ held = [c \in Cells |-> <<>>]
    /\ map = [k \in {} |-> <<0, CHOOSE c \in Cells : TRUE>>]
    /\ made = 0
    /\ dirty = {}

\* KeyRefs::take(key, m)
Take(m0, k, m) ==
    IF k \in DOMAIN m0 /\ (~ByMade \/ m0[k][1] = m)
      THEN [x \in DOMAIN m0 \ {k} |-> m0[x]]
      ELSE m0

\* KeyRefs::put(key, at)
Put(m0, k, c, m) == [x \in DOMAIN m0 \cup {k} |-> IF x = k THEN <<m, c>> ELSE m0[x]]

\* One layout pass: the list gives cells in `moved` new items, no real key
\* in two made cells (nsh's list shows an item in one cell at most).
Rebind ==
    \E moved \in (SUBSET {c \in Cells : shows[c] /= Gone}) \ {{}} :
      \E to \in [moved -> Shows] :
        LET new == [c \in Cells |-> IF c \in moved THEN to[c] ELSE shows[c]]
        IN /\ \A a, b \in Cells : (a /= b /\ new[a] \in Keys) => new[a] /= new[b]
           /\ new /= shows
           /\ shows' = new
           /\ dirty' = dirty \cup {c \in moved : to[c] /= shows[c]}
           /\ UNCHANGED <<held, map, made>>

\* A cell is made for a key no made cell shows (its effect is pending).
Mount(c) ==
    /\ shows[c] = Gone
    /\ \E k \in Shows :
         /\ k \in Keys => \A d \in Cells : shows[d] /= k
         /\ shows' = [shows EXCEPT ![c] = k]
    /\ dirty' = dirty \cup {c}
    /\ UNCHANGED <<held, map, made>>

\* bound_at's effect for cell c.
Effect(c) ==
    /\ c \in dirty
    /\ made < MaxMade
    /\ LET m1 == IF held[c] = <<>> THEN map ELSE Take(map, held[c][1], held[c][2])
       IN map' = Put(m1, shows[c], c, made + 1)
    /\ held' = [held EXCEPT ![c] = <<shows[c], made + 1>>]
    /\ made' = made + 1
    /\ dirty' = dirty \ {c}
    /\ UNCHANGED shows

\* bound_at's cleanup: the cell goes (scrolled far away, the list shrinks
\* or is made again).
Unmount(c) ==
    /\ shows[c] /= Gone
    /\ map' = IF held[c] = <<>> THEN map ELSE Take(map, held[c][1], held[c][2])
    /\ held' = [held EXCEPT ![c] = <<>>]
    /\ shows' = [shows EXCEPT ![c] = Gone]
    /\ dirty' = dirty \ {c}
    /\ UNCHANGED made

Next ==
    \/ Rebind
    \/ \E c \in Cells : Mount(c) \/ Effect(c) \/ Unmount(c)

Spec == Init /\ [][Next]_vars

Settled == dirty = {}

RefsRight ==
    Settled =>
      /\ \A c \in Cells : shows[c] \in Keys => (shows[c] \in DOMAIN map /\ map[shows[c]][2] = c)
      /\ \A k \in DOMAIN map \cap Keys : shows[map[k][2]] = k

====
