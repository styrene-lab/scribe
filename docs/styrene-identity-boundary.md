# Scribe boundary with Styrene Identity

Status: integration constraint; token validation is not yet implemented in Scribe.

## Canonical identity owner

Styrene Identity owns cryptographic identity derivation and the stable mesh identity. Signum is the Hub OIDC bridge. Scribe must consume Signum identity through standard OIDC access tokens; it must not define a parallel subject namespace, derive identity keys, or treat a Forgejo account as the operator identity.

The canonical operator subject is the Signum `sub` claim: the Styrene identity hash (the truncated SHA-256 identity identifier). Scribe audit records must preserve this value exactly. Display names, usernames, email addresses, and Forgejo account IDs are attributes, not durable subjects.

## Verified current Signum token contract

The implemented Signum access token currently contains:

- `iss`
- `sub`
- `aud`
- `exp`
- `iat`
- OAuth `scope`

It is signed with EdDSA and identified by `kid = signum-1`. Signum currently issues the fixed access-token scope `openid profile email`. The richer roles/groups/custom claims shown in Signum's design document are not present in the implemented access-token type and therefore are not a usable authorization contract yet.

## Scribe integration rule

Scribe's production HTTP boundary must accept a bearer access token and validate it against Signum's OIDC metadata/JWKS. Validation must include:

1. EdDSA signature and recognized `kid`;
2. exact configured issuer;
3. Scribe-specific audience;
4. expiration and issued-at bounds;
5. non-empty `sub` in the Styrene identity-hash format.

The validated `sub` becomes the actor subject. Scribe must not accept an externally supplied subject header as identity evidence.

## Authorization contract freeze

Scribe owns a narrow authorization seam in `crates/scribe/src/authorization.rs`:

- Authentication adapters supply an `AuthenticatedPrincipal` containing only a canonical subject and delegated OAuth scopes.
- OAuth scopes such as `work:body:read` and `work:state:set` are delegation ceilings, not final resource authorization decisions.
- HTTP handlers request typed `WorkAction` decisions against a `WorkResource` through the local `Authorizer` trait.
- The transitional `DelegationCeilingAuthorizer` preserves current behavior while the resource-policy API settles.
- A future adapter may map `WorkAction`, `WorkResource`, and `AuthorizationContext` to `styrene-policy`; handlers must not import or construct upstream policy types directly.
- Signum profile roles and signed roster entries must not be treated as Scribe resource-policy decisions.

A future adapter owns any mapping from these typed actions to the upstream policy vocabulary. Scribe deliberately does not freeze candidate `styrene-policy` action strings while that contract is evolving.

Authorization is a separate contract. Scribe currently uses local capability names (`work:body:read` and `work:state:set`), but Signum does not currently issue those capabilities. Until Styrene defines the canonical role/scope-to-capability mapping, Scribe must not encode a guessed mapping into token parsing. The mapping belongs in a shared Styrene authorization contract or in an explicitly configured Hub policy layer whose decision is cryptographically bound to the validated subject and request.

## Current temporary scaffold

The current `X-Scribe-Subject` and `X-Scribe-Capabilities` handling is test/development scaffolding. It is not a Styrene Identity integration and is unsafe on an externally reachable listener because clients can forge both values.

Until bearer-token validation lands:

- expose Scribe only behind the trusted Hub gateway;
- strip client-supplied `X-Scribe-Subject` and `X-Scribe-Capabilities` at that gateway;
- allow network ingress only from the gateway workload;
- do not describe these headers as canonical identity claims;
- do not use this scaffold as evidence that Signum integration is complete.

The Kubernetes base's gateway-only ingress policy is necessary containment, but it does not replace cryptographic token validation.

## Non-drift acceptance criteria

A production identity increment is complete only when tests prove:

- a valid Signum token for the Scribe audience yields the exact Styrene identity hash as the audit subject;
- wrong issuer, wrong audience, expired token, unknown key, invalid signature, and missing subject are rejected;
- spoofed `X-Scribe-Subject` and `X-Scribe-Capabilities` cannot change identity or authorization;
- capability decisions come from a documented Styrene authorization mapping rather than Scribe-specific interpretation of Signum profile fields;
- key rotation through JWKS does not require restarting or redeploying Scribe;
- no Styrene root secret or derived private identity key is present in Scribe.

## Required upstream decision

Before implementing capability extraction, Styrene Identity/Signum must define one canonical authorization representation for service APIs: OAuth scopes, role claims plus a shared role mapping, or a signed policy-decision assertion. Scribe should then consume that shared contract rather than inventing a service-local token shape.
