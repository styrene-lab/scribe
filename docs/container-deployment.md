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

## Removable-media backup bundles

`scripts/scribe-backup` implements the first recoverability slice. It creates an
encrypted, versioned bundle containing a PostgreSQL custom-format dump and a
non-secret JSON manifest. The exporter refuses media unless all of these checks
pass:

- the resolved target is a writable directory on ext4;
- its filesystem label is `SCRIBE_BACKUP_<installation-id>`;
- its backing device is not the root filesystem device;
- `pg_dump`, `pg_restore`, `age`, and `findmnt` are available.

The clear custom-format dump exists only in a mode-restricted temporary staging
directory on the removable filesystem. Before publication, the exporter encrypts
it with an age recipient, deletes the clear dump, decrypts the ciphertext through
the supplied identity, verifies the plaintext SHA-256, and runs
`pg_restore --list`. It fsyncs both files and directory metadata, then atomically
renames the staging directory to its final immutable bundle name.

```bash
scripts/scribe-backup export \
  --database-url "$SCRIBE_DATABASE_URL" \
  --media /mnt/scribe-backup \
  --installation-id lab-01 \
  --recipient "$(cat /run/secrets/backup-age-recipient)" \
  --identity /run/secrets/backup-age-identity \
  --application-version 0.1.0 \
  --schema-version 1
```

Re-verify an existing bundle without connecting to PostgreSQL:

```bash
scripts/scribe-backup verify \
  --bundle /mnt/scribe-backup/scribe-lab-01-<timestamp>.bundle \
  --identity /run/secrets/backup-age-identity
```

The manifest records format, application, schema and PostgreSQL versions,
creation time, ciphertext size/checksum, plaintext dump checksum, encryption
recipient, installation ID, and restore-test status. It contains no database URL,
credentials, provider tokens, workspace content, or encryption identity.

Guarded restore into a pre-created disposable database:

```bash
scripts/scribe-backup restore \
  --bundle /mnt/scribe-backup/scribe-lab-01-<timestamp>.bundle \
  --identity /run/secrets/backup-age-identity \
  --database-url "$SCRIBE_RESTORE_DATABASE_URL" \
  --expect-empty-database scribe_restore_drill \
  --supported-schema-version 1 \
  --evidence ./scribe-restore-evidence.json \
  --migrate-command scribe-agent migrate --database-url "$SCRIBE_RESTORE_DATABASE_URL"
```

Restore refuses to mutate unless the URL resolves to the exact database named by
`--expect-empty-database` and that database contains no user tables, views,
materialized views, sequences, or foreign tables. It verifies and decrypts the
bundle before running `pg_restore` with owner/privilege restoration disabled,
`--exit-on-error`, and one transaction. It rejects bundles newer than the
supported schema, optionally runs the supplied forward-migration command, checks
that public tables exist, and writes timestamped JSON evidence only after all
steps pass. The database itself must be created and designated disposable by the
operator or recovery controller; the command never drops or creates databases.

The authenticated mutation route is:

```text
POST /api/v1/workspaces/<workspace-uuid>/work-items/<work-item-uuid>/commands/set-state
X-Scribe-Subject: <authenticated-subject>
X-Scribe-Capabilities: work:state:set
Content-Type: application/json

{"state":"closed"}
```

The gateway must remove any client-supplied `X-Scribe-*` identity headers and
inject trusted values only after Signum authentication and authorization. Scribe
rejects missing subjects and capabilities. It resolves the projected item back
to its enabled Forge installation, mutates the provider, refreshes the repository
projection, and appends `work_command_audit_events`. It never edits the local
projection as a substitute for provider authority. Provider failures and
post-mutation refresh failures are also audited without storing credentials or
issue content.

The evidence proves a guarded database restore and basic catalog integrity. A
full quarterly drill still requires the application-level authenticate → view →
mutate → audit → reconcile checks and operator sign-off.

## Release automation and artifact handoff

Pull requests and `main` pushes run `.github/workflows/validate.yml`: locked Rust
tests, Clippy with warnings denied, a production Containerfile build, Kubernetes
render validation, backup utility tests, and a Trivy source scan. The heavier
Forgejo application recovery drill runs weekly and on demand through
`.github/workflows/recovery-drill.yml`; its evidence is retained for 30 days.

A tag matching `vMAJOR.MINOR.PATCH` invokes `.github/workflows/release-image.yml`.
The workflow refuses to overwrite either the semantic-version tag or the full
commit-SHA tag, publishes an amd64/arm64 image with embedded SBOM and BuildKit
provenance, scans the digest, signs it keylessly with GitHub OIDC, and verifies
the signature and provenance before producing a deployment handoff artifact.
All third-party workflow actions are pinned to immutable commit SHAs.

The handoff contains the digest-qualified image, raw digest, checksums, and a
script that updates the local Kustomize base and renders it. It does not apply to
a cluster: release publication and deployment remain separate authority
boundaries. Review the rendered diff, commit the digest change, then use the
server-side dry-run and migration sequence above.

## Identity boundary

The `X-Scribe-Subject` and `X-Scribe-Capabilities` headers used by the current
HTTP scaffold are not the canonical Styrene Identity contract. They are safe
only on the private gateway hop where client-supplied copies are stripped.
Production authentication must validate Signum OIDC bearer tokens and preserve
the token `sub` (the Styrene identity hash) as the audit actor. Do not derive a
parallel Scribe identity or map Forgejo account IDs into subjects. The complete
non-drift constraints and the unresolved shared authorization decision are in
[`styrene-identity-boundary.md`](styrene-identity-boundary.md).
