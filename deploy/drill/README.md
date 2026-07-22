# Scribe application recovery drill

This disposable drill proves the application-level recovery contract against real PostgreSQL and Forgejo containers. It:

1. creates a Forgejo repository and issue;
2. migrates and seeds Scribe's provider binding;
3. authenticates repository refresh;
4. verifies the work projection;
5. rejects an unauthenticated state mutation;
6. performs an authorized state mutation through Scribe;
7. confirms Forgejo is authoritative and now reports the issue closed; and
8. confirms the append-only audit event identifies the recovery operator.

Run from the repository root with Podman Compose (the default) or Docker Compose:

```bash
deploy/drill/run-drill.sh
# or
COMPOSE_COMMAND="docker compose" deploy/drill/run-drill.sh
```

The script builds the current checkout, uses ephemeral credentials and named volumes, prints JSON evidence on success, and removes all drill containers and volumes on exit. The credential is supplied to Scribe under the `styrene-secrets` conventional environment name `STYRENE_SECRET_SCRIBE_DRILL_FORGEJO_TOKEN`; it is never written to the repository or evidence output.

This drill validates application behavior. It complements rather than replaces `scripts/scribe-backup restore`, which validates encrypted backup integrity and clean-database restoration.
