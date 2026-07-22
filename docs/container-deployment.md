# Container deployment

Scribe is packaged as a single, non-root OCI image. The runtime image starts the
canonical HTTP service on port 3000; PostgreSQL remains an external service and
owns all authoritative state.

## Build

Build an immutable image tag and record the source revision in its OCI metadata:

```bash
VERSION=0.1.0
REVISION=$(git rev-parse HEAD)
REVISION_SHORT=$(git rev-parse --short=12 HEAD)
podman build \
  --platform linux/amd64 \
  --build-arg VERSION="$VERSION" \
  --build-arg REVISION="$REVISION" \
  --tag "scribe:${VERSION}-${REVISION_SHORT}" \
  --file Containerfile .
```

On a target with a different architecture, change `--platform` explicitly. The
release workflow at `.github/workflows/release-image.yml` publishes
`linux/amd64` and `linux/arm64` images only from strict `vMAJOR.MINOR.PATCH`
tags. It emits immutable semver and `sha-<full revision>` tags, records the
manifest digest, generates an SPDX JSON SBOM, fails on fixable High/Critical
vulnerabilities, and keylessly signs then verifies the digest with GitHub OIDC.
Deployments must pin the resulting digest rather than either tag.

A release is initiated by pushing a new, never-reused tag after the commit has
passed normal review:

```bash
git tag -s v0.1.0 -m "Scribe v0.1.0"
git push origin v0.1.0
```

Published tags are immutable. If a release workflow fails after publication,
fix the cause and issue a new patch version; do not move or overwrite the tag.

## Migrate before starting the service

Use the same image for the controlled migration job and the application. Supply
the database URL at runtime through the deployment secret substrate; never bake
it into the image.

```bash
podman run --rm \
  --secret scribe_database_url,type=env,target=SCRIBE_DATABASE_URL \
  scribe:0.1.0-<revision> migrate
```

The migration must complete successfully before the new service is made ready.
Take and verify the required pre-migration backup first. Image rollback is safe
only while the resulting schema remains compatible; otherwise restore the
pre-migration backup before deploying the old image.

## Run

```bash
podman run --rm \
  --name scribe \
  --read-only \
  --cap-drop=all \
  --security-opt=no-new-privileges \
  --secret scribe_database_url,type=env,target=SCRIBE_DATABASE_URL \
  --publish 127.0.0.1:3000:3000 \
  scribe:0.1.0-<revision>
```

The image runs as numeric UID/GID `10001:10001`, contains no shell entrypoint,
and requires no writable application volume. On `SIGTERM` or `SIGINT`, the
service stops accepting new connections and allows active HTTP connections 30
seconds to drain before failing the process; override this bound with
`--shutdown-timeout-seconds`. Provider credentials must likewise be injected at
runtime through the Hub secret substrate.

## Probes

Configure the orchestrator against these internal endpoints:

- liveness: `GET /health/live`
- readiness: `GET /health/ready`

For a local smoke check:

```bash
curl --fail http://127.0.0.1:3000/health/live
curl --fail http://127.0.0.1:3000/health/ready
```

Readiness requires a compatible schema and a bounded PostgreSQL query. Provider
outages do not remove readiness; they are reported as degraded source health.
Do not expose probes, migrations, or administrative diagnostics through the
public provider-webhook route.

## Hub Kubernetes package

The Kustomize base in `deploy/kubernetes/base` provides the v0.x single-replica
Hub workload:

- a `Recreate` Scribe Deployment with fixed non-root identity, read-only root
  filesystem, dropped capabilities, runtime-default seccomp, explicit resource
  bounds, and a 45-second termination grace period;
- startup, readiness, and liveness probes against the internal health contract;
- a dedicated migration Job using the separate `scribe-migrator` database
  secret;
- a cluster-internal Service and a one-replica disruption budget;
- required scheduling onto a node labeled `styrene.dev/hub-node=true`;
- default-deny networking plus explicit Gateway ingress and DNS, PostgreSQL,
  Forgejo, and Signum egress.

The manifests deliberately do not create Secrets. The Hub secret controller or
operator must provide:

- `scribe-runtime`, key `database-url`, containing the least-privilege runtime
  PostgreSQL URL;
- `scribe-migrator`, key `database-url`, containing the short-lived migration
  role URL.

Before applying, replace the placeholder in `kustomization.yaml` with the
release manifest digest and review the namespace/pod labels and ports against
the actual Hub installation. Network policies are installation-specific: this
base fails closed when those labels do not match and does not enable arbitrary
internet egress for external GitHub access.

```bash
DIGEST=sha256:<release-manifest-digest>
sed "s#sha256:REPLACE_WITH_RELEASE_DIGEST#${DIGEST}#" \
  deploy/kubernetes/base/kustomization.yaml | kubectl kustomize - >/tmp/scribe.yaml
kubectl apply --server-side --dry-run=server -f /tmp/scribe.yaml
```

Deployment order is operationally significant:

1. Verify the pre-migration backup and the two database Secrets.
2. Render a digest-pinned manifest.
3. Apply and wait for the migration Job to complete.
4. Apply the Deployment, Service, disruption budget, and network policies.
5. Wait for readiness and run local-state plus reconciliation smoke checks.

Do not blindly re-apply a completed Job with the same name. Delete/recreate it or
use a release-specific Job name so Kubernetes executes each migration exactly
once per rollout.
