//! GitHub, through the `gh` command line: the repository's open pull
//! requests and issues. `gh` keeps the sign-in; the app never sees a token.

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
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: Author,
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
            let pulls = s.spawn(|| gh(root, &["pr", "list", "--limit", LIMIT, "--json", "number,title,url,headRefName,isDraft,author"]));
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
        let out = Command::new("gh").args(["auth", "status"]).env("GH_PROMPT_DISABLED", "1").env("NO_COLOR", "1").output();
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
pub fn create_pull_request(root: &Path) -> Result<(), String> {
    run(root, &["pr", "create", "--web"]).map(drop)
}

/// Opens the repository's page on GitHub.
pub fn browse(root: &Path) -> Result<(), String> {
    run(root, &["browse"]).map(drop)
}

/// Checks out pull request `number` as a local branch.
pub fn checkout_pull_request(root: &Path, number: u64) -> Result<(), String> {
    run(root, &["pr", "checkout", &number.to_string()]).map(drop)
}

fn gh<T: for<'de> Deserialize<'de>>(root: &Path, args: &[&str]) -> Result<Vec<T>, String> {
    let out = run(root, args)?;
    serde_json::from_str(&out).map_err(|e| format!("gh: {e}"))
}

fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    #[cfg(debug_assertions)]
    crate::git::probe::ran(root);
    let out = Command::new("gh")
        .current_dir(root)
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "GitHub CLI (gh) is not installed".to_owned() } else { format!("gh: {e}") })?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().find(|l| !l.trim().is_empty()).unwrap_or("gh failed").trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_gh_json() {
        let json = r#"[{"number":7,"title":"Fix","url":"https://github.com/o/r/pull/7","headRefName":"fix","isDraft":true,"author":{"login":"ann","is_bot":false}}]"#;
        let prs: Vec<PullRequest> = serde_json::from_str(json).unwrap();
        assert_eq!(prs[0].number, 7);
        assert!(prs[0].is_draft);
        assert_eq!(prs[0].author.login, "ann");
    }

    #[test]
    fn sign_in_reads_the_account_lines_only() {
        let signed_in = "github.com\n  ✓ Logged in to github.com account octocat (keyring)\n  - Active account: true\n  - Token: gho_************\n";
        assert_eq!(
            SignIn::parse(signed_in),
            SignIn::Accounts(vec![Account { host: "github.com".into(), login: "octocat".into(), valid: true }])
        );
        let old = "github.com\n  ✓ Logged in to github.com as hubot (oauth_token)\n";
        assert_eq!(SignIn::parse(old), SignIn::Accounts(vec![Account { host: "github.com".into(), login: "hubot".into(), valid: true }]));
        let expired = "ghe.example.com\n  X Failed to log in to ghe.example.com account mona (default)\n  - The token in default is invalid.\n";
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
        assert!(hub.pulls.is_empty());
        assert!(hub.unavailable.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
