//! Stable Scribe authorization seam.
//!
//! Authentication adapters provide principal facts and a delegation ceiling.
//! Policy adapters decide whether that principal may perform a typed action on
//! a resource in the current context. HTTP handlers do not interpret Signum
//! profile fields or depend directly on the evolving `styrene-policy` API.

use std::collections::BTreeSet;

/// Authenticated facts supplied by a trusted authentication boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticatedPrincipal {
    /// Canonical Styrene identity hash from the validated Signum `sub` claim.
    pub subject: String,
    /// OAuth scopes delegated to this client. These are a ceiling, not a final
    /// resource authorization decision.
    pub delegated_scopes: BTreeSet<String>,
}

impl AuthenticatedPrincipal {
    pub fn new(
        subject: impl Into<String>,
        delegated_scopes: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<Self, AuthorizationError> {
        let subject = subject.into();
        if subject.trim().is_empty() {
            return Err(AuthorizationError::MissingIdentity);
        }
        Ok(Self {
            subject,
            delegated_scopes: delegated_scopes.into_iter().map(Into::into).collect(),
        })
    }
}

/// Scribe-owned action vocabulary. Mapping to `styrene-policy::ActionRef` is
/// isolated in a future policy adapter rather than spread through handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkAction {
    Read,
    ReadBody,
    SetState,
    RefreshRepository,
}

impl WorkAction {
    /// Stable OAuth delegation scope at the Signum boundary, when required.
    pub const fn delegation_scope(self) -> Option<&'static str> {
        match self {
            Self::Read | Self::RefreshRepository => None,
            Self::ReadBody => Some("work:body:read"),
            Self::SetState => Some("work:state:set"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkResource {
    pub workspace_id: String,
    pub kind: &'static str,
    pub id: Option<String>,
}

impl WorkResource {
    pub fn workspace(workspace_id: impl Into<String>) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            kind: "workspace",
            id: None,
        }
    }

    pub fn work_item(workspace_id: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            kind: "work_item",
            id: Some(id.into()),
        }
    }

    pub fn repository(workspace_id: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            kind: "repository",
            id: Some(id.into()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthorizationContext {
    pub attributes: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorizationRequest<'a> {
    pub principal: &'a AuthenticatedPrincipal,
    pub action: WorkAction,
    pub resource: WorkResource,
    pub context: AuthorizationContext,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthorizationDecision {
    Allow,
    Deny { code: &'static str, message: String },
}

pub trait Authorizer: Send + Sync {
    fn authorize(&self, request: &AuthorizationRequest<'_>) -> AuthorizationDecision;
}

/// Transitional policy: enforce only the OAuth delegation ceiling. Resource-
/// and context-aware decisions will replace this implementation through the
/// `Authorizer` trait as `styrene-policy` stabilizes.
#[derive(Debug, Default)]
pub struct DelegationCeilingAuthorizer;

impl Authorizer for DelegationCeilingAuthorizer {
    fn authorize(&self, request: &AuthorizationRequest<'_>) -> AuthorizationDecision {
        let Some(required) = request.action.delegation_scope() else {
            return AuthorizationDecision::Allow;
        };
        if request.principal.delegated_scopes.contains(required) {
            AuthorizationDecision::Allow
        } else {
            AuthorizationDecision::Deny {
                code: "delegation_scope_missing",
                message: format!("{required} delegation scope is required"),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AuthorizationError {
    #[error("missing authenticated identity")]
    MissingIdentity,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request<'a>(
        principal: &'a AuthenticatedPrincipal,
        action: WorkAction,
    ) -> AuthorizationRequest<'a> {
        AuthorizationRequest {
            principal,
            action,
            resource: WorkResource::work_item("workspace-1", "item-1"),
            context: AuthorizationContext::default(),
        }
    }

    #[test]
    fn oauth_names_remain_stable_at_the_identity_boundary() {
        assert_eq!(
            WorkAction::ReadBody.delegation_scope(),
            Some("work:body:read")
        );
        assert_eq!(
            WorkAction::SetState.delegation_scope(),
            Some("work:state:set")
        );
    }

    #[test]
    fn delegation_ceiling_denies_missing_scope() {
        let principal = AuthenticatedPrincipal::new(
            "aaaa1111bbbb2222cccc3333dddd4444",
            std::iter::empty::<&str>(),
        )
        .unwrap();
        assert!(matches!(
            DelegationCeilingAuthorizer.authorize(&request(&principal, WorkAction::ReadBody)),
            AuthorizationDecision::Deny {
                code: "delegation_scope_missing",
                ..
            }
        ));
    }

    #[test]
    fn delegation_ceiling_allows_matching_scope() {
        let principal =
            AuthenticatedPrincipal::new("aaaa1111bbbb2222cccc3333dddd4444", ["work:body:read"])
                .unwrap();
        assert_eq!(
            DelegationCeilingAuthorizer.authorize(&request(&principal, WorkAction::ReadBody)),
            AuthorizationDecision::Allow
        );
    }
}
