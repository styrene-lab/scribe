//! GitHub ForgeClient implementation using direct REST API calls.
//!
//! Uses reqwest directly rather than pulling in octocrab — keeps the
//! dependency footprint small and consistent with the Forgejo client.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap};
use serde::Deserialize;
use tracing::{debug, warn};

use crate::forge::*;

const GITHUB_API: &str = "https://api.github.com";
const GITHUB_API_VERSION: &str = "2022-11-28";
const MAX_PER_PAGE: u32 = 100;
/// Safety cap on pagination to prevent unbounded memory usage.
/// 10 pages × 100 items = 1,000 items max.
const MAX_PAGES: usize = 10;

pub struct GitHubForgeClient {
    http: reqwest::Client,
    endpoint: ForgeEndpoint,
    token: Option<String>,
}

impl GitHubForgeClient {
    pub fn new(endpoint: ForgeEndpoint, token: Option<String>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("scribe/0.1.0")
            .build()
            .expect("failed to create HTTP client");

        Self {
            http,
            endpoint,
            token,
        }
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{GITHUB_API}{path}");
        let mut req = self
            .http
            .request(method, &url)
            .header(ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", GITHUB_API_VERSION);

        if let Some(ref token) = self.token {
            req = req.header(AUTHORIZATION, format!("Bearer {token}"));
        }

        req
    }

    /// Check response status and log rate limit info.
    async fn check_response(&self, resp: reqwest::Response) -> ForgeResult<reqwest::Response> {
        // Log rate limit headers
        if let Some(remaining) = resp.headers().get("x-ratelimit-remaining") {
            if let Ok(remaining) = remaining.to_str().unwrap_or("?").parse::<u32>() {
                if remaining < 100 {
                    warn!(remaining, "GitHub API rate limit running low");
                } else {
                    debug!(remaining, "GitHub API rate limit");
                }
            }
        }

        let status = resp.status();
        if status == reqwest::StatusCode::FORBIDDEN {
            if resp
                .headers()
                .get("x-ratelimit-remaining")
                .and_then(|v| v.to_str().ok())
                == Some("0")
            {
                let reset = resp
                    .headers()
                    .get("x-ratelimit-reset")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("unknown")
                    .to_string();
                return Err(ForgeError::RateLimited { reset_at: reset });
            }
        }

        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ForgeError::from_status(status.as_u16(), body));
        }

        Ok(resp)
    }

    /// Parse the `Link` header to find the next page URL.
    /// Validates that the URL stays on the same host to prevent auth header leakage.
    fn next_page_url(headers: &HeaderMap, expected_host: &str) -> Option<String> {
        let link = headers.get("link")?.to_str().ok()?;
        for part in link.split(',') {
            let part = part.trim();
            if part.contains("rel=\"next\"") {
                let start = part.find('<')? + 1;
                let end = part.find('>')?;
                let url = &part[start..end];

                // Validate the next URL points to the same host.
                // A compromised server could inject a Link header pointing to
                // an attacker-controlled domain — our auth header would follow.
                if let Some(next_host) = url
                    .strip_prefix("https://")
                    .or_else(|| url.strip_prefix("http://"))
                    .and_then(|s| s.split('/').next())
                {
                    if next_host != expected_host {
                        tracing::warn!(
                            expected = expected_host,
                            got = next_host,
                            "pagination Link header points to different host — refusing to follow"
                        );
                        return None;
                    }
                }

                return Some(url.to_string());
            }
        }
        None
    }

    /// Paginated GET — fetches all pages and collects results.
    /// Capped at MAX_PAGES to prevent unbounded memory usage.
    async fn get_all_pages<T: for<'de> Deserialize<'de>>(
        &self,
        initial_path: &str,
        query: &[(&str, &str)],
    ) -> ForgeResult<Vec<T>> {
        let mut all_items = Vec::new();
        let per_page = MAX_PER_PAGE.to_string();
        let expected_host = "api.github.com";

        // First request
        let mut req = self.request(reqwest::Method::GET, initial_path);
        for (k, v) in query {
            req = req.query(&[(*k, *v)]);
        }
        req = req.query(&[("per_page", per_page.as_str())]);

        let resp = self
            .check_response(req.send().await.map_err(crate::forge::reqwest_err)?)
            .await?;
        let next_url = Self::next_page_url(resp.headers(), expected_host);
        let items: Vec<T> = resp.json().await.map_err(crate::forge::reqwest_err)?;
        all_items.extend(items);

        // Follow pagination (capped)
        let mut next = next_url;
        let mut pages_fetched = 1usize;
        while let Some(url) = next {
            if pages_fetched >= MAX_PAGES {
                warn!(
                    max_pages = MAX_PAGES,
                    total_items = all_items.len(),
                    "pagination capped — truncating results"
                );
                break;
            }

            let mut req = self
                .http
                .get(&url)
                .header(ACCEPT, "application/vnd.github+json")
                .header("X-GitHub-Api-Version", GITHUB_API_VERSION);

            if let Some(ref token) = self.token {
                req = req.header(AUTHORIZATION, format!("Bearer {token}"));
            }

            let resp = self
                .check_response(req.send().await.map_err(crate::forge::reqwest_err)?)
                .await?;
            next = Self::next_page_url(resp.headers(), expected_host);
            let items: Vec<T> = resp.json().await.map_err(crate::forge::reqwest_err)?;
            if items.is_empty() {
                break;
            }
            all_items.extend(items);
            pages_fetched += 1;
        }

        Ok(all_items)
    }
}

#[async_trait]
impl ForgeClient for GitHubForgeClient {
    fn kind(&self) -> ForgeKind {
        ForgeKind::GitHub
    }

    fn endpoint(&self) -> &ForgeEndpoint {
        &self.endpoint
    }

    async fn list_issues(
        &self,
        owner: &str,
        repo: &str,
        opts: &ListOpts,
    ) -> ForgeResult<Vec<ForgeIssue>> {
        let mut query = Vec::new();

        if let Some(state) = &opts.state {
            query.push((
                "state",
                match state {
                    IssueState::Open => "open",
                    IssueState::Closed => "closed",
                },
            ));
        }
        if !opts.labels.is_empty() {
            // labels needs to be owned — handled below
        }

        // If per_page is set, do a single page request. Otherwise paginate all.
        if opts.per_page.is_some() || opts.page.is_some() {
            let mut req = self.request(
                reqwest::Method::GET,
                &format!("/repos/{owner}/{repo}/issues"),
            );
            for (k, v) in &query {
                req = req.query(&[(*k, *v)]);
            }
            if let Some(page) = opts.page {
                req = req.query(&[("page", page.to_string())]);
            }
            if let Some(per_page) = opts.per_page {
                req = req.query(&[("per_page", per_page.to_string())]);
            }
            if !opts.labels.is_empty() {
                req = req.query(&[("labels", opts.labels.join(","))]);
            }

            let resp = self
                .check_response(req.send().await.map_err(crate::forge::reqwest_err)?)
                .await?;
            let issues: Vec<GhIssue> = resp.json().await.map_err(crate::forge::reqwest_err)?;

            return Ok(issues
                .into_iter()
                .filter(|i| i.pull_request.is_none())
                .map(|i| i.into_forge_issue(owner, repo))
                .collect());
        }

        // Full pagination
        let issues: Vec<GhIssue> = self
            .get_all_pages(&format!("/repos/{owner}/{repo}/issues"), &query)
            .await?;

        Ok(issues
            .into_iter()
            .filter(|i| i.pull_request.is_none())
            .map(|i| i.into_forge_issue(owner, repo))
            .collect())
    }

    async fn get_issue(&self, owner: &str, repo: &str, number: u64) -> ForgeResult<ForgeIssue> {
        let resp = self
            .check_response(
                self.request(
                    reqwest::Method::GET,
                    &format!("/repos/{owner}/{repo}/issues/{number}"),
                )
                .send()
                .await
                .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let issue: GhIssue = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(issue.into_forge_issue(owner, repo))
    }

    async fn create_issue(
        &self,
        owner: &str,
        repo: &str,
        issue: &CreateIssue,
    ) -> ForgeResult<ForgeIssue> {
        let body = serde_json::json!({
            "title": issue.title,
            "body": issue.body,
            "labels": issue.labels,
            "assignees": issue.assignees,
        });

        let resp = self
            .check_response(
                self.request(
                    reqwest::Method::POST,
                    &format!("/repos/{owner}/{repo}/issues"),
                )
                .json(&body)
                .send()
                .await
                .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let created: GhIssue = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(created.into_forge_issue(owner, repo))
    }

    async fn update_issue(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        update: &UpdateIssue,
    ) -> ForgeResult<ForgeIssue> {
        let mut body = serde_json::Map::new();
        if let Some(ref title) = update.title {
            body.insert("title".into(), serde_json::Value::String(title.clone()));
        }
        if let Some(ref b) = update.body {
            body.insert("body".into(), serde_json::Value::String(b.clone()));
        }
        if let Some(state) = &update.state {
            body.insert(
                "state".into(),
                serde_json::Value::String(
                    match state {
                        IssueState::Open => "open",
                        IssueState::Closed => "closed",
                    }
                    .into(),
                ),
            );
        }
        if let Some(ref labels) = update.labels {
            body.insert(
                "labels".into(),
                serde_json::Value::Array(
                    labels
                        .iter()
                        .map(|l| serde_json::Value::String(l.clone()))
                        .collect(),
                ),
            );
        }

        let resp = self
            .check_response(
                self.request(
                    reqwest::Method::PATCH,
                    &format!("/repos/{owner}/{repo}/issues/{number}"),
                )
                .json(&body)
                .send()
                .await
                .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let updated: GhIssue = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(updated.into_forge_issue(owner, repo))
    }

    async fn list_labels(&self, owner: &str, repo: &str) -> ForgeResult<Vec<ForgeLabel>> {
        let labels: Vec<GhLabel> = self
            .get_all_pages(&format!("/repos/{owner}/{repo}/labels"), &[])
            .await?;

        Ok(labels
            .into_iter()
            .map(|l| ForgeLabel {
                name: l.name,
                color: l.color,
                description: l.description,
            })
            .collect())
    }

    async fn list_milestones(&self, owner: &str, repo: &str) -> ForgeResult<Vec<ForgeMilestone>> {
        let milestones: Vec<GhMilestone> = self
            .get_all_pages(&format!("/repos/{owner}/{repo}/milestones"), &[])
            .await?;

        Ok(milestones
            .into_iter()
            .map(|m| ForgeMilestone {
                title: m.title,
                description: m.description,
                state: if m.state == "closed" {
                    IssueState::Closed
                } else {
                    IssueState::Open
                },
                due_date: m.due_on,
            })
            .collect())
    }

    async fn list_repos(&self, org: &str) -> ForgeResult<Vec<ForgeRepo>> {
        // Try org endpoint first, fall back to user endpoint
        let repos: Vec<GhRepo> = match self.get_all_pages(&format!("/orgs/{org}/repos"), &[]).await
        {
            Ok(repos) => repos,
            Err(_) => {
                // Might be a user, not an org
                self.get_all_pages(&format!("/users/{org}/repos"), &[])
                    .await?
            }
        };

        Ok(repos.into_iter().map(|r| r.into_forge_repo()).collect())
    }

    async fn create_repo(&self, org: &str, repo: &CreateRepo) -> ForgeResult<ForgeRepo> {
        let body = serde_json::json!({
            "name": repo.name,
            "description": repo.description,
            "private": repo.private,
        });

        let resp = self
            .check_response(
                self.request(reqwest::Method::POST, &format!("/orgs/{org}/repos"))
                    .json(&body)
                    .send()
                    .await
                    .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let created: GhRepo = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(created.into_forge_repo())
    }

    async fn create_webhook(
        &self,
        owner: &str,
        repo: &str,
        hook: &CreateWebhook,
    ) -> ForgeResult<ForgeWebhook> {
        let mut config = serde_json::Map::new();
        config.insert("url".into(), serde_json::Value::String(hook.url.clone()));
        config.insert(
            "content_type".into(),
            serde_json::Value::String("json".into()),
        );
        if let Some(ref secret) = hook.secret {
            config.insert("secret".into(), serde_json::Value::String(secret.clone()));
        }

        let body = serde_json::json!({
            "config": config,
            "events": hook.events,
            "active": true,
        });

        let resp = self
            .check_response(
                self.request(
                    reqwest::Method::POST,
                    &format!("/repos/{owner}/{repo}/hooks"),
                )
                .json(&body)
                .send()
                .await
                .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let created: GhWebhook = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(ForgeWebhook {
            id: created.id,
            url: hook.url.clone(),
            events: hook.events.clone(),
            active: created.active,
        })
    }
}

// ── GitHub API response types ───────────────────────────────────────────────

#[derive(Deserialize)]
struct GhIssue {
    number: u64,
    title: String,
    #[serde(default)]
    body: Option<String>,
    state: String,
    #[serde(default)]
    labels: Vec<GhLabel>,
    milestone: Option<GhMilestone>,
    user: Option<GhUser>,
    #[serde(default)]
    assignees: Vec<GhUser>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    closed_at: Option<DateTime<Utc>>,
    html_url: String,
    pull_request: Option<serde_json::Value>,
}

impl GhIssue {
    fn into_forge_issue(self, _owner: &str, _repo: &str) -> ForgeIssue {
        let author_id = self.user.as_ref().map(|user| user.id.to_string());
        let author = self.user.as_ref().map(|user| user.login.clone());
        ForgeIssue {
            number: self.number,
            title: self.title,
            body: self.body.unwrap_or_default(),
            state: if self.state == "closed" {
                IssueState::Closed
            } else {
                IssueState::Open
            },
            labels: self.labels.into_iter().map(|l| l.name).collect(),
            milestone: self.milestone.map(|m| m.title),
            assignees: self.assignees.into_iter().map(|u| u.login).collect(),
            author_id,
            author,
            raw_state: Some(self.state.clone()),
            tombstone: None,
            created_at: self.created_at,
            updated_at: self.updated_at,
            closed_at: self.closed_at,
            url: self.html_url,
        }
    }
}

#[derive(Deserialize)]
struct GhLabel {
    name: String,
    color: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct GhMilestone {
    title: String,
    description: Option<String>,
    state: String,
    due_on: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct GhUser {
    id: u64,
    login: String,
}

#[derive(Deserialize)]
struct GhRepo {
    name: String,
    full_name: String,
    #[serde(default)]
    description: Option<String>,
    default_branch: String,
    clone_url: String,
    ssh_url: String,
    html_url: String,
    private: bool,
    fork: bool,
    archived: bool,
    updated_at: DateTime<Utc>,
}

impl GhRepo {
    fn into_forge_repo(self) -> ForgeRepo {
        ForgeRepo {
            name: self.name,
            full_name: self.full_name,
            description: self.description.unwrap_or_default(),
            default_branch: self.default_branch,
            clone_url: self.clone_url,
            ssh_url: self.ssh_url,
            html_url: self.html_url,
            private: self.private,
            fork: self.fork,
            archived: self.archived,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Deserialize)]
struct GhWebhook {
    id: u64,
    active: bool,
}
