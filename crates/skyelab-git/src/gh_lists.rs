//! A repo's open pull requests and issues, listed with `gh pr list` / `gh issue list` under one account's gh login.
//! gh runs in the account's config dir with the repo named by `--repo`, so it never reads the project's own git
//! config; the repo comes from the project's `origin` URL, and only a github.com one.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::publish::{checked_within, gh_command, invalid};
use crate::remote::{PR_VIEW_LIMIT, head_sha, review, rollup};
use crate::{Checks, Error, PrState, Result, Review, git, lossy, repo_root};

/// The most rows one list keeps (and asks gh for).
pub const MAX_ROWS: usize = 50;
pub const MAX_TITLE: usize = 300;
pub const MAX_LABELS: usize = 10;
pub const MAX_BODY: usize = 4000;
const MAX_NAME: usize = 100;
const MAX_REF: usize = 256;
const MAX_URL: usize = 2048;

#[derive(Debug, Clone, PartialEq)]
pub struct PrRow {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub draft: bool,
    pub checks: Checks,
    pub review: Review,
    /// gh's `updatedAt`, RFC 3339.
    pub updated_at: String,
    /// The head commit the checks are for (`headRefOid`), when valid.
    pub head: Option<String>,
    /// The PR's head branch (`headRefName`), empty when absent or in a fork (a fork's branch is never another PR's base).
    pub head_ref: String,
    /// The PR's base branch (`baseRefName`), empty when absent.
    pub base_ref: String,
    /// Open or draft as listed; merged or closed once the row is read again after a merge.
    pub state: PrState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IssueRow {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    pub updated_at: String,
    /// At most [`MAX_BODY`] characters.
    pub body: String,
    /// gh said `CLOSED` (lists are of open issues; a row read again after Close can be closed).
    pub closed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrFilter {
    Mine,
    ReviewRequested,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueFilter {
    Assigned,
    All,
}

/// Why a folder has no GitHub repo to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoGitHub {
    #[error("the project isn't a git repository")]
    NotARepo,
    #[error("the project has no origin remote")]
    NoOrigin,
    /// The URL itself is never shown: it may hold a token.
    #[error("the project's origin remote isn't a github.com repository")]
    OtherHost,
}

/// `owner/repo` of the folder's `origin`, when it is a github.com https or ssh URL; else [`Error::NoGitHub`].
pub fn repo_slug(dir: &Path) -> Result<String> {
    let no = |why| Error::NoGitHub(why);
    let root = repo_root(dir).map_err(|e| match e {
        Error::NotARepo(_) => no(NoGitHub::NotARepo),
        e => e,
    })?;
    // Listed first, so a missing origin is told apart without reading git's (localized) stderr.
    if !lossy(&git(&root, &["remote"])?)
        .lines()
        .any(|r| r == "origin")
    {
        return Err(no(NoGitHub::NoOrigin));
    }
    let url = lossy(&git(&root, &["remote", "get-url", "origin"])?);
    parse_repo_url(url.trim()).ok_or(no(NoGitHub::OtherHost))
}

/// `owner/repo` from a github.com remote URL (https without credentials, `git@github.com:` or `ssh://git@github.com/`).
pub fn parse_repo_url(url: &str) -> Option<String> {
    let path = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    (valid_part(owner) && valid_part(name)).then(|| format!("{owner}/{name}"))
}

pub(crate) fn valid_part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_NAME
        && !s.starts_with('-')
        && s != "."
        && s != ".."
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn base_args(kind: &str, repo: &str, fields: &str) -> Vec<String> {
    [
        kind,
        "list",
        "--repo",
        &format!("github.com/{repo}"),
        "--state",
        "open",
        "--limit",
        &MAX_ROWS.to_string(),
        "--json",
        fields,
    ]
    .map(str::to_owned)
    .to_vec()
}

pub fn pr_list_args(repo: &str, filter: PrFilter) -> Vec<String> {
    let fields = "number,title,url,author,isDraft,reviewDecision,statusCheckRollup,updatedAt,headRefOid,headRefName,baseRefName,isCrossRepository";
    let mut args = base_args("pr", repo, fields);
    match filter {
        PrFilter::Mine => args.extend(["--author".into(), "@me".into()]),
        PrFilter::ReviewRequested => {
            args.extend(["--search".into(), "review-requested:@me".into()]);
        }
        PrFilter::All => {}
    }
    args
}

pub fn issue_list_args(repo: &str, filter: IssueFilter) -> Vec<String> {
    let fields = "number,title,url,author,labels,assignees,updatedAt,body";
    let mut args = base_args("issue", repo, fields);
    if filter == IssueFilter::Assigned {
        args.extend(["--assignee".into(), "@me".into()]);
    }
    args
}

/// Open PRs of `repo` (`owner/repo`), read with the account's gh.
pub fn list_prs(gh: &crate::GitHub, repo: &str, filter: PrFilter) -> Result<Vec<PrRow>> {
    check_repo(repo)?;
    let out = list_within(gh, &pr_list_args(repo, filter), "gh pr list", PR_VIEW_LIMIT)?;
    parse_pr_list(&out)
}

/// The most characters of a typed search [`search_prs`] passes to gh.
pub const MAX_SEARCH: usize = 100;

/// `gh pr list` of every open PR matching `query` (GitHub's search: title, body, number), at most [`MAX_ROWS`].
/// `--search=` keeps a query starting with `-` a value.
pub fn pr_search_args(repo: &str, query: &str) -> Vec<String> {
    let query: String = query.trim().chars().take(MAX_SEARCH).collect();
    let mut args = pr_list_args(repo, PrFilter::All);
    args.push(format!("--search={query}"));
    args
}

/// Open PRs of `repo` matching `query`, read with the account's gh. Rows of another repo (a `repo:` qualifier in
/// the query) are left out.
pub fn search_prs(gh: &crate::GitHub, repo: &str, query: &str) -> Result<Vec<PrRow>> {
    check_repo(repo)?;
    let out = list_within(
        gh,
        &pr_search_args(repo, query),
        "gh pr list",
        PR_VIEW_LIMIT,
    )?;
    let prefix = format!("https://github.com/{repo}/pull/");
    let ours = |u: &str| {
        u.get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(&prefix))
    };
    Ok(parse_pr_list(&out)?
        .into_iter()
        .filter(|r| ours(&r.url))
        .collect())
}

/// Open issues of `repo` (`owner/repo`), read with the account's gh.
pub fn list_issues(gh: &crate::GitHub, repo: &str, filter: IssueFilter) -> Result<Vec<IssueRow>> {
    check_repo(repo)?;
    let args = issue_list_args(repo, filter);
    let out = list_within(gh, &args, "gh issue list", PR_VIEW_LIMIT)?;
    parse_issue_list(&out)
}

fn check_repo(repo: &str) -> Result<()> {
    match repo.split_once('/') {
        Some((o, n)) if valid_part(o) && valid_part(n) => Ok(()),
        _ => Err(invalid(format!("{repo:?} isn't a GitHub owner/repo"))),
    }
}

/// gh with `args` in the account's config dir (not the repo), killed after `limit`.
pub(crate) fn list_within(
    gh: &crate::GitHub,
    args: &[String],
    what: &str,
    limit: Duration,
) -> Result<Vec<u8>> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let cmd = gh_command(gh, gh.config_dir, &args)?;
    Ok(checked_within(cmd, what, None, Some(limit))?.stdout)
}

fn rows(json: &[u8], what: &str) -> Result<Vec<Value>> {
    let bad = |why: String| Error::Gh {
        args: what.into(),
        stderr: why,
    };
    match serde_json::from_slice(json).map_err(|e| bad(format!("unreadable output: {e}")))? {
        Value::Array(rows) => Ok(rows),
        _ => Err(bad("expected a JSON list".into())),
    }
}

/// A string field, capped, without control, bidi or zero-width characters (they could make a row read as something
/// else, or hide text). A body keeps its line breaks.
pub(crate) fn text(v: &Value, key: &str, max: usize) -> String {
    let bidi = |c: char| {
        matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}'..='\u{200F}'
            | '\u{061C}' | '\u{2060}' | '\u{FEFF}')
            || (key != "body" && matches!(c, '\u{2028}' | '\u{2029}'))
    };
    v[key]
        .as_str()
        .unwrap_or_default()
        .chars()
        .filter(|&c| !bidi(c) && (!c.is_control() || (key == "body" && matches!(c, '\n' | '\t'))))
        .take(max)
        .collect()
}

fn login(v: &Value) -> String {
    text(v, "login", MAX_NAME)
}

/// The row's number and link, when the link is a github.com https URL; else the row is dropped.
fn identity(v: &Value) -> Option<(u64, String)> {
    let url = v["url"].as_str()?;
    let ok = url.starts_with("https://github.com/")
        && url.len() <= MAX_URL
        && !url.contains(char::is_whitespace);
    ok.then(|| Some((v["number"].as_u64().filter(|&n| n > 0)?, url.to_owned())))
        .flatten()
}

pub fn parse_pr_list(json: &[u8]) -> Result<Vec<PrRow>> {
    Ok(rows(json, "pr list")?
        .iter()
        .filter_map(|v| {
            let (number, url) = identity(v)?;
            Some(PrRow {
                number,
                url,
                title: text(v, "title", MAX_TITLE),
                author: login(&v["author"]),
                draft: v["isDraft"] == true,
                state: if v["isDraft"] == true {
                    PrState::Draft
                } else {
                    PrState::Open
                },
                checks: rollup(&v["statusCheckRollup"]).0,
                review: review(v["reviewDecision"].as_str().unwrap_or_default()),
                updated_at: text(v, "updatedAt", 64),
                head: head_sha(v),
                head_ref: if v["isCrossRepository"] == false {
                    text(v, "headRefName", MAX_REF)
                } else {
                    String::new()
                },
                base_ref: text(v, "baseRefName", MAX_REF),
            })
        })
        .take(MAX_ROWS)
        .collect())
}

pub fn parse_issue_list(json: &[u8]) -> Result<Vec<IssueRow>> {
    let names = |v: &Value, key: &str, field: &str| -> Vec<String> {
        v[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| text(x, field, MAX_NAME))
            .filter(|s| !s.is_empty())
            .take(MAX_LABELS)
            .collect()
    };
    Ok(rows(json, "issue list")?
        .iter()
        .filter_map(|v| {
            let (number, url) = identity(v)?;
            Some(IssueRow {
                number,
                url,
                title: text(v, "title", MAX_TITLE),
                author: login(&v["author"]),
                labels: names(v, "labels", "name"),
                assignees: names(v, "assignees", "login"),
                updated_at: text(v, "updatedAt", 64),
                body: text(v, "body", MAX_BODY),
                closed: v["state"] == "CLOSED",
            })
        })
        .take(MAX_ROWS)
        .collect())
}

#[cfg(test)]
#[path = "gh_lists_test.rs"]
mod tests;
