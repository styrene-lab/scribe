//! GitHub integration smoke test.
//!
//! Run with:
//!   cargo test -p scribe --test github_smoke -- --ignored --nocapture
//!
//! Works without GITHUB_TOKEN for public repos (60 req/hr unauthenticated).
//! Set GITHUB_TOKEN for higher rate limits and private repo access.

use scribe::clients::github::GitHubForgeClient;
use scribe::forge::*;

fn github_client() -> GitHubForgeClient {
    let token = std::env::var("GITHUB_TOKEN").ok();
    let endpoint = ForgeEndpoint {
        id: "github".into(),
        kind: ForgeKind::GitHub,
        base_url: "https://api.github.com".into(),
        token_secret: Some("GITHUB_TOKEN".into()),
    };
    if token.is_some() {
        eprintln!("  (authenticated)");
    } else {
        eprintln!("  (unauthenticated — 60 req/hr limit)");
    }
    GitHubForgeClient::new(endpoint, token)
}

#[tokio::test]
#[ignore]
async fn list_repos_for_org() {
    let client = github_client();
    let repos = client.list_repos("styrene-lab").await.unwrap();

    println!("Found {} repos in styrene-lab:", repos.len());
    for repo in &repos {
        println!(
            "  {} ({}) — {}",
            repo.full_name,
            if repo.private { "private" } else { "public" },
            repo.description
        );
    }

    assert!(!repos.is_empty(), "expected at least one repo");
}

#[tokio::test]
#[ignore]
async fn list_repos_for_user() {
    let client = github_client();
    let repos = client.list_repos("cwilson613").await.unwrap();

    println!("Found {} repos for cwilson613:", repos.len());
    for repo in repos.iter().take(10) {
        println!("  {}", repo.full_name);
    }
    if repos.len() > 10 {
        println!("  ... and {} more", repos.len() - 10);
    }

    assert!(!repos.is_empty());
}

#[tokio::test]
#[ignore]
async fn list_issues_omegon() {
    let client = github_client();
    let issues = client
        .list_issues("styrene-lab", "omegon", &ListOpts::default())
        .await
        .unwrap();

    println!("Found {} open issues in styrene-lab/omegon:", issues.len());
    for issue in &issues {
        println!(
            "  #{}: {} [{}]",
            issue.number,
            issue.title,
            issue.labels.join(", ")
        );
    }
}

#[tokio::test]
#[ignore]
async fn list_labels_omegon() {
    let client = github_client();
    let labels = client.list_labels("styrene-lab", "omegon").await.unwrap();

    println!("Labels in styrene-lab/omegon ({}):", labels.len());
    for label in &labels {
        println!(
            "  {} (#{}) {:?}",
            label.name, label.color, label.description
        );
    }
}

#[tokio::test]
#[ignore]
async fn observe_issues_dry_run() {
    let client = github_client();
    let issues = client
        .list_issues("styrene-lab", "omegon", &ListOpts::default())
        .await
        .unwrap();

    println!("Observed {} issues from styrene-lab/omegon", issues.len());
    for issue in &issues {
        println!(
            "  #{} {} [{}] {}",
            issue.number,
            issue.title,
            issue.labels.join(", "),
            issue.url
        );
    }

    let unique_numbers = issues
        .iter()
        .map(|issue| issue.number)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(unique_numbers.len(), issues.len());
}
