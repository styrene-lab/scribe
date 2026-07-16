+++
id = "8b1585e3-55c5-4b44-bc76-41a6f92b6710"
name = "recro-scribe-interim"
description = "Temporary Recro coordination workflow for partnerships, engagements, workstreams, repositories, activity logs, and status reports while the Scribe service matures"
tags = ["recro", "scribe", "coordination", "consulting", "reporting"]
aliases = ["scribe-interim", "recro-scribe"]
activation = "intent_detected"
profile = ["operations", "consulting"]
triggers = [
  "partnership",
  "engagement",
  "workstream",
  "log work",
  "log activity",
  "weekly action report",
  "WAR",
  "monthly report",
  "stakeholder interaction",
  "statement of work",
  "SOW",
]
+++

# Recro Scribe Interim

Use this temporary skill for Recro's consulting coordination until the production Scribe API and MCP service are ready. It preserves the useful `recro/coe-agent` workflows while avoiding the old ambiguity where a daily log record was called an engagement.

## Disclosure

When this skill activates, state once:

> Using Recro Scribe Interim: MCP-first when configured; otherwise git-backed `.scribe-interim/` data. Partnership → Engagement → optional Workstream → Activity Entry.

## Canonical vocabulary

- **Partnership** — a client or internal relationship. It owns stakeholders, contracts/SOWs, risks, decisions, and engagements.
- **Engagement** — a durable body of delivery work within one partnership. Lifecycle: `draft`, `active`, `completed`, `cancelled`, `archived`.
- **Workstream** — an optional subdivision of an engagement. Do not invent one when the engagement is already sufficiently bounded.
- **Repository association** — a repository connected to an engagement and optionally a workstream. Access is `read-write`, `read-only`, or `reference-only`.
- **Activity Entry** — timestamped work performed, stakeholder interactions, deliverables, notes, and repositories touched. This replaces the old daily “engagement record.”
- **SOW** — a governing Statement of Work owned by the partnership and referenced by engagements.

## Source selection

1. **Prefer configured Scribe MCP tools** for remote shared data. Do not probe arbitrary URLs or expose credentials. Use only tools already present in the current Omegon tool inventory.
2. Use these legacy MCP affordances when available: `list_partnerships`, `get_partnership`, `list_engagements`, `get_engagement`, `search_engagements`, `list_repositories`, and `list_sows`.
3. The legacy MCP meaning of `engagement` may be a daily record. Present it as an **Activity Entry** unless evidence shows it is a durable engagement aggregate.
4. If MCP is absent or unavailable, locate `.scribe-interim/manifest.json` by walking from the current directory toward the filesystem root. Use `scripts/interim_scribe.py` for deterministic reads and writes.
5. Never merge MCP and fallback results silently. State which source was used. Do not dual-write unless the operator explicitly requests a migration/export operation.

## Git-backed fallback contract

The fallback is temporary, transparent, and intentionally narrow:

```text
.scribe-interim/
├── manifest.json
├── partnerships/<partnership>.json
├── engagements/<engagement>.json
└── activities/YYYY/MM/<timestamp>-<activity-id>.json
```

`manifest.json` contains `schema_version: 1` and a stable workspace identifier. Every record has a stable ID. Repositories are structured associations, never unvalidated name strings.

The helper uses atomic file replacement and refuses duplicate IDs. It does not commit or push automatically. After any mutation:

1. Show the exact changed paths.
2. Run `git diff --check` and the helper `validate` command.
3. Commit only when the operator asked to persist the work in git or normal task instructions require a completed commit.
4. Never push without an explicit request.

## Safety rules

- Treat repository access metadata as policy input, not authorization proof.
- In `read-only` or `reference-only` repositories, write the Activity Entry at the partnership coordination root and reference the repository by association.
- A `READONLY_DO_NOT_PUSH` push URL is an accidental-push guard only. Never claim it proves provider permissions.
- Do not write secrets, credentials, private keys, tokens, raw provider payloads, or unredacted sensitive client content into fallback JSON or reports.
- Do not shell-interpolate user input. Invoke the helper with argument arrays.
- Do not overwrite an Activity Entry. Corrections use a new entry with `supersedes`.
- Use authoritative clock tooling for relative dates. If unavailable, require an explicit ISO-8601 date/time rather than guessing.

## Common workflows

### Establish a partnership

Collect a slug, display name, kind (`client` or `internal`), and optional summary. In fallback mode:

```bash
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> init --workspace-id recro
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> partnership-add \
  --id qrypt --name "Qrypt" --kind client
```

### Establish an engagement

Require partnership, title, stable ID, status, and optional SOW. Repositories and workstreams may be added later.

```bash
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> engagement-add \
  --id qrypt-platform --partnership qrypt --title "Platform Enablement" --status active --sow SOW-001
```

### Add a repository association

```bash
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> repository-add \
  --engagement qrypt-platform --name mono-repo \
  --url https://github.com/example/mono-repo --access read-only --workstream delivery
```

Omit `--workstream` when subdivision adds no value.

### Log work

Gather:

- engagement and optional workstream;
- occurred-at timestamp and author;
- one or more work items;
- optional stakeholder interactions, deliverables, notes, and repositories touched.

Use repeated flags, not delimiter-packed prose:

```bash
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> activity-add \
  --id 01JEXAMPLE0000000000000000 --engagement qrypt-platform \
  --occurred-at 2026-07-13T17:00:00Z --author cwillson613 \
  --work-item "Reviewed deployment boundary" \
  --deliverable "Recorded rollout decision" \
  --repository mono-repo
```

At least one work item is required. Repository names must already be associated with the engagement.

### Query status

Use `list` and `activity-list` for bounded output:

```bash
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> list --kind engagements --partnership qrypt
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> activity-list \
  --engagement qrypt-platform --start 2026-07-07 --end 2026-07-13
```

Report source, date range, engagement/workstream scope, accomplishments, deliverables, stakeholder interactions, risks/unknowns, and next actions. Distinguish recorded facts from inference.

### Generate a WAR or monthly brief

Use `report` to create deterministic Markdown, then review it for sensitive material before sharing:

```bash
python3 <skill>/scripts/interim_scribe.py --root <coordination-root> report \
  --engagement qrypt-platform --start 2026-07-07 --end 2026-07-13 \
  --type war --output reports/WAR-DRAFT-07-13-JUL-2026.md
```

The helper generates Markdown only. PDF conversion belongs to the project’s document tooling.

## Migration posture

This fallback is not the future Scribe schema. Preserve stable IDs and exportable JSON, but do not add a database, sync daemon, custom auth, or shadow MCP server. When production Scribe is ready, import partnerships, durable engagements, workstreams, repository associations, and Activity Entries through a bounded one-way migration.
