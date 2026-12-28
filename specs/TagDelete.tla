---- MODULE TagDelete ----
\* The tag menu's "Delete here and on <remote>" (docs/design/tag-menu.md
\* section 3.4): `tag_menu::confirm_delete` reads `git::tag_facts` (the
\* local tag's object `oid`) and `Store::remote_tag` (the cached remote
\* read), shows the alert, then `Store::delete_tag` (src/store.rs) runs in
\* run_then's busy gate:
\*
\*   TagOp::DeleteRemote (git push --delete <remote> refs/tags/<name>)
\*   then TagOp::Delete (git update-ref -d refs/tags/<name> <oid>)
\*
\* two git processes. Between the menu's read and each of them, something
\* outside githago (a terminal `git tag -f`, another clone's push) can move
\* the local tag or the remote's (OutsideLocal, OutsideRemote). The remote
\* may also hold a different tag of the name from the start (another
\* clone tagged first); the alert says "<remote> has it too" for any
\* RemoteTag::Has(_), and offers the remote delete when the cache is Unknown.
\*
\* The promises:
\*  - HonestError: when the delete ends with "Nothing was deleted" (both
\*    TagOp::Delete messages, and DeleteRemote's "Nothing was deleted
\*    here"), githago deleted nothing, here or there.
\*  - RemoteOnlyItsOwn: on the remote, githago deletes only the tag the user
\*    is deleting here (the object the menu read), never another of the name.
\*
\* LocalFirst = FALSE, Lease = FALSE: the code as written (remote first,
\* unconditional push --delete). TagDeleteAsWritten.cfg, ...AsWrittenOther.cfg.
\* LocalFirst = TRUE, Lease = TRUE: a suggested fix. The local
\* compare-and-delete runs first; then `git push --force-with-lease=
\* refs/tags/<name>:<oid> --delete`; a remote refusal keeps the local delete
\* as an undo step and says "Deleted here; couldn't delete on <remote>".
EXTENDS Integers

CONSTANTS LocalFirst, Lease, MaxOutside

\* Objects: "a" is the one the menu read; "b" is another of the same name.
Objs == {"a", "b"}
None == "none"

VARIABLES
    local,      \* refs/tags/<name> here
    remote,     \* refs/tags/<name> on the remote
    pc,         \* "remote" | "local" | "done" (the step about to run), "start"
    msg,        \* "" | "ok" | "nothingDeleted" | "hereOnly" (the error bar's claim)
    delLocal,   \* ghost: githago deleted the local tag
    delRemote,  \* ghost: githago deleted the remote's tag
    delOther,   \* ghost: the remote's tag githago deleted was not "a"
    recorded,   \* the undo step was recorded (History::record)
    outside     \* outside moves (bound)

vars == <<local, remote, pc, msg, delLocal, delRemote, delOther, recorded, outside>>

Init ==
    /\ local = "a"
    /\ remote \in Objs \cup {None}
    /\ pc = "start" /\ msg = ""
    /\ delLocal = FALSE /\ delRemote = FALSE /\ delOther = FALSE
    /\ recorded = FALSE /\ outside = 0

\* run_then's `start` on the blocking thread: the first git process.
Begin ==
    /\ pc = "start"
    /\ pc' = IF LocalFirst THEN "local" ELSE "remote"
    /\ UNCHANGED <<local, remote, msg, delLocal, delRemote, delOther, recorded, outside>>

\* TagOp::DeleteRemote: `git push --delete` (as written: whatever the remote
\* holds; "remote ref does not exist" counts as deleted). With the lease:
\* refused unless the remote holds "a" (or nothing). The remote can also
\* refuse (a hook, the network).
RemoteDel ==
    /\ pc = "remote"
    /\ \/ \* deleted (or already absent)
          /\ (Lease => remote \in {"a", None})
          /\ remote' = None
          /\ delRemote' = (delRemote \/ remote /= None)
          /\ delOther' = (delOther \/ remote = "b")
          /\ IF LocalFirst
               THEN /\ pc' = "done" /\ msg' = "ok"
               ELSE /\ pc' = "local" /\ UNCHANGED msg
       \/ \* refused
          /\ UNCHANGED <<remote, delRemote, delOther>>
          /\ pc' = "done"
          /\ msg' = IF LocalFirst THEN "hereOnly" ELSE "nothingDeleted"
    /\ UNCHANGED <<local, delLocal, recorded, outside>>

\* TagOp::Delete: `git update-ref -d refs/tags/<name> a`, a compare-and-delete.
LocalDel ==
    /\ pc = "local"
    /\ IF local = "a"
         THEN /\ local' = None /\ delLocal' = TRUE /\ recorded' = TRUE
              /\ IF LocalFirst
                   THEN /\ pc' = "remote" /\ UNCHANGED msg
                   ELSE /\ pc' = "done" /\ msg' = "ok"
         ELSE \* "moved since the menu opened" / "already gone. Nothing was deleted."
              /\ UNCHANGED <<local, delLocal, recorded>>
              /\ pc' = "done" /\ msg' = "nothingDeleted"
    /\ UNCHANGED <<remote, delRemote, delOther, outside>>

\* Outside githago: `git tag -f <name>` here, or another clone moves the
\* remote's tag, at any time.
OutsideLocal ==
    /\ outside < MaxOutside
    /\ local' \in (Objs \cup {None}) \ {local}
    /\ outside' = outside + 1
    /\ UNCHANGED <<remote, pc, msg, delLocal, delRemote, delOther, recorded>>

OutsideRemote ==
    /\ outside < MaxOutside
    /\ remote' \in (Objs \cup {None}) \ {remote}
    /\ outside' = outside + 1
    /\ UNCHANGED <<local, pc, msg, delLocal, delRemote, delOther, recorded>>

Next == Begin \/ RemoteDel \/ LocalDel \/ OutsideLocal \/ OutsideRemote

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ local \in Objs \cup {None} /\ remote \in Objs \cup {None}
    /\ pc \in {"start", "remote", "local", "done"}
    /\ msg \in {"", "ok", "nothingDeleted", "hereOnly"}
    /\ delLocal \in BOOLEAN /\ delRemote \in BOOLEAN /\ delOther \in BOOLEAN
    /\ recorded \in BOOLEAN /\ outside \in 0..MaxOutside

HonestError ==
    /\ msg = "nothingDeleted" => (~delLocal /\ ~delRemote)
    /\ msg = "hereOnly" => (delLocal /\ recorded /\ ~delRemote)

RemoteOnlyItsOwn == ~delOther
====
