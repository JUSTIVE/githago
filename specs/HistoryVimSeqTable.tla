--------------------------- MODULE HistoryVimSeqTable ---------------------------
(* The history's `g g` after the 0.1.60 fix round: a key between the two g's
   that no command binds (j, k, x) cancels the wait through an `on_key_char`
   binding that `bind_chord` makes only while `armed` is set.

   Where that binding lives matters. nsh matches keys on the main thread
   against the table the engine last mounted (nsh-platform-macos
   `keymap.rs`: `table.find_with`, then `table.takes_typed()` /
   `find_typed`); a key that fires is posted to the engine thread
   (`surface.event` -> `dispatch_event`), whose handlers run later, in
   order. A binding the engine makes (`on_key_char` in the `armed` effect)
   reaches the main thread's table only when the engine's `sync_keys`
   sends `Prop::Keymap` and the main thread mounts it. A typed key matched
   before that finds no typed binding and goes on as if there were no
   table: the engine never hears it.

   Promise (the task's): `g g` runs First Commit exactly when the second g
   comes after a first g with no other key between, within the wait
   (`SeqExact`).

   Keys: g (bound by bind_chord, always in the table), j (printable, bound
   by nothing). The timer is left out (HistoryVimSeq covers it): the wait
   never runs out here. *)
EXTENDS Naturals, Sequences

CONSTANTS
    MaxKeys,     \* key presses explored
    Lag,         \* TRUE: the main thread takes the next key before the engine has run the last one and
                 \* its table is mounted (the app); FALSE: one key at a time (the headless test)
    AlwaysChar   \* suggested fix: the typed binding is in the table whenever the chord is

VARIABLES
    queue,      \* events the main thread posted, not yet run by the engine: "g" / "j"
    pending,    \* keys.rs PENDING is Some (engine thread)
    armed,      \* the chord's `armed` signal (engine thread)
    mounted,    \* the main thread's table has the typed (on_key_char) binding
    keys,       \* key presses so far
    due         \* ghost: the user's keys so far end in a lone first g (a next g completes)

vars == <<queue, pending, armed, mounted, keys, due>>

\* the table the engine would mount now: the typed binding while armed (the code), or always (fix)
Wanted == AlwaysChar \/ armed

Init ==
    /\ queue = <<>> /\ pending = FALSE /\ armed = FALSE
    /\ mounted = AlwaysChar /\ keys = 0 /\ due = FALSE

\* main thread, keymap.rs: g matches bind_chord's `on_key_with("g")`; posted
KeyG ==
    /\ keys < MaxKeys
    /\ Lag \/ (queue = <<>> /\ mounted = Wanted)
    /\ keys' = keys + 1
    /\ queue' = Append(queue, "g")
    /\ due' = ~due
    /\ UNCHANGED <<pending, armed, mounted>>

\* main thread, keymap.rs: j matches no keystroke; `takes_typed` -> the
\* on_key_char binding if the mounted table has it (posted), else dropped
KeyJ ==
    /\ keys < MaxKeys
    /\ Lag \/ (queue = <<>> /\ mounted = Wanted)
    /\ keys' = keys + 1
    /\ queue' = IF mounted THEN Append(queue, "j") ELSE queue
    /\ due' = FALSE
    /\ UNCHANGED <<pending, armed, mounted>>

\* engine thread: runs the oldest posted key's handler, then its effects
\* (the `armed` effect binds / unbinds on_key_char)
Engine ==
    /\ queue # <<>>
    /\ queue' = Tail(queue)
    /\ LET k == Head(queue) IN
       IF k = "g"
       THEN \* bind_chord `then == first`: take(g) ? handler() : arm(g)
            /\ pending' = ~pending
            /\ armed' = ~pending
       ELSE \* on_key_char(.., cancel)
            /\ pending' = FALSE /\ armed' = FALSE
    /\ mounted' = mounted
    /\ UNCHANGED <<keys, due>>

\* main thread mounts the engine's newest table (sync_keys -> Prop::Keymap)
Mount ==
    /\ mounted # Wanted
    /\ mounted' = Wanted
    /\ UNCHANGED <<queue, pending, armed, keys, due>>

Next == KeyG \/ KeyJ \/ Engine \/ Mount

Spec == Init /\ [][Next]_vars

\* Once the engine has run every posted key, a waiting g exactly when the
\* user's keys end in a lone first g.
TypeOK ==
    /\ queue \in Seq({"g", "j"}) /\ Len(queue) <= MaxKeys
    /\ pending \in BOOLEAN /\ armed \in BOOLEAN /\ mounted \in BOOLEAN
    /\ keys \in 0..MaxKeys /\ due \in BOOLEAN

SeqExact == queue = <<>> => pending = due
=============================================================================
