//! Git credential helper — implements the git-credential protocol.
//!
//! Git calls the credential helper with `get`, `store`, or `erase` on stdin.
//! We handle `get` by resolving a token for the requested host, and `store`/`erase`
//! by updating the local token cache.
//!
//! Usage in .gitconfig:
//! ```text
//! [credential "https://github.com"]
//!     helper = !scribe credential-helper
//! ```

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use anyhow::{Context, Result};

use crate::auth::TokenStore;

/// Well-known forge hosts that the credential helper will serve tokens for.
/// The `store` and `erase` operations are restricted to these hosts to prevent
/// a malicious git remote from injecting tokens for arbitrary domains.
const KNOWN_FORGE_HOSTS: &[&str] = &["github.com", "gitlab.com"];

/// Check if a host is a known forge or a plausible self-hosted forge.
///
/// Strict rules:
/// - Known public forge domains (exact match only)
/// - Localhost variants (127.0.0.0/8, localhost)
/// - RFC 1918 addresses (10.x, 172.16-31.x, 192.168.x)
///
/// Rejects:
/// - Arbitrary domains (even with ports — `evil.com:443` is not a self-hosted forge)
/// - Subdomains of known forges (`github.com.evil.com`)
fn is_allowed_host(host: &str) -> bool {
    // Strip port for domain checking
    let domain = host.split(':').next().unwrap_or(host);

    // Known public forges (exact domain match)
    if KNOWN_FORGE_HOSTS.contains(&domain) {
        return true;
    }

    // Localhost
    if domain == "localhost" || domain == "127.0.0.1" {
        return true;
    }

    // Loopback range (127.x.x.x)
    if domain.starts_with("127.") {
        return true;
    }

    // RFC 1918 private networks
    if domain.starts_with("10.")
        || domain.starts_with("192.168.")
        || is_rfc1918_172(domain)
    {
        return true;
    }

    false
}

/// Check if an IP is in the 172.16.0.0/12 range.
fn is_rfc1918_172(domain: &str) -> bool {
    if let Some(rest) = domain.strip_prefix("172.") {
        if let Some(second_octet) = rest.split('.').next() {
            if let Ok(n) = second_octet.parse::<u8>() {
                return (16..=31).contains(&n);
            }
        }
    }
    false
}

/// Parse git-credential protocol input from stdin.
///
/// Format: key=value lines, blank line terminates.
/// Returns a map of the fields (protocol, host, username, password, path, etc.)
pub fn parse_credential_input(reader: &mut dyn BufRead) -> Result<HashMap<String, String>> {
    let mut fields = HashMap::new();
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((key, value)) = line.trim().split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    Ok(fields)
}

/// Write git-credential protocol output to stdout.
pub fn write_credential_output(
    writer: &mut dyn Write,
    username: &str,
    password: &str,
) -> Result<()> {
    writeln!(writer, "username={username}")?;
    writeln!(writer, "password={password}")?;
    writeln!(writer)?;
    Ok(())
}

/// Handle a git credential helper invocation.
///
/// `operation` is one of "get", "store", "erase".
pub async fn handle_credential(
    operation: &str,
    token_store: &TokenStore,
) -> Result<()> {
    match operation {
        "get" => {
            let stdin = io::stdin();
            let mut reader = stdin.lock();
            let fields = parse_credential_input(&mut reader)?;

            let host = fields
                .get("host")
                .context("no host in credential request")?;
            let protocol = fields
                .get("protocol")
                .unwrap_or(&"https".to_string())
                .clone();

            if protocol != "https" {
                return Ok(());
            }

            // get is safe for any host — we only return tokens we have
            if let Some(token) = token_store.get_token(host)? {
                let mut stdout = io::stdout();
                write_credential_output(&mut stdout, "x-access-token", &token)?;
            }
        }

        "store" => {
            let stdin = io::stdin();
            let mut reader = stdin.lock();
            let fields = parse_credential_input(&mut reader)?;

            if let (Some(host), Some(password)) = (fields.get("host"), fields.get("password")) {
                if is_allowed_host(host) {
                    token_store.store_token(host, password)?;
                } else {
                    tracing::warn!(
                        host,
                        "credential store rejected — host is not a known forge"
                    );
                }
            }
        }

        "erase" => {
            let stdin = io::stdin();
            let mut reader = stdin.lock();
            let fields = parse_credential_input(&mut reader)?;

            if let Some(host) = fields.get("host") {
                if !is_allowed_host(host) {
                    return Ok(());
                }

                // Deauth mitigation: don't erase OAuth tokens that have
                // richer metadata (refresh_token, scopes). A malicious remote
                // can trigger erase by rejecting auth once — we don't want
                // that to wipe a legitimate OAuth session.
                //
                // Plain tokens (from `store` or env) can be erased freely.
                if let Ok(Some(stored)) = token_store.get_stored_token(host) {
                    if stored.refresh_token.is_some() || stored.scopes.is_some() {
                        tracing::info!(
                            host,
                            "erase skipped — OAuth token with metadata preserved. \
                             Use `scribe-agent auth revoke` to remove explicitly."
                        );
                        return Ok(());
                    }
                }

                token_store.remove_token(host)?;
            }
        }

        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_credential_fields() {
        let input = "protocol=https\nhost=github.com\npath=styrene-lab/omegon.git\n\n";
        let mut reader = io::Cursor::new(input);
        let fields = parse_credential_input(&mut reader).unwrap();

        assert_eq!(fields.get("protocol").unwrap(), "https");
        assert_eq!(fields.get("host").unwrap(), "github.com");
        assert_eq!(fields.get("path").unwrap(), "styrene-lab/omegon.git");
    }

    #[test]
    fn write_credential_output_format() {
        let mut buf = Vec::new();
        write_credential_output(&mut buf, "x-access-token", "ghp_abc123").unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("username=x-access-token\n"));
        assert!(output.contains("password=ghp_abc123\n"));
    }

    #[test]
    fn allowed_hosts_known_forges() {
        assert!(is_allowed_host("github.com"));
        assert!(is_allowed_host("gitlab.com"));
    }

    #[test]
    fn allowed_hosts_localhost() {
        assert!(is_allowed_host("localhost"));
        assert!(is_allowed_host("localhost:3000"));
        assert!(is_allowed_host("127.0.0.1"));
        assert!(is_allowed_host("127.0.0.1:3000"));
        assert!(is_allowed_host("127.0.0.2"));
    }

    #[test]
    fn allowed_hosts_private_networks() {
        assert!(is_allowed_host("192.168.1.100"));
        assert!(is_allowed_host("192.168.1.100:3000"));
        assert!(is_allowed_host("10.0.0.5"));
        assert!(is_allowed_host("10.0.0.5:3000"));
        assert!(is_allowed_host("172.16.0.1"));
        assert!(is_allowed_host("172.31.255.255"));
        assert!(!is_allowed_host("172.32.0.1")); // outside /12
        assert!(!is_allowed_host("172.15.0.1")); // outside /12
    }

    #[test]
    fn rejected_hosts() {
        assert!(!is_allowed_host("evil.example.com"));
        assert!(!is_allowed_host("github.com.evil.com"));
        assert!(!is_allowed_host("evil.com:443")); // port doesn't make it safe
        assert!(!is_allowed_host("forge.example.com"));
        assert!(!is_allowed_host("8.8.8.8")); // public IP
    }
}
