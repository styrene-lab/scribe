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

On a target with a different architecture, change `--platform` explicitly. CI
should publish immutable semver and `sha-<revision>` tags, then deploy by digest;
it should not overwrite a published tag.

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
