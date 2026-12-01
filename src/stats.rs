//! A repository's commit statistics, for the Insights page
//! (docs/design/insights.md): one `git log` pass, its authors merged by
//! the repository's `.mailmap` (`%aN`, `%aE`), aggregated into totals,
//! commits by week or month, the top authors and a weekday by hour
//! heatmap in each author's own local time (`%ad`). Plain Rust: no nsh.

use std::collections::HashMap;
use std::path::Path;

use crate::git::{self, Stop};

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

/// One commit a line: the author's name and e-mail after `.mailmap`, the
/// time, and the author's local date, weekday (1 Monday … 7 Sunday) and
/// hour.
pub const FORMAT: &str = "--format=%aN%x1f%aE%x1f%at%x1f%ad";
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
}

/// The chart's step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucketing {
    Week,
    Month,
}

/// One bar: the week (from its Monday) or month (from its first day) that
/// starts on `start`, a day number (days since 1970-01-01), and its count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bucket {
    pub start: i32,
    pub count: usize,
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
        }
    }
}

/// One parsed line.
struct Line<'a> {
    name: &'a str,
    email: &'a str,
    time: i64,
    day: i32,
    weekday: usize,
    hour: usize,
}

fn parse_line(line: &str) -> Option<Line<'_>> {
    let mut parts = line.split('\x1f');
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
    Some(Line { name, email, time, day: days_from_civil(y, m, d), weekday: weekday - 1, hour })
}

/// `git log` in [`FORMAT`] and [`DATE`] (newest first), aggregated:
/// commits before `since` are left out, and the buckets run to `now`'s
/// day when a range is set.
pub fn aggregate(log: &str, since: Option<i64>, now: i64) -> Stats {
    let mut stats = Stats::default();
    let mut authors: HashMap<String, usize> = HashMap::new();
    let mut days: Vec<i32> = Vec::new();
    let (mut oldest, mut newest) = (None::<(i64, i32)>, None::<(i64, i32)>);
    for line in log.lines().filter_map(parse_line) {
        if since.is_some_and(|s| line.time < s) {
            continue;
        }
        stats.commits += 1;
        let key = line.email.to_lowercase();
        if let Some(&i) = authors.get(&key) {
            stats.authors[i].commits += 1;
        } else {
            authors.insert(key, stats.authors.len());
            stats.authors.push(Author { name: line.name.to_owned(), email: line.email.to_owned(), commits: 1 });
        }
        stats.heat[line.weekday][line.hour] += 1;
        days.push(line.day);
        if oldest.is_none_or(|(t, _)| line.time < t) {
            oldest = Some((line.time, line.day));
        }
        if newest.is_none_or(|(t, _)| line.time > t) {
            newest = Some((line.time, line.day));
        }
    }
    stats.authors.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    stats.first = oldest.map(|(_, d)| d);
    stats.latest = newest.map(|(_, d)| d);
    let (Some(lo), Some(hi)) = (days.iter().min().copied(), days.iter().max().copied()) else { return stats };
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
    for day in days {
        if let Ok(i) = bars.binary_search(&bucket_start(day, by)) {
            counts[i] += 1;
        }
    }
    stats.buckets = bars.into_iter().zip(counts).map(|(start, count)| Bucket { start, count }).collect();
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
        let day = days_from_civil(y, m, d);
        let weekday = (day + 3).rem_euclid(7) + 1;
        let time = i64::from(day) * DAY + i64::from(hour) * 3600;
        format!("{name}\x1f{email}\x1f{time}\x1f{y:04}-{m:02}-{d:02} {weekday} {hour:02}\n")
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
        assert_eq!(aggregate("garbage\nA\x1fa\x1f1\x1f2025-01-06 9 25\n", None, 0).commits, 0);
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
