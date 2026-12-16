//! Finding commits and lines (docs/design/finding-things.md, sections 5
//! and 9): the history search's git arguments and reads, a file's history
//! following renames, and its blame. Plain Rust with no nsh in it: the
//! store runs these off the engine thread.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::git::{self, Commit, FileChange, Stop};

/// What the search band's field searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    Message,
    Author,
    Sha,
    Path,
}

impl Scope {
    pub const ALL: [Scope; 4] = [Scope::Message, Scope::Author, Scope::Sha, Scope::Path];

    /// Its name on the scope chip and in its menu.
    pub fn name(self) -> &'static str {
        match self {
            Scope::Message => "Message or sha",
            Scope::Author => "Author",
            Scope::Sha => "Sha",
            Scope::Path => "Path",
        }
    }

    /// Its name on the scope chip when the history is narrow (the chip's
    /// accessible name stays [`Scope::name`]).
    pub fn short_name(self) -> &'static str {
        match self {
            Scope::Message => "Message",
            other => other.name(),
        }
    }

    /// The field's placeholder.
    pub fn placeholder(self) -> &'static str {
        match self {
            Scope::Message => "Search messages and shas",
            Scope::Author => "Search authors",
            Scope::Sha => "Part of a sha, 4 or more characters",
            Scope::Path => "Path, like src/store.rs",
        }
    }

    /// The placeholder when the history is narrow: the default scope's
    /// drops its shas, so the whole of it still fits.
    pub fn short_placeholder(self) -> &'static str {
        match self {
            Scope::Message => "Search messages",
            other => other.placeholder(),
        }
    }

    /// What screen readers call the field.
    pub fn field_name(self) -> &'static str {
        match self {
            Scope::Message => "Search messages and shas",
            Scope::Author => "Search authors",
            Scope::Sha => "Search shas",
            Scope::Path => "Search paths",
        }
    }

    /// The empty state's words for where nothing matched (`in messages`).
    fn where_(self) -> &'static str {
        match self {
            Scope::Message => "in messages",
            Scope::Author => "by that author",
            Scope::Sha => "with that sha",
            Scope::Path => "at that path",
        }
    }
}

/// Which branches the search walks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Branches {
    /// The history's own set: every branch, remote branch and tag, and HEAD.
    #[default]
    All,
    /// Local branches and tags: commits only a remote has are left out.
    Local,
    /// HEAD's history.
    Current,
}

impl Branches {
    pub const ALL: [Branches; 3] = [Branches::All, Branches::Local, Branches::Current];

    pub fn name(self) -> &'static str {
        match self {
            Branches::All => "All branches",
            Branches::Local => "Local branches",
            Branches::Current => "Current branch",
        }
    }

    /// The revisions `git log` walks.
    fn revs(self) -> &'static [&'static str] {
        match self {
            Branches::All => &["--branches", "--remotes", "--tags", "HEAD"],
            Branches::Local => &["--branches", "--tags", "HEAD"],
            Branches::Current => &["HEAD"],
        }
    }

    /// The empty state's words (`on the current branch`).
    fn where_(self) -> &'static str {
        match self {
            Branches::All => "on any branch",
            Branches::Local => "on local branches",
            Branches::Current => "on the current branch",
        }
    }
}

/// One search: the field's text in its scope, the branch scope and the
/// author chip.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub scope: Scope,
    pub text: String,
    pub branches: Branches,
    pub author: Option<Author>,
}

/// The author chip: the name it shows, and what git matches (`--author`,
/// a fixed string against the commit's `Name <email>`, any case).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Author {
    pub name: String,
    pub pattern: String,
}

impl Author {
    /// Every commit whose author's name holds `name`.
    pub fn named(name: impl Into<String>) -> Self {
        let name = name.into();
        Self { pattern: name.clone(), name }
    }

    /// Every commit by `email` (whatever name it went under), shown as
    /// `name`: the Insights page's contributors, merged by e-mail.
    pub fn by_email(name: impl Into<String>, email: &str) -> Self {
        Self { name: name.into(), pattern: format!("<{email}>") }
    }
}

/// The fewest hex digits the default scope also looks for in ids.
pub const MESSAGE_SHA_MIN: usize = 5;

/// Why a Sha query cannot be searched yet.
pub const SHA_HINT: &str = "A sha is 4 to 40 characters 0–9 and a–f";

impl Query {
    /// The text, trimmed.
    pub fn text(&self) -> &str {
        self.text.trim()
    }

    /// The listed commits are a subset whose parentage between rows is not
    /// real: a query or an author limits them.
    pub fn limited(&self) -> bool {
        !self.text().is_empty() || self.author.is_some()
    }

    /// The search band narrows the history at all.
    pub fn active(&self) -> bool {
        self.limited() || self.branches != Branches::All
    }

    /// A chip is set (the empty state offers Clear filters).
    pub fn chip_set(&self) -> bool {
        self.author.is_some() || self.branches != Branches::All
    }

    /// Why the query cannot run (a Sha that is not 4 to 40 hex digits),
    /// once something is typed.
    pub fn invalid(&self) -> Option<&'static str> {
        (self.scope == Scope::Sha && !self.text().is_empty() && !crate::palette::is_sha(self.text())).then_some(SHA_HINT)
    }

    /// The query looks for part of a commit id too: in the Sha scope 4 to
    /// 40 hex digits, in the default scope 5 to 40 (a 4-digit hex word
    /// is more often a word than an id: `cafe`, `face`).
    pub fn sha_query(&self) -> bool {
        let n = self.text().len();
        match self.scope {
            Scope::Sha => crate::palette::is_sha(self.text()),
            Scope::Message => n >= MESSAGE_SHA_MIN && crate::palette::is_sha(self.text()),
            Scope::Author | Scope::Path => false,
        }
    }

    /// `git log`'s arguments past the format: the filters (each in its
    /// `=` form or after `--`, so the query is never read as an option),
    /// then the revisions, then the path.
    pub fn args(&self) -> Vec<String> {
        let mut args = self.filters();
        args.extend(self.branches.revs().iter().map(|s| (*s).to_owned()));
        args.extend(self.after_revs());
        args
    }

    /// The text and author filters of [`Query::args`], before the revisions.
    fn filters(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        let text = self.text();
        if !text.is_empty() || self.author.is_some() {
            args.extend(["--regexp-ignore-case".to_owned(), "--fixed-strings".to_owned()]);
        }
        if !text.is_empty() {
            match self.scope {
                Scope::Message => args.push(format!("--grep={text}")),
                Scope::Author => args.push(format!("--author={text}")),
                Scope::Sha | Scope::Path => {}
            }
        }
        if let Some(author) = &self.author {
            args.push(format!("--author={}", author.pattern));
        }
        args
    }

    /// `--` and the path filter, after the revisions.
    fn after_revs(&self) -> Vec<String> {
        let mut args = vec!["--".to_owned()];
        if self.scope == Scope::Path && !self.text().is_empty() {
            args.push(format!(":(literal,icase){}", self.text()));
        }
        args
    }

    /// The empty state's hint: `Nothing in messages matches “cache” on
    /// the current branch.`, the query cut at 40 characters.
    pub fn nothing(&self) -> String {
        let text = self.text();
        let quoted = if text.chars().count() > 40 { format!("{}…", text.chars().take(40).collect::<String>()) } else { text.to_owned() };
        let by = self.author.as_ref().map(|a| format!(" by {}", a.name)).unwrap_or_default();
        if text.is_empty() {
            format!("No commits{by} {}.", self.branches.where_())
        } else if self.scope == Scope::Sha {
            format!("No sha contains “{quoted}”{by} {}.", self.branches.where_())
        } else {
            let what = if self.sha_query() { "in messages or shas" } else { self.scope.where_() };
            format!("Nothing {what} matches “{quoted}”{by} {}.", self.branches.where_())
        }
    }
}

/// One page of results: the commits, and whether more may follow.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub commits: Vec<Commit>,
    pub more: bool,
    /// A sha query knows every id it lists after its first read: how many,
    /// and which (kept with the shown results, so a next page runs no
    /// search again).
    pub total: Option<usize>,
    pub ids: Option<Arc<Vec<String>>>,
}

/// A page of `query`'s commits in history order: `n` after the first
/// `skip`. A sha query (see [`Query::sha_query`]) lists the commits whose
/// id holds it, anywhere, with those whose message holds it in the default
/// scope; `known` is the id list of an earlier page of the same query. The
/// git it runs ends when `stop` is stopped.
///
/// # Errors
///
/// git's reason, or `Stopped.`.
pub fn search(
    root: &Path,
    query: &Query,
    skip: usize,
    n: usize,
    stop: &Stop,
    shas: &Shas,
    known: Option<&Arc<Vec<String>>>,
) -> Result<Page, String> {
    if query.sha_query() {
        if known.is_none() && skip == 0 {
            let (ids, complete) = sha_first(root, query, n, stop, shas)?;
            let commits = log_ids(root, &ids.iter().take(n).map(String::as_str).collect::<Vec<_>>(), stop)?;
            if !complete {
                // The rest of the message walk is still to come
                // ([`sha_ids`]): this page is final, the list is not.
                return Ok(Page { more: true, commits, total: None, ids: None });
            }
            let ids = Arc::new(ids);
            return Ok(Page { more: ids.len() > n, commits, total: Some(ids.len()), ids: Some(ids) });
        }
        let ids = match known {
            Some(ids) => ids.clone(),
            None => Arc::new(sha_hits(root, query, stop, shas)?),
        };
        let page: Vec<&str> = ids.iter().skip(skip).take(n).map(String::as_str).collect();
        let commits = log_ids(root, &page, stop)?;
        return Ok(Page { more: ids.len() > skip + n, commits, total: Some(ids.len()), ids: Some(ids) });
    }
    let (skip, n) = (format!("--skip={skip}"), format!("--max-count={n}"));
    let mut args: Vec<String> = vec!["log".into(), "--topo-order".into(), skip, n.clone(), git::LOG_FORMAT.into()];
    args.extend(query.args());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let commits = git::parse_log(&git::git_stoppable(root, &args, stop)?);
    let wanted: usize = n.trim_start_matches("--max-count=").parse().unwrap_or(0);
    Ok(Page { more: commits.len() >= wanted, commits, total: None, ids: None })
}

/// How many commits `query` lists in all (`rev-list --count` with the
/// same filters). A sha query's count comes with its first page
/// ([`Page::total`]); asked here it runs that search again.
///
/// # Errors
///
/// git's reason, or `Stopped.`.
pub fn count(root: &Path, query: &Query, stop: &Stop, shas: &Shas) -> Result<usize, String> {
    if query.sha_query() {
        return sha_ids(root, query, stop, shas).map(|ids| ids.len());
    }
    let mut args: Vec<String> = vec!["rev-list".into(), "--count".into()];
    args.extend(query.args());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    git::git_stoppable(root, &args, stop)?.trim().parse().map_err(|e| format!("{e}"))
}

/// The ids of the index that hold the query's text (any case) and pass the
/// author filter (one git process, only with an author).
fn id_candidates<'a>(root: &Path, query: &Query, stop: &Stop, index: &'a [String]) -> Result<HashSet<&'a str>, String> {
    let needle = query.text().to_ascii_lowercase();
    let mut wanted: HashSet<&str> = index.iter().map(String::as_str).filter(|id| id.contains(&needle)).collect();
    if let (Some(author), false) = (&query.author, wanted.is_empty()) {
        let mut args: Vec<String> = ["rev-list", "--no-walk=unsorted", "--regexp-ignore-case", "--fixed-strings"].map(str::to_owned).into();
        args.push(format!("--author={}", author.pattern));
        args.extend(wanted.iter().map(|id| (*id).to_owned()));
        args.push("--".to_owned());
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let kept = git::git_stoppable(root, &args, stop)?;
        let kept: HashSet<&str> = kept.lines().map(str::trim).collect();
        wanted.retain(|id| kept.contains(id));
    }
    Ok(wanted)
}

/// The ids a sha query lists, in history order: those of the index that
/// hold the text, and in the default scope those whose message does too,
/// each once. Reads every message hit: see [`sha_first`] for a page.
fn sha_hits(root: &Path, query: &Query, stop: &Stop, shas: &Shas) -> Result<Vec<String>, String> {
    let (index, tips) = shas.ensure_at(root, query.branches, stop)?;
    let mut ids = id_candidates(root, query, stop, &index)?;
    let found;
    if query.scope == Scope::Message {
        found = message_walk(root, query, &tips, None, stop)?;
        ids.extend(found.iter().map(String::as_str));
    }
    Ok(index.iter().filter(|id| ids.contains(id.as_str())).cloned().collect())
}

/// A sha query's whole id list (what [`Page::ids`] holds), for the count
/// and the next pages after a first page that was not complete.
///
/// # Errors
///
/// git's reason, or `Stopped.`.
pub fn sha_ids(root: &Path, query: &Query, stop: &Stop, shas: &Shas) -> Result<Arc<Vec<String>>, String> {
    sha_hits(root, query, stop, shas).map(Arc::new)
}

/// The start of a sha query's list, in history order, and whether it is the
/// whole list. The default scope reads only the first `n` message hits
/// (`--max-count`, as the parent searched a page): the index and the
/// message walk are the same revisions in the same `--topo-order`, so the
/// merged list is final up to the last message hit read, and that holds at
/// least `n` ids. With fewer message hits than `n` the walk ended and the
/// list is whole.
fn sha_first(root: &Path, query: &Query, n: usize, stop: &Stop, shas: &Shas) -> Result<(Vec<String>, bool), String> {
    if query.scope != Scope::Message {
        return Ok((sha_hits(root, query, stop, shas)?, true));
    }
    let n = n.max(1);
    let (index, tips) = shas.ensure_at(root, query.branches, stop)?;
    let mut ids = id_candidates(root, query, stop, &index)?;
    let found = message_walk(root, query, &tips, Some(n), stop)?;
    let messages: Vec<&str> = found.iter().map(String::as_str).collect();
    ids.extend(messages.iter().copied());
    let last = if messages.len() >= n { messages.last().copied() } else { None };
    let mut merged = Vec::new();
    let complete = last.is_none();
    for id in index.iter().filter(|id| ids.contains(id.as_str())) {
        merged.push(id.clone());
        if last == Some(id.as_str()) {
            break;
        }
    }
    // A last message hit the index lacks cannot bound the list.
    if last.is_some_and(|l| merged.last().is_none_or(|x| x != l)) {
        return Ok((sha_hits(root, query, stop, shas)?, true));
    }
    Ok((merged, complete))
}

/// The ids whose message (and author) match, `rev-list --topo-order` over
/// the index's own tips (`--stdin`), not the live refs: the same revisions
/// the index walks, so both lists agree on order and on what they hold.
fn message_walk(root: &Path, query: &Query, tips: &str, max: Option<usize>, stop: &Stop) -> Result<Vec<String>, String> {
    if tips.is_empty() {
        return Ok(Vec::new());
    }
    let mut args: Vec<String> = vec!["rev-list".into(), "--topo-order".into(), "--stdin".into()];
    args.extend(max.map(|n| format!("--max-count={n}")));
    args.extend(query.filters());
    args.extend(query.after_revs());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    git::git_stream(root, &args, tips.to_owned(), stop, |chunk| out.extend_from_slice(chunk))?;
    Ok(String::from_utf8_lossy(&out).lines().map(|l| l.trim().to_ascii_lowercase()).filter(|l| !l.is_empty()).collect())
}

/// The commits `ids`, in that order (`log --no-walk=unsorted`).
fn log_ids(root: &Path, ids: &[&str], stop: &Stop) -> Result<Vec<Commit>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["log", "--no-walk=unsorted", git::LOG_FORMAT];
    args.extend(ids);
    args.push("--");
    Ok(git::parse_log(&git::git_stoppable(root, &args, stop)?))
}

/// The ids of every commit a branch scope walks, in history order, kept
/// for a sha search (docs/design/search-messages-and-shas.md, section 5):
/// one `rev-list` per branch scope and ref tips, shared by every run that
/// needs it. A build is its own: a newer keystroke does not stop it, and a
/// run waiting on one is simply superseded; a failed build is not kept.
#[derive(Clone, Default)]
pub struct Shas(Arc<Mutex<ShaState>>);

#[derive(Default)]
struct ShaState {
    /// Bumped when the ref tips change: a build of an older one is not kept.
    epoch: u64,
    /// A fingerprint of `tips`.
    key: u64,
    /// The tips the index walks: the snapshot's own, never read live, so an
    /// index is exactly the tips it is keyed by.
    tips: Arc<Tips>,
    slots: HashMap<Branches, Slot>,
}

/// Where the refs the search walks point, and HEAD, as one snapshot read
/// them.
#[derive(Default)]
struct Tips {
    local: Vec<String>,
    remote: Vec<String>,
    tags: Vec<String>,
    head: Option<String>,
}

impl Tips {
    fn of(snapshot: &git::Snapshot) -> Self {
        let ids = |refs: &[git::Ref]| refs.iter().map(|r| r.target.clone()).collect();
        Self { local: ids(&snapshot.local), remote: ids(&snapshot.remote), tags: ids(&snapshot.tags), head: snapshot.head_id.clone() }
    }

    /// The fingerprint: every ref's name and target, and HEAD's id.
    fn key(snapshot: &git::Snapshot) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for r in snapshot.local.iter().chain(&snapshot.remote).chain(&snapshot.tags) {
            (&r.name, &r.target).hash(&mut h);
        }
        snapshot.head_id.hash(&mut h);
        h.finish()
    }

    /// The ids `branches` walks (`Branches::revs`, as ids), one per line.
    fn of_scope(&self, branches: Branches) -> String {
        let groups: &[&[String]] = match branches {
            Branches::All => &[&self.local, &self.remote, &self.tags],
            Branches::Local => &[&self.local, &self.tags],
            Branches::Current => &[],
        };
        let head = self.head.as_slice();
        groups.iter().copied().chain([head]).flatten().fold(String::new(), |mut out, id| {
            out.push_str(id);
            out.push('\n');
            out
        })
    }
}

enum Slot {
    Building(Arc<Build>),
    Ready(Arc<Vec<String>>),
}

#[derive(Default)]
struct Build {
    done: Mutex<Option<Result<Arc<Vec<String>>, String>>>,
    finished: Condvar,
}

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Shas {
    /// The ref tips are now the snapshot's: what was indexed of other tips
    /// is dropped, to be built again when next asked for.
    pub fn retarget(&self, snapshot: &git::Snapshot) {
        let key = Tips::key(snapshot);
        let mut s = locked(&self.0);
        if s.key != key || s.epoch == 0 {
            s.key = key;
            s.tips = Arc::new(Tips::of(snapshot));
            s.epoch += 1;
            s.slots.clear();
        }
    }

    /// The ids `branches` walks: from the index, or built now (one
    /// `rev-list --topo-order`, here on the calling thread) when none is,
    /// or waited for while another caller builds it. The wait ends with
    /// `Stopped.` when `stop` is stopped; the build itself never does.
    ///
    /// # Errors
    ///
    /// git's reason (the build's, not kept), or `Stopped.`.
    pub fn ensure(&self, root: &Path, branches: Branches, stop: &Stop) -> Result<Arc<Vec<String>>, String> {
        self.ensure_at(root, branches, stop).map(|(ids, _)| ids)
    }

    /// [`Shas::ensure`] and the tips it is of (`Tips::of_scope`, one id per
    /// line), for a walk over the same revisions.
    ///
    /// # Errors
    ///
    /// As [`Shas::ensure`].
    pub fn ensure_at(&self, root: &Path, branches: Branches, stop: &Stop) -> Result<(Arc<Vec<String>>, String), String> {
        let (build, epoch, tips) = {
            let mut s = locked(&self.0);
            let (epoch, tips) = (s.epoch, s.tips.clone());
            match s.slots.get(&branches) {
                Some(Slot::Ready(ids)) => return Ok((ids.clone(), tips.of_scope(branches))),
                Some(Slot::Building(b)) => (b.clone(), None, tips),
                None => {
                    let b = Arc::new(Build::default());
                    s.slots.insert(branches, Slot::Building(b.clone()));
                    (b, Some(epoch), tips)
                }
            }
        };
        let Some(epoch) = epoch else {
            let mut done = locked(&build.done);
            loop {
                if let Some(result) = done.clone() {
                    return result.map(|ids| (ids, tips.of_scope(branches)));
                }
                if stop.is_stopped() {
                    return Err("Stopped.".to_owned());
                }
                done = build.finished.wait_timeout(done, Duration::from_millis(20)).unwrap_or_else(std::sync::PoisonError::into_inner).0;
            }
        };
        let result = read_index(root, &tips.of_scope(branches));
        {
            let mut s = locked(&self.0);
            if s.epoch == epoch {
                match &result {
                    Ok(ids) => {
                        s.slots.insert(branches, Slot::Ready(ids.clone()));
                    }
                    Err(_) => {
                        s.slots.remove(&branches);
                    }
                }
            }
        }
        *locked(&build.done) = Some(result.clone());
        build.finished.notify_all();
        result.map(|ids| (ids, tips.of_scope(branches)))
    }
}

/// The ids reachable from `tips` (one per line), in `--topo-order`.
fn read_index(root: &Path, tips: &str) -> Result<Arc<Vec<String>>, String> {
    if tips.is_empty() {
        return Ok(Arc::default());
    }
    let mut out = Vec::new();
    git::git_stream(root, &["rev-list", "--topo-order", "--stdin"], tips.to_owned(), &Stop::default(), |chunk| out.extend_from_slice(chunk))?;
    Ok(Arc::new(String::from_utf8_lossy(&out).lines().map(|l| l.trim().to_ascii_lowercase()).filter(|l| !l.is_empty()).collect()))
}

/// What a row's id column shows for a sha query `needle` in the commit
/// `id`, and the byte range of it to light, or `None` when the id does not
/// hold it. A match that ends within the first seven characters lights
/// them in the short id; one that ends later shows `…` and the six
/// characters ending at the match's end, so the column is seven cells
/// either way.
pub fn id_window(id: &str, needle: &str) -> Option<(String, std::ops::Range<usize>)> {
    let needle = needle.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    let start = id.to_ascii_lowercase().find(&needle)?;
    let end = start + needle.len();
    if end <= 7 {
        return Some((id[..7.min(id.len())].to_owned(), start..end));
    }
    let from = end - 6;
    let ellipsis = "…";
    let shown = format!("{ellipsis}{}", &id[from..end]);
    let lit = ellipsis.len() + start.max(from) - from..shown.len();
    Some((shown, lit))
}

/// A commit that touched a file, and the file's path in it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileCommit {
    pub commit: Commit,
    /// The file's path at this commit.
    pub path: String,
    /// The name it had before, when this commit renamed it.
    pub was: Option<String>,
}

/// The id of FILE HISTORY's work in progress entry: git's all-zero id,
/// which no commit has.
pub const WORK_TREE: &str = "0000000000000000000000000000000000000000";

impl FileCommit {
    /// FILE HISTORY's first entry while `path` is changed in the work
    /// tree: its uncommitted changes.
    pub fn work_in_progress(path: &str) -> Self {
        Self {
            commit: Commit { id: WORK_TREE.to_owned(), summary: "Work in progress".to_owned(), ..Commit::default() },
            path: path.to_owned(),
            was: None,
        }
    }

    /// The work in progress entry, not a commit.
    pub fn is_work_tree(&self) -> bool {
        self.commit.id == WORK_TREE
    }
}

/// A page of the commits that touched a file, and whether more may follow.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FilePage {
    pub commits: Vec<FileCommit>,
    pub more: bool,
}

/// The first `n` commits that touched `path`, newest first, following
/// renames (`git log --follow`, not for a directory), with the path the
/// file had in each. A page more is read from the top with a larger `n`,
/// as the history's are: `--follow` finds a rename only in the commits it
/// shows, so `--skip` would lose the file's older name. The git it runs
/// ends when `stop` is stopped.
///
/// # Errors
///
/// git's reason, or `Stopped.`.
pub fn file_history(root: &Path, path: &str, n: usize, with: Option<&str>, stop: &Stop) -> Result<FilePage, String> {
    let dir = root.join(path).is_dir() || path.ends_with('/');
    let count = format!("--max-count={n}");
    let format = "--format=%x1e%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D";
    let mut args = vec!["log", "--name-status", "-z", "-M", &count, format];
    if !dir {
        args.push("--follow");
    }
    // The commit the view was opened from is walked too, so it is listed
    // even when HEAD's branch does not contain it.
    if let Some(id) = with {
        args.extend([id, "HEAD"]);
    }
    args.extend(["--", path]);
    #[cfg(debug_assertions)]
    if fault::file_history_fails(root) {
        return Err("fatal: a test failed this read".to_owned());
    }
    let out = git::git_stoppable(root, &args, stop)?;
    let commits = parse_file_history(&out, path);
    Ok(FilePage { more: commits.len() >= n, commits })
}

/// [`file_history`]'s output: each record a 0x1e, the commit's fields up
/// to a NUL, then its `--name-status -z` entries.
pub fn parse_file_history(out: &str, path: &str) -> Vec<FileCommit> {
    let mut list = Vec::new();
    // The name the file has going back: a rename's old name from there on.
    let mut current = path.to_owned();
    for record in out.split('\x1e').filter(|r| !r.trim().is_empty()) {
        let (head, files) = record.split_once('\0').unwrap_or((record, ""));
        let Some(commit) = git::parse_log(&format!("{head}\x1e")).into_iter().next() else { continue };
        let files = files.trim_start_matches('\n');
        let mut fields = files.split('\0').filter(|f| !f.is_empty());
        let mut at = None;
        let mut was = None;
        while let Some(status) = fields.next() {
            let code = status.as_bytes().first().copied().unwrap_or(b'M');
            if matches!(code, b'R' | b'C') {
                let from = fields.next().unwrap_or_default().to_owned();
                let to = fields.next().unwrap_or_default().to_owned();
                if at.is_none() {
                    at = Some(to);
                    if code == b'R' {
                        was = Some(from);
                    }
                }
            } else if let Some(p) = fields.next()
                && at.is_none()
            {
                at = Some(p.to_owned());
            }
        }
        let path = at.unwrap_or_else(|| current.clone());
        current = was.clone().unwrap_or_else(|| path.clone());
        list.push(FileCommit { commit, path, was });
    }
    list
}

/// A commit of a blame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlameCommit {
    pub id: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
}

impl BlameCommit {
    /// A line not committed yet (git's all-zero id).
    pub fn uncommitted(&self) -> bool {
        self.id.bytes().all(|b| b == b'0')
    }

    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(7)]
    }
}

/// One line of a blame: its commit (an index into [`Blame::commits`]),
/// its number in the file and its text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlameLine {
    pub commit: usize,
    pub number: usize,
    pub text: String,
    /// The first line of a run (consecutive lines of one commit): the only
    /// one whose gutter names the commit.
    pub first: bool,
    /// The run's last line number (on every line of the run).
    pub run_end: usize,
}

/// A file's blame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blame {
    pub commits: Vec<BlameCommit>,
    pub lines: Vec<BlameLine>,
    pub binary: bool,
}

/// `git blame --porcelain <rev> -- <path>`: each line's commit; the work
/// tree's file when `rev` is `None`. The git it runs ends when `stop` is
/// stopped.
///
/// # Errors
///
/// git's reason, or `Stopped.`.
pub fn blame(root: &Path, rev: Option<&str>, path: &str, stop: &Stop) -> Result<Blame, String> {
    let mut args = vec!["blame", "--porcelain"];
    args.extend(rev);
    args.extend(["--", path]);
    let out = git::git_stoppable(root, &args, stop)?;
    Ok(parse_blame(&out))
}

/// `--porcelain`: a header `<sha> <orig> <final> [<count>]`, the commit's
/// fields the first time it appears, then the line after a tab.
pub fn parse_blame(out: &str) -> Blame {
    let mut blame = Blame::default();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut at: Option<(usize, usize)> = None;
    for line in out.lines() {
        if let Some(text) = line.strip_prefix('\t') {
            if let Some((commit, number)) = at.take() {
                // Binary content: no blame, and nothing more to parse.
                if text.contains('\0') {
                    return Blame { binary: true, ..Blame::default() };
                }
                blame.lines.push(BlameLine { commit, number, text: text.to_owned(), first: false, run_end: number });
            }
            continue;
        }
        let mut words = line.split(' ');
        let first = words.next().unwrap_or_default();
        if first.len() == 40 && first.bytes().all(|b| b.is_ascii_hexdigit()) {
            let number = words.nth(1).and_then(|n| n.parse().ok()).unwrap_or(blame.lines.len() + 1);
            let commit = *index.entry(first.to_owned()).or_insert_with(|| {
                blame.commits.push(BlameCommit { id: first.to_owned(), ..BlameCommit::default() });
                blame.commits.len() - 1
            });
            at = Some((commit, number));
            continue;
        }
        let Some((commit, _)) = at else { continue };
        let value = line.split_once(' ').map_or("", |(_, v)| v);
        let c = &mut blame.commits[commit];
        match first {
            "author" => value.clone_into(&mut c.author),
            "author-time" => c.time = value.parse().unwrap_or(0),
            "summary" => value.clone_into(&mut c.summary),
            _ => {}
        }
    }
    // Runs: a line starts one when its commit differs from the line
    // above, and ends where the line below has another; one pass each way.
    let len = blame.lines.len();
    for i in 0..len {
        blame.lines[i].first = i == 0 || blame.lines[i - 1].commit != blame.lines[i].commit;
    }
    let mut end = 0;
    for i in (0..len).rev() {
        if i + 1 == len || blame.lines[i + 1].commit != blame.lines[i].commit {
            end = blame.lines[i].number;
        }
        blame.lines[i].run_end = end;
    }
    blame
}

/// A blame line's age: `now`, `5m`, `3h`, `2d`, `3w`, `4mo`, `2y`.
pub fn age(now: i64, time: i64) -> String {
    let secs = (now - time).max(0);
    match secs {
        s if s < 60 => "now".to_owned(),
        s if s < 3_600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3_600),
        s if s < 7 * 86_400 => format!("{}d", s / 86_400),
        s if s < 30 * 86_400 => format!("{}w", s / (7 * 86_400)),
        s if s < 365 * 86_400 => format!("{}mo", s / (30 * 86_400)),
        s => format!("{}y", s / (365 * 86_400)),
    }
}

/// The age in words, as screen readers hear a blame run's.
pub fn age_spoken(now: i64, time: i64) -> String {
    let secs = (now - time).max(0);
    let plural = |n: i64, unit: &str| if n == 1 { format!("1 {unit} ago") } else { format!("{n} {unit}s ago") };
    match secs {
        s if s < 60 => "just now".to_owned(),
        s if s < 3_600 => plural(s / 60, "minute"),
        s if s < 86_400 => plural(s / 3_600, "hour"),
        s if s < 7 * 86_400 => plural(s / 86_400, "day"),
        s if s < 30 * 86_400 => plural(s / (7 * 86_400), "week"),
        s if s < 365 * 86_400 => plural(s / (30 * 86_400), "month"),
        s => plural(s / (365 * 86_400), "year"),
    }
}

/// The first place `needle` occurs in `text`, ignoring case, as the
/// bytes of `text`: what a Message search lights in a summary.
pub fn first_match(text: &str, needle: &str) -> Option<std::ops::Range<usize>> {
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let needle: Vec<char> = needle.trim().chars().map(fold).collect();
    if needle.is_empty() {
        return None;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    (0..chars.len()).find_map(|i| {
        let ok = chars.len() - i >= needle.len() && needle.iter().enumerate().all(|(k, n)| fold(chars[i + k].1) == *n);
        ok.then(|| {
            let end = chars.get(i + needle.len()).map_or(text.len(), |(b, _)| *b);
            chars[i].0..end
        })
    })
}

/// Whether `path` has never been committed (an untracked or newly added
/// file): it has no history and no blame.
pub fn never_committed(change: Option<git::Change>) -> bool {
    matches!(change, Some(git::Change::Untracked | git::Change::Added))
}

/// The change the work tree shows for `path`, if any (`unstaged` first).
pub fn change_of(staged: &[FileChange], unstaged: &[FileChange], path: &str) -> Option<git::Change> {
    unstaged.iter().chain(staged).find(|f| f.path == path).map(|f| f.change)
}

/// How `path` is changed in the work tree, in a line for the Commit pane's
/// work in progress: `Modified · not staged`, `Added · staged`,
/// `Deleted · partly staged` (git's word for the change, then where it is).
/// `None` for an unchanged file.
pub fn wip_line(staged: &[FileChange], unstaged: &[FileChange], path: &str) -> Option<String> {
    let change = change_of(staged, unstaged, path)?;
    let word = match change {
        git::Change::Added | git::Change::Untracked => "Added",
        git::Change::Deleted => "Deleted",
        git::Change::Renamed => "Renamed",
        git::Change::Conflicted => "Conflicted",
        git::Change::Modified => "Modified",
    };
    let (in_staged, in_unstaged) = (staged.iter().any(|f| f.path == path), unstaged.iter().any(|f| f.path == path));
    let state = match (in_staged, in_unstaged) {
        (true, true) => "partly staged",
        (true, false) => "staged",
        _ => "not staged",
    };
    Some(format!("{word} · {state}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_in_progress_line_says_how_the_file_is_changed() {
        let f = |path: &str, change| FileChange { path: path.to_owned(), change };
        let m = git::Change::Modified;
        assert_eq!(wip_line(&[], &[f("a", m)], "a").as_deref(), Some("Modified · not staged"));
        assert_eq!(wip_line(&[f("a", git::Change::Added)], &[], "a").as_deref(), Some("Added · staged"));
        assert_eq!(wip_line(&[f("a", m)], &[f("a", m)], "a").as_deref(), Some("Modified · partly staged"));
        assert_eq!(wip_line(&[], &[f("a", git::Change::Deleted)], "a").as_deref(), Some("Deleted · not staged"));
        assert_eq!(wip_line(&[], &[f("b", m)], "a"), None);
    }

    #[test]
    fn message_author_and_path_queries_never_become_options() {
        let q = Query { text: "--all".into(), ..Query::default() };
        let args = q.args();
        assert!(args.contains(&"--grep=--all".to_owned()), "{args:?}");
        assert!(args.contains(&"--fixed-strings".to_owned()));
        assert!(args.contains(&"--regexp-ignore-case".to_owned()));
        assert!(!args.contains(&"--all".to_owned()));
        let q = Query { scope: Scope::Author, text: "Ben".into(), branches: Branches::Current, author: None };
        assert_eq!(q.args(), ["--regexp-ignore-case", "--fixed-strings", "--author=Ben", "HEAD", "--"]);
        let q = Query { scope: Scope::Path, text: "-rf".into(), ..Query::default() };
        let args = q.args();
        assert_eq!(args.last().map(String::as_str), Some(":(literal,icase)-rf"));
        assert_eq!(args[args.len() - 2], "--");
        let q = Query { branches: Branches::Local, ..Query::default() };
        assert_eq!(q.args(), ["--branches", "--tags", "HEAD", "--"]);
    }

    #[test]
    fn an_author_by_email_matches_the_email_and_shows_the_name() {
        let author = Author::by_email("Ann Lee", "ann@example.com");
        let q = Query { author: Some(author), ..Query::default() };
        assert_eq!(
            q.args(),
            ["--regexp-ignore-case", "--fixed-strings", "--author=<ann@example.com>", "--branches", "--remotes", "--tags", "HEAD", "--"]
        );
        assert_eq!(q.nothing(), format!("No commits by Ann Lee {}.", Branches::All.where_()));
    }

    #[test]
    fn limited_active_and_invalid() {
        assert!(!Query::default().active());
        assert!(Query { branches: Branches::Current, ..Query::default() }.active());
        assert!(!Query { branches: Branches::Current, ..Query::default() }.limited());
        assert!(Query { author: Some(Author::named("A")), ..Query::default() }.limited());
        assert_eq!(Query { scope: Scope::Sha, text: "xyz".into(), ..Query::default() }.invalid(), Some(SHA_HINT));
        assert_eq!(Query { scope: Scope::Sha, text: "abcd".into(), ..Query::default() }.invalid(), None);
        assert_eq!(Query { scope: Scope::Sha, text: String::new(), ..Query::default() }.invalid(), None);
    }

    #[test]
    fn the_empty_hint_names_the_query_and_scope() {
        let q = Query { text: "cache".into(), branches: Branches::Current, ..Query::default() };
        assert_eq!(q.nothing(), "Nothing in messages matches “cache” on the current branch.");
        let long = Query { text: "x".repeat(50), ..Query::default() };
        assert!(long.nothing().contains(&format!("{}…", "x".repeat(40))));
    }

    #[test]
    fn what_counts_as_a_sha_query() {
        let q = |scope, text: &str| Query { scope, text: text.into(), ..Query::default() };
        assert!(!q(Scope::Message, "cafe").sha_query(), "4 hex characters are a word in the default scope");
        assert!(q(Scope::Message, "cafe1").sha_query());
        assert!(q(Scope::Message, " ADDED ").sha_query());
        assert!(!q(Scope::Message, "cache").sha_query());
        assert!(!q(Scope::Message, &"a".repeat(41)).sha_query());
        assert!(q(Scope::Sha, "cafe").sha_query());
        assert!(!q(Scope::Sha, "abc").sha_query());
        assert!(!q(Scope::Author, "added").sha_query());
        assert!(!q(Scope::Path, "added").sha_query());
    }

    #[test]
    fn the_empty_hint_of_a_sha_query_says_shas() {
        let q = Query { text: "0123456789abcdef".into(), ..Query::default() };
        assert_eq!(q.nothing(), "Nothing in messages or shas matches “0123456789abcdef” on any branch.");
        let q = Query { scope: Scope::Sha, text: "abcd".into(), branches: Branches::Current, ..Query::default() };
        assert_eq!(q.nothing(), "No sha contains “abcd” on the current branch.");
    }

    #[test]
    fn the_id_column_shows_the_match_in_seven_cells() {
        let id = "0123456789abcdef0123456789abcdef01234567";
        // Within the first seven: the short id, the match lit.
        assert_eq!(id_window(id, "0123456"), Some(("0123456".to_owned(), 0..7)));
        assert_eq!(id_window(id, "234"), Some(("0123456".to_owned(), 2..5)));
        // Past it: `…` and the six characters ending at the match's end.
        let (shown, lit) = id_window(id, "ABCDEF0").unwrap();
        assert_eq!(shown, "…bcdef0");
        assert_eq!(&shown[lit], "bcdef0");
        let (shown, lit) = id_window(id, "def0").unwrap();
        assert_eq!(shown, "…bcdef0");
        assert_eq!(&shown[lit], "def0");
        // A long query lights all six.
        let (shown, lit) = id_window(id, "456789abcdef01").unwrap();
        assert_eq!(shown, "…cdef01");
        assert_eq!(&shown[lit], "cdef01");
        assert_eq!(id_window(id, "ffff"), None);
        assert_eq!(id_window(id, ""), None);
    }

    /// The message walk and the index walk list the same commits in the same
    /// order, though `refs/remotes/origin/HEAD` (a symref the snapshot
    /// leaves out) would start the live walk at `origin/main` first.
    #[test]
    fn a_first_page_of_message_hits_is_the_start_of_the_whole_list() {
        let dir = std::env::temp_dir().join(format!("githago-find-tied-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .env("GIT_COMMITTER_DATE", "2024-01-01T00:00:00Z")
                .env("GIT_AUTHOR_DATE", "2024-01-01T00:00:00Z")
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "Ann"]);
        git(&["config", "user.email", "ann@e"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "base"]);
        let base = git(&["rev-parse", "HEAD"]);
        for branch in ["aaa", "main"] {
            git(&["checkout", "--quiet", "--detach", &base]);
            for n in 1..=2 {
                git(&["commit", "--quiet", "--allow-empty", "-m", &format!("decaf {branch} {n}")]);
            }
            let tip = git(&["rev-parse", "HEAD"]);
            git(&["update-ref", &format!("refs/remotes/origin/{branch}"), &tip]);
        }
        git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
        git(&["checkout", "--quiet", "--detach", &base]);
        git(&["branch", "-D", "main"]);
        let (stop, shas) = (Stop::default(), Shas::default());
        shas.retarget(&git::Snapshot::load(&dir).unwrap());
        let q = Query { text: "decaf".into(), ..Query::default() };
        let all = sha_ids(&dir, &q, &stop, &shas).unwrap();
        assert_eq!(all.len(), 4, "{all:?}");
        let first = search(&dir, &q, 0, 2, &stop, &shas, None).unwrap();
        let shown: Vec<&str> = first.commits.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(shown, all[..2].iter().map(String::as_str).collect::<Vec<_>>());
        assert!(first.more);
        let again = search(&dir, &q, 2, 2, &stop, &shas, Some(&all)).unwrap();
        let rest: Vec<&str> = again.commits.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(rest, all[2..].iter().map(String::as_str).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sha_query_finds_ids_by_any_part_and_messages_in_one_list() {
        let dir = std::env::temp_dir().join(format!("githago-find-sha-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "Ann"]);
        git(&["config", "user.email", "ann@e"]);
        for (n, message) in ["one", "added a file", "three", "four"].iter().enumerate() {
            std::fs::write(dir.join("f.txt"), format!("{n}\n")).unwrap();
            git(&["add", "."]);
            git(&["commit", "--quiet", "-m", message]);
        }
        let ids: Vec<String> = git(&["rev-list", "--topo-order", "HEAD"]).lines().map(str::to_owned).collect();
        let (stop, shas) = (Stop::default(), Shas::default());
        shas.retarget(&git::Snapshot::load(&dir).unwrap());
        let find = |scope, text: &str, skip, n, known: Option<&Arc<Vec<String>>>| {
            let q = Query { scope, text: text.into(), ..Query::default() };
            search(&dir, &q, skip, n, &stop, &shas, known).unwrap()
        };
        // From the middle of an id, in any case.
        let middle = ids[2][15..22].to_ascii_uppercase();
        let page = find(Scope::Message, &middle, 0, 10, None);
        assert_eq!(page.commits.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [ids[2].as_str()]);
        assert_eq!(page.total, Some(1));
        let page = find(Scope::Sha, &ids[1][10..16], 0, 10, None);
        assert_eq!(page.commits.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [ids[1].as_str()]);
        // A hex word lists its message hit.
        let word_page = find(Scope::Message, "added", 0, 10, None);
        assert_eq!(word_page.commits.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), ["added a file"]);

        // The process budget: the index is built once; a run then starts at
        // most three git processes, and a next page runs no search.
        let before = crate::git::probe::runs_in(&dir);
        let again = find(Scope::Message, &ids[3][20..26], 0, 1, None);
        let runs = crate::git::probe::runs_in(&dir) - before;
        assert!(runs <= 3, "{runs} git processes");
        assert_eq!(again.commits.len(), 1);
        let before = crate::git::probe::runs_in(&dir);
        let paged = find(Scope::Message, &ids[3][20..26], 1, 1, again.ids.as_ref());
        assert_eq!(crate::git::probe::runs_in(&dir) - before, 0, "no log for an empty page");
        assert!(paged.commits.is_empty() && !paged.more);

        // More message hits than a page: the first page is final but not
        // the list, which `sha_ids` reads whole; new commits retarget.
        for message in ["added again", "added more"] {
            std::fs::write(dir.join("f.txt"), message).unwrap();
            git(&["add", "."]);
            git(&["commit", "--quiet", "-m", message]);
        }
        shas.retarget(&git::Snapshot::load(&dir).unwrap());
        let first = find(Scope::Message, "added", 0, 2, None);
        assert_eq!(first.commits.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), ["added more", "added again"]);
        assert!(first.more && first.ids.is_none() && first.total.is_none());
        let q = Query { text: "added".into(), ..Query::default() };
        let all = sha_ids(&dir, &q, &stop, &shas).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[..2], first.commits.iter().map(|c| c.id.clone()).collect::<Vec<_>>()[..]);
        let rest = find(Scope::Message, "added", 2, 2, Some(&all));
        assert_eq!(rest.commits.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), ["added a file"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_index_follows_head_even_past_the_listed_rows() {
        let dir = std::env::temp_dir().join(format!("githago-find-head-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "Ann"]);
        git(&["config", "user.email", "ann@e"]);
        let commit = |m: &str| {
            std::fs::write(dir.join("f.txt"), m).unwrap();
            git(&["add", "."]);
            git(&["commit", "--quiet", "-m", m]);
            git(&["rev-parse", "HEAD"])
        };
        let a = commit("a");
        git(&["switch", "--quiet", "-c", "b"]);
        let b = commit("b");
        git(&["switch", "--quiet", "main"]);
        for n in 0..4 {
            commit(&format!("newer {n}"));
        }
        let shas = Shas::default();
        let index = |branch: &str| {
            git(&["switch", "--quiet", branch]);
            // Only the newest row is listed: neither tip is among the rows.
            shas.retarget(&git::Snapshot::load_upto(&dir, 1).unwrap());
            shas.ensure(&dir, Branches::Current, &Stop::default()).unwrap()
        };
        let main = index("main");
        assert_eq!(main.len(), 5);
        assert!(!main.contains(&b));
        let on_b = index("b");
        assert_eq!(on_b.first(), Some(&b));
        assert!(on_b.contains(&a));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_history_follows_a_rename() {
        let out = "\x1eb4\x1fc3\x1fT\x1ft@e\x1f4\x1ffour\x1f\0\nM\0new.txt\0\
                   \x1ec3\x1fb2\x1fT\x1ft@e\x1f3\x1fthree\x1f\0\nR100\0old.txt\0new.txt\0\
                   \x1eb2\x1fa1\x1fT\x1ft@e\x1f2\x1ftwo\x1f\0\nM\0old.txt\0\
                   \x1ea1\x1f\x1fT\x1ft@e\x1f1\x1fone\x1f\0\nA\0old.txt\0";
        let list = parse_file_history(out, "new.txt");
        let got: Vec<(&str, &str, Option<&str>)> =
            list.iter().map(|f| (f.commit.summary.as_str(), f.path.as_str(), f.was.as_deref())).collect();
        assert_eq!(
            got,
            [("four", "new.txt", None), ("three", "new.txt", Some("old.txt")), ("two", "old.txt", None), ("one", "old.txt", None)]
        );
        assert_eq!(list[2].commit.parents, ["a1"]);
    }

    #[test]
    fn blame_lines_runs_and_commits() {
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let out = format!(
            "{a} 1 1 2\nauthor Ann\nauthor-time 100\nsummary First\nfilename f\n\tone\n{a} 2 2\n\ttwo\n\
             {b} 3 3 1\nauthor Bo\nauthor-time 200\nsummary Second\nfilename f\n\tthree\n{a} 4 4 1\n\tfour\n"
        );
        let blame = parse_blame(&out);
        assert_eq!(blame.commits.len(), 2);
        assert_eq!(blame.commits[1].author, "Bo");
        assert_eq!(blame.commits[1].summary, "Second");
        let lines: Vec<(usize, usize, &str, bool, usize)> =
            blame.lines.iter().map(|l| (l.commit, l.number, l.text.as_str(), l.first, l.run_end)).collect();
        assert_eq!(lines, [(0, 1, "one", true, 2), (0, 2, "two", false, 2), (1, 3, "three", true, 3), (0, 4, "four", true, 4)]);
        assert!(!blame.binary);
    }

    #[test]
    fn file_history_pages_follow_a_rename() {
        let dir = std::env::temp_dir().join(format!("githago-find-pages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "T"]);
        git(&["config", "user.email", "t@e"]);
        std::fs::write(dir.join("old.txt"), "a\nb\nc\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "--quiet", "-m", "one"]);
        std::fs::write(dir.join("old.txt"), "a\nb\nC\n").unwrap();
        git(&["commit", "--quiet", "-am", "two"]);
        git(&["mv", "old.txt", "new.txt"]);
        git(&["commit", "--quiet", "-m", "three"]);
        std::fs::write(dir.join("new.txt"), "a\nB\nC\n").unwrap();
        git(&["commit", "--quiet", "-am", "four"]);
        let stop = Stop::default();
        let whole = file_history(&dir, "new.txt", 100, None, &stop).unwrap();
        assert!(!whole.more);
        // Pages of one, each read from the top a page longer.
        let mut paged: Vec<FileCommit> = Vec::new();
        loop {
            let page = file_history(&dir, "new.txt", paged.len() + 1, None, &stop).unwrap();
            assert_eq!(page.commits[..paged.len()], paged[..], "a page keeps the rows before it");
            paged = page.commits;
            if !page.more {
                break;
            }
        }
        assert_eq!(paged, whole.commits);
        let paths: Vec<&str> = paged.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["new.txt", "new.txt", "old.txt", "old.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_history_from_a_commit_off_head_lists_it() {
        let dir = std::env::temp_dir().join(format!("githago-find-with-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "T"]);
        git(&["config", "user.email", "t@e"]);
        std::fs::write(dir.join("f.txt"), "a\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "--quiet", "-m", "one"]);
        git(&["checkout", "--quiet", "-b", "other"]);
        std::fs::write(dir.join("f.txt"), "a\nb\n").unwrap();
        git(&["commit", "--quiet", "-am", "on other"]);
        let other = git(&["rev-parse", "HEAD"]);
        git(&["checkout", "--quiet", "main"]);
        let stop = Stop::default();
        let from_head = file_history(&dir, "f.txt", 100, None, &stop).unwrap();
        assert!(from_head.commits.iter().all(|f| f.commit.id != other), "HEAD's own log does not reach it");
        let with = file_history(&dir, "f.txt", 100, Some(&other), &stop).unwrap();
        assert_eq!(with.commits.first().map(|f| f.commit.id.as_str()), Some(other.as_str()));
        assert_eq!(with.commits.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_run_ends_on_its_last_line_and_binary_stops() {
        let a = "a".repeat(40);
        let mut out = format!("{a} 1 1 5000\nauthor Ann\nauthor-time 100\nsummary First\nfilename f\n\tline\n");
        for n in 2..=5000 {
            let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{a} {n} {n}\n\tline\n"));
        }
        let blame = parse_blame(&out);
        assert_eq!(blame.lines.len(), 5000);
        assert!(blame.lines.iter().all(|l| l.run_end == 5000));
        assert!(blame.lines[0].first && !blame.lines[1].first);
        let binary = parse_blame(&format!("{a} 1 1 1\nauthor Ann\nfilename f\n\tP\0NG\n{a} 2 2\n\tmore\n"));
        assert!(binary.binary);
        assert_eq!(binary.lines.len(), 0);
    }

    #[test]
    fn the_first_match_ignores_case() {
        assert_eq!(first_match("Fix the Cache", "cache"), Some(8..13));
        assert_eq!(first_match("Fix", "x"), Some(2..3));
        assert_eq!(first_match("Fix", ""), None);
        assert_eq!(first_match("Fix", "fixes"), None);
    }

    #[test]
    fn ages() {
        let now = 1_000_000_000;
        assert_eq!(age(now, now - 10), "now");
        assert_eq!(age(now, now - 300), "5m");
        assert_eq!(age(now, now - 3 * 3_600), "3h");
        assert_eq!(age(now, now - 2 * 86_400), "2d");
        assert_eq!(age(now, now - 21 * 86_400), "3w");
        assert_eq!(age(now, now - 120 * 86_400), "4mo");
        assert_eq!(age(now, now - 800 * 86_400), "2y");
        assert_eq!(age_spoken(now, now - 3 * 86_400), "3 days ago");
    }
}

/// Debug builds only, for tests: makes a read of a file's history fail, as
/// git can (`tests/file_history_reread.rs`). Release builds have no such
/// hook.
#[cfg(debug_assertions)]
pub mod fault {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// The repository whose reads fail, how many reads pass first, and
    /// how many then fail.
    static PLAN: Mutex<Option<(PathBuf, usize, usize)>> = Mutex::new(None);

    fn same(a: &Path, b: &Path) -> bool {
        let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
        canon(a) == canon(b)
    }

    /// In `root`, `fail` reads of a file's history fail after `pass` more
    /// have read it.
    pub fn fail_file_history(root: &Path, pass: usize, fail: usize) {
        *PLAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((root.to_owned(), pass, fail));
    }

    /// Whether this read in `root` is one to fail (counting it).
    pub(crate) fn file_history_fails(root: &Path) -> bool {
        let mut plan = PLAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((dir, pass, fail)) = plan.as_mut() else { return false };
        if !same(dir, root) {
            return false;
        }
        if *pass > 0 {
            *pass -= 1;
            return false;
        }
        if *fail > 0 {
            *fail -= 1;
            return true;
        }
        false
    }
}
