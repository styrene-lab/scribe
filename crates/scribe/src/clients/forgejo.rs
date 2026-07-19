//! Forgejo/Gitea ForgeClient implementation using direct REST API calls.
//!
//! Uses reqwest directly against the Gitea-compatible REST API rather than
//! the `forgejo-api` crate to avoid type impedance (time vs chrono, missing
//! Default impls) and maintain consistency with the GitHub client.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use serde::Deserialize;

use crate::forge::*;

pub struct ForgejoForgeClient {
    http: reqwest::Client,
    endpoint: ForgeEndpoint,
    base_url: String,
    token: Option<String>,
}

impl ForgejoForgeClient {
    pub fn new(endpoint: ForgeEndpoint, token: Option<String>) -> Self {
        let base_url = endpoint.base_url.trim_end_matches('/').to_string();
        let http = reqwest::Client::builder()
            .user_agent("scribe/0.1.0")
            .build()
            .expect("failed to create HTTP client");

        Self {
            http,
            endpoint,
            base_url,
            token,
        }
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}/api/v1{path}", self.base_url);
        let mut req = self
            .http
            .request(method, &url)
            .header(ACCEPT, "application/json")
            .header(CONTENT_TYPE, "application/json");

        if let Some(ref token) = self.token {
            req = req.header(AUTHORIZATION, format!("token {token}"));
        }

        req
    }

    async fn check_response(&self, resp: reqwest::Response) -> ForgeResult<reqwest::Response> {
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ForgeError::from_status(status.as_u16(), body));
        }
        Ok(resp)
    }
}

#[async_trait]
impl ForgeClient for ForgejoForgeClient {
    fn kind(&self) -> ForgeKind {
        ForgeKind::Forgejo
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
        let mut req = self.request(
            reqwest::Method::GET,
            &format!("/repos/{owner}/{repo}/issues"),
        );

        if let Some(state) = &opts.state {
            req = req.query(&[(
                "state",
                match state {
                    IssueState::Open => "open",
                    IssueState::Closed => "closed",
                },
            )]);
        }
        if let Some(page) = opts.page {
            req = req.query(&[("page", page.to_string())]);
        }
        if let Some(per_page) = opts.per_page {
            req = req.query(&[("limit", per_page.to_string())]);
        }
        if !opts.labels.is_empty() {
            req = req.query(&[("labels", opts.labels.join(","))]);
        }
        // Forgejo returns PRs mixed with issues unless filtered
        req = req.query(&[("type", "issues")]);

        let resp = self
            .check_response(req.send().await.map_err(crate::forge::reqwest_err)?)
            .await?;
        let issues: Vec<FjIssue> = resp.json().await.map_err(crate::forge::reqwest_err)?;

        Ok(issues
            .into_iter()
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

        let issue: FjIssue = resp.json().await.map_err(crate::forge::reqwest_err)?;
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
            "labels": [],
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

        let created: FjIssue = resp.json().await.map_err(crate::forge::reqwest_err)?;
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

        let updated: FjIssue = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(updated.into_forge_issue(owner, repo))
    }

    async fn list_labels(&self, owner: &str, repo: &str) -> ForgeResult<Vec<ForgeLabel>> {
        let resp = self
            .check_response(
                self.request(
                    reqwest::Method::GET,
                    &format!("/repos/{owner}/{repo}/labels"),
                )
                .send()
                .await
                .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let labels: Vec<FjLabel> = resp.json().await.map_err(crate::forge::reqwest_err)?;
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
        let resp = self
            .check_response(
                self.request(
                    reqwest::Method::GET,
                    &format!("/repos/{owner}/{repo}/milestones"),
                )
                .send()
                .await
                .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let milestones: Vec<FjMilestone> = resp.json().await.map_err(crate::forge::reqwest_err)?;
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
        let resp = self
            .check_response(
                self.request(reqwest::Method::GET, &format!("/orgs/{org}/repos"))
                    .query(&[("limit", "50")])
                    .send()
                    .await
                    .map_err(crate::forge::reqwest_err)?,
            )
            .await?;

        let repos: Vec<FjRepo> = resp.json().await.map_err(crate::forge::reqwest_err)?;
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

        let created: FjRepo = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(created.into_forge_repo())
    }

    async fn create_webhook(
        &self,
        owner: &str,
        repo: &str,
        hook: &CreateWebhook,
    ) -> ForgeResult<ForgeWebhook> {
        let body = serde_json::json!({
            "type": "forgejo",
            "active": true,
            "config": {
                "url": hook.url,
                "content_type": "json",
            },
            "events": hook.events,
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

        let created: FjWebhook = resp.json().await.map_err(crate::forge::reqwest_err)?;
        Ok(ForgeWebhook {
            id: created.id,
            url: hook.url.clone(),
            events: hook.events.clone(),
            active: created.active,
        })
    }
}

// ── Forgejo API response types ──────────────────────────────────────────────

#[derive(Deserialize)]
struct FjIssue {
    number: u64,
    title: String,
    #[serde(default)]
    body: String,
    state: String,
    #[serde(default)]
    labels: Vec<FjLabel>,
    milestone: Option<FjMilestone>,
    #[serde(default)]
    user: Option<FjUser>,
    #[serde(default)]
    assignees: Option<Vec<FjUser>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    closed_at: Option<DateTime<Utc>>,
    html_url: String,
}

impl FjIssue {
    fn into_forge_issue(self, _owner: &str, _repo: &str) -> ForgeIssue {
        let author_id = self.user.as_ref().map(|user| user.id.to_string());
        let author = self.user.as_ref().map(|user| user.login.clone());
        ForgeIssue {
            number: self.number,
            title: self.title,
            body: self.body,
            state: if self.state == "closed" {
                IssueState::Closed
            } else {
                IssueState::Open
            },
            labels: self.labels.into_iter().map(|l| l.name).collect(),
            milestone: self.milestone.map(|m| m.title),
            assignees: self
                .assignees
                .unwrap_or_default()
                .into_iter()
                .map(|u| u.login)
                .collect(),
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
struct FjLabel {
    name: String,
    color: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Deserialize)]
struct FjMilestone {
    title: String,
    description: Option<String>,
    state: String,
    due_on: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct FjUser {
    id: u64,
    login: String,
}

#[derive(Deserialize)]
struct FjRepo {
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

impl FjRepo {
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
struct FjWebhook {
    id: u64,
    active: bool,
}
