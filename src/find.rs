//! Finding commits and lines (docs/design/finding-things.md, sections 5
//! and 9; docs/design/search-highlight.md): the history search's walks, a file's history
//! following renames, and its blame. Plain Rust with no nsh in it: the
//! store runs these off the engine thread.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::git::{self, Commit, FileChange, Stop};

pub use crate::git::Solo;

/// What an id index walks: the history's own set (every branch, remote
/// branch and tag, and HEAD), or the one branch it is soloed to (its full
/// ref, docs/design/branch-solo.md), so an index position is a history
/// position (docs/design/search-highlight.md, section 5). It keys the
/// index's slot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum Branches {
    #[default]
    All,
    Solo(String),
}

impl Branches {
    /// What the history `snapshot` lists walks.
    pub fn of(snapshot: &git::Snapshot) -> Self {
        snapshot.solo.as_ref().map_or(Branches::All, |s| Branches::Solo(s.rev()))
    }
}

/// One search: the field's text, found in messages, ids, authors and paths
/// at once, over the history's revisions (`branches`: the soloed branch's
/// alone while one is).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub text: String,
    pub branches: Branches,
}

/// The branches a commit's menu offers to solo (docs/design/branch-solo.md,
/// section 3). The branches at the commit come first, all of them: HEAD's
/// branch, the other local ones, then the remote ones. A commit no branch
/// is at offers one, from `containing` (the branches whose tip reaches it,
/// local and remote, in ref order): HEAD's branch when it holds the
/// commit, else the first local one, else the first remote one. None: the
/// commit is on no branch.
pub fn solo_candidates(
    id: &str,
    head: Option<&str>,
    local: &[git::Ref],
    remote: &[git::Ref],
    containing: Option<&(Vec<String>, Vec<String>)>,
) -> Vec<Solo> {
    let is_head = |name: &str| head == Some(name);
    let mut at: Vec<Solo> = local.iter().filter(|r| r.target == id && is_head(&r.name)).map(|r| Solo::local(&r.name)).collect();
    at.extend(local.iter().filter(|r| r.target == id && !is_head(&r.name)).map(|r| Solo::local(&r.name)));
    at.extend(remote.iter().filter(|r| r.target == id).map(|r| Solo::remote(&r.name)));
    if !at.is_empty() {
        return at;
    }
    let Some((local, remote)) = containing else { return Vec::new() };
    let pick = local.iter().find(|n| is_head(n)).or_else(|| local.first()).map(Solo::local).or_else(|| remote.first().map(Solo::remote));
    pick.into_iter().collect()
}

/// The local and remote branches whose tip reaches `id`
/// (`for-each-ref --contains`), by name, in ref order.
///
/// # Errors
///
/// git's reason.
pub fn branches_containing(root: &Path, id: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let out = git::git_stoppable(
        root,
        &["for-each-ref", "--contains", id, "--format=%(refname)", "refs/heads", "refs/remotes"],
        &Stop::default(),
    )?;
    Ok(parse_containing(&out))
}

fn parse_containing(out: &str) -> (Vec<String>, Vec<String>) {
    let (mut local, mut remote) = (Vec::new(), Vec::new());
    for line in out.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("refs/heads/") {
            local.push(name.to_owned());
        } else if let Some(name) = line.strip_prefix("refs/remotes/")
            && !name.ends_with("/HEAD")
        {
            remote.push(name.to_owned());
        }
    }
    (local, remote)
}

/// The fewest hex digits that also look for the text in ids: 4-digit hex
/// words (`cafe`, `face`) match 15 to 19 ids by chance on a large history.
pub const SHA_MIN: usize = 5;

/// Hex digits in a full commit id.
const FULL_ID: usize = 40;

impl Query {
    /// The text, trimmed.
    pub fn text(&self) -> &str {
        self.text.trim()
    }

    /// There is something to look for.
    pub fn has_text(&self) -> bool {
        !self.text().is_empty()
    }

    /// The query looks for part of a commit id too: 5 to 40 hex digits.
    pub fn sha_query(&self) -> bool {
        self.text().len() >= SHA_MIN && crate::palette::is_sha(self.text())
    }

    /// The query is a whole commit id (40 hex digits).
    pub fn full_id(&self) -> bool {
        self.text().len() == FULL_ID && crate::palette::is_sha(self.text())
    }

    /// The text walks' arguments over the index's tips (`--stdin`): each
    /// filter in its `=` form or after `--`, so the text is never read as
    /// an option.
    fn walk_args(&self, half: Half) -> Vec<String> {
        let text = self.text();
        let mut args: Vec<String> =
            ["rev-list", "--topo-order", "--stdin", "--regexp-ignore-case", "--fixed-strings"].map(str::to_owned).into();
        match half {
            Half::Message => {
                args.push(format!("--grep={text}"));
                args.push("--".to_owned());
            }
            Half::Author => {
                args.push(format!("--author={text}"));
                args.push("--".to_owned());
            }
            Half::Path => {
                args.push("--".to_owned());
                args.push(format!(":(literal,icase){text}"));
            }
        }
        args
    }
}

/// Whether a path walk may find anything for `text`: a literal pathspec
/// matches whole path components, so a short text without a slash only
/// finds a file or folder of exactly that name, which is rare enough not
/// to hold the first ids back for.
fn path_walk_can_match(text: &str) -> bool {
    text.chars().count() > 2 || text.contains('/')
}

/// Ids a new search lands first, before its walks have all ended (about 40
/// rows are in view; the rest follows with the whole list).
pub const FIRST_IDS: usize = 200;

/// The halves of a text search that run `rev-list` over the index's tips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    /// The summary or body holds the text (`--grep`).
    Message,
    /// The author's `Name <email>` holds it (`--author`).
    Author,
    /// The commits that changed the path, from the repository root.
    Path,
}

/// One half's ids as they are read.
#[derive(Default)]
struct Stream {
    ids: Vec<String>,
    done: bool,
    /// Why it failed (git's first words). A path half that fails is an empty
    /// one: `../x` is not a path in the repository.
    failed: Option<String>,
    /// Its ids come in the index's own order, so what it has read bounds
    /// the final part of the list (the path walk's order under history
    /// simplification is not promised to be).
    ordered: bool,
}

#[derive(Default)]
struct Walks {
    streams: Vec<Stream>,
    /// Bumped when any stream changes.
    version: u64,
}

struct Shared {
    walks: Mutex<Walks>,
    changed: Condvar,
}

/// A text search under way (docs/design/search-without-scopes.md, section
/// 5): the commits whose message, author or path hold the text (one
/// `rev-list` each over the index's tips, run side by side on threads of
/// their own) and whose id does (the in-memory index), merged in the
/// index's history order, each once. The first page is read as soon as the
/// merged list is final that far; the rest of the walks go on to the end
/// and give the whole list ([`Hits::all`]) with no second walk.
#[derive(Clone)]
pub struct Hits {
    shared: Arc<Shared>,
    index: Arc<Vec<String>>,
    stop: Stop,
}

impl Hits {
    /// Starts the walks. A whole commit id the index holds is that commit
    /// alone, at once: no walk runs.
    ///
    /// # Errors
    ///
    /// git's reason (the index's), or `Stopped.`.
    pub fn begin(root: &Path, query: &Query, stop: &Stop, shas: &Shas) -> Result<Hits, String> {
        let (index, tips) = shas.ensure_at(root, query.branches.clone(), stop)?;
        let shared = Arc::new(Shared { walks: Mutex::new(Walks::default()), changed: Condvar::new() });
        let hits = Hits { shared, index: index.clone(), stop: stop.clone() };
        let stream = |ids: Vec<String>, done: bool, ordered: bool| Stream { ids, done, failed: None, ordered };
        let exact = query.full_id() && index.iter().any(|id| *id == query.text().to_ascii_lowercase());
        // The id half: the index's ids that hold the text, no process.
        let sha_ids: Vec<String> = if query.sha_query() {
            let needle = query.text().to_ascii_lowercase();
            index.iter().filter(|id| id.contains(&needle)).cloned().collect()
        } else {
            Vec::new()
        };
        let mut walks = if exact || tips.is_empty() { Vec::new() } else { vec![Half::Message, Half::Author, Half::Path] };
        // A literal pathspec matches whole path components, so one or two
        // characters only find a file or folder of that exact name; the walk
        // is slow (~120 ms on 17k commits) and would hold the first ids.
        if !path_walk_can_match(query.text()) {
            walks.retain(|h| *h != Half::Path);
        }
        {
            let mut w = locked(&hits.shared.walks);
            w.streams.push(stream(sha_ids, true, false));
            for half in &walks {
                w.streams.push(stream(Vec::new(), false, *half != Half::Path));
            }
        }
        for (i, half) in walks.into_iter().enumerate() {
            // Each git under a stop of its own: one stop holds one process group.
            let (h, root, query, stop, tips) = (hits.clone(), root.to_owned(), query.clone(), stop.child(), tips.clone());
            std::thread::spawn(move || h.walk(i + 1, half, &root, &query, &tips, &stop));
        }
        Ok(hits)
    }

    /// One walk, its ids appended as they are read.
    fn walk(&self, at: usize, half: Half, root: &Path, query: &Query, tips: &str, stop: &Stop) {
        let args = query.walk_args(half);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut lines = LineBuf::default();
        let result = git::git_stream(root, &args, tips.to_owned(), stop, |chunk| {
            let mut found = Vec::new();
            lines.push(chunk, |line| {
                if !line.trim().is_empty() {
                    found.push(line.trim().to_ascii_lowercase());
                }
            });
            if !found.is_empty() {
                let mut w = locked(&self.shared.walks);
                w.streams[at].ids.append(&mut found);
                w.version += 1;
                self.shared.changed.notify_all();
            }
        });
        let mut w = locked(&self.shared.walks);
        let s = &mut w.streams[at];
        s.done = true;
        if let Err(e) = result
            && (half != Half::Path || stop.is_stopped())
        {
            s.failed = Some(e);
        }
        w.version += 1;
        self.shared.changed.notify_all();
    }

    /// The start of the merged list, in history order, that no walk still
    /// running can add to, and whether it is the whole list. Waits until
    /// that part holds `rows` ids or every walk ended.
    ///
    /// # Errors
    ///
    /// A walk's failure (not the path's), or `Stopped.`.
    pub fn first(&self, rows: usize) -> Result<(Vec<String>, bool), String> {
        let rows = rows.max(1);
        let mut w = locked(&self.shared.walks);
        let mut seen = u64::MAX;
        loop {
            if self.stop.is_stopped() {
                return Err("Stopped.".to_owned());
            }
            if let Some(e) = w.streams.iter().find_map(|s| s.failed.clone()) {
                return Err(e);
            }
            if w.version != seen {
                seen = w.version;
                let (ids, complete) = self.merged(&w, Some(rows));
                if complete || ids.len() >= rows {
                    return Ok((ids, complete));
                }
            }
            w = self.shared.changed.wait_timeout(w, Duration::from_millis(20)).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
    }

    /// The whole merged list, once every walk has ended.
    ///
    /// # Errors
    ///
    /// A walk's failure (not the path's), or `Stopped.`.
    pub fn all(&self) -> Result<Arc<Vec<String>>, String> {
        let mut w = locked(&self.shared.walks);
        loop {
            if self.stop.is_stopped() {
                return Err("Stopped.".to_owned());
            }
            if let Some(e) = w.streams.iter().find_map(|s| s.failed.clone()) {
                return Err(e);
            }
            if w.streams.iter().all(|s| s.done) {
                return Ok(Arc::new(self.merged(&w, None).0));
            }
            w = self.shared.changed.wait_timeout(w, Duration::from_millis(20)).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
    }

    /// The merged list in the index's order, cut where a running walk has
    /// read to: past the earliest of those nothing is final. `wanted` stops
    /// it early once that many ids are in. The list is whole when every
    /// walk has ended.
    fn merged(&self, w: &Walks, wanted: Option<usize>) -> (Vec<String>, bool) {
        let complete = w.streams.iter().all(|s| s.done);
        let hits: HashSet<&str> = w.streams.iter().flat_map(|s| s.ids.iter().map(String::as_str)).collect();
        // Where the running walks have read to; one that has read nothing
        // (or is not in the index's order) final nothing.
        let mut bounds: HashSet<&str> = HashSet::new();
        if !complete {
            for s in w.streams.iter().filter(|s| !s.done) {
                match s.ids.last() {
                    Some(last) if s.ordered => {
                        bounds.insert(last.as_str());
                    }
                    _ => return (Vec::new(), false),
                }
            }
        }
        let mut out = Vec::new();
        for id in self.index.iter() {
            if hits.contains(id.as_str()) {
                out.push(id.clone());
                if !complete && wanted.is_some_and(|n| out.len() >= n) {
                    return (out, false);
                }
            }
            if bounds.contains(id.as_str()) {
                return (out, false);
            }
        }
        // A bound the index lacks cannot cut the list.
        if complete { (out, true) } else { (Vec::new(), false) }
    }
}

/// Lines out of chunks that end anywhere.
#[derive(Default)]
struct LineBuf(Vec<u8>);

impl LineBuf {
    fn push(&mut self, chunk: &[u8], mut line: impl FnMut(&str)) {
        self.0.extend_from_slice(chunk);
        while let Some(end) = self.0.iter().position(|b| *b == b'\n') {
            let rest = self.0.split_off(end + 1);
            line(&String::from_utf8_lossy(&self.0[..end]));
            self.0 = rest;
        }
    }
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

    /// The ids `branches` walks (`Branches::revs`, as ids; a soloed
    /// branch's ref), one per line.
    fn of_scope(&self, branches: &Branches) -> String {
        let groups: &[&[String]] = match branches {
            Branches::All => &[&self.local, &self.remote, &self.tags],
            Branches::Solo(rev) => return format!("{rev}\n"),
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
                Some(Slot::Ready(ids)) => return Ok((ids.clone(), tips.of_scope(&branches))),
                Some(Slot::Building(b)) => (b.clone(), None, tips),
                None => {
                    let b = Arc::new(Build::default());
                    s.slots.insert(branches.clone(), Slot::Building(b.clone()));
                    (b, Some(epoch), tips)
                }
            }
        };
        let Some(epoch) = epoch else {
            let mut done = locked(&build.done);
            loop {
                if let Some(result) = done.clone() {
                    return result.map(|ids| (ids, tips.of_scope(&branches)));
                }
                if stop.is_stopped() {
                    return Err("Stopped.".to_owned());
                }
                done = build.finished.wait_timeout(done, Duration::from_millis(20)).unwrap_or_else(std::sync::PoisonError::into_inner).0;
            }
        };
        let result = read_index(root, &tips.of_scope(&branches));
        {
            let mut s = locked(&self.0);
            if s.epoch == epoch {
                match &result {
                    Ok(ids) => {
                        s.slots.insert(branches.clone(), Slot::Ready(ids.clone()));
                    }
                    Err(_) => {
                        s.slots.remove(&branches);
                    }
                }
            }
        }
        *locked(&build.done) = Some(result.clone());
        build.finished.notify_all();
        result.map(|ids| (ids, tips.of_scope(&branches)))
    }
}

/// The ids reachable from `tips` (one per line), in `--topo-order`.
fn read_index(root: &Path, tips: &str) -> Result<Arc<Vec<String>>, String> {
    if tips.is_empty() {
        return Ok(Arc::default());
    }
    let mut out = Vec::new();
    git::git_stream(root, &["rev-list", "--topo-order", "--stdin"], tips.to_owned(), &Stop::default(), |chunk| {
        out.extend_from_slice(chunk)
    })?;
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
    use std::path::PathBuf;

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
        let message = q.walk_args(Half::Message);
        assert!(message.contains(&"--grep=--all".to_owned()), "{message:?}");
        assert!(message.contains(&"--fixed-strings".to_owned()));
        assert!(message.contains(&"--regexp-ignore-case".to_owned()));
        assert!(!message.contains(&"--all".to_owned()));
        assert_eq!(message.last().map(String::as_str), Some("--"));
        let q = Query { text: "Ben".into(), ..Query::default() };
        assert!(q.walk_args(Half::Author).contains(&"--author=Ben".to_owned()));
        assert!(!q.walk_args(Half::Author).iter().any(|a| a.starts_with("--format")));
        let q = Query { text: "-rf".into(), ..Query::default() };
        let args = q.walk_args(Half::Path);
        assert_eq!(args.last().map(String::as_str), Some(":(literal,icase)-rf"));
        assert_eq!(args[args.len() - 2], "--");
    }

    #[test]
    fn what_counts_as_a_sha_query() {
        let q = |text: &str| Query { text: text.into(), ..Query::default() };
        assert!(!q("cafe").sha_query(), "4 hex characters are a word");
        assert!(q("cafe1").sha_query());
        assert!(q(" ADDED ").sha_query());
        assert!(!q("cache").sha_query());
        assert!(!q(&"a".repeat(41)).sha_query());
        assert!(q(&"a".repeat(40)).full_id());
        assert!(!q(&"a".repeat(39)).full_id());
        assert!(!q(&"g".repeat(40)).full_id());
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

    /// The whole hit list of `text`: begin, then every walk to its end.
    fn hits_of(dir: &Path, text: &str, shas: &Shas) -> Vec<String> {
        let q = Query { text: text.into(), ..Query::default() };
        Hits::begin(dir, &q, &Stop::default(), shas).unwrap().all().unwrap().iter().cloned().collect()
    }

    fn branch(name: &str, target: &str) -> git::Ref {
        git::Ref { name: name.to_owned(), target: target.to_owned(), is_head: false, upstream: None, track: git::Track::default() }
    }

    #[test]
    fn solo_offers_the_branches_at_the_commit_head_first() {
        let local = [branch("a", "c1"), branch("main", "c1"), branch("b", "c2")];
        let remote = [branch("origin/main", "c1")];
        let got = solo_candidates("c1", Some("main"), &local, &remote, None);
        assert_eq!(got, [Solo::local("main"), Solo::local("a"), Solo::remote("origin/main")]);
    }

    #[test]
    fn solo_of_a_commit_no_branch_is_at_picks_one_that_reaches_it() {
        let local = [branch("main", "c9")];
        let both = (vec!["a".to_owned(), "main".to_owned()], vec!["origin/x".to_owned()]);
        assert_eq!(solo_candidates("c1", Some("main"), &local, &[], Some(&both)), [Solo::local("main")]);
        assert_eq!(solo_candidates("c1", Some("other"), &local, &[], Some(&both)), [Solo::local("a")]);
        let remote_only = (Vec::new(), vec!["origin/x".to_owned()]);
        assert_eq!(solo_candidates("c1", None, &local, &[], Some(&remote_only)), [Solo::remote("origin/x")]);
        assert!(solo_candidates("c1", None, &local, &[], Some(&(Vec::new(), Vec::new()))).is_empty());
        assert!(solo_candidates("c1", None, &local, &[], None).is_empty());
    }

    #[test]
    fn containing_refs_part_into_local_and_remote() {
        let out = "refs/heads/main\nrefs/heads/feat/x\nrefs/remotes/origin/HEAD\nrefs/remotes/origin/main\n";
        assert_eq!(parse_containing(out), (vec!["main".to_owned(), "feat/x".to_owned()], vec!["origin/main".to_owned()]));
        assert_eq!(Solo::local("origin/x").rev(), "refs/heads/origin/x");
        assert_eq!(Solo::remote("origin/x").rev(), "refs/remotes/origin/x");
    }

    /// A soloed history lists only its branch's commits, and its index
    /// walks the same ones in the same order: a search over it finds only
    /// them (docs/design/branch-solo.md, section 2).
    #[test]
    fn a_soloed_history_and_its_index_are_the_branch_alone() {
        let (dir, git) = scratch("solo", false);
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "Ann"]);
        git(&["config", "user.email", "ann@e"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "decaf base"]);
        git(&["switch", "--quiet", "-c", "topic"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "decaf topic"]);
        git(&["switch", "--quiet", "main"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "decaf main"]);
        let solo = Solo::local("topic");
        let snapshot = git::Snapshot::load_signed_solo(&dir, 100, Some(&solo)).0.unwrap();
        let listed: Vec<&str> = snapshot.commits.iter().map(|c| c.summary.as_str()).collect();
        assert_eq!(listed, ["decaf topic", "decaf base"]);
        assert_eq!(snapshot.solo.as_ref(), Some(&solo));
        let shas = Shas::default();
        shas.retarget(&snapshot);
        let scope = Branches::of(&snapshot);
        let index = shas.ensure(&dir, scope.clone(), &Stop::default()).unwrap();
        let ids: Vec<&str> = snapshot.commits.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(index.iter().map(String::as_str).collect::<Vec<_>>(), ids);
        let q = Query { text: "decaf".into(), branches: scope };
        let hits: Vec<String> = Hits::begin(&dir, &q, &Stop::default(), &shas).unwrap().all().unwrap().iter().cloned().collect();
        assert_eq!(hits, ids);
        assert_eq!(hits_of(&dir, "decaf", &shas).len(), 3, "the whole history's search still finds all");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A scratch repository: `git` runs in it, with every commit at one
    /// date when `tied`.
    fn scratch(name: &str, tied: bool) -> (PathBuf, impl Fn(&[&str]) -> String) {
        let dir = std::env::temp_dir().join(format!("githago-find-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.clone();
        let git = move |args: &[&str]| {
            let mut command = std::process::Command::new("git");
            command.arg("-C").arg(&at).args(args);
            if tied {
                command.env("GIT_COMMITTER_DATE", "2024-01-01T00:00:00Z").env("GIT_AUTHOR_DATE", "2024-01-01T00:00:00Z");
            }
            let out = command.output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        (dir, git)
    }

    /// The message walk and the index walk list the same commits in the same
    /// order, though `refs/remotes/origin/HEAD` (a symref the snapshot
    /// leaves out) would start the live walk at `origin/main` first.
    #[test]
    fn the_hits_and_the_index_share_one_order() {
        let (dir, git) = scratch("tied", true);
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
        let shas = Shas::default();
        let snapshot = git::Snapshot::load(&dir).unwrap();
        shas.retarget(&snapshot);
        let all = hits_of(&dir, "decaf", &shas);
        assert_eq!(all.len(), 4, "{all:?}");
        // The first ids are the whole list's start.
        let q = Query { text: "decaf".into(), ..Query::default() };
        let hits = Hits::begin(&dir, &q, &Stop::default(), &shas).unwrap();
        let (first, _) = hits.first(2).unwrap();
        assert_eq!(first[..], all[..first.len()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The index is the history's own order, so an index position is a row
    /// (docs/design/search-highlight.md, section 5): the first ids of the
    /// index are the first commit rows of the history, stash and worktree
    /// rows (never in the snapshot) skipped, with branches and a merge.
    #[test]
    fn the_index_is_the_historys_order() {
        let (dir, git) = scratch("order", false);
        git(&["init", "--quiet", "-b", "main"]);
        git(&["config", "user.name", "Ann"]);
        git(&["config", "user.email", "ann@e"]);
        let at = |n: u32| format!("2024-01-{n:02}T00:00:00Z");
        let commit = |m: &str, n: u32| {
            std::fs::write(dir.join(format!("{}.txt", m.replace(' ', "-"))), m).unwrap();
            git(&["add", "."]);
            let date = at(n);
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["commit", "--quiet", "-m", m])
                .env("GIT_COMMITTER_DATE", &date)
                .env("GIT_AUTHOR_DATE", &date)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        commit("one", 1);
        git(&["switch", "--quiet", "-c", "side"]);
        commit("side one", 3);
        commit("side two", 5);
        git(&["switch", "--quiet", "main"]);
        commit("two", 2);
        commit("three", 4);
        let date = at(6);
        let merged = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["merge", "--quiet", "--no-ff", "-m", "merge side", "side"])
            .env("GIT_COMMITTER_DATE", &date)
            .env("GIT_AUTHOR_DATE", &date)
            .output()
            .unwrap();
        assert!(merged.status.success(), "{}", String::from_utf8_lossy(&merged.stderr));
        git(&["tag", "v1", "HEAD~1"]);
        let shas = Shas::default();
        let snapshot = git::Snapshot::load(&dir).unwrap();
        shas.retarget(&snapshot);
        let index = shas.ensure(&dir, Branches::All, &Stop::default()).unwrap();
        let rows: Vec<&str> =
            snapshot.commits.iter().filter(|c| c.stash.is_none() && c.worktree.is_none()).map(|c| c.id.as_str()).collect();
        assert_eq!(rows.len(), 6);
        assert_eq!(index.iter().take(rows.len()).map(String::as_str).collect::<Vec<_>>(), rows);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `GITHAGO_MEASURE_REPO=<repo> cargo test --release --lib the_index_is_the_historys_order_on -- --ignored`:
    /// the same on a large repository (crepe).
    #[test]
    #[ignore = "a check on a large repository"]
    fn the_index_is_the_historys_order_on_a_large_repository() {
        let Some(dir) = std::env::var_os("GITHAGO_MEASURE_REPO").map(PathBuf::from) else { return };
        let shas = Shas::default();
        let snapshot = git::Snapshot::load(&dir).unwrap();
        shas.retarget(&snapshot);
        let index = shas.ensure(&dir, Branches::All, &Stop::default()).unwrap();
        let rows: Vec<&str> =
            snapshot.commits.iter().filter(|c| c.stash.is_none() && c.worktree.is_none()).map(|c| c.id.as_str()).collect();
        assert_eq!(rows.len(), git::HISTORY_PAGE);
        let mismatch = rows.iter().zip(index.iter()).position(|(r, i)| r != i);
        assert_eq!(mismatch, None, "the index and the history part ways at row {mismatch:?}");
    }

    #[test]
    fn one_text_finds_ids_messages_authors_and_paths_in_one_list() {
        let (dir, git) = scratch("sha", false);
        git(&["init", "--quiet", "-b", "main"]);
        let commit = |author: &str, file: &str, message: &str| {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), format!("{message}\n")).unwrap();
            git(&["add", "."]);
            git(&[
                "-c",
                &format!("user.name={author}"),
                "-c",
                &format!("user.email={}@e", author.to_lowercase()),
                "commit",
                "--quiet",
                "-m",
                message,
            ]);
        };
        commit("Ann", "f.txt", "one");
        commit("Ann", "f.txt", "added a file");
        commit("Bob", "src/cache.rs", "three");
        commit("Ann", "g.txt", "four");
        let ids: Vec<String> = git(&["rev-list", "--topo-order", "HEAD"]).lines().map(str::to_owned).collect();
        let shas = Shas::default();
        shas.retarget(&git::Snapshot::load(&dir).unwrap());
        let list = |text: &str| hits_of(&dir, text, &shas);
        // From the middle of an id, in any case.
        assert_eq!(list(&ids[2][15..22].to_ascii_uppercase()), [ids[2].clone()]);
        assert_eq!(list(&ids[1][10..16]), [ids[1].clone()]);
        // A hex word lists its message hit (and the ids that hold it).
        assert!(list("added").contains(&ids[2]));
        // Author, any case, by name or by e-mail.
        assert_eq!(list("BOB"), [ids[1].clone()]);
        assert_eq!(list("bob@e"), [ids[1].clone()]);
        // A path, any case, from the root; and a message, an author and a
        // path in one list in history order.
        assert_eq!(list("SRC/cache.rs"), [ids[1].clone()]);
        // A path is a file or folder, not a piece of a name.
        assert!(list("cache").is_empty());
        assert_eq!(list("src"), [ids[1].clone()]);
        let mixed = list("e");
        assert!(mixed.len() > 1 && mixed.windows(2).all(|w| ids.iter().position(|i| *i == w[0]) < ids.iter().position(|i| *i == w[1])));
        // `../x` is no path in the repository: no failure, only the others.
        assert!(list("../x").is_empty());

        // A whole id found in the index is that commit alone and no walk
        // runs; a whole id it lacks runs every half and finds nothing.
        let before = crate::git::probe::runs_in(&dir);
        assert_eq!(list(&ids[3]), [ids[3].clone()]);
        assert_eq!(crate::git::probe::runs_in(&dir) - before, 0, "an exact id runs no process");
        assert!(list(&"0".repeat(40)).is_empty());

        // The process budget: the index is built once; a run then starts at
        // most three walks and reads no `log` page.
        let before = crate::git::probe::runs_in(&dir);
        list("e");
        let runs = crate::git::probe::runs_in(&dir) - before;
        assert!(runs <= 3, "{runs} git processes");

        // More hits than the first ids: new commits retarget the index.
        for message in ["added again", "added more"] {
            commit("Ann", "f.txt", message);
        }
        shas.retarget(&git::Snapshot::load(&dir).unwrap());
        let all = list("added");
        assert_eq!(all.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_or_two_characters_skip_the_path_walk() {
        assert!(!path_walk_can_match("e") && !path_walk_can_match("ab") && !path_walk_can_match("é"));
        assert!(path_walk_can_match("abc") && path_walk_can_match("a/") && path_walk_can_match("src"));
    }

    /// `GITHAGO_MEASURE_REPO=<repo> cargo test --release --lib measure_search -- --ignored --nocapture`:
    /// the median of ten runs per query, from the start of a search to its
    /// first page and to its count, the index ready
    /// (docs/design/search-without-scopes.md, *Measured (0.1.17)*).
    #[test]
    #[ignore = "a measurement on a large repository, not a check"]
    fn measure_search_latency() {
        let Some(dir) = std::env::var_os("GITHAGO_MEASURE_REPO").map(std::path::PathBuf::from) else { return };
        let (stop, shas) = (Stop::default(), Shas::default());
        shas.retarget(&git::Snapshot::load(&dir).unwrap());
        shas.ensure(&dir, Branches::All, &stop).unwrap();
        let ids: Vec<String> =
            git::git(&dir, &["rev-list", "--topo-order", "--max-count=60", "HEAD"]).unwrap().lines().map(str::to_owned).collect();
        let short = ids[19][..7].to_owned();
        let middle = ids[30][20..27].to_owned();
        let full = ids[40].clone();
        let queries = ["e", "a", "fix", "cache", "ben", "src", "package.json", "zzqq", &short, &middle, &full];
        let median = |mut v: Vec<f64>| {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        };
        for text in queries {
            let q = Query { text: text.into(), ..Query::default() };
            let (mut first, mut counted) = (Vec::new(), Vec::new());
            for _ in 0..10 {
                let t = std::time::Instant::now();
                let hits = Hits::begin(&dir, &q, &stop, &shas).unwrap();
                hits.first(FIRST_IDS).unwrap();
                first.push(t.elapsed().as_secs_f64() * 1000.0);
                hits.all().unwrap();
                counted.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            println!("MEASURE {text:<42} first {:>7.1} ms  count {:>7.1} ms", median(first), median(counted));
        }
    }

    #[test]
    fn the_index_follows_head_even_past_the_listed_rows() {
        let (dir, git) = scratch("head", false);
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
        // `b` is only reachable from a detached HEAD once its branch is gone.
        git(&["branch", "-D", "b"]);
        let shas = Shas::default();
        let index = |at: &str| {
            git(&["checkout", "--quiet", "--detach", at]);
            // Only the newest row is listed: neither tip is among the rows.
            shas.retarget(&git::Snapshot::load_upto(&dir, 1).unwrap());
            shas.ensure(&dir, Branches::All, &Stop::default()).unwrap()
        };
        let on_main = index("main");
        assert_eq!(on_main.len(), 5);
        assert!(!on_main.contains(&b));
        let on_b = index(&b);
        assert!(on_b.contains(&b) && on_b.contains(&a));
        assert_eq!(on_b.len(), 6);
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
