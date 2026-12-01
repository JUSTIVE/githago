//! Hunks and lines of one file's work-tree diff, and the patches that
//! stage, unstage or discard part of it (docs/design/everyday-git-2.md,
//! A4); conflict regions of a file git left in conflict, and the diff that
//! shows them (A11). Plain Rust with no nsh in it: bytes in, bytes out.
//!
//! A patch is cut from the raw bytes of `git diff`, never re-encoded or
//! trimmed, so CRLF lines and files in any encoding stay as they are.

use std::fmt::Write as _;

/// What a line of a hunk is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Context,
    Added,
    Deleted,
}

/// A line of a hunk, without its leading ` `, `+` or `-` and its `\n`
/// (a `\r` before it stays).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: Kind,
    pub text: Vec<u8>,
    /// `\ No newline at end of file` follows it.
    pub no_newline: bool,
}

/// One `@@` hunk of a file's diff.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hunk {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    /// What git names after the second `@@` (the function), trimmed.
    pub context: String,
    pub lines: Vec<Line>,
}

impl Hunk {
    /// The file lines it covers, from 1, both included: the new file's,
    /// or the old one's for a hunk that only deletes.
    pub fn range(&self) -> (usize, usize) {
        let adds = self.lines.iter().any(|l| l.kind == Kind::Added);
        let (start, count) = if adds { (self.new_start, self.new_count) } else { (self.old_start, self.old_count) };
        (start.max(1), (start + count.max(1) - 1).max(1))
    }

    fn changes(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().enumerate().filter(|(_, l)| l.kind != Kind::Context).map(|(i, _)| i)
    }
}

/// One file of a diff.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // what git's extended header says, one fact each
pub struct FileDiff {
    pub new_file: bool,
    pub deleted_file: bool,
    pub renamed: bool,
    pub copied: bool,
    pub binary: bool,
    /// `old mode` / `new mode`: its mode changed.
    pub mode_change: bool,
    /// A gitlink (mode 160000).
    pub submodule: bool,
    /// The mode `new file mode` or `deleted file mode` names, else the
    /// `index` line's.
    pub mode: Option<String>,
    pub hunks: Vec<Hunk>,
}

/// Why a file's hunks and lines can't be staged one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Renamed,
    Binary,
    ModeOnly,
    Submodule,
}

impl Refusal {
    /// What the diff says instead of the hunk actions.
    pub fn message(self) -> &'static str {
        match self {
            Self::Renamed => "Renamed: unstage the whole file to split it",
            Self::Binary => "Binary file: stage or discard it whole",
            Self::ModeOnly => "Only its mode changed: stage it whole",
            Self::Submodule => "Submodule: stage or discard it whole",
        }
    }
}

impl FileDiff {
    /// Why part of it can't be staged, or `None` when it can.
    pub fn refusal(&self) -> Option<Refusal> {
        if self.submodule {
            Some(Refusal::Submodule)
        } else if self.binary {
            Some(Refusal::Binary)
        } else if self.renamed || self.copied {
            Some(Refusal::Renamed)
        } else if self.hunks.is_empty() && self.mode_change {
            Some(Refusal::ModeOnly)
        } else {
            None
        }
    }
}

/// Hunk header `gap` of a patch, counted across all of `files` (as nsh's
/// `DiffSeparator.gap` counts them): (its file, the hunk's place in that
/// file, that file's hunks).
pub fn locate(files: &[FileDiff], gap: usize) -> Option<(usize, usize, usize)> {
    let mut left = gap;
    for (i, f) in files.iter().enumerate() {
        if left < f.hunks.len() {
            return Some((i, left, f.hunks.len()));
        }
        left -= f.hunks.len();
    }
    None
}

/// Reads the files of `git diff`'s output.
pub fn parse(patch: &[u8]) -> Vec<FileDiff> {
    let mut lines: Vec<&[u8]> = patch.split(|b| *b == b'\n').collect();
    if patch.ends_with(b"\n") {
        lines.pop();
    }
    let mut files: Vec<FileDiff> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.starts_with(b"diff ") {
            files.push(FileDiff::default());
        } else if let Some(file) = files.last_mut().filter(|f| f.hunks.is_empty()) {
            let text = String::from_utf8_lossy(line);
            if let Some(mode) = text.strip_prefix("new file mode ") {
                file.new_file = true;
                file.mode = Some(mode.trim().to_owned());
            } else if let Some(mode) = text.strip_prefix("deleted file mode ") {
                file.deleted_file = true;
                file.mode = Some(mode.trim().to_owned());
            } else if text.starts_with("old mode ") || text.starts_with("new mode ") {
                file.mode_change = true;
                if let Some(mode) = text.strip_prefix("new mode ") {
                    file.mode = Some(mode.trim().to_owned());
                }
            } else if text.starts_with("rename from ") || text.starts_with("rename to ") {
                file.renamed = true;
            } else if text.starts_with("copy from ") || text.starts_with("copy to ") {
                file.copied = true;
            } else if text.starts_with("Binary files ") || text.starts_with("GIT binary patch") {
                file.binary = true;
            } else if let Some(index) = text.strip_prefix("index ")
                && let Some((_, mode)) = index.split_once(' ')
            {
                file.mode.get_or_insert_with(|| mode.trim().to_owned());
            }
            if file.mode.as_deref() == Some("160000") {
                file.submodule = true;
            }
        }
        if line.starts_with(b"@@ ") {
            let Some(mut hunk) = header(&String::from_utf8_lossy(line)) else {
                i += 1;
                continue;
            };
            if files.is_empty() {
                files.push(FileDiff::default());
            }
            let (mut old_left, mut new_left) = (hunk.old_count, hunk.new_count);
            while let Some(&next) = lines.get(i + 1) {
                if old_left == 0 && new_left == 0 && !next.starts_with(b"\\") {
                    break;
                }
                let text = next.get(1..).unwrap_or_default().to_vec();
                match next.first() {
                    Some(b'\\') => {
                        if let Some(last) = hunk.lines.last_mut() {
                            last.no_newline = true;
                        }
                    }
                    Some(b'+') => {
                        new_left = new_left.saturating_sub(1);
                        hunk.lines.push(Line { kind: Kind::Added, text, no_newline: false });
                    }
                    Some(b'-') => {
                        old_left = old_left.saturating_sub(1);
                        hunk.lines.push(Line { kind: Kind::Deleted, text, no_newline: false });
                    }
                    // A blank context line whose space a tool stripped.
                    Some(b' ') | None => {
                        old_left = old_left.saturating_sub(1);
                        new_left = new_left.saturating_sub(1);
                        hunk.lines.push(Line { kind: Kind::Context, text, no_newline: false });
                    }
                    _ => break,
                }
                i += 1;
            }
            if line_is_submodule(&hunk)
                && let Some(file) = files.last_mut()
            {
                file.submodule = true;
            }
            if let Some(file) = files.last_mut() {
                file.hunks.push(hunk);
            }
        }
        i += 1;
    }
    files
}

fn line_is_submodule(hunk: &Hunk) -> bool {
    !hunk.lines.is_empty() && hunk.lines.iter().all(|l| l.text.starts_with(b"Subproject commit "))
}

/// `@@ -a,b +c,d @@ context`.
fn header(line: &str) -> Option<Hunk> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, context) = rest.split_once(" @@").unwrap_or((rest, ""));
    let (old, new) = ranges.split_once(" +")?;
    let range = |r: &str| -> Option<(usize, usize)> {
        match r.split_once(',') {
            Some((s, c)) => Some((s.parse().ok()?, c.parse().ok()?)),
            None => Some((r.parse().ok()?, 1)),
        }
    };
    let (old_start, old_count) = range(old)?;
    let (new_start, new_count) = range(new)?;
    Some(Hunk { old_start, old_count, new_start, new_count, context: context.trim().to_owned(), lines: Vec::new() })
}

/// A side of the diff, as the line numbers select it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

/// What a hunk action or the diff header's action takes: hunk `n`, or the
/// lines `start..=end` (from 0) of one side of the texts the diff view
/// shows (every hunk's lines, in order: context and deleted lines on the
/// old side, context and added lines on the new).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Hunk(usize),
    Lines { side: Side, start: usize, end: usize },
}

impl FileDiff {
    /// The changed lines `pick` takes, as (hunk, line): a hunk's every
    /// added and deleted line; lines selected on the new side, the added
    /// ones; on the old side, the deleted ones. Context is never taken.
    pub fn chosen(&self, pick: &Pick) -> Vec<(usize, usize)> {
        match *pick {
            Pick::Hunk(h) => self.hunks.get(h).map(|hunk| hunk.changes().map(|i| (h, i)).collect()).unwrap_or_default(),
            Pick::Lines { side, start, end } => {
                let (start, end) = (start.min(end), start.max(end));
                let mut at = 0;
                let mut out = Vec::new();
                for (h, hunk) in self.hunks.iter().enumerate() {
                    for (i, line) in hunk.lines.iter().enumerate() {
                        let on_side = match side {
                            Side::Old => line.kind != Kind::Added,
                            Side::New => line.kind != Kind::Deleted,
                        };
                        if !on_side {
                            continue;
                        }
                        let wanted = match side {
                            Side::Old => Kind::Deleted,
                            Side::New => Kind::Added,
                        };
                        if (start..=end).contains(&at) && line.kind == wanted {
                            out.push((h, i));
                        }
                        at += 1;
                    }
                }
                out
            }
        }
    }

    /// Whether every added and deleted line of the file is in `chosen`.
    fn all(&self, chosen: &[(usize, usize)], kind: Kind) -> bool {
        self.hunks
            .iter()
            .enumerate()
            .all(|(h, hunk)| hunk.lines.iter().enumerate().all(|(i, l)| l.kind != kind || chosen.contains(&(h, i))))
    }
}

/// What a patch is for, and so how the lines not chosen go in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Apply {
    /// `git apply --cached`: the index gets the chosen lines.
    Stage,
    /// `git apply --cached --reverse`: the index loses them.
    Unstage,
    /// `git apply --reverse` on the work tree: the work tree loses them.
    Discard,
}

/// A path as `git diff` writes it: C-quoted when it has to be.
fn quoted(prefix: &str, path: &str) -> String {
    let plain = path.bytes().all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\' || b == b' ');
    if plain {
        return format!("{prefix}{path}");
    }
    let mut out = String::from("\"");
    out.push_str(prefix);
    for b in path.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            0x20..=0x7e => out.push(b as char),
            _ => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out.push('"');
    out
}

/// The patch that applies the `chosen` lines of `file` (at `path`) as
/// `apply` says, or `None` when none is chosen. Stage: the lines not
/// chosen are left as the index has them (an unchosen deletion becomes
/// context, an unchosen addition is dropped), applied forward. Unstage and
/// discard: as the index or work tree has them now (an unchosen addition
/// becomes context, an unchosen deletion is dropped), applied in reverse.
/// Each hunk's header is counted again; `\ No newline` markers stay with
/// their lines. A new file staged in part was added with
/// `--intent-to-add` first, so it is in the index, empty.
pub fn patch(file: &FileDiff, path: &str, chosen: &[(usize, usize)], apply: Apply) -> Option<Vec<u8>> {
    if chosen.is_empty() || file.refusal().is_some() {
        return None;
    }
    let stage = apply == Apply::Stage;
    let mode = file.mode.clone().unwrap_or_else(|| "100644".to_owned());
    // Which sides of the patch are a file at all.
    let (old_exists, new_exists) = if stage {
        (true, !(file.deleted_file && file.all(chosen, Kind::Deleted)))
    } else {
        (!(file.new_file && file.all(chosen, Kind::Added)), !file.deleted_file)
    };
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(format!("diff --git {} {}\n", quoted("a/", path), quoted("b/", path)).as_bytes());
    if !old_exists {
        out.extend_from_slice(format!("new file mode {mode}\n").as_bytes());
    }
    if !new_exists {
        out.extend_from_slice(format!("deleted file mode {mode}\n").as_bytes());
    }
    let old_name = if old_exists { quoted("a/", path) } else { "/dev/null".to_owned() };
    let new_name = if new_exists { quoted("b/", path) } else { "/dev/null".to_owned() };
    out.extend_from_slice(format!("--- {old_name}\n+++ {new_name}\n").as_bytes());
    // The sum of (new - old) of the hunks written so far.
    let mut delta: isize = 0;
    let mut any = false;
    for (h, hunk) in file.hunks.iter().enumerate() {
        if !chosen.iter().any(|(ch, _)| *ch == h) {
            continue;
        }
        let mut body: Vec<(u8, &[u8], bool)> = Vec::new();
        let picked = |i: usize| chosen.contains(&(h, i));
        let later_added =
            |from: usize| hunk.lines[from + 1..].iter().enumerate().any(|(j, l)| l.kind == Kind::Added && picked(from + 1 + j));
        for (i, line) in hunk.lines.iter().enumerate() {
            let text = line.text.as_slice();
            // The index's last line, with no newline, stays while lines
            // are added after it: it gains its newline.
            if stage && line.kind == Kind::Deleted && !picked(i) && line.no_newline && later_added(i) {
                body.push((b'-', text, true));
                body.push((b'+', text, false));
                continue;
            }
            let mark = match (line.kind, picked(i), stage) {
                (Kind::Added, true, _) => Some(b'+'),
                (Kind::Deleted, true, _) => Some(b'-'),
                // An unchosen addition is dropped when staging; an
                // unchosen deletion when unstaging or discarding.
                (Kind::Added, false, true) | (Kind::Deleted, false, false) => None,
                // Context, and the unchosen lines that stay as they are.
                _ => Some(b' '),
            };
            if let Some(mark) = mark {
                body.push((mark, text, line.no_newline));
            }
        }
        let old_count = body.iter().filter(|(k, ..)| *k != b'+').count();
        let new_count = body.iter().filter(|(k, ..)| *k != b'-').count();
        let pos = |start: usize, count: usize| if count == 0 { start as isize } else { start as isize - 1 };
        let start = |pos: isize, count: usize| (if count == 0 { pos } else { pos + 1 }).max(0) as usize;
        let (old_start, new_start) = if stage {
            let old_pos = pos(hunk.old_start, hunk.old_count);
            (start(old_pos, old_count), start(old_pos + delta, new_count))
        } else {
            let new_pos = pos(hunk.new_start, hunk.new_count);
            (start(new_pos - delta, old_count), start(new_pos, new_count))
        };
        delta += new_count as isize - old_count as isize;
        out.extend_from_slice(format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@\n").as_bytes());
        for (k, text, no_newline) in body {
            out.push(k);
            out.extend_from_slice(text);
            out.push(b'\n');
            if no_newline {
                out.extend_from_slice(b"\\ No newline at end of file\n");
            }
        }
        any = true;
    }
    any.then_some(out)
}

/// Where a hunk is, as its header says it: `Line 12`, `Lines 12–18`.
pub fn range_text(first: usize, last: usize) -> String {
    if first >= last { format!("Line {first}") } else { format!("Lines {first}–{last}") }
}

/// A conflict's header: `Conflict 1 of 3 · lines 40–52`.
pub fn conflict_text(index: usize, of: usize, first: usize, last: usize) -> String {
    let lines = if first >= last { format!("line {first}") } else { format!("lines {first}–{last}") };
    format!("Conflict {} of {of} · {lines}", index + 1)
}

/// What screen readers hear of a range: `line 12`, `lines 12 to 18`.
pub fn range_spoken(first: usize, last: usize) -> String {
    if first >= last { format!("line {first}") } else { format!("lines {first} to {last}") }
}

/// The file lines of a conflict hunk of [`conflict_patch`] (its markers
/// included), from 1.
pub fn conflict_range(hunk: &Hunk) -> Option<(usize, usize)> {
    let (a, b) = hunk.context.split_once('-')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// Where each hunk's lines start in the texts the diff view shows, and
/// how many each side has: (old start, old lines, new start, new lines).
pub fn text_spans(file: &FileDiff) -> Vec<(usize, usize, usize, usize)> {
    let (mut old, mut new) = (0, 0);
    file.hunks
        .iter()
        .map(|h| {
            let o = h.lines.iter().filter(|l| l.kind != Kind::Added).count();
            let n = h.lines.iter().filter(|l| l.kind != Kind::Deleted).count();
            let span = (old, o, new, n);
            old += o;
            new += n;
            span
        })
        .collect()
}

/// The hunk a change of the diff view (its lines in the texts, as nsh's
/// `DiffHunk` gives them) is in.
pub fn hunk_of_change(file: &FileDiff, old_start: usize, old_lines: usize, new_start: usize) -> Option<usize> {
    text_spans(file).iter().position(|&(o, on, n, nn)| {
        if old_lines > 0 {
            (o..o + on).contains(&old_start)
        } else {
            (n..=n + nn).contains(&new_start) && (o..=o + on).contains(&old_start)
        }
    })
}

/// A region git marked in a conflicted file, by line (from 0): the
/// `<<<<<<<` line, our lines, their lines and the `>>>>>>>` line. A diff3
/// base part (`|||||||`) is left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub start: usize,
    pub ours: std::ops::Range<usize>,
    pub theirs: std::ops::Range<usize>,
    pub end: usize,
}

/// The file's lines, each with its own line break (`\n` or `\r\n`).
fn lines_of(bytes: &[u8]) -> Vec<&[u8]> {
    bytes.split_inclusive(|b| *b == b'\n').collect()
}

fn marker(line: &[u8], c: u8) -> bool {
    let body = line.strip_suffix(b"\n").unwrap_or(line);
    let body = body.strip_suffix(b"\r").unwrap_or(body);
    body.len() >= 7 && body[..7].iter().all(|b| *b == c) && (body.len() == 7 || body[7] == b' ')
}

/// The conflict regions of a file's contents, in order.
pub fn regions(bytes: &[u8]) -> Vec<Region> {
    let lines = lines_of(bytes);
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if !marker(lines[i], b'<') {
            i += 1;
            continue;
        }
        let start = i;
        let (mut base, mut middle, mut end) = (None, None, None);
        let mut j = i + 1;
        while j < lines.len() {
            let l = lines[j];
            if marker(l, b'<') {
                break;
            } else if marker(l, b'|') && middle.is_none() && base.is_none() {
                base = Some(j);
            } else if marker(l, b'=') && middle.is_none() {
                middle = Some(j);
            } else if marker(l, b'>') && middle.is_some() {
                end = Some(j);
                break;
            }
            j += 1;
        }
        match (middle, end) {
            (Some(middle), Some(end)) => {
                out.push(Region { start, ours: start + 1..base.unwrap_or(middle), theirs: middle + 1..end, end });
                i = end + 1;
            }
            _ => i = j.max(i + 1),
        }
    }
    out
}

/// Which side of a conflict to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Take {
    Ours,
    Theirs,
    /// Ours, then theirs.
    Both,
}

/// The file with region `index` replaced by the side `take` keeps, every
/// other byte (line endings included) as it was; `None` without it.
pub fn take(bytes: &[u8], index: usize, take: Take) -> Option<Vec<u8>> {
    let region = regions(bytes).into_iter().nth(index)?;
    let lines = lines_of(bytes);
    let mut out = Vec::with_capacity(bytes.len());
    for l in &lines[..region.start] {
        out.extend_from_slice(l);
    }
    let (ours, theirs) = (&lines[region.ours.clone()], &lines[region.theirs.clone()]);
    let kept: Vec<&[u8]> = match take {
        Take::Ours => ours.to_vec(),
        Take::Theirs => theirs.to_vec(),
        Take::Both => ours.iter().chain(theirs).copied().collect(),
    };
    for l in kept {
        out.extend_from_slice(l);
    }
    for l in &lines[region.end + 1..] {
        out.extend_from_slice(l);
    }
    Some(out)
}

/// Context lines shown before each conflict.
const CONFLICT_CONTEXT: usize = 3;

/// A diff of a conflicted file for the diff view: each region one hunk,
/// our lines as its old lines and theirs as its new, after up to three
/// lines of the file before it. Our lines keep the file's numbers on the
/// old side and theirs on the new; the marker lines are not shown.
pub fn conflict_patch(path: &str, bytes: &[u8]) -> String {
    let lines = lines_of(bytes);
    let regions = regions(bytes);
    let show = |l: &[u8]| {
        let l = l.strip_suffix(b"\n").unwrap_or(l);
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        String::from_utf8_lossy(l).into_owned()
    };
    let mut out = format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n");
    let mut after_last = 0;
    for r in &regions {
        let context = r.start.saturating_sub(CONFLICT_CONTEXT).max(after_last);
        let c = r.start - context;
        let (ours, theirs) = (r.ours.len(), r.theirs.len());
        let (old_count, new_count) = (c + ours, c + theirs);
        let old_start = if old_count == 0 { context } else { context + 1 };
        let new_start = if new_count == 0 { r.theirs.start.saturating_sub(c) } else { r.theirs.start + 1 - c };
        // The region's lines in the file (its markers included), for the
        // header to say.
        let _ = writeln!(out, "@@ -{old_start},{old_count} +{new_start},{new_count} @@ {}-{}", r.start + 1, r.end + 1);
        for l in &lines[context..r.start] {
            let _ = writeln!(out, " {}", show(l));
        }
        for l in &lines[r.ours.clone()] {
            let _ = writeln!(out, "-{}", show(l));
        }
        for l in &lines[r.theirs.clone()] {
            let _ = writeln!(out, "+{}", show(l));
        }
        after_last = r.end + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "diff --git a/a.txt b/a.txt\nindex 1111111..2222222 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,4 +1,4 @@ fn one\n-a\n+A\n b\n c\n d\n@@ -10,3 +10,4 @@ fn two\n j\n k\n+K\n l\n";

    #[test]
    fn hunks_and_their_ranges() {
        let files = parse(TWO.as_bytes());
        assert_eq!(files.len(), 1);
        let f = &files[0];
        assert_eq!(f.hunks.len(), 2);
        assert_eq!(f.hunks[0].context, "fn one");
        assert_eq!(f.hunks[0].range(), (1, 4));
        assert_eq!(f.hunks[1].range(), (10, 13));
        assert_eq!(f.mode.as_deref(), Some("100644"));
        assert_eq!(f.refusal(), None);
    }

    #[test]
    fn changes_map_to_their_hunks() {
        let f = &parse(TWO.as_bytes())[0];
        assert_eq!(text_spans(f), [(0, 4, 0, 4), (4, 3, 4, 4)]);
        assert_eq!(hunk_of_change(f, 0, 1, 0), Some(0));
        // The insertion of `K`: no old lines, at new line 6.
        assert_eq!(hunk_of_change(f, 6, 0, 6), Some(1));
    }

    #[test]
    fn range_texts() {
        assert_eq!(range_text(12, 12), "Line 12");
        assert_eq!(range_text(12, 18), "Lines 12–18");
        assert_eq!(conflict_text(0, 3, 40, 52), "Conflict 1 of 3 · lines 40–52");
        assert_eq!(conflict_text(1, 2, 7, 7), "Conflict 2 of 2 · line 7");
        assert_eq!(range_spoken(12, 18), "lines 12 to 18");
        // A hunk that only deletes says where it was in the old file.
        let del = parse(b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -5,3 +4,0 @@\n-x\n-y\n-z\n");
        assert_eq!(del[0].hunks[0].range(), (5, 7));
        assert_eq!(range_text(del[0].hunks[0].range().0, del[0].hunks[0].range().1), "Lines 5–7");
        let one = parse(b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -0,0 +1 @@\n+x\n");
        assert_eq!(one[0].hunks[0].range(), (1, 1));
    }

    #[test]
    fn a_hunk_is_staged_alone() {
        let f = &parse(TWO.as_bytes())[0];
        let p = patch(f, "a.txt", &f.chosen(&Pick::Hunk(1)), Apply::Stage).unwrap();
        assert_eq!(
            String::from_utf8(p).unwrap(),
            "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -10,3 +10,4 @@\n j\n k\n+K\n l\n"
        );
        let p = patch(f, "a.txt", &f.chosen(&Pick::Hunk(0)), Apply::Unstage).unwrap();
        assert!(String::from_utf8(p).unwrap().ends_with("@@ -1,4 +1,4 @@\n-a\n+A\n b\n c\n d\n"));
    }

    #[test]
    fn selected_lines_take_only_their_side() {
        // Three added lines; the middle one selected on the new side.
        let p = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,5 @@\n x\n+1\n+2\n+3\n y\n";
        let f = &parse(p)[0];
        let chosen = f.chosen(&Pick::Lines { side: Side::New, start: 2, end: 2 });
        assert_eq!(chosen, [(0, 2)]);
        let out = String::from_utf8(patch(f, "a", &chosen, Apply::Stage).unwrap()).unwrap();
        assert!(out.ends_with("@@ -1,2 +1,3 @@\n x\n+2\n y\n"), "{out}");
        // On the old side nothing is deleted there.
        assert_eq!(f.chosen(&Pick::Lines { side: Side::Old, start: 0, end: 1 }), []);
        // Unstaging the middle one: the others become context.
        let out = String::from_utf8(patch(f, "a", &chosen, Apply::Unstage).unwrap()).unwrap();
        assert!(out.ends_with("@@ -1,4 +1,5 @@\n x\n 1\n+2\n 3\n y\n"), "{out}");
    }

    #[test]
    fn later_hunks_shift_by_what_earlier_ones_change() {
        let p = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,1 +1,3 @@\n x\n+1\n+2\n@@ -9,1 +11,2 @@\n y\n+3\n";
        let f = &parse(p)[0];
        let all = [f.chosen(&Pick::Hunk(0)), f.chosen(&Pick::Hunk(1))].concat();
        let out = String::from_utf8(patch(f, "a", &all, Apply::Stage).unwrap()).unwrap();
        assert!(out.contains("@@ -9,1 +11,2 @@"), "{out}");
        // Only the second, first left out: no shift.
        let out = String::from_utf8(patch(f, "a", &f.chosen(&Pick::Hunk(1)), Apply::Stage).unwrap()).unwrap();
        assert!(out.contains("@@ -9,1 +9,2 @@"), "{out}");
    }

    #[test]
    fn new_and_deleted_files() {
        let new = b"diff --git a/n b/n\nnew file mode 100755\nindex 0000000..1111111\n--- /dev/null\n+++ b/n\n@@ -0,0 +1,2 @@\n+a\n+b\n";
        let f = &parse(new)[0];
        assert!(f.new_file);
        let one = String::from_utf8(patch(f, "n", &[(0, 1)], Apply::Stage).unwrap()).unwrap();
        assert_eq!(one, "diff --git a/n b/n\n--- a/n\n+++ b/n\n@@ -0,0 +1,1 @@\n+b\n");
        // Discarding all of an untracked file deletes it; part of it keeps it.
        let all = String::from_utf8(patch(f, "n", &f.chosen(&Pick::Hunk(0)), Apply::Discard).unwrap()).unwrap();
        assert!(all.starts_with("diff --git a/n b/n\nnew file mode 100755\n--- /dev/null\n+++ b/n\n"), "{all}");
        let part = String::from_utf8(patch(f, "n", &[(0, 0)], Apply::Discard).unwrap()).unwrap();
        assert!(part.ends_with("--- a/n\n+++ b/n\n@@ -1,1 +1,2 @@\n+a\n b\n"), "{part}");

        let gone = b"diff --git a/d b/d\ndeleted file mode 100644\n--- a/d\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b\n";
        let f = &parse(gone)[0];
        let part = String::from_utf8(patch(f, "d", &[(0, 0)], Apply::Stage).unwrap()).unwrap();
        assert!(part.ends_with("--- a/d\n+++ b/d\n@@ -1,2 +1,1 @@\n-a\n b\n"), "{part}");
        let all = String::from_utf8(patch(f, "d", &f.chosen(&Pick::Hunk(0)), Apply::Stage).unwrap()).unwrap();
        assert!(all.contains("deleted file mode 100644\n--- a/d\n+++ /dev/null\n@@ -1,2 +0,0 @@"), "{all}");
    }

    #[test]
    fn headers_are_counted_across_files() {
        // nsh numbers a multi-file patch's hunk headers across its files;
        // each file's hunks keep their own place and count.
        let p = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@ fn a\n-x\n+y\n@@ -9 +9 @@ fn b\n-x\n+y\n\
diff --git a/p.png b/p.png\nBinary files a/p.png and b/p.png differ\n\
diff --git a/c b/c\n--- a/c\n+++ b/c\n@@ -3 +3 @@ fn c\n-x\n+y\n";
        let files = parse(p);
        assert_eq!(files.len(), 3);
        assert_eq!(locate(&files, 0), Some((0, 0, 2)));
        assert_eq!(locate(&files, 1), Some((0, 1, 2)));
        assert_eq!(locate(&files, 2), Some((2, 0, 1)));
        assert_eq!(files[2].hunks[0].context, "fn c");
        assert_eq!(locate(&files, 3), None);
    }

    #[test]
    fn no_newline_markers_stay_with_their_lines() {
        let p = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1,2 @@\n-x\n\\ No newline at end of file\n+x\n+y\n\\ No newline at end of file\n";
        let f = &parse(p)[0];
        assert!(f.hunks[0].lines[0].no_newline && f.hunks[0].lines[2].no_newline);
        // Staging only `y`: `x` gains its newline so `y` can follow it.
        let out = String::from_utf8(patch(f, "a", &[(0, 2)], Apply::Stage).unwrap()).unwrap();
        assert!(out.ends_with("@@ -1,1 +1,2 @@\n-x\n\\ No newline at end of file\n+x\n+y\n\\ No newline at end of file\n"), "{out}");
    }

    #[test]
    fn crlf_lines_keep_their_carriage_returns() {
        let p = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n x\r\n-y\r\n+Y\r\n";
        let f = &parse(p)[0];
        let out = patch(f, "a", &f.chosen(&Pick::Hunk(0)), Apply::Stage).unwrap();
        assert!(out.ends_with(b" x\r\n-y\r\n+Y\r\n"));
    }

    #[test]
    fn whole_file_cases_are_refused() {
        let renamed = b"diff --git a/a b/b\nsimilarity index 90%\nrename from a\nrename to b\n--- a/a\n+++ b/b\n@@ -1 +1 @@\n-x\n+y\n";
        assert_eq!(parse(renamed)[0].refusal(), Some(Refusal::Renamed));
        let binary = b"diff --git a/p.png b/p.png\nindex 1..2 100644\nBinary files a/p.png and b/p.png differ\n";
        assert_eq!(parse(binary)[0].refusal(), Some(Refusal::Binary));
        let mode = b"diff --git a/s b/s\nold mode 100644\nnew mode 100755\n";
        assert_eq!(parse(mode)[0].refusal(), Some(Refusal::ModeOnly));
        let sub = b"diff --git a/m b/m\nindex 1..2 160000\n--- a/m\n+++ b/m\n@@ -1 +1 @@\n-Subproject commit 1\n+Subproject commit 2\n";
        assert_eq!(parse(sub)[0].refusal(), Some(Refusal::Submodule));
        assert_eq!(Refusal::Renamed.message(), "Renamed: unstage the whole file to split it");
        assert!(patch(&parse(binary)[0], "p.png", &[(0, 0)], Apply::Stage).is_none());
    }

    #[test]
    fn odd_paths_are_quoted() {
        assert_eq!(quoted("a/", "plain name.txt"), "a/plain name.txt");
        assert_eq!(quoted("a/", "é.txt"), "\"a/\\303\\251.txt\"");
        assert_eq!(quoted("b/", "q\"x"), "\"b/q\\\"x\"");
    }

    const CONFLICT: &str = "one\r\ntwo\r\n<<<<<<< HEAD\r\nmain line\r\n=======\r\nfeature line\r\nmore\r\n>>>>>>> feature/x\r\nend\r\n";

    #[test]
    fn conflict_regions_and_takes() {
        let r = regions(CONFLICT.as_bytes());
        assert_eq!(r, [Region { start: 2, ours: 3..4, theirs: 5..7, end: 7 }]);
        let ours = take(CONFLICT.as_bytes(), 0, Take::Ours).unwrap();
        assert_eq!(ours, b"one\r\ntwo\r\nmain line\r\nend\r\n");
        let theirs = take(CONFLICT.as_bytes(), 0, Take::Theirs).unwrap();
        assert_eq!(theirs, b"one\r\ntwo\r\nfeature line\r\nmore\r\nend\r\n");
        let both = take(CONFLICT.as_bytes(), 0, Take::Both).unwrap();
        assert_eq!(both, b"one\r\ntwo\r\nmain line\r\nfeature line\r\nmore\r\nend\r\n");
        assert!(take(CONFLICT.as_bytes(), 1, Take::Ours).is_none());
        // diff3: the base part is left out.
        let diff3 = b"<<<<<<< ours\na\n||||||| base\nb\n=======\nc\n>>>>>>> theirs\n";
        assert_eq!(take(diff3, 0, Take::Ours).unwrap(), b"a\n");
        assert_eq!(take(diff3, 0, Take::Theirs).unwrap(), b"c\n");
    }

    #[test]
    fn a_conflict_reads_as_a_diff() {
        let p = conflict_patch("a.txt", CONFLICT.as_bytes());
        assert_eq!(
            p,
            "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1,3 +4,4 @@ 3-8\n one\n two\n-main line\n+feature line\n+more\n"
        );
        let f = &parse(p.as_bytes())[0];
        assert_eq!(f.hunks.len(), 1);
        assert_eq!(conflict_range(&f.hunks[0]), Some((3, 8)));
        assert!(conflict_patch("a", b"clean\n").ends_with("+++ b/a\n"));
    }
}
