//! What is in progress in a repository (a merge, a rebase, a cherry-pick,
//! a revert, `git am`) and what ends it (Continue, Skip, Abort); merging a
//! branch; taking a side of a conflict; force push with lease; remotes;
//! opening a file in an editor (docs/design/everyday-git-2.md, A8, A11,
//! A14). Plain Rust with no nsh in it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::git::{Commit, DiffSource, Ref, git, git_c, git_env};
use crate::hunks::{self, Apply, Pick, Take};

/// What kind of operation is under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    /// `git am` (started outside githago).
    Am,
    /// githago's own stash Pop or Apply stopped on conflicts (no marker
    /// file: the store keeps it).
    Stash,
    /// Files in conflict with no operation (a stash applied in a terminal).
    Conflicts,
}

/// An operation in progress, as its marker files say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub kind: Kind,
    /// The branch it changes (`main`), or a short id when detached.
    pub head: String,
    /// What it brings in: the branch merged, what a rebase goes onto, the
    /// commit picked or reverted (`1a2b3c4 “Fix the cache”`), the stash.
    pub other: String,
    /// The commit a rebase, cherry-pick or revert stopped at (short id),
    /// for Skip's words.
    pub stopped_at: Option<String>,
    /// Step `n` of `m` (a rebase's commit, `am`'s patch).
    pub step: Option<(usize, usize)>,
    /// More commits follow (a cherry-pick or revert of several).
    pub sequence: bool,
    /// A stash Apply or Pop: the index was clean before it, so Abort
    /// (`git reset --merge`) is safe.
    pub abortable: bool,
    /// Where the branch was before (a rebase's `orig-head`), for Undo.
    pub orig_head: Option<String>,
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

fn short(id: &str) -> &str {
    &id[..id.len().min(7)]
}

/// Whether a merge, rebase, cherry-pick, revert or `am` is under way in
/// the repository whose git directory is `git_dir`: file checks only.
pub fn in_progress_at(git_dir: &Path) -> bool {
    ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"].iter().any(|m| git_dir.join(m).exists())
}

/// [`in_progress_at`] of the work tree at `root`.
pub fn in_progress(root: &Path) -> bool {
    git_dir(root).is_some_and(|d| in_progress_at(&d))
}

/// The git directory of the work tree at `root`.
pub fn git_dir(root: &Path) -> Option<PathBuf> {
    let out = git(root, &["rev-parse", "--path-format=absolute", "--git-dir"]).ok()?;
    Some(PathBuf::from(out.trim()))
}

impl Operation {
    /// What is in progress in the repository at `root` (git directory
    /// `git_dir`), HEAD's branch being `head`. File checks first: when no
    /// marker file is there, nothing else is read (no git process). The
    /// names in the banner come from what the load already has: a
    /// rebase's onto from the refs (`local`, then `remote`), a detached
    /// HEAD's id from `git_dir/HEAD`, a picked commit's subject from
    /// `commits`, else from a cache by id, so a refresh in the same step
    /// starts no git process (one `git log` the first time a commit beyond
    /// the loaded history is seen).
    pub fn read(root: &Path, git_dir: &Path, head: Option<&str>, local: &[Ref], remote: &[Ref], commits: &[Commit]) -> Option<Self> {
        let at = |name: &str| git_dir.join(name);
        let head_or = || head.map_or_else(|| short_head(git_dir), str::to_owned);
        let blank = |kind: Kind, head: String| Self {
            kind,
            head,
            other: String::new(),
            stopped_at: None,
            step: None,
            sequence: false,
            abortable: true,
            orig_head: None,
        };
        let number = |p: PathBuf| read(&p).and_then(|s| s.parse::<usize>().ok());
        if at("rebase-merge").is_dir() || at("rebase-apply").is_dir() {
            let merge = at("rebase-merge").is_dir();
            let dir = if merge { at("rebase-merge") } else { at("rebase-apply") };
            let am = !merge && dir.join("applying").exists();
            // HEAD is detached in a rebase: `head-name` says which branch.
            let branch = read(&dir.join("head-name")).map(|name| name.strip_prefix("refs/heads/").unwrap_or(&name).to_owned());
            let mut op = blank(if am { Kind::Am } else { Kind::Rebase }, branch.unwrap_or_else(head_or));
            if let Some(onto) = read(&dir.join("onto")) {
                op.other = name_of(&onto, local, remote);
            }
            op.orig_head = read(&dir.join("orig-head"));
            op.step = if merge {
                number(dir.join("msgnum")).zip(number(dir.join("end")))
            } else {
                number(dir.join("next")).zip(number(dir.join("last")))
            };
            op.stopped_at = read(&dir.join("stopped-sha")).map(|s| short(&s).to_owned());
            return Some(op);
        }
        if let Some(id) = read(&at("MERGE_HEAD")) {
            let mut op = blank(Kind::Merge, head_or());
            let msg = read(&at("MERGE_MSG")).unwrap_or_default();
            let first = msg.lines().next().unwrap_or_default();
            op.other = first.split('\'').nth(1).map_or_else(|| short(id.lines().next().unwrap_or_default()).to_owned(), str::to_owned);
            return Some(op);
        }
        for (marker, kind) in [("CHERRY_PICK_HEAD", Kind::CherryPick), ("REVERT_HEAD", Kind::Revert)] {
            if let Some(id) = read(&at(marker)) {
                let mut op = blank(kind, head_or());
                let subject = subject_of(root, &id, commits);
                op.other = format!("{} “{subject}”", short(&id));
                op.stopped_at = Some(short(&id).to_owned());
                op.sequence = read(&at("sequencer/todo"))
                    .is_some_and(|todo| todo.lines().any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')));
                return Some(op);
            }
        }
        None
    }

    /// An operation of githago's own stash Apply or Pop (`label`) that
    /// stopped; `abortable` when the index was clean before it.
    pub fn stash(head: Option<&str>, label: &str, abortable: bool) -> Self {
        Self {
            kind: Kind::Stash,
            head: head.unwrap_or("HEAD").to_owned(),
            other: label.to_owned(),
            stopped_at: None,
            step: None,
            sequence: false,
            abortable,
            orig_head: None,
        }
    }

    /// Conflicted files with no operation.
    pub fn conflicts(head: Option<&str>) -> Self {
        Self { kind: Kind::Conflicts, ..Self::stash(head, "", false) }
    }

    /// The banner's title: "Merging feature/x into main".
    pub fn title(&self) -> String {
        match self.kind {
            Kind::Merge => format!("Merging {} into {}", self.other, self.head),
            Kind::Rebase => format!("Rebasing {} onto {}", self.head, self.other),
            Kind::CherryPick => format!("Cherry-picking {} onto {}", self.other, self.head),
            Kind::Revert => format!("Reverting {}", self.other),
            Kind::Am => format!("Applying patches onto {}", self.head),
            Kind::Stash => format!("Applying stash “{}”", self.other),
            Kind::Conflicts => "Files in conflict".to_owned(),
        }
    }

    /// The banner's detail: "Commit 2 of 5 · 1 file conflicted".
    pub fn detail(&self, conflicted: usize) -> String {
        let files = match conflicted {
            0 => None,
            1 => Some("1 file conflicted".to_owned()),
            n => Some(format!("{n} files conflicted")),
        };
        let step = self.step.map(|(n, m)| match self.kind {
            Kind::Am => format!("Patch {n} of {m}"),
            _ => format!("Commit {n} of {m}"),
        });
        let mut parts: Vec<String> = Vec::new();
        parts.extend(step);
        match (self.kind, files) {
            (Kind::Stash, files) => {
                parts.extend(files);
                parts.push("the stash is kept".to_owned());
            }
            (_, Some(files)) => parts.push(files),
            (Kind::Merge, None) => parts.push("No conflicts left · Continue commits the merge".to_owned()),
            (Kind::Conflicts, None) => {}
            (_, None) => parts.push("No conflicts left".to_owned()),
        }
        parts.join(" · ")
    }

    /// What it is called in a sentence: "merge", "rebase", "cherry-pick",
    /// "revert", "applying the stash", "patch series".
    pub fn noun(&self) -> &'static str {
        match self.kind {
            Kind::Merge => "merge",
            Kind::Rebase => "rebase",
            Kind::CherryPick => "cherry-pick",
            Kind::Revert => "revert",
            Kind::Am => "patch series",
            Kind::Stash => "applying the stash",
            Kind::Conflicts => "conflict",
        }
    }

    /// Whether Skip is offered: a rebase, `am`, or a cherry-pick or
    /// revert of several commits.
    pub fn skippable(&self) -> bool {
        matches!(self.kind, Kind::Rebase | Kind::Am) || (matches!(self.kind, Kind::CherryPick | Kind::Revert) && self.sequence)
    }

    /// Whether Abort is offered.
    pub fn abortable(&self) -> bool {
        match self.kind {
            Kind::Conflicts => false,
            Kind::Stash => self.abortable,
            _ => true,
        }
    }

    /// Whether the banner's Primary is Done (nothing for git to continue).
    pub fn done_only(&self) -> bool {
        matches!(self.kind, Kind::Stash | Kind::Conflicts)
    }

    /// The names of a conflict's sides, as the user knows them: (ours,
    /// theirs). In a rebase git's "ours" is what it goes onto.
    pub fn sides(&self) -> (String, String) {
        match self.kind {
            Kind::Rebase => (self.other.clone(), self.head.clone()),
            Kind::Am => (self.head.clone(), "the patch".to_owned()),
            Kind::Stash | Kind::Conflicts => (self.head.clone(), "the stash".to_owned()),
            Kind::CherryPick | Kind::Revert => (self.head.clone(), self.other.split_whitespace().next().unwrap_or("theirs").to_owned()),
            Kind::Merge => (self.head.clone(), self.other.clone()),
        }
    }

    /// What Undo calls it once Continue has finished it.
    pub fn undo_what(&self) -> String {
        match self.kind {
            Kind::Merge => format!("merge of {}", self.other),
            Kind::Rebase => format!("rebase onto {}", self.other),
            Kind::CherryPick => format!("cherry pick of {}", self.stopped_at.clone().unwrap_or_default()),
            Kind::Revert => format!("revert of {}", self.stopped_at.clone().unwrap_or_default()),
            Kind::Am => "patch series".to_owned(),
            Kind::Stash | Kind::Conflicts => "stash".to_owned(),
        }
    }
}

/// HEAD as a short id (detached), from the `HEAD` file: no git process.
fn short_head(git_dir: &Path) -> String {
    read(&git_dir.join("HEAD")).filter(|s| !s.starts_with("ref:")).map_or_else(|| "HEAD".to_owned(), |s| short(&s).to_owned())
}

/// A branch (local first, then remote) at commit `id`, from the refs the
/// load read, else its short id.
fn name_of(id: &str, local: &[Ref], remote: &[Ref]) -> String {
    local
        .iter()
        .chain(remote.iter().filter(|r| !r.name.ends_with("/HEAD")))
        .find(|r| r.target == id)
        .map_or_else(|| short(id).to_owned(), |r| r.name.clone())
}

/// Commit `id`'s subject: from the loaded history, else from a cache by
/// id (one `git log` the first time; a commit's subject never changes).
fn subject_of(root: &Path, id: &str, commits: &[Commit]) -> String {
    use std::collections::HashMap;
    static CACHE: std::sync::Mutex<Option<HashMap<String, String>>> = std::sync::Mutex::new(None);
    if let Some(c) = commits.iter().find(|c| c.id == id) {
        return c.summary.clone();
    }
    let cached = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().and_then(|m| m.get(id).cloned());
    if let Some(subject) = cached {
        return subject;
    }
    let Ok(out) = git(root, &["log", "-1", "--format=%s", id]) else { return String::new() };
    let subject = out.trim().to_owned();
    CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(id.to_owned(), subject.clone());
    subject
}

/// The paths git has unmerged now.
///
/// # Errors
///
/// git's reason.
pub fn unmerged(root: &Path) -> Result<Vec<String>, String> {
    let out = git(root, &["diff", "--name-only", "-z", "--diff-filter=U"])?;
    Ok(out.split('\0').filter(|p| !p.is_empty()).map(str::to_owned).collect())
}

/// The editor git asks for while continuing: none (`true`).
const NO_EDITOR: &[(&str, &str)] = &[("GIT_EDITOR", "true"), ("GIT_SEQUENCE_EDITOR", "true")];

/// Runs a command that may stop again on conflicts: stopped is not an
/// error (the banner says so).
fn may_stop(root: &Path, args: &[&str]) -> Result<(), String> {
    match git_env(root, args, NO_EDITOR) {
        Ok(_) => Ok(()),
        Err(_) if in_progress(root) && unmerged(root).is_ok_and(|u| !u.is_empty()) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Continue: rechecks that no path is unmerged (a terminal may have
/// re-conflicted one since the banner said 0), then finishes the step
/// (`commit --no-edit` for a merge; `--continue` for the rest), no editor.
///
/// # Errors
///
/// When conflicts remain, or git's reason.
pub fn continue_op(root: &Path, kind: Kind) -> Result<(), String> {
    let left = unmerged(root)?;
    if !left.is_empty() {
        let files = if left.len() == 1 { "1 file is".to_owned() } else { format!("{} files are", left.len()) };
        return Err(format!("{files} still in conflict: resolve {}, then continue.", if left.len() == 1 { "it" } else { "them" }));
    }
    match kind {
        Kind::Merge => {
            if git_dir(root).is_some_and(|d| d.join("MERGE_HEAD").exists()) {
                git_env(root, &["-c", "core.editor=true", "commit", "--no-edit", "--quiet"], NO_EDITOR).map(drop)
            } else {
                Ok(())
            }
        }
        Kind::Rebase => may_stop(root, &["-c", "core.editor=true", "rebase", "--continue"]),
        Kind::CherryPick => may_stop(root, &["-c", "core.editor=true", "cherry-pick", "--continue"]),
        Kind::Revert => may_stop(root, &["-c", "core.editor=true", "revert", "--continue"]),
        Kind::Am => may_stop(root, &["am", "--continue"]),
        Kind::Stash | Kind::Conflicts => Ok(()),
    }
}

/// Skip: the commit (or patch) it stopped at is left out.
///
/// # Errors
///
/// git's reason.
pub fn skip(root: &Path, kind: Kind) -> Result<(), String> {
    match kind {
        Kind::Rebase => may_stop(root, &["rebase", "--skip"]),
        Kind::CherryPick => may_stop(root, &["cherry-pick", "--skip"]),
        Kind::Revert => may_stop(root, &["revert", "--skip"]),
        Kind::Am => may_stop(root, &["am", "--skip"]),
        _ => Ok(()),
    }
}

/// Abort: back to where it was before it started.
///
/// # Errors
///
/// git's reason.
pub fn abort(root: &Path, kind: Kind) -> Result<(), String> {
    let args: &[&str] = match kind {
        Kind::Merge => &["merge", "--abort"],
        Kind::Rebase => &["rebase", "--abort"],
        Kind::CherryPick => &["cherry-pick", "--abort"],
        Kind::Revert => &["revert", "--abort"],
        Kind::Am => &["am", "--abort"],
        Kind::Stash => &["reset", "--merge", "--quiet"],
        Kind::Conflicts => return Ok(()),
    };
    git_env(root, args, NO_EDITOR).map(drop)
}

/// What merging `other` into HEAD would do, counted before the confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePlan {
    /// HEAD and `other`'s commits as counted.
    pub head: String,
    pub tip: String,
    /// The commits `other` has that HEAD lacks.
    pub commits: usize,
    /// HEAD is an ancestor of `other`: a fast-forward.
    pub fast_forward: bool,
}

impl MergePlan {
    /// Counts `other` against HEAD.
    ///
    /// # Errors
    ///
    /// git's reason.
    pub fn count(root: &Path, other: &str) -> Result<Self, String> {
        let commit =
            |rev: &str| git(root, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]).map(|s| s.trim().to_owned());
        let head = commit("HEAD").map_err(|_| "There is no commit to merge into yet.".to_owned())?;
        let tip = commit(other).map_err(|_| format!("There is no {other}."))?;
        let commits =
            git(root, &["rev-list", "--count", &format!("{head}..{tip}")])?.trim().parse().map_err(|e| format!("git rev-list: {e}"))?;
        let fast_forward = git(root, &["merge-base", "--is-ancestor", &head, &tip]).is_ok();
        Ok(Self { head, tip, commits, fast_forward })
    }
}

/// Merges `other` (a branch name) into HEAD as `plan` counted it: a
/// fast-forward when it can be, else a merge commit with git's default
/// message. One that stops on conflicts is left in progress (`Ok`).
///
/// # Errors
///
/// When HEAD or `other` moved since the count, or git refused (changes in
/// the way), with git's message.
pub fn merge(root: &Path, other: &str, plan: &MergePlan) -> Result<(), String> {
    let now = MergePlan::count(root, other)?;
    if now.head != plan.head || now.tip != plan.tip {
        return Err(format!("{other} or HEAD changed since you confirmed; try again."));
    }
    let Err(error) = git_env(root, &["merge", "--no-edit", "--ff", "--quiet", "--", other], NO_EDITOR) else { return Ok(()) };
    if in_progress(root) {
        return Ok(());
    }
    let in_the_way = git_c(root, &["status", "--porcelain"]).is_ok_and(|s| !s.trim().is_empty());
    Err(if in_the_way {
        format!("Couldn't merge {other}: your changes to these files are in the way.\n\n{error}")
    } else {
        format!("Couldn't merge {other}.\n\n{error}")
    })
}

/// The index stages git holds for conflicted `path`: (ours, theirs), read
/// once; `None` when the path is not unmerged at all (no stage 1, 2 or 3).
fn stages(root: &Path, path: &str) -> Option<(bool, bool)> {
    let out = git(root, &["--literal-pathspecs", "ls-files", "-u", "-z", "--", path]).ok()?;
    // Each entry: "<mode> <id> <stage>\t<path>".
    let entries: Vec<&str> = out.split('\0').filter(|e| e.split_once('\t').is_some_and(|(_, p)| p == path)).collect();
    if entries.is_empty() {
        return None;
    }
    let has = |n: char| entries.iter().any(|e| e.split('\t').next().is_some_and(|m| m.trim_end().ends_with(n)));
    Some((has('2'), has('3')))
}

/// Takes one side of conflicted `path` whole and marks it resolved: the
/// side's version (`checkout --ours`/`--theirs`, then `add`), or, when
/// that side deleted it (the path is unmerged and that side's stage is the
/// one missing), the delete (`rm`). A path that is no longer unmerged is
/// refused and nothing runs: "no stage" never reads as "deleted" then.
///
/// # Errors
///
/// "store.rs is no longer in conflict.", or git's reason.
pub fn take_file(root: &Path, path: &str, take: Take, expected: Option<&str>) -> Result<(), String> {
    if let Some(expected) = expected
        && file_id(root, path).as_deref() != Some(expected)
    {
        let name = path.rsplit('/').next().unwrap_or(path);
        return Err(format!("{name} changed since it was checked, so nothing was taken. Try again."));
    }
    let Some((ours, theirs)) = stages(root, path) else {
        let name = path.rsplit('/').next().unwrap_or(path);
        return Err(format!("{name} is no longer in conflict, so nothing was taken."));
    };
    let (flag, present) = match take {
        Take::Ours => ("--ours", ours),
        Take::Theirs | Take::Both => ("--theirs", theirs),
    };
    if present {
        git(root, &["--literal-pathspecs", "checkout", flag, "--", path])?;
        git(root, &["--literal-pathspecs", "add", "--", path]).map(drop)
    } else {
        git(root, &["--literal-pathspecs", "rm", "--quiet", "--", path]).map(drop)
    }
}

/// Whether that side of `path` deleted the file (its label says so).
pub fn side_deleted(root: &Path, path: &str, take: Take) -> bool {
    let Some((ours, theirs)) = stages(root, path) else { return false };
    match take {
        Take::Ours => !ours,
        Take::Theirs | Take::Both => !theirs,
    }
}

/// Takes `take` for conflict `index` of `path`, only if the file is still
/// as the diff `shown` was made from it: the rest of the file, line
/// endings included, is kept.
///
/// # Errors
///
/// The "changed since" sentence, or the write's error.
pub fn take_region(root: &Path, path: &str, index: usize, take: Take, shown: &str) -> Result<(), String> {
    let file = root.join(path);
    let bytes = std::fs::read(&file).map_err(|e| format!("{path}: {e}"))?;
    if hunks::conflict_patch(path, &bytes) != shown {
        return Err(changed_since(path, "changed"));
    }
    let out = hunks::take(&bytes, index, take).ok_or_else(|| changed_since(path, "changed"))?;
    std::fs::write(&file, out).map_err(|e| format!("{path}: {e}"))
}

/// Where the diff goes after a hunk or lines were applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Follow {
    /// It stays, read again.
    Stay,
    /// The file is now on another side (all of it staged, a new file
    /// staged in part): its diff there.
    Open(DiffSource),
    /// Nothing is left to show.
    Close,
}

/// Stages, unstages or discards `pick` of the diff `source` shows: inside
/// the operation (under `git::index_writer`), the file's diff is read
/// again and nothing runs unless it is byte for byte the diff `shown`; a
/// discard puts a copy of the file on the stash list first, and nothing is
/// discarded when that fails. `what` names the lines ("lines 12–18").
///
/// # Errors
///
/// The "changed since" sentence, the refusal, or "Couldn't stage …" with
/// git's message (`git apply` changes all or nothing).
pub fn apply_part(root: &Path, source: &DiffSource, shown: &str, pick: &Pick, apply: Apply, what: &str) -> Result<Follow, String> {
    let path = source.path().ok_or("No file is shown.")?.to_owned();
    let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
    let (verb, done) = match apply {
        Apply::Stage => ("stage", "staged"),
        Apply::Unstage => ("unstage", "unstaged"),
        Apply::Discard => ("discard", "discarded"),
    };
    let raw = source.load_raw(root).ok_or("Only a work-tree diff can be staged in part.")??;
    if String::from_utf8_lossy(&raw) != shown {
        return Err(changed_since(&path, done));
    }
    let file = hunks::parse(&raw).into_iter().next().ok_or_else(|| changed_since(&path, done))?;
    if let Some(why) = file.refusal() {
        return Err(why.message().to_owned());
    }
    let chosen = file.chosen(pick);
    let Some(cut) = hunks::patch(&file, &path, &chosen, apply) else { return Ok(Follow::Stay) };
    let untracked = matches!(source, DiffSource::Untracked(_));
    if apply == Apply::Discard {
        if git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() {
            return Err("There is no commit yet to keep a copy of the changes against: commit first, then discard.".to_owned());
        }
        crate::git::snapshot(root, Some(std::slice::from_ref(&path)), &format!("githago discard: {path} ({what})"))?;
    }
    if untracked && apply == Apply::Stage {
        git(root, &["--literal-pathspecs", "add", "--intent-to-add", "--", &path])?;
    }
    let mut args = vec!["apply", "--whitespace=nowarn"];
    if apply != Apply::Discard {
        args.push("--cached");
    }
    if apply != Apply::Stage {
        args.push("--reverse");
    }
    args.push("-");
    if let Err(e) = crate::git::git_with_bytes(root, &args, &cut) {
        if untracked && apply == Apply::Stage {
            let _ = git(root, &["--literal-pathspecs", "rm", "--cached", "--quiet", "--", &path]);
        }
        return Err(format!("Couldn't {verb} {what} of {name}.\n\n{e}"));
    }
    let (staged, unstaged) = crate::git::parse_status(&git(
        root,
        &["--literal-pathspecs", "status", "--porcelain=v1", "-z", "--untracked-files=all", "--", &path],
    )?);
    let staged_side = matches!(source, DiffSource::Staged(_));
    let (mine, other) = if staged_side { (staged.first(), unstaged.first()) } else { (unstaged.first(), staged.first()) };
    Ok(match (mine, other) {
        (Some(f), _) => {
            let next = DiffSource::of_file(f, staged_side);
            if &next == source { Follow::Stay } else { Follow::Open(next) }
        }
        (None, Some(f)) => Follow::Open(DiffSource::of_file(f, !staged_side)),
        (None, None) => Follow::Close,
    })
}

/// "store.rs changed since its diff was read, so nothing was staged. The
/// diff has been read again."
pub fn changed_since(path: &str, what: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    format!("{name} changed since its diff was read, so nothing was {what}. The diff has been read again.")
}

/// Marks `path` resolved: staged as it is on disk (or its deletion).
///
/// # Errors
///
/// git's reason.
pub fn mark_resolved(root: &Path, path: &str) -> Result<(), String> {
    git(root, &["--literal-pathspecs", "add", "-A", "--", path]).map(drop)
}

/// Puts `path`'s conflict back as git left it (`checkout -m`).
///
/// # Errors
///
/// git's reason.
pub fn restore_conflict(root: &Path, path: &str) -> Result<(), String> {
    git(root, &["--literal-pathspecs", "checkout", "-m", "--", path]).map(drop)
}

/// Whether conflicted `path` is no longer as git wrote it: the user (or
/// anything else) edited it since the stop. It is as git wrote it when the
/// work-tree file, cleaned as `git add` would (`hash-object`), is a blob
/// git makes again from the index stages alone: the merge of stages 1, 2
/// and 3 (`merge-file --object-id`, with the labels and marker size the
/// file's own markers carry, in the conflict style they show), or one
/// side's stage as it is (a binary or a modify/delete conflict). Nothing
/// is remembered from an earlier read, so a stop made while githago was
/// closed or the tab hidden is judged the same way (specs/TakeConfirm.tla,
/// `Compare = "stages"`). Anything not shown to be git's (a different
/// style, `-X` options, a file gone, a git error) counts as edited: a
/// confirm too many, never one too few.
/// The id git would give `path` as it is on disk; `None` when it is gone
/// or can't be read.
pub fn file_id(root: &Path, path: &str) -> Option<String> {
    if !root.join(path).exists() {
        return None;
    }
    git(root, &["--literal-pathspecs", "hash-object", "--", path]).ok().map(|id| id.trim().to_owned())
}

pub fn edited_since_stop(root: &Path, path: &str) -> bool {
    as_git_wrote(root, path) != Some(true)
}

/// [`edited_since_stop`]'s comparison; `None` when it can't be made.
fn as_git_wrote(root: &Path, path: &str) -> Option<bool> {
    let out = git(root, &["--literal-pathspecs", "ls-files", "-u", "-z", "--", path]).ok()?;
    // Each entry: "<mode> <id> <stage>\t<path>".
    let mut stage = [None::<String>, None, None];
    for entry in out.split('\0') {
        let Some((meta, at)) = entry.split_once('\t') else { continue };
        if at != path {
            continue;
        }
        let mut fields = meta.split_whitespace();
        let (Some(_), Some(id), Some(n)) = (fields.next(), fields.next(), fields.next()) else { continue };
        if let Some(slot) = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| stage.get_mut(n)) {
            *slot = Some(id.to_owned());
        }
    }
    if stage[1].is_none() && stage[2].is_none() {
        return None;
    }
    let bytes = std::fs::read(root.join(path)).ok()?;
    let now = git(root, &["hash-object", "--", path]).ok()?;
    let now = now.trim();
    if stage[1..].iter().flatten().any(|id| id == now) {
        return Some(true);
    }
    let (Some(ours), Some(theirs)) = (&stage[1], &stage[2]) else { return Some(false) };
    let Some(markers) = Markers::of(&bytes) else { return Some(false) };
    let base = match &stage[0] {
        Some(id) => id.clone(),
        None => crate::git::git_with_bytes(root, &["hash-object", "-w", "--stdin"], b"").ok()?.trim().to_owned(),
    };
    let size = format!("--marker-size={}", markers.size);
    let styles: &[&[&str]] = if markers.base.is_some() { &[&["--diff3"], &["--zdiff3"]] } else { &[&[]] };
    for style in styles {
        let mut args = vec!["merge-file", "--object-id", "-q", &size];
        args.extend_from_slice(style);
        let base_label = markers.base.as_deref().unwrap_or("base");
        args.extend_from_slice(&["-L", &markers.ours, "-L", base_label, "-L", &markers.theirs, ours, &base, theirs]);
        #[cfg(debug_assertions)]
        crate::git::probe::ran(root);
        let out = Command::new("git").arg("-C").arg(root).args(&args).env("GIT_TERMINAL_PROMPT", "0").output().ok()?;
        // The exit code is the number of conflicts; a negative one (shown
        // as 128 and over) is an error.
        if out.status.code().is_none_or(|c| c >= 128) {
            return None;
        }
        if String::from_utf8_lossy(&out.stdout).trim() == now {
            return Some(true);
        }
    }
    Some(false)
}

/// The labels and marker size a conflicted file's first markers carry.
#[derive(Debug, PartialEq, Eq)]
struct Markers {
    size: usize,
    ours: String,
    base: Option<String>,
    theirs: String,
}

impl Markers {
    fn of(bytes: &[u8]) -> Option<Self> {
        let text = String::from_utf8_lossy(bytes);
        // "<<<<<<< label": a run of one marker character, then a space and
        // the label, or nothing.
        let marker = |line: &str, c: char| -> Option<(usize, String)> {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let size = line.chars().take_while(|&x| x == c).count();
            if size < 7 {
                return None;
            }
            let rest = &line[size..];
            if rest.is_empty() {
                return Some((size, String::new()));
            }
            rest.strip_prefix(' ').map(|label| (size, label.to_owned()))
        };
        let mut lines = text.split('\n');
        let (size, ours) = lines.by_ref().find_map(|l| marker(l, '<'))?;
        let mut base = None;
        for line in lines {
            if let Some((_, label)) = marker(line, '|').filter(|(n, _)| *n == size) {
                base.get_or_insert(label);
            } else if let Some((n, label)) = marker(line, '>')
                && n == size
            {
                return Some(Self { size, ours, base, theirs: label });
            }
        }
        None
    }
}

/// The conflicts left in `path`'s file.
pub fn conflicts_in(root: &Path, path: &str) -> usize {
    std::fs::read(root.join(path)).map_or(0, |b| hunks::regions(&b).len())
}

/// What a force push would do, counted from the last fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushPlan {
    pub branch: String,
    /// `origin/main`.
    pub upstream: String,
    /// `origin`.
    pub remote: String,
    /// `refs/heads/main` on the remote.
    pub merge: String,
    /// The upstream's commits the branch lacks: what the push replaces.
    pub replaced: usize,
    /// The branch's commits the upstream lacks.
    pub pushed: usize,
}

impl PushPlan {
    /// Counts HEAD's branch against its upstream.
    ///
    /// # Errors
    ///
    /// When HEAD is detached or the branch has no upstream.
    pub fn count(root: &Path) -> Result<Self, String> {
        let branch = git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .map_err(|_| "HEAD is detached: check out a branch to push.".to_owned())?;
        let branch = branch.trim().to_owned();
        let upstream = git(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"])
            .map_err(|_| format!("{branch} has no upstream to force push to."))?
            .trim()
            .to_owned();
        let remote = git(root, &["config", "--get", &format!("branch.{branch}.remote")])?.trim().to_owned();
        let merge = git(root, &["config", "--get", &format!("branch.{branch}.merge")])?.trim().to_owned();
        let count = |range: String| -> Result<usize, String> {
            git(root, &["rev-list", "--count", &range])?.trim().parse().map_err(|e| format!("git rev-list: {e}"))
        };
        let replaced = count(format!("{branch}..{upstream}"))?;
        let pushed = count(format!("{upstream}..{branch}"))?;
        Ok(Self { branch, upstream, remote, merge, replaced, pushed })
    }
}

/// Force push with lease: `--force-with-lease --force-if-includes` with an
/// explicit refspec to the upstream's remote and branch, never a bare
/// `--force`. git refuses when the remote moved since the last fetch.
///
/// # Errors
///
/// The stale-lease sentence and git's message, or git's reason.
pub fn force_push(root: &Path, plan: &PushPlan) -> Result<(), String> {
    let refspec = format!("refs/heads/{}:{}", plan.branch, plan.merge);
    let lease = format!("--force-with-lease={}", plan.merge);
    git_c(root, &["push", &lease, "--force-if-includes", "--", &plan.remote, &refspec]).map(drop).map_err(|e| {
        if e.contains("stale info") || e.contains("rejected") || e.contains("fetch first") {
            format!(
                "{} has moved since your last fetch, so nothing was pushed. Fetch, look at the new commits, then try again.\n\n{e}",
                plan.upstream
            )
        } else {
            format!("Couldn't push {} to {}.\n\n{e}", plan.branch, plan.upstream)
        }
    })
}

/// A remote's name and fetch URL.
pub type RemoteUrl = (String, String);

/// The repository's remotes, by name.
///
/// # Errors
///
/// git's reason.
pub fn remotes(root: &Path) -> Result<Vec<RemoteUrl>, String> {
    let out =
        git(root, &["config", "--get-regexp", r"^remote\..*\.url$"]).or_else(|e| if e.is_empty() { Ok(String::new()) } else { Err(e) })?;
    let mut list: Vec<RemoteUrl> = out
        .lines()
        .filter_map(|l| {
            let (key, url) = l.split_once(' ')?;
            let name = key.strip_prefix("remote.")?.strip_suffix(".url")?;
            Some((name.to_owned(), url.to_owned()))
        })
        .collect();
    list.sort();
    Ok(list)
}

/// Why `name` can't be a new remote's name (`taken` are the existing
/// ones), by git's ref rules for `refs/remotes/<name>`.
pub fn check_remote_name(name: &str, taken: &[String]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("A remote name can't be empty.".to_owned());
    }
    if name.starts_with('-') {
        return Some("A remote name can't start with “-”.".to_owned());
    }
    if let Err(why) = crate::git::RefName::Branch.check(name) {
        return Some(why.replace("A branch name", "A remote name").replace("a branch name", "a remote name"));
    }
    taken.iter().any(|t| t == name).then(|| format!("A remote named {name} already exists."))
}

/// Why `url` can't be added as a remote (a leading `-`, whitespace or
/// control characters, a `<transport>::` form such as `ext::`, which runs
/// commands, anything but https, http, ssh, git, file, scp-style
/// `user@host:path` or an existing folder), else the note to show under
/// it (`Not encrypted.` for http). `Ok(None)`: fine, nothing to say.
///
/// # Errors
///
/// The sentence shown under the field.
pub fn check_remote_url(url: &str) -> Result<Option<&'static str>, String> {
    const ONLY: &str = "githago adds https, ssh, git and file URLs.";
    if url.is_empty() {
        return Err("A remote needs a URL.".to_owned());
    }
    if url.starts_with('-') {
        return Err("A URL can't start with “-”.".to_owned());
    }
    // `<transport>::<address>`: git hands the address to a helper.
    if let Some((scheme, _)) = url.split_once("::")
        && !scheme.contains('/')
    {
        return Err(ONLY.to_owned());
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("A URL can't contain spaces or control characters.".to_owned());
    }
    let lower = url.to_ascii_lowercase();
    for scheme in ["https://", "ssh://", "git://", "file://"] {
        if lower.starts_with(scheme) {
            return if url.len() > scheme.len() { Ok(None) } else { Err(ONLY.to_owned()) };
        }
    }
    if lower.starts_with("http://") {
        return if url.len() > 7 { Ok(Some("Not encrypted.")) } else { Err(ONLY.to_owned()) };
    }
    if url.contains("://") {
        return Err(ONLY.to_owned());
    }
    // scp-style: user@host:path.
    if let Some((user_host, path)) = url.split_once(':')
        && let Some((user, host)) = user_host.split_once('@')
        && !user.is_empty()
        && !host.is_empty()
        && !path.is_empty()
        && !host.contains('/')
    {
        return Ok(None);
    }
    if Path::new(url).is_absolute() && Path::new(url).is_dir() {
        return Ok(None);
    }
    Err(ONLY.to_owned())
}

/// Adds remote `name` at `url`, both checked again, as arguments after
/// `--`: nothing is typed into a shell. It does not fetch.
///
/// # Errors
///
/// The check's sentence, or git's reason.
pub fn add_remote(root: &Path, name: &str, url: &str) -> Result<(), String> {
    let taken: Vec<String> = remotes(root)?.into_iter().map(|(n, _)| n).collect();
    if let Some(why) = check_remote_name(name, &taken) {
        return Err(why);
    }
    check_remote_url(url)?;
    let name = name.trim();
    git(root, &["remote", "add", "--", name, url]).map(drop).map_err(|e| format!("Couldn't add remote {name}.\n\n{e}"))
}

/// Removes remote `name` (its remote branches and the tracking of it).
///
/// # Errors
///
/// git's reason.
pub fn remove_remote(root: &Path, name: &str) -> Result<(), String> {
    git(root, &["remote", "remove", "--", name]).map(drop).map_err(|e| format!("Couldn't remove remote {name}.\n\n{e}"))
}

/// GUI editors run as themselves; terminal ones (and the rest) go to
/// `open -t`, which needs no terminal.
const GUI_EDITORS: &[&str] = &["code", "cursor", "zed", "subl", "mate", "bbedit", "nova"];

/// The command that opens `path` in the user's editor: `$VISUAL`, else
/// `$EDITOR`, when it is a known GUI editor, split into its own words
/// (never through a shell) with `--wait`-style flags left off and the
/// path as one argument; else `open -t <path>`.
pub fn editor_command(visual: Option<&str>, editor: Option<&str>, path: &Path) -> (String, Vec<String>) {
    let chosen = visual.filter(|v| !v.trim().is_empty()).or(editor.filter(|e| !e.trim().is_empty()));
    let words: Vec<&str> = chosen.map(|c| c.split_whitespace().collect()).unwrap_or_default();
    if let Some((program, rest)) = words.split_first() {
        let name = Path::new(program).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if GUI_EDITORS.contains(&name.as_str()) {
            let mut args: Vec<String> = rest.iter().filter(|w| !matches!(**w, "--wait" | "-w" | "-W")).map(|w| (*w).to_owned()).collect();
            args.push(path.to_string_lossy().into_owned());
            return ((*program).to_owned(), args);
        }
    }
    ("open".to_owned(), vec!["-t".to_owned(), path.to_string_lossy().into_owned()])
}

/// Opens `path` in the user's editor ([`editor_command`]); it is not
/// waited for.
///
/// # Errors
///
/// "Couldn't open store.rs in an editor." and the reason.
pub fn open_in_editor(path: &Path) -> Result<(), String> {
    let visual = std::env::var("VISUAL").ok();
    let editor = std::env::var("EDITOR").ok();
    let (program, args) = editor_command(visual.as_deref(), editor.as_deref(), path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut child = Command::new(&program)
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't open {name} in an editor.\n\n{program}: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(kind: Kind) -> Operation {
        Operation {
            kind,
            head: "main".into(),
            other: "feature/x".into(),
            stopped_at: Some("1a2b3c4".into()),
            step: None,
            sequence: false,
            abortable: true,
            orig_head: None,
        }
    }

    #[test]
    fn banner_words() {
        assert_eq!(op(Kind::Merge).title(), "Merging feature/x into main");
        assert_eq!(op(Kind::Merge).detail(3), "3 files conflicted");
        assert_eq!(op(Kind::Merge).detail(0), "No conflicts left · Continue commits the merge");
        let rebase = Operation { step: Some((2, 5)), other: "origin/main".into(), ..op(Kind::Rebase) };
        assert_eq!(rebase.title(), "Rebasing main onto origin/main");
        assert_eq!(rebase.detail(1), "Commit 2 of 5 · 1 file conflicted");
        assert!(rebase.skippable() && !op(Kind::CherryPick).skippable());
        assert_eq!(rebase.sides(), ("origin/main".to_owned(), "main".to_owned()));
        let stash = Operation::stash(Some("main"), "try the cache", true);
        assert_eq!(stash.title(), "Applying stash “try the cache”");
        assert_eq!(stash.detail(2), "2 files conflicted · the stash is kept");
        assert!(stash.done_only());
        assert_eq!(Operation::conflicts(Some("main")).title(), "Files in conflict");
        assert!(!Operation::conflicts(None).abortable());
    }

    #[test]
    fn remote_urls_are_checked() {
        for ok in ["https://github.com/x/y.git", "ssh://git@host/x", "git://host/x", "file:///tmp/x", "git@github.com:x/y.git"] {
            assert_eq!(check_remote_url(ok), Ok(None), "{ok}");
        }
        assert_eq!(check_remote_url("http://host/x"), Ok(Some("Not encrypted.")));
        assert_eq!(check_remote_url("ext::sh -c x"), Err("githago adds https, ssh, git and file URLs.".to_owned()));
        assert_eq!(check_remote_url("ext::sh"), Err("githago adds https, ssh, git and file URLs.".to_owned()));
        assert_eq!(check_remote_url("fd::17"), Err("githago adds https, ssh, git and file URLs.".to_owned()));
        assert!(check_remote_url("-uhttps://x").is_err());
        assert!(check_remote_url("https://x y").is_err());
        assert!(check_remote_url("ftp://host/x").is_err());
        assert!(check_remote_url("relative/path").is_err());
        assert_eq!(check_remote_url(&std::env::temp_dir().to_string_lossy()), Ok(None));
        assert_eq!(check_remote_name("origin", &["origin".into()]), Some("A remote named origin already exists.".into()));
        assert_eq!(check_remote_name("-x", &[]), Some("A remote name can't start with “-”.".into()));
        assert!(check_remote_name("a b", &[]).is_some());
        assert_eq!(check_remote_name("upstream", &["origin".into()]), None);
    }

    #[test]
    fn editors_are_run_without_a_shell() {
        let p = Path::new("/r/a b.rs");
        assert_eq!(editor_command(Some("code --wait"), None, p), ("code".to_owned(), vec!["/r/a b.rs".to_owned()]));
        assert_eq!(editor_command(None, Some("/usr/local/bin/zed -w"), p), ("/usr/local/bin/zed".to_owned(), vec!["/r/a b.rs".to_owned()]));
        assert_eq!(editor_command(Some("vim"), Some("code"), p), ("open".to_owned(), vec!["-t".to_owned(), "/r/a b.rs".to_owned()]));
        assert_eq!(editor_command(None, None, p).0, "open");
        assert_eq!(editor_command(Some("sh -c 'rm -rf /'"), None, p).0, "open");
    }

    #[test]
    fn markers_carry_labels_and_size() {
        let m = Markers::of(b"a\n<<<<<<< HEAD\nx\n||||||| base\ny\n=======\nz\n>>>>>>> feature/x\r\nb\n").unwrap();
        assert_eq!(m, Markers { size: 7, ours: "HEAD".into(), base: Some("base".into()), theirs: "feature/x".into() });
        let m = Markers::of(b"<<<<<<<<< ours\nx\n=========\ny\n>>>>>>>>> 1a2b3c4 (Fix it)\n").unwrap();
        assert_eq!((m.size, m.theirs.as_str(), m.base), (9, "1a2b3c4 (Fix it)", None));
        assert_eq!(Markers::of(b"no markers\n"), None);
        assert_eq!(Markers::of(b"<<<<<<< HEAD\nx\n"), None);
    }

    fn sh(dir: &Path, args: &[&str]) {
        let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// A repository stopped on a conflict in a.txt (`merge` of feature, or
    /// a rebase of feature onto main), in `style`.
    fn stopped(name: &str, style: &str, rebase: bool) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("githago-edited-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "--quiet", "-b", "main"]);
        sh(&dir, &["config", "user.name", "Test"]);
        sh(&dir, &["config", "user.email", "test@example.com"]);
        sh(&dir, &["config", "merge.conflictStyle", style]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        sh(&dir, &["add", "a.txt"]);
        sh(&dir, &["commit", "--quiet", "-m", "base"]);
        sh(&dir, &["switch", "--quiet", "-c", "feature"]);
        std::fs::write(dir.join("a.txt"), "one\nTWO feature\nthree\n").unwrap();
        sh(&dir, &["commit", "--quiet", "-am", "feature"]);
        sh(&dir, &["switch", "--quiet", "main"]);
        std::fs::write(dir.join("a.txt"), "one\nTWO main\nthree\n").unwrap();
        sh(&dir, &["commit", "--quiet", "-am", "main"]);
        let args: &[&str] = if rebase {
            sh(&dir, &["switch", "--quiet", "feature"]);
            &["rebase", "main"]
        } else {
            &["merge", "feature"]
        };
        let out = Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap();
        assert!(!out.status.success(), "it stops on the conflict");
        dir
    }

    #[test]
    fn a_conflict_as_git_wrote_it_is_not_edited() {
        for (name, style, rebase) in
            [("merge", "merge", false), ("diff3", "diff3", false), ("zdiff3", "zdiff3", false), ("rebase", "merge", true)]
        {
            let dir = stopped(name, style, rebase);
            assert!(!edited_since_stop(&dir, "a.txt"), "{name}: as git wrote it");
            // Edited before githago ever read it: no remembered hash to trust.
            let mut text = std::fs::read_to_string(dir.join("a.txt")).unwrap();
            text.push_str("my edit\n");
            std::fs::write(dir.join("a.txt"), &text).unwrap();
            assert!(edited_since_stop(&dir, "a.txt"), "{name}: edited");
            // Resolved by hand to a line of neither side.
            std::fs::write(dir.join("a.txt"), "one\nTWO both\nthree\n").unwrap();
            assert!(edited_since_stop(&dir, "a.txt"), "{name}: resolved by hand");
            // Put back as git left it, with checkout -m's own labels.
            sh(&dir, &["checkout", "-m", "--", "a.txt"]);
            assert!(!edited_since_stop(&dir, "a.txt"), "{name}: checkout -m");
            // Gone: counts as edited.
            std::fs::remove_file(dir.join("a.txt")).unwrap();
            assert!(edited_since_stop(&dir, "a.txt"), "{name}: deleted");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
