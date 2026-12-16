//! Lines changed, for the Insights page (docs/design/insights-2.md, §8):
//! `git log --numstat` over the commits of a range that are not merges,
//! read after the commit pass and off the engine thread. Each commit's
//! numbers are cached by sha (immutable, paths interned), so a second
//! range, or a new commit, reads only what is missing. Plain Rust: no nsh.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::git::{self, Stop};
use crate::stats::CommitRef;

/// One file of one commit: its path (interned), lines added and removed.
type Touch = (u32, u32, u32);

/// What was read, by commit sha.
#[derive(Default)]
pub struct LineCache {
    paths: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, u32>,
    commits: HashMap<String, Vec<Touch>>,
}

impl LineCache {
    fn intern(&mut self, path: &str) -> u32 {
        if let Some(&id) = self.ids.get(path) {
            return id;
        }
        let shared: Arc<str> = Arc::from(path);
        let id = self.paths.len() as u32;
        self.paths.push(shared.clone());
        self.ids.insert(shared, id);
        id
    }

    pub fn has(&self, sha: &str) -> bool {
        self.commits.contains_key(sha)
    }

    /// Records one commit's `(path, added, removed)` list.
    pub fn put(&mut self, sha: &str, files: &[(String, u32, u32)]) {
        let touches = files.iter().map(|(p, a, r)| (self.intern(p), *a, *r)).collect();
        self.commits.insert(sha.to_owned(), touches);
    }

    pub fn len(&self) -> usize {
        self.commits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commits.is_empty()
    }
}

/// A file or folder in Most changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Changed {
    pub path: String,
    /// The commits that touched it.
    pub commits: usize,
    pub added: usize,
    pub removed: usize,
    /// Still in HEAD's tree (always true for a folder).
    pub exists: bool,
}

/// The lines numbers of a range.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Lines {
    pub added: usize,
    pub removed: usize,
    /// Distinct paths touched.
    pub files: usize,
    /// Per bar of the chart: (added, removed).
    pub buckets: Vec<(usize, usize)>,
    /// Per author, in [`crate::stats::Stats::authors`]' order.
    pub authors: Vec<(usize, usize)>,
    /// The files and folders touched by the most commits, a tie by lines
    /// changed, at most [`KEEP`] of each.
    pub top_files: Vec<Changed>,
    pub top_folders: Vec<Changed>,
}

/// How many of Most changed's files and folders are kept.
pub const KEEP: usize = 50;

/// A path's folder as Most changed groups them: its first two parts
/// (`packages/frontend/`), the one folder of a file a folder deep, or
/// `(root)`.
pub fn folder_of(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.len() {
        0 | 1 => "(root)".to_owned(),
        2 => format!("{}/", parts[0]),
        _ => format!("{}/{}/", parts[0], parts[1]),
    }
}

/// The lines of `commits` (a range's commits that are not merges) from
/// `cache`, which holds all of them. `exists` says whether a path is in
/// HEAD's tree.
pub fn aggregate(commits: &[CommitRef], buckets: usize, authors: usize, cache: &LineCache, exists: impl Fn(&str) -> bool) -> Lines {
    let mut lines = Lines { buckets: vec![(0, 0); buckets], authors: vec![(0, 0); authors], ..Lines::default() };
    // Per path id: commits, added, removed; per folder the same.
    let mut files: HashMap<u32, (usize, usize, usize)> = HashMap::new();
    let mut folder_names: Vec<String> = Vec::new();
    let mut folder_at: HashMap<String, usize> = HashMap::new();
    let mut folders: Vec<(usize, usize, usize)> = Vec::new();
    let mut folder_ids: HashMap<u32, usize> = HashMap::new();
    for c in commits {
        let Some(touches) = cache.commits.get(&c.sha) else { continue };
        let (mut a, mut r) = (0usize, 0usize);
        let mut seen: Vec<usize> = Vec::new();
        for &(path, added, removed) in touches {
            let (added, removed) = (added as usize, removed as usize);
            a += added;
            r += removed;
            let f = files.entry(path).or_default();
            *f = (f.0 + 1, f.1 + added, f.2 + removed);
            let folder = *folder_ids.entry(path).or_insert_with(|| {
                let name = folder_of(&cache.paths[path as usize]);
                *folder_at.entry(name.clone()).or_insert_with(|| {
                    folder_names.push(name);
                    folders.push((0, 0, 0));
                    folders.len() - 1
                })
            });
            let g = &mut folders[folder];
            if !seen.contains(&folder) {
                g.0 += 1;
                seen.push(folder);
            }
            g.1 += added;
            g.2 += removed;
        }
        lines.added += a;
        lines.removed += r;
        if let Some(b) = lines.buckets.get_mut(c.bucket as usize) {
            *b = (b.0 + a, b.1 + r);
        }
        if let Some(x) = lines.authors.get_mut(c.author as usize) {
            *x = (x.0 + a, x.1 + r);
        }
    }
    lines.files = files.len();
    let rank = |c: &Changed, d: &Changed| {
        d.commits.cmp(&c.commits).then((d.added + d.removed).cmp(&(c.added + c.removed))).then_with(|| c.path.cmp(&d.path))
    };
    let mut all: Vec<Changed> = files
        .into_iter()
        .map(|(id, (commits, added, removed))| Changed {
            path: cache.paths[id as usize].to_string(),
            commits,
            added,
            removed,
            exists: true,
        })
        .collect();
    all.sort_by(rank);
    all.truncate(KEEP);
    for f in &mut all {
        f.exists = exists(&f.path);
    }
    lines.top_files = all;
    let mut all: Vec<Changed> = folder_names
        .into_iter()
        .zip(folders)
        .map(|(path, (commits, added, removed))| Changed { path, commits, added, removed, exists: true })
        .collect();
    all.sort_by(rank);
    all.truncate(KEEP);
    lines.top_folders = all;
    lines
}

/// The paths of HEAD's tree, or `None` when it cannot be read.
pub fn head_paths(root: &Path) -> Option<HashSet<String>> {
    let out = git::git(root, &["ls-tree", "-r", "--name-only", "-z", "HEAD"]).ok()?;
    Some(out.split('\0').filter(|p| !p.is_empty()).map(str::to_owned).collect())
}

/// Splits `git log --numstat --format=%x1e%H` as it streams: records end
/// where the next begins.
#[derive(Default)]
pub struct Records {
    buf: Vec<u8>,
}

/// One commit's numbers: the sha and its `(path, added, removed)` list (a
/// binary file counts as 0 and 0).
pub type Record = (String, Vec<(String, u32, u32)>);

impl Records {
    /// Takes the next bytes of the output and returns the records they
    /// completed.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Record> {
        self.buf.extend_from_slice(bytes);
        let Some(last) = self.buf.iter().rposition(|&b| b == 0x1e) else { return Vec::new() };
        let done: Vec<u8> = self.buf.drain(..last).collect();
        // What remains starts with the separator of the record under way.
        parse_records(&done)
    }

    /// The end of the output: the last record.
    pub fn finish(&mut self) -> Vec<Record> {
        let rest = std::mem::take(&mut self.buf);
        parse_records(&rest)
    }
}

fn parse_records(bytes: &[u8]) -> Vec<Record> {
    String::from_utf8_lossy(bytes).split('\x1e').filter_map(parse_record).collect()
}

fn parse_record(record: &str) -> Option<Record> {
    let mut lines = record.lines();
    let sha = lines.next()?.trim();
    if sha.is_empty() {
        return None;
    }
    let files = lines
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let (a, r, path) = (f.next()?, f.next()?, f.next()?);
            Some((path.to_owned(), a.parse().unwrap_or(0), r.parse().unwrap_or(0)))
        })
        .collect();
    Some((sha.to_owned(), files))
}

/// The most git processes one count runs, and the fewest commits each has.
const MAX_PARTS: usize = 4;
const MIN_PART: usize = 500;

/// Reads the numbers of `shas` (newest first) into `cache` while `git log
/// --numstat` streams them; `counted` goes up as each commit lands.
///
/// # Errors
///
/// git's message, or `Stopped.`.
pub fn read_into(
    root: &Path,
    shas: &[String],
    cache: &std::sync::Mutex<LineCache>,
    counted: &AtomicUsize,
    stop: &Stop,
) -> Result<(), String> {
    read_in_parts(root, shas, cache, counted, stop, MIN_PART)
}

/// [`read_into`] with parts of at least `min_part` commits.
fn read_in_parts(
    root: &Path,
    shas: &[String],
    cache: &std::sync::Mutex<LineCache>,
    counted: &AtomicUsize,
    stop: &Stop,
    min_part: usize,
) -> Result<(), String> {
    if shas.is_empty() {
        return Ok(());
    }
    // One git over every sha takes ~12 s on a large history and peaks near
    // 500 MB; the same shas in contiguous parts (newest first, as given)
    // read side by side in a third of the time.
    let parts =
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get).min(MAX_PARTS).min(shas.len().div_ceil(min_part)).max(1);
    let size = shas.len().div_ceil(parts);
    let put = |done: Vec<Record>| {
        if done.is_empty() {
            return;
        }
        let mut c = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (sha, files) in &done {
            c.put(sha, files);
        }
        counted.fetch_add(done.len(), Ordering::Relaxed);
    };
    // Ends every part: the caller's stop does, and so does one part's failure.
    let all = stop.child();
    let results: Vec<Result<(), String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = shas
            .chunks(size)
            .map(|part| {
                let (put, part_stop, all) = (&put, all.child(), &all);
                scope.spawn(move || {
                    let r = read_part(root, part, &part_stop, put);
                    if r.is_err() {
                        // One part failing ends the others.
                        all.stop();
                    }
                    r
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("The count stopped unexpectedly.".to_owned()))).collect()
    });
    // A failure other than a sibling's stop says what went wrong.
    let mut stopped = None;
    for r in results {
        match r {
            Err(e) if e == "Stopped." => stopped = Some(e),
            Err(e) => return Err(e),
            Ok(()) => {}
        }
    }
    stopped.map_or(Ok(()), Err)
}

/// Reads `shas` with one `git log --numstat`, handing the records over as
/// they stream.
fn read_part(root: &Path, shas: &[String], stop: &Stop, put: &(impl Fn(Vec<Record>) + Sync)) -> Result<(), String> {
    let mut input = shas.join("\n");
    input.push('\n');
    let args = ["-c", "core.quotepath=false", "log", "--no-walk=unsorted", "--stdin", "--numstat", "--no-renames", "--format=%x1e%H"];
    let mut records = Records::default();
    git::git_stream(root, &args, input, stop, |chunk| put(records.feed(chunk)))?;
    put(records.finish());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_split_across_chunks_and_read_binary_files_as_zero() {
        let out = "\x1eaaa\n\n3\t1\tsrc/a.rs\n-\t-\timg/x.png\n\x1ebbb\n\x1eccc\n\n0\t2\tREADME.md\n";
        let mut r = Records::default();
        let mut got = Vec::new();
        // Chunks that cut a record, and a separator, anywhere.
        for chunk in out.as_bytes().chunks(7) {
            got.extend(r.feed(chunk));
        }
        got.extend(r.finish());
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], ("aaa".to_owned(), vec![("src/a.rs".to_owned(), 3, 1), ("img/x.png".to_owned(), 0, 0)]));
        assert_eq!(got[1], ("bbb".to_owned(), vec![]));
        assert_eq!(got[2].1, vec![("README.md".to_owned(), 0, 2)]);
    }

    #[test]
    fn folders_group_by_the_first_two_parts() {
        assert_eq!(folder_of("a/b/c/d.rs"), "a/b/");
        assert_eq!(folder_of("a/b.rs"), "a/");
        assert_eq!(folder_of("b.rs"), "(root)");
    }

    fn commit(sha: &str, bucket: u32, author: u32) -> CommitRef {
        CommitRef { sha: sha.to_owned(), bucket, author }
    }

    #[test]
    fn lines_aggregate_by_bar_author_file_and_folder() {
        let mut cache = LineCache::default();
        cache.put("c1", &[("a/b/x.rs".into(), 10, 2), ("a/b/y.rs".into(), 5, 0)]);
        cache.put("c2", &[("a/b/x.rs".into(), 1, 1), ("README.md".into(), 4, 4)]);
        cache.put("c3", &[("gone.rs".into(), 0, 7)]);
        let commits = [commit("c1", 0, 0), commit("c2", 1, 1), commit("c3", 1, 0), commit("unread", 1, 1)];
        let l = aggregate(&commits, 2, 2, &cache, |p| p != "gone.rs");
        assert_eq!((l.added, l.removed, l.files), (20, 14, 4));
        assert_eq!(l.buckets, [(15, 2), (5, 12)]);
        assert_eq!(l.authors, [(15, 9), (5, 5)]);
        // x.rs by two commits first; the rest by lines changed.
        let files: Vec<(&str, usize, bool)> = l.top_files.iter().map(|f| (f.path.as_str(), f.commits, f.exists)).collect();
        assert_eq!(files, [("a/b/x.rs", 2, true), ("README.md", 1, true), ("gone.rs", 1, false), ("a/b/y.rs", 1, true)]);
        // a/b/ was touched by two commits, counting each once.
        let folders: Vec<(&str, usize, usize)> = l.top_folders.iter().map(|f| (f.path.as_str(), f.commits, f.added)).collect();
        assert_eq!(folders[0], ("a/b/", 2, 16));
        assert!(folders.iter().any(|f| f.0 == "(root)"));
    }

    fn git_in(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// git's own numbers for a real repository, read as they stream, and
    /// only what the cache lacks the second time.
    #[test]
    fn a_real_repository_streams_its_numbers_into_the_cache() {
        let dir = std::env::temp_dir().join(format!("githago-lines-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        git_in(&dir, &["init", "--quiet", "-b", "main"]);
        git_in(&dir, &["config", "user.email", "a@x"]);
        git_in(&dir, &["config", "user.name", "A"]);
        std::fs::write(dir.join("src/a.rs"), "1\n2\n3\n").unwrap();
        git_in(&dir, &["add", "."]);
        git_in(&dir, &["commit", "--quiet", "-m", "one"]);
        std::fs::write(dir.join("src/a.rs"), "1\n2\nx\ny\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        git_in(&dir, &["add", "."]);
        git_in(&dir, &["commit", "--quiet", "-m", "two"]);
        let log = git::git(&dir, &["log", "--format=%H"]).unwrap();
        let shas: Vec<String> = log.lines().map(str::to_owned).collect();
        let cache = std::sync::Mutex::new(LineCache::default());
        let counted = AtomicUsize::new(0);
        read_into(&dir, &shas, &cache, &counted, &Stop::default()).unwrap();
        assert_eq!(counted.load(Ordering::Relaxed), 2);
        let c = cache.lock().unwrap();
        assert!(shas.iter().all(|s| c.has(s)));
        let commits: Vec<CommitRef> = shas.iter().map(|s| commit(s, 0, 0)).collect();
        let l = aggregate(&commits, 1, 1, &c, |_| true);
        // 3 added, then 2 added and 1 removed in a.rs, 1 added in b.txt.
        assert_eq!((l.added, l.removed, l.files), (6, 1, 2));
        assert_eq!(l.top_files[0].path, "src/a.rs");
        assert!(head_paths(&dir).unwrap().contains("b.txt"));
        // Side by side in parts, the same numbers; a stop ends them all.
        let cache2 = std::sync::Mutex::new(LineCache::default());
        let counted2 = AtomicUsize::new(0);
        read_in_parts(&dir, &shas, &cache2, &counted2, &Stop::default(), 1).unwrap();
        assert_eq!(counted2.load(Ordering::Relaxed), 2);
        let c2 = cache2.lock().unwrap();
        assert_eq!(aggregate(&commits, 1, 1, &c2, |_| true), l);
        let stopped = Stop::default();
        stopped.stop();
        let counted3 = AtomicUsize::new(0);
        let cache3 = std::sync::Mutex::new(LineCache::default());
        assert_eq!(read_in_parts(&dir, &shas, &cache3, &counted3, &stopped, 1), Err("Stopped.".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
