//! The repository, read through the `git` command line. Plain Rust with no
//! nsh in it: the UI calls [`Snapshot::load`] off the engine thread.

use std::path::{Path, PathBuf};
use std::process::Command;

/// One commit of the history.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Seconds since the Unix epoch.
    pub time: i64,
    pub summary: String,
    /// The refs that point here (`HEAD -> main`, `origin/main`, `tag: v1`).
    pub refs: Vec<String>,
}

impl Commit {
    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(7)]
    }

    /// The working tree's HEAD is at this commit.
    pub fn is_head(&self) -> bool {
        self.refs.iter().any(|r| r == "HEAD" || r.starts_with("HEAD -> "))
    }

    /// The names at this commit as the history shows them: HEAD's branch
    /// first, then the other branches, tags and remote branches. A remote
    /// branch at the same commit as a local one of its name (`main` and
    /// `origin/main`) folds into it. `remotes` tells remote branches from
    /// local ones with a slash in their name.
    pub fn decorations(&self, remotes: &[Ref]) -> Vec<Decoration> {
        let mut out: Vec<Decoration> = Vec::new();
        for r in &self.refs {
            let (kind, name, head) = if let Some(name) = r.strip_prefix("HEAD -> ") {
                (RefKind::Local, name, true)
            } else if r == "HEAD" || r.ends_with("/HEAD") {
                continue;
            } else if let Some(name) = r.strip_prefix("tag: ") {
                (RefKind::Tag, name, false)
            } else if remotes.iter().any(|x| x.name == *r) {
                (RefKind::Remote, r.as_str(), false)
            } else {
                (RefKind::Local, r.as_str(), false)
            };
            out.push(Decoration { kind, name: name.to_owned(), head, remote_too: false });
        }
        // A remote branch tracking a local one here shows on the local chip.
        let locals: Vec<String> = out.iter().filter(|d| d.kind == RefKind::Local).map(|d| d.name.clone()).collect();
        for local in locals {
            let twin = out.iter().position(|d| d.kind == RefKind::Remote && d.name.split_once('/').is_some_and(|(_, n)| n == local));
            if let Some(i) = twin {
                out.remove(i);
                if let Some(d) = out.iter_mut().find(|d| d.kind == RefKind::Local && d.name == local) {
                    d.remote_too = true;
                }
            }
        }
        let rank = |d: &Decoration| match (d.head, d.kind) {
            (true, _) => 0,
            (_, RefKind::Local) => 1,
            (_, RefKind::Tag) => 2,
            (_, RefKind::Remote) => 3,
        };
        out.sort_by_key(rank);
        out
    }
}

/// What a ref is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    Local,
    Remote,
    Tag,
}

/// A name at a commit, as the history shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoration {
    pub kind: RefKind,
    pub name: String,
    /// The branch checked out.
    pub head: bool,
    /// A remote branch of the same name points here too.
    pub remote_too: bool,
}

/// What kind of change a file has, on one side (index or work tree).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

impl Change {
    fn of(code: u8) -> Option<Self> {
        match code {
            b'A' | b'C' => Some(Self::Added),
            b'M' | b'T' => Some(Self::Modified),
            b'D' => Some(Self::Deleted),
            b'R' => Some(Self::Renamed),
            b'?' => Some(Self::Untracked),
            b'U' => Some(Self::Conflicted),
            _ => None,
        }
    }
}

/// A changed file, on the staged or the unstaged side.
#[derive(Debug, Clone, PartialEq)]
pub struct FileChange {
    pub path: String,
    pub change: Change,
}

/// A branch, remote branch or tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Ref {
    /// `main`, `origin/main`, `v1.0`.
    pub name: String,
    pub target: String,
    pub is_head: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stash {
    pub name: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
}

/// Everything the window shows about one repository at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub root: PathBuf,
    pub name: String,
    /// The checked-out branch, or `None` when HEAD is detached.
    pub head: Option<String>,
    pub commits: Vec<Commit>,
    /// The history was cut at the limit it was read with: older commits
    /// may follow (the history loads them when scrolled near its end).
    pub more: bool,
    pub unstaged: Vec<FileChange>,
    pub staged: Vec<FileChange>,
    pub local: Vec<Ref>,
    pub remote: Vec<Ref>,
    pub tags: Vec<Ref>,
    pub stashes: Vec<Stash>,
    pub worktrees: Vec<Worktree>,
}

/// How many commits the history loads at first, and how many more each
/// time it is scrolled near its end ([`Snapshot::load_upto`]).
pub const HISTORY_PAGE: usize = 2000;

impl Snapshot {
    /// Reads the repository that contains `dir`, its history to the first
    /// [`HISTORY_PAGE`] commits.
    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::load_upto(dir, HISTORY_PAGE)
    }

    /// Reads the repository that contains `dir`, its history to `limit`
    /// commits. Once the top level is known, the six reads run at once,
    /// each its own git process on a thread of its own, so a refresh
    /// costs about its slowest read (the log), not their sum.
    ///
    /// # Errors
    ///
    /// git's reason when `dir` is not in a work tree, or its status or
    /// refs cannot be read.
    pub fn load_upto(dir: &Path, limit: usize) -> Result<Self, String> {
        #[cfg(debug_assertions)]
        probe::loaded(dir);
        let root = PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"])?.trim());
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let n = limit.max(1).to_string();
        let at = root.as_path();
        let (head, commits, status, refs, stashes, worktrees) = std::thread::scope(|s| {
            let head = s.spawn(|| git(at, &["symbolic-ref", "--quiet", "--short", "HEAD"]));
            let log = s.spawn(|| {
                git(
                    at,
                    &[
                        "log",
                        "--branches",
                        "--remotes",
                        "--tags",
                        "HEAD",
                        "--topo-order",
                        "-n",
                        &n,
                        "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D%x1e",
                    ],
                )
                .map(|out| parse_log(&out))
            });
            let status = s.spawn(|| git(at, &["status", "--porcelain=v1", "-z", "--untracked-files=all"]).map(|out| parse_status(&out)));
            let refs = s.spawn(|| {
                git(at, &["for-each-ref", "--format=%(refname)%1f%(objectname)%1f%(HEAD)", "refs/heads", "refs/remotes", "refs/tags"])
                    .map(|out| parse_refs(&out))
            });
            let stashes = s.spawn(|| git(at, &["stash", "list", "--format=%gd%x1f%s"]).map(|out| parse_stashes(&out)));
            let worktrees = s.spawn(|| git(at, &["worktree", "list", "--porcelain"]).map(|out| parse_worktrees(&out)));
            (joined(head), joined(log), joined(status), joined(refs), joined(stashes), joined(worktrees))
        });
        let head = head.ok().map(|s| s.trim().to_owned());
        // A repository with no commits has no history yet; that is not an error.
        let commits = commits.unwrap_or_default();
        let (staged, unstaged) = status?;
        let (local, remote, tags) = refs?;
        let stashes = stashes.unwrap_or_default();
        let worktrees = worktrees.unwrap_or_default();
        let more = commits.len() >= limit;
        Ok(Self { root, name, head, commits, more, unstaged, staged, local, remote, tags, stashes, worktrees })
    }
}

/// A reader thread's result; a panic in it is an error like git's.
fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, Result<T, String>>) -> Result<T, String> {
    handle.join().unwrap_or_else(|_| Err("git: a reader stopped unexpectedly".to_owned()))
}

/// A change the user asked for. Each runs one `git` command in the
/// repository and reports its error text.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Add these paths (or everything, when empty) to the index.
    Stage(Vec<String>),
    /// Take these paths (or everything, when empty) out of the index.
    Unstage(Vec<String>),
    /// Record the index, or rewrite the last commit with it.
    Commit { message: String, amend: bool },
}

impl Op {
    pub fn run(&self, root: &Path) -> Result<(), String> {
        match self {
            Op::Stage(paths) if paths.is_empty() => git(root, &["add", "--all"]).map(drop),
            Op::Stage(paths) => git(root, &with_paths(&[LITERAL, "add", "--all", "--"], paths)).map(drop),
            Op::Unstage(paths) => {
                // An unborn branch has no HEAD to restore the index from.
                let born = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok();
                let args: &[&str] = if born { &[LITERAL, "restore", "--staged", "--"] } else { &[LITERAL, "rm", "--cached", "-r", "--quiet", "--"] };
                let all = [String::from(".")];
                git(root, &with_paths(args, if paths.is_empty() { &all } else { paths })).map(drop)
            }
            Op::Commit { message, amend } => {
                if message.trim().is_empty() {
                    return Err("A commit needs a summary.".to_owned());
                }
                let mut args = vec!["commit", "--quiet", "--file", "-"];
                if *amend {
                    args.push("--amend");
                }
                git_with_input(root, &args, message).map(drop)
            }
        }
    }
}

/// A name the user types for a new ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefName {
    Branch,
    Tag,
}

impl RefName {
    fn noun(self) -> &'static str {
        match self {
            Self::Branch => "branch",
            Self::Tag => "tag",
        }
    }

    /// Why `name` (trimmed) cannot be this kind of ref, by
    /// `git check-ref-format`'s rules (and no leading `-`, which git would
    /// read as an option): the dialog's inline error. `Ok` holds the
    /// trimmed name.
    ///
    /// # Errors
    ///
    /// The reason, as a sentence, when git would refuse the name.
    pub fn check(self, name: &str) -> Result<String, String> {
        let name = name.trim();
        let noun = self.noun();
        let bad = |why: &str| Err(format!("A {noun} name {why}."));
        if name.is_empty() {
            return bad("can't be empty");
        }
        if name.starts_with('-') {
            return bad("can't start with “-”");
        }
        if name == "@" || (self == Self::Branch && name == "HEAD") {
            return Err(format!("“{name}” can't be a {noun} name."));
        }
        if let Some(c) = name.chars().find(|c| c.is_whitespace() || c.is_control()) {
            return bad(if c == ' ' { "can't contain spaces" } else { "can't contain spaces or control characters" });
        }
        if let Some(c) = name.chars().find(|c| matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\')) {
            return Err(format!("A {noun} name can't contain “{c}”."));
        }
        if name.contains("..") {
            return bad("can't contain “..”");
        }
        if name.contains("@{") {
            return bad("can't contain “@{”");
        }
        if name.starts_with('/') || name.ends_with('/') || name.contains("//") {
            return bad("can't start or end with “/” or have “//”");
        }
        if name.ends_with('.') {
            return bad("can't end with “.”");
        }
        if name.split('/').any(|part| part.starts_with('.') || part.strip_suffix(".lock").is_some()) {
            return bad("can't have a part that starts with “.” or ends with “.lock”");
        }
        Ok(name.to_owned())
    }

    /// [`RefName::check`], then git's own `check-ref-format` on it: what
    /// the actions run before they create the ref.
    ///
    /// # Errors
    ///
    /// Why the name was refused.
    pub fn verify(self, root: &Path, name: &str) -> Result<String, String> {
        let name = self.check(name)?;
        let ok = match self {
            Self::Branch => git(root, &["check-ref-format", "--branch", &name]).is_ok(),
            Self::Tag => git(root, &["check-ref-format", &format!("refs/tags/{name}")]).is_ok(),
        };
        if ok { Ok(name) } else { Err(format!("“{name}” is not a valid {} name.", self.noun())) }
    }
}

/// What a Discard throws away: the work tree's changes to `paths` (the
/// index is kept), or with `all` every change, staged ones too. Either way
/// a copy goes on the stash list first ([`snapshot`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Discard {
    /// Unstaged files: (path, untracked).
    pub files: Vec<(String, bool)>,
    pub all: bool,
}

impl Discard {
    /// The stash message that names it.
    pub fn message(&self) -> String {
        if self.all {
            return "githago discard: all changes".to_owned();
        }
        let names: Vec<&str> = self.files.iter().map(|(p, _)| p.as_str()).collect();
        format!("githago discard: {}", names.join(", "))
    }

    /// Keeps the copy, then throws the changes away.
    ///
    /// # Errors
    ///
    /// Git's message; with no commit yet, or when the copy cannot be made,
    /// nothing is thrown away.
    pub fn run(&self, root: &Path) -> Result<(), String> {
        if git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() {
            return Err("There is no commit yet to keep a copy of the changes against: commit first, then discard.".to_owned());
        }
        let paths: Vec<String> = self.files.iter().map(|(p, _)| p.clone()).collect();
        snapshot(root, if self.all { None } else { Some(&paths) }, &self.message())?;
        let untracked: Vec<String> = if self.all {
            let (_, unstaged) = parse_status(&git(root, &["status", "--porcelain=v1", "-z", "--untracked-files=all"])?);
            unstaged.into_iter().filter(|f| f.change == Change::Untracked).map(|f| f.path).collect()
        } else {
            self.files.iter().filter(|(_, u)| *u).map(|(p, _)| p.clone()).collect()
        };
        let tracked: Vec<String> = self.files.iter().filter(|(_, u)| !*u).map(|(p, _)| p.clone()).collect();
        if self.all {
            git(root, &["reset", "--hard", "--quiet"])?;
        } else if !tracked.is_empty() {
            git(root, &with_paths(&[LITERAL, "restore", "--worktree", "--"], &tracked))?;
        }
        if !untracked.is_empty() {
            git(root, &with_paths(&[LITERAL, "clean", "--force", "--quiet", "--"], &untracked))?;
        }
        Ok(())
    }
}

/// Puts the work tree's state of `paths` (every change, untracked files
/// included, with `None`) on the stash list as `message`, touching neither
/// the index nor the work tree: a stash whose base is HEAD, whose index
/// commit is the index, and whose tree is the index with those paths as
/// they are on disk. `git stash apply` brings them back.
///
/// # Errors
///
/// Git's message, when a step fails (no stash is stored then).
pub fn snapshot(root: &Path, paths: Option<&[String]>, message: &str) -> Result<String, String> {
    let index = git(root, &["rev-parse", "--git-path", "index"])?;
    let index = root.join(index.trim());
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let temp = std::env::temp_dir().join(format!("githago-index-{}-{nanos}", std::process::id()));
    if index.exists() {
        std::fs::copy(&index, &temp).map_err(|e| format!("{}: {e}", index.display()))?;
    }
    let in_temp = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_INDEX_FILE", &temp)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
    };
    let tree = match paths {
        Some(paths) => in_temp(&with_paths(&[LITERAL, "add", "--all", "--force", "--"], paths)),
        None => in_temp(&["add", "--all"]),
    }
    .and_then(|_| in_temp(&["write-tree"]));
    let _ = std::fs::remove_file(&temp);
    let tree = tree?;
    let head = git(root, &["rev-parse", "HEAD"])?;
    let head = head.trim();
    let index_tree = git(root, &["write-tree"])?;
    let index_commit = git(root, &["commit-tree", index_tree.trim(), "-p", head, "-m", &format!("index: {message}")])?;
    let stash = git(root, &["commit-tree", tree.trim(), "-p", head, "-p", index_commit.trim(), "-m", message])?;
    let stash = stash.trim().to_owned();
    git(root, &["stash", "store", "--quiet", "-m", message, &stash])?;
    Ok(stash)
}

/// What a diff shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffSource {
    /// A file's changes in the work tree that are not staged.
    Unstaged(String),
    /// A file's changes in the index.
    Staged(String),
    /// A file git does not track yet, as an addition.
    Untracked(String),
    /// What a commit changed (against its first parent), in one file or all.
    Commit { id: String, parent: Option<String>, path: Option<String> },
    /// Everything between a commit and the work tree.
    AgainstWorkTree(String),
}

impl DiffSource {
    /// The work-tree diff of `file` on its side of the index.
    pub fn of_file(file: &FileChange, staged: bool) -> Self {
        match (staged, file.change) {
            (true, _) => Self::Staged(file.path.clone()),
            (false, Change::Untracked) => Self::Untracked(file.path.clone()),
            (false, _) => Self::Unstaged(file.path.clone()),
        }
    }

    /// The path it shows, or `None` for a whole commit.
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Unstaged(p) | Self::Staged(p) | Self::Untracked(p) => Some(p),
            Self::Commit { path, .. } => path.as_deref(),
            Self::AgainstWorkTree(_) => None,
        }
    }

    /// The unified diff, as `git diff` writes it.
    pub fn load(&self, root: &Path) -> Result<String, String> {
        match self {
            Self::Unstaged(p) => git(root, &[LITERAL, "diff", "-M", "--", p]),
            Self::Staged(p) => git(root, &[LITERAL, "diff", "--cached", "-M", "--", p]),
            // `--no-index` exits 1 when the files differ, which they do.
            Self::Untracked(p) => git_allowing(root, &["diff", "--no-index", "--", "/dev/null", p], 1),
            Self::AgainstWorkTree(id) => git(root, &["diff", "-M", id]),
            Self::Commit { id, parent, path } => {
                let mut args = match parent {
                    Some(parent) => vec!["diff", "-M", parent.as_str(), id.as_str()],
                    None => vec!["diff-tree", "--root", "-p", "-M", "--no-commit-id", id.as_str()],
                };
                if let Some(p) = path {
                    args.insert(0, LITERAL);
                    args.extend(["--", p.as_str()]);
                }
                git(root, &args)
            }
        }
    }
}

/// A commit's whole message and the files it changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CommitDetail {
    pub message: String,
    pub files: Vec<FileChange>,
}

impl CommitDetail {
    pub fn load(root: &Path, id: &str, parent: Option<&str>) -> Result<Self, String> {
        let message = git(root, &["log", "-1", "--format=%B", id])?.trim_end().to_owned();
        let names = match parent {
            Some(parent) => git(root, &["diff", "--name-status", "-z", "-M", parent, id])?,
            None => git(root, &["diff-tree", "--root", "-r", "--no-commit-id", "--name-status", "-z", "-M", id])?,
        };
        Ok(Self { message, files: parse_name_status(&names) })
    }
}

/// `--name-status -z`: a status (`M`, `R100`), then one path, or two for a
/// rename or copy (the new one second).
pub fn parse_name_status(out: &str) -> Vec<FileChange> {
    let mut files = Vec::new();
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    while let Some(status) = fields.next() {
        let code = status.as_bytes()[0];
        if matches!(code, b'R' | b'C') {
            fields.next();
        }
        let Some(path) = fields.next() else { break };
        files.push(FileChange { path: path.to_owned(), change: Change::of(code).unwrap_or(Change::Modified) });
    }
    files
}

/// How Pull joins the remote's commits in (Settings ▸ Git ▸ Pull). The
/// flags are explicit, so they win over the user's `pull.rebase` config:
/// the button does what Settings says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum PullStrategy {
    /// Moves the branch forward only; stops when it has commits the
    /// remote does not.
    #[default]
    #[serde(rename = "ff-only")]
    FastForward,
    /// A merge commit when both sides have new work.
    #[serde(rename = "merge")]
    Merge,
    /// The branch's commits replayed on top of the remote's.
    #[serde(rename = "rebase")]
    Rebase,
}

impl PullStrategy {
    pub const ALL: [PullStrategy; 3] = [PullStrategy::FastForward, PullStrategy::Merge, PullStrategy::Rebase];

    /// `git pull`'s arguments. `--no-edit`: no editor waits for a merge
    /// message.
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::FastForward => &["pull", "--ff-only"],
            Self::Merge => &["pull", "--no-rebase", "--no-edit"],
            Self::Rebase => &["pull", "--rebase"],
        }
    }

    /// What Settings calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::FastForward => "Fast-forward only",
            Self::Merge => "Merge",
            Self::Rebase => "Rebase",
        }
    }

    /// Settings' line under it.
    pub fn description(self) -> &'static str {
        match self {
            Self::FastForward => "Moves your branch forward only. Stops if it has commits the remote doesn't.",
            Self::Merge => "Joins in the remote's commits with a merge commit when both sides have new work.",
            Self::Rebase => "Replays your commits on top of the remote's.",
        }
    }

    /// What Pull's tooltip and menu item add: nothing for the default.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::FastForward => "",
            Self::Merge => " (merge)",
            Self::Rebase => " (rebase)",
        }
    }
}

/// A command that talks to a remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remote {
    Fetch,
    Pull(PullStrategy),
    Push,
}

impl Remote {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fetch => "Fetching",
            Self::Pull(_) => "Pulling",
            Self::Push => "Pushing",
        }
    }

    pub fn run(self, root: &Path) -> Result<(), String> {
        match self {
            Self::Fetch => git(root, FETCH).map(drop),
            Self::Pull(strategy) => pull(root, strategy),
            Self::Push => {
                let upstream = git(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]).is_ok();
                if upstream {
                    git(root, &["push"]).map(drop)
                } else {
                    git(root, &["push", "--set-upstream", "origin", "HEAD"]).map(drop)
                }
            }
        }
    }
}

/// Fetch's arguments, the user's and the background's.
const FETCH: &[&str] = &["fetch", "--all", "--prune"];

/// A background fetch (Settings ▸ Fetch automatically) that gives way:
/// `stop` ends it at once, so a user operation waits only for git to quit.
///
/// # Errors
///
/// git's reason when the fetch fails, or "Stopped." once stopped.
/// Otherwise the refs a fetch moves as they are after it (remote branches
/// and tags, read as [`Snapshot::load`] reads them), or `None` when they
/// cannot be read. The caller compares them with the snapshot it shows,
/// not with the refs before this fetch, so a fetch made outside githago
/// (a terminal, an editor) is shown too (specs/FetchNoReload.tla).
pub fn background_fetch(root: &Path, stop: &Stop) -> Result<Option<FetchedRefs>, String> {
    git_stoppable(root, FETCH, stop)?;
    Ok(fetched_refs(root).ok())
}

/// (remote branches, tags), a remote's `HEAD` left out as in [`Snapshot`].
pub type FetchedRefs = (Vec<Ref>, Vec<Ref>);

/// The refs a fetch moves (remote branches and tags) and where they point,
/// in the format and order of [`Snapshot::load`]'s read, so they compare
/// equal to its `remote` and `tags` when nothing moved.
fn fetched_refs(root: &Path) -> Result<FetchedRefs, String> {
    let out = git(root, &["for-each-ref", "--format=%(refname)%1f%(objectname)%1f%(HEAD)", "refs/remotes", "refs/tags"])?;
    let (_, remote, tags) = parse_refs(&out);
    Ok((remote, tags))
}

/// `git pull` with `strategy`. A merge or rebase that stops on a conflict
/// is aborted, so the repository is never left in the middle of one that
/// githago cannot show or finish; one already under way before the pull
/// (which git refuses to pull over) is left alone.
fn pull(root: &Path, strategy: PullStrategy) -> Result<(), String> {
    let what = match strategy {
        PullStrategy::FastForward => return git(root, strategy.args()).map(drop),
        PullStrategy::Merge => "merge",
        PullStrategy::Rebase => "rebase",
    };
    let before = in_progress(root, what);
    let Err(error) = git(root, strategy.args()) else { return Ok(()) };
    if before || !in_progress(root, what) {
        return Err(error);
    }
    if git(root, &[what, "--abort"]).is_ok() {
        Err(format!("{error}\n\nThe pull stopped on a conflict and was undone."))
    } else {
        Err(error)
    }
}

/// A merge (`MERGE_HEAD`) or rebase (`rebase-merge`, `rebase-apply`) is
/// under way in the repository.
fn in_progress(root: &Path, what: &str) -> bool {
    let marks: &[&str] = if what == "merge" { &["MERGE_HEAD"] } else { &["rebase-merge", "rebase-apply"] };
    marks.iter().any(|mark| {
        git(root, &["rev-parse", "--git-path", mark]).is_ok_and(|p| {
            let p = Path::new(p.trim());
            if p.is_absolute() { p.exists() } else { root.join(p).exists() }
        })
    })
}

/// Stops a running [`git_stoppable`]: git (and the helpers it started)
/// get SIGTERM, which lets git remove its lock files on the way out.
#[derive(Debug, Clone, Default)]
pub struct Stop(std::sync::Arc<std::sync::Mutex<Stopping>>);

#[derive(Debug, Default)]
struct Stopping {
    stopped: bool,
    /// The running git's process group, while it is not yet reaped.
    group: Option<u32>,
}

impl Stop {
    pub fn stop(&self) {
        let Ok(mut s) = self.0.lock() else { return };
        s.stopped = true;
        if let Some(group) = s.group.take() {
            terminate(group);
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.0.lock().is_ok_and(|s| s.stopped)
    }
}

/// SIGTERM to a process group (no `unsafe`: the system's `kill`).
fn terminate(group: u32) {
    let _ = Command::new("/bin/kill").args(["-TERM", "--", &format!("-{group}")]).status();
}

/// [`git`] that [`Stop::stop`] can end: git runs in a process group of its
/// own, and is reaped under the stop handle's lock, so a stop never
/// signals a process id the system has since given to another.
pub(crate) fn git_stoppable(dir: &Path, args: &[&str], stop: &Stop) -> Result<String, String> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let stopped = || "Stopped.".to_owned();
    let mut child = {
        let mut s = stop.0.lock().map_err(|e| e.to_string())?;
        if s.stopped {
            return Err(stopped());
        }
        let child = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env_remove("GIT_GLOB_PATHSPECS")
            .env_remove("GIT_NOGLOB_PATHSPECS")
            .env_remove("GIT_ICASE_PATHSPECS")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|e| format!("git: {e}"))?;
        s.group = Some(child.id());
        child
    };
    // Both pipes drain on threads of their own, so a chatty git never
    // blocks on a full pipe while it is waited for.
    let drain = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let _ = pipe.read_to_end(&mut out);
            out
        })
    };
    let stdout = drain(Box::new(child.stdout.take().expect("piped")));
    let stderr = drain(Box::new(child.stderr.take().expect("piped")));
    let status = loop {
        {
            let mut s = stop.0.lock().map_err(|e| e.to_string())?;
            match child.try_wait() {
                Ok(Some(status)) => {
                    s.group = None;
                    break status;
                }
                Ok(None) => {}
                Err(e) => {
                    s.group = None;
                    return Err(format!("git: {e}"));
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    if stop.is_stopped() {
        Err(stopped())
    } else if status.success() {
        Ok(String::from_utf8_lossy(&stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&stderr).trim().to_owned())
    }
}

/// The git githago runs: its version line (`git version 2.47.1`) and
/// where it is on the PATH, or `None` when there is no git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitInstall {
    pub version: String,
    pub path: Option<String>,
}

impl GitInstall {
    pub fn find() -> Option<Self> {
        let out = Command::new("git").arg("--version").output().ok()?;
        if !out.status.success() {
            return None;
        }
        let version = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let path = std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths).map(|d| d.join("git")).find(|p| p.is_file()).map(|p| p.display().to_string())
        });
        Some(Self { version, path })
    }
}

/// The message of the commit at HEAD, for amending it.
pub fn head_message(root: &Path) -> Option<String> {
    git(root, &["log", "-1", "--format=%B"]).ok().map(|m| m.trim_end().to_owned())
}

/// `summary`, then a blank line and `description` when there is one.
pub fn message(summary: &str, description: &str) -> String {
    let (summary, description) = (summary.trim(), description.trim());
    if description.is_empty() { summary.to_owned() } else { format!("{summary}\n\n{description}\n") }
}

/// The reverse of [`message`]: (summary, description).
pub fn split_message(message: &str) -> (String, String) {
    let (summary, rest) = message.split_once('\n').unwrap_or((message, ""));
    (summary.trim().to_owned(), rest.trim().to_owned())
}

/// Git's global option that reads every pathspec as a literal path: a file
/// named `*.txt` or `:!keep` means that one file, not a glob or pathspec
/// magic. It goes before the subcommand, on every command given file names.
const LITERAL: &str = "--literal-pathspecs";

fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    args.iter().copied().chain(paths.iter().map(String::as_str)).collect()
}

pub(crate) fn git_with_input(dir: &Path, args: &[&str], input: &str) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    child.stdin.take().expect("piped").write_all(input.as_bytes()).map_err(|e| format!("git: {e}"))?;
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(if err.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_owned() } else { err })
    }
}

pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git_allowing(dir, args, 0)
}

/// `git` that also accepts exit code `ok` (besides 0) as success. It never
/// asks for credentials on a terminal: there is none.
pub(crate) fn git_allowing(dir: &Path, args: &[&str], ok: i32) -> Result<String, String> {
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        // `--literal-pathspecs` cannot be combined with these, so a user's
        // own settings would make every staging and discard fail.
        .env_remove("GIT_GLOB_PATHSPECS")
        .env_remove("GIT_NOGLOB_PATHSPECS")
        .env_remove("GIT_ICASE_PATHSPECS")
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() || out.status.code() == Some(ok) {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// `git log` records separated by 0x1e, fields by 0x1f.
pub fn parse_log(out: &str) -> Vec<Commit> {
    out.split('\x1e')
        .map(str::trim_start)
        .filter(|r| !r.is_empty())
        .filter_map(|record| {
            let f: Vec<&str> = record.split('\x1f').collect();
            if f.len() < 7 {
                return None;
            }
            Some(Commit {
                id: f[0].to_owned(),
                parents: f[1].split_whitespace().map(str::to_owned).collect(),
                author: f[2].to_owned(),
                email: f[3].to_owned(),
                time: f[4].parse().unwrap_or(0),
                summary: f[5].to_owned(),
                refs: f[6].split(", ").filter(|s| !s.is_empty()).map(|s| s.trim().to_owned()).collect(),
            })
        })
        .collect()
}

/// `git status --porcelain=v1 -z`: (staged, unstaged).
pub fn parse_status(out: &str) -> (Vec<FileChange>, Vec<FileChange>) {
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut entries = out.split('\0').filter(|e| !e.is_empty());
    while let Some(entry) = entries.next() {
        let bytes = entry.as_bytes();
        if bytes.len() < 4 {
            continue;
        }
        let (x, y) = (bytes[0], bytes[1]);
        let path = entry[3..].to_owned();
        // A rename or copy is followed by its original path.
        if matches!(x, b'R' | b'C') {
            entries.next();
        }
        if x == b'?' {
            unstaged.push(FileChange { path, change: Change::Untracked });
            continue;
        }
        if x == b'U' || y == b'U' || (x == b'A' && y == b'A') || (x == b'D' && y == b'D') {
            unstaged.push(FileChange { path, change: Change::Conflicted });
            continue;
        }
        if let Some(change) = Change::of(x) {
            staged.push(FileChange { path: path.clone(), change });
        }
        if let Some(change) = Change::of(y) {
            unstaged.push(FileChange { path, change });
        }
    }
    (staged, unstaged)
}

/// `git for-each-ref`: (local branches, remote branches, tags).
pub fn parse_refs(out: &str) -> (Vec<Ref>, Vec<Ref>, Vec<Ref>) {
    let (mut local, mut remote, mut tags) = (Vec::new(), Vec::new(), Vec::new());
    for line in out.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        if f.len() < 3 {
            continue;
        }
        let r = |name: &str| Ref { name: name.to_owned(), target: f[1].to_owned(), is_head: f[2] == "*" };
        if let Some(name) = f[0].strip_prefix("refs/heads/") {
            local.push(r(name));
        } else if let Some(name) = f[0].strip_prefix("refs/remotes/") {
            if !name.ends_with("/HEAD") {
                remote.push(r(name));
            }
        } else if let Some(name) = f[0].strip_prefix("refs/tags/") {
            tags.push(r(name));
        }
    }
    (local, remote, tags)
}

pub fn parse_stashes(out: &str) -> Vec<Stash> {
    out.lines()
        .filter_map(|l| l.split_once('\x1f'))
        .map(|(name, message)| Stash { name: name.to_owned(), message: message.to_owned() })
        .collect()
}

pub fn parse_worktrees(out: &str) -> Vec<Worktree> {
    let mut list = Vec::new();
    for block in out.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        for line in block.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(p.to_owned());
            } else if let Some(b) = line.strip_prefix("branch ") {
                branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_owned());
            }
        }
        if let Some(path) = path {
            list.push(Worktree { path, branch });
        }
    }
    list
}

/// Debug builds only, for tests: how many git (and gh) processes githago
/// started in a folder, and how many times it read a repository, so a
/// test can tell that a hidden tab ran none (`tests/lazy_tabs.rs`) or that
/// a background fetch was not followed by a read (`tests/fetch_no_reload.rs`).
#[cfg(debug_assertions)]
pub mod probe {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    #[derive(Default, Clone, Copy)]
    struct Count {
        runs: usize,
        loads: usize,
    }

    static COUNTS: Mutex<BTreeMap<PathBuf, Count>> = Mutex::new(BTreeMap::new());

    fn key(dir: &Path) -> PathBuf {
        std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
    }

    fn count(dir: &Path, f: impl FnOnce(&mut Count)) {
        let key = key(dir);
        f(COUNTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(key).or_default());
    }

    fn read(dir: &Path) -> Count {
        let key = key(dir);
        COUNTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key).copied().unwrap_or_default()
    }

    /// A git or gh process is started in `dir`.
    pub(crate) fn ran(dir: &Path) {
        count(dir, |c| c.runs += 1);
    }

    /// The repository at `dir` is read (`Snapshot::load_upto`).
    pub(crate) fn loaded(dir: &Path) {
        count(dir, |c| c.loads += 1);
    }

    /// The git and gh processes started in `dir` so far.
    pub fn runs_in(dir: &Path) -> usize {
        read(dir).runs
    }

    /// The reads of the repository at `dir` so far.
    pub fn loads_of(dir: &Path) -> usize {
        read(dir).loads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bare remote and two clones of it, `mine` and `theirs`, each with
    /// a commit the other lacks: Pull's three strategies against it.
    fn diverged(name: &str) -> (PathBuf, PathBuf) {
        diverged_on(name, "c.txt")
    }

    /// Both clones commit; `mine` writes `file` (theirs wrote b.txt, so
    /// `b.txt` conflicts).
    fn diverged_on(name: &str, file: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("githago-pull-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let run = |dir: &Path, args: &[&str]| git(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        run(&base, &["init", "--quiet", "--bare", "-b", "main", "remote.git"]);
        for clone in ["mine", "theirs"] {
            run(&base, &["clone", "--quiet", "remote.git", clone]);
            let dir = base.join(clone);
            run(&dir, &["config", "user.name", "Test"]);
            run(&dir, &["config", "user.email", "test@example.com"]);
        }
        let mine = base.join("mine");
        let theirs = base.join("theirs");
        std::fs::write(mine.join("a.txt"), "a").unwrap();
        run(&mine, &["add", "."]);
        run(&mine, &["commit", "--quiet", "-m", "Base"]);
        run(&mine, &["push", "--quiet", "origin", "main"]);
        run(&theirs, &["pull", "--quiet", "origin", "main"]);
        std::fs::write(theirs.join("b.txt"), "b").unwrap();
        run(&theirs, &["add", "."]);
        run(&theirs, &["commit", "--quiet", "-m", "Theirs"]);
        run(&theirs, &["push", "--quiet", "origin", "main"]);
        std::fs::write(mine.join(file), "c").unwrap();
        run(&mine, &["add", "."]);
        run(&mine, &["commit", "--quiet", "-m", "Mine"]);
        // Whatever the user's config says, the strategy's flags win.
        run(&mine, &["config", "pull.rebase", "true"]);
        (base, mine)
    }

    /// The refs after a background fetch compare equal to the snapshot's
    /// when nothing moved, and differ once a fetch made elsewhere (or this
    /// one) brings a new remote commit, even when nothing moved during
    /// this fetch itself (specs/FetchNoReload.tla).
    #[test]
    fn fetched_refs_compare_with_the_snapshot() {
        let (base, mine) = diverged("fetched");
        let shown = Snapshot::load(&mine).unwrap();
        // `theirs` pushed after `mine` last fetched: a terminal fetches.
        git(&mine, &["fetch", "--quiet", "origin"]).unwrap();
        let (remote, tags) = background_fetch(&mine, &Stop::default()).unwrap().unwrap();
        assert!(shown.remote != remote || shown.tags != tags, "the shown snapshot is stale");
        let now = Snapshot::load(&mine).unwrap();
        assert_eq!((now.remote, now.tags), (remote, tags), "read again, the same refs");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn each_pull_strategy_does_what_it_says() {
        let (base, mine) = diverged("ff");
        assert!(Remote::Pull(PullStrategy::FastForward).run(&mine).is_err(), "diverged: fast-forward only stops");
        let _ = std::fs::remove_dir_all(&base);

        let (base, mine) = diverged("merge");
        Remote::Pull(PullStrategy::Merge).run(&mine).unwrap();
        let parents = git(&mine, &["log", "-1", "--format=%P"]).unwrap();
        assert_eq!(parents.split_whitespace().count(), 2, "a merge commit");
        let _ = std::fs::remove_dir_all(&base);

        let (base, mine) = diverged("rebase");
        Remote::Pull(PullStrategy::Rebase).run(&mine).unwrap();
        let subjects = git(&mine, &["log", "--format=%s"]).unwrap();
        assert_eq!(subjects.lines().collect::<Vec<_>>(), ["Mine", "Theirs", "Base"], "replayed on top");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_pull_that_stops_on_a_conflict_is_undone() {
        for strategy in [PullStrategy::Merge, PullStrategy::Rebase] {
            let (base, mine) = diverged_on(&format!("conflict-{}", strategy.name()), "b.txt");
            let head = git(&mine, &["rev-parse", "HEAD"]).unwrap();
            let error = Remote::Pull(strategy).run(&mine).unwrap_err();
            assert!(error.ends_with("The pull stopped on a conflict and was undone."), "{strategy:?}: {error}");
            assert!(!in_progress(&mine, "merge") && !in_progress(&mine, "rebase"), "{strategy:?}: nothing left under way");
            assert_eq!(git(&mine, &["rev-parse", "HEAD"]).unwrap(), head, "{strategy:?}: HEAD back where it was");
            assert_eq!(git(&mine, &["status", "--porcelain"]).unwrap(), "", "{strategy:?}: a clean tree");
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    #[test]
    fn a_stopped_git_ends_and_says_so() {
        let stop = Stop::default();
        let dir = std::env::temp_dir();
        stop.stop();
        assert_eq!(git_stoppable(&dir, &["--version"], &stop), Err("Stopped.".to_owned()), "stopped before it starts");
        let stop = Stop::default();
        assert!(git_stoppable(&dir, &["--version"], &Stop::default()).unwrap().starts_with("git version"));
        // A git that would wait for a minute (a `sleep` alias) ends at once.
        let later = stop.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            later.stop();
        });
        let started = std::time::Instant::now();
        let result = git_stoppable(&dir, &["-c", "alias.wait=!sleep 60", "wait"], &stop);
        stopper.join().unwrap();
        assert_eq!(result, Err("Stopped.".to_owned()));
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "{:?}", started.elapsed());
    }

    #[test]
    fn pull_strategies_serialise_as_settings_writes_them() {
        let names: Vec<String> = PullStrategy::ALL.iter().map(|p| serde_json::to_string(p).unwrap()).collect();
        assert_eq!(names, [r#""ff-only""#, r#""merge""#, r#""rebase""#]);
        assert_eq!(PullStrategy::default(), PullStrategy::FastForward);
        assert_eq!(PullStrategy::FastForward.suffix(), "");
    }

    #[test]
    fn git_is_found() {
        let git = GitInstall::find().expect("the tests run git");
        assert!(git.version.starts_with("git version "), "{git:?}");
    }

    #[test]
    fn decorations_fold_a_tracking_remote_into_its_branch() {
        let commit = Commit {
            refs: ["HEAD -> main", "origin/main", "origin/HEAD", "tag: v1", "feature/x", "origin/dev"]
                .map(str::to_owned)
                .to_vec(),
            ..Commit::default()
        };
        let remote = |name: &str| Ref { name: name.to_owned(), target: String::new(), is_head: false };
        let remotes = [remote("origin/main"), remote("origin/dev")];
        let d = commit.decorations(&remotes);
        let names: Vec<(&str, RefKind, bool, bool)> = d.iter().map(|d| (d.name.as_str(), d.kind, d.head, d.remote_too)).collect();
        assert_eq!(
            names,
            [
                ("main", RefKind::Local, true, true),
                ("feature/x", RefKind::Local, false, false),
                ("v1", RefKind::Tag, false, false),
                ("origin/dev", RefKind::Remote, false, false),
            ]
        );
        assert!(commit.is_head());
        let detached = Commit { refs: vec!["HEAD".to_owned()], ..Commit::default() };
        assert!(detached.is_head());
        assert!(detached.decorations(&[]).is_empty());
    }

    #[test]
    fn status_splits_sides() {
        let out = "M  a.rs\0 M b.rs\0MM c.rs\0?? d.rs\0R  new.rs\0old.rs\0UU e.rs\0";
        let (staged, unstaged) = parse_status(out);
        let paths = |v: &[FileChange]| v.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
        assert_eq!(paths(&staged), ["a.rs", "c.rs", "new.rs"]);
        assert_eq!(paths(&unstaged), ["b.rs", "c.rs", "d.rs", "e.rs"]);
        assert_eq!(unstaged[2].change, Change::Untracked);
        assert_eq!(unstaged[3].change, Change::Conflicted);
    }

    #[test]
    fn log_reads_records() {
        let out = "abc\x1fdef 123\x1fAnn\x1fa@x\x1f100\x1fFix it\x1fHEAD -> main, tag: v1\x1e\n\
                   def\x1f\x1fAnn\x1fa@x\x1f50\x1fInit\x1f\x1e\n";
        let log = parse_log(out);
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].parents, ["def", "123"]);
        assert_eq!(log[0].refs, ["HEAD -> main", "tag: v1"]);
        assert!(log[1].parents.is_empty() && log[1].refs.is_empty());
    }

    #[test]
    fn messages_round_trip() {
        assert_eq!(message(" Fix ", ""), "Fix");
        assert_eq!(message("Fix", "Why\nmore"), "Fix\n\nWhy\nmore\n");
        assert_eq!(split_message("Fix\n\nWhy\nmore\n"), ("Fix".into(), "Why\nmore".into()));
    }

    /// Stage, unstage, commit and amend in a fresh repository.
    #[test]
    fn a_history_is_read_to_its_limit() {
        let dir = std::env::temp_dir().join(format!("githago-test-pages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        for i in 1..=3 {
            git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("c{i}")]).unwrap();
        }
        let two = Snapshot::load_upto(&dir, 2).unwrap();
        assert_eq!(two.commits.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), ["c3", "c2"]);
        assert!(two.more, "cut at its limit: older commits may follow");
        let all = Snapshot::load_upto(&dir, 5).unwrap();
        assert_eq!(all.commits.len(), 3);
        assert!(!all.more);
        // The rest of the snapshot does not depend on the limit.
        assert_eq!(Snapshot { commits: Vec::new(), more: false, ..two }, Snapshot { commits: Vec::new(), more: false, ..all });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ops_on_a_real_repository() {
        let dir = std::env::temp_dir().join(format!("githago-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        let load = || Snapshot::load(&dir).unwrap();

        Op::Stage(vec!["a.txt".into()]).run(&dir).unwrap();
        assert_eq!(load().staged.len(), 1);
        // Unstaging on an unborn branch.
        Op::Unstage(vec![]).run(&dir).unwrap();
        assert!(load().staged.is_empty());

        Op::Stage(vec![]).run(&dir).unwrap();
        assert!(Op::Commit { message: " ".into(), amend: false }.run(&dir).is_err());
        Op::Commit { message: message("First", "body"), amend: false }.run(&dir).unwrap();
        let s = load();
        assert_eq!(s.commits.len(), 1);
        assert!(s.staged.is_empty() && s.unstaged.is_empty());
        assert_eq!(head_message(&dir).as_deref(), Some("First\n\nbody"));

        std::fs::write(dir.join("a.txt"), "a2").unwrap();
        Op::Stage(vec!["a.txt".into()]).run(&dir).unwrap();
        Op::Unstage(vec!["a.txt".into()]).run(&dir).unwrap();
        assert_eq!(load().unstaged.len(), 1);
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "First, amended".into(), amend: true }.run(&dir).unwrap();
        let s = load();
        assert_eq!(s.commits.len(), 1);
        assert_eq!(s.commits[0].summary, "First, amended");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn name_status_reads_renames() {
        let files = parse_name_status("M\0a.rs\0R087\0old.rs\0new.rs\0A\0b.rs\0");
        let got: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.change)).collect();
        assert_eq!(got, [("a.rs", Change::Modified), ("new.rs", Change::Renamed), ("b.rs", Change::Added)]);
    }

    /// Every kind of diff, and a commit's files, in a fresh repository.
    #[test]
    fn diffs_on_a_real_repository() {
        let dir = std::env::temp_dir().join(format!("githago-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "First".into(), amend: false }.run(&dir).unwrap();
        let root_id = git(&dir, &["rev-parse", "HEAD"]).unwrap().trim().to_owned();

        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        std::fs::write(dir.join("new.txt"), "fresh\n").unwrap();
        let unstaged = DiffSource::Unstaged("a.txt".into()).load(&dir).unwrap();
        assert!(unstaged.contains("-one") && unstaged.contains("+two"), "{unstaged}");
        let untracked = DiffSource::Untracked("new.txt".into()).load(&dir).unwrap();
        assert!(untracked.contains("+fresh"), "{untracked}");

        Op::Stage(vec!["a.txt".into()]).run(&dir).unwrap();
        assert!(DiffSource::Unstaged("a.txt".into()).load(&dir).unwrap().is_empty());
        assert!(DiffSource::Staged("a.txt".into()).load(&dir).unwrap().contains("+two"));
        Op::Commit { message: "Second\n\nBody".into(), amend: false }.run(&dir).unwrap();
        let id = git(&dir, &["rev-parse", "HEAD"]).unwrap().trim().to_owned();

        let detail = CommitDetail::load(&dir, &id, Some(&root_id)).unwrap();
        assert_eq!(detail.message, "Second\n\nBody");
        assert_eq!(detail.files, [FileChange { path: "a.txt".into(), change: Change::Modified }]);
        let first = CommitDetail::load(&dir, &root_id, None).unwrap();
        assert_eq!(first.files[0].change, Change::Added);

        let patch = DiffSource::Commit { id: root_id, parent: None, path: None }.load(&dir).unwrap();
        assert!(patch.contains("+one"), "{patch}");
        let patch = DiffSource::Commit { id, parent: Some(git(&dir, &["rev-parse", "HEAD~1"]).unwrap().trim().into()), path: Some("a.txt".into()) }
            .load(&dir)
            .unwrap();
        assert!(patch.contains("-one") && patch.contains("+two"), "{patch}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ref_names_are_checked() {
        for good in ["main", "feature/x", "v1.0", "fix-2", "a.b/c_d", "@x"] {
            assert_eq!(RefName::Branch.check(good).as_deref(), Ok(good), "{good}");
        }
        assert_eq!(RefName::Tag.check("  v1  ").as_deref(), Ok("v1"), "trimmed");
        let err = |kind: RefName, name: &str| kind.check(name).unwrap_err();
        assert_eq!(err(RefName::Branch, ""), "A branch name can't be empty.");
        assert_eq!(err(RefName::Tag, "   "), "A tag name can't be empty.");
        assert_eq!(err(RefName::Branch, "-d"), "A branch name can't start with “-”.");
        assert_eq!(err(RefName::Tag, "--force"), "A tag name can't start with “-”.");
        assert_eq!(err(RefName::Branch, "a..b"), "A branch name can't contain “..”.");
        assert_eq!(err(RefName::Branch, "my branch"), "A branch name can't contain spaces.");
        assert_eq!(err(RefName::Branch, "a@{1}"), "A branch name can't contain “@{”.");
        assert_eq!(err(RefName::Branch, "@"), "“@” can't be a branch name.");
        assert_eq!(err(RefName::Branch, "HEAD"), "“HEAD” can't be a branch name.");
        for bad in ["a~1", "a^", "a:b", "a?", "a*", "a[", "a\\b", "/a", "a/", "a//b", "a.", ".a", "a/.b", "a.lock", "a\tb"] {
            assert!(RefName::Branch.check(bad).is_err(), "{bad:?}");
        }
        // The pure check and git's agree on what git rejects.
        let dir = std::env::temp_dir();
        for name in ["-d", "a..b", "with space", "x@{1}", "ok/name"] {
            assert_eq!(RefName::Branch.verify(&dir, name).is_ok(), name == "ok/name", "{name}");
        }
    }

    /// Discarding a modified and an untracked file keeps a copy on the
    /// stash list, and the staged side of a file is kept.
    #[test]
    fn discard_keeps_a_copy() {
        let dir = std::env::temp_dir().join(format!("githago-discard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        // Before the first commit there is nothing to keep a copy against.
        let early = Discard { files: vec![("a.txt".into(), true)], all: false };
        assert!(early.run(&dir).is_err());
        assert!(dir.join("a.txt").exists());
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "First".into(), amend: false }.run(&dir).unwrap();

        std::fs::write(dir.join("a.txt"), "a staged\n").unwrap();
        Op::Stage(vec!["a.txt".into()]).run(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "a unstaged\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b changed\n").unwrap();
        std::fs::write(dir.join("new.txt"), "new\n").unwrap();
        let discard = Discard { files: vec![("a.txt".into(), false), ("new.txt".into(), true)], all: false };
        discard.run(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a staged\n", "the index is kept");
        assert!(!dir.join("new.txt").exists());
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b changed\n", "other files are not touched");
        let stashes = Snapshot::load(&dir).unwrap().stashes;
        assert_eq!(stashes.len(), 1);
        assert!(stashes[0].message.contains("githago discard: a.txt, new.txt"), "{stashes:?}");
        let copy = git(&dir, &["show", "stash@{0}:a.txt"]).unwrap();
        assert_eq!(copy, "a unstaged\n");
        assert_eq!(git(&dir, &["show", "stash@{0}:new.txt"]).unwrap(), "new\n");

        // Everything, staged changes too; then the copy comes back.
        Discard { files: vec![], all: true }.run(&dir).unwrap();
        assert_eq!(git(&dir, &["status", "--porcelain"]).unwrap(), "");
        assert_eq!(Snapshot::load(&dir).unwrap().stashes.len(), 2);
        git(&dir, &["stash", "apply", "--quiet", "stash@{1}"]).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a unstaged\n");
        assert_eq!(std::fs::read_to_string(dir.join("new.txt")).unwrap(), "new\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// File names are literal paths, never globs or pathspec magic: a
    /// file named `*.txt` is that one file, and `:!keep.txt` is not "all
    /// but keep.txt", for discard, its copy, stage and unstage alike.
    #[test]
    fn file_names_are_literal() {
        let dir = std::env::temp_dir().join(format!("githago-literal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        std::fs::write(dir.join("keep.txt"), "keep\n").unwrap();
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "First".into(), amend: false }.run(&dir).unwrap();
        for name in ["*.txt", ":!keep.txt", "other.txt", "sub/c.txt"] {
            std::fs::write(dir.join(name), "x\n").unwrap();
        }
        let staged = || git(&dir, &["diff", "--cached", "--name-only", "-z"]).unwrap();

        Op::Stage(vec!["*.txt".into()]).run(&dir).unwrap();
        assert_eq!(staged(), "*.txt\0", "stage adds only the named file");
        Op::Stage(vec!["other.txt".into()]).run(&dir).unwrap();
        Op::Unstage(vec!["*.txt".into()]).run(&dir).unwrap();
        assert_eq!(staged(), "other.txt\0", "unstage takes out only the named file");
        Op::Unstage(vec![]).run(&dir).unwrap();

        Discard { files: vec![("*.txt".into(), true)], all: false }.run(&dir).unwrap();
        assert!(!dir.join("*.txt").exists());
        for name in [":!keep.txt", "other.txt", "sub/c.txt", "keep.txt"] {
            assert!(dir.join(name).exists(), "{name} is not discarded");
        }
        let copy = git(&dir, &["show", "--name-only", "--format=", "stash@{0}"]).unwrap();
        assert_eq!(copy.trim(), "*.txt", "the copy holds only the named file");

        Discard { files: vec![(":!keep.txt".into(), true)], all: false }.run(&dir).unwrap();
        assert!(!dir.join(":!keep.txt").exists());
        for name in ["other.txt", "sub/c.txt", "keep.txt"] {
            assert!(dir.join(name).exists(), "{name} is not discarded");
        }

        std::fs::write(dir.join("keep.txt"), "changed\n").unwrap();
        assert!(DiffSource::Unstaged("*.txt".into()).load(&dir).unwrap().is_empty(), "a glob name does not diff other files");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refs_by_kind() {
        let out = "refs/heads/main\x1fa\x1f*\nrefs/remotes/origin/HEAD\x1fa\x1f \n\
                   refs/remotes/origin/main\x1fa\x1f \nrefs/tags/v1\x1fb\x1f \n";
        let (local, remote, tags) = parse_refs(out);
        assert!(local[0].is_head);
        assert_eq!(remote.len(), 1);
        assert_eq!(tags[0].name, "v1");
    }
}
