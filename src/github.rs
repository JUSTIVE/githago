//! GitHub, through the `gh` command line: the repository's open pull
//! requests and issues, a pull request's detail and the checks of
//! commits. `gh` keeps the sign-in; the app never sees a token.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Author {
    pub login: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub head_ref_name: String,
    pub is_draft: bool,
    pub author: Author,
    /// `OPEN`, `CLOSED` or `MERGED`; empty from a `gh` that was not asked
    /// for it (read as open).
    #[serde(default)]
    pub state: String,
}

/// Where a pull request stands, as its glyph shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullState {
    Open,
    Draft,
    Merged,
    Closed,
}

impl PullState {
    /// GitHub's state (`OPEN`, `CLOSED`, `MERGED`) and draft flag: a
    /// merged or closed draft is merged or closed.
    pub fn of(state: &str, is_draft: bool) -> Self {
        match state {
            "MERGED" => Self::Merged,
            "CLOSED" => Self::Closed,
            _ if is_draft => Self::Draft,
            _ => Self::Open,
        }
    }

    /// Open, Draft, Merged or Closed.
    pub fn word(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Draft => "Draft",
            Self::Merged => "Merged",
            Self::Closed => "Closed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: Author,
}

impl PullRequest {
    /// Whether the pull request passes the sidebar's query (lower case): its
    /// `#number`, title, head branch or author contains it.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || format!("#{} {} {} {}", self.number, self.title, self.head_ref_name, self.author.login).to_lowercase().contains(query)
    }

    pub fn pull_state(&self) -> PullState {
        PullState::of(&self.state, self.is_draft)
    }
}

impl Issue {
    /// Whether the issue passes the sidebar's query (lower case): its
    /// `#number`, title or author contains it.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty() || format!("#{} {} {}", self.number, self.title, self.author.login).to_lowercase().contains(query)
    }
}

/// What GitHub knows about the repository, or why it could not be asked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hub {
    pub pulls: Vec<PullRequest>,
    pub issues: Vec<Issue>,
    /// Why the lists are empty: no `gh`, not signed in, not a GitHub repository.
    pub unavailable: Option<String>,
}

const LIMIT: &str = "50";

impl Hub {
    pub fn load(root: &Path) -> Self {
        // The two lists are asked at once: each is a round trip to GitHub.
        let (pulls, issues) = std::thread::scope(|s| {
            let pulls =
                s.spawn(|| gh(root, &["pr", "list", "--limit", LIMIT, "--json", "number,title,url,headRefName,isDraft,author,state"]));
            let issues = gh(root, &["issue", "list", "--limit", LIMIT, "--json", "number,title,url,author"]);
            (pulls.join().unwrap_or_else(|_| Err("gh: the pull request list stopped unexpectedly".to_owned())), issues)
        });
        match (pulls, issues) {
            (Ok(pulls), Ok(issues)) => Self { pulls, issues, unavailable: None },
            // Issues can be turned off for a repository; pull requests still show.
            (Ok(pulls), Err(_)) => Self { pulls, issues: Vec::new(), unavailable: None },
            (Err(e), _) => Self { unavailable: Some(e), ..Self::default() },
        }
    }
}

/// The state of a check, or of all of a commit's checks together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckState {
    Success,
    Failure,
    /// Queued, running, or expected and not reported yet.
    Pending,
    /// Ended without a verdict: skipped, neutral, cancelled, stale.
    Neutral,
}

impl CheckState {
    /// GitHub's word for a rollup or a status context (`SUCCESS`,
    /// `FAILURE`, `ERROR`, `PENDING`, `EXPECTED`).
    fn of_state(state: &str) -> Self {
        match state {
            "SUCCESS" => Self::Success,
            "FAILURE" | "ERROR" => Self::Failure,
            "PENDING" | "EXPECTED" => Self::Pending,
            _ => Self::Neutral,
        }
    }

    /// A check run's status and conclusion: anything not completed is
    /// pending.
    fn of_run(status: Option<&str>, conclusion: Option<&str>) -> Self {
        match (status, conclusion) {
            (Some(s), _) if s != "COMPLETED" => Self::Pending,
            (_, Some("SUCCESS")) => Self::Success,
            (_, Some("FAILURE" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE")) => Self::Failure,
            (_, None) => Self::Pending,
            _ => Self::Neutral,
        }
    }

    /// What a screen reader hears for a commit's mark.
    pub fn spoken(self) -> &'static str {
        match self {
            Self::Success => "checks passed",
            Self::Failure => "checks failed",
            Self::Pending => "checks running",
            Self::Neutral => "checks neutral",
        }
    }

    /// One check's state, in a word.
    pub fn word(self) -> &'static str {
        match self {
            Self::Success => "Passed",
            Self::Failure => "Failed",
            Self::Pending => "Running",
            Self::Neutral => "Skipped",
        }
    }

    /// The state of several checks together: a failure wins, then one
    /// still running, then a pass; all neutral is neutral.
    pub fn of_all(states: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut all = None;
        for s in states {
            all = Some(match (all, s) {
                (Some(Self::Failure), _) | (_, Self::Failure) => Self::Failure,
                (Some(Self::Pending), _) | (_, Self::Pending) => Self::Pending,
                (Some(Self::Success), _) | (_, Self::Success) => Self::Success,
                _ => Self::Neutral,
            });
        }
        all
    }
}

/// One check run or status of a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    /// Its page (the run's log, the status's target), when it has one.
    pub url: Option<String>,
}

/// A commit's checks and their state together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitChecks {
    pub state: CheckState,
    pub checks: Vec<Check>,
}

/// A check run or a status context, as GitHub's GraphQL and `gh pr view
/// --json statusCheckRollup` both write them.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCheck {
    #[serde(rename = "__typename", default)]
    kind: String,
    name: Option<String>,
    context: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    state: Option<String>,
    details_url: Option<String>,
    target_url: Option<String>,
}

impl RawCheck {
    fn check(self) -> Check {
        let url = self.details_url.or(self.target_url).filter(|u| !u.is_empty());
        if self.kind == "StatusContext" || (self.name.is_none() && self.context.is_some()) {
            Check { name: self.context.unwrap_or_default(), state: CheckState::of_state(self.state.as_deref().unwrap_or("PENDING")), url }
        } else {
            Check {
                name: self.name.unwrap_or_default(),
                state: CheckState::of_run(self.status.as_deref(), self.conclusion.as_deref().filter(|c| !c.is_empty())),
                url,
            }
        }
    }
}

fn checks_of(raw: Vec<RawCheck>) -> Vec<Check> {
    raw.into_iter().map(RawCheck::check).collect()
}

/// How many commits one GraphQL request asks about.
pub const CHECKS_BATCH: usize = 50;

/// Where a repository lives on GitHub: its host, owner and name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slug {
    pub host: String,
    pub owner: String,
    pub name: String,
}

impl Slug {
    /// A remote URL's host, owner and name: `git@host:o/r.git`,
    /// `https://host/o/r(.git)`, `ssh://git@host/o/r.git`. A local path,
    /// or a URL without an owner and a name, is not one.
    pub fn parse(url: &str) -> Option<Self> {
        let url = url.trim();
        if let Some((scheme, rest)) = url.split_once("://") {
            if !matches!(scheme, "https" | "http" | "ssh" | "git") {
                return None;
            }
            let (host, path) = rest.split_once('/')?;
            let host = host.rsplit('@').next()?.split(':').next()?;
            return Self::of(host, path);
        }
        // scp-like: user@host:owner/name.
        let (user_host, path) = url.split_once(':')?;
        if user_host.contains('/') || !user_host.contains('@') {
            return None;
        }
        Self::of(user_host.rsplit('@').next()?, path)
    }

    fn of(host: &str, path: &str) -> Option<Self> {
        let path = path.trim_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, name) = path.split_once('/')?;
        if host.is_empty() || owner.is_empty() || name.is_empty() || name.contains('/') {
            return None;
        }
        Some(Self { host: host.to_owned(), owner: owner.to_owned(), name: name.to_owned() })
    }

    /// The repository's GitHub remote: `origin`'s, else `upstream`'s,
    /// else the first remote's that reads as one.
    pub fn of_repository(root: &Path) -> Option<Self> {
        let remotes = crate::operation::remotes(root).ok()?;
        let pick = |name: &str| remotes.iter().find(|(n, _)| n == name).and_then(|(_, u)| Self::parse(u));
        pick("origin").or_else(|| pick("upstream")).or_else(|| remotes.iter().find_map(|(_, u)| Self::parse(u)))
    }
}

/// The GraphQL query for the checks of `shas` (whole ids): one aliased
/// `object` per commit, `c0`, `c1`, … in order.
pub fn checks_query(shas: &[String]) -> String {
    let mut q = String::from("query($owner:String!,$name:String!){repository(owner:$owner,name:$name){");
    for (i, sha) in shas.iter().enumerate() {
        // An id is hex: anything else is left out, never quoted in.
        let sha: String = sha.chars().filter(char::is_ascii_hexdigit).collect();
        let _ = write!(
            q,
            "c{i}:object(oid:\"{sha}\"){{...on Commit{{author{{avatarUrl(size:64) email}} statusCheckRollup{{state contexts(first:50){{nodes{{__typename ...on CheckRun{{name status conclusion detailsUrl}} ...on StatusContext{{context state targetUrl}}}}}}}}}}}}"
        );
    }
    q.push_str("}}");
    q
}

#[derive(Deserialize)]
struct Rollup {
    state: Option<String>,
    contexts: Option<Nodes<RawCheck>>,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitNode {
    status_check_rollup: Option<Rollup>,
}

/// The answer to [`checks_query`] for `shas`, in the same order: each
/// commit's checks, or `None` for one with none (or that GitHub does not
/// have: never pushed).
///
/// # Errors
///
/// The answer is not JSON, or names no repository (GitHub's reason).
pub fn parse_checks(json: &str, shas: &[String]) -> Result<HashMap<String, Option<CommitChecks>>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("gh: {e}"))?;
    let repo = value.get("data").and_then(|d| d.get("repository")).filter(|r| !r.is_null());
    let Some(repo) = repo else {
        let why = value.pointer("/errors/0/message").and_then(|m| m.as_str()).unwrap_or("gh: no repository in the answer");
        return Err(why.to_owned());
    };
    let mut out = HashMap::new();
    for (i, sha) in shas.iter().enumerate() {
        let node = repo.get(format!("c{i}")).cloned().unwrap_or(serde_json::Value::Null);
        let checks = serde_json::from_value::<Option<CommitNode>>(node).ok().flatten().and_then(|n| n.status_check_rollup).and_then(|r| {
            let checks = checks_of(r.contexts.map(|c| c.nodes).unwrap_or_default());
            let state = r.state.as_deref().map(CheckState::of_state).or_else(|| CheckState::of_all(checks.iter().map(|c| c.state)))?;
            Some(CommitChecks { state, checks })
        });
        out.insert(sha.clone(), checks);
    }
    Ok(out)
}

/// `url` is an https address on GitHub's own hosts: `host` (the
/// repository's), `github.com`, or a subdomain of either or of
/// `githubusercontent.com`. A portrait is shown only from one, so nothing
/// is requested from any other service.
pub fn is_github_url(url: &str, host: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let name = authority.split(':').next().unwrap_or_default().to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    [host.as_str(), "github.com", "githubusercontent.com"].iter().any(|h| !h.is_empty() && (name == *h || name.ends_with(&format!(".{h}"))))
}

/// The authors' portraits in the answer to [`checks_query`] for `shas`:
/// `(lower-case e-mail, picture URL)` of each commit that has both, the
/// URL on GitHub's own hosts ([`is_github_url`]).
pub fn parse_avatars(json: &str, shas: &[String], host: &str) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(repo) = value.get("data").and_then(|d| d.get("repository")).filter(|r| !r.is_null()) else { return Vec::new() };
    (0..shas.len())
        .filter_map(|i| {
            let author = repo.get(format!("c{i}"))?.get("author")?;
            let email = author.get("email")?.as_str()?.trim().to_lowercase();
            let url = author.get("avatarUrl")?.as_str()?;
            (!email.is_empty() && is_github_url(url, host)).then(|| (email, url.to_owned()))
        })
        .collect()
}

/// GitHub's answer for a batch of commits: their checks, by id, and the
/// authors' portraits it carried.
#[derive(Debug, Default)]
pub struct Checked {
    pub checks: HashMap<String, Option<CommitChecks>>,
    pub avatars: Vec<(String, String)>,
}

/// The checks of `shas` (at most [`CHECKS_BATCH`]), by id, in one request,
/// with the authors' portraits the same answer carries.
///
/// # Errors
///
/// `gh`'s reason: not installed, signed out, no such repository.
pub fn commit_checks(root: &Path, slug: &Slug, shas: &[String]) -> Result<Checked, String> {
    if shas.is_empty() {
        return Ok(Checked::default());
    }
    let query = format!("query={}", checks_query(shas));
    let owner = format!("owner={}", slug.owner);
    let name = format!("name={}", slug.name);
    let out = run(root, &["api", "graphql", "--hostname", &slug.host, "-f", &query, "-f", &owner, "-f", &name])?;
    let checks = parse_checks(&out, shas)?;
    Ok(Checked { checks, avatars: parse_avatars(&out, shas, &slug.host) })
}

/// Where the pull request at `url` (`https://host/owner/name/pull/7`)
/// lives: its repository, as `gh pr list` resolved it.
fn slug_of_pull(url: &str) -> Option<Slug> {
    let (repo, number) = url.trim_end_matches('/').rsplit_once("/pull/")?;
    number.parse::<u64>().ok()?;
    Slug::parse(repo)
}

/// The GraphQL query for the checks of pull requests `numbers` together:
/// one aliased `pullRequest` per number, `p0`, `p1`, … in order, asking
/// only the rollup's state of its last commit (not each check: a list
/// of 50 stays one small answer).
pub fn pull_checks_query(numbers: &[u64]) -> String {
    let mut q = String::from("query($owner:String!,$name:String!){repository(owner:$owner,name:$name){");
    for (i, n) in numbers.iter().enumerate() {
        let _ = write!(q, "p{i}:pullRequest(number:{n}){{commits(last:1){{nodes{{commit{{statusCheckRollup{{state}}}}}}}}}}");
    }
    q.push_str("}}");
    q
}

/// The answer to [`pull_checks_query`] for `numbers`: each pull
/// request's checks together, by number; one without checks (or that
/// GitHub did not answer for) is left out.
///
/// # Errors
///
/// The answer is not JSON, or names no repository (GitHub's reason).
pub fn parse_pull_checks(json: &str, numbers: &[u64]) -> Result<HashMap<u64, CheckState>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("gh: {e}"))?;
    let Some(repo) = value.get("data").and_then(|d| d.get("repository")).filter(|r| !r.is_null()) else {
        let why = value.pointer("/errors/0/message").and_then(|m| m.as_str()).unwrap_or("gh: no repository in the answer");
        return Err(why.to_owned());
    };
    Ok(numbers
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let state = repo.pointer(&format!("/p{i}/commits/nodes/0/commit/statusCheckRollup/state"))?.as_str()?;
            Some((*n, CheckState::of_state(state)))
        })
        .collect())
}

/// The checks of `pulls` together (each one's last commit's rollup), by
/// number, in one request to the repository the list came from (read off
/// their URLs, so the numbers are that list's).
///
/// # Errors
///
/// `gh`'s reason; none for an empty list.
pub fn pull_checks(root: &Path, pulls: &[PullRequest]) -> Result<HashMap<u64, CheckState>, String> {
    let Some(slug) = pulls.first().and_then(|p| slug_of_pull(&p.url)) else { return Ok(HashMap::new()) };
    let numbers: Vec<u64> = pulls.iter().map(|p| p.number).collect();
    let query = format!("query={}", pull_checks_query(&numbers));
    let owner = format!("owner={}", slug.owner);
    let name = format!("name={}", slug.name);
    let out = run(root, &["api", "graphql", "--hostname", &slug.host, "-f", &query, "-f", &owner, "-f", &name])?;
    parse_pull_checks(&out, &numbers)
}

/// A commit of a pull request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullCommit {
    pub oid: String,
    pub message_headline: String,
    #[serde(default)]
    pub authors: Vec<PullAuthor>,
}

impl PullCommit {
    pub fn short_id(&self) -> &str {
        &self.oid[..self.oid.len().min(7)]
    }

    /// The first author's login, else their name.
    pub fn author(&self) -> String {
        self.authors.first().map(|a| if a.login.is_empty() { a.name.clone() } else { a.login.clone() }).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PullAuthor {
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub name: String,
}

/// A pull request in full: what the PR pane shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PullDetail {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    /// `OPEN`, `CLOSED` or `MERGED`.
    pub state: String,
    pub is_draft: bool,
    pub base: String,
    pub head: String,
    pub body: String,
    /// `MERGEABLE`, `CONFLICTING` or `UNKNOWN`.
    pub mergeable: String,
    /// `APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED`, or empty.
    pub review_decision: String,
    pub checks: Vec<Check>,
    pub commits: Vec<PullCommit>,
}

impl PullDetail {
    /// The fields `gh pr view --json` is asked for.
    pub const FIELDS: &'static str =
        "number,title,url,author,state,isDraft,baseRefName,headRefName,body,mergeable,reviewDecision,statusCheckRollup,commits";

    /// `gh pr view --json` [`PullDetail::FIELDS`]'s answer.
    ///
    /// # Errors
    ///
    /// It is not such an answer.
    pub fn parse(json: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Raw {
            number: u64,
            title: String,
            url: String,
            author: Author,
            #[serde(default)]
            state: String,
            #[serde(default)]
            is_draft: bool,
            #[serde(default)]
            base_ref_name: String,
            #[serde(default)]
            head_ref_name: String,
            #[serde(default)]
            body: String,
            #[serde(default)]
            mergeable: String,
            #[serde(default)]
            review_decision: Option<String>,
            #[serde(default)]
            status_check_rollup: Option<Vec<RawCheck>>,
            #[serde(default)]
            commits: Vec<PullCommit>,
        }
        let raw: Raw = serde_json::from_str(json).map_err(|e| format!("gh: {e}"))?;
        Ok(Self {
            number: raw.number,
            title: raw.title,
            url: raw.url,
            author: raw.author.login,
            state: raw.state,
            is_draft: raw.is_draft,
            base: raw.base_ref_name,
            head: raw.head_ref_name,
            body: raw.body.replace("\r\n", "\n"),
            mergeable: raw.mergeable,
            review_decision: raw.review_decision.unwrap_or_default(),
            checks: checks_of(raw.status_check_rollup.unwrap_or_default()),
            commits: raw.commits,
        })
    }

    /// Open, Draft, Closed or Merged.
    pub fn state_word(&self) -> &'static str {
        PullState::of(&self.state, self.is_draft).word()
    }

    /// Whether it merges cleanly, in words: `None` while GitHub has not
    /// worked it out, or once it is no longer open.
    pub fn mergeable_words(&self) -> Option<&'static str> {
        if self.state != "OPEN" {
            return None;
        }
        match self.mergeable.as_str() {
            "MERGEABLE" => Some("No conflicts with the base branch"),
            "CONFLICTING" => Some("Conflicts with the base branch"),
            _ => None,
        }
    }

    /// The review decision, in words.
    pub fn review_words(&self) -> Option<&'static str> {
        match self.review_decision.as_str() {
            "APPROVED" => Some("Approved"),
            "CHANGES_REQUESTED" => Some("Changes requested"),
            "REVIEW_REQUIRED" => Some("Review required"),
            _ => None,
        }
    }

    /// The checks together, and how many of them: "3 of 4 checks passed".
    pub fn checks_summary(&self) -> Option<(CheckState, String)> {
        let state = CheckState::of_all(self.checks.iter().map(|c| c.state))?;
        let n = self.checks.len();
        let count = |s: CheckState| self.checks.iter().filter(|c| c.state == s).count();
        let words = match state {
            CheckState::Failure => format!("{} of {n} checks failed", count(CheckState::Failure)),
            CheckState::Pending => format!("{} of {n} checks running", count(CheckState::Pending)),
            CheckState::Neutral => format!("{n} checks skipped"),
            CheckState::Success => format!("{} of {n} checks passed", count(CheckState::Success)),
        };
        Some((state, words))
    }

    /// Pull request `number` in full.
    ///
    /// # Errors
    ///
    /// `gh`'s reason.
    pub fn load(root: &Path, number: u64) -> Result<Self, String> {
        let out = run(root, &["pr", "view", &number.to_string(), "--json", Self::FIELDS])?;
        Self::parse(&out)
    }
}

/// One account `gh auth status` reports: its host and login, and whether
/// its sign-in still works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub host: String,
    pub login: String,
    pub valid: bool,
}

/// Whether the GitHub CLI is signed in (Settings ▸ GitHub). Read from
/// `gh auth status`'s account lines alone: no token is read or kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignIn {
    /// No `gh` on the PATH.
    Missing,
    /// `gh` is there, with no account.
    SignedOut,
    /// The accounts it reports, valid or not.
    Accounts(Vec<Account>),
}

impl SignIn {
    pub fn check() -> Self {
        let out = gh_command().args(["auth", "status"]).env("GH_PROMPT_DISABLED", "1").env("NO_COLOR", "1").output();
        match out {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::Missing,
            Err(_) => Self::SignedOut,
            Ok(out) => {
                // gh writes it to stdout or stderr, by version.
                let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
                Self::parse(&text)
            }
        }
    }

    /// The account lines of `gh auth status`: `✓ Logged in to <host>
    /// account <login> (…)`, or `X Failed to log in to <host> account
    /// <login> (…)`; older versions say `as <login>`.
    pub fn parse(text: &str) -> Self {
        let mut accounts = Vec::new();
        for line in text.lines().map(str::trim) {
            let (valid, rest) = if let Some(i) = line.find("Logged in to ") {
                (true, &line[i + "Logged in to ".len()..])
            } else if let Some(i) = line.find("Failed to log in to ") {
                (false, &line[i + "Failed to log in to ".len()..])
            } else {
                continue;
            };
            let mut words = rest.split_whitespace();
            let Some(host) = words.next() else { continue };
            let login = match (words.next(), words.next()) {
                (Some("account" | "as"), Some(login)) => login.trim_end_matches(',').to_owned(),
                _ => continue,
            };
            accounts.push(Account { host: host.to_owned(), login, valid });
        }
        if accounts.is_empty() { Self::SignedOut } else { Self::Accounts(accounts) }
    }
}

/// Opens GitHub's page for a new pull request from the current branch.
///
/// # Errors
///
/// gh's reason.
pub fn create_pull_request(root: &Path) -> Result<(), String> {
    run(root, &["pr", "create", "--web"]).map(drop)
}

/// Opens the repository's page on GitHub.
///
/// # Errors
///
/// gh's reason.
pub fn browse(root: &Path) -> Result<(), String> {
    run(root, &["browse"]).map(drop)
}

/// Checks out pull request `number` as a local branch.
///
/// # Errors
///
/// gh's reason.
pub fn checkout_pull_request(root: &Path, number: u64) -> Result<(), String> {
    run(root, &["pr", "checkout", &number.to_string()]).map(drop)
}

fn gh<T: for<'de> Deserialize<'de>>(root: &Path, args: &[&str]) -> Result<Vec<T>, String> {
    let out = run(root, args)?;
    serde_json::from_str(&out).map_err(|e| format!("gh: {e}"))
}

/// A folder put first on the PATH `gh` is found in ([`put_first_on_path`]).
static PATH_FIRST: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Tests: `gh` is looked up in `dir` first (`crate::use_gh_from`).
pub(crate) fn put_first_on_path(dir: std::path::PathBuf) {
    let _ = PATH_FIRST.set(dir);
}

/// A `gh` command; on the PATH with [`PATH_FIRST`] first when a test set
/// one (a child's PATH is where its program is looked up).
fn gh_command() -> Command {
    let mut command = Command::new("gh");
    if let Some(first) = PATH_FIRST.get() {
        let mut paths = vec![first.clone()];
        paths.extend(std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
        if let Ok(path) = std::env::join_paths(paths) {
            command.env("PATH", path);
        }
    }
    command
}

fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    #[cfg(debug_assertions)]
    crate::git::probe::ran(root);
    let out = gh_command().current_dir(root).args(args).env("GH_PROMPT_DISABLED", "1").env("NO_COLOR", "1").output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound { "GitHub CLI (gh) is not installed".to_owned() } else { format!("gh: {e}") }
    })?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().find(|l| !l.trim().is_empty()).unwrap_or("gh failed").trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pull_request_and_an_issue_match_by_number_title_branch_and_author() {
        let pr = PullRequest {
            number: 42,
            title: "Fix the Login".into(),
            url: String::new(),
            head_ref_name: "fix/login".into(),
            is_draft: false,
            author: Author { login: "Octocat".into() },
            state: "OPEN".into(),
        };
        assert!(pr.matches("") && pr.matches("#42") && pr.matches("login") && pr.matches("fix/") && pr.matches("octo"));
        assert!(!pr.matches("zzz"));
        let issue = Issue { number: 7, title: "Crash".into(), url: String::new(), author: Author { login: "ann".into() } };
        assert!(issue.matches("#7") && issue.matches("crash") && issue.matches("ann") && !issue.matches("fix/"));
    }

    use super::*;

    #[test]
    fn reads_gh_json() {
        let json = r#"[{"number":7,"title":"Fix","url":"https://github.com/o/r/pull/7","headRefName":"fix","isDraft":true,"author":{"login":"ann","is_bot":false}}]"#;
        let prs: Vec<PullRequest> = serde_json::from_str(json).unwrap();
        assert_eq!(prs[0].number, 7);
        assert!(prs[0].is_draft);
        assert_eq!(prs[0].author.login, "ann");
        assert_eq!(prs[0].state, "", "an older answer without the state still reads");
        assert_eq!(prs[0].pull_state(), PullState::Draft);
    }

    #[test]
    fn a_pull_requests_state_reads_as_its_glyph_shows_it() {
        let json = r#"[{"number":1,"title":"a","url":"u","headRefName":"a","isDraft":false,"author":{"login":"a"},"state":"OPEN"},
            {"number":2,"title":"b","url":"u","headRefName":"b","isDraft":true,"author":{"login":"b"},"state":"OPEN"},
            {"number":3,"title":"c","url":"u","headRefName":"c","isDraft":true,"author":{"login":"c"},"state":"MERGED"},
            {"number":4,"title":"d","url":"u","headRefName":"d","isDraft":false,"author":{"login":"d"},"state":"CLOSED"}]"#;
        let prs: Vec<PullRequest> = serde_json::from_str(json).unwrap();
        assert_eq!(
            prs.iter().map(PullRequest::pull_state).collect::<Vec<_>>(),
            [PullState::Open, PullState::Draft, PullState::Merged, PullState::Closed]
        );
        assert_eq!(prs.iter().map(|p| p.pull_state().word()).collect::<Vec<_>>(), ["Open", "Draft", "Merged", "Closed"]);
    }

    #[test]
    fn pull_checks_are_asked_by_alias_and_read_from_the_rollup() {
        let q = pull_checks_query(&[7, 9]);
        assert!(q.contains("p0:pullRequest(number:7)") && q.contains("p1:pullRequest(number:9)"));
        assert!(q.contains("statusCheckRollup{state}") && !q.contains("contexts"), "only the rollup's state: {q}");
        let checks = parse_pull_checks(include_str!("../tests/fixtures/gh/pull_checks.json"), &[7, 8, 9, 10, 11]).unwrap();
        assert_eq!(checks.get(&7), Some(&CheckState::Pending));
        assert_eq!(checks.get(&8), Some(&CheckState::Failure), "ERROR is a failure");
        assert_eq!(checks.get(&9), Some(&CheckState::Success));
        assert_eq!(checks.get(&10), None, "no checks: no state");
        assert_eq!(checks.get(&11), None, "not in the answer");
        let missing = r#"{"data":{"repository":null},"errors":[{"message":"Could not resolve to a Repository"}]}"#;
        assert_eq!(parse_pull_checks(missing, &[7]), Err("Could not resolve to a Repository".to_owned()));
        assert_eq!(
            slug_of_pull("https://github.com/octo/demo/pull/7").map(|s| (s.host, s.owner, s.name)),
            Some(("github.com".into(), "octo".into(), "demo".into()))
        );
        assert_eq!(
            slug_of_pull("https://ghe.example.com/a/b/pull/12/"),
            Some(Slug { host: "ghe.example.com".into(), owner: "a".into(), name: "b".into() })
        );
        assert_eq!(slug_of_pull("https://github.com/octo/demo/issues/7"), None);
    }

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{i:040x}")).collect()
    }

    #[test]
    fn reads_commit_checks_by_their_alias() {
        let shas = ids(6);
        let checks = parse_checks(include_str!("../tests/fixtures/gh/checks.json"), &shas).unwrap();
        assert_eq!(checks.len(), 6, "every commit asked about has an answer, none included");

        let passed = checks[&shas[0]].clone().unwrap();
        assert_eq!(passed.state, CheckState::Success);
        assert_eq!(
            passed.checks,
            vec![
                Check {
                    name: "build".into(),
                    state: CheckState::Success,
                    url: Some("https://github.com/octo/demo/actions/runs/1/job/11".into())
                },
                Check { name: "ci/lint".into(), state: CheckState::Success, url: Some("https://ci.example.com/lint/1".into()) },
            ]
        );
        let failed = checks[&shas[1]].clone().unwrap();
        assert_eq!(failed.state, CheckState::Failure);
        assert_eq!(failed.checks[1], Check { name: "docs".into(), state: CheckState::Neutral, url: None }, "an empty link is none");
        assert_eq!(checks[&shas[2]].as_ref().unwrap().state, CheckState::Pending);
        assert_eq!(checks[&shas[3]], None, "a commit without checks");
        assert_eq!(checks[&shas[4]], None, "a commit GitHub does not have");
        assert_eq!(checks[&shas[5]], None, "a commit left out of the answer");
    }

    #[test]
    fn reads_authors_portraits_from_github_only() {
        let json = r#"{"data":{"repository":{
            "c0":{"author":{"avatarUrl":"https://avatars.githubusercontent.com/u/1?v=4&s=64","email":"Ann@Example.com"}},
            "c1":{"author":{"avatarUrl":"https://secure.gravatar.com/avatar/abc","email":"bob@example.com"}},
            "c2":{"author":{"avatarUrl":"http://avatars.githubusercontent.com/u/3","email":"cy@example.com"}},
            "c3":{"author":{"avatarUrl":"https://github.com.evil.com/u/4","email":"di@example.com"}},
            "c4":null}}}"#;
        let got = parse_avatars(json, &ids(5), "github.com");
        assert_eq!(got, [("ann@example.com".to_owned(), "https://avatars.githubusercontent.com/u/1?v=4&s=64".to_owned())]);
        assert!(is_github_url("https://avatars.ghe.corp/u/1", "ghe.corp"));
        assert!(!is_github_url("https://user@evil.com/github.com", "github.com"));
        assert!(parse_avatars("not json", &ids(1), "github.com").is_empty());
    }

    #[test]
    fn a_failed_query_says_why() {
        let json = r#"{"data":{"repository":null},"errors":[{"type":"NOT_FOUND","message":"Could not resolve to a Repository with the name 'octo/gone'."}]}"#;
        assert_eq!(parse_checks(json, &ids(1)).unwrap_err(), "Could not resolve to a Repository with the name 'octo/gone'.");
        assert!(parse_checks("not json", &ids(1)).is_err());
    }

    #[test]
    fn the_query_names_each_commit_and_nothing_else() {
        let q = checks_query(&["abc123".to_owned(), "de\"f) { x }".to_owned()]);
        assert!(q.contains(r#"c0:object(oid:"abc123")"#));
        assert!(q.contains(r#"c1:object(oid:"def")"#), "only hex digits of an id go in");
        assert_eq!(q.matches('{').count(), q.matches('}').count());
    }

    #[test]
    fn states_together() {
        use CheckState::*;
        assert_eq!(CheckState::of_all([Success, Pending, Neutral]), Some(Pending));
        assert_eq!(CheckState::of_all([Success, Failure, Pending]), Some(Failure));
        assert_eq!(CheckState::of_all([Neutral, Success]), Some(Success));
        assert_eq!(CheckState::of_all([Neutral]), Some(Neutral));
        assert_eq!(CheckState::of_all([]), None);
        assert_eq!(CheckState::of_run(Some("QUEUED"), None), Pending);
        assert_eq!(CheckState::of_run(Some("COMPLETED"), Some("TIMED_OUT")), Failure);
        assert_eq!(CheckState::of_run(Some("COMPLETED"), Some("CANCELLED")), Neutral);
    }

    #[test]
    fn remote_urls_name_the_repository() {
        let slug = |host: &str, owner: &str, name: &str| Some(Slug { host: host.into(), owner: owner.into(), name: name.into() });
        assert_eq!(Slug::parse("git@github.com:octo/demo.git"), slug("github.com", "octo", "demo"));
        assert_eq!(Slug::parse("https://github.com/octo/demo"), slug("github.com", "octo", "demo"));
        assert_eq!(Slug::parse("https://user@github.com/octo/demo.git/"), slug("github.com", "octo", "demo"));
        assert_eq!(Slug::parse("ssh://git@ghe.example.com:2222/team/app.git"), slug("ghe.example.com", "team", "app"));
        assert_eq!(Slug::parse("/Users/me/repos/demo.git"), None);
        assert_eq!(Slug::parse("../demo"), None);
        assert_eq!(Slug::parse("file:///tmp/demo"), None);
        assert_eq!(Slug::parse("https://github.com/octo"), None);
    }

    #[test]
    fn reads_a_pull_request_in_full() {
        let pr = PullDetail::parse(include_str!("../tests/fixtures/gh/pr_view.json")).unwrap();
        assert_eq!((pr.number, pr.title.as_str(), pr.author.as_str()), (7, "Cache the parsed config", "ann"));
        assert_eq!((pr.base.as_str(), pr.head.as_str()), ("main", "config-cache"));
        assert_eq!(pr.state_word(), "Open");
        assert_eq!(pr.body, "Caches the parsed config.\n\nFixes #12.");
        assert_eq!(pr.mergeable_words(), Some("No conflicts with the base branch"));
        assert_eq!(pr.review_words(), Some("Approved"));
        assert_eq!(
            pr.checks.iter().map(|c| c.state).collect::<Vec<_>>(),
            vec![CheckState::Success, CheckState::Pending, CheckState::Success]
        );
        assert_eq!(pr.checks_summary(), Some((CheckState::Pending, "1 of 3 checks running".to_owned())));
        assert_eq!(pr.commits.len(), 2);
        assert_eq!((pr.commits[0].short_id(), pr.commits[0].author()), ("1111111", "ann".to_owned()));
        assert_eq!(pr.commits[1].author(), "Bo", "no login: the name");
        let list: Vec<PullRequest> = serde_json::from_str(include_str!("../tests/fixtures/gh/pr_list.json")).unwrap();
        assert_eq!(list[0].number, pr.number);
    }

    #[test]
    fn sign_in_reads_the_account_lines_only() {
        let signed_in =
            "github.com\n  ✓ Logged in to github.com account octocat (keyring)\n  - Active account: true\n  - Token: gho_************\n";
        assert_eq!(
            SignIn::parse(signed_in),
            SignIn::Accounts(vec![Account { host: "github.com".into(), login: "octocat".into(), valid: true }])
        );
        let old = "github.com\n  ✓ Logged in to github.com as hubot (oauth_token)\n";
        assert_eq!(SignIn::parse(old), SignIn::Accounts(vec![Account { host: "github.com".into(), login: "hubot".into(), valid: true }]));
        let expired =
            "ghe.example.com\n  X Failed to log in to ghe.example.com account mona (default)\n  - The token in default is invalid.\n";
        assert_eq!(
            SignIn::parse(expired),
            SignIn::Accounts(vec![Account { host: "ghe.example.com".into(), login: "mona".into(), valid: false }])
        );
        assert_eq!(SignIn::parse("You are not logged into any GitHub hosts. To log in, run: gh auth login\n"), SignIn::SignedOut);
    }

    #[test]
    fn outside_github_says_why() {
        let dir = std::env::temp_dir().join(format!("githago-gh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = Command::new("git").arg("-C").arg(&dir).args(["init", "--quiet"]).output();
        let hub = Hub::load(&dir);
        assert_eq!(hub.pulls, Vec::new());
        assert!(hub.unavailable.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
