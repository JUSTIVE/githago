//! The command palette's matching and grouping (docs/design/finding-things.md,
//! sections 2 and 9). Plain Rust, tested here: `shell::palette` builds the
//! entries from what the window already holds and draws the groups.

use std::ops::Range;

/// Byte ranges of a label, sorted and disjoint: the characters a query
/// matched.
pub type Ranges = Vec<Range<usize>>;

/// What a query term earns: every character matched, more for one right
/// after the last, more for one starting a word, more again at the very
/// start; each character skipped costs a little.
const MATCHED: i32 = 1;
const CONSECUTIVE: i32 = 5;
const WORD_START: i32 = 8;
const PREFIX: i32 = 12;
const GAP: i32 = 1;
/// A sha prefix of a commit: the strongest match there is.
const SHA: i32 = 200;

fn fold(c: char) -> char {
    if c.is_ascii() { c.to_ascii_lowercase() } else { c.to_lowercase().next().unwrap_or(c) }
}

/// Whether the character at `i` (of `chars`) starts a word: the first, one
/// after `/ - _ .` or a space, or an upper-case letter after a lower-case one.
fn word_start(chars: &[(usize, char)], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = chars[i - 1].1;
    matches!(prev, '/' | '-' | '_' | '.' | ' ' | ':' | '(' | '“') || (prev.is_lowercase() && chars[i].1.is_uppercase())
}

/// One term against `text`: the best of the greedy matches starting at each
/// place its first character occurs.
fn term(term: &[char], text: &[(usize, char)]) -> Option<(i32, Ranges)> {
    let first = *term.first()?;
    let mut best: Option<(i32, Vec<usize>)> = None;
    for start in (0..text.len()).filter(|&i| fold(text[i].1) == first) {
        let mut at = vec![start];
        let mut i = start + 1;
        for &q in &term[1..] {
            // The next occurrence, preferring one that starts a word when
            // the very next character does not match.
            let next = if i < text.len() && fold(text[i].1) == q {
                Some(i)
            } else {
                let rest = (i..text.len()).filter(|&j| fold(text[j].1) == q);
                let mut first_seen = None;
                let mut word = None;
                for j in rest {
                    first_seen.get_or_insert(j);
                    if word_start(text, j) {
                        word = Some(j);
                        break;
                    }
                }
                word.or(first_seen)
            };
            let Some(j) = next else { break };
            at.push(j);
            i = j + 1;
        }
        if at.len() < term.len() {
            continue;
        }
        let mut score = 0;
        for (k, &j) in at.iter().enumerate() {
            score += MATCHED;
            if word_start(text, j) {
                score += WORD_START;
            }
            if k > 0 {
                let prev = at[k - 1];
                if j == prev + 1 {
                    score += CONSECUTIVE;
                } else {
                    score -= GAP * ((j - prev - 1).min(8) as i32);
                }
            }
        }
        if start == 0 {
            score += PREFIX;
        }
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, at));
        }
    }
    let (score, at) = best?;
    Some((score, ranges_of(text, &at)))
}

/// The byte ranges of the characters at `at` (increasing), runs joined.
fn ranges_of(text: &[(usize, char)], at: &[usize]) -> Ranges {
    let mut out: Ranges = Vec::new();
    for &i in at {
        let (b, c) = text[i];
        let r = b..b + c.len_utf8();
        match out.last_mut() {
            Some(last) if last.end == r.start => last.end = r.end,
            _ => out.push(r),
        }
    }
    out
}

/// Sorts and joins `ranges` so they are disjoint.
fn merge(mut ranges: Ranges) -> Ranges {
    ranges.sort_by_key(|r| (r.start, r.end));
    let mut out: Ranges = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// How well `query` matches `text`, case-insensitively, and which bytes
/// of `text` it matched: every space-separated term of the query must be a
/// subsequence of `text`, in any order. An empty query matches everything,
/// with no ranges. `None` when a term does not match.
pub fn score(query: &str, text: &str) -> Option<(i32, Ranges)> {
    let terms: Vec<Vec<char>> = query.split_whitespace().map(|t| t.chars().map(fold).collect()).collect();
    if terms.is_empty() {
        return Some((0, Vec::new()));
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut total = 0;
    let mut ranges = Vec::new();
    for t in &terms {
        let (s, r) = term(t, &chars)?;
        total += s;
        ranges.extend(r);
    }
    // A shorter text is a closer match, by a little.
    total -= (chars.len() / 16) as i32;
    Some((total, merge(ranges)))
}

/// A query of 4 to 40 hex digits: what a sha can be looked up by.
pub fn is_sha(query: &str) -> bool {
    let q = query.trim();
    (4..=40).contains(&q.len()) && q.bytes().all(|b| b.is_ascii_hexdigit())
}

/// What an entry is: also the fixed order of groups that tie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Command,
    Repository,
    Branch,
    Commit,
}

/// Something the palette can name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    /// What it is chosen by and remembered as (`command:3`,
    /// `tab:/path`, `branch:main`, `commit:<sha>`).
    pub id: String,
    pub kind: Option<Kind>,
    /// What its row shows and the query mostly matches.
    pub label: String,
    /// Other words that match, with no characters lit (a command's menu).
    pub keywords: Vec<String>,
    /// A commit's full id: matched only as a prefix by a sha-like query.
    pub sha: Option<String>,
}

/// An entry the query matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Its index among the entries.
    pub entry: usize,
    pub score: i32,
    /// The label's bytes matched.
    pub ranges: Ranges,
}

/// A group's heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    Recent,
    Commands,
    Repositories,
    Branches,
    Commits,
}

impl Heading {
    pub fn eyebrow(self) -> &'static str {
        match self {
            Heading::Recent => "RECENT",
            Heading::Commands => "COMMANDS",
            Heading::Repositories => "REPOSITORIES",
            Heading::Branches => "BRANCHES",
            Heading::Commits => "COMMITS",
        }
    }

    fn of(kind: Kind) -> Self {
        match kind {
            Kind::Command => Heading::Commands,
            Kind::Repository => Heading::Repositories,
            Kind::Branch => Heading::Branches,
            Kind::Commit => Heading::Commits,
        }
    }
}

/// A group of hits under its heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub heading: Heading,
    pub hits: Vec<Hit>,
}

/// The most branches and commits a query lists; commands and repositories
/// list every match.
pub const MAX_BRANCHES: usize = 8;
pub const MAX_COMMITS: usize = 8;
/// The most recent choices an empty query lists.
pub const MAX_RECENT: usize = 5;

/// How `query` matches `entry`: its label (characters lit), a keyword
/// (none lit), or a commit's sha by prefix.
fn hit(query: &str, entry: &Entry) -> Option<(i32, Ranges)> {
    let q = query.trim();
    if let Some(sha) = &entry.sha
        && is_sha(q)
        && sha.starts_with(&q.to_ascii_lowercase())
    {
        return Some((SHA, Vec::new()));
    }
    let label = score(q, &entry.label);
    let keyword = entry.keywords.iter().filter_map(|k| score(q, k)).map(|(s, _)| s).max();
    match (label, keyword) {
        (Some((s, r)), Some(k)) if k > s => Some((k, r)),
        (Some(l), _) => Some(l),
        (None, Some(k)) => Some((k, Vec::new())),
        (None, None) => None,
    }
}

/// The palette's groups for `query` over `entries`. An empty query lists
/// RECENT (the ids of `recents` that still name an entry, newest first, at
/// most [`MAX_RECENT`]) then every command, in order. Otherwise each kind's
/// matches by score (ties keep the entries' order), at most
/// [`MAX_BRANCHES`] branches and [`MAX_COMMITS`] commits, the groups ordered
/// by their best match (ties: commands, repositories, branches, commits).
/// The HISTORY row the palette adds for a query is not an entry.
pub fn results(query: &str, entries: &[Entry], recents: &[String]) -> Vec<Group> {
    if query.trim().is_empty() {
        let mut groups = Vec::new();
        let recent: Vec<Hit> = recents
            .iter()
            .filter_map(|id| entries.iter().position(|e| &e.id == id))
            .take(MAX_RECENT)
            .map(|entry| Hit { entry, score: 0, ranges: Vec::new() })
            .collect();
        if !recent.is_empty() {
            groups.push(Group { heading: Heading::Recent, hits: recent });
        }
        let commands: Vec<Hit> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == Some(Kind::Command))
            .map(|(entry, _)| Hit { entry, score: 0, ranges: Vec::new() })
            .collect();
        if !commands.is_empty() {
            groups.push(Group { heading: Heading::Commands, hits: commands });
        }
        return groups;
    }
    let mut groups: Vec<(Kind, Group)> = Vec::new();
    for kind in [Kind::Command, Kind::Repository, Kind::Branch, Kind::Commit] {
        let mut hits: Vec<Hit> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == Some(kind))
            .filter_map(|(entry, e)| hit(query, e).map(|(score, ranges)| Hit { entry, score, ranges }))
            .collect();
        // Stable: equal scores keep the entries' order.
        hits.sort_by_key(|h| std::cmp::Reverse(h.score));
        match kind {
            Kind::Branch => hits.truncate(MAX_BRANCHES),
            Kind::Commit => hits.truncate(MAX_COMMITS),
            _ => {}
        }
        if !hits.is_empty() {
            groups.push((kind, Group { heading: Heading::of(kind), hits }));
        }
    }
    groups.sort_by(|(ka, a), (kb, b)| {
        let best = |g: &Group| g.hits.first().map_or(i32::MIN, |h| h.score);
        best(b).cmp(&best(a)).then(ka.cmp(kb))
    });
    groups.into_iter().map(|(_, g)| g).collect()
}

/// `recents` with `id` chosen now: first, once, at most [`MAX_RECENT`].
pub fn remember(recents: &[String], id: &str) -> Vec<String> {
    std::iter::once(id.to_owned()).chain(recents.iter().filter(|r| *r != id).cloned()).take(MAX_RECENT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(text: &str, ranges: &Ranges) -> String {
        ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn a_subsequence_matches_case_insensitively() {
        assert!(score("pul", "Pull").is_some());
        assert!(score("PUL", "pull (rebase)").is_some());
        assert!(score("plr", "Pull (rebase)").is_some());
        assert!(score("xyz", "Pull").is_none());
        let (_, r) = score("FtCh", "Fetch").unwrap();
        assert_eq!(lit("Fetch", &r), "F|tch");
    }

    #[test]
    fn the_empty_query_matches_everything() {
        assert_eq!(score("", "anything"), Some((0, Vec::new())));
        assert_eq!(score("   ", ""), Some((0, Vec::new())));
    }

    #[test]
    fn terms_match_in_any_order_and_feat_log_finds_feature_login() {
        let (_, r) = score("feat log", "feature/login").unwrap();
        assert_eq!(lit("feature/login", &r), "feat|log");
        assert!(score("log feat", "feature/login").is_some());
        assert!(score("feat lox", "feature/login").is_none());
    }

    #[test]
    fn prefixes_word_starts_and_runs_score_higher() {
        let prefix = score("pu", "Push").unwrap().0;
        let inside = score("pu", "Stash pull").unwrap().0;
        let scattered = score("pu", "apxxu").unwrap().0;
        assert!(prefix > inside, "{prefix} > {inside}");
        assert!(inside > scattered, "{inside} > {scattered}");
        // A word start after a slash beats the same letters mid-word.
        let word = score("lo", "feature/login").unwrap().0;
        let mid = score("lo", "featurelogin").unwrap().0;
        assert!(word > mid, "{word} > {mid}");
        // Consecutive beats spread out.
        assert!(score("fet", "Fetch").unwrap().0 > score("fch", "Fetch").unwrap().0);
    }

    #[test]
    fn the_word_start_is_preferred_over_the_first_occurrence() {
        let (_, r) = score("fl", "feature/login").unwrap();
        assert_eq!(lit("feature/login", &r), "f|l");
        assert_eq!(r[1].start, "feature/".len());
    }

    #[test]
    fn non_ascii_labels_keep_their_byte_ranges() {
        let text = "Undo commit “Fix it”";
        let (_, r) = score("fix", text).unwrap();
        assert_eq!(lit(text, &r), "Fix");
    }

    fn entry(id: &str, kind: Kind, label: &str) -> Entry {
        Entry { id: id.into(), kind: Some(kind), label: label.into(), ..Entry::default() }
    }

    fn entries() -> Vec<Entry> {
        let mut v = vec![
            entry("command:fetch", Kind::Command, "Fetch"),
            entry("command:pull", Kind::Command, "Pull"),
            entry("command:push", Kind::Command, "Push"),
            entry("tab:/w", Kind::Repository, "open-webui"),
            entry("branch:feature/login", Kind::Branch, "feature/login"),
            entry("branch:main", Kind::Branch, "main"),
        ];
        let mut c = entry("commit:a1b2c3d4", Kind::Commit, "Fix the cache");
        c.sha = Some("a1b2c3d4e5".into());
        v.push(c);
        v
    }

    #[test]
    fn an_empty_query_lists_recents_then_commands() {
        let e = entries();
        let groups = results("", &e, &["branch:main".into(), "gone".into(), "command:push".into()]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].heading, Heading::Recent);
        let ids: Vec<&str> = groups[0].hits.iter().map(|h| e[h.entry].id.as_str()).collect();
        assert_eq!(ids, ["branch:main", "command:push"]);
        assert_eq!(groups[1].heading, Heading::Commands);
        assert_eq!(groups[1].hits.len(), 3);
        // No recents: commands only.
        assert_eq!(results("", &e, &[])[0].heading, Heading::Commands);
        let many: Vec<String> = (0..9).map(|_| "command:fetch".to_owned()).collect();
        assert!(results("", &e, &many)[0].hits.len() <= MAX_RECENT);
    }

    #[test]
    fn groups_follow_their_best_match_with_a_fixed_tie_order() {
        let e = entries();
        let groups = results("pu", &e, &[]);
        assert_eq!(groups[0].heading, Heading::Commands);
        let groups = results("feat log", &e, &[]);
        assert_eq!(groups[0].heading, Heading::Branches);
        assert_eq!(e[groups[0].hits[0].entry].id, "branch:feature/login");
        // A sha prefix finds its commit first.
        let groups = results("a1b2c3", &e, &[]);
        assert_eq!(groups[0].heading, Heading::Commits);
        // Ties: commands before repositories before branches.
        let tie = vec![entry("b", Kind::Branch, "same"), entry("c", Kind::Command, "same"), entry("r", Kind::Repository, "same")];
        let headings: Vec<Heading> = results("same", &tie, &[]).iter().map(|g| g.heading).collect();
        assert_eq!(headings, [Heading::Commands, Heading::Repositories, Heading::Branches]);
    }

    #[test]
    fn branches_and_commits_are_capped() {
        let e: Vec<Entry> = (0..20).map(|i| entry(&format!("branch:b{i}"), Kind::Branch, &format!("topic-{i}"))).collect();
        assert_eq!(results("topic", &e, &[])[0].hits.len(), MAX_BRANCHES);
        let e: Vec<Entry> = (0..20).map(|i| entry(&format!("command:{i}"), Kind::Command, &format!("Topic {i}"))).collect();
        assert_eq!(results("topic", &e, &[])[0].hits.len(), 20);
    }

    #[test]
    fn remembered_choices_go_first_once() {
        let r = remember(&["a".into(), "b".into()], "b");
        assert_eq!(r, ["b", "a"]);
        let full: Vec<String> = (0..5).map(|i| i.to_string()).collect();
        assert_eq!(remember(&full, "x").len(), MAX_RECENT);
    }

    #[test]
    fn shas_are_four_to_forty_hex_digits() {
        assert!(is_sha("a1b2"));
        assert!(!is_sha("a1b"));
        assert!(!is_sha("cache"));
        assert!(is_sha(&"f".repeat(40)));
        assert!(!is_sha(&"f".repeat(41)));
    }
}
