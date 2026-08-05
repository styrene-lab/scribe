mod extension;

use std::future::Future;
use std::time::Duration;

use omegon_extension::Extension;
use styrene_secrets::ExposeSecret;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();

    match args.get(1).map(|s| s.as_str()) {
        Some("serve") => {
            if let Err(error) = run_server(&args[2..]).await {
                eprintln!("scribe server error: {error:#}");
                std::process::exit(1);
            }
        }

        Some("migrate") => {
            if let Err(error) = run_migrate(&args[2..]).await {
                eprintln!("scribe migration error: {error:#}");
                std::process::exit(1);
            }
        }

        Some("setup") => {
            if let Err(e) = run_setup().await {
                eprintln!("scribe setup error: {e:#}");
                std::process::exit(1);
            }
        }

        Some("auth") => {
            let forge = args.get(2).map(|s| s.as_str()).unwrap_or("github");
            if let Err(e) = run_auth(forge).await {
                eprintln!("scribe auth error: {e:#}");
                std::process::exit(1);
            }
        }

        Some("credential-helper") => {
            let operation = args.get(2).map(|s| s.as_str()).unwrap_or("get");
            let token_store =
                scribe::auth::TokenStore::new(&scribe::auth::TokenStore::default_path());
            if let Err(e) = scribe::credential::handle_credential(operation, &token_store).await {
                eprintln!("scribe credential-helper error: {e:#}");
                std::process::exit(1);
            }
        }

        Some("token-status") => {
            let store = scribe::auth::TokenStore::new(&scribe::auth::TokenStore::default_path());
            match store.list_hosts() {
                Ok(hosts) => {
                    if hosts.is_empty() {
                        println!("No stored tokens. Run: scribe-agent auth github");
                    } else {
                        println!("Stored tokens:");
                        for host in &hosts {
                            let status = match store.get_stored_token(host) {
                                Ok(Some(t)) if t.is_expired() => "expired",
                                Ok(Some(_)) => "valid",
                                _ => "error",
                            };
                            println!("  {host}: {status}");
                        }
                    }
                }
                Err(e) => eprintln!("error: {e:#}"),
            }
        }

        Some("help") | Some("--help") | Some("-h") => {
            print_help();
        }

        Some("--mcp") => {
            // MCP server mode — compatible with Claude Code, Cursor, etc.
            // In MCP mode, secrets come from env vars (MCP has no secret delivery).
            let ext = extension::ScribeExtension::new();

            // Bootstrap secrets — MCP doesn't have bootstrap_secrets RPC.
            // Try styrene-secrets store first (encrypted, keychain-backed),
            // then fall back to conventional env vars.
            let mut env_secrets = std::collections::HashMap::new();
            for (store_key, env_var) in [
                ("forge.github.token", "GITHUB_TOKEN"),
                ("forge.forgejo.token", "FORGEJO_TOKEN"),
            ] {
                if let Ok(val) = styrene_secrets::resolve_or_env(store_key, env_var) {
                    let token = String::from_utf8_lossy(val.expose_secret()).into_owned();
                    env_secrets.insert(env_var.to_string(), token);
                }
            }
            if !env_secrets.is_empty() {
                let secrets_json = serde_json::to_value(&env_secrets).unwrap();
                let _ = ext.handle_rpc("bootstrap_secrets", secrets_json).await;
            }

            omegon_extension::mcp_shim::serve_mcp(ext)
                .await
                .expect("scribe MCP server failed");
        }

        _ => {
            // Default: run as omegon extension (JSON-RPC over stdio, v2 bidirectional)
            omegon_extension::serve_v2(extension::ScribeExtension::new())
                .await
                .expect("scribe extension failed");
        }
    }
}

fn print_help() {
    println!("scribe-agent — forge sync engine for omegon");
    println!();
    println!("USAGE:");
    println!("  scribe-agent                     Run as omegon extension (default, v2 protocol)");
    println!("  scribe-agent --rpc               Run as omegon extension (explicit)");
    println!("  scribe-agent --mcp               Run as MCP server (Claude Code, Cursor, etc.)");
    println!("  scribe-agent serve [--listen ADDR] [--database-url URL]");
    println!("                     [--shutdown-timeout-seconds SECONDS]");
    println!("                                   Run the canonical HTTP read service");
    println!("  scribe-agent migrate [--database-url URL]");
    println!("                                   Apply PostgreSQL migrations and exit");
    println!("  scribe-agent setup               Interactive first-time setup");
    println!("  scribe-agent auth <forge>        Authenticate with a forge (github, forgejo)");
    println!("  scribe-agent token-status        Show stored authentication tokens");
    println!("  scribe-agent credential-helper   Git credential helper (called by git)");
    println!("  scribe-agent help                Show this help");
    println!();
    println!("MCP MODE (Claude Code / Cursor / Windsurf):");
    println!("  Add to your MCP config:");
    println!("  {{");
    println!("    \"mcpServers\": {{");
    println!("      \"scribe\": {{");
    println!("        \"command\": \"scribe-agent\",");
    println!("        \"args\": [\"--mcp\"]");
    println!("      }}");
    println!("    }}");
    println!("  }}");
    println!();
    println!("  Note: In MCP mode, set GITHUB_TOKEN as an environment variable.");
    println!("  MCP does not support omegon's secure secret delivery.");
    println!();
    println!("SETUP (Omegon mode):");
    println!("  1. omegon extension install https://github.com/styrene-lab/scribe");
    println!("  2. scribe-agent setup");
    println!("  3. Ask your agent to list issues or sync");
}

async fn run_migrate(args: &[String]) -> anyhow::Result<()> {
    let database_url =
        DatabaseConfig::parse(args, std::env::var("SCRIBE_DATABASE_URL").ok())?.database_url;
    let (mut client, connection) =
        tokio_postgres::connect(&database_url, tokio_postgres::NoTls).await?;
    let connection_task = tokio::spawn(connection);
    let version = scribe::persistence::migrate(&mut client).await?;
    drop(client);
    connection_task.await??;
    println!("Scribe PostgreSQL schema is at version {version}");
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct DatabaseConfig {
    database_url: String,
}

impl DatabaseConfig {
    fn parse(args: &[String], database_url_env: Option<String>) -> anyhow::Result<Self> {
        let mut database_url = database_url_env;
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--database-url" => {
                    index += 1;
                    database_url = Some(
                        args.get(index)
                            .cloned()
                            .ok_or_else(|| anyhow::anyhow!("--database-url requires a URL"))?,
                    );
                }
                unknown => anyhow::bail!("unknown migrate argument: {unknown}"),
            }
            index += 1;
        }
        Ok(Self {
            database_url: database_url
                .ok_or_else(|| anyhow::anyhow!("set SCRIBE_DATABASE_URL or pass --database-url"))?,
        })
    }
}

async fn run_server(args: &[String]) -> anyhow::Result<()> {
    use std::sync::Arc;

    let config = ServeConfig::parse(args, std::env::var("SCRIBE_DATABASE_URL").ok())?;
    let runtime = scribe::postgres_read::PostgresReadRuntime::connect(&config.database_url).await?;
    runtime.verify_ready().await?;
    let service = Arc::new(scribe::read_service::ReadService::new(runtime.reader()));
    let credential_resolver = Arc::new(scribe::postgres_refresh::StyreneCredentialResolver);
    let refresher = Arc::new(
        scribe::postgres_refresh::PostgresRepositoryRefresher::connect(
            &config.database_url,
            credential_resolver.clone(),
        )
        .await?,
    );
    let commander = Arc::new(
        scribe::work_command::PostgresWorkCommander::connect(
            &config.database_url,
            credential_resolver,
        )
        .await?,
    );
    let app = scribe::workbench::router().merge(scribe::http_api::router_with_state(
        scribe::http_api::HttpApiState::new(service)
            .with_refresher(refresher)
            .with_commander(commander),
    ));
    let listener = tokio::net::TcpListener::bind(&config.listen).await?;
    tracing::info!(address = %config.listen, "scribe HTTP service ready");
    serve_with_shutdown(listener, app, shutdown_signal(), config.shutdown_timeout).await
}

async fn serve_with_shutdown<F>(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    shutdown: F,
    shutdown_timeout: Duration,
) -> anyhow::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let mut server_task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    tokio::select! {
        result = &mut server_task => {
            result??;
            return Ok(());
        }
        () = shutdown => {}
    }

    let _ = shutdown_tx.send(());
    match tokio::time::timeout(shutdown_timeout, &mut server_task).await {
        Ok(result) => {
            result??;
            Ok(())
        }
        Err(_) => {
            server_task.abort();
            anyhow::bail!(
                "HTTP server did not drain within {} seconds",
                shutdown_timeout.as_secs()
            )
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler");
        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                result.expect("failed to install Ctrl-C handler");
            }
            _ = terminate.recv() => {}
        }
    }

    #[cfg(not(unix))]
    tokio::signal::ctrl_c()
        .await
        .expect("failed to install Ctrl-C handler");

    tracing::info!("shutdown signal received; draining HTTP connections");
}

#[derive(Debug, PartialEq, Eq)]
struct ServeConfig {
    listen: String,
    database_url: String,
    shutdown_timeout: Duration,
}

impl ServeConfig {
    fn parse(args: &[String], database_url_env: Option<String>) -> anyhow::Result<Self> {
        let mut listen = "127.0.0.1:3000".to_owned();
        let mut database_url = database_url_env;
        let mut shutdown_timeout = Duration::from_secs(30);
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--listen" => {
                    index += 1;
                    listen = args
                        .get(index)
                        .cloned()
                        .ok_or_else(|| anyhow::anyhow!("--listen requires an address"))?;
                }
                "--database-url" => {
                    index += 1;
                    database_url = Some(
                        args.get(index)
                            .cloned()
                            .ok_or_else(|| anyhow::anyhow!("--database-url requires a URL"))?,
                    );
                }
                "--shutdown-timeout-seconds" => {
                    index += 1;
                    let seconds = args
                        .get(index)
                        .ok_or_else(|| {
                            anyhow::anyhow!("--shutdown-timeout-seconds requires a positive integer")
                        })?
                        .parse::<u64>()?;
                    anyhow::ensure!(seconds > 0, "--shutdown-timeout-seconds must be positive");
                    shutdown_timeout = Duration::from_secs(seconds);
                }
                unknown => anyhow::bail!("unknown serve argument: {unknown}"),
            }
            index += 1;
        }
        let database_url = database_url
            .ok_or_else(|| anyhow::anyhow!("set SCRIBE_DATABASE_URL or pass --database-url"))?;
        Ok(Self {
            listen,
            database_url,
            shutdown_timeout,
        })
    }
}

async fn run_setup() -> anyhow::Result<()> {
    let data_dir = scribe::runtime::ScribeRuntime::default_data_dir();
    let config_path = data_dir.join("scribe.toml");

    println!("Scribe setup");
    println!("────────────");
    println!();

    // Check if config already exists
    if config_path.exists() {
        println!("Config found: {}", config_path.display());
        let config = scribe::store::ScribeConfig::load(&config_path)?;
        println!("  Forges: {}", config.forges.len());
        println!("  Engagements: {}", config.engagements.len());
        println!();
    } else {
        println!("No config found. Creating: {}", config_path.display());
        println!();
    }

    // Check for GitHub token
    let token_store = scribe::auth::TokenStore::new(&scribe::auth::TokenStore::default_path());
    let has_github =
        token_store.get_token("github.com")?.is_some() || std::env::var("GITHUB_TOKEN").is_ok();

    if has_github {
        println!("[ok] GitHub authentication configured");
    } else {
        println!("[!!] No GitHub token found");
        println!();
        println!("  Option A: Set GITHUB_TOKEN environment variable");
        println!("    export GITHUB_TOKEN=ghp_your_token_here");
        println!();
        println!("  Option B: OAuth2 device flow (recommended)");
        println!("    SCRIBE_GITHUB_CLIENT_ID=your_app_id scribe-agent auth github");
        println!();
        println!("  Option C: Add to omegon secrets (keyring)");
        println!("    Add to ~/.omegon/secrets.json:");
        println!("    {{ \"GITHUB_TOKEN\": \"keyring:github-token\" }}");
        println!();
    }

    // Write default config if missing
    if !config_path.exists() {
        let default_config = r#"# Scribe configuration
# Docs: https://github.com/styrene-lab/scribe/blob/main/docs/architecture.md

# ── Forge endpoints ─────────────────────────────────────────────────────────

[[forges]]
id = "github"
kind = "github"
base_url = "https://api.github.com"
token_secret = "GITHUB_TOKEN"

# ── Engagements ─────────────────────────────────────────────────────────────
# Uncomment and edit to track repos:
#
# [[engagements]]
# name = "my-project"
# status = "active"
#
# [engagements.forge]
# id = "github"
# kind = "github"
# base_url = "https://api.github.com"
# token_secret = "GITHUB_TOKEN"
#
# [[engagements.repos]]
# forge_org = "your-org"
# forge_repo = "your-repo"
# sync_issues = true
"#;
        std::fs::create_dir_all(&data_dir)?;
        std::fs::write(&config_path, default_config)?;
        println!();
        println!("Default config written to: {}", config_path.display());
        println!("Edit it to add your repos and engagements.");
    }

    // Show git credential helper setup
    println!();
    println!("Git credential helper (for HTTPS push/pull):");
    println!("  git config --global credential.https://github.com.helper \\");
    println!("    '!scribe-agent credential-helper'");

    println!();
    println!("Done. Your agent can now use scribe tools:");
    println!("  scribe_list_issues, scribe_sync_issues");

    Ok(())
}

async fn run_auth(forge: &str) -> anyhow::Result<()> {
    let token_store = scribe::auth::TokenStore::new(&scribe::auth::TokenStore::default_path());

    let client_id = match forge {
        "github" => std::env::var("SCRIBE_GITHUB_CLIENT_ID").unwrap_or_else(|_| {
            eprintln!("Set SCRIBE_GITHUB_CLIENT_ID to your GitHub OAuth App client ID.");
            eprintln!();
            eprintln!("Create one at: https://github.com/settings/applications/new");
            eprintln!("  Application name: scribe");
            eprintln!("  Homepage URL:     https://github.com/styrene-lab/scribe");
            eprintln!("  Device flow:      enabled");
            eprintln!("  Callback URL:     (leave blank)");
            eprintln!();
            eprintln!("Or use a personal access token instead:");
            eprintln!("  export GITHUB_TOKEN=ghp_your_token_here");
            std::process::exit(1);
        }),
        other => {
            anyhow::bail!("unknown forge: {other}. Supported: github");
        }
    };

    let config = scribe::auth::device_flow::DeviceFlowConfig::github(&client_id);

    let _token = scribe::auth::device_flow::run_device_flow(&config, &token_store, |device| {
        println!();
        println!("  Open: {}", device.verification_uri);
        println!("  Enter code: {}", device.user_code);
        println!();
        println!("  Waiting for authorization...");
    })
    .await?;

    println!();
    println!("Authenticated with github.com");
    println!(
        "Token stored at: {}",
        scribe::auth::TokenStore::default_path().display()
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn migrate_config_requires_database_url_and_rejects_unknown_arguments() {
        assert!(DatabaseConfig::parse(&[], None).is_err());
        assert!(DatabaseConfig::parse(&args(&["--unknown"]), Some("db".into())).is_err());
    }

    #[test]
    fn migrate_config_accepts_environment_and_explicit_override() {
        assert_eq!(
            DatabaseConfig::parse(&[], Some("postgresql://environment/scribe".into()))
                .unwrap()
                .database_url,
            "postgresql://environment/scribe"
        );
        assert_eq!(
            DatabaseConfig::parse(
                &args(&["--database-url", "postgresql://override/scribe"]),
                Some("postgresql://environment/scribe".into()),
            )
            .unwrap()
            .database_url,
            "postgresql://override/scribe"
        );
    }

    #[test]
    fn serve_config_requires_database_url() {
        let error = ServeConfig::parse(&[], None).unwrap_err();
        assert!(error.to_string().contains("SCRIBE_DATABASE_URL"));
    }

    #[test]
    fn serve_config_accepts_environment_default() {
        let config = ServeConfig::parse(&[], Some("postgresql://db/scribe".into())).unwrap();
        assert_eq!(config.listen, "127.0.0.1:3000");
        assert_eq!(config.database_url, "postgresql://db/scribe");
        assert_eq!(config.shutdown_timeout, Duration::from_secs(30));
    }

    #[test]
    fn serve_config_flags_override_defaults() {
        let config = ServeConfig::parse(
            &args(&[
                "--listen",
                "0.0.0.0:8080",
                "--database-url",
                "postgresql://override/scribe",
                "--shutdown-timeout-seconds",
                "12",
            ]),
            Some("postgresql://environment/scribe".into()),
        )
        .unwrap();
        assert_eq!(config.listen, "0.0.0.0:8080");
        assert_eq!(config.database_url, "postgresql://override/scribe");
        assert_eq!(config.shutdown_timeout, Duration::from_secs(12));
    }

    #[test]
    fn serve_config_rejects_missing_values_and_unknown_arguments() {
        assert!(ServeConfig::parse(&args(&["--listen"]), Some("db".into())).is_err());
        assert!(ServeConfig::parse(&args(&["--database-url"]), None).is_err());
        assert!(ServeConfig::parse(
            &args(&["--shutdown-timeout-seconds", "0"]),
            Some("db".into())
        )
        .is_err());
        assert!(ServeConfig::parse(
            &args(&["--shutdown-timeout-seconds", "invalid"]),
            Some("db".into())
        )
        .is_err());
        assert!(ServeConfig::parse(&args(&["--unknown"]), Some("db".into())).is_err());
    }

    #[tokio::test]
    async fn server_stops_after_shutdown_signal() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(serve_with_shutdown(
            listener,
            axum::Router::new().route("/health", axum::routing::get(|| async { "ok" })),
            async move {
                let _ = shutdown_rx.await;
            },
            Duration::from_secs(1),
        ));

        let stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream.writable().await.unwrap();
        shutdown_tx.send(()).unwrap();

        tokio::time::timeout(Duration::from_secs(1), server)
            .await
            .expect("server did not stop")
            .unwrap()
            .unwrap();
    }
}
