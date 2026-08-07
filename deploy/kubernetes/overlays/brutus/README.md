# Brutus deployment overlay

This overlay adapts the portable Scribe base to the observed Brutus K3s cluster.
It is intentionally renderable before deployment, but it is **not directly
applicable** until the two placeholders below are resolved.

## Observed cluster assumptions

Validated against `~/.kube/config-brutus` on 2026-08-07:

- namespace: `styrene-hub`;
- schedulable node: `brutus` (`kubernetes.io/hostname=brutus`);
- storage class: `local-path`;
- Forgejo and Signum namespace: `styrene-forge`;
- Envoy Gateway namespace: `envoy-gateway-system`;
- Vault auth object: `styrene-hub/styrene-hub-vault-auth`;
- image pull secret: `styrene-hub/ghcr-secret`.

## Required pre-deployment actions

1. Publish a Scribe release image and replace
   `sha256:REPLACE_WITH_RELEASE_DIGEST` in `kustomization.yaml` with the
   immutable multi-architecture manifest digest.
2. Create the Vault KV-v2 entry at `secret/styrene-hub/scribe/database` with
   strong `username` and `password` values. Do not commit either value.
3. Extend the existing Vault Kubernetes role/policy for `styrene-hub` so the
   operator can read `secret/data/styrene-hub/scribe/database`.
4. Confirm `VaultStaticSecret/scribe-database`, `scribe-runtime`, and
   `scribe-migrator` report a successful sync before starting PostgreSQL or
   migrations.

The first Brutus deployment deliberately uses one database identity for both
runtime and migrations. This reduces bootstrap machinery but does not provide
least privilege. Split the runtime and owner/migrator roles before production
hardening.

## Render and validate

```bash
kubectl kustomize deploy/kubernetes/overlays/brutus > /tmp/scribe-brutus.yaml
KUBECONFIG="$HOME/.kube/config-brutus" \
  kubectl apply --dry-run=server -f /tmp/scribe-brutus.yaml
```

Do not apply the rendered manifest while the release digest placeholder is
present. The migration Job must complete successfully before the Deployment is
scaled up.

## Persistence tradeoff

PostgreSQL uses a 5 GiB `local-path` PVC pinned to `brutus`. This is appropriate
for initial single-node dogfooding, not high availability. A database backup
and restore drill remains required before treating this deployment as durable.
