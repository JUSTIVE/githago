//! What the history's context menu does to a commit. Each action is one
//! `git` command, or a non-interactive `git rebase -i` whose todo list the
//! app writes, for rewording, dropping and moving commits. A rewrite that
//! stops on a conflict is aborted, so the repository is left as it was: the
//! user asked to change one commit, not to run a rebase. A cherry-pick,
//! revert or rebase onto that stops is left in progress, for the banner's
//! Continue or Abort (docs/design/everyday-git-2.md, A11).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::git::{RefName, git, git_env, git_with_input};
use crate::undo::Kind;

/// How `git reset` moves the branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    /// Keep the index and the work tree.
    Soft,
    /// Keep the work tree, reset the index.
    Mixed,
    /// Throw both away.
    Hard,
}

impl ResetMode {
    fn flag(self) -> &'static str {
        match self {
            Self::Soft => "--soft",
            Self::Mixed => "--mixed",
            Self::Hard => "--hard",
        }
    }
}

/// An action on commit `id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitAction {
    /// Check the commit out with a detached HEAD.
    Checkout,
    /// Check out a local branch that points at the commit.
    CheckoutBranch(String),
    /// Check out the tag of this name, HEAD detached at its commit
    /// (docs/design/tag-menu.md).
    CheckoutTag(String),
    /// Check out remote branch `origin/x` as a new local `x` tracking it
    /// (the palette, when no local `x` exists).
    CheckoutTracking(String),
    /// A new worktree beside the repository, at the commit.
    CreateWorktree,
    CreateBranch(String),
    CherryPick,
    /// Rebase the checked-out branch onto the commit.
    RebaseOnto,
    Reset(ResetMode),
    Revert,
    /// Give the commit a new message.
    Reword(String),
    Drop,
    /// Swap the commit with its child (newer).
    MoveUp,
    /// Swap the commit with its parent (older).
    MoveDown,
    CreateTag(String),
    CreateAnnotatedTag {
        name: String,
        message: String,
    },
    /// Write the commit as a patch file (`git format-patch`).
    SavePatch(PathBuf),
}

impl CommitAction {
    /// Runs the action on commit `id`.
    ///
    /// # Errors
    ///
    /// git's reason.
    pub fn run(&self, root: &Path, id: &str) -> Result<(), String> {
        let merge = is_merge(root, id);
        match self {
            Self::Checkout => git(root, &["checkout", "--detach", id]).map(drop),
            // `--`: the name is a branch, never a path.
            Self::CheckoutBranch(name) => git(root, &["checkout", name, "--"]).map(drop),
            Self::CheckoutTag(name) => git(root, &["checkout", "--detach", &format!("refs/tags/{name}"), "--"]).map(drop),
            Self::CheckoutTracking(remote) => git(root, &["checkout", "--track", remote, "--"]).map(drop),
            Self::CreateWorktree => {
                let path = worktree_path(root, id)?;
                git(root, &["worktree", "add", "--detach", &path.to_string_lossy(), id]).map(drop)
            }
            // Checked, and after `--`: a typed name is never read as an option.
            Self::CreateBranch(name) => {
                let name = RefName::Branch.verify(root, name)?;
                git(root, &["branch", "--", &name, id]).map(drop)
            }
            Self::CherryPick => {
                let args = if merge { vec!["cherry-pick", "-m", "1", id] } else { vec!["cherry-pick", id] };
                stops(root, git_env(root, &args, NO_EDITOR))
            }
            Self::RebaseOnto => stops(root, git_env(root, &["rebase", "--autostash", id], NO_EDITOR)),
            Self::Reset(mode) => git(root, &["reset", mode.flag(), id]).map(drop),
            Self::Revert => {
                let args = if merge { vec!["revert", "--no-edit", "-m", "1", id] } else { vec!["revert", "--no-edit", id] };
                stops(root, git_env(root, &args, NO_EDITOR))
            }
            Self::Reword(message) => reword(root, id, message),
            Self::Drop => rewrite(root, id, Edit::Drop),
            Self::MoveUp => rewrite(root, id, Edit::MoveUp),
            Self::MoveDown => rewrite(root, id, Edit::MoveDown),
            Self::CreateTag(name) => {
                let name = RefName::Tag.verify(root, name)?;
                git(root, &["tag", "--", &name, id]).map(drop)
            }
            Self::CreateAnnotatedTag { name, message } => {
                let name = RefName::Tag.verify(root, name)?;
                git(root, &["tag", "-a", "-m", message, "--", &name, id]).map(drop)
            }
            Self::SavePatch(to) => {
                let patch = git(root, &["format-patch", "-1", "--stdout", id])?;
                std::fs::write(to, patch).map_err(|e| format!("{}: {e}", to.display()))
            }
        }
    }
}

impl CommitAction {
    /// How Undo moves HEAD back after this action, and what to call it
    /// ("drop of 1a2b3c4"); `None` for one that leaves HEAD where it is.
    pub fn undo(&self, id: &str) -> Option<(String, Kind)> {
        let short = &id[..id.len().min(7)];
        let (what, kind) = match self {
            Self::Checkout => (format!("checkout of {short}"), Kind::Checkout),
            Self::CheckoutBranch(name) | Self::CheckoutTag(name) => (format!("checkout of {name}"), Kind::Checkout),
            Self::CheckoutTracking(remote) => (format!("checkout of {remote}"), Kind::Checkout),
            Self::CherryPick => (format!("cherry pick of {short}"), Kind::Keep),
            Self::RebaseOnto => (format!("rebase onto {short}"), Kind::Keep),
            Self::Reset(ResetMode::Soft) => (format!("soft reset to {short}"), Kind::Soft),
            Self::Reset(ResetMode::Mixed) => (format!("mixed reset to {short}"), Kind::Mixed),
            Self::Reset(ResetMode::Hard) => (format!("hard reset to {short}"), Kind::Keep),
            Self::Revert => (format!("revert of {short}"), Kind::Keep),
            Self::Reword(_) => (format!("message edit of {short}"), Kind::Keep),
            Self::Drop => (format!("drop of {short}"), Kind::Keep),
            Self::MoveUp | Self::MoveDown => (format!("move of {short}"), Kind::Keep),
            Self::CreateWorktree | Self::CreateBranch(_) | Self::CreateTag(_) | Self::CreateAnnotatedTag { .. } | Self::SavePatch(_) => {
                return None;
            }
        };
        Some((what, kind))
    }
}

/// How many commits are on HEAD after `id` (`id..HEAD`): what a reset,
/// rebase or rewrite of `id` touches.
pub fn commits_after(root: &Path, id: &str) -> Option<usize> {
    git(root, &["rev-list", "--count", &format!("{id}..HEAD")]).ok()?.trim().parse().ok()
}

/// Whether the commit can be rewritten in place: an ancestor of HEAD with
/// no merge between it and HEAD (the app's rebase keeps history linear).
pub fn rewritable(root: &Path, id: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", id, "HEAD"]).is_ok() && range(root, id).is_ok()
}

/// A web page of the commit on `origin`, for GitHub-style hosts.
pub fn commit_url(root: &Path, id: &str) -> Option<String> {
    let remote = git(root, &["remote", "get-url", "origin"]).ok()?;
    web_url(remote.trim()).map(|base| format!("{base}/commit/{id}"))
}

/// `git@github.com:o/r.git` or `https://github.com/o/r.git` as
/// `https://github.com/o/r`.
pub fn web_url(remote: &str) -> Option<String> {
    let rest = if let Some(rest) = remote.strip_prefix("git@") {
        rest.replacen(':', "/", 1)
    } else if let Some(rest) = remote.strip_prefix("ssh://git@") {
        rest.to_owned()
    } else {
        let rest = remote.strip_prefix("https://").or_else(|| remote.strip_prefix("http://"))?;
        // Credentials in the URL are not part of the page's address.
        rest.rsplit_once('@').map_or(rest, |(_, host)| host).to_owned()
    };
    Some(format!("https://{}", rest.trim_end_matches('/').trim_end_matches(".git")))
}

fn is_merge(root: &Path, id: &str) -> bool {
    git(root, &["rev-list", "--parents", "-n", "1", id]).is_ok_and(|l| l.split_whitespace().count() > 2)
}

fn worktree_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let parent = root.parent().ok_or("The repository has no parent folder")?;
    let short = &id[..id.len().min(7)];
    let path = parent.join(format!("{name}-{short}"));
    if path.exists() { Err(format!("{} already exists", path.display())) } else { Ok(path) }
}

/// No editor waits for a message.
const NO_EDITOR: &[(&str, &str)] = &[("GIT_EDITOR", "true")];

/// An operation the user started that stopped on conflicts is left in
/// progress: not an error (the banner says so).
fn stops(root: &Path, result: Result<String, String>) -> Result<(), String> {
    match result {
        Ok(_) => Ok(()),
        Err(_) if crate::operation::in_progress(root) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Aborts a `what` (`rebase`) that stopped, and says so with git's
/// reason: githago's own rewrites only (Reword, Drop, Move up, Move down).
fn abort(root: &Path, what: &str, error: String) -> String {
    let stopped = git(root, &[what, "--abort"]).is_ok();
    if stopped { format!("{error}\n\nThe {what} stopped on a conflict and was undone.") } else { error }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edit {
    Drop,
    MoveUp,
    MoveDown,
    Reword,
}

/// The commits from `id` to HEAD, oldest first, refusing merges.
fn range(root: &Path, id: &str) -> Result<Vec<String>, String> {
    let lines = git(root, &["rev-list", "--reverse", "--parents", "--ancestry-path", &format!("{id}^..HEAD")])
        .or_else(|_| git(root, &["rev-list", "--reverse", "--parents", "HEAD"]))?;
    let mut ids = Vec::new();
    for line in lines.lines() {
        let mut fields = line.split_whitespace();
        let Some(commit) = fields.next() else { continue };
        if fields.count() > 1 {
            return Err("There is a merge between this commit and HEAD; rewrite it with an interactive rebase.".into());
        }
        ids.push(commit.to_owned());
    }
    // From the root, rev-list lists everything; start at the commit.
    let start = ids.iter().position(|c| c.starts_with(id) || id.starts_with(c.as_str())).ok_or("Not on this branch")?;
    Ok(ids.split_off(start))
}

fn parent_of(root: &Path, id: &str) -> Option<String> {
    git(root, &["rev-parse", "--verify", "--quiet", &format!("{id}^")]).ok().map(|s| s.trim().to_owned())
}

/// The todo list of a rebase from `base` (`None`: from the root) that
/// makes `edit` to `id`, given the commits after `base`, oldest first.
fn todo(commits: &[String], id: &str, edit: Edit, message_file: Option<&Path>) -> Result<String, String> {
    let mut lines: Vec<String> = commits.iter().map(|c| format!("pick {c}")).collect();
    let at = commits.iter().position(|c| c == id).ok_or("The commit is not in the range")?;
    match edit {
        Edit::Drop => {
            lines.remove(at);
        }
        Edit::MoveUp => {
            if at + 1 >= lines.len() {
                return Err("The newest commit cannot move up".into());
            }
            lines.swap(at, at + 1);
        }
        Edit::MoveDown => {
            if at == 0 {
                return Err("The oldest commit cannot move down".into());
            }
            lines.swap(at, at - 1);
        }
        Edit::Reword => {
            let file = message_file.ok_or("No message")?;
            lines.insert(at + 1, format!("exec git commit --amend --allow-empty --quiet -F '{}'", file.display()));
        }
    }
    Ok(lines.join("\n") + "\n")
}

fn reword(root: &Path, id: &str, message: &str) -> Result<(), String> {
    if message.trim().is_empty() {
        return Err("A commit needs a message.".into());
    }
    let head = git(root, &["rev-parse", "HEAD"])?;
    if head.trim() == id {
        // The newest commit: amend its message alone, whatever is staged.
        return git_with_input(root, &["commit", "--amend", "--only", "--allow-empty", "--quiet", "-F", "-"], message).map(drop);
    }
    let file = temp_file("message", message)?;
    let result = rewrite_with(root, id, Edit::Reword, Some(&file));
    let _ = std::fs::remove_file(file);
    result
}

fn rewrite(root: &Path, id: &str, edit: Edit) -> Result<(), String> {
    rewrite_with(root, id, edit, None)
}

fn rewrite_with(root: &Path, id: &str, edit: Edit, message_file: Option<&Path>) -> Result<(), String> {
    let id = git(root, &["rev-parse", id])?.trim().to_owned();
    // Moving down swaps with the parent, so the rebase starts below it.
    let first = if edit == Edit::MoveDown { parent_of(root, &id).ok_or("The oldest commit cannot move down")? } else { id.clone() };
    let commits = range(root, &first)?;
    let base = parent_of(root, &first);
    let list = todo(&commits, &id, edit, message_file)?;
    let todo_file = temp_file("todo", &list)?;
    let mut args = vec!["rebase", "-i", "--autostash", "--quiet"];
    match &base {
        Some(base) => args.push(base),
        None => args.push("--root"),
    }
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(&args)
        .env("GIT_SEQUENCE_EDITOR", format!("cp '{}'", todo_file.display()))
        .env("GIT_EDITOR", "true")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git: {e}"));
    let _ = std::fs::remove_file(&todo_file);
    let out = out?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(abort(root, "rebase", err))
    }
}

fn temp_file(kind: &str, contents: &str) -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let path = std::env::temp_dir().join(format!("githago-{kind}-{}-{nanos}", std::process::id()));
    std::fs::write(&path, contents).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_urls() {
        assert_eq!(web_url("git@github.com:o/r.git").as_deref(), Some("https://github.com/o/r"));
        assert_eq!(web_url("https://github.com/o/r.git").as_deref(), Some("https://github.com/o/r"));
        assert_eq!(web_url("https://me:token@github.com/o/r").as_deref(), Some("https://github.com/o/r"));
        assert_eq!(web_url("ssh://git@host.example/o/r.git").as_deref(), Some("https://host.example/o/r"));
        assert_eq!(web_url("/local/path"), None);
    }

    #[test]
    fn todo_lists() {
        let c: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(todo(&c, "b", Edit::Drop, None).unwrap(), "pick a\npick c\n");
        assert_eq!(todo(&c, "b", Edit::MoveUp, None).unwrap(), "pick a\npick c\npick b\n");
        assert_eq!(todo(&c, "b", Edit::MoveDown, None).unwrap(), "pick b\npick a\npick c\n");
        assert!(todo(&c, "c", Edit::MoveUp, None).is_err());
        assert!(todo(&c, "a", Edit::MoveDown, None).is_err());
        let reword = todo(&c, "a", Edit::Reword, Some(Path::new("/tmp/m"))).unwrap();
        assert_eq!(reword.lines().nth(1), Some("exec git commit --amend --allow-empty --quiet -F '/tmp/m'"));
    }

    fn repo(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("githago-actions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        for n in ["one", "two", "three"] {
            std::fs::write(dir.join(format!("{n}.txt")), n).unwrap();
            git(&dir, &["add", "."]).unwrap();
            git(&dir, &["commit", "--quiet", "-m", n]).unwrap();
        }
        dir
    }

    fn subjects(dir: &Path) -> Vec<String> {
        git(dir, &["log", "--format=%s"]).unwrap().lines().map(str::to_owned).collect()
    }

    fn id_of(dir: &Path, subject: &str) -> String {
        git(dir, &["log", "--all", "--format=%H", &format!("--grep=^{subject}$")]).unwrap().lines().next().unwrap_or_default().to_owned()
    }

    #[test]
    fn rewrites_history() {
        let dir = repo("rewrite");
        // A staged change survives the rebases (autostash).
        std::fs::write(dir.join("wip.txt"), "wip").unwrap();
        git(&dir, &["add", "wip.txt"]).unwrap();

        CommitAction::Reword("TWO".into()).run(&dir, &id_of(&dir, "two")).unwrap();
        assert_eq!(subjects(&dir), ["three", "TWO", "one"]);
        CommitAction::Reword("THREE".into()).run(&dir, &id_of(&dir, "three")).unwrap();
        assert_eq!(subjects(&dir), ["THREE", "TWO", "one"]);
        CommitAction::MoveUp.run(&dir, &id_of(&dir, "TWO")).unwrap();
        assert_eq!(subjects(&dir), ["TWO", "THREE", "one"]);
        CommitAction::MoveDown.run(&dir, &id_of(&dir, "THREE")).unwrap();
        assert_eq!(subjects(&dir), ["TWO", "one", "THREE"]);
        CommitAction::Drop.run(&dir, &id_of(&dir, "one")).unwrap();
        assert_eq!(subjects(&dir), ["TWO", "THREE"]);
        assert!(!dir.join("one.txt").exists());
        assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]).unwrap().trim(), "wip.txt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn branches_tags_resets_and_reverts() {
        let dir = repo("refs");
        let one = id_of(&dir, "one");
        CommitAction::CreateBranch("feature".into()).run(&dir, &one).unwrap();
        CommitAction::CreateTag("v1".into()).run(&dir, &one).unwrap();
        CommitAction::CreateAnnotatedTag { name: "v1a".into(), message: "First".into() }.run(&dir, &one).unwrap();
        assert_eq!(git(&dir, &["rev-parse", "feature"]).unwrap().trim(), one);
        assert_eq!(git(&dir, &["rev-parse", "v1^{commit}"]).unwrap().trim(), one);
        assert_eq!(git(&dir, &["tag", "-l", "-n1", "v1a"]).unwrap().split_whitespace().last(), Some("First"));

        CommitAction::Revert.run(&dir, &id_of(&dir, "three")).unwrap();
        assert!(subjects(&dir)[0].starts_with("Revert"));
        CommitAction::Reset(ResetMode::Hard).run(&dir, &id_of(&dir, "two")).unwrap();
        assert_eq!(subjects(&dir), ["two", "one"]);

        CommitAction::CheckoutBranch("feature".into()).run(&dir, "feature").unwrap();
        CommitAction::CherryPick.run(&dir, &id_of(&dir, "two")).unwrap();
        assert_eq!(subjects(&dir), ["two", "one"]);
        CommitAction::Checkout.run(&dir, &one).unwrap();
        assert!(git(&dir, &["symbolic-ref", "-q", "HEAD"]).is_err(), "detached");

        let patch = dir.join("p.patch");
        CommitAction::SavePatch(patch.clone()).run(&dir, &one).unwrap();
        assert!(std::fs::read_to_string(&patch).unwrap().contains("Subject: [PATCH] one"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn typed_names_are_checked_before_git_reads_them() {
        let dir = repo("names");
        let one = id_of(&dir, "one");
        for bad in ["-d", "a..b", "with space", "", "  ", "x@{1}", "-f"] {
            assert!(CommitAction::CreateBranch(bad.into()).run(&dir, &one).is_err(), "branch {bad:?}");
            assert!(CommitAction::CreateTag(bad.into()).run(&dir, &one).is_err(), "tag {bad:?}");
            assert!(
                CommitAction::CreateAnnotatedTag { name: bad.into(), message: "m".into() }.run(&dir, &one).is_err(),
                "annotated tag {bad:?}"
            );
        }
        assert_eq!(git(&dir, &["branch", "--list"]).unwrap().trim(), "* main");
        assert_eq!(git(&dir, &["tag", "--list"]).unwrap(), "");
        // A message that looks like an option is still a message.
        CommitAction::CreateAnnotatedTag { name: "v2".into(), message: "-d".into() }.run(&dir, &one).unwrap();
        assert_eq!(git(&dir, &["tag", "-l", "-n1", "v2"]).unwrap().split_whitespace().last(), Some("-d"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A cherry-pick the user started that conflicts is left in progress
    /// for the banner (A11), and its Abort takes it back.
    #[test]
    fn a_conflicting_cherry_pick_is_left_in_progress() {
        let dir = repo("conflict");
        git(&dir, &["checkout", "--quiet", "-b", "side", &id_of(&dir, "one")]).unwrap();
        std::fs::write(dir.join("two.txt"), "other").unwrap();
        git(&dir, &["add", "."]).unwrap();
        git(&dir, &["commit", "--quiet", "-m", "side two"]).unwrap();
        CommitAction::CherryPick.run(&dir, &id_of(&dir, "two")).unwrap();
        assert!(crate::operation::in_progress(&dir), "left under way");
        assert_eq!(crate::operation::unmerged(&dir).unwrap(), ["two.txt"]);
        crate::operation::abort(&dir, crate::operation::Kind::CherryPick).unwrap();
        assert_eq!(git(&dir, &["status", "--porcelain"]).unwrap(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// githago's own rewrites still abort on a conflict: the user asked to
    /// change one commit, not to run a rebase.
    #[test]
    fn a_rewrite_that_conflicts_is_undone() {
        let dir = repo("rewrite-conflict");
        // `three` edits two.txt, so dropping `two` (which made it) conflicts.
        std::fs::write(dir.join("two.txt"), "two, then more").unwrap();
        git(&dir, &["commit", "--quiet", "-am", "more"]).unwrap();
        let head = git(&dir, &["rev-parse", "HEAD"]).unwrap();
        let err = CommitAction::Drop.run(&dir, &id_of(&dir, "two")).unwrap_err();
        assert!(err.contains("undone"), "{err}");
        assert!(!crate::operation::in_progress(&dir));
        assert_eq!(git(&dir, &["rev-parse", "HEAD"]).unwrap(), head);
        assert_eq!(git(&dir, &["status", "--porcelain"]).unwrap(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
