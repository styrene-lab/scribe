use omegon_extension::{Error as ExtError, Extension};
use scribe::runtime::ScribeRuntime;
use serde_json::{Value, json};
use tokio::sync::Mutex;

pub struct ScribeExtension {
    runtime: Mutex<ScribeRuntime>,
}

impl ScribeExtension {
    pub fn new() -> Self {
        let data_dir = ScribeRuntime::default_data_dir();
        let runtime = ScribeRuntime::open(&data_dir).expect("failed to initialize scribe runtime");

        Self {
            runtime: Mutex::new(runtime),
        }
    }

    fn tool_definitions() -> Value {
        json!([
            {
                "name": "scribe_engagement_status",
                "label": "Engagement status",
                "description": "Get the current engagement: repos, forge connections, agents, recent activity across all bound repos",
                "parameters": { "type": "object", "properties": {} }
            },
            {
                "name": "scribe_sync_issues",
                "label": "Sync issues",
                "description": "Run read-only issue reconciliation for a repo binding and record observed forge changes",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "repo": { "type": "string", "description": "Repo in org/name format (syncs all repos if omitted)" }
                    }
                }
            },
            {
                "name": "scribe_create_issue",
                "label": "Create issue",
                "description": "Create an issue on the configured forge",
                "parameters": {
                    "type": "object",
                    "required": ["repo", "title"],
                    "properties": {
                        "repo": { "type": "string", "description": "Repo in org/name format" },
                        "title": { "type": "string", "description": "Issue title" },
                        "body": { "type": "string", "description": "Issue body (markdown)" },
                        "labels": { "type": "array", "items": { "type": "string" }, "description": "Labels to apply" }
                    }
                }
            },
            {
                "name": "scribe_list_issues",
                "label": "List issues",
                "description": "List issues across repos in the active engagement, with optional filters",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "repo": { "type": "string", "description": "Filter to a specific repo (org/name)" },
                        "state": { "type": "string", "enum": ["open", "closed"], "description": "Filter by state (default: open)" },
                        "labels": { "type": "array", "items": { "type": "string" }, "description": "Filter by labels" }
                    }
                }
            },
            {
                "name": "scribe_log",
                "label": "Log work",
                "description": "Add a work log entry to the current engagement — use after significant work, decisions, or milestones",
                "parameters": {
                    "type": "object",
                    "required": ["content"],
                    "properties": {
                        "content": { "type": "string", "description": "Work log entry content" },
                        "category": {
                            "type": "string",
                            "enum": ["development", "architecture", "review", "deployment", "meeting", "investigation"],
                            "description": "Log entry category"
                        }
                    }
                }
            },
            {
                "name": "scribe_timeline",
                "label": "Timeline",
                "description": "Cross-repo timeline: commits, PRs, issues, and work logs for the active engagement",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "repo": { "type": "string", "description": "Filter to a specific repo (org/name)" },
                        "page": { "type": "integer", "description": "Page number (default: 1)" },
                        "per_page": { "type": "integer", "description": "Items per page (default: 20)" }
                    }
                }
            },
            {
                "name": "scribe_forge_status",
                "label": "Forge status",
                "description": "Health and connectivity status of all connected forges",
                "parameters": { "type": "object", "properties": {} }
            }
        ])
    }
}

#[async_trait::async_trait]
impl Extension for ScribeExtension {
    fn name(&self) -> &str {
        "scribe"
    }

    fn version(&self) -> &str {
        "0.1.0"
    }

    async fn handle_rpc(&self, method: &str, params: Value) -> omegon_extension::Result<Value> {
        match method {
            // ── v2 handshake ──
            "initialize" => Ok(json!({
                "protocol_version": 2,
                "extension_info": {
                    "name": self.name(),
                    "version": self.version(),
                    "sdk_version": "0.16.0"
                },
                "capabilities": {
                    "tools": true,
                    "widgets": false,
                    "mind": false,
                    "vox": false,
                    "resources": false,
                    "prompts": false,
                    "sampling": false,
                    "elicitation": false,
                    "streaming": false
                },
                "tools": Self::tool_definitions()
            })),

            // ── Tool discovery (v1 + v2) ──
            "get_tools" | "tools/list" => Ok(Self::tool_definitions()),

            // ── Tool execution (v2) ──
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                self.handle_rpc(name, args).await
            }

            // ── Tool execution (v1) ──
            "execute_tool" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("args").cloned().unwrap_or(json!({}));
                self.handle_rpc(name, args).await
            }

            "bootstrap_secrets" => {
                // Receive secrets from omegon's SecretsManager.
                // These were resolved via keyring/env/vault/etc. and delivered
                // over the pipe — never touch disk or env vars.
                let secrets: std::collections::HashMap<String, String> =
                    serde_json::from_value(params)
                        .map_err(|e| ExtError::invalid_params(&format!("invalid secrets: {e}")))?;
                let mut rt = self.runtime.lock().await;
                rt.bootstrap_secrets(secrets);
                Ok(json!({ "acknowledged": true }))
            }

            "scribe_engagement_status" => {
                let rt = self.runtime.lock().await;
                Ok(rt.engagement_status())
            }

            "scribe_sync_issues" => {
                let repo = params
                    .get("repo")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                let rt = self.runtime.lock().await;
                rt.sync_issues(repo.as_deref())
                    .await
                    .map_err(|e| ExtError::internal_error(&format!("{e:#}")))
            }

            "scribe_create_issue" => {
                let title = params
                    .get("title")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ExtError::invalid_params("title is required"))?;
                let repo = params
                    .get("repo")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ExtError::invalid_params("repo is required"))?;
                let body = params.get("body").and_then(|v| v.as_str()).unwrap_or("");
                let labels: Vec<String> = params
                    .get("labels")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                let rt = self.runtime.lock().await;
                rt.create_issue(repo, title, body, &labels)
                    .await
                    .map_err(|e| ExtError::internal_error(&format!("{e:#}")))
            }

            "scribe_list_issues" => {
                let repo = params.get("repo").and_then(|v| v.as_str());
                let state = params.get("state").and_then(|v| v.as_str());
                let labels: Vec<String> = params
                    .get("labels")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                let rt = self.runtime.lock().await;
                rt.list_issues(repo, state, &labels)
                    .await
                    .map_err(|e| ExtError::internal_error(&format!("{e:#}")))
            }

            "scribe_log" => {
                let content = params
                    .get("content")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ExtError::invalid_params("content is required"))?;
                let category = params
                    .get("category")
                    .and_then(|v| v.as_str())
                    .unwrap_or("development");

                let rt = self.runtime.lock().await;
                rt.log_work(content, category)
                    .map_err(|e| ExtError::internal_error(&format!("{e:#}")))
            }

            "scribe_timeline" => {
                let repo = params.get("repo").and_then(|v| v.as_str());
                let per_page = params
                    .get("per_page")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(20) as usize;

                let rt = self.runtime.lock().await;
                rt.timeline(repo, per_page)
                    .await
                    .map_err(|e| ExtError::internal_error(&format!("{e:#}")))
            }

            "scribe_forge_status" => {
                let rt = self.runtime.lock().await;
                Ok(rt.forge_status().await)
            }

            _ => Err(ExtError::method_not_found(method)),
        }
    }
}
