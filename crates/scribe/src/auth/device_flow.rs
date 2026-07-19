//! OAuth2 device authorization grant (RFC 8628).
//!
//! Used for interactive CLI authentication against forges that support it:
//! - GitHub: https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow
//! - Forgejo: OAuth2 device flow support
//! - Any OIDC provider (Keycloak, etc.)
//!
//! Flow:
//! 1. POST device code request → get user_code + verification_uri
//! 2. Display code to user, they open the URI in a browser
//! 3. Poll token endpoint until authorized or timeout

use anyhow::{Context, Result, bail};
use chrono::Utc;
use serde::Deserialize;
use tracing::{debug, info};

use super::TokenStore;

/// Configuration for an OAuth2 device flow.
#[derive(Debug, Clone)]
pub struct DeviceFlowConfig {
    /// OAuth2 client ID (registered with the forge).
    pub client_id: String,
    /// Device authorization endpoint (must be HTTPS unless allow_insecure is set).
    pub device_auth_url: String,
    /// Token endpoint (must be HTTPS unless allow_insecure is set).
    pub token_url: String,
    /// Requested scopes.
    pub scopes: Vec<String>,
    /// Host key for token storage (e.g., "github.com").
    pub host: String,
    /// Allow HTTP endpoints (for local development only — NEVER in production).
    pub allow_insecure: bool,
}

impl DeviceFlowConfig {
    /// Preset for GitHub OAuth2 device flow.
    ///
    /// Requires a GitHub OAuth App client_id. You can create one at:
    /// https://github.com/settings/applications/new
    /// (set "Device flow" to enabled, no callback URL needed)
    pub fn github(client_id: &str) -> Self {
        Self {
            client_id: client_id.to_string(),
            device_auth_url: "https://github.com/login/device/code".to_string(),
            token_url: "https://github.com/login/oauth/access_token".to_string(),
            scopes: vec!["repo".to_string()],
            host: "github.com".to_string(),
            allow_insecure: false,
        }
    }

    /// Preset for a Forgejo instance.
    pub fn forgejo(base_url: &str, client_id: &str) -> Self {
        let base = base_url.trim_end_matches('/');
        let is_local = base.starts_with("http://localhost") || base.starts_with("http://127.0.0.1");
        Self {
            client_id: client_id.to_string(),
            device_auth_url: format!("{base}/login/oauth/authorize/device"),
            token_url: format!("{base}/login/oauth/access_token"),
            scopes: vec!["repo".to_string()],
            host: url_to_host(base).unwrap_or_else(|| "forgejo.local".to_string()),
            allow_insecure: is_local,
        }
    }

    /// Generic OIDC provider (Keycloak, etc.)
    pub fn oidc(host: &str, device_auth_url: &str, token_url: &str, client_id: &str) -> Self {
        Self {
            client_id: client_id.to_string(),
            device_auth_url: device_auth_url.to_string(),
            token_url: token_url.to_string(),
            scopes: vec!["openid".to_string(), "profile".to_string()],
            host: host.to_string(),
            allow_insecure: false,
        }
    }

    /// Validate that endpoints use HTTPS (unless allow_insecure is set).
    fn validate_tls(&self) -> Result<()> {
        if self.allow_insecure {
            return Ok(());
        }
        if !self.device_auth_url.starts_with("https://") {
            bail!(
                "device_auth_url must use HTTPS: {}. \
                 Use allow_insecure for local development only.",
                self.device_auth_url
            );
        }
        if !self.token_url.starts_with("https://") {
            bail!(
                "token_url must use HTTPS: {}. \
                 Use allow_insecure for local development only.",
                self.token_url
            );
        }
        Ok(())
    }
}

/// Response from the device authorization endpoint.
///
/// Note: `device_code` is a bearer-equivalent secret — do not log it.
/// Custom Debug impl omits it.
#[derive(Deserialize)]
pub struct DeviceCodeResponse {
    /// The device verification code — treat as secret (bearer-equivalent).
    pub(crate) device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    /// Polling interval in seconds.
    #[serde(default = "default_interval")]
    pub interval: u64,
    /// Code lifetime in seconds.
    #[serde(default = "default_expires")]
    pub expires_in: u64,
}

impl std::fmt::Debug for DeviceCodeResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCodeResponse")
            .field("device_code", &"[REDACTED]")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("interval", &self.interval)
            .field("expires_in", &self.expires_in)
            .finish()
    }
}

fn default_interval() -> u64 {
    5
}
fn default_expires() -> u64 {
    900
}

/// Response from the token endpoint.
///
/// `access_token` and `refresh_token` are secrets — custom Debug redacts them.
/// `access_token` is Option because error responses don't include it.
#[derive(Deserialize)]
pub struct TokenResponse {
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub token_type: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u64>,
    #[serde(default)]
    pub scope: Option<String>,
    /// Error field — present when authorization is pending.
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub error_description: Option<String>,
}

impl std::fmt::Debug for TokenResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenResponse")
            .field(
                "access_token",
                &self.access_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("token_type", &self.token_type)
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_in", &self.expires_in)
            .field("scope", &self.scope)
            .field("error", &self.error)
            .finish()
    }
}

/// Run the OAuth2 device flow interactively.
///
/// Returns the access token on success. The caller is responsible for
/// displaying the user_code and verification_uri to the user.
pub async fn run_device_flow(
    config: &DeviceFlowConfig,
    token_store: &TokenStore,
    on_user_prompt: impl FnOnce(&DeviceCodeResponse),
) -> Result<String> {
    // Validate HTTPS before making any requests
    config.validate_tls()?;

    let http = reqwest::Client::new();

    // Step 1: Request device code
    let scope_str = config.scopes.join(" ");
    let resp = http
        .post(&config.device_auth_url)
        .header("Accept", "application/json")
        .form(&[
            ("client_id", config.client_id.as_str()),
            ("scope", &scope_str),
        ])
        .send()
        .await
        .context("failed to request device code")?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        if status.as_u16() == 401 || status.as_u16() == 422 {
            bail!(
                "device code request rejected ({status}). \
                 Check that your OAuth App client_id is correct and has Device Flow enabled. \
                 Response: {body}"
            );
        }
        bail!("device code request failed ({status}): {body}");
    }

    let device: DeviceCodeResponse = resp
        .json()
        .await
        .context("failed to parse device code response")?;

    // Step 2: Validate verification URI matches expected domain
    validate_verification_uri(&device.verification_uri, &config.host)?;

    // Step 3: Display to user
    on_user_prompt(&device);

    // Step 4: Poll for token
    // RFC 8628 §3.5: on slow_down, increase interval by 5 seconds (cumulative)
    let deadline = Utc::now() + chrono::Duration::seconds(device.expires_in as i64);
    let mut interval_secs = device.interval;

    loop {
        if Utc::now() >= deadline {
            bail!("device flow timed out — user did not authorize in time");
        }

        tokio::time::sleep(std::time::Duration::from_secs(interval_secs)).await;

        let resp = http
            .post(&config.token_url)
            .header("Accept", "application/json")
            .form(&[
                ("client_id", config.client_id.as_str()),
                ("device_code", device.device_code.as_str()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send()
            .await;

        let resp = match resp {
            Ok(r) => r,
            Err(e) => {
                debug!(error = %e, "token poll request failed, retrying");
                continue;
            }
        };

        let token_resp: TokenResponse = match resp.json().await {
            Ok(t) => t,
            Err(e) => {
                debug!(error = %e, "failed to parse token response, retrying");
                continue;
            }
        };

        // Check for pending/slow_down/error
        if let Some(ref error) = token_resp.error {
            match error.as_str() {
                "authorization_pending" => {
                    debug!("authorization pending, polling...");
                    continue;
                }
                "slow_down" => {
                    // RFC 8628 §3.5: MUST increase interval by 5 seconds
                    interval_secs += 5;
                    debug!(
                        new_interval = interval_secs,
                        "slow_down — increasing poll interval"
                    );
                    continue;
                }
                "expired_token" => {
                    bail!("device code expired — run auth again");
                }
                "access_denied" => {
                    bail!("user denied the authorization request");
                }
                other => {
                    let desc = token_resp.error_description.as_deref().unwrap_or("");
                    bail!("OAuth2 error: {other} — {desc}");
                }
            }
        }

        // Success — access_token must be present
        let access_token = token_resp
            .access_token
            .context("token response missing access_token field")?;

        info!(host = %config.host, "authenticated successfully");

        token_store.store_oauth_token(
            &config.host,
            &access_token,
            token_resp.refresh_token.as_deref(),
            token_resp.expires_in,
            token_resp.scope.as_deref(),
        )?;

        return Ok(access_token);
    }
}

/// Validate that the verification URI returned by the authorization server
/// points to the expected domain. Prevents phishing if the auth endpoint
/// is compromised or returns a redirect to an attacker-controlled site.
fn validate_verification_uri(uri: &str, expected_host: &str) -> Result<()> {
    let uri_host =
        url_to_host(uri).ok_or_else(|| anyhow::anyhow!("verification_uri has no host: {uri}"))?;

    // Known domain mappings (auth domains that differ from API hosts)
    let allowed = match expected_host {
        "github.com" => &["github.com"][..],
        host if host.contains("github") => &["github.com"],
        _ => {
            // For self-hosted forges, the verification URI should match
            // the configured host
            if uri_host == expected_host {
                return Ok(());
            }
            tracing::warn!(
                expected = expected_host,
                actual = %uri_host,
                "verification_uri domain does not match expected host"
            );
            bail!(
                "verification_uri domain mismatch: expected {expected_host}, got {uri_host}. \
                 If this is intentional, verify the URL manually: {uri}"
            );
        }
    };

    if !allowed.contains(&uri_host.as_str()) {
        bail!(
            "verification_uri domain mismatch: expected one of {:?}, got {uri_host}. \
             Possible phishing attempt. URI: {uri}",
            allowed
        );
    }

    Ok(())
}

fn url_to_host(url: &str) -> Option<String> {
    let stripped = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    Some(stripped.split('/').next()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_preset() {
        let config = DeviceFlowConfig::github("Iv1.abc123");
        assert_eq!(config.host, "github.com");
        assert!(config.device_auth_url.contains("github.com"));
        assert!(config.scopes.contains(&"repo".to_string()));
        assert!(!config.allow_insecure);
    }

    #[test]
    fn forgejo_preset() {
        let config = DeviceFlowConfig::forgejo("https://forge.example.com", "my-app");
        assert_eq!(config.host, "forge.example.com");
        assert!(config.device_auth_url.contains("forge.example.com"));
        assert!(!config.allow_insecure);
    }

    #[test]
    fn forgejo_localhost_allows_insecure() {
        let config = DeviceFlowConfig::forgejo("http://localhost:3000", "my-app");
        assert!(config.allow_insecure);
    }

    #[test]
    fn tls_validation_rejects_http() {
        let config = DeviceFlowConfig {
            client_id: "test".into(),
            device_auth_url: "http://evil.com/auth".into(),
            token_url: "https://evil.com/token".into(),
            scopes: vec![],
            host: "evil.com".into(),
            allow_insecure: false,
        };
        assert!(config.validate_tls().is_err());
    }

    #[test]
    fn tls_validation_accepts_https() {
        let config = DeviceFlowConfig::github("test");
        assert!(config.validate_tls().is_ok());
    }

    #[test]
    fn url_to_host_parsing() {
        assert_eq!(url_to_host("https://github.com"), Some("github.com".into()));
        assert_eq!(
            url_to_host("http://localhost:3000/path"),
            Some("localhost:3000".into())
        );
    }
}
