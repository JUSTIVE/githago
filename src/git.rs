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
    /// Set on a stash's row in the history (docs/design/stash-graph.md,
    /// [`weave_stashes`]): the stash this entry stands for. Its `id` is the
    /// stash's commit, its only parent the stash's base.
    pub stash: Option<Stash>,
    /// Set on a worktree's work-in-progress row (docs/design/worktree-wip.md,
    /// [`weave_worktrees`]): the uncommitted work it stands for. Its `id` is
    /// `worktree:<path>`, its only parent the worktree's HEAD.
    pub worktree: Option<WorktreeWip>,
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
        self.decorations_in(|name| remotes.iter().any(|x| x.name == name))
    }

    /// [`Commit::decorations`] with `is_remote` telling a remote branch's
    /// name from a local branch's.
    pub fn decorations_in(&self, is_remote: impl Fn(&str) -> bool) -> Vec<Decoration> {
        if let Some(stash) = &self.stash {
            return vec![Decoration { kind: RefKind::Stash, name: stash.name.clone(), head: false, remote_too: false }];
        }
        if let Some(wip) = &self.worktree {
            return vec![Decoration { kind: RefKind::Worktree, name: wip.name.clone(), head: false, remote_too: false }];
        }
        let mut out: Vec<Decoration> = Vec::new();
        for r in &self.refs {
            let (kind, name, head) = if let Some(name) = r.strip_prefix("HEAD -> ") {
                (RefKind::Local, name, true)
            } else if r == "HEAD" || r.ends_with("/HEAD") {
                continue;
            } else if let Some(name) = r.strip_prefix("tag: ") {
                (RefKind::Tag, name, false)
            } else if is_remote(r) {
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
            (_, RefKind::Stash) => 4,
            (_, RefKind::Worktree) => 5,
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
    /// An entry of the stash list on its row in the history.
    Stash,
    /// A worktree's work in progress on its row in the history.
    Worktree,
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
    /// A local branch's upstream (`origin/main`), when one is set.
    pub upstream: Option<String>,
    /// How far a local branch is from its upstream.
    pub track: Track,
}

/// How far a local branch is from its upstream: commits only it has
/// (`ahead`), commits only the upstream has (`behind`), or `gone` when the
/// upstream is set but no longer exists (deleted on the remote).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Track {
    pub ahead: usize,
    pub behind: usize,
    pub gone: bool,
}

/// The most a lane counts before it says `999+`.
const LANE_MAX: usize = 999;

impl Track {
    /// `%(upstream:track)` as git writes it in the C locale: `[ahead 2,
    /// behind 5]`, `[ahead 2]`, `[behind 5]`, `[gone]`, or empty.
    pub fn parse(field: &str) -> Self {
        let inner = field.trim().trim_start_matches('[').trim_end_matches(']');
        let mut track = Self::default();
        for part in inner.split(',').map(str::trim) {
            if part == "gone" {
                track.gone = true;
            } else if let Some(n) = part.strip_prefix("ahead ") {
                track.ahead = n.trim().parse().unwrap_or(0);
            } else if let Some(n) = part.strip_prefix("behind ") {
                track.behind = n.trim().parse().unwrap_or(0);
            }
        }
        track
    }

    /// What a LOCAL row says at its end (docs/design/everyday-git-1.md,
    /// section 2), and what screen readers hear: (shown, spoken).
    /// `↑2`, `↓5`, `↑2 ↓5` (a thin space between an arrow and its number),
    /// `999+` past 999 (spoken exactly), `gone`, or nothing when in step
    /// or with no upstream.
    pub fn lane(self) -> (String, String) {
        if self.gone {
            return ("gone".to_owned(), "upstream gone".to_owned());
        }
        let count = |n: usize| if n > LANE_MAX { format!("{LANE_MAX}+") } else { n.to_string() };
        let mut shown = Vec::new();
        let mut spoken = Vec::new();
        if self.ahead > 0 {
            shown.push(format!("↑\u{2009}{}", count(self.ahead)));
            spoken.push(format!("{} ahead", self.ahead));
        }
        if self.behind > 0 {
            shown.push(format!("↓\u{2009}{}", count(self.behind)));
            spoken.push(format!("{} behind", self.behind));
        }
        (shown.join(" "), spoken.join(", "))
    }
}

/// A stash's age at the end of its row, and as screen readers hear it:
/// (shown, spoken). `now` under a minute, then `5m`, `3h`, `2d`, `3w`, then
/// the date as the history writes it (`2026-03-04`) from 30 days on.
pub fn age_lane(now: i64, time: i64) -> (String, String) {
    let secs = (now - time).max(0);
    let plural = |n: i64, unit: &str| if n == 1 { format!("1 {unit} ago") } else { format!("{n} {unit}s ago") };
    match secs {
        s if s < 60 => ("now".to_owned(), "just now".to_owned()),
        s if s < 3_600 => (format!("{}m", s / 60), plural(s / 60, "minute")),
        s if s < 86_400 => (format!("{}h", s / 3_600), plural(s / 3_600, "hour")),
        s if s < 7 * 86_400 => (format!("{}d", s / 86_400), plural(s / 86_400, "day")),
        s if s < 30 * 86_400 => (format!("{}w", s / (7 * 86_400)), plural(s / (7 * 86_400), "week")),
        _ => (date(time), date(time)),
    }
}

/// A stash's age in words, for its pane's Meta line: `just now`, `5
/// minutes ago`, `3 hours ago`, `yesterday`, `4 days ago`, then the date
/// from a week on.
pub fn age_words(now: i64, time: i64) -> String {
    let secs = (now - time).max(0);
    match secs {
        s if s < 86_400 => age_lane(now, time).1,
        s if s < 2 * 86_400 => "yesterday".to_owned(),
        s if s < 7 * 86_400 => format!("{} days ago", s / 86_400),
        _ => date(time),
    }
}

/// `secs` since the epoch as a date, `2026-03-04` (UTC).
pub fn date(secs: i64) -> String {
    // Howard Hinnant's days-to-civil.
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// An entry of the stash list.
#[derive(Debug, Clone, PartialEq)]
pub struct Stash {
    /// `stash@{0}`: where it was on the list when read. It shifts as
    /// stashes are pushed and dropped, so operations go by `id`.
    pub name: String,
    /// The stash's commit id: what selects it and what its operations
    /// look its place up from ([`stash_ref`]).
    pub id: String,
    /// When it was made, seconds since the epoch.
    pub time: i64,
    /// Git's subject: `On main: try the cache`, `WIP on main: 1a2b3c4 Fix it`.
    pub message: String,
    /// The commit it was made on: the stash commit's first parent. Its
    /// index and untracked-files parents are not read.
    pub base: String,
}

impl Stash {
    /// The message without git's prefix: `try the cache` for `On main: try
    /// the cache`, `Fix it` for `WIP on main: 1a2b3c4 Fix it`. A message
    /// stored with no prefix (githago's discard copies) is kept whole.
    pub fn label(&self) -> String {
        if let Some(rest) = self.message.strip_prefix("WIP on ").and_then(|r| r.split_once(": ")).map(|(_, r)| r) {
            return rest.split_once(' ').map_or(rest, |(_, subject)| subject).to_owned();
        }
        match self.message.strip_prefix("On ").and_then(|r| r.split_once(": ")) {
            Some((_, rest)) => rest.to_owned(),
            None => self.message.clone(),
        }
    }

    /// The branch it was made on, from git's prefix.
    pub fn branch(&self) -> Option<String> {
        let rest = self.message.strip_prefix("WIP on ").or_else(|| self.message.strip_prefix("On "))?;
        rest.split_once(": ").map(|(b, _)| b.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
    /// The commit it is on (the `HEAD` line).
    pub head: Option<String>,
    pub bare: bool,
    pub prunable: bool,
}

impl Worktree {
    /// Whether the worktree passes the sidebar's query (lower case): its
    /// branch or folder name contains it. An empty query passes all.
    pub fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let folder = self.path.rsplit('/').next().unwrap_or_default();
        folder.to_lowercase().contains(query) || self.branch.as_deref().unwrap_or("detached").to_lowercase().contains(query)
    }
}

impl Stash {
    /// Whether the stash passes the sidebar's query (lower case): its label
    /// contains it. An empty query passes all.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty() || self.label().to_lowercase().contains(query)
    }
}

/// Another worktree's uncommitted work, as the history shows it
/// (docs/design/worktree-wip.md): where it is, which commit it grew from
/// and how many entries `git status` printed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorktreeWip {
    pub path: String,
    /// The worktree's folder name.
    pub name: String,
    pub branch: Option<String>,
    pub head: String,
    pub changed: usize,
}

/// Everything the window shows about one repository at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub root: PathBuf,
    /// The work tree's git directory (`.git`, or a worktree's own) and
    /// the repository's common one (refs, packed-refs): what the watcher
    /// looks at ([`signature`]).
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
    pub name: String,
    /// The checked-out branch, or `None` when HEAD is detached.
    pub head: Option<String>,
    /// The commit HEAD points at (also when detached), read on its own:
    /// the history listed may not reach it. `None` before the first commit.
    pub head_id: Option<String>,
    pub commits: Vec<Commit>,
    /// The history was cut at the limit it was read with: older commits
    /// may follow (the history loads them when scrolled near its end).
    pub more: bool,
    pub unstaged: Vec<FileChange>,
    pub staged: Vec<FileChange>,
    /// The size and modification time of the `unstaged` files as read
    /// ([`files_signature`]): saving a file that is already Modified
    /// changes no status, so the watcher compares this too (A2). `None`
    /// when one was written while the status was read.
    pub files: Option<u64>,
    pub local: Vec<Ref>,
    pub remote: Vec<Ref>,
    pub tags: Vec<Ref>,
    /// The repository's default branch, which the Branch graph colors
    /// take for the trunk ([`trunk_of`]).
    pub trunk: Option<String>,
    pub stashes: Vec<Stash>,
    pub worktrees: Vec<Worktree>,
    /// A merge, rebase, cherry-pick, revert or `git am` under way
    /// (docs/design/everyday-git-2.md, A11): read from its marker files,
    /// so a repository opened mid-merge shows its banner from the first
    /// read, at no git process when nothing is under way.
    pub operation: Option<crate::operation::Operation>,
    /// The branch the history was read for alone
    /// (docs/design/branch-solo.md): `commits` are the commits its tip
    /// reaches. `None`: every branch, remote branch, tag and HEAD.
    pub solo: Option<Solo>,
}

/// A branch the history is narrowed to (docs/design/branch-solo.md): only
/// the commits its tip reaches are listed. A local branch or a remote one,
/// told apart by where its ref lives, since a local name may hold a slash.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Solo {
    /// `main`, `origin/main`, `v1.2.0`.
    pub name: String,
    pub remote: bool,
    /// A tag (docs/design/tag-menu.md): `name` is a tag's, never also `remote`.
    pub tag: bool,
}

impl Solo {
    pub fn local(name: impl Into<String>) -> Self {
        Self { name: name.into(), remote: false, tag: false }
    }

    pub fn remote(name: impl Into<String>) -> Self {
        Self { name: name.into(), remote: true, tag: false }
    }

    pub fn tag(name: impl Into<String>) -> Self {
        Self { name: name.into(), remote: false, tag: true }
    }

    /// Its full ref (`refs/heads/main`), what `git log` walks.
    pub fn rev(&self) -> String {
        if self.tag {
            format!("refs/tags/{}", self.name)
        } else if self.remote {
            format!("refs/remotes/{}", self.name)
        } else {
            format!("refs/heads/{}", self.name)
        }
    }

    /// Its ref is among the snapshot's branches (or tags).
    pub fn exists_in(&self, snapshot: &Snapshot) -> bool {
        let refs = if self.tag {
            &snapshot.tags
        } else if self.remote {
            &snapshot.remote
        } else {
            &snapshot.local
        };
        refs.iter().any(|r| r.name == self.name)
    }
}

impl Snapshot {
    /// The files in conflict (listed in `unstaged` as `Conflicted`).
    pub fn conflicted(&self) -> usize {
        self.unstaged.iter().filter(|f| f.change == Change::Conflicted).count()
    }
}

/// How `git log` writes a commit for [`parse_log`]: the history's read,
/// and the search's (`crate::find`).
pub const LOG_FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D%x1e";

/// How many commits the history loads at first, and how many more each
/// time it is scrolled near its end ([`Snapshot::load_upto`]).
pub const HISTORY_PAGE: usize = 2000;

impl Snapshot {
    /// Reads the repository that contains `dir`, its history to the first
    /// [`HISTORY_PAGE`] commits.
    ///
    /// # Errors
    ///
    /// git's reason.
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
        Self::load_signed(dir, limit).0
    }

    /// [`Snapshot::load_upto`], and the `.git` [`signature`] it read
    /// under (A2, specs/WatcherFirstRead.tla). Once the git directories
    /// are known the signature is taken, then the six reads run, so the
    /// signature comes before anything is read, the first load too. No
    /// read writes the index or takes `index.lock` (`GIT_OPTIONAL_LOCKS=0`):
    /// an operation the user starts, or a git run in a terminal, never
    /// finds githago's read holding it (specs/IndexLock.tla). A stale
    /// index is repaired by the idle watcher instead ([`repair_index`]).
    /// `None` when the directories could not be resolved or another git
    /// was writing the index.
    pub fn load_signed(dir: &Path, limit: usize) -> (Result<Self, String>, Option<u64>) {
        Self::load_signed_solo(dir, limit, None)
    }

    /// [`Snapshot::load_signed`], the history that of `solo` alone when
    /// given (docs/design/branch-solo.md).
    pub fn load_signed_solo(dir: &Path, limit: usize, solo: Option<&Solo>) -> (Result<Self, String>, Option<u64>) {
        #[cfg(debug_assertions)]
        probe::loaded(dir);
        let top = match git(dir, &["rev-parse", "--path-format=absolute", "--show-toplevel", "--git-dir", "--git-common-dir"]) {
            Ok(top) => top,
            Err(e) => return (Err(e), None),
        };
        let mut lines = top.lines().map(|l| PathBuf::from(l.trim()));
        let root = lines.next().unwrap_or_default();
        let git_dir = lines.next().unwrap_or_else(|| root.join(".git"));
        let common_dir = lines.next().unwrap_or_else(|| git_dir.clone());
        let signature = signature(&git_dir, &common_dir);
        (Self::read(root, git_dir, common_dir, limit, solo), signature)
    }

    /// The six reads of [`Snapshot::load_signed`], at once.
    fn read(root: PathBuf, git_dir: PathBuf, common_dir: PathBuf, limit: usize, solo: Option<&Solo>) -> Result<Self, String> {
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let n = limit.max(1).to_string();
        let at = root.as_path();
        let (head, head_id, commits, status, refs, stashes, worktrees) = std::thread::scope(|s| {
            let head = s.spawn(|| git(at, &["symbolic-ref", "--quiet", "--short", "HEAD"]));
            let head_id = s.spawn(|| git(at, &["rev-parse", "--verify", "--quiet", "HEAD"]));
            let log = s.spawn(|| {
                // A soloed branch's tip alone; else the history's own set.
                let rev = solo.map(Solo::rev);
                let revs: Vec<&str> = match &rev {
                    Some(rev) => vec![rev.as_str()],
                    None => vec!["--branches", "--remotes", "--tags", "HEAD"],
                };
                let mut args = vec!["log"];
                args.extend(revs);
                args.extend(["--topo-order", "-n", &n, LOG_FORMAT]);
                if rev.is_some() {
                    args.push("--");
                }
                git(at, &args).map(|out| parse_log(&out))
            });
            let status = s.spawn(|| {
                // The changed files' stat data, taken after the status
                // that listed them but bounded by its start: a write
                // during the read is never folded in as seen.
                let since = std::time::SystemTime::now();
                status(at).map(|(staged, unstaged)| {
                    let files = files_signature(at, &unstaged, Some(since));
                    (staged, unstaged, files)
                })
            });
            let refs = s.spawn(|| {
                let out = git(at, &["for-each-ref", REFS_FORMAT, "refs/heads", "refs/remotes", "refs/tags"])?;
                let (mut local, remote, tags) = parse_refs(&out);
                tracks(at, &out, &mut local);
                let trunk = trunk_of(&out, &local, &remote);
                Ok::<_, String>((local, remote, tags, trunk))
            });
            let stashes = s.spawn(|| git(at, &["stash", "list", STASH_FORMAT]).map(|out| parse_stashes(&out)));
            let worktrees = s.spawn(|| git(at, &["worktree", "list", "--porcelain"]).map(|out| parse_worktrees(&out)));
            (joined(head), joined(head_id), joined(log), joined(status), joined(refs), joined(stashes), joined(worktrees))
        });
        let head = head.ok().map(|s| s.trim().to_owned());
        let head_id = head_id.ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        // A repository with no commits has no history yet; that is not an error.
        let commits = commits.unwrap_or_default();
        let (staged, unstaged, files) = status?;
        let (local, remote, tags, trunk) = refs?;
        let stashes = stashes.unwrap_or_default();
        let worktrees = worktrees.unwrap_or_default();
        let more = commits.len() >= limit;
        let operation = crate::operation::Operation::read(&root, &git_dir, head.as_deref(), &local, &remote, &commits);
        Ok(Self {
            root,
            git_dir,
            common_dir,
            name,
            head,
            head_id,
            commits,
            more,
            unstaged,
            staged,
            files,
            local,
            remote,
            tags,
            trunk,
            stashes,
            worktrees,
            operation,
            solo: solo.cloned(),
        })
    }
}

/// How the refs are read: name, target, HEAD mark, upstream, an empty
/// field where a track would go, the upstream's full name, its symref and
/// the commit an annotated tag points at (peeled). Ahead /
/// behind is not read here: git walks history for each tracking branch,
/// on every load (see [`tracks`]).
const REFS_FORMAT: &str = "--format=%(refname)%1f%(objectname)%1f%(HEAD)%1f%(upstream:short)%1f%1f%(upstream)%1f%(symref)%1f%(*objectname)";

/// The default branch (docs/design/graph-colors.md, section 2.4): the one
/// `<remote>/HEAD` points at, for the checked-out branch's upstream remote
/// (`origin` with none), read from the refs listing `out` in
/// [`REFS_FORMAT`]. Without it, the first of `main`, `master`, `develop`,
/// `trunk` that exists locally or on a remote.
pub fn trunk_of(out: &str, local: &[Ref], remote: &[Ref]) -> Option<String> {
    let upstream = local.iter().find(|r| r.is_head).and_then(|r| r.upstream.as_deref());
    let at = upstream.and_then(|u| remote.iter().find(|r| r.name == u)).and_then(|r| r.name.split_once('/')).map_or("origin", |(r, _)| r);
    let head = format!("refs/remotes/{at}/HEAD");
    let prefix = format!("refs/remotes/{at}/");
    for line in out.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        if f.first() == Some(&head.as_str())
            && let Some(name) = f.get(6).and_then(|t| t.strip_prefix(prefix.as_str())).filter(|n| !n.is_empty())
        {
            return Some(name.to_owned());
        }
    }
    ["main", "master", "develop", "trunk"]
        .into_iter()
        .find(|n| local.iter().any(|r| r.name == *n) || remote.iter().any(|r| r.name.split_once('/').is_some_and(|(_, name)| name == *n)))
        .map(str::to_owned)
}

/// Ahead / behind for each local branch with an upstream, from a cache
/// keyed by (branch tip, upstream tip): a pair is counted once, and only
/// branches whose tip or upstream moved since are counted again, in one
/// `for-each-ref … %(upstream:track)` over just those branches. With 277
/// tracking branches the track read alone took 0.15 s, on every refresh.
fn tracks(at: &Path, out: &str, local: &mut [Ref]) {
    use std::collections::HashMap;
    type Pair = (String, String);
    static CACHE: std::sync::Mutex<Option<HashMap<Pair, Track>>> = std::sync::Mutex::new(None);
    let tips: HashMap<&str, &str> = out
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\x1f');
            Some((f.next()?, f.next()?))
        })
        .collect();
    let full: HashMap<&str, &str> = out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            Some((f.first()?.strip_prefix("refs/heads/")?, *f.get(5)?))
        })
        .collect();
    let pair = |r: &Ref| -> Option<Result<Pair, ()>> {
        r.upstream.as_ref()?;
        let upstream = full.get(r.name.as_str()).copied().filter(|u| !u.is_empty())?;
        Some(tips.get(upstream).map(|tip| (r.target.clone(), (*tip).to_owned())).ok_or(()))
    };
    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let cache = cache.get_or_insert_with(HashMap::new);
    let mut missing = Vec::new();
    for r in local.iter_mut() {
        match pair(r) {
            None => {}
            // The upstream is set but its ref is not there: deleted on the remote.
            Some(Err(())) => r.track = Track { gone: true, ..Track::default() },
            Some(Ok(key)) => match cache.get(&key) {
                Some(track) => r.track = *track,
                None => missing.push(format!("refs/heads/{}", r.name)),
            },
        }
    }
    if missing.is_empty() {
        return;
    }
    if cache.len() > 10_000 {
        cache.clear();
    }
    for chunk in missing.chunks(256) {
        let mut args = vec!["for-each-ref", "--format=%(refname)%1f%(upstream:track)"];
        args.extend(chunk.iter().map(String::as_str));
        // The C locale: `%(upstream:track)` is translated otherwise.
        let Ok(counted) = git_c(at, &args) else { continue };
        for line in counted.lines() {
            let Some((name, track)) = line.split_once('\x1f') else { continue };
            let Some(r) = name.strip_prefix("refs/heads/").and_then(|n| local.iter_mut().find(|r| r.name == n)) else { continue };
            let track = Track::parse(track);
            r.track = track;
            if let Some(Ok(key)) = pair(r) {
                cache.insert(key, track);
            }
        }
    }
}

/// How the stash list is read: `stash@{0}`, commit id, time, parents, subject.
const STASH_FORMAT: &str = "--format=%gd%x1f%H%x1f%ct%x1f%P%x1f%s";

/// The work tree's status as [`Snapshot`] reads it: (staged, unstaged).
///
/// # Errors
///
/// git's reason.
pub fn status(root: &Path) -> Result<(Vec<FileChange>, Vec<FileChange>), String> {
    git(root, &["status", "--porcelain=v1", "-z", "--untracked-files=all"]).map(|out| parse_status(&out))
}

/// What the watcher compares (A2): the size and modification time of
/// `HEAD` and `index` in `git_dir`, and of `packed-refs`, `config` (the
/// upstreams), every file under `refs/` and `logs/refs/stash` in
/// `common_dir`, and the in-progress markers (`MERGE_HEAD`,
/// `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `rebase-merge/`, `rebase-apply/`,
/// `sequencer/`, a rebase's step) in `git_dir`, hashed. Metadata only, no
/// git process. `None` while `index.lock` exists (another git is writing:
/// wait for it), so lock churn alone never shows as a change.
pub fn signature(git_dir: &Path, common_dir: &Path) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    if git_dir.join("index.lock").exists() {
        return None;
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut stat = |path: &Path| {
        path.hash(&mut hasher);
        if let Ok(meta) = std::fs::metadata(path) {
            meta.len().hash(&mut hasher);
            meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).hash(&mut hasher);
        }
    };
    stat(&git_dir.join("HEAD"));
    stat(&git_dir.join("index"));
    stat(&common_dir.join("packed-refs"));
    stat(&common_dir.join("logs/refs/stash"));
    // A branch's upstream lives in the config.
    stat(&common_dir.join("config"));
    // An operation under way starts, steps or ends (A11).
    for mark in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "sequencer"] {
        stat(&git_dir.join(mark));
    }
    stat(&git_dir.join("rebase-merge/msgnum"));
    stat(&git_dir.join("rebase-apply/next"));
    let mut dirs = vec![common_dir.join("refs")];
    let mut files = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => dirs.push(path),
                Ok(_) if path.extension().is_some_and(|e| e == "lock") => {}
                Ok(_) => files.push(path),
                Err(_) => {}
            }
        }
    }
    files.sort();
    for file in &files {
        stat(file);
    }
    Some(hasher.finish())
}

/// The size and modification time of each of `files` in the work tree
/// at `root`, hashed: what the watcher compares besides the status, as a
/// file saved again while already Modified (or Untracked) changes no
/// status line (A2). With `since`, `None` when a file was modified at or
/// after it (and not in the future): written while the status that
/// listed it was read, so the stat data may be newer than the content
/// shown.
pub fn files_signature(root: &Path, files: &[FileChange], since: Option<std::time::SystemTime>) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for file in files {
        file.path.hash(&mut hasher);
        // A deleted file has nothing to stat; a missing one hashes as such.
        let Ok(meta) = std::fs::symlink_metadata(root.join(&file.path)) else {
            0u8.hash(&mut hasher);
            continue;
        };
        let modified = meta.modified().ok();
        // A file dated in the future (a clock skew) is no write of now:
        // it would otherwise never settle.
        if since.is_some_and(|since| modified.is_some_and(|m| m >= since && m <= std::time::SystemTime::now())) {
            return None;
        }
        meta.len().hash(&mut hasher);
        modified.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).hash(&mut hasher);
    }
    Some(hasher.finish())
}

/// githago's own writers of the index of the work tree at `root`, one at
/// a time: an operation's git ([`index_writer`]) and the watcher's repair
/// ([`repair_index`]). git takes `index.lock` with `O_EXCL` and gives up
/// at once when it is there, so without this an operation could fail on
/// githago's own repair (specs/IndexLock.tla, `Mutex`).
fn index_mutex(root: &Path) -> std::sync::Arc<std::sync::Mutex<()>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut locks = LOCKS.get_or_init(Mutex::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    locks.entry(root.to_path_buf()).or_default().clone()
}

/// Runs `work`, an operation on the repository at `root` that may write
/// its index, while the watcher's [`repair_index`] cannot run: it waits
/// for one that is running (about 10 ms) to let go.
pub fn index_writer<T>(root: &Path, work: impl FnOnce() -> T) -> T {
    let lock = index_mutex(root);
    let _held = lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    work()
}

/// The paths whose index stat data is stale: listed by `git diff-files`
/// (the index against the work tree by stat data, no content read) but
/// not changed by content in `unstaged` (the status that hashed them).
/// Files touched with the same content (a formatter, a build, an editor
/// saving again) make every status hash them again until the index is
/// refreshed.
///
/// # Errors
///
/// git's reason.
pub fn stale_index(root: &Path, unstaged: &[FileChange]) -> Result<bool, String> {
    let out = git(root, &["diff-files", "--name-only", "-z"])?;
    let changed: std::collections::HashSet<&str> =
        unstaged.iter().filter(|f| f.change != Change::Untracked).map(|f| f.path.as_str()).collect();
    Ok(out.split('\0').filter(|p| !p.is_empty()).any(|p| !changed.contains(p)))
}

/// Brings the index's stat data up to date (`git update-index -q
/// --refresh`), the one index write githago makes on its own. Only the
/// idle watcher calls it, and only when [`stale_index`] says so, so a git
/// the user runs in a terminal meets the lock rarely, for about 10 ms.
/// Skipped (false) when one of githago's operations is writing the index
/// ([`index_writer`]) or another git holds `index.lock`.
pub fn repair_index(root: &Path, git_dir: &Path) -> bool {
    let lock = index_mutex(root);
    let Ok(_held) = lock.try_lock() else { return false };
    if git_dir.join("index.lock").exists() {
        return false;
    }
    #[cfg(debug_assertions)]
    probe::repaired(root);
    // It exits 1 when a file's content changed: still a repair.
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(["update-index", "-q", "--refresh"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    command.status().is_ok_and(|s| s.success() || s.code() == Some(1))
}

/// What a stash operation says when the stash it was asked about has left
/// the stash list (dropped or popped elsewhere).
pub const STASH_GONE: &str = "That stash is no longer on the stash list.";

/// Where stash `id` (its commit) is on the stash list now: `stash@{n}`.
///
/// # Errors
///
/// [`STASH_GONE`] when it is no longer listed.
pub fn stash_ref(root: &Path, id: &str) -> Result<String, String> {
    let list = parse_stashes(&git(root, &["stash", "list", STASH_FORMAT])?);
    list.into_iter().find(|s| s.id == id).map(|s| s.name).ok_or_else(|| STASH_GONE.to_owned())
}

/// Puts every change (staged, unstaged and new files) on the stash list,
/// with `message` when it is not blank, and makes the work tree clean.
///
/// # Errors
///
/// git's reason.
pub fn stash_push(root: &Path, message: &str) -> Result<(), String> {
    let message = message.trim();
    let mut args = vec!["stash", "push", "--quiet", "--include-untracked"];
    if !message.is_empty() {
        // One argument: the message is never read as an option.
        args.extend(["--message", message]);
    }
    git(root, &args).map(drop)
}

/// What can be done with a stash on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StashOp {
    /// Bring the changes back and drop the stash (git keeps it on a conflict).
    Pop,
    /// Bring the changes back and keep the stash.
    Apply,
    /// Throw the stash away.
    Drop,
}

impl StashOp {
    fn verb(self) -> &'static str {
        match self {
            Self::Pop => "pop",
            Self::Apply => "apply",
            Self::Drop => "drop",
        }
    }

    /// Runs on stash `id` (its commit), whose place on the list is looked
    /// up now; `label` names it in what the error bar says.
    ///
    /// # Errors
    ///
    /// [`STASH_GONE`]; when git refuses (changes in the way), a sentence
    /// saying so. git's own output follows. `Ok(true)`: it stopped on
    /// conflicts and the stash is kept, which the banner says, not the
    /// error bar (A11).
    pub fn run(self, root: &Path, id: &str, label: &str) -> Result<bool, String> {
        let at = stash_ref(root, id)?;
        let verb = self.verb();
        let Err(error) = git(root, &["stash", verb, "--quiet", &at]) else { return Ok(false) };
        if self == Self::Drop {
            return Err(format!("Couldn't drop “{label}”.\n\n{error}"));
        }
        let conflicted = status(root).map_or(0, |(_, unstaged)| unstaged.iter().filter(|f| f.change == Change::Conflicted).count());
        if conflicted > 0 {
            return Ok(true);
        }
        Err(format!(
            "Couldn't {verb} “{label}”: your uncommitted changes to these files are in the way. Commit or stash them first.\n\n{error}"
        ))
    }
}

/// The files stash `id` holds: its index and work-tree changes against
/// the commit it was made on, and the new files it keeps (as Added).
///
/// # Errors
///
/// git's reason.
pub fn stash_files(root: &Path, id: &str) -> Result<Vec<FileChange>, String> {
    let out = git(root, &["stash", "show", "--name-status", "-z", "-M", "--include-untracked", id])
        .or_else(|_| git(root, &["stash", "show", "--name-status", "-z", "-M", id]))?;
    Ok(parse_name_status(&out))
}

/// What can be done with a local branch from its row's menu or the
/// toolbar's Branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchOp {
    /// A new branch `name` at `from` (a branch or commit); with `switch`,
    /// checked out (`git switch -c`), carrying the changes along.
    Create {
        name: String,
        from: String,
        switch: bool,
    },
    Rename {
        from: String,
        to: String,
    },
    /// `git branch -d`, or with `force` `-D` (commits only it has are
    /// lost). With `expect` (a delete the user confirmed), neither: the
    /// count is checked again against what was confirmed and the ref is
    /// removed by compare-and-delete ([`Confirmed`]); `force` is then
    /// needed only for a count above 0.
    Delete {
        name: String,
        force: bool,
        expect: Option<Confirmed>,
    },
    SetUpstream {
        name: String,
        upstream: String,
    },
    UnsetUpstream {
        name: String,
    },
}

impl BranchOp {
    /// # Errors
    ///
    /// Why the name was refused, or a plain sentence and git's message.
    pub fn run(&self, root: &Path) -> Result<(), String> {
        match self {
            Self::Create { name, from, switch } => {
                let name = RefName::Branch.verify(root, name)?;
                if *switch {
                    git(root, &["switch", "--quiet", "-c", &name, from]).map(drop)
                } else {
                    git(root, &["branch", "--", &name, from]).map(drop)
                }
            }
            Self::Rename { from, to } => {
                let to = RefName::Branch.verify(root, to)?;
                git(root, &["branch", "-m", "--", from, &to]).map(drop).map_err(|e| format!("Couldn't rename {from} to {to}.\n\n{e}"))
            }
            Self::Delete { name, force, expect: Some(confirmed) } => confirmed.delete(root, name, *force),
            Self::Delete { name, force, expect: None } => {
                git(root, &["branch", if *force { "-D" } else { "-d" }, "--", name]).map(drop).map_err(|e| {
                    let elsewhere = git(root, &["worktree", "list", "--porcelain"])
                        .is_ok_and(|out| parse_worktrees(&out).iter().any(|w| w.branch.as_deref() == Some(name.as_str())));
                    if elsewhere {
                        format!("Couldn't delete {name}: it is checked out in another worktree.\n\n{e}")
                    } else {
                        format!("Couldn't delete {name}.\n\n{e}")
                    }
                })
            }
            Self::SetUpstream { name, upstream } => git(root, &["branch", &format!("--set-upstream-to={upstream}"), "--", name]).map(drop),
            Self::UnsetUpstream { name } => git(root, &["branch", "--unset-upstream", "--", name]).map(drop),
        }
    }
}

/// What the tag menu needs to know about a tag that takes git to find
/// out (docs/design/tag-menu.md, section 5.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagFacts {
    pub name: String,
    /// What `refs/tags/<name>` holds: the tag object of an annotated tag,
    /// else the commit. The compare-and-delete and the restore use it.
    pub object: String,
    pub annotated: bool,
    /// The commit it ends at; `None` for a tag on a tree or a blob.
    pub commit: Option<String>,
    /// That commit's subject, for the delete alert.
    pub summary: String,
    /// An annotated tag's first line; empty otherwise.
    pub subject: String,
    /// An annotated tag's whole message, without a signature block.
    pub message: String,
    /// The repository's remotes, the push remote first, then the rest
    /// alphabetically.
    pub remotes: Vec<String>,
}

/// The repository's remotes, alphabetically.
pub fn remote_names(root: &Path) -> Vec<String> {
    let mut remotes: Vec<String> =
        git_c(root, &["remote"]).unwrap_or_default().lines().map(str::to_owned).filter(|r| !r.is_empty()).collect();
    remotes.sort();
    remotes
}

/// Reads `name`'s facts and the remotes, all local: no network. Two git
/// processes: one `for-each-ref` (the tag, its commit and the commit's
/// subject) and one `config` (the remotes and HEAD's). `head` is the
/// checked-out branch, from the snapshot, `None` when detached.
///
/// # Errors
///
/// A sentence when the tag is gone, else git's reason.
pub fn tag_facts(root: &Path, name: &str, head: Option<&str>) -> Result<TagFacts, String> {
    let full = format!("refs/tags/{name}");
    let format = "--format=%(refname)%1f%(objecttype)%1f%(objectname)%1f%(contents:subject)%1f%(contents:signature)%1f%(*objecttype)%1f%(*objectname)%1f%(*subject)%1f%(contents)%1e";
    let out = git_c(root, &["for-each-ref", format, &full])?;
    let record = out
        .split('\x1e')
        .map(|r| r.trim_start_matches('\n'))
        .find_map(|r| {
            let f: Vec<&str> = r.splitn(9, '\x1f').collect();
            (f.len() == 9 && f[0] == full).then(|| f.into_iter().map(str::to_owned).collect::<Vec<String>>())
        })
        .ok_or_else(|| format!("{name} is gone."))?;
    let annotated = record[1] == "tag";
    // A lightweight tag is its commit; an annotated one points at it. A tag
    // of a tag (rare) is peeled by rev-parse.
    let (commit, summary) = if !annotated {
        ((record[1] == "commit").then(|| record[2].clone()), record[3].trim().to_owned())
    } else if record[5] == "commit" {
        (Some(record[6].clone()), record[7].trim().to_owned())
    } else {
        let commit = git_c(root, &["rev-parse", "--verify", "--quiet", &format!("{full}^{{commit}}")]).ok().map(|c| c.trim().to_owned());
        let summary = commit
            .as_deref()
            .and_then(|c| git_c(root, &["log", "-1", "--format=%s", c, "--"]).ok())
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        (commit, summary)
    };
    let (subject, message) = if annotated {
        let all = record[8].as_str();
        let signature = record[4].as_str();
        let body = if signature.is_empty() { all } else { all.strip_suffix(signature).unwrap_or(all) };
        (record[3].clone(), body.trim_end().to_owned())
    } else {
        (String::new(), String::new())
    };
    // `git config` exits 1 when nothing matches: no remotes.
    let config = git_c(root, &["config", "--get-regexp", r"^(remote\..*\.url|branch\..*\.remote)$"]).unwrap_or_default();
    let head_key = head.map(|h| format!("branch.{h}.remote"));
    let mut remotes: Vec<String> = Vec::new();
    let mut tracked = None;
    for line in config.lines() {
        let Some((key, value)) = line.split_once(' ') else { continue };
        if let Some(r) = key.strip_prefix("remote.").and_then(|k| k.strip_suffix(".url")) {
            if !remotes.iter().any(|x| x == r) {
                remotes.push(r.to_owned());
            }
        } else if head_key.as_deref() == Some(key) {
            tracked = Some(value.trim().to_owned());
        }
    }
    remotes.sort();
    let push = tracked.filter(|r| remotes.contains(r)).or_else(|| remotes.iter().find(|r| *r == "origin").cloned());
    if let Some(push) = push {
        remotes.retain(|r| *r != push);
        remotes.insert(0, push);
    }
    Ok(TagFacts { name: name.to_owned(), object: record[2].clone(), annotated, commit, summary, subject, message, remotes })
}

/// The tags `remote` has, by name, each with the object it holds (one
/// `ls-remote`: it takes the network, so never on a menu's path).
///
/// # Errors
///
/// git's reason.
pub fn remote_tags(root: &Path, remote: &str) -> Result<std::collections::HashMap<String, String>, String> {
    let out = git_c(root, &["ls-remote", "--tags", "--refs", "--", remote])?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let (oid, name) = l.split_once('\t')?;
            Some((name.strip_prefix("refs/tags/")?.to_owned(), oid.trim().to_owned()))
        })
        .collect())
}

/// What can be done to a tag from its menu (docs/design/tag-menu.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagOp {
    /// Removes the local tag only if it still holds `oid`: a
    /// compare-and-delete (`git update-ref -d <ref> <oid>`).
    Delete { name: String, oid: String },
    /// Sends `refs/tags/<name>` to `remote`.
    Push { remote: String, name: String },
    /// Deletes `name` on `remote` only while it holds `oid` (a lease: a
    /// different tag of the name, or none, is refused).
    DeleteRemote { remote: String, name: String, oid: String },
    /// Puts a deleted tag back at `oid` (create only): Undo of a Delete.
    Restore { name: String, oid: String },
}

impl TagOp {
    /// # Errors
    ///
    /// A plain sentence, then git's message.
    pub fn run(&self, root: &Path) -> Result<(), String> {
        match self {
            Self::Delete { name, oid } => {
                let full = format!("refs/tags/{name}");
                git_c(root, &["update-ref", "-d", &full, oid]).map(drop).map_err(|e| {
                    if git_c(root, &["rev-parse", "--verify", "--quiet", &full]).is_ok() {
                        format!("{name} moved since the menu opened. Nothing was deleted.\n\n{e}")
                    } else {
                        format!("{name} is already gone. Nothing was deleted.\n\n{e}")
                    }
                })
            }
            Self::Push { remote, name } => {
                let full = format!("refs/tags/{name}");
                git_c(root, &["push", "--", remote, &full]).map(drop).map_err(|e| {
                    if e.contains("already exists") || e.contains("rejected") {
                        format!("{remote} already has a different {name}. Nothing was pushed.\n\n{e}")
                    } else {
                        format!("Couldn't push {name} to {remote}.\n\n{e}")
                    }
                })
            }
            Self::DeleteRemote { remote, name, oid } => {
                let full = format!("refs/tags/{name}");
                let lease = format!("--force-with-lease={full}:{oid}");
                match git_c(root, &["push", &lease, "--delete", "--", remote, &full]) {
                    Ok(_) => Ok(()),
                    // The lease is refused when the remote has no tag of the
                    // name either (a local-only tag, read before the remote
                    // was): nothing to delete there, so that is done.
                    Err(e) if e.contains("stale info") => match git_c(root, &["ls-remote", "--tags", "--refs", "--", remote, &full]) {
                        Ok(out) if out.trim().is_empty() => Ok(()),
                        _ => Err(format!("{remote} has a different {name} than the one deleted here. Nothing was deleted there.\n\n{e}")),
                    },
                    Err(e) => Err(format!("Couldn't delete {name} on {remote}.\n\n{e}")),
                }
            }
            Self::Restore { name, oid } => {
                let full = format!("refs/tags/{name}");
                if git_c(root, &["rev-parse", "--verify", "--quiet", &full]).is_ok() {
                    return Err(format!("{name} exists again; nothing was restored."));
                }
                if git_c(root, &["cat-file", "-e", oid]).is_err() {
                    return Err(format!("git has cleaned up {name}'s object; it can't be restored."));
                }
                git_c(root, &["update-ref", &full, oid, ""]).map(drop).map_err(|e| format!("Couldn't restore {name}.\n\n{e}"))
            }
        }
    }
}

/// How many commits only branch `name` has: not in HEAD, nor in its
/// upstream when that exists. What a delete would leave unreachable.
///
/// # Errors
///
/// git's reason.
pub fn unmerged(root: &Path, name: &str, upstream: Option<&str>) -> Result<usize, String> {
    let upstream = upstream.filter(|u| git(root, &["rev-parse", "--verify", "--quiet", &format!("{u}^{{commit}}")]).is_ok());
    not_on(root, name, &[Some("HEAD"), upstream])
}

/// How many commits of branch `name` are on none of `others`.
fn not_on(root: &Path, name: &str, others: &[Option<&str>]) -> Result<usize, String> {
    not_on_rev(root, &format!("refs/heads/{name}"), others)
}

/// How many commits of `rev` are on none of `others`.
fn not_on_rev(root: &Path, rev: &str, others: &[Option<&str>]) -> Result<usize, String> {
    let mut args = vec!["rev-list", "--count", rev, "--not"];
    args.extend(others.iter().flatten());
    args.push("--");
    git(root, &args)?.trim().parse().map_err(|e| format!("git rev-list: {e}"))
}

/// What deleting branch `name` would lose, and where its commits are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Merged {
    /// [`unmerged`]: the commits only this branch has.
    pub count: usize,
    /// All its commits are on HEAD.
    pub on_head: bool,
    /// All its commits are on its upstream (one that exists).
    pub on_upstream: bool,
}

/// The commits a [`Merged`] was counted at: the branch's tip, HEAD's
/// (none while HEAD is unborn) and the upstream's (with its name; none
/// when it has none or it is gone). The count is a function of these
/// three, so the same three mean the same count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tips {
    pub tip: String,
    pub head: Option<String>,
    pub upstream: Option<(String, String)>,
}

impl Tips {
    /// Branch `name`'s tip, HEAD's and `upstream`'s, now.
    ///
    /// # Errors
    ///
    /// git's reason when the branch is not there.
    pub fn read(root: &Path, name: &str, upstream: Option<&str>) -> Result<Self, String> {
        let commit =
            |rev: &str| git(root, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]).ok().map(|s| s.trim().to_owned());
        let tip = commit(&format!("refs/heads/{name}")).ok_or_else(|| format!("There is no branch {name}."))?;
        let upstream = upstream.and_then(|u| commit(u).map(|at| (u.to_owned(), at)));
        Ok(Self { tip, head: commit("HEAD"), upstream })
    }
}

/// [`unmerged`], and which of HEAD and the upstream hold the branch's
/// commits. With a count of 0 nothing becomes unreachable, though `git
/// branch -d` may still refuse (it checks only the upstream when one is
/// set), so such a delete goes by [`BranchOp::Delete`]'s `expect`.
///
/// # Errors
///
/// git's reason.
pub fn merged(root: &Path, name: &str, upstream: Option<&str>) -> Result<Merged, String> {
    merged_at(root, name, upstream).map(|(merged, _)| merged)
}

/// [`merged`], and the [`Tips`] it counted at: the commits are resolved
/// first and counted by id, so the count is exactly theirs. A delete the
/// user confirms passes them back ([`BranchOp::Delete`]), and is refused
/// when any moved meanwhile (specs/BranchDelete.tla, `Recheck`).
///
/// # Errors
///
/// git's reason.
pub fn merged_at(root: &Path, name: &str, upstream: Option<&str>) -> Result<(Merged, Tips), String> {
    let tips = Tips::read(root, name, upstream)?;
    let head = tips.head.as_deref();
    let upstream = tips.upstream.as_ref().map(|(_, at)| at.as_str());
    let count = not_on_rev(root, &tips.tip, &[head, upstream])?;
    if count > 0 {
        return Ok((Merged { count, on_head: false, on_upstream: false }, tips));
    }
    let on_head = head.is_some() && not_on_rev(root, &tips.tip, &[head])? == 0;
    let on_upstream = upstream.is_some() && not_on_rev(root, &tips.tip, &[upstream])? == 0;
    Ok((Merged { count, on_head, on_upstream }, tips))
}

/// What the user confirmed deleting: the count the alert named and the
/// [`Tips`] it was counted at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmed {
    pub count: usize,
    pub tips: Tips,
}

impl Confirmed {
    /// Deletes branch `name` only as confirmed: when its tip, HEAD and
    /// the upstream are still the commits counted (so the count is still
    /// the one named), the branch is not checked out in any worktree, and
    /// `force` was given for a count above 0. The ref is removed by
    /// compare-and-delete at the tip counted (`git update-ref -d`), so a
    /// commit made on it after the check still makes the delete fail;
    /// then its config section (upstream) goes.
    fn delete(&self, root: &Path, name: &str, force: bool) -> Result<(), String> {
        let upstream = self.tips.upstream.as_ref().map(|(u, _)| u.as_str());
        let now = Tips::read(root, name, upstream)?;
        if now != self.tips {
            return Err(format!("{name} changed since you confirmed; try again."));
        }
        if self.count > 0 && !force {
            return Err(format!("Couldn't delete {name}: it has commits on no other branch."));
        }
        let worktrees = git(root, &["worktree", "list", "--porcelain"]).map(|out| parse_worktrees(&out))?;
        if worktrees.iter().any(|w| w.branch.as_deref() == Some(name)) {
            return Err(format!("Couldn't delete {name}: it is checked out in a worktree."));
        }
        let branch = format!("refs/heads/{name}");
        git(root, &["update-ref", "-d", &branch, &self.tips.tip])
            .map_err(|e| format!("{name} changed since you confirmed; try again.\n\n{e}"))?;
        // No section (no upstream ever set) is not an error.
        let _ = git(root, &["config", "--remove-section", &format!("branch.{name}")]);
        Ok(())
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
    /// Runs the operation in `root`.
    ///
    /// # Errors
    ///
    /// git's reason.
    pub fn run(&self, root: &Path) -> Result<(), String> {
        match self {
            Op::Stage(paths) if paths.is_empty() => git(root, &["add", "--all"]).map(drop),
            Op::Stage(paths) => git(root, &with_paths(&[LITERAL, "add", "--all", "--"], paths)).map(drop),
            Op::Unstage(paths) => {
                // An unborn branch has no HEAD to restore the index from.
                let born = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok();
                let args: &[&str] =
                    if born { &[LITERAL, "restore", "--staged", "--"] } else { &[LITERAL, "rm", "--cached", "-r", "--quiet", "--"] };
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
        let out =
            Command::new("git").arg("-C").arg(root).args(args).env("GIT_INDEX_FILE", &temp).output().map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
        }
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

pub use crate::image_diff::Version;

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
    /// What a stash (its commit) holds, in one file or all: its index and
    /// work-tree changes and the new files it keeps.
    Stash { id: String, path: Option<String> },
    /// A file in conflict: its conflict regions, ours against theirs
    /// (`hunks::conflict_patch`).
    Conflict(String),
}

impl DiffSource {
    /// The work-tree diff of `file` on its side of the index.
    pub fn of_file(file: &FileChange, staged: bool) -> Self {
        match (staged, file.change) {
            (false, Change::Conflicted) => Self::Conflict(file.path.clone()),
            (true, _) => Self::Staged(file.path.clone()),
            (false, Change::Untracked) => Self::Untracked(file.path.clone()),
            (false, _) => Self::Unstaged(file.path.clone()),
        }
    }

    /// The path it shows, or `None` for a whole commit.
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Unstaged(p) | Self::Staged(p) | Self::Untracked(p) | Self::Conflict(p) => Some(p),
            Self::Commit { path, .. } | Self::Stash { path, .. } => path.as_deref(),
            Self::AgainstWorkTree(_) => None,
        }
    }

    /// The raw bytes of a work-tree diff (unstaged, staged, untracked),
    /// what a hunk or line patch is cut from (A4): no colour, no external
    /// diff or textconv, three lines of context, `a/` and `b/` whatever
    /// the user's config says. `None` for the other sources.
    ///
    /// # Errors
    ///
    /// git's reason.
    pub fn load_raw(&self, root: &Path) -> Option<Result<Vec<u8>, String>> {
        self.load_raw_with(root, &[])
    }

    /// [`DiffSource::load_raw`] with `options` after its `-U3` (a later
    /// `-U<n>` wins).
    fn load_raw_with(&self, root: &Path, options: &[String]) -> Option<Result<Vec<u8>, String>> {
        const FLAGS: [&str; 6] = ["--no-color", "--no-ext-diff", "--no-textconv", "-U3", "--src-prefix=a/", "--dst-prefix=b/"];
        let with = |head: &[&str], tail: &[&str]| -> Vec<String> {
            let head = head.iter().chain(FLAGS.iter()).map(|s| (*s).to_owned());
            head.chain(options.iter().cloned()).chain(tail.iter().map(|s| (*s).to_owned())).collect()
        };
        let (args, ok) = match self {
            Self::Unstaged(p) => (with(&[LITERAL, "diff"], &["-M", "--", p]), 0),
            Self::Staged(p) => (with(&[LITERAL, "diff", "--cached"], &["-M", "--", p]), 0),
            // `--no-index` exits 1 when the files differ, which they do.
            Self::Untracked(p) => (with(&["diff", "--no-index"], &["--", "/dev/null", p]), 1),
            _ => return None,
        };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Some(git_bytes(root, &args, ok))
    }

    /// The unified diff, as `git diff` writes it.
    ///
    /// # Errors
    ///
    /// git's reason, or why the file can't be read.
    pub fn load(&self, root: &Path) -> Result<String, String> {
        self.load_with(root, &[])
    }

    /// [`DiffSource::load`] with `options` (`DiffOptions::git_args`:
    /// whitespace left out, another context size) given to git right
    /// after its command. With none, a work-tree diff is byte for byte the
    /// one staging reads ([`DiffSource::load_raw`]). A conflict's regions
    /// take none.
    ///
    /// # Errors
    ///
    /// git's reason, or why the file can't be read.
    pub fn load_with(&self, root: &Path, options: &[String]) -> Result<String, String> {
        if let Some(raw) = self.load_raw_with(root, options) {
            return raw.map(|b| String::from_utf8_lossy(&b).into_owned());
        }
        // `args` with `options` after the command (`diff`, `show`,
        // `diff-tree`, `stash show`), before revisions and paths.
        let run = |args: &[&str]| -> Result<String, String> {
            let command = args.iter().position(|a| matches!(*a, "diff" | "show" | "diff-tree")).map_or(0, |i| i + 1);
            let mut all: Vec<&str> = args[..command].to_vec();
            all.extend(options.iter().map(String::as_str));
            all.extend(&args[command..]);
            git(root, &all)
        };
        match self {
            Self::Unstaged(_) | Self::Staged(_) | Self::Untracked(_) => unreachable!("read raw above"),
            // A conflict's regions; nothing when none is left. A binary
            // file gets git's own "Binary files … differ" line, so the
            // diff can tell it apart and say to take one side.
            Self::Conflict(p) => {
                let bytes = std::fs::read(root.join(p)).map_err(|e| format!("{p}: {e}"))?;
                if bytes.contains(&0) {
                    return Ok(format!("diff --git a/{p} b/{p}\nBinary files a/{p} and b/{p} differ\n"));
                }
                if crate::hunks::regions(&bytes).is_empty() {
                    return Ok(String::new());
                }
                Ok(crate::hunks::conflict_patch(p, &bytes))
            }
            Self::AgainstWorkTree(id) => run(&["diff", "-M", id]),
            Self::Stash { id, path: None } => {
                run(&["stash", "show", "-p", "-M", "--include-untracked", id]).or_else(|_| run(&["stash", "show", "-p", "-M", id]))
            }
            // `stash show` takes no path: the stash against its base, then
            // its untracked part (a root commit, `^3`) for a new file.
            Self::Stash { id, path: Some(p) } => {
                let base = format!("{id}^1");
                let tracked = run(&[LITERAL, "diff", "-M", &base, id, "--", p])?;
                let untracked = format!("{id}^3");
                if !tracked.trim().is_empty() || git(root, &["rev-parse", "--verify", "--quiet", &untracked]).is_err() {
                    return Ok(tracked);
                }
                run(&[LITERAL, "show", "--format=", "--patch", &untracked, "--", p])
            }
            Self::Commit { id, parent, path } => {
                let mut args = match parent {
                    Some(parent) => vec!["diff", "-M", parent.as_str(), id.as_str()],
                    None => vec!["diff-tree", "--root", "-p", "-M", "--no-commit-id", id.as_str()],
                };
                if let Some(p) = path {
                    args.insert(0, LITERAL);
                    args.extend(["--", p.as_str()]);
                }
                run(&args)
            }
        }
    }

    /// Where the old and new versions of the file it shows are, for an
    /// image's diff (D4); `old_path` is its path before a rename, when the
    /// patch says so. `None` for everything against the work tree, a whole
    /// commit or stash, and a conflict (whose sides are taken whole). A
    /// version that is not there (an added file's old side) reads as
    /// none.
    pub fn image_versions(&self, old_path: Option<&str>) -> Option<(Option<Version>, Option<Version>)> {
        let path = self.path()?.to_owned();
        let old = old_path.unwrap_or(&path).to_owned();
        let blob = |rev: &str, p: &str| Some(Version::Blob(format!("{rev}:{p}")));
        Some(match self {
            // `:path` is the index's.
            Self::Unstaged(_) => (blob("", &old), Some(Version::WorkTree(path))),
            Self::Staged(_) => (blob("HEAD", &old), blob("", &path)),
            Self::Untracked(_) => (None, Some(Version::WorkTree(path))),
            Self::Commit { id, parent, .. } => (parent.as_deref().and_then(|p| blob(p, &old)), blob(id, &path)),
            Self::Stash { id, .. } => (blob(&format!("{id}^1"), &old), blob(id, &path)),
            Self::AgainstWorkTree(_) | Self::Conflict(_) => return None,
        })
    }

    /// An image's two versions (D4), read: `None` when it shows no single
    /// image file, or neither version is an image. A new file of a stash
    /// is in its untracked part (`^3`).
    pub fn load_images(&self, root: &Path, patch: &str) -> Option<crate::image_diff::ImagePair> {
        let file = self.path()?;
        let by_name = crate::image_diff::image_type(file);
        let binary = patch.lines().any(|l| l.starts_with("Binary files ") || l == "GIT binary patch");
        if by_name.is_none() && !binary {
            return None;
        }
        let old_path = patch.lines().find_map(|l| l.strip_prefix("rename from "));
        let (old, new) = self.image_versions(old_path)?;
        let read = |v: &Option<Version>| v.as_ref().and_then(|v| crate::image_diff::read(root, v, by_name));
        let mut pair = crate::image_diff::ImagePair { old: read(&old), new: read(&new) };
        if pair.new.is_none()
            && let Self::Stash { id, .. } = self
        {
            pair.new = read(&Some(Version::Blob(format!("{id}^3:{file}"))));
        }
        (pair.old.is_some() || pair.new.is_some()).then_some(pair)
    }
}

/// A file's content as the file view's File display reads it
/// (docs/design/file-display.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileText {
    /// Its text (lossy as UTF-8).
    Text(String),
    /// It has a NUL byte: there is no text to show.
    Binary,
    /// The revision has no such file (a commit that deleted it), or the
    /// work tree has none.
    Missing,
}

impl FileText {
    /// The text of `path` at `rev`, or in the work tree for `None`.
    ///
    /// # Errors
    ///
    /// git's reason, or why the work-tree file can't be read.
    pub fn read(root: &Path, rev: Option<&str>, path: &str) -> Result<Self, String> {
        let bytes = match rev {
            Some(rev) => match blob_at(root, &format!("{rev}:{path}"))? {
                Some(bytes) => bytes,
                // A path the commit does not have: a deletion, not a failure.
                None => return Ok(Self::Missing),
            },
            None => match std::fs::read(root.join(path)) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::Missing),
                Err(e) => return Err(format!("{path}: {e}")),
            },
        };
        if bytes.contains(&0) {
            return Ok(Self::Binary);
        }
        Ok(Self::Text(String::from_utf8_lossy(&bytes).into_owned()))
    }
}

/// The blob `spec` (`rev:path`) names, in one `git cat-file --batch`
/// process: `None` when there is no such path (a deletion), whatever the
/// language git speaks. A directory is not a file: `None` too.
fn blob_at(root: &Path, spec: &str) -> Result<Option<Vec<u8>>, String> {
    let out = git_with_raw(root, &["cat-file", "--batch"], format!("{spec}\n").as_bytes())?;
    // `<oid> <type> <size>\n<content>\n`, or `<spec> missing\n`.
    let Some(end) = out.iter().position(|b| *b == b'\n') else { return Ok(None) };
    let header = String::from_utf8_lossy(&out[..end]);
    if header.ends_with(" missing") {
        return Ok(None);
    }
    let mut parts = header.rsplitn(3, ' ');
    let size = parts.next().and_then(|n| n.parse::<usize>().ok());
    let kind = parts.next();
    match (kind, size) {
        (Some("blob"), Some(size)) if out.len() >= end + 1 + size => Ok(Some(out[end + 1..end + 1 + size].to_vec())),
        (Some("tree" | "commit" | "tag"), _) => Ok(None),
        _ => Err(format!("{spec}: {header}")),
    }
}

/// A commit's whole message and the files it changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CommitDetail {
    pub message: String,
    pub files: Vec<FileChange>,
    /// Each file's lines added and removed, by its (new) path; a binary
    /// file is not in it.
    pub lines: std::sync::Arc<std::collections::HashMap<String, (usize, usize)>>,
}

impl CommitDetail {
    /// Commit `id`'s message and the files it changed against `parent`.
    ///
    /// # Errors
    ///
    /// git's reason.
    pub fn load(root: &Path, id: &str, parent: Option<&str>) -> Result<Self, String> {
        let message = git(root, &["log", "-1", "--format=%B", id])?.trim_end().to_owned();
        // One read for both: `--raw` says each file's status, `--numstat`
        // its lines (docs/design/commit-file-lines.md).
        let out = match parent {
            Some(parent) => git(root, &["diff", "--raw", "--numstat", "-z", "-M", parent, id])?,
            None => git(root, &["diff-tree", "--root", "-r", "--no-commit-id", "--raw", "--numstat", "-z", "-M", id])?,
        };
        let (files, lines) = parse_raw_numstat(&out);
        Ok(Self { message, files, lines: std::sync::Arc::new(lines) })
    }
}

/// `--raw --numstat -z`: first the raw records (`:modes shas STATUS`,
/// then one path, or two for a rename or copy), then the numstat ones
/// (`added\tremoved\tpath`, or `added\tremoved\t` then the old and new
/// paths for a rename; `-` for a binary file's counts).
pub fn parse_raw_numstat(out: &str) -> (Vec<FileChange>, std::collections::HashMap<String, (usize, usize)>) {
    let mut files = Vec::new();
    let mut lines = std::collections::HashMap::new();
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    while let Some(field) = fields.next() {
        if let Some(raw) = field.strip_prefix(':') {
            let code = raw.rsplit(' ').next().and_then(|s| s.bytes().next()).unwrap_or(b'M');
            if matches!(code, b'R' | b'C') {
                fields.next();
            }
            let Some(path) = fields.next() else { break };
            files.push(FileChange { path: path.to_owned(), change: Change::of(code).unwrap_or(Change::Modified) });
            continue;
        }
        let mut parts = field.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let path = if path.is_empty() {
            // A rename: the old path, then the new.
            fields.next();
            match fields.next() {
                Some(new) => new,
                None => break,
            }
        } else {
            path
        };
        if let (Ok(a), Ok(r)) = (added.parse(), removed.parse()) {
            lines.insert(path.to_owned(), (a, r));
        }
    }
    (files, lines)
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

    /// Runs it against `root`'s remotes.
    ///
    /// # Errors
    ///
    /// git's reason.
    pub fn run(self, root: &Path) -> Result<(), String> {
        match self {
            Self::Fetch => git(root, FETCH).map(drop),
            Self::Pull(strategy) => pull(root, strategy),
            Self::Push => {
                let upstream = git(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]).is_ok();
                if upstream { git(root, &["push"]).map(drop) } else { git(root, &["push", "--set-upstream", "origin", "HEAD"]).map(drop) }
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
    let out = git(root, &["for-each-ref", REFS_FORMAT, "refs/remotes", "refs/tags"])?;
    let (_, remote, tags) = parse_refs(&out);
    Ok((remote, tags))
}

/// `git pull` with `strategy`. A merge or rebase that stops on a conflict
/// is left in progress (A11): the banner says so and offers Continue and
/// Abort, so this is not an error. One already under way before the pull
/// (which git refuses to pull over) is git's error.
fn pull(root: &Path, strategy: PullStrategy) -> Result<(), String> {
    let what = match strategy {
        PullStrategy::FastForward => return git(root, strategy.args()).map(drop),
        PullStrategy::Merge => "merge",
        PullStrategy::Rebase => "rebase",
    };
    let before = in_progress(root, what);
    let Err(error) = git_env(root, strategy.args(), &[("GIT_EDITOR", "true")]) else { return Ok(()) };
    if before || !in_progress(root, what) {
        return Err(error);
    }
    Ok(())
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
    /// Stops made by [`Stop::child`]: stopping this stops them too.
    children: Vec<Stop>,
}

impl Stop {
    pub fn stop(&self) {
        let children = {
            let Ok(mut s) = self.0.lock() else { return };
            s.stopped = true;
            if let Some(group) = s.group.take() {
                terminate(group);
            }
            std::mem::take(&mut s.children)
        };
        for c in children {
            c.stop();
        }
    }

    /// A stop of its own (one git of several run for one job) that this
    /// one ends too; stopped already when this is.
    pub fn child(&self) -> Stop {
        let child = Stop::default();
        if let Ok(mut s) = self.0.lock() {
            if s.stopped {
                child.stop();
            } else {
                s.children.push(child.clone());
            }
        }
        child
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
            .env("GIT_OPTIONAL_LOCKS", "0")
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

/// [`git_stoppable`] for a long output: `input` goes to git's stdin, and
/// its stdout is handed to `on_chunk` as it arrives, not kept. Ends when
/// `stop` is stopped.
pub(crate) fn git_stream(dir: &Path, args: &[&str], input: String, stop: &Stop, mut on_chunk: impl FnMut(&[u8])) -> Result<(), String> {
    use std::io::{Read, Write};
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
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env_remove("GIT_GLOB_PATHSPECS")
            .env_remove("GIT_NOGLOB_PATHSPECS")
            .env_remove("GIT_ICASE_PATHSPECS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|e| format!("git: {e}"))?;
        s.group = Some(child.id());
        child
    };
    // The input and the errors move on threads of their own, so git never
    // blocks on a full pipe either way.
    let mut stdin = child.stdin.take().expect("piped");
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let mut err_pipe = child.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = err_pipe.read_to_end(&mut out);
        out
    });
    let mut out = child.stdout.take().expect("piped");
    let mut buf = vec![0u8; 64 * 1024];
    // A stop ends the process group, which ends this read.
    while let Ok(n) = out.read(&mut buf) {
        if n == 0 {
            break;
        }
        on_chunk(&buf[..n]);
    }
    let status = {
        let mut s = stop.0.lock().map_err(|e| e.to_string())?;
        let status = child.wait();
        s.group = None;
        status.map_err(|e| format!("git: {e}"))?
    };
    let _ = writer.join();
    let errors = errors.join().unwrap_or_default();
    if stop.is_stopped() {
        Err(stopped())
    } else if status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&errors).trim().to_owned())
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
        let path = std::env::var_os("PATH")
            .and_then(|paths| std::env::split_paths(&paths).map(|d| d.join("git")).find(|p| p.is_file()).map(|p| p.display().to_string()));
        Some(Self { version, path })
    }
}

/// The e-mail git signs new commits with here (`user.email`), lower case;
/// `None` when it is not set.
pub fn user_email(root: &Path) -> Option<String> {
    let out = git(root, &["config", "user.email"]).ok()?;
    let email = out.trim().to_lowercase();
    (!email.is_empty()).then_some(email)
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
    run_git(dir, args, ok, false)
}

/// [`git`] in the C locale, for output githago parses that git translates.
pub(crate) fn git_c(dir: &Path, args: &[&str]) -> Result<String, String> {
    run_git(dir, args, 0, true)
}

/// [`git`] with `envs` set (`GIT_EDITOR=true` for a command that would
/// open an editor), in the C locale.
pub(crate) fn git_env(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Result<String, String> {
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(envs.iter().copied())
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_GLOB_PATHSPECS")
        .env_remove("GIT_NOGLOB_PATHSPECS")
        .env_remove("GIT_ICASE_PATHSPECS")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(if err.is_empty() { String::from_utf8_lossy(&out.stdout).trim().to_owned() } else { err })
    }
}

/// [`git_allowing`]'s output as raw bytes, never re-encoded.
pub(crate) fn git_bytes(dir: &Path, args: &[&str], ok: i32) -> Result<Vec<u8>, String> {
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_GLOB_PATHSPECS")
        .env_remove("GIT_NOGLOB_PATHSPECS")
        .env_remove("GIT_ICASE_PATHSPECS")
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() || out.status.code() == Some(ok) {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// [`git_with_input`] of raw bytes (a patch for `git apply`).
pub(crate) fn git_with_bytes(dir: &Path, args: &[&str], input: &[u8]) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let mut stdin = child.stdin.take().expect("piped");
    let input = input.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    let _ = writer.join();
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// [`git_with_bytes`] returning the output's bytes (a blob).
fn git_with_raw(dir: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    use std::process::Stdio;
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let mut stdin = child.stdin.take().expect("piped");
    let input = input.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    let _ = writer.join();
    if out.status.success() { Ok(out.stdout) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
}

fn run_git(dir: &Path, args: &[&str], ok: i32, c_locale: bool) -> Result<String, String> {
    #[cfg(debug_assertions)]
    probe::ran(dir);
    let mut command = Command::new("git");
    if c_locale {
        command.env("LC_ALL", "C");
    }
    let out = command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        // Reads never write the index back (`git status` refreshing its
        // stat data would): githago's own reads must not look like a
        // change to the watcher (A2).
        .env("GIT_OPTIONAL_LOCKS", "0")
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
                stash: None,
                worktree: None,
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
        let upstream = f.get(3).map(|u| u.trim()).filter(|u| !u.is_empty()).map(str::to_owned);
        let track = f.get(4).map_or_else(Track::default, |t| Track::parse(t));
        let r =
            |name: &str| Ref { name: name.to_owned(), target: f[1].to_owned(), is_head: f[2] == "*", upstream: upstream.clone(), track };
        if let Some(name) = f[0].strip_prefix("refs/heads/") {
            local.push(r(name));
        } else if let Some(name) = f[0].strip_prefix("refs/remotes/") {
            if !name.ends_with("/HEAD") {
                remote.push(r(name));
            }
        } else if let Some(name) = f[0].strip_prefix("refs/tags/") {
            // An annotated tag's target is its commit, not the tag object
            // (a press on its row reveals the commit).
            let mut tag = r(name);
            if let Some(peeled) = f.get(7).map(|p| p.trim()).filter(|p| !p.is_empty()) {
                peeled.clone_into(&mut tag.target);
            }
            tags.push(tag);
        }
    }
    (local, remote, tags)
}

/// `git stash list` in [`STASH_FORMAT`]: `stash@{0}`, id, time, parents,
/// subject.
pub fn parse_stashes(out: &str) -> Vec<Stash> {
    out.lines()
        .filter_map(|l| {
            let mut f = l.splitn(5, '\x1f');
            let (name, id, time, parents, message) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
            Some(Stash {
                name: name.to_owned(),
                id: id.to_owned(),
                time: time.parse().unwrap_or(0),
                message: message.to_owned(),
                base: parents.split(' ').next().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// The history's commits with each stash woven in as a row of its own
/// (docs/design/stash-graph.md, section 2.1): `None` when none is placed.
/// A stash's entry has its commit's id, its time, the stash's label as its
/// summary and, as its only parent, its base whenever the base is among
/// the loaded rows (however far below: its dashed connector joins them);
/// otherwise none, so its mark stands alone (docs/design/graph-bands.md,
/// section 2.7: a lane held for a base not loaded would run to the bottom
/// edge and widen the graph). A stash older than every loaded row is left
/// out until its time is reached (`more`).
pub fn weave_stashes(commits: &[Commit], stashes: &[Stash], more: bool) -> Option<Vec<Commit>> {
    if stashes.is_empty() {
        return None;
    }
    let listed: Vec<(&str, i64)> = commits.iter().map(|c| (c.id.as_str(), c.time)).collect();
    let wanted: Vec<(&str, i64)> = stashes.iter().map(|s| (s.base.as_str(), s.time)).collect();
    let placed = crate::graph::weave(&listed, &wanted, more);
    if placed.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(commits.len() + placed.len());
    let mut next = placed.iter().peekable();
    for at in 0..=commits.len() {
        while let Some(&(_, si)) = next.next_if(|&&(p, _)| p == at) {
            let s = &stashes[si];
            let based = commits.iter().any(|c| c.id == s.base);
            out.push(Commit {
                id: s.id.clone(),
                parents: if based { vec![s.base.clone()] } else { Vec::new() },
                time: s.time,
                summary: s.label(),
                stash: Some(s.clone()),
                ..Commit::default()
            });
        }
        if let Some(c) = commits.get(at) {
            out.push(c.clone());
        }
    }
    Some(out)
}

/// Each worktree's work in progress as an entry of its own, directly above
/// the row of the commit the worktree is on, below any stash woven there
/// (docs/design/worktree-wip.md, section 2.2). Several on one commit go in
/// folder-name order. One whose HEAD is not among `listed` is left out
/// until its page lands.
pub fn weave_worktrees(listed: Vec<Commit>, wips: &[WorktreeWip]) -> Vec<Commit> {
    if wips.is_empty() {
        return listed;
    }
    let mut ordered: Vec<&WorktreeWip> = wips.iter().collect();
    ordered.sort_by_key(|w| (w.name.to_lowercase(), w.path.clone()));
    let mut out = Vec::with_capacity(listed.len() + wips.len());
    for c in listed {
        if c.stash.is_none() && c.worktree.is_none() {
            for w in ordered.iter().filter(|w| w.head == c.id) {
                out.push(Commit {
                    id: format!("worktree:{}", w.path),
                    parents: vec![c.id.clone()],
                    time: c.time,
                    summary: String::from("// WIP"),
                    worktree: Some((*w).clone()),
                    ..Commit::default()
                });
            }
        }
        out.push(c);
    }
    out
}

/// The worktrees whose changes the history may show: not bare, not
/// prunable, with a HEAD and a folder, and not `root` itself (its changes
/// are the top Work in progress row).
pub fn worktree_candidates(worktrees: &[Worktree], root: &Path) -> Vec<Worktree> {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    worktrees
        .iter()
        .filter(|w| !w.bare && !w.prunable && w.head.is_some())
        .filter(|w| {
            let p = Path::new(&w.path);
            p.is_dir() && std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()) != root
        })
        .cloned()
        .collect()
}

/// The `candidates` whose HEAD is among the `listed` commits: a row for
/// another is never drawn (until its page lands), so its status is not read.
pub fn listed_worktrees(candidates: Vec<Worktree>, listed: &[Commit]) -> Vec<Worktree> {
    let ids: std::collections::HashSet<&str> = listed.iter().map(|c| c.id.as_str()).collect();
    candidates.into_iter().filter(|w| w.head.as_deref().is_some_and(|h| ids.contains(h))).collect()
}

/// How long one worktree's status may run before it is given up.
const WORKTREE_STATUS_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);
/// How many worktrees' statuses run at once.
const WORKTREE_STATUS_POOL: usize = 4;

/// The entries `git status` prints for the worktree at `dir`, `Err(true)`
/// when it ran out of time (and was killed), `Err(false)` when it failed.
fn worktree_changes(dir: &Path, limit: std::time::Duration) -> Result<usize, bool> {
    use std::io::Read;
    use std::process::Stdio;
    #[cfg(debug_assertions)]
    probe::ran(dir);
    // Clamped to the utility tier where macOS offers it: a pass over many
    // worktrees stays behind the window's own reads. The background tier
    // (`-b`) throttles disk I/O so hard that a status takes minutes.
    let taskpolicy = Path::new("/usr/sbin/taskpolicy");
    let mut command = if taskpolicy.is_file() {
        let mut c = Command::new(taskpolicy);
        c.args(["-c", "utility", "git"]);
        c
    } else {
        Command::new("git")
    };
    let mut child = command
        .arg("-C")
        .arg(dir)
        .args(["status", "--porcelain=v1", "-z", "--untracked-files=normal", "--ignore-submodules=all", "--no-renames"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| false)?;
    let mut pipe = child.stdout.take().ok_or(false)?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = pipe.read_to_end(&mut out);
        out
    });
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(true);
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(_) => return Err(false),
        }
    };
    let out = reader.join().map_err(|_| false)?;
    if !status.success() {
        return Err(false);
    }
    Ok(out.split(|b| *b == 0).filter(|e| !e.is_empty()).count())
}

/// What one status pass over the worktrees found.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WipRead {
    /// The worktrees with changes.
    pub wips: Vec<WorktreeWip>,
    /// Whether any status ran out of time (such a pass says nothing about
    /// how long a normal one takes).
    pub timed_out: bool,
    /// The candidates' paths read to the end, in this pass or an earlier
    /// one (clean ones too): the next pass gives them the plain limit.
    pub read: Vec<String>,
}

/// Reads the changes of every candidate, four at a time, each limited to
/// five seconds (docs/design/worktree-wip.md, section 2.6). One that timed
/// out keeps its count from `previous`; one that failed, or has no changes,
/// has no entry. The paths of `previous` count as read before. Blocking:
/// run it off the engine thread.
pub fn read_worktree_wips(candidates: &[Worktree], previous: &[WorktreeWip]) -> Vec<WorktreeWip> {
    let read: Vec<String> = previous.iter().map(|p| p.path.clone()).collect();
    read_worktree_wips_with(candidates, previous, &read, WORKTREE_STATUS_LIMIT).wips
}

/// As `read_worktree_wips`, with `read`, the paths an earlier pass read to
/// the end (clean worktrees too, which `previous` does not list), and what
/// the pass learned (`WipRead`). A worktree not in `read` gets four times
/// the limit, 20 s, so a cold first pass does not drop its row; one in
/// `read` gets the plain 5 s. A path that timed out is not read: it keeps
/// 20 s on the next pass.
pub fn read_worktree_wips_timed(candidates: &[Worktree], previous: &[WorktreeWip], read: &[String]) -> WipRead {
    read_worktree_wips_with(candidates, previous, read, WORKTREE_STATUS_LIMIT)
}

/// How long the status of a worktree may run: `limit`, and four times that
/// for one not read to the end before.
fn status_limit(limit: std::time::Duration, read_before: bool) -> std::time::Duration {
    if read_before { limit } else { limit * 4 }
}

/// The pass itself, with `limit` as the plain limit: a path in `read` gets
/// it, any other four times it (`status_limit`). One that times out keeps
/// its count from `previous` and is left out of `WipRead::read` (a path
/// read before stays in it).
fn read_worktree_wips_with(candidates: &[Worktree], previous: &[WorktreeWip], read: &[String], limit: std::time::Duration) -> WipRead {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![None::<WorktreeWip>; candidates.len()]);
    let done = std::sync::Mutex::new(Vec::<String>::new());
    let timed_out = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..WORKTREE_STATUS_POOL.min(candidates.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(w) = candidates.get(i) else { break };
                    let Some(head) = w.head.clone() else { continue };
                    let seen = previous.iter().find(|p| p.path == w.path).map(|p| p.changed);
                    let limit = status_limit(limit, read.contains(&w.path));
                    let outcome = worktree_changes(Path::new(&w.path), limit);
                    // Read to the end, or failed (asking longer will not help).
                    if outcome != Err(true)
                        && let Ok(mut d) = done.lock()
                    {
                        d.push(w.path.clone());
                    }
                    let changed = match outcome {
                        Ok(n) => n,
                        Err(true) => {
                            timed_out.store(true, Ordering::Relaxed);
                            seen.unwrap_or(0)
                        }
                        Err(false) => 0,
                    };
                    if changed == 0 {
                        continue;
                    }
                    let name = Path::new(&w.path).file_name().map_or_else(|| w.path.clone(), |n| n.to_string_lossy().into_owned());
                    if let Ok(mut r) = results.lock() {
                        r[i] = Some(WorktreeWip { path: w.path.clone(), name, branch: w.branch.clone(), head, changed });
                    }
                }
            });
        }
    });
    let done = done.into_inner().unwrap_or_default();
    let read = candidates.iter().filter(|w| read.contains(&w.path) || done.contains(&w.path)).map(|w| w.path.clone()).collect();
    WipRead { wips: results.into_inner().unwrap_or_default().into_iter().flatten().collect(), timed_out: timed_out.into_inner(), read }
}

pub fn parse_worktrees(out: &str) -> Vec<Worktree> {
    let mut list = Vec::new();
    for block in out.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        let (mut head, mut bare, mut prunable) = (None, false, false);
        for line in block.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(p.to_owned());
            } else if let Some(b) = line.strip_prefix("branch ") {
                branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_owned());
            } else if let Some(h) = line.strip_prefix("HEAD ") {
                head = Some(h.trim().to_owned());
            } else if line == "bare" {
                bare = true;
            } else if line == "prunable" || line.starts_with("prunable ") {
                prunable = true;
            }
        }
        if let Some(path) = path {
            list.push(Worktree { path, branch, head, bare, prunable });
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
        watched: usize,
        repaired: usize,
        graph: usize,
    }

    static COUNTS: Mutex<BTreeMap<PathBuf, Count>> = Mutex::new(BTreeMap::new());
    /// Each listed commit's id, lane and lead's faint line, by folder.
    type Laid = Vec<(String, u8, bool)>;
    static LANES: Mutex<BTreeMap<PathBuf, Laid>> = Mutex::new(BTreeMap::new());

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

    /// The watcher started a load of the repository at `dir` (A2).
    pub fn watched(dir: &Path) {
        count(dir, |c| c.watched += 1);
    }

    /// The watcher repaired the index of the repository at `dir`.
    pub(crate) fn repaired(dir: &Path) {
        count(dir, |c| c.repaired += 1);
    }

    /// The graph's rows (or inks) of the repository at `dir` are worked out.
    pub(crate) fn graph_ran(dir: &Path) {
        count(dir, |c| c.graph += 1);
    }

    /// The graph's rows of the repository at `dir` were laid out: the first
    /// rows' ids and lanes are kept (docs/design/branch-lead-lane.md).
    pub(crate) fn graph_lanes<'a>(dir: &Path, ids: impl Iterator<Item = &'a str>, rows: &[crate::graph::Row]) {
        let lanes: Laid = ids.zip(rows).take(2000).map(|(id, r)| (id.to_owned(), r.lane, r.lead_ghost)).collect();
        LANES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(key(dir), lanes);
    }

    /// Each listed commit's id and lane in the last layout of `dir` (up to
    /// the first 2,000 rows).
    pub fn lanes_of(dir: &Path) -> Vec<(String, u8)> {
        let lanes = LANES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        lanes.get(&key(dir)).map(|l| l.iter().map(|(id, lane, _)| (id.clone(), *lane)).collect()).unwrap_or_default()
    }

    /// The listed commits of `dir`'s last layout whose rows carry the
    /// lead's faint line (docs/design/branch-lead-lane.md, section 15).
    pub fn lead_ghosts_of(dir: &Path) -> Vec<String> {
        let lanes = LANES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        lanes.get(&key(dir)).map(|l| l.iter().filter(|r| r.2).map(|r| r.0.clone()).collect()).unwrap_or_default()
    }

    /// How many times the graph's rows and inks of `dir` have been worked
    /// out (docs/design/perf-pass.md, P3: a status-only refresh adds none).
    pub fn graph_runs_of(dir: &Path) -> usize {
        read(dir).graph
    }

    /// The index repairs the watcher made in `dir` so far.
    pub fn repairs_of(dir: &Path) -> usize {
        read(dir).repaired
    }

    /// The loads the watcher started for the repository at `dir` so far.
    pub fn watcher_loads_of(dir: &Path) -> usize {
        read(dir).watched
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
    #[test]
    fn a_worktree_matches_by_branch_or_folder_and_a_stash_by_label() {
        let w = Worktree { path: "/work/crepe-api".into(), branch: Some("Feat/Login".into()), head: None, bare: false, prunable: false };
        assert!(w.matches(""));
        assert!(w.matches("login") && w.matches("crepe") && !w.matches("nope"));
        let detached = Worktree { branch: None, ..w };
        assert!(detached.matches("detach"));
        let stash =
            Stash { name: "stash@{0}".into(), id: "a".into(), time: 0, message: "On main: Try The Cache".into(), base: String::new() };
        assert!(stash.matches("cache") && stash.matches("") && !stash.matches("main"));
    }

    #[test]
    fn raw_and_numstat_give_each_file_its_status_and_lines() {
        let out = concat!(
            ":100644 100644 aaa bbb M\0src/a.rs\0",
            ":100644 100644 ccc ddd R087\0old/b.rs\0new/b.rs\0",
            ":000000 100644 000 eee A\0img.png\0",
            ":100644 000000 fff 000 D\0gone.txt\0",
            "12\t3\tsrc/a.rs\0",
            "4\t1\t\0old/b.rs\0new/b.rs\0",
            "-\t-\timg.png\0",
            "0\t7\tgone.txt\0",
        );
        let (files, lines) = super::parse_raw_numstat(out);
        let got: Vec<(&str, super::Change)> = files.iter().map(|f| (f.path.as_str(), f.change)).collect();
        assert_eq!(
            got,
            [
                ("src/a.rs", super::Change::Modified),
                ("new/b.rs", super::Change::of(b'R').unwrap()),
                ("img.png", super::Change::Added),
                ("gone.txt", super::Change::Deleted),
            ]
        );
        assert_eq!(lines.get("src/a.rs"), Some(&(12, 3)));
        assert_eq!(lines.get("new/b.rs"), Some(&(4, 1)), "a rename by its new path");
        assert_eq!(lines.get("img.png"), None, "a binary file has no lines");
        assert_eq!(lines.get("gone.txt"), Some(&(0, 7)));
        // The same files as --name-status gives.
        let names = "M\0src/a.rs\0R087\0old/b.rs\0new/b.rs\0A\0img.png\0D\0gone.txt\0";
        assert_eq!(files, super::parse_name_status(names));
    }

    #[test]
    fn only_worktrees_on_a_listed_commit_are_read() {
        let wt =
            |path: &str, head: &str| Worktree { path: path.into(), branch: None, head: Some(head.into()), bare: false, prunable: false };
        let listed = [Commit { id: "a".into(), ..Commit::default() }, Commit { id: "b".into(), ..Commit::default() }];
        let kept = listed_worktrees(vec![wt("/x", "a"), wt("/y", "zz"), wt("/z", "b")], &listed);
        assert_eq!(kept.iter().map(|w| w.path.as_str()).collect::<Vec<_>>(), ["/x", "/z"]);
    }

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
    fn ahead_behind_follows_the_tips_and_says_gone() {
        let (base, mine) = diverged("tracks");
        git(&mine, &["fetch", "--quiet", "origin"]).unwrap();
        git(&mine, &["branch", "--quiet", "old"]).unwrap();
        git(&mine, &["config", "branch.old.remote", "origin"]).unwrap();
        git(&mine, &["config", "branch.old.merge", "refs/heads/deleted"]).unwrap();
        let track = |name: &str| Snapshot::load(&mine).unwrap().local.into_iter().find(|r| r.name == name).unwrap().track;
        assert_eq!(track("main"), Track { ahead: 1, behind: 1, gone: false });
        assert_eq!(track("main"), Track { ahead: 1, behind: 1, gone: false }, "from the cache, the same");
        assert_eq!(track("old"), Track { ahead: 0, behind: 0, gone: true });
        std::fs::write(mine.join("d.txt"), "d").unwrap();
        git(&mine, &["add", "."]).unwrap();
        git(&mine, &["commit", "--quiet", "-m", "More"]).unwrap();
        assert_eq!(track("main"), Track { ahead: 2, behind: 1, gone: false }, "a moved tip is counted again");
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

    /// A pull that stops on a conflict is left in progress, not aborted
    /// (A11): the read after it shows the operation and the conflicted
    /// file, and Abort takes it back to where it was.
    #[test]
    fn a_pull_that_stops_on_a_conflict_is_left_in_progress() {
        for (strategy, kind) in
            [(PullStrategy::Merge, crate::operation::Kind::Merge), (PullStrategy::Rebase, crate::operation::Kind::Rebase)]
        {
            let (base, mine) = diverged_on(&format!("conflict-{}", strategy.name()), "b.txt");
            let head = git(&mine, &["rev-parse", "HEAD"]).unwrap();
            Remote::Pull(strategy).run(&mine).unwrap();
            let what = if kind == crate::operation::Kind::Merge { "merge" } else { "rebase" };
            assert!(in_progress(&mine, what), "{strategy:?}: left under way");
            let snapshot = Snapshot::load(&mine).unwrap();
            assert_eq!(snapshot.operation.as_ref().map(|o| o.kind), Some(kind), "{strategy:?}");
            assert_eq!(snapshot.conflicted(), 1, "{strategy:?}");
            crate::operation::abort(&mine, kind).unwrap();
            assert!(!in_progress(&mine, what), "{strategy:?}: aborted");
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
            refs: ["HEAD -> main", "origin/main", "origin/HEAD", "tag: v1", "feature/x", "origin/dev"].map(str::to_owned).to_vec(),
            ..Commit::default()
        };
        let remote =
            |name: &str| Ref { name: name.to_owned(), target: String::new(), is_head: false, upstream: None, track: Track::default() };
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
        assert_eq!(detached.decorations(&[]), Vec::new());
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
        assert_eq!(load().staged, Vec::new());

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
        assert_eq!(DiffSource::Unstaged("a.txt".into()).load(&dir).unwrap(), "");
        assert!(DiffSource::Staged("a.txt".into()).load(&dir).unwrap().contains("+two"));
        Op::Commit { message: "Second\n\nBody".into(), amend: false }.run(&dir).unwrap();
        let id = git(&dir, &["rev-parse", "HEAD"]).unwrap().trim().to_owned();

        let detail = CommitDetail::load(&dir, &id, Some(&root_id)).unwrap();
        assert_eq!(detail.message, "Second\n\nBody");
        assert_eq!(detail.files, [FileChange { path: "a.txt".into(), change: Change::Modified }]);
        assert_eq!(detail.lines.get("a.txt"), Some(&(1, 1)));
        let first = CommitDetail::load(&dir, &root_id, None).unwrap();
        assert_eq!(first.files[0].change, Change::Added);

        let patch = DiffSource::Commit { id: root_id, parent: None, path: None }.load(&dir).unwrap();
        assert!(patch.contains("+one"), "{patch}");
        let patch =
            DiffSource::Commit { id, parent: Some(git(&dir, &["rev-parse", "HEAD~1"]).unwrap().trim().into()), path: Some("a.txt".into()) }
                .load(&dir)
                .unwrap();
        assert!(patch.contains("-one") && patch.contains("+two"), "{patch}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The diff options (D3) reach every kind of diff; with none, a
    /// work-tree diff is the one staging reads.
    #[test]
    fn diff_options_reach_git() {
        use std::fmt::Write as _;

        use crate::diff_options::{Context, DiffOptions, Whitespace};
        let dir = std::env::temp_dir().join(format!("githago-diff-options-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        let body: String = (1..=30).fold(String::new(), |mut s, n| {
            let _ = writeln!(s, "line {n}");
            s
        });
        std::fs::write(dir.join("a.txt"), &body).unwrap();
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "First".into(), amend: false }.run(&dir).unwrap();
        // Line 5 indented (whitespace only), line 20 changed.
        let changed = body.replace("line 5\n", "    line 5\n").replace("line 20\n", "LINE 20\n");
        std::fs::write(dir.join("a.txt"), &changed).unwrap();
        let opts = |whitespace, context| DiffOptions { whitespace, context, ..DiffOptions::default() }.git_args();
        let source = DiffSource::Unstaged("a.txt".into());

        let plain = source.load_with(&dir, &[]).unwrap();
        assert_eq!(plain.as_bytes(), source.load_raw(&dir).unwrap().unwrap(), "no options: the diff staging reads");
        assert!(plain.contains("+    line 5"), "{plain}");
        let ignored = source.load_with(&dir, &opts(Whitespace::All, Context::Three)).unwrap();
        assert!(!ignored.contains("line 5\n+") && !ignored.contains("+    line 5") && ignored.contains("+LINE 20"), "{ignored}");
        assert!(
            source.load_with(&dir, &opts(Whitespace::Amount, Context::Three)).unwrap().contains("+    line 5"),
            "-b keeps new indentation"
        );

        let zero = source.load_with(&dir, &opts(Whitespace::Show, Context::None)).unwrap();
        assert!(zero.contains("@@ -20 +20 @@"), "{zero}");
        let whole = source.load_with(&dir, &opts(Whitespace::Show, Context::WholeFile)).unwrap();
        assert!(whole.contains("@@ -1,30 +1,30 @@"), "{whole}");

        // A commit's diff takes them after its command too.
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "Second".into(), amend: false }.run(&dir).unwrap();
        let id = git(&dir, &["rev-parse", "HEAD"]).unwrap().trim().to_owned();
        let parent = Some(git(&dir, &["rev-parse", "HEAD~1"]).unwrap().trim().to_owned());
        let commit = DiffSource::Commit { id, parent, path: Some("a.txt".into()) };
        let shown = commit.load_with(&dir, &opts(Whitespace::All, Context::Ten)).unwrap();
        assert!(!shown.contains("+    line 5") && shown.contains("@@ -10,21 +10,21 @@"), "{shown}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An image's versions, for each kind of diff of one file (D4).
    #[test]
    fn image_versions_by_source() {
        use crate::image_diff::tests::png;
        let dir = std::env::temp_dir().join(format!("githago-diff-images-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&dir, &["config", "user.name", "Test"]).unwrap();
        git(&dir, &["config", "user.email", "test@example.com"]).unwrap();
        std::fs::write(dir.join("logo.png"), png(16, 8)).unwrap();
        Op::Stage(vec![]).run(&dir).unwrap();
        Op::Commit { message: "First".into(), amend: false }.run(&dir).unwrap();
        std::fs::write(dir.join("logo.png"), png(32, 24)).unwrap();
        std::fs::write(dir.join("new.png"), png(4, 4)).unwrap();

        let source = DiffSource::Unstaged("logo.png".into());
        let pair = source.load_images(&dir, &source.load(&dir).unwrap()).unwrap();
        assert_eq!(pair.old.as_ref().and_then(|s| s.dimensions), Some((16, 8)));
        assert_eq!(pair.new.as_ref().and_then(|s| s.dimensions), Some((32, 24)));
        let untracked = DiffSource::Untracked("new.png".into());
        let pair = untracked.load_images(&dir, &untracked.load(&dir).unwrap()).unwrap();
        assert!(pair.old.is_none());
        assert_eq!(pair.new.map(|s| (s.mime, s.dimensions)), Some(("image/png", Some((4, 4)))));

        Op::Stage(vec!["logo.png".into()]).run(&dir).unwrap();
        let staged = DiffSource::Staged("logo.png".into());
        let pair = staged.load_images(&dir, &staged.load(&dir).unwrap()).unwrap();
        assert_eq!((pair.old.unwrap().dimensions, pair.new.unwrap().dimensions), (Some((16, 8)), Some((32, 24))));
        assert_eq!(DiffSource::Unstaged("a.txt".into()).load_images(&dir, "+text\n"), None, "not an image");
        assert_eq!(DiffSource::AgainstWorkTree("HEAD".into()).image_versions(None), None);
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

    #[test]
    fn the_trunk_is_what_the_remote_head_points_at_else_a_usual_name() {
        let out = "refs/heads/feature\x1fa\x1f*\x1forigin/feature\x1f\x1f\x1f\n\
                   refs/remotes/origin/HEAD\x1fa\x1f \x1f\x1f\x1f\x1frefs/remotes/origin/develop\n\
                   refs/remotes/origin/develop\x1fa\x1f \x1f\x1f\x1f\x1f\n";
        let (local, remote, _) = parse_refs(out);
        assert_eq!(trunk_of(out, &local, &remote).as_deref(), Some("develop"));
        let out = "refs/heads/master\x1fa\x1f*\x1f\x1f\x1f\x1f\nrefs/heads/work\x1fa\x1f \x1f\x1f\x1f\x1f\n";
        let (local, remote, _) = parse_refs(out);
        assert_eq!(trunk_of(out, &local, &remote).as_deref(), Some("master"));
        let out = "refs/heads/work\x1fa\x1f*\x1f\x1f\x1f\x1f\n";
        let (local, remote, _) = parse_refs(out);
        assert_eq!(trunk_of(out, &local, &remote), None);
    }

    #[test]
    fn lanes_say_ahead_behind_in_a_few_characters() {
        let t = |ahead, behind, gone| Track { ahead, behind, gone }.lane();
        let lane = |s: &str| s.replace(' ', "\u{2009}").replace("\u{2009}↓", " ↓");
        assert_eq!(t(0, 0, false), (String::new(), String::new()), "in step, or no upstream: nothing");
        assert_eq!(t(1, 0, false), (lane("↑ 1"), "1 ahead".to_owned()));
        assert_eq!(t(0, 1, false), (lane("↓ 1"), "1 behind".to_owned()));
        assert_eq!(t(2, 5, false), (lane("↑ 2 ↓ 5"), "2 ahead, 5 behind".to_owned()));
        assert_eq!(t(999, 0, false).0, lane("↑ 999"));
        assert_eq!(t(1000, 1000, false), (lane("↑ 999+ ↓ 999+"), "1000 ahead, 1000 behind".to_owned()), "spoken exactly");
        assert_eq!(t(0, 0, true), ("gone".to_owned(), "upstream gone".to_owned()));
        assert_eq!(Track::parse("[ahead 2, behind 5]"), Track { ahead: 2, behind: 5, gone: false });
        assert_eq!(Track::parse("[behind 1000]"), Track { ahead: 0, behind: 1000, gone: false });
        assert_eq!(Track::parse("[gone]"), Track { ahead: 0, behind: 0, gone: true });
        assert_eq!(Track::parse(""), Track::default(), "no upstream");
        let (local, _, _) = parse_refs("refs/heads/x\x1fa\x1f \x1forigin/x\x1f[ahead 1]\nrefs/heads/y\x1fa\x1f \x1f\x1f\n");
        assert_eq!(local[0].upstream.as_deref(), Some("origin/x"));
        assert_eq!(local[0].track.ahead, 1);
        assert_eq!(local[1].upstream, None);
    }

    #[test]
    fn ages_are_compact_then_a_date() {
        let now = 1_800_000_000;
        let shown = |ago: i64| age_lane(now, now - ago).0;
        assert_eq!(shown(0), "now");
        assert_eq!(shown(59), "now");
        assert_eq!(shown(60), "1m");
        assert_eq!(shown(999), "16m");
        assert_eq!(shown(1000), "16m");
        assert_eq!(shown(3 * 3_600), "3h");
        assert_eq!(shown(2 * 86_400), "2d");
        assert_eq!(shown(21 * 86_400), "3w");
        assert_eq!(shown(40 * 86_400), date(now - 40 * 86_400));
        assert_eq!(age_lane(now, now - 3 * 3_600).1, "3 hours ago");
        assert_eq!(age_lane(now, now - 60).1, "1 minute ago");
        assert_eq!(age_lane(now, now + 5).0, "now", "a clock behind: now");
        assert_eq!(age_words(now, now - 30 * 3_600), "yesterday");
        assert_eq!(age_words(now, now - 3 * 86_400), "3 days ago");
        assert_eq!(age_words(now, now - 8 * 86_400), date(now - 8 * 86_400));
        assert_eq!(date(0), "1970-01-01");
    }

    #[test]
    fn stash_labels_lose_gits_prefix() {
        let s = |m: &str| Stash { name: "stash@{0}".into(), id: "a".into(), time: 0, message: m.into(), base: String::new() };
        assert_eq!(s("On main: try the cache").label(), "try the cache");
        assert_eq!(s("On main: try the cache").branch().as_deref(), Some("main"));
        assert_eq!(s("WIP on feature/x: 1a2b3c4 Fix it").label(), "Fix it");
        assert_eq!(s("WIP on feature/x: 1a2b3c4 Fix it").branch().as_deref(), Some("feature/x"));
        assert_eq!(s("githago discard: a.txt").label(), "githago discard: a.txt");
        assert_eq!(s("githago discard: a.txt").branch(), None);
        let list = parse_stashes("stash@{0}\x1fabc\x1f17\x1fbase1 idx2 untracked3\x1fOn main: a: b\n");
        assert_eq!((list[0].id.as_str(), list[0].time, list[0].message.as_str()), ("abc", 17, "On main: a: b"));
        assert_eq!(list[0].base, "base1", "the index and untracked parents are not read");
    }

    #[test]
    fn stashes_are_woven_in_as_rows_off_their_base() {
        let commit = |id: &str, time: i64, parents: &[&str]| Commit {
            id: id.into(),
            time,
            parents: parents.iter().map(|p| (*p).to_owned()).collect(),
            ..Commit::default()
        };
        let stash = |n: usize, id: &str, base: &str, time: i64| Stash {
            name: format!("stash@{{{n}}}"),
            id: id.into(),
            time,
            message: "On main: try it".into(),
            base: base.into(),
        };
        let commits = [commit("c", 30, &["b"]), commit("b", 20, &["a"]), commit("a", 10, &[])];
        assert_eq!(weave_stashes(&commits, &[], false), None);
        let woven = weave_stashes(&commits, &[stash(0, "s0", "b", 25), stash(1, "s1", "b", 24)], false).unwrap();
        let ids: Vec<_> = woven.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["c", "s0", "s1", "b", "a"], "by time, stash@{{0}} first, above the base");
        assert_eq!(woven[1].parents, ["b"]);
        assert_eq!(woven[1].summary, "try it");
        assert_eq!(woven[1].decorations(&[]).first().map(|d| (d.kind, d.name.as_str())), Some((RefKind::Stash, "stash@{0}")));
        // The base on a page not loaded: by time at once, its mark alone
        // (no lane held for a base that may never come); older than every
        // loaded row, no row yet.
        let woven = weave_stashes(&commits, &[stash(0, "s0", "zz", 25)], true).unwrap();
        assert_eq!(woven[1].id, "s0");
        assert!(woven[1].parents.is_empty());
        assert_eq!(weave_stashes(&commits, &[stash(0, "s0", "zz", 5)], true), None);
        // Unreachable base, nothing to follow: by time, with no parent.
        let woven = weave_stashes(&commits, &[stash(0, "s0", "zz", 25)], false).unwrap();
        assert_eq!(woven[1].id, "s0");
        assert!(woven[1].parents.is_empty());
    }

    #[test]
    fn a_stash_connects_to_a_listed_base_however_far_and_stands_alone_without_one() {
        // 600 commits, newest first; the stash is newer than all of them.
        let n = 600;
        let commits: Vec<Commit> = (0..n)
            .map(|i| Commit { id: format!("c{i}"), time: 1000 - i as i64, parents: vec![format!("c{}", i + 1)], ..Commit::default() })
            .collect();
        let stash =
            |base: &str| Stash { name: "stash@{0}".into(), id: "s".into(), time: 2000, message: "On main: x".into(), base: base.into() };
        // The last loaded commit, hundreds of rows below the stash: joined.
        let woven = weave_stashes(&commits, &[stash(&format!("c{}", n - 1))], true).unwrap();
        assert_eq!(woven[0].parents, [format!("c{}", n - 1)]);
        // The first: joined. A base not among the rows: alone, so no lane
        // is held down to the bottom edge for it.
        let woven = weave_stashes(&commits, &[stash("c0")], true).unwrap();
        assert_eq!(woven[0].parents, ["c0"]);
        let woven = weave_stashes(&commits, &[stash("not-loaded")], true).unwrap();
        assert!(woven[0].parents.is_empty());
        let rows = crate::graph::layout_kinds(woven.iter().map(|c| (c.id.as_str(), c.parents.as_slice(), c.stash.is_some())), None);
        assert!(rows.iter().all(|r| r.bottom & !1 == 0 && r.top & !1 == 0), "no second lane open anywhere: the graph does not widen");
    }

    #[test]
    fn a_stash_in_a_real_repository_has_its_base_and_no_internal_rows() {
        let dir = scratch("stash-woven");
        std::fs::write(dir.join("a.txt"), "mine\n").unwrap();
        std::fs::write(dir.join("new.txt"), "new\n").unwrap();
        stash_push(&dir, "try it").unwrap();
        let snap = Snapshot::load(&dir).unwrap();
        let head = snap.commits[0].id.clone();
        assert_eq!(snap.stashes[0].base, head);
        let woven = weave_stashes(&snap.commits, &snap.stashes, snap.more).unwrap();
        let rows: Vec<_> = woven.iter().filter(|c| c.stash.is_some()).collect();
        assert_eq!(rows.len(), 1, "the index and untracked commits are not rows");
        assert_eq!(woven.len(), snap.commits.len() + 1);
        assert_eq!(rows[0].parents, [head]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn wip(name: &str, head: &str, changed: usize) -> WorktreeWip {
        WorktreeWip { path: format!("/w/{name}"), name: name.into(), branch: None, head: head.into(), changed }
    }

    #[test]
    fn worktree_rows_sit_above_their_head_below_its_stashes_in_name_order() {
        let c = |id: &str, stash: bool| Commit {
            id: id.into(),
            stash: stash.then(|| Stash {
                name: "stash@{0}".into(),
                id: id.into(),
                time: 0,
                message: "On main: x".into(),
                base: "b".into(),
            }),
            ..Commit::default()
        };
        let listed = vec![c("c", false), c("s0", true), c("b", false), c("a", false)];
        let woven = weave_worktrees(listed.clone(), &[wip("Zed", "b", 1), wip("alpha", "b", 2), wip("gone", "nowhere", 3)]);
        let ids: Vec<_> = woven.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["c", "s0", "worktree:/w/alpha", "worktree:/w/Zed", "b", "a"]);
        assert_eq!(woven[2].parents, ["b"]);
        assert_eq!(woven[2].decorations(&[]).first().map(|d| (d.kind, d.name.as_str())), Some((RefKind::Worktree, "alpha")));
        assert_eq!(weave_worktrees(listed.clone(), &[]), listed);
    }

    #[test]
    fn worktree_blocks_parse_head_bare_and_prunable() {
        let out = "worktree /r\nHEAD aaa\nbranch refs/heads/main\n\nworktree /r/bare\nbare\n\nworktree /r/old\nHEAD bbb\ndetached\nprunable gitdir file points to non-existent location\n";
        let w = parse_worktrees(out);
        assert_eq!(w.len(), 3);
        assert_eq!((w[0].head.as_deref(), w[0].branch.as_deref(), w[0].bare, w[0].prunable), (Some("aaa"), Some("main"), false, false));
        assert!(w[1].bare && w[1].head.is_none());
        assert!(w[2].prunable && w[2].branch.is_none());
    }

    #[test]
    fn only_other_worktrees_with_changes_get_a_row() {
        let dir = scratch("wt-wip");
        let other = std::env::temp_dir().join(format!("githago-wt-wip-other-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&other);
        git(&dir, &["worktree", "add", "--quiet", "-b", "side", other.to_str().unwrap()]).unwrap();
        std::fs::write(dir.join("mine.txt"), "x\n").unwrap();
        let snap = Snapshot::load(&dir).unwrap();
        let candidates = worktree_candidates(&snap.worktrees, &snap.root);
        assert_eq!(candidates.len(), 1, "the current worktree is left out");
        assert!(read_worktree_wips(&candidates, &[]).is_empty(), "a clean worktree has no row");
        std::fs::write(other.join("a.txt"), "changed\n").unwrap();
        std::fs::write(other.join("new.txt"), "new\n").unwrap();
        let wips = read_worktree_wips(&candidates, &[]);
        assert_eq!(wips.len(), 1);
        assert_eq!((wips[0].changed, wips[0].branch.as_deref()), (2, Some("side")));
        assert_eq!(wips[0].head, snap.commits[0].id);
        // From the other worktree, the main one is a candidate like any.
        let from_other = Snapshot::load(&other).unwrap();
        assert_eq!(worktree_candidates(&from_other.worktrees, &from_other.root).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn a_clean_worktree_read_once_gets_the_plain_limit() {
        let five = WORKTREE_STATUS_LIMIT;
        assert_eq!(status_limit(five, false), five * 4, "never read to the end: 20 s");
        assert_eq!(status_limit(five, true), five, "read before: 5 s");
        let dir = scratch("wt-read-once");
        let other = std::env::temp_dir().join(format!("githago-wt-read-once-other-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&other);
        git(&dir, &["worktree", "add", "--quiet", "-b", "side", other.to_str().unwrap()]).unwrap();
        let snap = Snapshot::load(&dir).unwrap();
        let candidates = worktree_candidates(&snap.worktrees, &snap.root);
        let path = candidates[0].path.clone();
        // A clean worktree is not in `previous`, but the pass reports it read.
        let first = read_worktree_wips_timed(&candidates, &[], &[]);
        assert!(first.wips.is_empty() && !first.timed_out);
        assert_eq!(first.read, std::slice::from_ref(&path));
        // A pass that is given no time reads nothing to the end: a path that
        // timed out is not read, one read before stays so.
        let none = std::time::Duration::ZERO;
        let hung = read_worktree_wips_with(&candidates, &[], &[], none);
        assert_eq!(hung.timed_out, hung.read.is_empty());
        let kept = read_worktree_wips_with(&candidates, &[], &first.read, none);
        assert_eq!(kept.read, std::slice::from_ref(&path));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("githago-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for args in [&["init", "--quiet", "-b", "main"][..], &["config", "user.name", "Test"], &["config", "user.email", "t@example.com"]] {
            git(&dir, args).unwrap();
        }
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        git(&dir, &["add", "."]).unwrap();
        git(&dir, &["commit", "--quiet", "-m", "First"]).unwrap();
        dir
    }

    #[test]
    fn a_files_text_is_read_in_one_process_with_a_missing_path_told_apart() {
        let dir = scratch("file-text");
        std::fs::write(dir.join("bin.dat"), b"a\0b\xff\n").unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/f.txt"), "one\ntwo\n").unwrap();
        git(&dir, &["add", "."]).unwrap();
        git(&dir, &["commit", "--quiet", "-m", "Second"]).unwrap();
        assert_eq!(FileText::read(&dir, Some("HEAD"), "sub/f.txt"), Ok(FileText::Text("one\ntwo\n".into())));
        assert_eq!(FileText::read(&dir, Some("HEAD"), "bin.dat"), Ok(FileText::Binary));
        assert_eq!(FileText::read(&dir, Some("HEAD"), "nope.txt"), Ok(FileText::Missing));
        assert_eq!(FileText::read(&dir, Some("HEAD~1"), "sub/f.txt"), Ok(FileText::Missing));
        assert_eq!(FileText::read(&dir, Some("HEAD"), "sub"), Ok(FileText::Missing), "a directory is no file");
        assert_eq!(FileText::read(&dir, None, "a.txt"), Ok(FileText::Text("a\n".into())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stashes_go_by_their_commit() {
        let dir = scratch("stash-ops");
        std::fs::write(dir.join("a.txt"), "mine\n").unwrap();
        std::fs::write(dir.join("new.txt"), "new\n").unwrap();
        stash_push(&dir, "try the cache").unwrap();
        assert_eq!(git(&dir, &["status", "--porcelain"]).unwrap(), "", "clean, new files too");
        let first = Snapshot::load(&dir).unwrap().stashes[0].clone();
        assert_eq!(first.label(), "try the cache");
        let mut files: Vec<String> = stash_files(&dir, &first.id).unwrap().into_iter().map(|f| f.path).collect();
        files.sort();
        assert_eq!(files, ["a.txt", "new.txt"]);
        assert!(DiffSource::Stash { id: first.id.clone(), path: Some("new.txt".into()) }.load(&dir).unwrap().contains("+new"));
        // Another stash on top: the first is stash@{1} now, still found.
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        stash_push(&dir, "").unwrap();
        assert_eq!(stash_ref(&dir, &first.id).unwrap(), "stash@{1}");
        StashOp::Apply.run(&dir, &first.id, "try the cache").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "mine\n");
        git(&dir, &["checkout", "--quiet", "--", "a.txt"]).unwrap();
        git(&dir, &["clean", "--quiet", "--force"]).unwrap();
        StashOp::Drop.run(&dir, &first.id, "try the cache").unwrap();
        assert_eq!(StashOp::Pop.run(&dir, &first.id, "try the cache"), Err(STASH_GONE.to_owned()));
        assert_eq!(Snapshot::load(&dir).unwrap().stashes.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pop_that_conflicts_keeps_the_stash() {
        let dir = scratch("stash-conflict");
        std::fs::write(dir.join("a.txt"), "stashed\n").unwrap();
        stash_push(&dir, "mine").unwrap();
        let id = Snapshot::load(&dir).unwrap().stashes[0].id.clone();
        std::fs::write(dir.join("a.txt"), "committed\n").unwrap();
        git(&dir, &["commit", "--quiet", "-am", "Other"]).unwrap();
        assert_eq!(StashOp::Pop.run(&dir, &id, "mine"), Ok(true), "stopped on conflicts: the banner says so");
        let snapshot = Snapshot::load(&dir).unwrap();
        assert_eq!(snapshot.stashes.len(), 1, "git keeps it");
        assert!(snapshot.unstaged.iter().any(|f| f.path == "a.txt" && f.change == Change::Conflicted));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `scratch` with a bare remote `origin` it has pushed `main` to.
    fn with_origin(name: &str) -> (PathBuf, PathBuf) {
        let dir = scratch(name);
        let bare = dir.with_file_name(format!("{}-origin.git", dir.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(&bare);
        git(&dir, &["init", "--quiet", "--bare", "-b", "main", &bare.to_string_lossy()]).unwrap();
        git(&dir, &["remote", "add", "origin", &bare.to_string_lossy()]).unwrap();
        git(&dir, &["push", "--quiet", "origin", "main"]).unwrap();
        (dir, bare)
    }

    #[test]
    fn a_tags_facts_peel_an_annotated_tag_and_leave_a_lightweight_one_plain() {
        let dir = scratch("tag-facts");
        git(&dir, &["tag", "light"]).unwrap();
        git(&dir, &["tag", "-a", "-m", "Release 1.2.0\n\nWith a body.", "v1.2.0"]).unwrap();
        let head = git(&dir, &["rev-parse", "HEAD"]).unwrap().trim().to_owned();
        let light = tag_facts(&dir, "light", None).unwrap();
        assert_eq!((light.annotated, light.commit.as_deref(), light.object.as_str()), (false, Some(head.as_str()), head.as_str()));
        assert!(light.subject.is_empty() && light.message.is_empty(), "a lightweight tag has no message of its own");
        assert_eq!(light.summary, "First");
        let tag = tag_facts(&dir, "v1.2.0", None).unwrap();
        assert!(tag.annotated);
        assert_ne!(tag.object, head, "the tag object, not the commit");
        assert_eq!(tag.commit.as_deref(), Some(head.as_str()));
        assert_eq!(tag.subject, "Release 1.2.0");
        assert_eq!(tag.message, "Release 1.2.0\n\nWith a body.");
        assert!(tag_facts(&dir, "nope", None).is_err());
        // A tag's name that is only the start of another's is not it.
        git(&dir, &["tag", "v1.2.0.1"]).unwrap();
        assert_eq!(tag_facts(&dir, "v1.2.0", None).unwrap().object, tag.object);
        // The sidebar's target is the commit, also for the annotated tag.
        let refs = Snapshot::load(&dir).unwrap().tags;
        assert!(refs.iter().all(|r| r.target == head), "{refs:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tag_deletes_only_where_it_was_read_and_restores_to_the_same_object() {
        let dir = scratch("tag-delete");
        git(&dir, &["tag", "-a", "-m", "Release", "v1"]).unwrap();
        let object = tag_facts(&dir, "v1", None).unwrap().object;
        // Moved since the menu opened: refused, nothing deleted.
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Second"]).unwrap();
        git(&dir, &["tag", "-f", "v1"]).unwrap();
        let err = TagOp::Delete { name: "v1".into(), oid: object.clone() }.run(&dir).unwrap_err();
        assert!(err.starts_with("v1 moved since the menu opened. Nothing was deleted."), "{err}");
        assert!(git(&dir, &["rev-parse", "--verify", "--quiet", "refs/tags/v1"]).is_ok());
        // Back as it was read: deleted.
        git(&dir, &["tag", "-d", "v1"]).unwrap();
        TagOp::Restore { name: "v1".into(), oid: object.clone() }.run(&dir).unwrap();
        assert_eq!(tag_facts(&dir, "v1", None).unwrap().message, "Release", "the annotated tag's message came back");
        TagOp::Delete { name: "v1".into(), oid: object.clone() }.run(&dir).unwrap();
        assert!(git(&dir, &["rev-parse", "--verify", "--quiet", "refs/tags/v1"]).is_err());
        let gone = TagOp::Delete { name: "v1".into(), oid: object.clone() }.run(&dir).unwrap_err();
        assert!(gone.starts_with("v1 is already gone."), "{gone}");
        // Restore: the same object id, and the annotated tag's message.
        TagOp::Restore { name: "v1".into(), oid: object.clone() }.run(&dir).unwrap();
        assert_eq!(tag_facts(&dir, "v1", None).unwrap().object, object);
        // A tag of the name again: refused. An object that is gone: refused.
        assert_eq!(TagOp::Restore { name: "v1".into(), oid: object }.run(&dir), Err("v1 exists again; nothing was restored.".to_owned()));
        let missing = TagOp::Restore { name: "v2".into(), oid: "1".repeat(40) }.run(&dir).unwrap_err();
        assert!(missing.starts_with("git has cleaned up v2's object"), "{missing}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tag_is_pushed_and_deleted_on_a_remote() {
        let (dir, bare) = with_origin("tag-remote");
        git(&dir, &["tag", "-a", "-m", "Release", "v1"]).unwrap();
        let object = tag_facts(&dir, "v1", None).unwrap().object;
        assert_eq!(tag_facts(&dir, "v1", None).unwrap().remotes, ["origin"]);
        assert!(remote_tags(&dir, "origin").unwrap().is_empty());
        TagOp::Push { remote: "origin".into(), name: "v1".into() }.run(&dir).unwrap();
        assert_eq!(remote_tags(&dir, "origin").unwrap().get("v1"), Some(&object), "the tag object, as the local ref holds it");
        // Another v1 here: the remote refuses to replace its own.
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Second"]).unwrap();
        git(&dir, &["tag", "-f", "-a", "-m", "Other", "v1"]).unwrap();
        let err = TagOp::Push { remote: "origin".into(), name: "v1".into() }.run(&dir).unwrap_err();
        assert!(err.starts_with("origin already has a different v1. Nothing was pushed."), "{err}");
        assert_eq!(remote_tags(&dir, "origin").unwrap().get("v1"), Some(&object));
        // Another v1 there than the one deleted: the lease refuses, it stays.
        let other = remote_tags(&dir, "origin").unwrap().get("v1").cloned().unwrap();
        let mine = "1".repeat(40);
        let err = TagOp::DeleteRemote { remote: "origin".into(), name: "v1".into(), oid: mine }.run(&dir).unwrap_err();
        assert!(err.starts_with("origin has a different v1 than the one deleted here. Nothing was deleted there."), "{err}");
        assert_eq!(remote_tags(&dir, "origin").unwrap().get("v1"), Some(&other));
        // Deleted there, while it holds what was read.
        let op = TagOp::DeleteRemote { remote: "origin".into(), name: "v1".into(), oid: other };
        op.run(&dir).unwrap();
        assert!(remote_tags(&dir, "origin").unwrap().is_empty());
        op.run(&dir).expect("gone there: nothing to delete, done");
        // A remote that refuses: the sentence names the remote.
        let err = TagOp::DeleteRemote { remote: "nowhere".into(), name: "v1".into(), oid: object }.run(&dir).unwrap_err();
        assert!(err.starts_with("Couldn't delete v1 on nowhere."), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn the_push_remote_comes_first() {
        let (dir, bare) = with_origin("tag-push-remote");
        git(&dir, &["remote", "add", "aaa", &bare.to_string_lossy()]).unwrap();
        git(&dir, &["tag", "v1"]).unwrap();
        assert_eq!(tag_facts(&dir, "v1", None).unwrap().remotes, ["origin", "aaa"], "origin, not alphabetical, without an upstream");
        git(&dir, &["config", "branch.main.remote", "aaa"]).unwrap();
        assert_eq!(tag_facts(&dir, "v1", Some("main")).unwrap().remotes, ["aaa", "origin"], "HEAD's remote first");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn branches_rename_delete_and_track() {
        let dir = scratch("branch-ops");
        BranchOp::Create { name: "feature/x".into(), from: "main".into(), switch: false }.run(&dir).unwrap();
        BranchOp::SetUpstream { name: "feature/x".into(), upstream: "main".into() }.run(&dir).unwrap();
        BranchOp::Rename { from: "feature/x".into(), to: "feature/y".into() }.run(&dir).unwrap();
        assert_eq!(git(&dir, &["rev-parse", "--abbrev-ref", "feature/y@{u}"]).unwrap().trim(), "main", "the upstream stays");
        assert!(BranchOp::Rename { from: "feature/y".into(), to: "-d".into() }.run(&dir).is_err());
        // Two commits on feature/y, three on main: ↑2 ↓3.
        git(&dir, &["switch", "--quiet", "feature/y"]).unwrap();
        for n in 0..2 {
            git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("y{n}")]).unwrap();
        }
        git(&dir, &["switch", "--quiet", "main"]).unwrap();
        for n in 0..3 {
            git(&dir, &["commit", "--quiet", "--allow-empty", "-m", &format!("m{n}")]).unwrap();
        }
        let y = Snapshot::load(&dir).unwrap().local.into_iter().find(|r| r.name == "feature/y").unwrap();
        assert_eq!(y.track, Track { ahead: 2, behind: 3, gone: false });
        assert_eq!(unmerged(&dir, "feature/y", y.upstream.as_deref()).unwrap(), 2);
        assert!(
            BranchOp::Delete { name: "feature/y".into(), force: false, expect: None }
                .run(&dir)
                .unwrap_err()
                .starts_with("Couldn't delete feature/y.")
        );
        BranchOp::UnsetUpstream { name: "feature/y".into() }.run(&dir).unwrap();
        assert!(git(&dir, &["rev-parse", "--abbrev-ref", "feature/y@{u}"]).is_err());
        BranchOp::Delete { name: "feature/y".into(), force: true, expect: None }.run(&dir).unwrap();
        // A merged branch: nothing only it has.
        BranchOp::Create { name: "merged".into(), from: "main".into(), switch: false }.run(&dir).unwrap();
        assert_eq!(unmerged(&dir, "merged", None).unwrap(), 0);
        BranchOp::Delete { name: "merged".into(), force: false, expect: None }.run(&dir).unwrap();
        BranchOp::Create { name: "next".into(), from: "HEAD".into(), switch: true }.run(&dir).unwrap();
        assert_eq!(Snapshot::load(&dir).unwrap().head.as_deref(), Some("next"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_branch_merged_into_head_but_not_pushed_is_safe_to_delete() {
        let dir = scratch("merged-unpushed");
        git(&dir, &["remote", "add", "origin", "https://example.invalid/r.git"]).unwrap();
        git(&dir, &["switch", "--quiet", "-c", "feature"]).unwrap();
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Pushed"]).unwrap();
        git(&dir, &["update-ref", "refs/remotes/origin/feature", "HEAD"]).unwrap();
        git(&dir, &["branch", "--set-upstream-to=origin/feature"]).unwrap();
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Not pushed"]).unwrap();
        git(&dir, &["switch", "--quiet", "main"]).unwrap();
        git(&dir, &["merge", "--quiet", "--ff-only", "feature"]).unwrap();
        let m = merged(&dir, "feature", Some("origin/feature")).unwrap();
        assert_eq!(m, Merged { count: 0, on_head: true, on_upstream: false }, "on main, not on its upstream");
        assert!(BranchOp::Delete { name: "feature".into(), force: false, expect: None }.run(&dir).is_err(), "-d checks only the upstream");
        BranchOp::Delete { name: "feature".into(), force: true, expect: None }.run(&dir).unwrap();
        // One on its upstream only.
        git(&dir, &["branch", "pushed", "origin/feature"]).unwrap();
        git(&dir, &["reset", "--quiet", "--hard", "HEAD~2"]).unwrap();
        git(&dir, &["branch", "--set-upstream-to=origin/feature", "pushed"]).unwrap();
        let m = merged(&dir, "pushed", Some("origin/feature")).unwrap();
        assert_eq!(m, Merged { count: 0, on_head: false, on_upstream: true });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_load_never_writes_the_index_and_the_watcher_repairs_it() {
        let dir = scratch("stale-index");
        // Touched, its content the same: the index's stat data is stale.
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
        std::fs::File::options().write(true).open(dir.join("a.txt")).unwrap().set_modified(past).unwrap();
        let stale = || git(&dir, &["diff-files", "--name-only"]).unwrap();
        assert_eq!(stale().trim(), "a.txt", "git's reads leave it stale");
        let index = dir.join(".git/index");
        let written = || std::fs::metadata(&index).unwrap().modified().unwrap();
        let before = written();
        let (snapshot, signed) = Snapshot::load_signed(&dir, HISTORY_PAGE);
        let s = snapshot.unwrap();
        assert!(s.unstaged.is_empty(), "the same content is no change");
        assert_eq!(written(), before, "a load takes no index.lock and writes nothing (specs/IndexLock.tla)");
        assert_eq!(stale().trim(), "a.txt");
        assert_eq!(signed, signature(&s.git_dir, &s.common_dir));
        assert!(signed.is_some());
        // The watcher's repair: only when stat data alone is stale.
        assert!(stale_index(&dir, &s.unstaged).unwrap());
        // Not beside one of githago's own operations, nor another git.
        std::thread::scope(|t| {
            index_writer(&dir, || {
                t.spawn(|| assert!(!repair_index(&dir, &s.git_dir), "an operation holds the index")).join().unwrap();
            });
        });
        std::fs::write(s.git_dir.join("index.lock"), "").unwrap();
        assert!(!repair_index(&dir, &s.git_dir), "another git holds the lock");
        std::fs::remove_file(s.git_dir.join("index.lock")).unwrap();
        assert!(repair_index(&dir, &s.git_dir));
        assert_eq!(stale(), "", "repaired");
        assert_ne!(signature(&s.git_dir, &s.common_dir), signed, "the repair is a change the next load re-baselines");
        assert!(!stale_index(&dir, &s.unstaged).unwrap());
        // A file changed by content is no stale entry.
        std::fs::write(dir.join("a.txt"), "changed\n").unwrap();
        let s = Snapshot::load(&dir).unwrap();
        assert!(!stale_index(&dir, &s.unstaged).unwrap());
        // Outside a repository: the error, and no signature.
        let outside = std::env::temp_dir().join(format!("githago-no-repo-{}", std::process::id()));
        std::fs::create_dir_all(&outside).unwrap();
        let (err, none) = Snapshot::load_signed(&outside, 1);
        assert!(err.is_err() && none.is_none());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn saving_a_modified_file_again_moves_its_files_signature() {
        let dir = scratch("files-signature");
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
        let write = |text: &str| {
            std::fs::write(dir.join("a.txt"), text).unwrap();
            std::fs::File::options().write(true).open(dir.join("a.txt")).unwrap().set_modified(past).unwrap();
        };
        write("one\n");
        let s = Snapshot::load(&dir).unwrap();
        assert!(s.files.is_some());
        assert_eq!(files_signature(&dir, &s.unstaged, None), s.files, "nothing written since");
        write("one and more\n");
        let (_, unstaged) = status(&dir).unwrap();
        assert_eq!(unstaged, s.unstaged, "the status is the same");
        assert_ne!(files_signature(&dir, &s.unstaged, None), s.files, "the stat data moved");
        // Written while the status was read: not taken as seen.
        std::fs::write(dir.join("a.txt"), "now\n").unwrap();
        let since = std::time::SystemTime::now() - std::time::Duration::from_secs(1);
        assert_eq!(files_signature(&dir, &s.unstaged, Some(since)), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_confirmed_delete_is_refused_when_the_count_moved() {
        let dir = scratch("confirmed-delete");
        git(&dir, &["branch", "side"]).unwrap();
        let (m, tips) = merged_at(&dir, "side", None).unwrap();
        assert_eq!(m.count, 0);
        let confirmed = Confirmed { count: 0, tips };
        // While the alert is open, a commit lands on the branch.
        git(&dir, &["switch", "--quiet", "side"]).unwrap();
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Only here"]).unwrap();
        git(&dir, &["switch", "--quiet", "main"]).unwrap();
        let op = BranchOp::Delete { name: "side".into(), force: false, expect: Some(confirmed) };
        assert_eq!(op.run(&dir).unwrap_err(), "side changed since you confirmed; try again.");
        assert!(git(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/side"]).is_ok(), "kept");
        // Counted again: 1, named, deleted with force.
        let (m, tips) = merged_at(&dir, "side", None).unwrap();
        assert_eq!(m.count, 1);
        let unforced = BranchOp::Delete { name: "side".into(), force: false, expect: Some(Confirmed { count: 1, tips: tips.clone() }) };
        assert!(unforced.run(&dir).is_err(), "a count above 0 needs force");
        // HEAD moving changes the count too: refused.
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Main moves"]).unwrap();
        let moved = BranchOp::Delete { name: "side".into(), force: true, expect: Some(Confirmed { count: 1, tips }) };
        assert!(moved.run(&dir).is_err());
        let (_, tips) = merged_at(&dir, "side", None).unwrap();
        git(&dir, &["branch", "--set-upstream-to=main", "side"]).unwrap();
        BranchOp::Delete { name: "side".into(), force: true, expect: Some(Confirmed { count: 1, tips }) }.run(&dir).unwrap();
        assert!(git(&dir, &["rev-parse", "--verify", "--quiet", "refs/heads/side"]).is_err(), "gone");
        assert!(git(&dir, &["config", "--get", "branch.side.merge"]).is_err(), "its config section too");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_signature_moves_with_refs_not_with_reads() {
        let dir = scratch("signature");
        let (s, signed) = Snapshot::load_signed(&dir, HISTORY_PAGE);
        let s = s.unwrap();
        // A load writes nothing: the signature it returns is the disk's.
        assert_eq!(signature(&s.git_dir, &s.common_dir), signed);
        let (_, again) = Snapshot::load_signed(&dir, HISTORY_PAGE);
        let before = signature(&s.git_dir, &s.common_dir).unwrap();
        assert_eq!(again, Some(before));
        // githago's other reads write nothing the watcher looks at.
        let _ = DiffSource::Unstaged("a.txt".into()).load(&dir).unwrap();
        let _ = status(&dir).unwrap();
        assert_eq!(signature(&s.git_dir, &s.common_dir), Some(before));
        git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "Second"]).unwrap();
        let after = signature(&s.git_dir, &s.common_dir).unwrap();
        assert_ne!(after, before, "a commit moves a ref");
        std::fs::write(s.git_dir.join("index.lock"), "").unwrap();
        assert_eq!(signature(&s.git_dir, &s.common_dir), None, "another git is writing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
