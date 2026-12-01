//! Taking a side of a conflicted file (A11, specs/TakeFile.tla), without
//! the UI: a path resolved since the menu opened is refused and nothing
//! runs (never `git rm`); a side that deleted the file is taken as the
//! delete; an edit since the stop is seen; a binary conflict says so; a
//! cherry-pick's banner names the commit from the loaded history.

use std::path::{Path, PathBuf};
use std::process::Command;

use githago::git::{DiffSource, Snapshot};
use githago::hunks::Take;
use githago::operation;

fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let (good, out) = git(dir, args);
    assert!(good, "git {args:?}");
    out
}

/// A merge of feature/x into main stopped on `a.txt` (ours / theirs), and
/// on `b.txt`, which feature/x deleted and main changed.
fn conflicted(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-take-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    ok(&dir, &["init", "--quiet", "-b", "main"]);
    ok(&dir, &["config", "user.name", "Test"]);
    ok(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("a.txt"), "base\n").unwrap();
    std::fs::write(dir.join("b.txt"), "base\n").unwrap();
    ok(&dir, &["add", "."]);
    ok(&dir, &["commit", "--quiet", "-m", "First"]);
    ok(&dir, &["switch", "--quiet", "-c", "feature/x"]);
    std::fs::write(dir.join("a.txt"), "theirs\n").unwrap();
    ok(&dir, &["rm", "--quiet", "b.txt"]);
    ok(&dir, &["commit", "--quiet", "-am", "Theirs"]);
    ok(&dir, &["switch", "--quiet", "main"]);
    std::fs::write(dir.join("a.txt"), "ours\n").unwrap();
    std::fs::write(dir.join("b.txt"), "ours\n").unwrap();
    ok(&dir, &["commit", "--quiet", "-am", "Ours"]);
    let (merged, _) = git(&dir, &["merge", "--quiet", "feature/x"]);
    assert!(!merged, "the merge stops");
    dir
}

#[test]
fn a_path_resolved_since_is_refused_not_deleted() {
    let dir = conflicted("resolved");
    // Resolved outside (a terminal) while the menu was open: as ours,
    // which equals HEAD, so `git rm` would have gone through.
    ok(&dir, &["checkout", "--ours", "--", "a.txt"]);
    ok(&dir, &["add", "a.txt"]);
    for take in [Take::Ours, Take::Theirs] {
        let err = operation::take_file(&dir, "a.txt", take, None).unwrap_err();
        assert_eq!(err, "a.txt is no longer in conflict, so nothing was taken.");
    }
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "ours\n", "the file is still there");
    let status = ok(&dir, &["status", "--porcelain", "--", "a.txt"]);
    assert!(!status.starts_with('D'), "not deleted: {status}");
    assert!(!operation::side_deleted(&dir, "a.txt", Take::Ours));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_side_that_deleted_the_file_is_taken_as_the_delete() {
    let dir = conflicted("deleted");
    assert!(operation::side_deleted(&dir, "b.txt", Take::Theirs));
    assert!(!operation::side_deleted(&dir, "b.txt", Take::Ours));
    operation::take_file(&dir, "b.txt", Take::Theirs, None).unwrap();
    assert!(!dir.join("b.txt").exists());
    // And the other one, whole.
    // An editor saves after the check: the take refuses and keeps the save.
    let checked = operation::file_id(&dir, "a.txt");
    std::fs::write(dir.join("a.txt"), "saved by the editor\n").unwrap();
    let err = operation::take_file(&dir, "a.txt", Take::Theirs, checked.as_deref()).unwrap_err();
    assert!(err.contains("changed since it was checked"), "{err}");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "saved by the editor\n");
    operation::take_file(&dir, "a.txt", Take::Theirs, None).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "theirs\n");
    assert_eq!(operation::unmerged(&dir).unwrap(), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_since_the_stop_is_seen() {
    let dir = conflicted("edited");
    // As git wrote it: no confirm.
    assert!(!operation::edited_since_stop(&dir, "a.txt"));
    assert!(!operation::edited_since_stop(&dir, "b.txt"), "a modify/delete conflict keeps the side that changed it");
    // Edited before githago ever read the conflict: still seen, as
    // nothing is remembered from a read (specs/TakeConfirm.tla).
    std::fs::write(dir.join("a.txt"), "my own resolution\n").unwrap();
    assert!(operation::edited_since_stop(&dir, "a.txt"));
    std::fs::write(dir.join("b.txt"), "ours, edited\n").unwrap();
    assert!(operation::edited_since_stop(&dir, "b.txt"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_binary_conflict_says_so() {
    let dir = std::env::temp_dir().join(format!("githago-take-file-binary-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    ok(&dir, &["init", "--quiet", "-b", "main"]);
    ok(&dir, &["config", "user.name", "Test"]);
    ok(&dir, &["config", "user.email", "test@example.com"]);
    std::fs::write(dir.join("p.bin"), b"\0base").unwrap();
    ok(&dir, &["add", "."]);
    ok(&dir, &["commit", "--quiet", "-m", "First"]);
    ok(&dir, &["switch", "--quiet", "-c", "feature/x"]);
    std::fs::write(dir.join("p.bin"), b"\0theirs").unwrap();
    ok(&dir, &["commit", "--quiet", "-am", "Theirs"]);
    ok(&dir, &["switch", "--quiet", "main"]);
    std::fs::write(dir.join("p.bin"), b"\0ours").unwrap();
    ok(&dir, &["commit", "--quiet", "-am", "Ours"]);
    assert!(!git(&dir, &["merge", "--quiet", "feature/x"]).0);
    let patch = DiffSource::Conflict("p.bin".into()).load(&dir).unwrap();
    let files = githago::hunks::parse(patch.as_bytes());
    assert_eq!(files.len(), 1);
    assert!(files[0].binary, "{patch}");
    assert_eq!(files[0].hunks.len(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cherry_pick_is_named_from_the_loaded_history() {
    let dir = conflicted("pick");
    ok(&dir, &["merge", "--abort"]);
    let id = ok(&dir, &["rev-parse", "feature/x"]);
    assert!(!git(&dir, &["cherry-pick", &id]).0, "the pick stops");
    let snapshot = Snapshot::load_upto(&dir, 100).unwrap();
    let op = snapshot.operation.expect("a cherry-pick in progress");
    assert_eq!(op.other, format!("{} “Theirs”", &id[..7]));
    assert_eq!(op.head, "main");
    let _ = std::fs::remove_dir_all(&dir);
}
