---- MODULE RemoteTagsCache ----
\* What the tag menu believes a remote holds (src/store.rs, RemoteTags):
\* `Store::read_remote_tags` runs `git ls-remote --tags` for each remote on a
\* blocking thread, outside the busy gate, and on landing replaces
\* `by_remote` whole. It starts on the tab's first tag menu
\* (`warm_remote_tags`) and after each fetch (`reread_remote_tags`: the
\* user's fetch's done, and the background fetch's Ok, which then starts the
\* operations that waited for it). One read at a time: a call while one
\* runs sets `again`, and the landing reads once more.
\* `Store::delete_tag` / `push_tag` (in the gate) change the remote, then
\* `note_remote_tag` writes the result into `by_remote` (only for a remote
\* already read).
\*
\* One remote, one tag. `truth` is what the remote holds; `cache` is
\* RemoteTag (Unknown / Has / Absent); the read task is `rpc` with what its
\* ls-remote saw in `seen`.
\*
\* The promise (CacheTrueAfterOwn): once githago's own push or delete
\* there has finished and no read is still to land after a later fetch,
\* the menu does not say the remote has the tag when it does not (Push ✓
\* disabled, the alert's "<remote> has it too"), nor that it lacks it when
\* githago has just pushed it. Outside changes to the remote are left out:
\* the cache only follows them at the next fetch, by design.
\*
\* Gen = FALSE: 0.1.47 (a landing read replaces whatever was noted since
\* it started). RemoteTagsCacheAsWritten.cfg must fail.
\* Gen = TRUE: the code since 0.1.48. `note_remote_tag` bumps
\* `RemoteTags.notes`; a read that started before it lands nothing and
\* reads again (that read also answers `again`, which it clears).
EXTENDS Integers

CONSTANTS Gen, MaxOps, MaxReads

VARIABLES
    truth,    \* the remote: "has" | "absent"
    cache,    \* "unknown" | "has" | "absent"
    rpc,      \* read task: "idle" | "list" (ls-remote to run) | "land"
    seen,     \* what its ls-remote returned
    again,    \* RemoteTags.again
    gen,      \* bumped by note_remote_tag (the fix only)
    rgen,     \* gen when the running read started
    opc,      \* the gated op: "idle" | "git" | "note"
    op,       \* "push" | "delete"
    ops,      \* bound
    reads     \* bound

vars == <<truth, cache, rpc, seen, again, gen, rgen, opc, op, ops, reads>>

Init ==
    /\ truth = "has" /\ cache = "unknown"
    /\ rpc = "idle" /\ seen = "absent" /\ again = FALSE
    /\ gen = 0 /\ rgen = 0
    /\ opc = "idle" /\ op = "delete" /\ ops = 0 /\ reads = 0

\* warm_remote_tags (a tag menu) or reread_remote_tags (a fetch ended):
\* read_remote_tags. A read running: `again`.
Ask ==
    /\ reads < MaxReads
    /\ reads' = reads + 1
    /\ IF rpc = "idle"
         THEN /\ rpc' = "list" /\ rgen' = gen /\ UNCHANGED again
         ELSE /\ again' = TRUE /\ UNCHANGED <<rpc, rgen>>
    /\ UNCHANGED <<truth, cache, seen, gen, opc, op, ops>>

\* The blocking thread's `git ls-remote --tags --refs -- <remote>`.
List ==
    /\ rpc = "list"
    /\ seen' = truth /\ rpc' = "land"
    /\ UNCHANGED <<truth, cache, again, gen, rgen, opc, op, ops, reads>>

\* Back on the engine thread: `t.by_remote = read...`, `reading = false`,
\* and `again` reads once more. With Gen, a read older than a note is
\* dropped and read again.
Land ==
    /\ rpc = "land"
    /\ IF Gen /\ rgen /= gen
         THEN /\ rpc' = "list" /\ rgen' = gen /\ again' = FALSE /\ UNCHANGED cache
         ELSE /\ cache' = seen
              /\ IF again THEN rpc' = "list" /\ rgen' = gen ELSE rpc' = "idle" /\ UNCHANGED rgen
              /\ again' = FALSE
    /\ UNCHANGED <<truth, seen, gen, opc, op, ops, reads>>

\* The menu's Push / the alert's "Delete here and on <remote>": run_then.
\* (Busy gate: one at a time. The read is not gated.)
Start ==
    /\ opc = "idle" /\ ops < MaxOps
    /\ op' \in {"push", "delete"}
    /\ opc' = "git" /\ ops' = ops + 1
    /\ UNCHANGED <<truth, cache, rpc, seen, again, gen, rgen, reads>>

\* TagOp::Push / TagOp::DeleteRemote on the blocking thread.
Git ==
    /\ opc = "git"
    /\ truth' = IF op = "push" THEN "has" ELSE "absent"
    /\ opc' = "note"
    /\ UNCHANGED <<cache, rpc, seen, again, gen, rgen, op, ops, reads>>

\* run_then's done: note_remote_tag (only a remote already read).
Note ==
    /\ opc = "note"
    /\ cache' = IF cache = "unknown" THEN "unknown" ELSE truth
    /\ gen' = IF Gen THEN gen + 1 ELSE gen
    /\ opc' = "idle"
    /\ UNCHANGED <<truth, rpc, seen, again, rgen, op, ops, reads>>

Next == Ask \/ List \/ Land \/ Start \/ Git \/ Note

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ truth \in {"has", "absent"} /\ cache \in {"unknown", "has", "absent"}
    /\ rpc \in {"idle", "list", "land"} /\ seen \in {"has", "absent"}
    /\ again \in BOOLEAN /\ opc \in {"idle", "git", "note"}
    /\ op \in {"push", "delete"} /\ ops \in 0..MaxOps /\ reads \in 0..MaxReads

\* With no op in flight and the remote changed only by githago, the cache is
\* unknown or true.
CacheTrueAfterOwn == opc = "idle" => cache \in {"unknown", truth}
====
