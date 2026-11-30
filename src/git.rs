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
    pub unstaged: Vec<FileChange>,
    pub staged: Vec<FileChange>,
    pub local: Vec<Ref>,
    pub remote: Vec<Ref>,
    pub tags: Vec<Ref>,
    pub stashes: Vec<Stash>,
    pub worktrees: Vec<Worktree>,
}

/// How many commits the history loads.
const HISTORY_LIMIT: &str = "2000";

impl Snapshot {
    /// Reads the repository that contains `dir`.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let root = PathBuf::from(git(dir, &["rev-parse", "--show-toplevel"])?.trim());
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let head = git(&root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok().map(|s| s.trim().to_owned());
        // A repository with no commits has no history yet; that is not an error.
        let commits = git(
            &root,
            &[
                "log",
                "--branches",
                "--remotes",
                "--tags",
                "HEAD",
                "--topo-order",
                "-n",
                HISTORY_LIMIT,
                "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D%x1e",
            ],
        )
        .map(|out| parse_log(&out))
        .unwrap_or_default();
        let (staged, unstaged) =
            parse_status(&git(&root, &["status", "--porcelain=v1", "-z", "--untracked-files=all"])?);
        let refs = git(
            &root,
            &[
                "for-each-ref",
                "--format=%(refname)%1f%(objectname)%1f%(HEAD)",
                "refs/heads",
                "refs/remotes",
                "refs/tags",
            ],
        )?;
        let (local, remote, tags) = parse_refs(&refs);
        let stashes = git(&root, &["stash", "list", "--format=%gd%x1f%s"]).map(|s| parse_stashes(&s)).unwrap_or_default();
        let worktrees =
            git(&root, &["worktree", "list", "--porcelain"]).map(|s| parse_worktrees(&s)).unwrap_or_default();
        Ok(Self { root, name, head, commits, unstaged, staged, local, remote, tags, stashes, worktrees })
    }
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
            Op::Stage(paths) => git(root, &with_paths(&["add", "--all", "--"], paths)).map(drop),
            Op::Unstage(paths) => {
                // An unborn branch has no HEAD to restore the index from.
                let born = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok();
                let args: &[&str] = if born { &["restore", "--staged", "--"] } else { &["rm", "--cached", "-r", "--quiet", "--"] };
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
            Self::Unstaged(p) => git(root, &["diff", "-M", "--", p]),
            Self::Staged(p) => git(root, &["diff", "--cached", "-M", "--", p]),
            // `--no-index` exits 1 when the files differ, which they do.
            Self::Untracked(p) => git_allowing(root, &["diff", "--no-index", "--", "/dev/null", p], 1),
            Self::AgainstWorkTree(id) => git(root, &["diff", "-M", id]),
            Self::Commit { id, parent, path } => {
                let mut args = match parent {
                    Some(parent) => vec!["diff", "-M", parent.as_str(), id.as_str()],
                    None => vec!["diff-tree", "--root", "-p", "-M", "--no-commit-id", id.as_str()],
                };
                if let Some(p) = path {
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

/// A command that talks to a remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remote {
    Fetch,
    Pull,
    Push,
}

impl Remote {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fetch => "Fetching",
            Self::Pull => "Pulling",
            Self::Push => "Pushing",
        }
    }

    pub fn run(self, root: &Path) -> Result<(), String> {
        match self {
            Self::Fetch => git(root, &["fetch", "--all", "--prune"]).map(drop),
            Self::Pull => git(root, &["pull", "--ff-only"]).map(drop),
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

fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    args.iter().copied().chain(paths.iter().map(String::as_str)).collect()
}

pub(crate) fn git_with_input(dir: &Path, args: &[&str], input: &str) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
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
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn refs_by_kind() {
        let out = "refs/heads/main\x1fa\x1f*\nrefs/remotes/origin/HEAD\x1fa\x1f \n\
                   refs/remotes/origin/main\x1fa\x1f \nrefs/tags/v1\x1fb\x1f \n";
        let (local, remote, tags) = parse_refs(out);
        assert!(local[0].is_head);
        assert_eq!(remote.len(), 1);
        assert_eq!(tags[0].name, "v1");
    }
}
