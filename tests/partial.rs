//! Partial staging's operation (A4), as the diff's header and hunk actions
//! run it (`operation::apply_part`): selected lines staged; an untracked
//! file staged in part (intent-to-add, then the lines), a deleted file
//! staged in part, a file with no newline at its end, CRLF lines, and a
//! renamed staged file seen as renamed. nsh's line selection is pointer-only, so
//! the selection is given as nsh reports it (lines of the diff's texts).

use std::path::{Path, PathBuf};
use std::process::Command;

use githago::git::DiffSource;
use githago::hunks::{Apply, Pick, Side};
use githago::operation::{Follow, apply_part};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("githago-partial-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    dir
}

fn commit(dir: &Path, file: &str, contents: &[u8]) {
    std::fs::write(dir.join(file), contents).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "c"]);
}

/// Applies `pick` of `source`'s diff as the UI does: the diff as shown.
fn apply(dir: &Path, source: &DiffSource, pick: Pick, how: Apply) -> Result<Follow, String> {
    let shown = source.load(dir).unwrap();
    apply_part(dir, source, &shown, &pick, how, "lines")
}

#[test]
fn stage_selected_lines() {
    let dir = repo("lines");
    commit(&dir, "a.txt", b"x\ny\n");
    std::fs::write(dir.join("a.txt"), "x\n1\n2\n3\ny\n").unwrap();
    // The middle added line, on the new side (texts: x 1 2 3 y).
    let follow =
        apply(&dir, &DiffSource::Unstaged("a.txt".into()), Pick::Lines { side: Side::New, start: 2, end: 2 }, Apply::Stage).unwrap();
    assert_eq!(follow, Follow::Stay);
    assert_eq!(git(&dir, &["show", ":a.txt"]), "x\n2\ny\n", "the index has exactly that line added");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "x\n1\n2\n3\ny\n", "the work tree is untouched");
    // A selection of context only stages nothing.
    let follow =
        apply(&dir, &DiffSource::Unstaged("a.txt".into()), Pick::Lines { side: Side::Old, start: 0, end: 0 }, Apply::Stage).unwrap();
    assert_eq!(follow, Follow::Stay);
    assert_eq!(git(&dir, &["show", ":a.txt"]), "x\n2\ny\n");
    // Unstage it again by its line on the staged diff's new side.
    apply(&dir, &DiffSource::Staged("a.txt".into()), Pick::Lines { side: Side::New, start: 1, end: 1 }, Apply::Unstage).unwrap();
    assert_eq!(git(&dir, &["show", ":a.txt"]), "x\ny\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn edge_files() {
    let dir = repo("edges");
    commit(&dir, "keep.txt", b"keep\n");

    // Untracked: intent-to-add, then only the chosen line; the diff
    // follows the file to its unstaged side.
    std::fs::write(dir.join("new.txt"), "a\nb\nc\n").unwrap();
    let follow =
        apply(&dir, &DiffSource::Untracked("new.txt".into()), Pick::Lines { side: Side::New, start: 1, end: 1 }, Apply::Stage).unwrap();
    assert_eq!(follow, Follow::Open(DiffSource::Unstaged("new.txt".into())));
    assert_eq!(git(&dir, &["show", ":new.txt"]), "b\n");

    // Deleted: part of a deletion staged keeps the file with the rest.
    commit(&dir, "gone.txt", b"1\n2\n3\n");
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    apply(&dir, &DiffSource::Unstaged("gone.txt".into()), Pick::Lines { side: Side::Old, start: 0, end: 0 }, Apply::Stage).unwrap();
    assert_eq!(git(&dir, &["show", ":gone.txt"]), "2\n3\n");

    // No newline at the end: staging a line added after the last one.
    commit(&dir, "end.txt", b"x");
    std::fs::write(dir.join("end.txt"), "x\ny\nz").unwrap();
    // Texts' new side: x y z; stage `y` only.
    apply(&dir, &DiffSource::Unstaged("end.txt".into()), Pick::Lines { side: Side::New, start: 1, end: 1 }, Apply::Stage).unwrap();
    assert_eq!(git(&dir, &["show", ":end.txt"]), "x\ny\n");

    // CRLF lines are applied as they are.
    commit(&dir, "crlf.txt", b"a\r\nb\r\nc\r\n");
    std::fs::write(dir.join("crlf.txt"), "a\r\nB\r\nc\r\n").unwrap();
    apply(&dir, &DiffSource::Unstaged("crlf.txt".into()), Pick::Hunk(0), Apply::Stage).unwrap();
    assert_eq!(git(&dir, &["show", ":crlf.txt"]).as_bytes(), b"a\r\nB\r\nc\r\n");

    // A renamed staged file: the status says so, and the diff offers no
    // hunk actions for it (`Shown::refusal`), in the stated words.
    git(&dir, &["mv", "keep.txt", "moved.txt"]);
    let (staged, _) = githago::git::status(&dir).unwrap();
    assert!(staged.iter().any(|f| f.path == "moved.txt" && f.change == githago::git::Change::Renamed), "{staged:?}");
    assert_eq!(githago::hunks::Refusal::Renamed.message(), "Renamed: unstage the whole file to split it");
    let _ = std::fs::remove_dir_all(&dir);
}
