//! A repository's commit statistics, for the Insights page
//! (docs/design/insights.md): one `git log` pass, its authors merged by
//! the repository's `.mailmap` (`%aN`, `%aE`), aggregated into totals,
//! commits by week or month, the top authors and a weekday by hour
//! heatmap in each author's own local time (`%ad`). Plain Rust: no nsh.

use std::collections::HashMap;
use std::path::Path;

use crate::git::{self, Stop};
use crate::lines::Lines;

/// How far back the page looks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Range {
    #[default]
    All,
    Year,
    Days90,
    Days30,
}

impl Range {
    /// In the order the chooser shows them.
    pub const ALL: [Range; 4] = [Range::All, Range::Year, Range::Days90, Range::Days30];

    pub fn label(self) -> &'static str {
        match self {
            Range::All => "All time",
            Range::Year => "1 year",
            Range::Days90 => "90 days",
            Range::Days30 => "30 days",
        }
    }

    /// How many days back, or `None` for all of the history.
    /// The range in a sentence: "in the last year", "in the last 90 days".
    pub fn phrase(self) -> &'static str {
        match self {
            Range::All => "at all",
            Range::Year => "in the last year",
            Range::Days90 => "in the last 90 days",
            Range::Days30 => "in the last 30 days",
        }
    }

    pub fn days(self) -> Option<i64> {
        match self {
            Range::All => None,
            Range::Year => Some(365),
            Range::Days90 => Some(90),
            Range::Days30 => Some(30),
        }
    }

    /// The first second counted, `now` being seconds since the epoch.
    pub fn since(self, now: i64) -> Option<i64> {
        self.days().map(|d| now - d * DAY)
    }
}

/// Which commits are counted: those reachable from HEAD, or from every
/// branch, tag and remote branch.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Reach {
    #[default]
    Current,
    All,
}

impl Reach {
    pub const ALL: [Reach; 2] = [Reach::Current, Reach::All];

    pub fn label(self) -> &'static str {
        match self {
            Reach::Current => "Current branch",
            Reach::All => "All branches",
        }
    }

    fn rev(self) -> &'static str {
        match self {
            Reach::Current => "HEAD",
            Reach::All => "--all",
        }
    }
}

const DAY: i64 = 86_400;

/// One commit a line: its sha and its parents (their count says a merge),
/// the author's name and e-mail after `.mailmap`, the time, and the
/// author's local date, weekday (1 Monday … 7 Sunday) and hour.
pub const FORMAT: &str = "--format=%H%x1f%P%x1f%aN%x1f%aE%x1f%at%x1f%ad";
pub const DATE: &str = "--date=format:%Y-%m-%d %u %H";

/// `git log`'s arguments for `range` and `reach` at `now`.
pub fn log_args(range: Range, reach: Reach, now: i64) -> Vec<String> {
    let mut args = vec!["log".to_owned(), "--use-mailmap".to_owned(), FORMAT.to_owned(), DATE.to_owned()];
    if let Some(since) = range.since(now) {
        args.push(format!("--since=@{since}"));
    }
    args.push(reach.rev().to_owned());
    args.push("--".to_owned());
    args
}

/// One author, merged by e-mail (case aside) after `.mailmap`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Author {
    /// The name of their newest commit.
    pub name: String,
    pub email: String,
    pub commits: usize,
    /// The local dates (day numbers) of their oldest and newest commit
    /// counted.
    pub first: i32,
    pub latest: i32,
}

/// The author with the most commits in a bar or a heatmap cell.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Top {
    pub name: String,
    pub commits: usize,
}

/// What the Over time chart measures.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Measure {
    #[default]
    Commits,
    Lines,
}

/// How Most changed groups its paths.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Group {
    #[default]
    Files,
    Folders,
}

/// A commit that is not a merge, for the lines pass: its sha, the bar it
/// falls in and its author (an index of [`Stats::authors`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommitRef {
    pub sha: String,
    pub bucket: u32,
    pub author: u32,
}

/// A local branch's tip.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BranchTip {
    pub name: String,
    pub sha: String,
    pub time: i64,
    pub author: String,
    pub email: String,
}

/// The repository's branches and tags now, whatever the range.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Refs {
    /// Local branches, the newest tip first.
    pub local: Vec<BranchTip>,
    pub remote: usize,
    pub tags: usize,
    /// The newest tag's name and time.
    pub latest_tag: Option<(String, i64)>,
    /// Local branches whose tip is not read yet (they are not in `local`).
    pub unread: usize,
}

impl Refs {
    /// Every local branch has its tip.
    pub fn complete(&self) -> bool {
        self.unread == 0
    }

    /// How many local branches there are.
    pub fn local_count(&self) -> usize {
        self.local.len() + self.unread
    }
}

/// The chart's step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucketing {
    Week,
    Month,
}

/// One bar: the week (from its Monday) or month (from its first day) that
/// starts on `start`, a day number (days since 1970-01-01), and its count.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bucket {
    pub start: i32,
    pub count: usize,
    pub top: Option<Top>,
}

/// What the Insights page shows.
#[derive(Clone, PartialEq, Debug)]
pub struct Stats {
    pub commits: usize,
    /// Every author, most commits first (a tie by name).
    pub authors: Vec<Author>,
    /// The local dates of the oldest and newest commit counted.
    pub first: Option<i32>,
    pub latest: Option<i32>,
    pub bucketing: Bucketing,
    /// Every week or month from the range's start (or the first commit)
    /// to now (or the last commit), empty ones included.
    pub buckets: Vec<Bucket>,
    /// Commits by weekday (0 Monday … 6 Sunday) and hour, in the author's
    /// local time.
    pub heat: [[usize; 24]; 7],
    /// The author with the most commits in each heatmap cell.
    pub heat_top: Box<[[Option<Top>; 24]; 7]>,
    /// Commits with more than one parent.
    pub merges: usize,
    /// The commits that are not merges, newest first, for the lines pass.
    pub commit_refs: Vec<CommitRef>,
    /// Seconds since the epoch when it was read.
    pub now: i64,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            commits: 0,
            authors: Vec::new(),
            first: None,
            latest: None,
            bucketing: Bucketing::Week,
            buckets: Vec::new(),
            heat: [[0; 24]; 7],
            heat_top: Box::new(std::array::from_fn(|_| std::array::from_fn(|_| None))),
            merges: 0,
            commit_refs: Vec::new(),
            now: 0,
        }
    }
}

/// One parsed line.
struct Line<'a> {
    sha: &'a str,
    merge: bool,
    name: &'a str,
    email: &'a str,
    time: i64,
    day: i32,
    weekday: usize,
    hour: usize,
}

fn parse_line(line: &str) -> Option<Line<'_>> {
    let mut parts = line.split('\x1f');
    let sha = parts.next()?;
    let merge = parts.next()?.split_whitespace().count() > 1;
    let name = parts.next()?;
    let email = parts.next()?;
    let time = parts.next()?.trim().parse().ok()?;
    let mut date = parts.next()?.split(' ');
    let ymd = date.next()?;
    let weekday: usize = date.next()?.parse().ok()?;
    let hour: usize = date.next()?.trim().parse().ok()?;
    let mut ymd = ymd.split('-');
    let (y, m, d) = (ymd.next()?.parse().ok()?, ymd.next()?.parse().ok()?, ymd.next()?.parse().ok()?);
    if !(1..=7).contains(&weekday) || hour > 23 {
        return None;
    }
    Some(Line { sha, merge, name, email, time, day: days_from_civil(y, m, d), weekday: weekday - 1, hour })
}

/// The author with the most commits among `counts` (author, commits), a
/// tie by name.
fn top_of(counts: &[(usize, usize)], names: &[(String, String)]) -> Option<Top> {
    counts
        .iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| names[b.0].0.to_lowercase().cmp(&names[a.0].0.to_lowercase())))
        .map(|&(a, n)| Top { name: names[a].0.clone(), commits: n })
}

/// `git log` in [`FORMAT`] and [`DATE`] (newest first), aggregated:
/// commits before `since` are left out, and the buckets run to `now`'s
/// day when a range is set.
pub fn aggregate(log: &str, since: Option<i64>, now: i64) -> Stats {
    let mut stats = Stats { now, ..Stats::default() };
    // Authors in the order first met, until sorted.
    let mut authors: HashMap<String, usize> = HashMap::new();
    let mut met: Vec<Author> = Vec::new();
    let mut who: Vec<(String, String)> = Vec::new();
    // Per commit: author (as met), day, weekday, hour, and the sha of one
    // that is not a merge.
    let mut each: Vec<(usize, i32, usize, usize, Option<&str>)> = Vec::new();
    let (mut oldest, mut newest) = (None::<(i64, i32)>, None::<(i64, i32)>);
    for line in log.lines().filter_map(parse_line) {
        if since.is_some_and(|s| line.time < s) {
            continue;
        }
        stats.commits += 1;
        if line.merge {
            stats.merges += 1;
        }
        let key = line.email.to_lowercase();
        let i = *authors.entry(key).or_insert_with(|| {
            met.push(Author { name: line.name.to_owned(), email: line.email.to_owned(), commits: 0, first: line.day, latest: line.day });
            who.push((line.name.to_owned(), line.email.to_owned()));
            met.len() - 1
        });
        let a = &mut met[i];
        a.commits += 1;
        a.first = a.first.min(line.day);
        a.latest = a.latest.max(line.day);
        stats.heat[line.weekday][line.hour] += 1;
        each.push((i, line.day, line.weekday, line.hour, (!line.merge).then_some(line.sha)));
        if oldest.is_none_or(|(t, _)| line.time < t) {
            oldest = Some((line.time, line.day));
        }
        if newest.is_none_or(|(t, _)| line.time > t) {
            newest = Some((line.time, line.day));
        }
    }
    // Most commits first, a tie by name; `rank` maps the met order to it.
    let mut order: Vec<usize> = (0..met.len()).collect();
    order.sort_by(|&a, &b| met[b].commits.cmp(&met[a].commits).then_with(|| met[a].name.to_lowercase().cmp(&met[b].name.to_lowercase())));
    let mut rank = vec![0usize; met.len()];
    for (r, &m) in order.iter().enumerate() {
        rank[m] = r;
    }
    stats.authors = order.iter().map(|&m| met[m].clone()).collect();
    stats.first = oldest.map(|(_, d)| d);
    stats.latest = newest.map(|(_, d)| d);
    // The heatmap's top authors.
    let mut cells: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for &(a, _, wd, h, _) in &each {
        let cell = cells.entry((wd, h)).or_default();
        match cell.iter_mut().find(|(x, _)| *x == a) {
            Some(e) => e.1 += 1,
            None => cell.push((a, 1)),
        }
    }
    for ((wd, h), counts) in cells {
        stats.heat_top[wd][h] = top_of(&counts, &who);
    }
    let (Some(lo), Some(hi)) = (each.iter().map(|e| e.1).min(), each.iter().map(|e| e.1).max()) else { return stats };
    let (start, end) = match since {
        Some(s) => ((s.div_euclid(DAY) as i32).min(lo), (now.div_euclid(DAY) as i32).max(hi)),
        None => (lo, hi),
    };
    stats.bucketing = if end - start > 366 { Bucketing::Month } else { Bucketing::Week };
    let by = stats.bucketing;
    let first = bucket_start(start, by);
    let mut bars = vec![first];
    while let Some(&last) = bars.last() {
        let next = next_bucket(last, by);
        if next > end {
            break;
        }
        bars.push(next);
    }
    let mut counts = vec![0usize; bars.len()];
    let mut per: Vec<Vec<(usize, usize)>> = vec![Vec::new(); bars.len()];
    for &(a, day, _, _, sha) in &each {
        if let Ok(i) = bars.binary_search(&bucket_start(day, by)) {
            counts[i] += 1;
            match per[i].iter_mut().find(|(x, _)| *x == a) {
                Some(e) => e.1 += 1,
                None => per[i].push((a, 1)),
            }
            if let Some(sha) = sha {
                stats.commit_refs.push(CommitRef { sha: sha.to_owned(), bucket: i as u32, author: rank[a] as u32 });
            }
        }
    }
    stats.buckets =
        bars.into_iter().zip(counts).zip(per).map(|((start, count), per)| Bucket { start, count, top: top_of(&per, &who) }).collect();
    stats
}

/// Reads `root`'s statistics for `range` and `reach` at `now` (seconds
/// since the epoch). A repository with no commit has empty statistics.
/// The git it runs ends when `stop` is stopped.
///
/// # Errors
///
/// git's message, or `Stopped.`.
pub fn read(root: &Path, range: Range, reach: Reach, now: i64, stop: &Stop) -> Result<Stats, String> {
    let args = log_args(range, reach, now);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match git::git_stoppable(root, &args, stop) {
        Ok(out) => Ok(aggregate(&out, range.since(now), now)),
        // No commit yet: HEAD names nothing.
        Err(_) if !stop.is_stopped() && git::git(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() => Ok(Stats::default()),
        Err(e) => Err(e),
    }
}

/// The tips' arguments: the object, committer and tagger time, author.
const TIPS_FORMAT: &str = "--format=%(objectname)%1f%(committerdate:unix)%1f%(taggerdate:unix)%1f%(authoremail)%1f%(authorname)";

/// What a branch's tip commit, or a tag, says; immutable for its sha.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RefTip {
    /// The commit's committer time, or an annotated tag's tagger time.
    pub time: i64,
    pub author: String,
    pub email: String,
}

/// `git for-each-ref` in [`TIPS_FORMAT`] over the local branches and tags:
/// each object's [`RefTip`], to be kept by sha. Which refs there are comes
/// from the snapshot, not from here.
///
/// # Errors
///
/// git's message, or `Stopped.`.
pub fn read_tips(root: &Path, stop: &Stop) -> Result<HashMap<String, RefTip>, String> {
    let args = ["for-each-ref", TIPS_FORMAT, "refs/heads", "refs/tags"];
    git::git_stoppable(root, &args, stop).map(|out| parse_tips(&out))
}

pub fn parse_tips(out: &str) -> HashMap<String, RefTip> {
    let mut tips = HashMap::new();
    for line in out.lines() {
        let mut f = line.split('\x1f');
        let (Some(sha), Some(committed), Some(tagged), Some(email), Some(author)) = (f.next(), f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        let time = |t: &str| t.trim().parse::<i64>().ok();
        let at = time(tagged).or_else(|| time(committed)).unwrap_or(0);
        tips.insert(
            sha.to_owned(),
            RefTip { time: at, author: author.to_owned(), email: email.trim_start_matches('<').trim_end_matches('>').to_owned() },
        );
    }
    tips
}

/// The tips read, by object; `None` for one no read found.
pub type Tips = HashMap<String, Option<RefTip>>;

/// The objects of `local` and `tags` that `known` has no entry for.
pub fn missing_tips(local: &[git::Ref], tags: &[git::Ref], known: &Tips) -> Vec<String> {
    let mut out: Vec<String> = local.iter().chain(tags).map(|r| r.target.clone()).filter(|t| !known.contains_key(t)).collect();
    out.sort();
    out.dedup();
    out
}

/// The branches and tags of the snapshot's refs, with what `tips` knows of
/// their tips: a branch or tag with no known tip counts, but takes no part
/// in the newest-first rows, Stale or the latest tag.
pub fn refs_of(local: &[git::Ref], remote: usize, tags: &[git::Ref], tips: &Tips) -> Refs {
    let tip = |sha: &str| tips.get(sha).and_then(Option::as_ref);
    let mut refs = Refs { remote, tags: tags.len(), ..Refs::default() };
    for r in local {
        match tip(&r.target) {
            Some(t) => refs.local.push(BranchTip {
                name: r.name.clone(),
                sha: r.target.clone(),
                time: t.time,
                author: t.author.clone(),
                email: t.email.clone(),
            }),
            None => refs.unread += 1,
        }
    }
    for r in tags {
        if let Some(t) = tip(&r.target)
            && refs.latest_tag.as_ref().is_none_or(|(_, at)| t.time > *at)
        {
            refs.latest_tag = Some((r.name.clone(), t.time));
        }
    }
    refs.local.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.name.cmp(&b.name)));
    refs
}

impl Refs {
    /// Local branches whose tip is more than 90 days old at `now`.
    pub fn stale(&self, now: i64) -> usize {
        self.local.iter().filter(|b| now - b.time > 90 * DAY).count()
    }
}

impl Stats {
    /// The `n` authors with the most commits.
    pub fn top(&self, n: usize) -> &[Author] {
        &self.authors[..self.authors.len().min(n)]
    }

    /// An author's share of the commits, 0 to 1.
    pub fn share(&self, author: &Author) -> f32 {
        if self.commits == 0 { 0.0 } else { author.commits as f32 / self.commits as f32 }
    }

    /// The most commits in one bar.
    pub fn bucket_max(&self) -> usize {
        self.buckets.iter().map(|b| b.count).max().unwrap_or(0)
    }

    /// The most commits in one heatmap cell.
    pub fn heat_max(&self) -> usize {
        self.heat.iter().flatten().copied().max().unwrap_or(0)
    }

    /// The commits made on weekday `d` (0 Monday).
    pub fn day_total(&self, d: usize) -> usize {
        self.heat[d].iter().sum()
    }

    /// The busiest heatmap cell: (weekday, hour, commits).
    pub fn busiest_hour(&self) -> Option<(usize, usize, usize)> {
        let mut best = None;
        for (d, hours) in self.heat.iter().enumerate() {
            for (h, &n) in hours.iter().enumerate() {
                if n > 0 && best.is_none_or(|(_, _, m)| n > m) {
                    best = Some((d, h, n));
                }
            }
        }
        best
    }

    /// What one bar stands for: `Week of 3 Mar 2025`, `Mar 2025`.
    pub fn bucket_label(&self, b: &Bucket) -> String {
        match self.bucketing {
            Bucketing::Week => format!("Week of {}", format_day(b.start)),
            Bucketing::Month => month_label(b.start),
        }
    }

    /// The chart in a sentence: `412 commits over 53 weeks; the busiest
    /// was the week of 3 Mar 2025, with 31.`
    pub fn chart_summary(&self) -> String {
        let unit = match self.bucketing {
            Bucketing::Week => "week",
            Bucketing::Month => "month",
        };
        let n = self.buckets.len();
        let over = format!("{} over {n} {unit}{}", commits_text(self.commits), if n == 1 { "" } else { "s" });
        match self.buckets.iter().max_by_key(|b| (b.count, -b.start)) {
            Some(b) if b.count > 0 => {
                let when = match self.bucketing {
                    Bucketing::Week => format!("the week of {}", format_day(b.start)),
                    Bucketing::Month => month_label(b.start),
                };
                format!("{over}; the busiest was {when}, with {}.", b.count)
            }
            _ => format!("{over}."),
        }
    }

    /// The heatmap in a sentence.
    pub fn heat_summary(&self) -> String {
        match self.busiest_hour() {
            Some((d, h, n)) => format!("Most commits are made on {}s at {h}:00 ({} in that hour).", WEEKDAYS[d], commits_text(n)),
            None => "No commits.".to_owned(),
        }
    }
}

/// What a datum's tip says, and a screen reader after it: a label (the
/// date or hour), a value and up to two notes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tip {
    pub label: String,
    pub value: String,
    pub notes: Vec<String>,
    /// The tip in one sentence, the datum's accessible value.
    pub spoken: String,
}

impl Tip {
    fn none(label: String) -> Self {
        let spoken = format!("{label}, no commits");
        Self { label, value: "No commits".to_owned(), notes: Vec::new(), spoken }
    }
}

/// `Most by Ann Lee, 12`, left out for a bucket of one commit.
fn most_by(top: Option<&Top>, commits: usize) -> Option<String> {
    top.filter(|_| commits > 1).map(|t| format!("Most by {}, {}", t.name, t.commits))
}

/// `Most by …` as a clause of a sentence.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

impl Stats {
    /// The tip of bar `i` for `measure`: `lines` is what is counted so far
    /// (none while counting, when the tip leaves lines out).
    pub fn bar_tip(&self, i: usize, measure: Measure, lines: Option<&Lines>) -> Option<Tip> {
        let b = self.buckets.get(i)?;
        let label = match self.bucketing {
            Bucketing::Week => self.bucket_label(b),
            Bucketing::Month => full_month_label(b.start),
        };
        if b.count == 0 {
            return Some(Tip::none(label));
        }
        let counted = lines.and_then(|l| l.buckets.get(i)).copied();
        let commits = commits_text(b.count);
        let top = most_by(b.top.as_ref(), b.count);
        let (value, lead) = match (measure, counted) {
            (Measure::Lines, Some((a, r))) => (format!("+{}  −{}", grouped(a), grouped(r)), Some(commits.clone())),
            (_, Some((a, r))) => (commits.clone(), Some(format!("+{} −{} lines", grouped(a), grouped(r)))),
            (_, None) => (commits.clone(), None),
        };
        let notes: Vec<String> = lead.into_iter().chain(top.clone()).collect();
        let said_lines = counted.map(|(a, r)| format!("plus {} minus {} lines", grouped(a), grouped(r)));
        let mut said = vec![label.clone()];
        match (measure, said_lines) {
            (Measure::Lines, Some(l)) => said.extend([l, commits]),
            (_, l) => said.extend(std::iter::once(commits).chain(l)),
        }
        said.extend(top.as_deref().map(lower_first));
        Some(Tip { label, value, notes, spoken: said.join(", ") })
    }

    /// The tip of the heatmap cell (weekday 0 Monday, hour).
    pub fn cell_tip(&self, d: usize, h: usize) -> Option<Tip> {
        let n = *self.heat.get(d)?.get(h)?;
        let label = format!("{}s, {h}:00–{}:00", WEEKDAYS[d], h + 1);
        if n == 0 {
            return Some(Tip::none(label));
        }
        let share = n as f32 / self.commits.max(1) as f32 * 100.0;
        let share = if share < 0.1 { "< 0.1 % of all".to_owned() } else { format!("{share:.1} % of all") };
        let top = most_by(self.heat_top[d][h].as_ref(), n);
        let notes: Vec<String> = std::iter::once(share.clone()).chain(top.clone()).collect();
        let mut said = vec![label.clone(), commits_text(n), share];
        said.extend(top.as_deref().map(lower_first));
        Some(Tip { label, value: commits_text(n), notes, spoken: said.join(", ") })
    }

    /// The Lines chart in a sentence: `+412,880 and −120,331 lines over 53
    /// weeks; the most was the week of 3 Mar 2025, +31,002 −4,180.`
    pub fn lines_summary(&self, lines: &Lines) -> String {
        let unit = match self.bucketing {
            Bucketing::Week => "week",
            Bucketing::Month => "month",
        };
        let n = self.buckets.len();
        let over =
            format!("+{} and −{} lines over {n} {unit}{}", grouped(lines.added), grouped(lines.removed), if n == 1 { "" } else { "s" });
        let most = lines.buckets.iter().enumerate().max_by_key(|(i, (a, r))| (a + r, std::cmp::Reverse(*i)));
        match most.filter(|(_, (a, r))| a + r > 0) {
            Some((i, (a, r))) => {
                let b = &self.buckets[i];
                let when = match self.bucketing {
                    Bucketing::Week => format!("the week of {}", format_day(b.start)),
                    Bucketing::Month => month_label(b.start),
                };
                format!("{over}; the most was {when}, +{} −{}.", grouped(*a), grouped(*r))
            }
            None => format!("{over}."),
        }
    }

    /// The span an author's commits cover: `4 Jan 2022 – 3 days ago`.
    pub fn author_span(&self, a: &Author) -> String {
        format!("{} – {}", format_day(a.first), day_age(self.now, a.latest))
    }
}

/// `March 2025`.
pub fn full_month_label(day: i32) -> String {
    const FULL: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (y, m, _) = civil_from_days(day);
    format!("{} {y}", FULL[(m - 1) as usize])
}

/// A count as a row shows it: `8,123`, then `412k` and `12.3M` from 10,000.
pub fn compact(n: usize) -> String {
    match n {
        0..=9_999 => grouped(n),
        10_000..=9_999_999 => format!("{}k", (n as f64 / 1000.0).round() as usize),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

/// A count as a figure shows it: grouped, compacted above 9,999,999
/// (`12.3 M`).
pub fn figure_number(n: usize) -> String {
    if n > 9_999_999 { format!("{:.1} M", n as f64 / 1_000_000.0) } else { grouped(n) }
}

/// How long before `now` (seconds) a time was: `3 days ago`, or its date
/// past 30 days.
pub fn age(now: i64, time: i64) -> String {
    day_age(now, time.div_euclid(DAY) as i32)
}

/// [`age`] of a day number.
pub fn day_age(now: i64, day: i32) -> String {
    let days = now.div_euclid(DAY) as i32 - day;
    match days {
        i32::MIN..=0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        2..=30 => format!("{days} days ago"),
        _ => format_day(day),
    }
}

/// The weekdays from Monday.
pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `1 commit`, `8,123 commits`.
pub fn commits_text(n: usize) -> String {
    if n == 1 { "1 commit".to_owned() } else { format!("{} commits", grouped(n)) }
}

/// `8123` as `8,123`.
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A day number as `3 Mar 2025`.
pub fn format_day(day: i32) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{d} {} {y}", MONTHS[(m - 1) as usize])
}

/// The month a day falls in: `Mar 2025`.
pub fn month_label(day: i32) -> String {
    let (y, m, _) = civil_from_days(day);
    format!("{} {y}", MONTHS[(m - 1) as usize])
}

/// The first day of the week (Monday) or month `day` is in.
pub fn bucket_start(day: i32, by: Bucketing) -> i32 {
    match by {
        // 1970-01-01 was a Thursday: three days after a Monday.
        Bucketing::Week => day - (day + 3).rem_euclid(7),
        Bucketing::Month => {
            let (y, m, _) = civil_from_days(day);
            days_from_civil(y, m, 1)
        }
    }
}

fn next_bucket(start: i32, by: Bucketing) -> i32 {
    match by {
        Bucketing::Week => start + 7,
        Bucketing::Month => {
            let (y, m, _) = civil_from_days(start);
            if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) }
        }
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = m as i32;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day number: (year, month, day).
pub fn civil_from_days(z: i32) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i32::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line as git writes it: the author's local date and weekday, and
    /// the hour.
    fn line(name: &str, email: &str, y: i32, m: u32, d: u32, hour: u32) -> String {
        commit_line(name, email, y, m, d, hour, "p1")
    }

    fn commit_line(name: &str, email: &str, y: i32, m: u32, d: u32, hour: u32, parents: &str) -> String {
        let day = days_from_civil(y, m, d);
        let weekday = (day + 3).rem_euclid(7) + 1;
        let time = i64::from(day) * DAY + i64::from(hour) * 3600;
        let sha = format!("{y}{m:02}{d:02}{hour:02}{email}");
        format!("{sha}\x1f{parents}\x1f{name}\x1f{email}\x1f{time}\x1f{y:04}-{m:02}-{d:02} {weekday} {hour:02}\n")
    }

    #[test]
    fn dates_round_trip_and_know_their_weekday() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        for day in [-800, 0, 59, 60, 11_016, 19_722, 20_088, 30_000] {
            let (y, m, d) = civil_from_days(day);
            assert_eq!(days_from_civil(y, m, d), day);
        }
        // 2024-01-01 was a Monday: its week starts on it.
        let monday = days_from_civil(2024, 1, 1);
        assert_eq!(bucket_start(monday, Bucketing::Week), monday);
        assert_eq!(bucket_start(days_from_civil(2024, 1, 7), Bucketing::Week), monday);
        assert_eq!(bucket_start(days_from_civil(2024, 1, 8), Bucketing::Week), monday + 7);
        assert_eq!(format_day(monday), "1 Jan 2024");
        assert_eq!(month_label(days_from_civil(2025, 3, 19)), "Mar 2025");
    }

    #[test]
    fn weeks_bucket_across_a_year_boundary() {
        // Tue 31 Dec 2024 and Thu 2 Jan 2025 share the week of Mon 30 Dec;
        // Mon 6 Jan 2025 starts the next.
        let log = [
            line("A", "a@x", 2025, 1, 6, 9),
            line("A", "a@x", 2025, 1, 2, 9),
            line("A", "a@x", 2024, 12, 31, 9),
            line("A", "a@x", 2024, 12, 20, 9),
        ]
        .concat();
        let s = aggregate(&log, None, 0);
        assert_eq!(s.bucketing, Bucketing::Week);
        let shown: Vec<(String, usize)> = s.buckets.iter().map(|b| (format_day(b.start), b.count)).collect();
        assert_eq!(shown, [("16 Dec 2024".into(), 1), ("23 Dec 2024".into(), 0), ("30 Dec 2024".into(), 2), ("6 Jan 2025".into(), 1)]);
        assert_eq!(s.bucket_max(), 2);
        assert_eq!(s.first, Some(days_from_civil(2024, 12, 20)));
        assert_eq!(s.latest, Some(days_from_civil(2025, 1, 6)));
    }

    #[test]
    fn over_a_year_it_buckets_by_month() {
        let log = [line("A", "a@x", 2025, 2, 3, 9), line("A", "a@x", 2024, 12, 31, 9), line("A", "a@x", 2023, 11, 15, 9)].concat();
        let s = aggregate(&log, None, 0);
        assert_eq!(s.bucketing, Bucketing::Month);
        assert_eq!(s.buckets.len(), 16, "Nov 2023 to Feb 2025");
        assert_eq!(month_label(s.buckets[0].start), "Nov 2023");
        assert_eq!(s.buckets[0].count, 1);
        // December 2024 then January 2025 (empty), across the year.
        assert_eq!((month_label(s.buckets[13].start), s.buckets[13].count), ("Dec 2024".into(), 1));
        assert_eq!((month_label(s.buckets[14].start), s.buckets[14].count), ("Jan 2025".into(), 0));
        assert_eq!((month_label(s.buckets[15].start), s.buckets[15].count), ("Feb 2025".into(), 1));
        assert_eq!(s.bucket_label(&s.buckets[15]), "Feb 2025");
    }

    #[test]
    fn authors_merge_by_email_case_aside_most_commits_first() {
        let log = [
            line("Bo", "bo@x", 2025, 1, 6, 9),
            line("Ann Lee", "Ann@X", 2025, 1, 5, 9),
            line("Ann", "ann@x", 2025, 1, 4, 9),
            line("Cy", "cy@x", 2025, 1, 3, 9),
            line("Ann", "ann@x", 2025, 1, 2, 9),
        ]
        .concat();
        let s = aggregate(&log, None, 0);
        assert_eq!(s.commits, 5);
        let names: Vec<(&str, usize)> = s.authors.iter().map(|a| (a.name.as_str(), a.commits)).collect();
        // The newest commit's name; a tie by name.
        assert_eq!(names, [("Ann Lee", 3), ("Bo", 1), ("Cy", 1)]);
        assert_eq!(s.top(2).len(), 2);
        assert!((s.share(&s.authors[0]) - 0.6).abs() < 1e-6);
    }

    #[test]
    fn the_heatmap_counts_weekday_and_hour_in_local_time() {
        // Mon 6 Jan 2025 at 9 twice, Sun 5 Jan at 23 once.
        let log = [line("A", "a@x", 2025, 1, 6, 9), line("A", "a@x", 2025, 1, 6, 9), line("A", "a@x", 2025, 1, 5, 23)].concat();
        let s = aggregate(&log, None, 0);
        assert_eq!(s.heat[0][9], 2);
        assert_eq!(s.heat[6][23], 1);
        assert_eq!(s.heat.iter().flatten().sum::<usize>(), 3);
        assert_eq!(s.heat_max(), 2);
        assert_eq!(s.day_total(0), 2);
        assert_eq!(s.busiest_hour(), Some((0, 9, 2)));
        assert_eq!(s.heat_summary(), "Most commits are made on Mondays at 9:00 (2 commits in that hour).");
        // A line git did not write as asked is skipped.
        assert_eq!(aggregate("garbage\nsha\x1fp\x1fA\x1fa\x1f1\x1f2025-01-06 9 25\n", None, 0).commits, 0);
    }

    #[test]
    fn a_range_leaves_older_commits_out_and_runs_to_now() {
        let now = i64::from(days_from_civil(2025, 3, 31)) * DAY + 12 * 3600;
        let log = [line("A", "a@x", 2025, 3, 20, 9), line("B", "b@x", 2025, 3, 5, 9), line("C", "c@x", 2024, 1, 1, 9)].concat();
        let all = aggregate(&log, Range::All.since(now), now);
        assert_eq!((all.commits, all.authors.len()), (3, 3));
        let month = aggregate(&log, Range::Days30.since(now), now);
        assert_eq!((month.commits, month.authors.len()), (2, 2));
        assert_eq!(month.bucketing, Bucketing::Week);
        // From the week 30 days back to this week.
        assert_eq!(format_day(month.buckets[0].start), "24 Feb 2025");
        assert_eq!(format_day(month.buckets.last().unwrap().start), "31 Mar 2025");
        assert_eq!(month.buckets.iter().map(|b| b.count).sum::<usize>(), 2);
        assert_eq!(month.first, Some(days_from_civil(2025, 3, 5)));
        assert_eq!(aggregate(&log, Range::Days90.since(now), now).commits, 2);
        assert_eq!(aggregate(&log, Range::Year.since(now), now).commits, 2);
        assert_eq!(log_args(Range::Days30, Reach::All, now).iter().filter(|a| a.starts_with("--since=@")).count(), 1);
        assert!(log_args(Range::All, Reach::Current, now).ends_with(&["HEAD".to_owned(), "--".to_owned()]));
    }

    #[test]
    fn sentences_for_the_charts() {
        let log = [line("A", "a@x", 2025, 1, 7, 9), line("A", "a@x", 2025, 1, 6, 9), line("A", "a@x", 2024, 12, 31, 9)].concat();
        let s = aggregate(&log, None, 0);
        assert_eq!(s.chart_summary(), "3 commits over 2 weeks; the busiest was the week of 6 Jan 2025, with 2.");
        assert_eq!(Stats::default().chart_summary(), "0 commits over 0 weeks.");
        assert_eq!(grouped(8123), "8,123");
        assert_eq!(grouped(123), "123");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(commits_text(1), "1 commit");
    }

    #[test]
    fn merges_authors_spans_tops_and_the_lines_pass_commits() {
        let log = [
            line("Ann", "ann@x", 2025, 1, 7, 9),
            commit_line("Ann", "ann@x", 2025, 1, 7, 10, "p1 p2"),
            line("Bo", "bo@x", 2025, 1, 6, 9),
            line("Ann", "ann@x", 2025, 1, 6, 9),
            line("Ann", "ann@x", 2024, 12, 2, 9),
        ]
        .concat();
        let s = aggregate(&log, None, i64::from(days_from_civil(2025, 1, 9)) * DAY);
        assert_eq!((s.commits, s.merges), (5, 1));
        // The merge is not in the lines pass.
        assert_eq!(s.commit_refs.len(), 4);
        assert_eq!(s.authors[0].name, "Ann");
        assert_eq!((s.authors[0].first, s.authors[0].latest), (days_from_civil(2024, 12, 2), days_from_civil(2025, 1, 7)));
        assert_eq!(s.author_span(&s.authors[0]), "2 Dec 2024 – 2 days ago");
        // Mon 6 Jan: Ann 1, Bo 1: a tie goes to the name that sorts first.
        let week = s.buckets.iter().find(|b| b.start == days_from_civil(2025, 1, 6)).unwrap();
        assert_eq!((week.count, week.top.clone()), (4, Some(Top { name: "Ann".into(), commits: 3 })));
        assert_eq!(s.heat_top[0][9], Some(Top { name: "Ann".into(), commits: 2 }));
        // Every non-merge commit points at its own bar and author.
        let r = s.commit_refs.iter().find(|c| c.sha.contains("bo@x")).unwrap();
        assert_eq!((s.authors[r.author as usize].name.as_str(), s.buckets[r.bucket as usize].start), ("Bo", days_from_civil(2025, 1, 6)));
    }

    #[test]
    fn tips_say_the_datum_in_the_designs_words() {
        let log = [
            line("Ann Lee", "ann@x", 2025, 3, 4, 14),
            line("Ann Lee", "ann@x", 2025, 3, 5, 14),
            line("Bo", "bo@x", 2025, 3, 4, 14),
            line("Bo", "bo@x", 2025, 3, 20, 9),
        ]
        .concat();
        let s = aggregate(&log, None, 0);
        let week = s.buckets.iter().position(|b| b.start == days_from_civil(2025, 3, 3)).unwrap();
        let tip = s.bar_tip(week, Measure::Commits, None).unwrap();
        assert_eq!((tip.label.as_str(), tip.value.as_str()), ("Week of 3 Mar 2025", "3 commits"));
        assert_eq!(tip.notes, ["Most by Ann Lee, 2"]);
        let mut lines = Lines { buckets: vec![(0, 0); s.buckets.len()], ..Lines::default() };
        lines.buckets[week] = (1204, 380);
        let tip = s.bar_tip(week, Measure::Commits, Some(&lines)).unwrap();
        assert_eq!(tip.notes, ["+1,204 −380 lines", "Most by Ann Lee, 2"]);
        assert_eq!(tip.spoken, "Week of 3 Mar 2025, 3 commits, plus 1,204 minus 380 lines, most by Ann Lee, 2");
        let tip = s.bar_tip(week, Measure::Lines, Some(&lines)).unwrap();
        assert_eq!((tip.value.as_str(), tip.notes[0].as_str()), ("+1,204  −380", "3 commits"));
        // A bar of one commit names no top author; an empty one says so.
        let last = s.buckets.len() - 1;
        assert_eq!(s.bar_tip(last, Measure::Commits, None).unwrap().notes.len(), 0);
        let empty = s.buckets.iter().position(|b| b.count == 0).unwrap();
        assert_eq!(s.bar_tip(empty, Measure::Commits, None).unwrap().value, "No commits");
        // Tuesday 4 Mar 14:00: two commits, half of all.
        let cell = s.cell_tip(1, 14).unwrap();
        assert_eq!((cell.label.as_str(), cell.value.as_str()), ("Tuesdays, 14:00–15:00", "2 commits"));
        assert_eq!(cell.notes, ["50.0 % of all", "Most by Ann Lee, 1"]);
        assert_eq!(s.cell_tip(6, 3).unwrap().label, "Sundays, 3:00–4:00");
        assert_eq!(full_month_label(days_from_civil(2025, 3, 19)), "March 2025");
        assert_eq!((compact(412_000), compact(9_999), compact(12_300_000)), ("412k".to_owned(), "9,999".to_owned(), "12.3M".to_owned()));
        assert_eq!(figure_number(12_345_678), "12.3 M");
        let now = i64::from(days_from_civil(2025, 3, 31)) * DAY;
        assert_eq!(
            (day_age(now, days_from_civil(2025, 3, 28)), day_age(now, days_from_civil(2025, 1, 2))),
            ("3 days ago".to_owned(), "2 Jan 2025".to_owned())
        );
    }

    #[test]
    fn refs_summarise_branches_and_tags_from_the_snapshot_and_the_tips_read() {
        let r = |name: &str, target: &str| git::Ref {
            name: name.to_owned(),
            target: target.to_owned(),
            is_head: false,
            upstream: None,
            track: git::Track::default(),
        };
        let out = "aaa\x1f2000000\x1f\x1f<a@x>\x1fAnn\n\
                   bbb\x1f1000000\x1f\x1f<b@x>\x1fBo\n\
                   ccc\x1f1500000\x1f\x1f\x1f\n\
                   ddd\x1f\x1f1900000\x1f\x1f\n";
        let tips: HashMap<String, Option<RefTip>> = parse_tips(out).into_iter().map(|(k, v)| (k, Some(v))).collect();
        let (local, tags) = ([r("main", "aaa"), r("old", "bbb")], [r("v1", "ccc"), r("v2", "ddd")]);
        let refs = refs_of(&local, 1, &tags, &tips);
        assert_eq!((refs.local.len(), refs.remote, refs.tags), (2, 1, 2));
        assert_eq!(refs.local[0].name, "main");
        assert_eq!(refs.local[0].email, "a@x");
        assert_eq!(refs.latest_tag, Some(("v2".to_owned(), 1_900_000)));
        // "old" is over 90 days before 1,000,000 + 91 days.
        assert_eq!(refs.stale(1_000_000 + 91 * DAY), 1);
        // A new tag and a renamed branch show at once; a tip not read yet
        // counts but has no row.
        let (local, tags) = ([r("trunk", "aaa"), r("fresh", "eee")], [r("v1", "ccc"), r("v2", "ddd"), r("v3", "ccc")]);
        let refs = refs_of(&local, 1, &tags, &tips);
        assert_eq!((refs.local_count(), refs.local.len(), refs.tags, refs.complete()), (2, 1, 3, false));
        assert_eq!(refs.local[0].name, "trunk");
        assert_eq!(missing_tips(&local, &tags, &tips), ["eee"]);
    }

    fn git_in(dir: &Path, args: &[&str], env: &[(&str, &str)]) {
        let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).envs(env.iter().copied()).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// git merges two identities a `.mailmap` names as one author, and a
    /// repository with no commit has empty statistics.
    #[test]
    fn mailmap_merges_identities_in_a_real_repository() {
        let dir = std::env::temp_dir().join(format!("githago-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git_in(&dir, &["init", "--quiet", "-b", "main"], &[]);
        let stop = Stop::default();
        let empty = read(&dir, Range::All, Reach::Current, 0, &stop).unwrap();
        assert_eq!(empty, Stats::default());
        for (n, (name, email, when)) in [
            ("Ann", "ann@old.example", "2025-01-06T09:30:00+0900"),
            ("Ann Lee", "ann@new.example", "2025-01-07T14:00:00-0500"),
            ("Bo", "bo@example.com", "2025-01-08T23:15:00+0000"),
        ]
        .into_iter()
        .enumerate()
        {
            std::fs::write(dir.join("f.txt"), n.to_string()).unwrap();
            git_in(&dir, &["add", "."], &[]);
            let env = [
                ("GIT_AUTHOR_NAME", name),
                ("GIT_AUTHOR_EMAIL", email),
                ("GIT_COMMITTER_NAME", name),
                ("GIT_COMMITTER_EMAIL", email),
                ("GIT_AUTHOR_DATE", when),
                ("GIT_COMMITTER_DATE", when),
            ];
            git_in(&dir, &["commit", "--quiet", "-m", &format!("c{n}")], &env);
        }
        std::fs::write(dir.join(".mailmap"), "Ann Lee <ann@new.example> <ann@old.example>\n").unwrap();
        let s = read(&dir, Range::All, Reach::Current, 0, &stop).unwrap();
        assert_eq!(s.commits, 3);
        let names: Vec<(&str, &str, usize)> = s.authors.iter().map(|a| (a.name.as_str(), a.email.as_str(), a.commits)).collect();
        assert_eq!(names, [("Ann Lee", "ann@new.example", 2), ("Bo", "bo@example.com", 1)]);
        // Each in their own local time: Mon 9:00 (+0900), Tue 14:00 (-0500).
        assert_eq!(s.heat[0][9], 1);
        assert_eq!(s.heat[1][14], 1);
        assert_eq!(s.heat[2][23], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
